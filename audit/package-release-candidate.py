"""Capture exact build files for review. Does not deploy or authorize release."""
import argparse
import hashlib
import html
import json
import re
import subprocess
import tarfile
from pathlib import Path

GITHUB_PORTAL_ORIGIN = "https://aureka-rsudssma-staff.feri-prasetio.workers.dev"
GITHUB_STATIC_CSP = "connect-src https://feriprasetio.github.io/aureka-rsudssma/;"
SHA = re.compile(r"[0-9a-f]{40}")
ORIGIN = re.compile(r"https://(?:[a-z0-9]+(?:-[a-z0-9]+)*\.)+[a-z]{2,63}")


def git(root, *args):
    return subprocess.check_output(["git", "-C", str(root), *args], text=True).strip()


def files(root):
    if not root.is_dir() or root.is_symlink():
        raise ValueError("Build directory must be a real directory")
    result = []
    for path in sorted(root.rglob("*"), key=lambda p: p.relative_to(root).as_posix()):
        name = path.relative_to(root).as_posix()
        # Build tools can leave internal dotfiles/dirs. Keep them outside the
        # reviewed payload; production dotpaths need a separate explicit rule.
        if any(part.startswith(".") for part in Path(name).parts):
            continue
        if path.is_symlink():
            raise ValueError("Unexpected symlink in distribution")
        if path.is_file():
            if path.stat().st_size > 25 * 1024 * 1024:
                raise ValueError("Distribution entry exceeds 25 MiB")
            result.append((name, path))
        elif not path.is_dir():
            raise ValueError("Non-regular distribution entry")
    return result


def validate(pages, worker, origin, neon_auth_url="", supabase_managed=False):
    if not ORIGIN.fullmatch(origin):
        raise ValueError("Expected one HTTPS API hostname; no path, credentials, port or query")
    p, w = dict(pages), dict(worker)
    if not {"index.html", "_headers"} <= p.keys() or "index.js" not in w:
        raise ValueError("Missing Pages or Worker entrypoint")
    if any(p[k].stat().st_size == 0 for k in ("index.html", "_headers")) or w["index.js"].stat().st_size == 0:
        raise ValueError("Empty entrypoint")
    csp = [line.strip() for line in p["_headers"].read_text().splitlines()
           if line.strip().lower().startswith("content-security-policy:")]
    match = re.search(r"(?:^|[; ]+)connect-src ([^;]+);", csp[0]) if len(csp) == 1 else None
    expected_origins = ["'self'", origin]
    auth_loader = '<script type="module" src="./managed-auth.js"></script>'
    html = p["index.html"].read_text(encoding="utf-8")
    if supabase_managed:
        if origin != "https://aureka-rsudssma.pages.dev" or neon_auth_url:
            raise ValueError("Supabase candidate requires the exact same-origin Pages target")
        if ("managed-auth.js" not in p or not p["managed-auth.js"].stat().st_size
                or html.count(auth_loader) != 1
                or "/api/v1/managed/supabase-login" not in p["managed-auth.js"].read_text(encoding="utf-8")):
            raise ValueError("Supabase managed Auth bundle or loader missing")
    elif neon_auth_url:
        neon = re.fullmatch(
            r"(https://[a-z0-9][a-z0-9.-]*[.]neon[.]tech)/(?:neondb|aureka_identity)/auth",
            neon_auth_url,
        )
        if not neon or not ORIGIN.fullmatch(neon[1]):
            raise ValueError("Expected one explicit Neon Auth base URL")
        expected_origins.append(neon[1])
        if ("managed-auth.js" not in p or not p["managed-auth.js"].stat().st_size
                or html.count(auth_loader) != 1):
            raise ValueError("Managed Auth bundle or loader missing")
    elif "managed-auth.js" in p or auth_loader in html:
        raise ValueError("Unexpected Managed Auth bundle or loader")
    if not match or match.group(1).split() != expected_origins:
        raise ValueError("Pages CSP does not pin the selected API and Auth origins")
    same_origin = origin == "https://aureka-rsudssma.pages.dev"
    proxy_files = {"_worker.js", "_routes.json"}
    if same_origin:
        if not proxy_files <= p.keys() or not p["_worker.js"].stat().st_size:
            raise ValueError("Same-origin Pages proxy missing")
        routes = json.loads(p["_routes.json"].read_text(encoding="utf-8"))
        if routes != {"version": 1, "include": ["/api", "/api/*", "/functions/v1", "/functions/v1/*", "/healthz", "/readyz"], "exclude": []}:
            raise ValueError("Unexpected Pages service proxy routes")
    elif proxy_files & p.keys():
        raise ValueError("Unexpected Pages service proxy in separate-origin build")
    if not any(n.endswith(".wasm") and f.stat().st_size for n, f in pages):
        raise ValueError("Pages WASM missing")
    validate_worker(worker)


def validate_github_portal(pages, worker, origin, neon_auth_url=""):
    if origin != GITHUB_PORTAL_ORIGIN or neon_auth_url:
        raise ValueError("GitHub portal requires the exact dedicated Worker origin and no Neon Auth fixture")
    p = dict(pages)
    if "index.html" not in p or ".nojekyll" not in p or p[".nojekyll"].stat().st_size != 0:
        raise ValueError("Missing prepared GitHub Pages entrypoint")
    allowed = {".html", ".js", ".css", ".wasm", ".glb", ".svg", ".png", ".webp", ".ico", ".woff", ".woff2"}
    if any(name not in {".nojekyll", "manifest.webmanifest"} and Path(name).suffix.lower() not in allowed for name in p):
        raise ValueError("Non-static GitHub portal asset")
    if {"managed-auth.js", "_worker.js", "_routes.json", "_headers"} & p.keys():
        raise ValueError("Unexpected live integration in GitHub landing")
    source = p["index.html"].read_text(encoding="utf-8")
    policies = re.findall(r'<meta http-equiv="Content-Security-Policy" content="([^"]+)">', source)
    if len(policies) != 1 or GITHUB_STATIC_CSP not in html.unescape(policies[0]):
        raise ValueError("GitHub landing CSP is not project-scoped")
    if "managed-auth.js" in source or not any(n.endswith(".wasm") and f.stat().st_size for n, f in pages):
        raise ValueError("Invalid GitHub landing assets")
    validate_worker(worker)


