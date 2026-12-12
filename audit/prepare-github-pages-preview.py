"""Prepare the public GitHub Pages artifact without production credentials."""
from pathlib import Path
import html
import os
import re

dist = Path("apps/web/dist")
for prohibited in ("managed-auth.js", "_worker.js", "_routes.json"):
    if (dist / prohibited).exists():
        raise SystemExit("Live integration artifact prohibited in public preview: " + prohibited)
index = dist / "index.html"
source = index.read_text(encoding="utf-8")
headers = (dist / "_headers").read_text(encoding="utf-8")
matches = re.findall(r"^  Content-Security-Policy: (.+)$", headers, re.M)
if len(matches) != 1:
    raise SystemExit("Expected exactly one generated CSP")
policy = matches[0]
worker_origin = "https://aureka-rsudssma.feri-prasetio.workers.dev"
api_origin = os.environ.get("AUREKA_API_ORIGIN", "")
if api_origin not in ("", worker_origin):
    raise SystemExit("Unexpected GitHub Pages API origin")
expected_connect = "connect-src 'self'" + (" " + api_origin if api_origin else "") + ";"
if expected_connect not in policy:
    raise SystemExit("Unexpected generated connect-src")
# GitHub Pages does not implement Cloudflare _headers. Enforce the supported
# CSP directives in an early meta tag; frame-ancestors requires an HTTP header.
policy = policy.replace("frame-ancestors 'none'; ", "")
policy = policy.replace(expected_connect, "connect-src https://feriprasetio.github.io/aureka-rsudssma/" + (" " + api_origin if api_origin else "") + ";")
if "managed-auth.js" in source or source.count("<head>") != 1 or source.count("<body>") != 1:
    raise SystemExit("Unexpected HTML document structure")
tag = '<meta http-equiv="Content-Security-Policy" content="' + html.escape(policy, quote=True) + '">'
source = source.replace("<head>", "<head>\n  " + tag + '\n  <meta name="referrer" content="no-referrer">', 1)
if not re.search(r'<meta\s+name="robots"\s+content="noindex, nofollow"', source):
    raise SystemExit("Missing noindex")
if "/aureka-rsudssma/" not in source:
    raise SystemExit("Missing GitHub Pages project base path")
index.write_text(source, encoding="utf-8")
# Remove Trunk's internal build lock, not a runtime asset. Never publish it.
lock = dist / ".trunk-lock"
if lock.is_symlink() or (lock.exists() and not lock.is_file()):
    raise SystemExit("Unexpected Trunk lock type")
lock.unlink(missing_ok=True)
# Publish only explicit frontend static assets. Refuse unexpected output.
allowed = {".html", ".js", ".css", ".wasm", ".glb", ".svg", ".png", ".webp", ".ico", ".woff", ".woff2"}
for file in dist.rglob("*"):
    if file.is_symlink():
        raise SystemExit(f"Unexpected symlink: {file}")
    if file.is_file() and file.name != "_headers" and file.suffix.lower() not in allowed:
        raise SystemExit(f"Unexpected public artifact file: {file}")
(dist / "_headers").unlink()
(dist / ".nojekyll").touch()
