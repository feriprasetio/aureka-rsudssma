"""Upload exact reviewed build bytes as an inactive Worker version only.

Never deploy, enable routes, activate authentication, write a DB, or touch Pages.
All API error bodies remain private; existing bindings are inherited strictly.
"""
import argparse
import base64
import hashlib
import io
import json
import os
import re
import tarfile
import urllib.error
import urllib.request
import zipfile

NAME = "aureka-rsudssma"
ORIGIN = "https://aureka-rsudssma-staff.feri-prasetio.workers.dev"
PAGES_ORIGIN = "https://aureka-rsudssma.pages.dev"
NEON_ORIGIN = "https://ep-bold-mode-bip987bx.neonauth.c-5.ap-southeast-1.aws.neon.tech/aureka_identity/auth"
APPROVED_TARGETS = {
    ("github-pages", ORIGIN, None),
    ("cloudflare-pages", PAGES_ORIGIN, NEON_ORIGIN),
}
REQUIRED_COMPATIBILITY_FLAG = "fetch_redirect_error"
REQUIRED = {
    "AUREKA_SUPABASE_PUBLISHABLE_KEY": "secret_text",
    "FIREBASE_AUTH_HYPERDRIVE": "hyperdrive",
    "MANAGED_AUTH_HYPERDRIVE": "hyperdrive",
    "FIREBASE_AUTH_RATE_LIMITER": "ratelimit",
    "HYPERDRIVE": "hyperdrive",
    "STORAGE": "r2_bucket",
}
DISABLED = (
    "AUREKA_FIREBASE_AUTH_ENABLED", "AUREKA_FIREBASE_WORKSPACE_SESSIONS_ENABLED",
    "AUREKA_FIREBASE_PASSWORD_PORTAL_ENABLED", "AUREKA_FIREBASE_PUBLIC_PORTAL_ENABLED",
    "AUREKA_FIREBASE_REGISTRATION_ENABLED", "AUREKA_FIREBASE_ADMIN_ONLY",
    "AUREKA_SUPABASE_RECOVERY_ENABLED", "AUREKA_SUPABASE_USERNAME_ENABLED",
    "AUREKA_SUPABASE_MANAGED_LOGIN_ENABLED",
    "AUREKA_NATIVE_AUTH_ENABLED", "AUREKA_MANAGED_AUTH_ENABLED",
    "AUREKA_MANAGED_USERNAME_ENABLED", "AUREKA_QUALITY_READ_ENABLED",
    "AUREKA_PMKP_REPORT_ENABLED", "AUREKA_CALCULATORS_ENABLED",
    "AUREKA_DOCUMENT_INGEST_ENABLED", "AUREKA_NARA_ENABLED", "NARA_SUMMARY_ENABLED",
    "NARA_ALLOW_EXTERNAL_AI", "NARA_ALLOW_LEGACY_PROVIDER_BILLING",
    "NARA_ALLOW_WORKERS_AI", "NARA_ALLOW_APPROVED_AGGREGATES",
    "NARA_FREE_PLAN_VERIFIED", "AI_ENABLE_DEEPSEEK", "AI_ENABLE_LLM7",
)
MODULES = {"index.js": "application/javascript+module", "index_bg.wasm": "application/wasm"}
ARCHIVE_FILES = set(MODULES) | {"package.json", "worker/shim.mjs", "portal/worker.mjs", "portal/wrangler.toml"}


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def verify_provenance(manifest, sha):
    require(isinstance(manifest, dict), "Invalid candidate manifest")
    target = (manifest.get("frontend_target"), manifest.get("api_origin"), manifest.get("neon_auth_url"))
    require(all(isinstance(x, str) or x is None for x in target), "Invalid target metadata")
    require(manifest.get("candidate_sha") == sha
            and manifest.get("release_authorization") is False
            and manifest.get("synthetic_origin") is False
            and (target in APPROVED_TARGETS and manifest.get("auth_provider") is None
                 or target == ("cloudflare-pages", PAGES_ORIGIN, None)
                 and manifest.get("auth_provider") == "supabase"), "Unexpected candidate provenance")