def validate_worker(worker):
    w = dict(worker)
    if "index.js" not in w or w["index.js"].stat().st_size == 0:
        raise ValueError("Missing Worker entrypoint")
    # Wrangler's production entrypoint is build/index.js. The compatibility
    # shim is optional and not part of the canonical module graph.
    required_modules = ("index.js", "index_bg.wasm")
    if any(name not in w or w[name].stat().st_size == 0 for name in required_modules):
        raise ValueError("Worker entrypoint module graph incomplete")
    entry = w["index.js"].read_text(encoding="utf-8")
    if not re.search(r"""(?:from\s*|import\s*)['"]\./index_bg\.wasm['"]""", entry):
        raise ValueError("Worker entrypoint does not import canonical WASM module")
    wasm = [f.stat().st_size for n, f in worker if n.endswith(".wasm")]
    if not wasm or any(s == 0 for s in wasm) or sum(wasm) >= 3_000_000:
        raise ValueError("Worker WASM missing or too large")


def include_staff_portal(worker, root):
    portal = files(root)
    if {name for name, _ in portal} != {"worker.mjs", "wrangler.toml"}:
        raise ValueError("Unexpected staff portal deployment files")
    if any(name == "portal" or name.startswith("portal/") for name, _ in worker):
        raise ValueError("Staff portal archive collision")
    if any(path.stat().st_size == 0 for _, path in portal):
        raise ValueError("Empty staff portal deployment file")
    return sorted(worker + [("portal/" + name, path) for name, path in portal])


def snapshot(output, files_to_pack):
    with tarfile.open(output, "x", format=tarfile.PAX_FORMAT) as tar:
        for name, path in files_to_pack:
            info = tarfile.TarInfo(name)
            info.size = path.stat().st_size
            info.mode = 0o644
            with path.open("rb") as contents:
                tar.addfile(info, contents)
    with output.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def synthetic_origin(origin, neon_auth_url):
    # CI can use the real Pages origin with a synthetic Neon Auth host.
    return origin.endswith(".invalid") or neon_auth_url.startswith("https://fixture.neon.tech/")


def main():
    args = argparse.ArgumentParser(description=__doc__)
    for flag in ("root", "out"):
        args.add_argument("--" + flag, type=Path, required=True)
    args.add_argument("--sha", required=True)
    args.add_argument("--origin", required=True)
    args.add_argument("--neon-auth-url", default="")
    args.add_argument("--github-portal", action="store_true")
    args.add_argument("--supabase-managed", action="store_true")
    a = args.parse_args()
    if a.supabase_managed and a.github_portal:
        raise SystemExit("Supabase managed candidate must use Cloudflare Pages root")
    if not SHA.fullmatch(a.sha) or git(a.root, "rev-parse", "HEAD") != a.sha:
        raise SystemExit("Build revision does not match candidate")
    if git(a.root, "status", "--porcelain", "--untracked-files=no"):
        raise SystemExit("Tracked files changed during build")
    pages_root = a.root / "apps/web/dist"
    pages = files(pages_root)
    worker = files(a.root / "crates/aureka-worker/build")
    if a.github_portal:
        # Only the exact reviewed root PWA manifest may enter the archive.
        manifest = pages_root / "manifest.webmanifest"
        reviewed_manifest = a.root / "apps/web/manifest.webmanifest"
        if (manifest.exists() or reviewed_manifest.exists()) and (
            not manifest.is_file() or manifest.is_symlink()
            or manifest.read_bytes() != reviewed_manifest.read_bytes()
        ):
            raise ValueError("GitHub portal manifest differs from reviewed source")
        nojekyll = pages_root / ".nojekyll"
        if nojekyll.is_symlink() or not nojekyll.is_file():
            raise ValueError("GitHub Pages requires an exact .nojekyll marker")
        pages = sorted(pages + [(".nojekyll", nojekyll)])
        validate_github_portal(pages, worker, a.origin, a.neon_auth_url)
    else:
        validate(pages, worker, a.origin, a.neon_auth_url, a.supabase_managed)
    # Freeze the public gateway and its disabled-default deployment configuration
    # in the same reviewed worker.tar; deploy its entrypoint separately.
    worker = include_staff_portal(worker, a.root / "crates/aureka-worker/portal")
    if a.origin == "https://aureka-rsudssma.pages.dev":
        if (a.root / "apps/web/dist/_worker.js").read_bytes() != (a.root / "apps/web/pages-service-proxy.mjs").read_bytes():
            raise ValueError("Pages service proxy differs from reviewed source")
    a.out.mkdir(parents=True, exist_ok=False)
    manifest = {
        "candidate_sha": a.sha, "api_origin": a.origin, "release_authorization": False,
        "frontend_target": "github-pages" if a.github_portal else "cloudflare-pages",
        "synthetic_origin": synthetic_origin(a.origin, a.neon_auth_url),
        "neon_auth_url": a.neon_auth_url or None,
        **({"auth_provider": "supabase"} if a.supabase_managed else {}),
        "pages_sha256": snapshot(a.out / "pages.tar", pages),
        "worker_sha256": snapshot(a.out / "worker.tar", worker),
    }
    (a.out / "candidate.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
