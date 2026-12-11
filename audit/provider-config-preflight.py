"""Read-only comparison of a sanitized Cloudflare/Neon preflight snapshot.

Input contains logical names and booleans only. This checker cannot deploy, open
connections, verify a live readback, or turn a release gate green. An operator
must independently establish that input came from the intended account/branch.
"""
import json
import sys

ROLES = {
    "HYPERDRIVE": "aureka_readiness_runtime",
    "AUTH_HYPERDRIVE": "aureka_native_auth_runtime",
    "NARA_HYPERDRIVE": "aureka_nara_runtime",
    "CALCULATOR_HYPERDRIVE": "aureka_calculator_runtime",
    "PUBLIC_FEED_HYPERDRIVE": "aureka_public_feed_runtime",
    "DOCUMENT_HYPERDRIVE": "aureka_document_ingest_runtime",
}
PROVIDERS = "gemini,nvidia,deepseek,groq,llm7"
SECRET_NAMES = {name.upper() + "_API_KEY" for name in PROVIDERS.split(",")}


def findings(s):
    pages, worker, neon = (s.get(key, {}) for key in ("pages", "worker", "neon"))
    checks = {
        "CF-03": worker.get("approved_https_origin_verified") is True,
        "CF-04": pages.get("production_branch") == "main"
        and pages.get("verified_production_artifact") is True,
        "CF-07": worker.get("provider_order") == PROVIDERS
        and SECRET_NAMES.issubset(worker.get("secret_names", [])),
        "DB-10": worker.get("readiness_connection_verified") is True,
    }
    bindings = worker.get("hyperdrive_bindings", {})
    configs = s.get("hyperdrive_configs", {})
    for binding, role in ROLES.items():
        # Config references are aliases in the input, not provider resource IDs.
        ref = bindings.get(binding)
        config = configs.get(ref, {}) if isinstance(ref, str) else {}
        privilege = neon.get(role, {})
        checks["CF-01/" + binding] = (
            isinstance(ref, str)
            and list(bindings.values()).count(ref) == 1
            and config.get("role") == role
            and config.get("caching_disabled") is True
            and config.get("validated_tls") is True
            and privilege.get("login") is True
            and privilege.get("connect") is True
            and privilege.get("elevated") is False
        )
    return checks


def main():
    try:
        snapshot = json.load(sys.stdin)
        checks = findings(snapshot)
    except (ValueError, AttributeError, TypeError):
        print("Invalid sanitized preflight snapshot", file=sys.stderr)
        return 2
    print(json.dumps({
        "verified_by_this_tool": False,
        "release_authorization": False,
        "checks": {key: "CONFIG_MATCH" if ok else "BLOCKED_OR_UNVERIFIED"
                   for key, ok in checks.items()},
    }, indent=2))
    return 0 if all(checks.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
