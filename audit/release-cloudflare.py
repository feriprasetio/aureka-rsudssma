"""Gated deployment of the exact paired Supabase candidate; no rebuilds or DB writes."""
import argparse
import base64
import importlib.util
import io
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import tarfile
import tempfile
import time
import urllib.error
import urllib.request
import zipfile

spec = importlib.util.spec_from_file_location("uploader", Path(__file__).with_name("upload-worker-candidate.py"))
u = importlib.util.module_from_spec(spec)
spec.loader.exec_module(u)
NAME = "aureka-rsudssma"
ORIGIN = u.PAGES_ORIGIN
ACCOUNT = "321e60751eb12c993adbe08ea5b563db"
UUID = re.compile(r"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}")
CONFIG_KEYS = ("compatibility_date", "compatibility_flags", "placement", "limits", "usage_model", "cache_options")
APPROVED_DB_HOST = "ep-bold-mode-bip987bx.c-5.ap-southeast-1.aws.neon.tech"
HYPERDRIVES = {
    "HYPERDRIVE": ("daf8982267164f98a6d87b4d0d2b1cf1", "aureka_readiness_runtime"),
    "MANAGED_AUTH_HYPERDRIVE": ("bb159f591b2642d9a800e7f6e759701c", "aureka_managed_auth_runtime"),
    "FIREBASE_AUTH_HYPERDRIVE": ("bb159f591b2642d9a800e7f6e759701c", "aureka_managed_auth_runtime"),
}
FLAGS = {
    "AUREKA_STAFF_AUTH_PROVIDER": "supabase",
    "AUREKA_MANAGED_AUTH_ENABLED": "1",
    "AUREKA_SUPABASE_MANAGED_LOGIN_ENABLED": "1",
    "AUREKA_SUPABASE_USERNAME_ENABLED": "0",
    "AUREKA_SUPABASE_RECOVERY_ENABLED": "0",
}
REPO = Path(__file__).resolve().parents[1]


def check(ok, message):
    if not ok:
        raise RuntimeError(message)


def unpack_pages(data, target, sha):
    # No extraction through tarfile.extractall, links, duplicate paths or traversal.
    seen = set()
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:") as tar:
        for member in tar.getmembers():
            path = PurePosixPath(member.name)
            check(member.isfile() and not path.is_absolute()
                  and member.name == path.as_posix()
                  and all(p not in (".", "..") and not p.startswith(".") for p in path.parts)
                  and member.name not in seen and 0 <= member.size <= 25 * 1024 * 1024,
                  "Unsafe Pages tar member")
            seen.add(member.name)
            dest = target.joinpath(*path.parts)
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(tar.extractfile(member).read())
    check({"index.html", "_worker.js", "_routes.json", "_headers", "managed-auth.js",
           "aureka-build.txt"} <= seen, "Incomplete Pages candidate")
    check((target / "aureka-build.txt").read_text().strip() == sha, "Pages build marker mismatch")
    check("/api/v1/managed/supabase-login" in (target / "managed-auth.js").read_text(),
          "Supabase form missing from exact Pages candidate")


def bindings(version):
    items = version["bindings"]
    result = {item["name"]: item for item in items}
    check(len(result) == len(items), "Duplicate Worker bindings")
    return result


def metadata(old, payload, baseline, sha):
    old_bindings = bindings(old)
    check(all(old_bindings.get(k, {}).get("type") == v for k, v in u.REQUIRED.items()),
          "Missing production binding")
    check(all(old_bindings[k].get("id") == v[0] for k, v in HYPERDRIVES.items()),
          "Hyperdrive binding mismatch")
    check(old.get("compatibility_date") == "2026-12-10"
          and u.REQUIRED_COMPATIBILITY_FLAG in (old.get("compatibility_flags") or []),
          "Unexpected runtime compatibility")
    check(old_bindings.get("AUREKA_STAFF_AUTH_PROVIDER", {}).get("text") == "supabase",
          "Existing provider is not Supabase; separate approval needed")
    # Only these five reviewed flags change; everything else including secrets
    # inherits from the *active* production version, not the latest upload.
    result = {
        "main_module": "index.js",
        "bindings": [{"name": k, "type": "inherit", "version_id": baseline}
                     for k in sorted(old_bindings) if k not in FLAGS]
                    + [{"name": k, "type": "plain_text", "text": v}
                       for k, v in sorted(FLAGS.items())],
        "annotations": {"workers/commit_sha": sha,
                        "workers/message": "Approved paired Supabase release"},
        "modules": [{"name": name, "content_type": kind,
                     "content_base64": base64.b64encode(payload[name]).decode("ascii")}
                    for name, kind in u.MODULES.items()],
    }
    result.update({k: old[k] for k in CONFIG_KEYS if old.get(k) is not None})
    return result


