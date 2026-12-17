#!/usr/bin/env python3
"""Check integration endpoints and Worker settings without changing live state."""

import json
import os
import re
import sys
from urllib.error import URLError
from urllib.request import HTTPRedirectHandler, Request, build_opener


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, request, response, code, message, headers, new_url):
        return None


def get(url, headers=None):
    if not url.startswith("https://"):
        raise ValueError("HTTPS required")
    with build_opener(NoRedirect()).open(Request(url, headers=headers or {}), timeout=15) as response:
        return response.read(1024 * 1024)


def cloudflare():
    account = os.environ["CLOUDFLARE_ACCOUNT_ID"]
    script = os.environ.get("AUREKA_WORKER_NAME", "aureka-rsudssma")
    if not re.fullmatch(r"[a-fA-F0-9]{32}", account) or not re.fullmatch(r"[a-zA-Z0-9_-]+", script):
        raise ValueError("Invalid account or script identifier")
    url = f"https://api.cloudflare.com/client/v4/accounts/{account}/workers/scripts/{script}/settings"
    data = json.loads(get(url, {"Authorization": "Bearer " + os.environ["CLOUDFLARE_API_TOKEN_READONLY"]}))
    if data.get("success") is not True:
        raise ValueError("Cloudflare settings unavailable")
    settings = data["result"]
    bindings = {binding["name"] for binding in settings.get("bindings", [])}
    observability = settings.get("observability") or {}
    logs = observability.get("logs") or {}
    return {
        "cloudflare.fetch_redirect_error": "fetch_redirect_error" in (settings.get("compatibility_flags") or []),
        "cloudflare.managed_auth_hyperdrive": "MANAGED_AUTH_HYPERDRIVE" in bindings,
        "cloudflare.auth_rate_limiter": "FIREBASE_AUTH_RATE_LIMITER" in bindings,
        "cloudflare.logs": logs.get("enabled", observability.get("enabled")) is True,
    }


def neon():
    url = os.environ["AUREKA_NEON_AUTH_URL"].rstrip("/") + "/.well-known/jwks.json"
    keys = json.loads(get(url)).get("keys")
    return {"neon_auth.jwks": isinstance(keys, list) and bool(keys)}


def supabase():
    url = os.environ["AUREKA_SUPABASE_URL"].rstrip("/") + "/auth/v1/health"
    get(url, {"apikey": os.environ["AUREKA_SUPABASE_PUBLISHABLE_KEY"]})
    return {"supabase.auth_health": True}


def pages():
    expected = os.environ["AUREKA_EXPECTED_PAGES_SHA"]
    if not re.fullmatch(r"[a-f0-9]{40}", expected):
        raise ValueError("Expected full Pages commit SHA")
    site = os.environ.get("AUREKA_PAGES_URL", "https://feriprasetio.github.io/aureka-rsudssma/")
    marker = get(site.rstrip("/") + "/aureka-build.txt", {"Cache-Control": "no-cache"})
    return {"pages.expected_build": marker.decode("ascii").strip() == expected}


def main():
    results = {}
    for check in (cloudflare, neon, supabase, pages):
        try:
            results.update(check())
        except (KeyError, TypeError, AttributeError, ValueError, URLError, OSError):
            # Exception strings can contain endpoints, request metadata or response content.
            results[check.__name__] = False
    print(json.dumps(results, indent=2))
    return 0 if all(results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
