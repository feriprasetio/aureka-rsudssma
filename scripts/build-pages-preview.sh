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
if [[ ${AUREKA_GITHUB_DASHBOARD_ONLY:-} == 1 ]]; then
  if [[ ${AUREKA_PREVIEW_PUBLIC_URL:-/} != /aureka-rsudssma/ || -n ${AUREKA_API_ORIGIN:-} || -n ${AUREKA_NEON_AUTH_URL:-} || -n ${AUREKA_AUTH_PROVIDER:-} || ${AUREKA_PUBLIC_STAFF_PORTAL_AVAILABLE:-0} != 0 ]]; then
    echo "Dashboard-only build requires GitHub project base and no authentication configuration" >&2
    exit 1
  fi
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
# Verify the approved new logo is true vector artwork with independently colorable parts.
python3 - <<'PY'
import xml.etree.ElementTree as ET
root = ET.parse("dist/logo-aureka-v2.svg").getroot()
ns = {"s": "http://www.w3.org/2000/svg"}
assert not root.findall(".//s:image", ns), "Raster logo is not adaptive"
assert {p.attrib["id"] for p in root.findall(".//s:path", ns)} == {"symbol-primary", "symbol-accent", "word-primary", "word-accent", "word-tagline"}
PY
test -s dist/models/nara-tengkawang-portrait.webp
cmp models/nara-tengkawang-portrait.webp dist/models/nara-tengkawang-portrait.webp
test "$(wc -c < dist/models/nara-tengkawang-portrait.webp)" -le 16384
# The portrait is the only approved NARA model asset; reject retired extras.
test ! -e dist/models/nara-mascot.glb
test ! -e dist/models/nara-tengkawang-avatar.svg
find dist -type f -name '*.wasm' -print -quit | grep -q .
if find dist -type f -size +25M -print -quit | grep -q .; then
  echo "Pages asset exceeds 25 MiB" >&2
  exit 1
fi
printf '%s\n' "Static output: apps/web/dist (not deployed)"
if [[ -n ${AUREKA_NEON_AUTH_URL:-} || ${AUREKA_AUTH_PROVIDER:-neon} == supabase ]]; then
  test -s dist/managed-auth.js
  grep -Fq '<script type="module" src="./managed-auth.js"></script>' dist/index.html
fi

# Freeze the production same-origin service proxy alongside the Pages payload.
# The proxy is not deployed here. Route only API/health traffic through Functions.
if [[ ${AUREKA_API_ORIGIN:-} == "https://aureka-rsudssma.pages.dev" ]]; then
  cp pages-service-proxy.mjs dist/_worker.js
  printf '%s\n' '{"version":1,"include":["/api","/api/*","/functions/v1","/functions/v1/*","/healthz","/readyz"],"exclude":[]}' > dist/_routes.json
fi