def verify_uploaded(old, new, payload, sha):
    before, after = bindings(old), bindings(new)
    check(set(after) == set(before) | set(FLAGS), "Uploaded binding set differs")
    check(all(after[k] == v for k, v in before.items() if k not in FLAGS),
          "Inherited binding configuration changed")
    check(all(after[k].get("type") == "plain_text" and after[k].get("text") == v
              for k, v in FLAGS.items()), "Uploaded flags differ")
    check(all(old.get(k) == new.get(k) for k in CONFIG_KEYS), "Runtime config changed")
    modules = {x["name"]: x for x in new["modules"]}
    check(set(modules) == set(u.MODULES) and len(new["modules"]) == len(modules), "Module set differs")
    check(all(modules[k]["content_type"] == u.MODULES[k]
              and base64.b64decode(modules[k]["content_base64"], validate=True) == v
              for k, v in payload.items()), "Uploaded module bytes differ")
    check(new.get("annotations", {}).get("workers/commit_sha") == sha, "Missing commit annotation")


class Cloudflare:
    def __init__(self, token):
        check(bool(token), "Missing protected production Cloudflare token")
        self.token = token
        self.root = "https://api.cloudflare.com/client/v4/accounts/" + ACCOUNT
        self.opener = urllib.request.build_opener(u.NoRedirect())

    def call(self, path, body=None):
        headers = {"Authorization": "Bearer " + self.token, "Accept": "application/json"}
        if body is not None:
            headers["Content-Type"] = "application/json"
        request = urllib.request.Request(self.root + path,
                                         data=json.dumps(body).encode() if body is not None else None,
                                         headers=headers)
        try:
            with self.opener.open(request, timeout=90) as response:
                envelope = json.load(response)
        except urllib.error.HTTPError as exc:
            raise RuntimeError("Cloudflare API rejected request: HTTP " + str(exc.code)) from None
        check(envelope.get("success") is True, "Cloudflare did not confirm request")
        return envelope["result"]


SCRIPT = "/workers/scripts/" + NAME
WORKER = "/workers/workers/" + NAME
PAGES = "/pages/projects/" + NAME


def active(cf):
    return cf.call(SCRIPT + "/deployments")["deployments"][0]


def current_pages(cf):
    return cf.call(PAGES)


def active_version(deployment):
    versions = deployment["versions"]
    check(len(versions) == 1 and versions[0]["percentage"] == 100,
          "Existing split deployment: manual reconciliation required")
    return versions[0]["version_id"]


