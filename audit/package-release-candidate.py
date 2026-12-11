"""Capture exact build files for review. Does not deploy or authorize release."""
import argparse
import hashlib
import json
import re
import subprocess
import tarfile
from pathlib import Path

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


def validate(pages, worker, origin):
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
    if not match or match.group(1).split() != ["'self'", origin]:
        raise ValueError("Pages CSP does not pin the selected API origin")
    if not any(n.endswith(".wasm") and f.stat().st_size for n, f in pages):
        raise ValueError("Pages WASM missing")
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


def main():
    args = argparse.ArgumentParser(description=__doc__)
    for flag in ("root", "out"):
        args.add_argument("--" + flag, type=Path, required=True)
    args.add_argument("--sha", required=True)
    args.add_argument("--origin", required=True)
    a = args.parse_args()
    if not SHA.fullmatch(a.sha) or git(a.root, "rev-parse", "HEAD") != a.sha:
        raise SystemExit("Build revision does not match candidate")
    if git(a.root, "status", "--porcelain", "--untracked-files=no"):
        raise SystemExit("Tracked files changed during build")
    pages = files(a.root / "apps/web/dist")
    worker = files(a.root / "crates/aureka-worker/build")
    validate(pages, worker, a.origin)
    a.out.mkdir(parents=True, exist_ok=False)
    manifest = {
        "candidate_sha": a.sha, "api_origin": a.origin, "release_authorization": False,
        "synthetic_origin": a.origin.endswith(".invalid"),
        "pages_sha256": snapshot(a.out / "pages.tar", pages),
        "worker_sha256": snapshot(a.out / "worker.tar", worker),
    }
    (a.out / "candidate.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