def candidate(path, sha, zip_sha):
    require(re.fullmatch(r"[0-9a-f]{40}", sha), "Invalid candidate SHA")
    require(re.fullmatch(r"[0-9a-f]{64}", zip_sha), "Invalid artifact digest")
    with open(path, "rb") as f:
        raw = f.read(32 * 1024 * 1024 + 1)
    require(len(raw) <= 32 * 1024 * 1024 and digest(raw) == zip_sha, "Artifact ZIP mismatch")
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        names = z.namelist()
        require(len(names) == 3 and set(names) == {"candidate.json", "worker.tar", "pages.tar"}, "Unexpected archive members")
        require(all(i.file_size <= 128 * 1024 * 1024 for i in z.infolist()), "Oversized archive member")
        manifest = json.loads(z.read("candidate.json"))
        verify_provenance(manifest, sha)
        worker = z.read("worker.tar")
        require(digest(worker) == manifest.get("worker_sha256") and digest(z.read("pages.tar")) == manifest.get("pages_sha256"), "Payload digest mismatch")
    with tarfile.open(fileobj=io.BytesIO(worker), mode="r:") as t:
        members = t.getmembers()
        names = [m.name for m in members]
        require(len(names) == len(set(names)) and set(names) <= ARCHIVE_FILES and set(MODULES) <= set(names), "Unknown Worker module or duplicate entry")
        require(all(m.isfile() and 0 < m.size < 3_000_000 for m in members), "Unsafe Worker tar entry")
        payload = {m.name: t.extractfile(m).read() for m in members if m.name in MODULES}
    require(payload["index_bg.wasm"].startswith(b"\0asm"), "Missing WASM signature")
    require(b"./index_bg.wasm" in payload["index.js"], "Wrong JS entrypoint")
    return manifest, payload


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def upload(manifest, payload, expected, account, token):
    require(re.fullmatch(r"[a-f0-9]{32}", account or "") and token, "Missing approved Cloudflare credentials")
    require(re.fullmatch(r"[0-9a-f-]{36}", expected), "Invalid expected latest version")
    opener = urllib.request.build_opener(NoRedirect())
    root = "https://api.cloudflare.com/client/v4/accounts/" + account + "/workers"

    def api(path, data=None, content_type=None):
        headers = {"Authorization": "Bearer " + token, "Accept": "application/json"}
        if content_type:
            headers["Content-Type"] = content_type
        try:
            with opener.open(urllib.request.Request(root + path, data=data, headers=headers, method="POST" if data else "GET"), timeout=90) as res:
                body = json.load(res)
        except urllib.error.HTTPError as exc:
            raise SystemExit("Cloudflare API rejected request: HTTP " + str(exc.code)) from None
        require(body.get("success") is True, "Cloudflare API did not confirm success")
        return body["result"]

    script = "/scripts/" + NAME
    config = "/workers/" + NAME
    before = api(config + "/versions/latest")
    live = api(script + "/deployments")["deployments"][0]
    worker = api(config)
    require(before["id"] == expected and worker["subdomain"]["previews_enabled"] is False, "Version changed or previews enabled")
    old = {x["name"]: x for x in before["bindings"]}
    require(len(old) == len(before["bindings"]), "Duplicate existing bindings")
    require(all(old.get(k, {}).get("type") == v for k, v in REQUIRED.items()), "Required bindings missing")
    settings = api(script + "/subdomain")
    require(settings.get("previews_enabled") is False, "Preview URLs must remain disabled")
    overrides = {k: "0" for k in DISABLED}
    # Preserve the configured provider: an inactive candidate must not silently switch providers.
    require(old.get("AUREKA_STAFF_AUTH_PROVIDER", {}).get("type") == "plain_text",
            "Missing reviewed authentication provider")
    bindings = [{"name": k, "type": "inherit", "version_id": expected}
                for k in sorted(old) if k not in overrides]
    bindings += [{"name": k, "type": "plain_text", "text": v} for k, v in sorted(overrides.items())]
    # Pin inheritance to the exact inspected version. The version API explicitly
    # supports deploy=false and preserves targeted placement (unlike script upload).
    metadata = {
        "main_module": "index.js", "compatibility_date": before["compatibility_date"],
        "bindings": bindings, "annotations": {
            "workers/commit_sha": manifest["candidate_sha"],
            "workers/message": "Inactive exact build; authentication disabled; no production release",
        },
        "modules": [
            {"name": name, "content_type": kind,
             "content_base64": base64.b64encode(payload[name]).decode("ascii")}
            for name, kind in MODULES.items()
        ],
    }
    require(metadata["compatibility_date"] == "2026-12-10", "Unexpected runtime compatibility date")
    require(REQUIRED_COMPATIBILITY_FLAG in (before.get("compatibility_flags") or []),
            "Runtime redirect compatibility flag missing; repair active configuration first")
    for key in ("compatibility_flags", "placement", "limits", "usage_model", "cache_options"):
        if before.get(key) is not None:
            metadata[key] = before[key]
    # Recheck lease immediately before upload. Never call a deployment endpoint.
    require(api(config + "/versions/latest")["id"] == expected, "Concurrent version change")
    version = api(config + "/versions?deploy=false", json.dumps(metadata).encode(), "application/json")
    after = api(config + "/versions/" + version["id"] + "?include=modules")
    modules = {x["name"]: x for x in after.get("modules", [])}
    require(set(modules) == set(MODULES) and len(after["modules"]) == len(MODULES),
            "Uploaded module set changed")
    require(all(modules[k]["content_type"] == MODULES[k]
                and base64.b64decode(modules[k]["content_base64"], validate=True) == v
                for k, v in payload.items()), "Uploaded module bytes changed")
    require(api(config + "/versions/latest")["id"] == version["id"], "Uploaded version is not latest")
    actual = {x["name"]: x for x in after["bindings"]}
    require(len(actual) == len(after["bindings"]) and set(actual) == set(old) | set(overrides),
            "Unexpected binding set")
    require(all(actual.get(k) == v for k, v in old.items() if k not in overrides),
            "Inherited binding configuration changed")
    require(all(actual[k].get("type") == "plain_text" and actual[k].get("text") == v
                for k, v in overrides.items()), "Activation flags not as expected")
    require(all(after.get(k) == before.get(k) for k in
                ("compatibility_date", "compatibility_flags", "placement", "limits", "usage_model", "cache_options")),
            "Runtime configuration changed")
    require(after.get("annotations", {}).get("workers/commit_sha") == manifest["candidate_sha"],
            "Candidate provenance annotation missing")
    require(api(script + "/deployments")["deployments"][0] == live, "Active deployment changed; investigate immediately")
    require(api(script + "/subdomain") == settings, "Subdomain settings changed; investigate immediately")
    print(json.dumps({"candidate_sha": manifest["candidate_sha"], "worker_sha256": manifest["worker_sha256"],
                      "inactive_version_id": version["id"], "active_deployment_unchanged": True,
                      "activation": False, "cloudflare_pages_touched": False}))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--artifact", required=True)
    p.add_argument("--sha", required=True)
    p.add_argument("--zip-sha256", required=True)
    p.add_argument("--expected-latest")
    p.add_argument("--upload", action="store_true")
    a = p.parse_args()
    manifest, payload = candidate(a.artifact, a.sha, a.zip_sha256)
    if a.upload:
        upload(manifest, payload, a.expected_latest or "", os.environ.get("CLOUDFLARE_ACCOUNT_ID"), os.environ.get("CLOUDFLARE_API_TOKEN"))
    else:
        print(json.dumps({"candidate_sha": a.sha, "worker_sha256": manifest["worker_sha256"],
                          "wasm_bytes": len(payload["index_bg.wasm"]), "validated_only": True}))


if __name__ == "__main__":
    main()