def verify_origin(cf, version=None):
    origins = set(HYPERDRIVES.values())
    if version is not None:
        existing = bindings(version)
        for flag, binding, limiter, role in (
            ("AUREKA_QUALITY_CATALOG_ENABLED", "WORKSHEET_HYPERDRIVE", "CATALOG_RATE_LIMITER", "aureka_worksheet_runtime"),
            ("AUREKA_EPISODE_DRAFTS_ENABLED", "EPISODE_HYPERDRIVE", "EPISODE_RATE_LIMITER", "aureka_episode_runtime"),
        ):
            setting = existing.get(flag)
            if setting is not None:
                check(setting.get("type") == "plain_text" and setting.get("text") in ("0", "1"),
                      "Invalid clinical feature flag")
            active_flag = setting is not None and setting["text"] == "1"
            if active_flag:
                check(existing.get(limiter, {}).get("type") == "ratelimit",
                      "Missing clinical rate limiter")
            if active_flag or binding in existing:
                resource = existing.get(binding, {})
                hid = resource.get("id")
                check(resource.get("type") == "hyperdrive" and isinstance(hid, str)
                      and re.fullmatch("[a-f0-9]{32}", hid), "Missing clinical Hyperdrive")
                origins.add((hid, role))
    for hid, role in origins:
        h = cf.call("/hyperdrive/configs/" + hid)
        check(h.get("caching", {}).get("disabled") is True
              and h.get("mtls", {}).get("sslmode") in ("require", "verify-ca", "verify-full")
              and h.get("origin", {}).get("user") == role
              and h.get("origin", {}).get("database") == "neondb"
              and h.get("origin", {}).get("host") == APPROVED_DB_HOST,
              "Hyperdrive origin configuration does not match approved runtime")


def deploy_version(cf, version, message):
    cf.call(SCRIPT + "/deployments", {"strategy": "percentage",
            "versions": [{"version_id": version, "percentage": 100}],
            "annotations": {"workers/message": message}})
    check(active_version(active(cf)) == version, "Worker traffic switch not confirmed")


def smoke(sha=None):
    opener = urllib.request.build_opener(u.NoRedirect())
    paths = ("/healthz", "/readyz") + (("/aureka-build.txt",) if sha else ())
    for attempt in range(12):
        try:
            for path in paths:
                req = urllib.request.Request(ORIGIN + path + "?release_probe=" + str(time.time_ns()),
                                             headers={"Cache-Control": "no-cache"})
                with opener.open(req, timeout=10) as response:
                    check(response.status == 200, "Unexpected smoke response")
                    data = response.read(2048).decode()
                    check(data.strip() == sha if path.endswith(".txt") else json.loads(data) == {"status": "ok"},
                          "Production smoke check mismatch")
            return
        except (OSError, ValueError, RuntimeError):
            if attempt == 11:
                raise RuntimeError("Production health/readiness/build-marker smoke failed") from None
            time.sleep(5)


