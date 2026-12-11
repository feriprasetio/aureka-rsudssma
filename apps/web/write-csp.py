"""Pin the exact inline module emitted by the production Trunk build."""

import base64
import hashlib
import os
import re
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
    parser.feed((output / "index.html").read_text(encoding="utf-8"))
    if len(parser.scripts) != 1 or "TrunkApplicationStarted" not in parser.scripts[0]:
        raise SystemExit("Expected exactly one Trunk bootstrap module")
    digest = base64.b64encode(hashlib.sha256(parser.scripts[0].encode()).digest()).decode()
    api_origin = os.environ.get("AUREKA_API_ORIGIN", "")
    if api_origin and not re.fullmatch(r"https://[a-z0-9.-]+\.[a-z0-9.-]+", api_origin):
        raise SystemExit("AUREKA_API_ORIGIN must be one explicit HTTPS origin")
    connect = "connect-src 'self'" + (f" {api_origin}" if api_origin else "") + "; "
    policy = (
        "default-src 'none'; "
        f"script-src 'self' 'wasm-unsafe-eval' 'sha256-{digest}'; "
        "style-src 'self'; style-src-attr 'unsafe-inline'; "
        f"{connect}img-src 'self' data:; "
        "base-uri 'none'; frame-ancestors 'none'; form-action 'none'; object-src 'none'"
    )
    headers = output / "_headers"
    with headers.open("a", encoding="utf-8") as file:
        file.write(f"  Content-Security-Policy: {policy}\n")
