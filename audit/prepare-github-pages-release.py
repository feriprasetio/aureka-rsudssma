"""Prepare the actual production static distribution for GitHub Pages."""
from pathlib import Path
import html
import re
import os

dist = Path("apps/web/dist")
index = dist / "index.html"
source = index.read_text(encoding="utf-8")
headers = (dist / "_headers").read_text(encoding="utf-8")
matches = re.findall(r"^  Content-Security-Policy: (.+)$", headers, re.M)
if len(matches) != 1:
    raise SystemExit("Expected one generated CSP")
policy = matches[0]
expected = "connect-src 'self' https://aureka-github-auth.feri-prasetio.workers.dev"
provider = os.environ.get("AUREKA_AUTH_PROVIDER", "neon")
if provider == "neon":
    expected += " https://ep-bold-mode-bip987bx.neonauth.c-5.ap-southeast-1.aws.neon.tech"
elif provider != "supabase":
    raise SystemExit("Unknown authentication provider")
expected += ";"
if expected not in policy or source.count("<head>") != 1:
    raise SystemExit("Incorrect production CSP")
if '<script type="module" src="./managed-auth.js"></script>' not in source or not (dist / "managed-auth.js").stat().st_size:
    raise SystemExit("Managed Auth bundle missing")
if "/aureka-rsudssma/" not in source:
    raise SystemExit("Wrong GitHub Pages base path")
if any((dist / name).exists() for name in ("login-review.html", "login-review.css")):
    raise SystemExit("Obsolete login artifact")
# GitHub Pages cannot apply Cloudflare HTTP headers or run its service worker.
# The managed panel refuses framed authentication; the meta policy enforces
# supported directives. Auth calls target the canonical API, never this host.
policy = policy.replace("frame-ancestors 'none'; ", "")
policy = policy.replace("connect-src 'self'", "connect-src https://feriprasetio.github.io/aureka-rsudssma/")
tag = '<meta http-equiv="Content-Security-Policy" content="' + html.escape(policy, quote=True) + '">'
index.write_text(source.replace("<head>", "<head>\n  " + tag + '\n  <meta name="referrer" content="no-referrer">', 1), encoding="utf-8")
for name in ("_worker.js", "_routes.json", "_headers", ".trunk-lock"):
    file = dist / name
    if file.is_symlink() or (file.exists() and not file.is_file()):
        raise SystemExit("Unexpected output type: " + name)
    file.unlink(missing_ok=True)
allowed = {".html", ".js", ".css", ".wasm", ".glb", ".svg", ".png", ".webp", ".webm", ".ico", ".woff", ".woff2"}
for file in dist.rglob("*"):
    if file.is_symlink():
        raise SystemExit(f"Unexpected symlink: {file}")
    if file == dist / "manifest.webmanifest":
        if file.read_bytes() != Path("apps/web/manifest.webmanifest").read_bytes():
            raise SystemExit("Unexpected manifest")
        continue
    if file == dist / "risk-register-2026.json":
        if file.read_bytes() != Path("apps/web/risk-register-2026.json").read_bytes():
            raise SystemExit("Unexpected risk register dataset")
        continue
    if file.is_file() and file.suffix.lower() not in allowed:
        raise SystemExit(f"Unexpected static asset: {file}")
(dist / ".nojekyll").touch()
