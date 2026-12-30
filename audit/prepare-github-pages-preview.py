"""Prepare the public GitHub Pages artifact without production credentials."""
from pathlib import Path
import html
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
if not re.search(r"(?:^|;\s*)connect-src 'self';", policy):
    raise SystemExit("Unexpected API origin in public preview")
# GitHub Pages does not implement Cloudflare _headers. Enforce the supported
# CSP directives in an early meta tag; frame-ancestors requires an HTTP header.
policy = policy.replace("frame-ancestors 'none'; ", "")
policy = policy.replace("connect-src 'self';", "connect-src https://feriprasetio.github.io/aureka-rsudssma/;")
if "managed-auth.js" in source or source.count("<head>") != 1 or source.count("<body>") != 1:
    raise SystemExit("Unexpected HTML document structure")
tag = '<meta http-equiv="Content-Security-Policy" content="' + html.escape(policy, quote=True) + '">'
source = source.replace("<head>", "<head>\n  " + tag + '\n  <meta name="referrer" content="no-referrer">', 1)
if not re.search(r'<meta\s+name="robots"\s+content="noindex, nofollow"', source):
    raise SystemExit("Missing noindex")
if "/aureka-rsudssma/" not in source:
    raise SystemExit("Missing GitHub Pages project base path")
index.write_text(source, encoding="utf-8")
# The public information site must not publish a dummy login page.
for prohibited in ("login-review.html", "login-review.css"):
    if (dist / prohibited).exists():
        raise SystemExit("Obsolete login preview artifact: " + prohibited)

# Remove Trunk's internal build lock, not a runtime asset. Never publish it.
lock = dist / ".trunk-lock"
if lock.is_symlink() or (lock.exists() and not lock.is_file()):
    raise SystemExit("Unexpected Trunk lock type")
lock.unlink(missing_ok=True)
# Publish only explicit frontend static assets. Refuse unexpected output.
allowed = {".html", ".js", ".css", ".wasm", ".glb", ".svg", ".png", ".webp", ".webm", ".ico", ".woff", ".woff2"}
for file in dist.rglob("*"):
    if file.is_symlink():
        raise SystemExit(f"Unexpected symlink: {file}")
    # Permit only the reviewed root manifest, not arbitrary manifest files.
    # The launcher PNGs are verified by build-pages-preview.sh.
    if file == dist / "manifest.webmanifest":
        if not file.is_file() or file.read_bytes() != Path("apps/web/manifest.webmanifest").read_bytes():
            raise SystemExit("Unexpected public PWA manifest content")
        continue
    if file == dist / "risk-register-2026.json":
        if not file.is_file() or file.read_bytes() != Path("apps/web/risk-register-2026.json").read_bytes():
            raise SystemExit("Unexpected risk register dataset content")
        continue
    if file.is_file() and file.name != "_headers" and file.suffix.lower() not in allowed:
        raise SystemExit(f"Unexpected public artifact file: {file}")
(dist / "_headers").unlink()
(dist / ".nojekyll").touch()
