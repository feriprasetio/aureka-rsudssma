"""One-time, owner-authorized Worker recovery. Never authorizes full migration."""
import argparse
import base64
import importlib.util
import json
import os
from pathlib import Path
import subprocess

spec = importlib.util.spec_from_file_location("release", Path(__file__).with_name("release-cloudflare.py"))
rel = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rel)
u = rel.u
check = rel.check
MARKER = "release/worker-recovery-approved.json"
ALLOWED_FILES = {MARKER, "audit/recover-worker.py", "audit/test-recover-worker.py",
                 ".github/workflows/aureka-worker-recovery.yml"}
SCOPE = "worker-hyperdrive-recovery-only"


def git(*args):
    return subprocess.check_output(["git", "-C", str(rel.REPO), *args], text=True).strip()


def approval():
    a = json.loads(git("show", "HEAD:" + MARKER))
    check(a.get("schema_version") == 1 and a.get("scope") == SCOPE
          and a.get("authorization") == "owner-approved"
          and a.get("activate_new_auth") is False and a.get("deploy_pages") is False,
          "Missing explicit scoped maintenance approval")
    check(u.re.fullmatch(r"[0-9a-f]{40}", a.get("candidate_sha", "")), "Invalid approved candidate")
    check(git("status", "--porcelain", "--untracked-files=no") == "", "Tracked files changed")
    changes = set(git("diff", "--no-renames", "--name-only", a["candidate_sha"], "HEAD").splitlines())
    check(MARKER in changes and changes <= ALLOWED_FILES,
          "Unreviewed changes since the approved main candidate; stop")
    check(all(rel.UUID.fullmatch(a.get(k, "")) for k in ("expected_active", "expected_latest", "expected_pages")),
          "Missing rollback or infrastructure baseline")
    return a


def metadata(old, payload, baseline, sha):
    result = rel.metadata(old, payload, baseline, sha)
    # The full-release helper validates binding types, origin IDs and runtime
    # compatibility. Replace ALL overrides: transport repair preserves flags,
    # secrets and provider, including absence of the new Supabase login flag.
    result["bindings"] = [{"name": k, "type": "inherit", "version_id": baseline}
                          for k in sorted(rel.bindings(old))]
    result["annotations"]["workers/message"] = "Owner-approved Worker transport recovery only"
    return result


def verify_uploaded(old, new, payload, sha):
    check(rel.bindings(old) == rel.bindings(new), "Worker bindings or flags changed")
    check(all(old.get(k) == new.get(k) for k in rel.CONFIG_KEYS), "Runtime settings changed")
    modules = {x["name"]: x for x in new["modules"]}
    check(set(modules) == set(u.MODULES) and len(new["modules"]) == len(modules), "Module set differs")
    check(all(modules[k]["content_type"] == u.MODULES[k]
              and base64.b64decode(modules[k]["content_base64"], validate=True) == v
              for k, v in payload.items()), "Uploaded module bytes differ")
    check(new.get("annotations", {}).get("workers/commit_sha") == sha, "Missing commit annotation")


def apply(cf, a, payload):
    live = rel.active(cf)
    latest = cf.call(rel.WORKER + "/versions/latest")["id"]
    pages = rel.current_pages(cf)
    check(rel.active_version(live) == a["expected_active"] and latest == a["expected_latest"],
          "Worker baseline changed")
    check(pages["canonical_deployment"]["id"] == a["expected_pages"]
          and pages["production_branch"] == "main", "Pages baseline changed")
    service = pages["deployment_configs"]["production"]["services"]["AUREKA_API"]
    check(service.get("service") == rel.NAME and service.get("environment") == "production",
          "Pages service binding differs")
    subdomain = cf.call(rel.SCRIPT + "/subdomain")
    check(subdomain.get("previews_enabled") is False and subdomain.get("enabled") is True,
          "Existing protected Worker subdomain differs")
    access_path = "/access/apps/bc84ad5a-da36-4666-a0a6-b89836d0c8fd"
    access = cf.call(access_path)
    check(any(d.get("type") == "worker" and d.get("worker_id") == "d01f7c5b69b74d339369d19533516cd2"
              for d in access.get("destinations", [])), "Recovery Access destination missing")
    policies = cf.call(access_path + "/policies")
    check(len(policies) == 1 and policies[0].get("id") == "135191f7-35e2-499e-bdfa-ed7b3d6c236d"
          and policies[0].get("decision") == "allow", "Recovery Access policy changed")
    rel.verify_origin(cf)
    old = cf.call(rel.WORKER + "/versions/" + a["expected_active"])
    upload = metadata(old, payload, a["expected_active"], a["candidate_sha"])
    check(rel.active(cf) == live and cf.call(rel.WORKER + "/versions/latest")["id"] == latest,
          "Concurrent Worker change before upload")
    new_id = cf.call(rel.WORKER + "/versions?deploy=false", upload)["id"]
    new = cf.call(rel.WORKER + "/versions/" + new_id + "?include=modules")
    verify_uploaded(old, new, payload, a["candidate_sha"])
    check(rel.active(cf) == live and cf.call(rel.WORKER + "/versions/latest")["id"] == new_id
          and rel.current_pages(cf)["canonical_deployment"]["id"] == a["expected_pages"]
          and cf.call(rel.SCRIPT + "/subdomain") == subdomain
          and cf.call(access_path + "/policies") == policies, "Concurrent infrastructure change")
    try:
        rel.deploy_version(cf, new_id, "Owner-approved Worker transport recovery")
        rel.smoke()
        check(rel.active_version(rel.active(cf)) == new_id
              and rel.current_pages(cf)["canonical_deployment"]["id"] == a["expected_pages"]
              and cf.call(rel.SCRIPT + "/subdomain") == subdomain
              and cf.call(access_path + "/policies") == policies, "Infrastructure changed during recovery")
        print(json.dumps({"scope": SCOPE, "candidate_sha": a["candidate_sha"], "worker_version": new_id,
                          "health_ready": "pass", "pages_unchanged": True, "auth_flags_unchanged": True,
                          "full_cutover": False, "real_login_uat": "not performed"}))
    except Exception:
        v = rel.active_version(rel.active(cf))
        if v != a["expected_active"]:
            check(v == new_id, "Concurrent deployment detected; manual recovery required")
            rel.deploy_version(cf, a["expected_active"], "Rollback unsuccessful Worker recovery")
        print("::error::Worker recovery failed; previous version confirmed active.")
        raise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--artifact", required=True)
    parser.add_argument("--apply", action="store_true")
    args = parser.parse_args()
    a = approval()
    manifest, payload = u.candidate(args.artifact, a["candidate_sha"], a["zip_sha256"])
    check(manifest.get("worker_sha256") == a["worker_sha256"]
          and manifest.get("pages_sha256") == a["pages_sha256"]
          and manifest.get("auth_provider") == "supabase", "Approved artifact digest differs")
    if args.apply:
        check(os.environ.get("CLOUDFLARE_ACCOUNT_ID") == rel.ACCOUNT, "Wrong or missing Cloudflare account")
        apply(rel.Cloudflare(os.environ.get("CLOUDFLARE_API_TOKEN")), a, payload)
    else:
        print("Scoped owner approval and exact artifact validated; no provider writes.")


if __name__ == "__main__":
    main()
