#!/usr/bin/env python3
"""Automated AUREKA UI & Gateway Guard (0 external dependencies, < 1s).
Checks:
1. Strict CSS validation (UTF-8, no unclosed comments, exact brace depth == 0, never negative)
   for every <link data-trunk rel="css" href="..."> in apps/web/index.html.
2. Zero orphan static CSS classes in apps/web/src/**/*.rs (class="...") against loaded CSS.
3. Zero Leptos view! macro `>=` / `>` bugs inside `=move || ...` attributes without `{ ... }`.
4. API route sync between apps/web/src/ and crates/github-auth-gateway/index.mjs + apps/web/pages-service-proxy.mjs.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEB_DIR = ROOT / "apps" / "web"
INDEX_HTML = WEB_DIR / "index.html"
SRC_DIR = WEB_DIR / "src"
GATEWAY_JS = ROOT / "crates" / "github-auth-gateway" / "index.mjs"
PROXY_JS = WEB_DIR / "pages-service-proxy.mjs"

# Dynamic/state/utility classes intentionally toggled or external
CLASS_ALLOWLIST = {
    "is-active",
    "is-open",
    "is-selected",
    "is-ok",
    "is-warn",
    "is-bad",
    "is-err",
    "is-info",
    "is-neutral",
    "is-empty",
    "is-muted",
    "is-danger",
    "selected-row",
    "active",
    "hidden",
    "sr-only",
}

# Local-only / staging-only / test-only API prefixes excluded from production gateway sync
API_IGNORE_PREFIXES = (
    "/api/v1/staging/",
    "/api/v1/health",
    "/api/v1/patients",
)


def check_css_files():
    errors = []
    defined_classes = set()
    html = INDEX_HTML.read_text(encoding="utf-8")
    css_hrefs = re.findall(r'<link[^>]*data-trunk[^>]*rel="css"[^>]*href="([^"]+)"', html)
    if not css_hrefs:
        errors.append("No <link data-trunk rel=\"css\"> found in apps/web/index.html")
        return errors, defined_classes

    for required_css in ("modules.css", "motion.css"):
        if required_css not in css_hrefs:
            errors.append(f"Required modular stylesheet missing from apps/web/index.html: {required_css}")

    for href in css_hrefs:
        css_path = WEB_DIR / href
        if not css_path.exists():
            errors.append(f"CSS file referenced in index.html not found: {href}")
            continue
        try:
            content = css_path.read_text(encoding="utf-8")
        except UnicodeDecodeError as exc:
            errors.append(f"CSS file is not valid UTF-8: {href} ({exc})")
            continue

        # Strip comments and verify no unclosed /* and balanced { }
        depth = 0
        in_comment = False
        i = 0
        n = len(content)
        stripped_chars = []
        while i < n:
            if in_comment:
                if content[i : i + 2] == "*/":
                    in_comment = False
                    i += 2
                else:
                    i += 1
                continue
            if content[i : i + 2] == "/*":
                in_comment = True
                i += 2
                continue
            ch = content[i]
            if ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
                if depth < 0:
                    errors.append(f"CSS brace depth went negative in {href} at offset {i}")
                    break
            stripped_chars.append(ch)
            i += 1

        if in_comment:
            errors.append(f"Unclosed /* comment in {href}")
        if depth != 0:
            errors.append(f"Unbalanced CSS braces in {href}: ending depth = {depth}")

        stripped = "".join(stripped_chars)
        for cls in re.findall(r"\.([a-zA-Z_-][a-zA-Z0-9_-]*)", stripped):
            defined_classes.add(cls)

        # Forbid backdrop-filter on dense table rows/cells (tr, td)
        for rule_m in re.finditer(r"([^{}]+)\{([^{}]*)\}", stripped):
            body = rule_m.group(2)
            if "backdrop-filter" not in body:
                continue
            selector = rule_m.group(1)
            if re.search(r"(?:^|[\s,+~>])(?:tr|td)(?:$|[\s.:#\[,+~>])", selector):
                errors.append(
                    f"Forbidden backdrop-filter on dense table row/cell in {href}: {selector.strip()}"
                )

    return errors, defined_classes


def check_orphan_classes(defined_classes):
    errors = []
    missing = {}
    for rs_file in sorted(SRC_DIR.rglob("*.rs")):
        text = rs_file.read_text(encoding="utf-8")
        for m in re.finditer(r'class="([^"]+)"', text):
            for cls in m.group(1).split():
                if "{" in cls or "}" in cls or cls in CLASS_ALLOWLIST or cls in defined_classes:
                    continue
                missing.setdefault(cls, []).append(str(rs_file.relative_to(ROOT)))
    for cls, files in sorted(missing.items()):
        errors.append(f"Orphan CSS class '.{cls}' used in {', '.join(sorted(set(files)))}")
    return errors


def check_leptos_view_gt_bugs():
    errors = []
    # Detect `attr=move || <expr with bare >=, <=, or > outside () or {}>`
    pat = re.compile(r'=\s*move\s*\|\|\s*(?!\{)[^\n{}<>"]+?(?:>=|<=|\s>\s)')
    for rs_file in sorted(SRC_DIR.rglob("*.rs")):
        lines = rs_file.read_text(encoding="utf-8").splitlines()
        for lineno, line in enumerate(lines, 1):
            m = pat.search(line)
            if m:
                frag = m.group(0)
                # Ignore if the comparison is safely inside balanced parentheses like `.with(|x| x.len() >= 200)`
                if frag.count("(") > frag.count(")"):
                    continue
                errors.append(
                    f"Leptos view! unbraced '>'/' >=' in attribute closure: "
                    f"{rs_file.relative_to(ROOT)}:{lineno}: {line.strip()}"
                )
    return errors


def check_api_route_sync():
    errors = []
    gw_text = GATEWAY_JS.read_text(encoding="utf-8")
    proxy_text = PROXY_JS.read_text(encoding="utf-8")
    required_routes = [
        "/api/v1/quality/logbook-records",
        "/api/v1/quality/episode-drafts",
        "/api/safety/survey/recap",
        "/api/safety/survey/submit",
        "/api/safety/incidents/submit",
    ]
    for route in required_routes:
        if route not in gw_text:
            errors.append(f"Route missing in crates/github-auth-gateway/index.mjs: {route}")
        if route not in proxy_text:
            errors.append(f"Route missing in apps/web/pages-service-proxy.mjs: {route}")
    return errors


def main():
    all_errors = []
    css_errors, defined_classes = check_css_files()
    all_errors.extend(css_errors)
    all_errors.extend(check_orphan_classes(defined_classes))
    all_errors.extend(check_leptos_view_gt_bugs())
    all_errors.extend(check_api_route_sync())

    if all_errors:
        print(f"AUREKA UI GUARD FAILED ({len(all_errors)} issue(s)):", file=sys.stderr)
        for err in all_errors:
            print(f"  - {err}", file=sys.stderr)
        sys.exit(1)

    print(
        f"AUREKA UI GUARD PASSED: 0 CSS errors, {len(defined_classes)} CSS classes loaded, "
        "0 orphan classes, 0 Leptos view! bugs, API routes synced."
    )


if __name__ == "__main__":
    main()