def execute(cf, args, manifest, payload, pages_dir):
    live = active(cf)
    latest = cf.call(WORKER + "/versions/latest")
    project = current_pages(cf)
    check(active_version(live) == args.expected_active and latest["id"] == args.expected_latest,
          "Worker changed since approval")
    check(project.get("production_branch") == "main"
          and project["canonical_deployment"]["id"] == args.expected_pages,
          "Pages changed since approval")
    service = project["deployment_configs"]["production"]["services"]["AUREKA_API"]
    check(service.get("service") == NAME and service.get("environment") == "production",
          "Pages service binding differs")
    subdomain = cf.call(SCRIPT + "/subdomain")
    check(subdomain.get("previews_enabled") is False, "Worker previews must remain disabled")
    old = cf.call(WORKER + "/versions/" + args.expected_active)
    verify_origin(cf, old)
    upload = metadata(old, payload, args.expected_active, args.sha)
    check(active(cf) == live and cf.call(WORKER + "/versions/latest")["id"] == args.expected_latest,
          "Concurrent Worker change before upload")
    new_id = cf.call(WORKER + "/versions?deploy=false", upload)["id"]
    new = cf.call(WORKER + "/versions/" + new_id + "?include=modules")
    verify_uploaded(old, new, payload, args.sha)
    check(active(cf) == live and cf.call(WORKER + "/versions/latest")["id"] == new_id
          and current_pages(cf)["canonical_deployment"]["id"] == args.expected_pages
          and cf.call(SCRIPT + "/subdomain") == subdomain, "Concurrent infrastructure change before deployment")
    worker_attempted = False
    pages_attempted = False
    try:
        worker_attempted = True
        deploy_version(cf, new_id, "Approved paired release " + args.sha)
        smoke()
        check(current_pages(cf)["canonical_deployment"]["id"] == args.expected_pages,
              "Concurrent Pages deployment; stop before Pages upload")
        pages_attempted = True
        # No recompilation or bundling of the reviewed Pages assets.
        subprocess.run(["npx", "--yes", "wrangler@4.173.1", "pages", "deploy", str(pages_dir),
                        "--project-name", NAME, "--branch", "main", "--commit-hash", args.sha,
                        "--commit-dirty=false", "--no-bundle"], cwd=pages_dir.parent,
                       check=True, timeout=300)
        smoke(args.sha)
        project_after = current_pages(cf)
        check(project_after["deployment_configs"]["production"]["services"]["AUREKA_API"] == service,
              "Pages service binding changed")
        check(active_version(active(cf)) == new_id and cf.call(SCRIPT + "/subdomain") == subdomain,
              "Worker changed during cutover")
        print(json.dumps({"candidate_sha": args.sha, "worker_version": new_id,
                          "pages_deployment": project_after["canonical_deployment"]["id"],
                          "health_ready_and_marker": "pass", "real_login_uat": "requires separate readback"}))
    except Exception:
        # Never overwrite an unrelated concurrent deployment. If readback is
        # ambiguous, stop and report that operator intervention is required.
        rollback_ok = True
        if pages_attempted:
            try:
                p = current_pages(cf)["canonical_deployment"]
                if p["id"] != args.expected_pages:
                    check(p.get("deployment_trigger", {}).get("metadata", {}).get("commit_hash") == args.sha,
                          "Unrelated Pages deployment; do not roll back")
                    cf.call(PAGES + "/deployments/" + args.expected_pages + "/rollback", {})
                    check(current_pages(cf)["canonical_deployment"]["id"] == args.expected_pages,
                          "Pages rollback not confirmed")
            except Exception:
                rollback_ok = False
                print("::error::Pages rollback not confirmed; operator action required")
        if worker_attempted:
            try:
                v = active_version(active(cf))
                if v != args.expected_active:
                    check(v == new_id, "Unrelated Worker version; do not roll back")
                    deploy_version(cf, args.expected_active, "Rollback failed paired release")
            except Exception:
                rollback_ok = False
                print("::error::Worker rollback not confirmed; operator action required")
        print("::error::Cutover failed; rollback readback " + ("confirmed" if rollback_ok else "incomplete"))
        raise


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("artifact", "sha", "zip-sha256"):
        p.add_argument("--" + name, required=True)
    for name in ("expected-active", "expected-latest", "expected-pages"):
        p.add_argument("--" + name)
    p.add_argument("--apply", action="store_true")
    a = p.parse_args()
    manifest, payload = u.candidate(a.artifact, a.sha, a.zip_sha256)
    check(manifest.get("auth_provider") == "supabase", "Not the paired Supabase candidate")
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        with zipfile.ZipFile(a.artifact) as z:
            for name in ("pages.tar", "worker.tar"):
                (root / name).write_bytes(z.read(name))
        pages_dir = root / "pages"
        pages_dir.mkdir()
        unpack_pages((root / "pages.tar").read_bytes(), pages_dir, a.sha)
        # Run the existing seven-gate + approved artifact digest checker
        # against the actual extracted bytes; never synthesize approval records.
        env = {**os.environ, "AUREKA_RELEASE_PAGES_ARTIFACT": str(root / "pages.tar"),
               "AUREKA_RELEASE_WORKER_ARTIFACT": str(root / "worker.tar")}
        subprocess.run(["node", str(REPO / "audit/check-production-release.mjs")], cwd=REPO, env=env, check=True)
        if a.apply:
            check(all(UUID.fullmatch(x or "") for x in (a.expected_active, a.expected_latest, a.expected_pages)),
                  "Explicit reviewed production version and deployment IDs are required")
            check(os.environ.get("CLOUDFLARE_ACCOUNT_ID") == ACCOUNT, "Wrong Cloudflare account")
            execute(Cloudflare(os.environ.get("CLOUDFLARE_API_TOKEN")), a, manifest, payload, pages_dir)
        else:
            print("Approved release validation passed; no provider writes.")


if __name__ == "__main__":
    main()
