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
# GitHub Pages is the owner-approved static UI review surface. Derive the
# login layout from the actual Worker template, but publish NO credential form,
# script, provider token, or auth transport. The production form is unchanged.
portal = Path("crates/aureka-worker/src/staff_portal")
login_template = (portal / "index.html").read_text(encoding="utf-8")
card = re.search(r'<main class="authArctic authArcticEntry">.*?</main>', login_template, re.S)
login = re.search(r'<form id="login"[^>]*>(.*?)</form>', login_template, re.S)
if not card or not login:
    raise SystemExit("Staff login template structure changed")
# Use only the reviewed visible sign-in controls; no actual form or submission.
body = login.group(1)
body = body.replace('>Email</label>', '>Username atau email</label>')
body = body.replace('type="email"', 'type="text"').replace('placeholder="Masukkan email"', 'placeholder="Masukkan username atau email"')
body = body.replace('class="authArcticForgot" hidden disabled', 'class="authArcticForgot" disabled')
# Registration remains disabled on the public visual-only artifact.
body = body.replace('id="registration-entry" class="authArcticSwitch" hidden', 'id="registration-entry" class="authArcticSwitch"')
body = body.replace('type="submit"', 'type="button"')
# The original normal login state only shows resend after a verification error.
body = re.sub(r'<button id="verify-email"[^>]*>.*?</button>', '', body, flags=re.S)
body = re.sub(r'<p id="registration-note">.*?</p>', '', body, flags=re.S)
# Refuse to ship any editable control. Remove name and autocomplete hints.
body = re.sub(r' autocomplete="[^"]*"', ' autocomplete="off"', body)
body = re.sub(r'(<input\b[^>]*)(>)', lambda m: m[1] + ('' if re.search(r'\bdisabled\b', m[1]) else ' disabled') + m[2], body)
body = re.sub(r'(<button\b[^>]*)(>)', lambda m: m[1] + ('' if re.search(r'\bdisabled\b', m[1]) else ' disabled') + m[2], body)
header = re.search(r'<header class="authArcticTopbar">.*?</header>', card.group(), re.S)
if not header:
    raise SystemExit("Staff login header changed")
header_html = header.group().replace('https://feriprasetio.github.io/aureka-rsudssma/logo-aureka-v2.svg', './logo-aureka-v2.svg')
if 'https://' in header_html or '<script' in body.lower() or '<form' in body.lower():
    raise SystemExit("Unsafe visual review template")
review_policy = "default-src 'none'; style-src 'self'; img-src 'self'; font-src data:; connect-src 'none'; form-action 'none'; base-uri 'none'; object-src 'none'"
review = (
    '<!doctype html><html lang="id" data-skin="arktik" data-theme="alkadrie"><head>'
    '<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">'
    '<meta name="robots" content="noindex,nofollow"><meta name="referrer" content="no-referrer">'
    '<meta http-equiv="Content-Security-Policy" content="' + html.escape(review_policy, quote=True) + '">'
    '<title>Pratinjau tampilan masuk AUREKA</title><link rel="stylesheet" href="./login-review.css">'
    '</head><body><main class="authArctic authArcticEntry">' + header_html +
    '<div class="authArcticShell authArcticShellSingle"><section class="authArcticCard" aria-labelledby="heading">'
    '<div id="login-review" class="authArcticForm" aria-describedby="review-notice">'
    '<div class="authArcticFormIntro"><h1 id="heading">Masuk ke AUREKA</h1>'
    '<p>Gunakan username atau email terdaftar.</p></div>' + body +
    '</div></section></div>'
    '<p id="review-notice" class="authArcticNotice" role="status">Pratinjau tampilan saja. Tidak menerima username atau kata sandi asli.</p>'
    '<a class="authArcticBack authArcticEntryHome" href="./">'
    '<svg aria-hidden="true" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 18l-6-6 6-6"/></svg> Kembali ke halaman utama</a>'
    '</main></body></html>'
)
(dist / "login-review.html").write_text(review, encoding="utf-8")
(dist / "login-review.css").write_text(
    Path("apps/web/typography.css").read_text(encoding="utf-8") + "\n" +
    (portal / "index.css").read_text(encoding="utf-8"), encoding="utf-8"
)

# Separate provider-only candidate; keep the Arctic visual review inert and the production portal gated.
for name in ("supabase-login.html", "supabase-login.js"):
    (dist / name).write_bytes((Path("apps/web") / name).read_bytes())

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
    # Permit only the reviewed root manifest, not arbitrary manifest files.
    # The launcher PNGs are verified by build-pages-preview.sh.
    if file == dist / "manifest.webmanifest":
        if not file.is_file() or file.read_bytes() != Path("apps/web/manifest.webmanifest").read_bytes():
            raise SystemExit("Unexpected public PWA manifest content")
        continue
    if file.is_file() and file.name != "_headers" and file.suffix.lower() not in allowed:
        raise SystemExit(f"Unexpected public artifact file: {file}")
(dist / "_headers").unlink()
(dist / ".nojekyll").touch()
