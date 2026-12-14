"""Approved, exact-byte Worker release. No Pages deployment or binding changes."""
import argparse
import base64
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import urllib.error
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("candidate_uploader", ROOT / "audit/upload-worker-candidate.py")
u = importlib.util.module_from_spec(spec)
spec.loader.exec_module(u)

def verified_release(path, candidate_sha, archive_sha):
    manifest, payload = u.candidate(path, candidate_sha, archive_sha)
    with tempfile.TemporaryDirectory(prefix="aureka-approved-") as temp:
        with zipfile.ZipFile(path) as archive:
            for name in ("worker.tar", "pages.tar"):
                data = archive.read(name)
                u.require(u.digest(data) == manifest[name.split(".")[0] + "_sha256"], "Payload changed during validation")
                (Path(temp) / name).write_bytes(data)
        env = dict(os.environ, AUREKA_RELEASE_WORKER_ARTIFACT=str(Path(temp) / "worker.tar"),
                   AUREKA_RELEASE_PAGES_ARTIFACT=str(Path(temp) / "pages.tar"))
        guard = subprocess.run(["node", str(ROOT / "audit/check-production-release.mjs")], cwd=ROOT, env=env)
        u.require(guard.returncode == 0, "Independent production release evidence or approved artifact missing")
        marker = json.loads(subprocess.check_output(["git", "-C", str(ROOT), "show", "HEAD:release/production-approved.json"]))
        u.require(marker["candidate_sha"] == candidate_sha, "Approved candidate mismatch")
    return manifest, payload

def promote(api, manifest, payload, expected_active, expected_latest):
    for value in (expected_active, expected_latest):
        u.require(re.fullmatch(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", value), "Invalid version lease")
    config = "/workers/" + u.NAME
    script = "/scripts/" + u.NAME
    def current():
        return api(script + "/deployments")["deployments"][0]
    live = current()
    u.require(live["versions"] == [{"version_id": expected_active, "percentage": 100}], "Active deployment lease changed or split traffic")
    u.require(api(config + "/versions/latest")["id"] == expected_latest, "Latest version lease changed")
    before = api(config + "/versions/" + expected_active)
    settings = api(script + "/subdomain")
    u.require(settings.get("previews_enabled") is False, "Previews must remain disabled")
    u.require(before.get("compatibility_date") == "2026-12-10" and u.REQUIRED_COMPATIBILITY_FLAG in (before.get("compatibility_flags") or []), "Runtime compatibility mismatch")
    old = {b["name"]: b for b in before["bindings"]}
    u.require(len(old) == len(before["bindings"]), "Duplicate active bindings")
    u.require(all(old.get(k, {}).get("type") == v for k,v in u.REQUIRED.items()), "Required binding missing")
    runtime = ("compatibility_date", "compatibility_flags", "placement", "limits", "usage_model", "cache_options")
    metadata = {k: before[k] for k in runtime if before.get(k) is not None}
    metadata.update(main_module="index.js",
                    bindings=[{"name": k, "type": "inherit", "version_id": expected_active} for k in sorted(old)],
                    modules=[{"name": k, "content_type": t, "content_base64": base64.b64encode(payload[k]).decode("ascii")} for k,t in u.MODULES.items()],
                    annotations={"workers/commit_sha": manifest["candidate_sha"], "workers/message": "Approved exact Worker artifact; inherit active runtime"})
    u.require(current() == live and api(config + "/versions/latest")["id"] == expected_latest, "Concurrent change before upload")
    version = api(config + "/versions?deploy=false", metadata)
    target = version["id"]
    after = api(config + "/versions/" + target + "?include=modules")
    bindings = {b["name"]: b for b in after["bindings"]}
    u.require(len(bindings) == len(after["bindings"]) and bindings == old, "Binding configuration changed")
    modules = {m["name"]: m for m in after["modules"]}
    u.require(len(modules) == len(after["modules"]) and set(modules) == set(u.MODULES), "Module set changed")
    u.require(all(modules[k]["content_type"] == u.MODULES[k] and base64.b64decode(modules[k]["content_base64"], validate=True) == payload[k] for k in modules), "Module bytes changed")
    u.require(after["main_module"] == "index.js" and all(after.get(k) == before.get(k) for k in runtime), "Runtime changed")
    u.require(after.get("annotations", {}).get("workers/commit_sha") == manifest["candidate_sha"], "Source provenance missing")
    u.require(current() == live and api(config + "/versions/latest")["id"] == target and api(script + "/subdomain") == settings, "Concurrent change before activation")
    api(script + "/deployments", {"strategy": "percentage", "versions": [{"version_id": target, "percentage": 100}],
        "annotations": {"workers/message": "Approved exact Worker artifact; previous version " + expected_active}})
    u.require(current()["versions"] == [{"version_id": target, "percentage": 100}] and api(script + "/subdomain") == settings, "Activation readback mismatch")
    return {"active_version": target, "rollback_version": expected_active, "worker_sha256": manifest["worker_sha256"],
            "candidate_sha": manifest["candidate_sha"], "pages_touched": False}

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--artifact", required=True)
    p.add_argument("--sha", required=True)
    p.add_argument("--zip-sha256", required=True)
    p.add_argument("--expected-active", default="")
    p.add_argument("--expected-latest", default="")
    p.add_argument("--activate", action="store_true")
    a = p.parse_args()
    manifest, payload = verified_release(a.artifact, a.sha, a.zip_sha256)
    if not a.activate:
        print(json.dumps({"candidate_sha": a.sha, "approved_artifacts_validated": True, "activated": False}))
        return
    account, token = os.environ.get("CLOUDFLARE_ACCOUNT_ID", ""), os.environ.get("CLOUDFLARE_API_TOKEN", "")
    u.require(re.fullmatch(r"[a-f0-9]{32}", account) and token, "Missing approved Cloudflare credentials")
    opener = urllib.request.build_opener(u.NoRedirect())
    root = "https://api.cloudflare.com/client/v4/accounts/" + account + "/workers"
    def api(path, data=None):
        headers = {"Authorization": "Bearer " + token, "Accept": "application/json"}
        if data is not None:
            headers["Content-Type"] = "application/json"
        try:
            with opener.open(urllib.request.Request(root + path, data=json.dumps(data).encode() if data is not None else None, headers=headers, method="POST" if data is not None else "GET"), timeout=90) as res:
                body = json.load(res)
        except urllib.error.HTTPError as exc:
            raise SystemExit("Cloudflare API rejected request: HTTP " + str(exc.code)) from None
        u.require(body.get("success") is True, "Cloudflare API did not confirm success")
        return body["result"]
    print(json.dumps(promote(api, manifest, payload, a.expected_active, a.expected_latest)))

if __name__ == "__main__":
    main()
