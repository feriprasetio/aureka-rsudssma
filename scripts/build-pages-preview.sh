#!/usr/bin/env bash
# Static build only: no Cloudflare API, secrets, database connections or deployment.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
test -s Cargo.lock
test -s rust-toolchain.toml
# This public/synthetic build must not embed a staff authentication origin.
if [[ -n ${AUREKA_STAFF_ORIGIN:-} ]]; then
  echo "Staff origin is forbidden in the public preview build" >&2
  exit 1
fi
export PATH="$HOME/.cargo/bin:$PATH"
# Same pinned release and archive checksum as rust-foundation.yml.
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl --fail --silent --show-error --location --retry 3 \
  --output "$tmp/trunk.tar.gz" \
  https://github.com/trunk-rs/trunk/releases/download/v0.22.1/trunk-x86_64-unknown-linux-gnu.tar.gz
echo "2ab8d548fd5ed9cda50906f61fd8654204e7893bd52ebbfd90533862b7d71ee1  $tmp/trunk.tar.gz" | sha256sum --check
mkdir "$tmp/bin"
tar -xzf "$tmp/trunk.tar.gz" -C "$tmp/bin"
trunk_bin="$(find "$tmp/bin" -type f -name trunk -print -quit)"
test -n "$trunk_bin"
chmod +x "$trunk_bin"
rustup show active-toolchain
rustup target add wasm32-unknown-unknown
cd "$root/apps/web"
# Do not compile arbitrary JSON or private records into a hosted artifact.
# Until the approved, revocable publication export is connected and reviewed,
# the public build is intentionally restricted to null chart values.
python3 - <<'PY'
import json
from pathlib import Path
if json.loads(Path("public-charts.json").read_text()) != {"safety": None, "risk": None}:
    raise SystemExit("Public chart publication requires approved export and release review")
PY
public_url_args=()
case "${AUREKA_PREVIEW_PUBLIC_URL:-/}" in
  /) ;;
  /aureka-rsudssma/) public_url_args=(--public-url /aureka-rsudssma/) ;;
  *) echo "Unexpected preview public URL" >&2; exit 1 ;;
esac
# Retry only a transient upstream download timeout. Never bypass wasm-opt or build checks.
for attempt in 1 2 3; do
  if "$trunk_bin" build --release --locked "${public_url_args[@]}" 2>&1 | tee "$tmp/build.log"; then
    break
  fi
  if [ "$attempt" -eq 3 ] || ! grep -Eq '504 Gateway Timeout|Client\(504\)' "$tmp/build.log"; then
    exit 1
  fi
  sleep "$((attempt * 10))"
done
# Refuse incomplete, oversized or missing security-header distributions.
test -s dist/index.html
test -s dist/_headers
mkdir "$tmp/expected-headers"
cp _headers dist/index.html "$tmp/expected-headers/"
AUREKA_VERIFY_PAGES_CSP=1 TRUNK_PROFILE=release TRUNK_STAGING_DIR="$tmp/expected-headers" python3 write-csp.py
cmp "$tmp/expected-headers/_headers" dist/_headers
test -s dist/manifest.webmanifest
cmp manifest.webmanifest dist/manifest.webmanifest
python3 generate-mobile-icons.py --verify dist
test -s dist/logo-aureka-v2.svg
cmp logo-aureka-v2.svg dist/logo-aureka-v2.svg
# Ensure embedded original artwork is byte-identical to the reviewed source PNG blob.
python3 - <<'PY'
import base64, hashlib, re
from pathlib import Path
svg = Path("dist/logo-aureka-v2.svg").read_text()
match = re.search(r'data:image/png;base64,([A-Za-z0-9+/=]+)"', svg)
if match is None:
    raise SystemExit("Original logo artwork missing")
data = base64.b64decode(match.group(1), validate=True)
digest = hashlib.sha1(("blob " + str(len(data)) + "\0").encode() + data).hexdigest()
if digest != "b6e33dd7195aa714ad0d6ab9948b6fe5ef5f96fa":
    raise SystemExit("Original AUREKA logo differs from reviewed source")
PY
test -s dist/models/nara-mascot.glb
cmp models/nara-mascot.glb dist/models/nara-mascot.glb
find dist -type f -name '*.wasm' -print -quit | grep -q .
if find dist -type f -size +25M -print -quit | grep -q .; then
  echo "Pages asset exceeds 25 MiB" >&2
  exit 1
fi
printf '%s\n' "Static output: apps/web/dist (not deployed)"
if [[ -n ${AUREKA_NEON_AUTH_URL:-} ]]; then
  test -s dist/managed-auth.js
  grep -Fq '<script type="module" src="./managed-auth.js"></script>' dist/index.html
fi

# Freeze the production same-origin service proxy alongside the Pages payload.
# The proxy is not deployed here. Route only API/health traffic through Functions.
if [[ ${AUREKA_API_ORIGIN:-} == "https://aureka-rsudssma.pages.dev" ]]; then
  cp pages-service-proxy.mjs dist/_worker.js
  printf '%s\n' '{"version":1,"include":["/api","/api/*","/functions/v1","/functions/v1/*","/healthz","/readyz"],"exclude":[]}' > dist/_routes.json
fi
