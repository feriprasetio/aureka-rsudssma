"""Pin the exact inline module emitted by the production Trunk build."""

import base64
import hashlib
import json
import os
import re
import subprocess
from html.parser import HTMLParser
from pathlib import Path


class InlineScripts(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=False)
        self.active = False
        self.scripts = []

    def handle_starttag(self, tag, attrs):
        if tag == "script" and "src" not in dict(attrs):
            if dict(attrs).get("type") != "module":
                raise ValueError("Unexpected inline script in Trunk output")
            self.active = True
            self.scripts.append("")

    def handle_data(self, data):
        if self.active:
            self.scripts[-1] += data

    def handle_endtag(self, tag):
        if tag == "script":
            self.active = False


if os.environ["TRUNK_PROFILE"] == "release":
    output = Path(os.environ["TRUNK_STAGING_DIR"])
    parser = InlineScripts()
    html_source = (output / "index.html").read_text(encoding="utf-8")
    parser.feed(html_source)
    if len(parser.scripts) != 1 or "TrunkApplicationStarted" not in parser.scripts[0]:
        raise SystemExit("Expected exactly one Trunk bootstrap module")
    css_link = re.compile(r"<link\b[^>]*\brel=\"stylesheet\"[^>]*>")
    css_name = re.compile(r"href=\"((?:/aureka-rsudssma)?)/((?:nara-hybrid|palette|tokens|base|shell|modules|nara|typography|motion)-[0-9a-f]{1,16}\.css)\"")
    links = list(css_link.finditer(html_source))
    runs, current, previous_end = [], [], None
    for link in links:
        match = css_name.search(link.group(0))
        if not match or not (output / match[2]).is_file():
            previous_end = None
            current = []
            continue
        if current and html_source[previous_end:link.start()].strip():
            current = []
        if not current:
            runs.append(current)
        current.append((link, match[2]))
        previous_end = link.end()
    groups = [("bundle-core", {"nara-hybrid", "palette", "tokens", "base"}), ("bundle-app", {"shell", "modules", "nara", "typography", "motion"})]
    edits = []
    for label, members in groups:
        for run in runs:
            picked = [item for item in run if item[1].rsplit("-", 1)[0] in members]
            if len(picked) < 2:
                continue
            merged = "\n".join((output / name).read_text(encoding="utf-8") for _, name in picked)
            fingerprint = hashlib.sha256(merged.encode()).hexdigest()[:16]
            bundle = f"{label}-{fingerprint}.css"
            (output / bundle).write_text(merged, encoding="utf-8")
            first, last = picked[0][0], picked[-1][0]
            edits.append((first.start(), last.end(), f'<link rel="stylesheet" href="{css_name.search(first.group(0))[1]}/{bundle}">'))
            for _, name in picked:
                (output / name).unlink()
            break
    for start, end, text in sorted(edits, reverse=True):
        html_source = html_source[:start] + text + html_source[end:]
    (output / "index.html").write_text(html_source, encoding="utf-8")
    digest = base64.b64encode(hashlib.sha256(parser.scripts[0].encode()).digest()).decode()
    api_origin = os.environ.get("AUREKA_API_ORIGIN", "")
    if api_origin and not re.fullmatch(r"https://[a-z0-9.-]+\.[a-z0-9.-]+", api_origin):
        raise SystemExit("AUREKA_API_ORIGIN must be one explicit HTTPS origin")
    neon_url = os.environ.get("AUREKA_NEON_AUTH_URL", "")
    auth_provider = os.environ.get("AUREKA_AUTH_PROVIDER", "neon")
    if auth_provider != "neon":
        raise SystemExit("AUREKA_AUTH_PROVIDER must be neon")
    connect_origins = [api_origin] if api_origin else []
    if neon_url:
        neon = re.fullmatch(r"(https://[a-z0-9][a-z0-9.-]*[.]neon[.]tech)/(?:neondb|aureka_identity)/auth", neon_url)
        if not neon or not api_origin:
            raise SystemExit("Managed Auth requires a Neon Auth URL and HTTPS Worker origin")
        connect_origins.append(neon[1])
        if os.environ.get("AUREKA_VERIFY_PAGES_CSP") != "1":
            npm_dir = Path(__file__).resolve().parent / "managed-auth"
            subprocess.run(["npm", "ci", "--ignore-scripts"], cwd=npm_dir, check=True)
            subprocess.run(
                ["npm", "exec", "--", "esbuild", "panel.js", "--bundle", "--format=esm",
                 "--platform=browser", "--minify", f"--outfile={output.resolve() / 'managed-auth.js'}",
                 f"--define:AUREKA_NEON_AUTH_URL={json.dumps(neon_url)}",
                 f"--define:AUREKA_API_ORIGIN={json.dumps(api_origin)}"],
                cwd=npm_dir, check=True,
            )
            index = output / "index.html"
            html = index.read_text(encoding="utf-8")
            loader = '<script type="module" src="./managed-auth.js"></script>'
            if html.count("</body>") != 1:
                raise SystemExit("Expected one closing body tag")
            index.write_text(html.replace("</body>", loader + "</body>"), encoding="utf-8")
    connect = "connect-src 'self'" + "".join(f" {origin}" for origin in connect_origins) + "; "
    policy = (
        "default-src 'none'; "
        f"script-src 'self' 'wasm-unsafe-eval' 'sha256-{digest}'; "
        "style-src 'self'; style-src-attr 'unsafe-inline'; "
        f"{connect}img-src 'self' data:; media-src 'self'; font-src 'self' data:; "
        "manifest-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'; object-src 'none'"
    )
    headers = output / "_headers"
    with headers.open("a", encoding="utf-8") as file:
        file.write(f"  Content-Security-Policy: {policy}\n")

        # Only exact, content-fingerprinted public build assets are immutable.
        # Trunk 0.22.1 formats its u64 SeaHasher with {hash:x} (no zero padding).
        # Derive exact paths from the same HTML during header verification; never cache APIs.
        fingerprints = sorted(set(re.findall(
            r"""["'](?:/aureka-rsudssma)?/((?:aureka-web-[0-9a-f]{1,16}(?:_bg\.wasm|\.js)|(?:style|bundle-core|bundle-app|nara-hybrid|palette|typography|tokens|base|shell|modules|nara|motion)-[0-9a-f]{1,16}\.css))["']""",
            html_source,
        )))
        if not any(name.endswith(".wasm") for name in fingerprints):
            raise SystemExit("Missing fingerprinted WASM preload")
        if (output / "plus-jakarta-sans.woff2").is_file():
            fingerprints.append("plus-jakarta-sans.woff2")
        for name in fingerprints:
            file.write(f"\n/{name}\n  Cache-Control: public, max-age=31536000, immutable\n")
        for name in ("/", "/index.html", "/theme-init.js", "/workspace-shell.js", "/staff-excel-importer.js", "/managed-auth.js", "/models/nara-tengkawang-portrait.webp", "/models/nara-loops/nara_idle.webm", "/models/nara-loops/nara_thinking.webm", "/models/nara-loops/nara_drafting.webm", "/models/nara-loops/nara_happy.webm", "/models/nara-loops/nara_poster.png", "/typography-license.html", "/doc-print-sk.css", "/doc-print-spo.css", "/manifest.webmanifest", "/icon-192.png", "/icon-512.png"):
            file.write(f"\n{name}\n  Cache-Control: no-cache, must-revalidate\n")
