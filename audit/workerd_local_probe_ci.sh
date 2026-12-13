#!/usr/bin/env bash
# Disposable Workerd/PG fixture only. Never use cloud account/secret configuration.
set -euo pipefail
cd "${GITHUB_WORKSPACE:?}/crates/aureka-worker"
: "${RUNNER_TEMP:?}"
: "${AUREKA_LOCAL_PROBE_PASSWORD:?}"
export WRANGLER_SEND_METRICS=false
export CLOUDFLARE_HYPERDRIVE_LOCAL_CONNECTION_STRING_HYPERDRIVE="postgres://aureka_ci_workerd_probe:${AUREKA_LOCAL_PROBE_PASSWORD}@127.0.0.1:5432/aureka_ci"
export WRANGLER_HYPERDRIVE_LOCAL_CONNECTION_STRING_HYPERDRIVE="$CLOUDFLARE_HYPERDRIVE_LOCAL_CONNECTION_STRING_HYPERDRIVE"
unset CLOUDFLARE_API_TOKEN CLOUDFLARE_API_KEY CLOUDFLARE_ACCOUNT_ID
fixture_dir="$(mktemp -d "$PWD/aureka-probe-ci.XXXXXX")"
proc=''
cleanup() {
  if [[ -n "$proc" ]]; then
    kill -- "-$proc" 2>/dev/null || true
    wait "$proc" 2>/dev/null || true
    proc=''
  fi
}
trap 'cleanup; rm -rf "$fixture_dir"' EXIT
port=''
make_config() {
  local source=$1 marker=$2 path=$3
  local worker_main
  worker_main=$(find "$source" -name shim.mjs -print -quit)
  test -n "$worker_main"
  cat > "$path" <<TOML
name = "aureka-disposable-workerd-probe"
main = "../$worker_main"
compatibility_date = "2026-12-01"
workers_dev = false
preview_urls = false
[vars]
AUREKA_CI_LOCAL_PG = "$marker"
AUREKA_CI_WORKERD_QUALITY = "${QUALITY_MARKER:-off}"
AUREKA_CI_WORKERD_R2 = "${R2_MARKER:-off}"
[[r2_buckets]]
binding = "CI_R2_FIXTURE"
bucket_name = "aureka-ci-r2-fixture"
[[hyperdrive]]
binding = "HYPERDRIVE"
id = "00000000000000000000000000000000"
TOML
}
start() {
  local config=$1
  port=$(python3 - <<'PY'
import socket
with socket.socket() as s:
    s.bind(("127.0.0.1", 0))
    print(s.getsockname()[1])
PY
)
  setsid npx --yes --package=wrangler@4.172.1 wrangler dev --local \
    --config "$config" --ip 127.0.0.1 --port "$port" >"$fixture_dir/workerd.log" 2>&1 &
  proc=$!
  for _ in $(seq 1 90); do
    if curl --silent --max-time 2 --fail "http://127.0.0.1:$port/healthz" >/dev/null; then
      return
    fi
    if ! kill -0 "$proc" 2>/dev/null; then
      break
    fi
    sleep 1
  done
  tail -20 "$fixture_dir/workerd.log" || true
  return 1
}
expect() {
  local route=$1 status=$2 body=$3
  shift 3
  local actual
  actual=$(curl --silent --max-time 10 --dump-header "$fixture_dir/headers" \
    "$@" --output "$fixture_dir/body" --write-out '%{http_code}' "http://127.0.0.1:$port$route")
  if [[ "$actual" != "$status" ]]; then
    printf 'Unexpected status for %s: %s vs %s\n' "$route" "$actual" "$status"
    tail -20 "$fixture_dir/workerd.log" || true
    return 1
  fi
  test "$(cat "$fixture_dir/body")" = "$body"
  grep -qi '^cache-control: no-store' "$fixture_dir/headers"
}
export QUALITY_MARKER=aureka-ci-workerd-quality-v1
export R2_MARKER=aureka-ci-workerd-r2-v1
quality=/__ci/workerd-quality
scope="$quality?room_id=30&year=2027&limit=1"
make_config build/ci-default aureka-ci-local-probe-v1 "$fixture_dir/default.toml"
start "$fixture_dir/default.toml"
expect /healthz 200 '{"status":"ok"}'
expect /readyz 503 '{"status":"unavailable"}'
expect /api/v1/quality 404 '{"error":"not_found"}'
expect "$scope" 404 '{"error":"not_found"}'
expect /__ci/workerd-r2 404 '{"error":"not_found"}' --request POST

# Compare request boundaries on actual default Worker WASM, with flags off and
# no business bindings. These local requests cannot run calculations or publish.
quality_origin=https://aureka-rsudssma.pages.dev
for route in aureka-inm-calculate aureka-spm-source aureka-public-dashboard; do
  expect "/functions/v1/$route" 204 '' --request OPTIONS --header "Origin: $quality_origin"
  test ! -s "$fixture_dir/body"
  grep -qi "^access-control-allow-origin: $quality_origin" "$fixture_dir/headers"
done
for route in aureka-inm-calculate aureka-spm-source; do
  expect "/functions/v1/$route" 405 '{"error":"Metode tidak tersedia."}'
  expect "/functions/v1/$route" 503 '{"error":"unavailable"}' --request POST
done
expect /functions/v1/aureka-public-dashboard 400 '{"error":"Permintaan tidak tersedia."}' --request POST
expect '/functions/v1/aureka-public-dashboard?period=2027' 400 '{"error":"Permintaan tidak tersedia."}'
expect /functions/v1/aureka-public-dashboard 503 '{"error":"unavailable"}'
echo '10/10 default Workerd legacy quality request boundaries; no business bindings'

unset QUALITY_MARKER R2_MARKER
cleanup
make_config build/ci-local off "$fixture_dir/disabled.toml"
start "$fixture_dir/disabled.toml"
expect /readyz 503 '{"status":"unavailable"}'
expect /__ci/workerd-r2 404 '{"error":"not_found"}' --request POST
cleanup
export R2_MARKER=aureka-ci-workerd-r2-v1
make_config build/ci-local aureka-ci-local-probe-v1 "$fixture_dir/local.toml"
start "$fixture_dir/local.toml"
expect /healthz 200 '{"status":"ok"}'
expect /readyz 200 '{"status":"ok"}'
expect /api/v1/quality 404 '{"error":"not_found"}'
expect /readyz 200 '{"status":"ok"}'
expect /__ci/workerd-r2 404 '{"error":"not_found"}'
expect '/__ci/workerd-r2?key=untrusted' 404 '{"error":"not_found"}' --request POST
expect /__ci/workerd-r2 200 '{"status":"ok"}' --request POST
expect /__ci/workerd-r2 200 '{"status":"ok"}' --request POST
echo "Local Rust R2 binding: create-only, checksum, read, delete and repeat cleanup passed"
PGPASSWORD="$PG_ADMIN_FIXTURE_PASSWORD" psql -XAt -h 127.0.0.1 -U postgres -d aureka_ci \
  -v ON_ERROR_STOP=1 -c 'REVOKE SELECT ON aureka_probe.unit_probe FROM aureka_ci_workerd_probe'
expect /readyz 503 '{"status":"unavailable"}'
cleanup
echo '9/9 local workerd HTTP checks; disposable PostgreSQL; no provider deployment'

# Fixture login/password match the isolated SQL used by the native harness.
export CLOUDFLARE_HYPERDRIVE_LOCAL_CONNECTION_STRING_HYPERDRIVE="postgres://aureka_ci_worker_runtime:ci-worker-fixture-only@127.0.0.1:5432/aureka_ci"
export WRANGLER_HYPERDRIVE_LOCAL_CONNECTION_STRING_HYPERDRIVE="$CLOUDFLARE_HYPERDRIVE_LOCAL_CONNECTION_STRING_HYPERDRIVE"
start "$fixture_dir/disabled.toml"
expect "$scope" 404 '{"error":"not_found"}'
cleanup
export QUALITY_MARKER=aureka-ci-workerd-quality-v1
make_config build/ci-local off "$fixture_dir/quality.toml"
start "$fixture_dir/quality.toml"
expect "$scope" 401 '{"error":"unauthenticated"}'
quality_token() {
  node - "$1" <<'JS'
const { createHmac } = require('node:crypto');
const b64 = (x) => Buffer.from(JSON.stringify(x)).toString('base64url');
const now = Math.floor(Date.now() / 1000);
const msg = b64({ alg: 'HS256', typ: 'JWT' }) + '.' + b64({
  iss: 'https://quality-fixture.invalid/auth/v1', aud: 'authenticated', role: 'authenticated',
  is_anonymous: false, sub: '00000000-0000-4000-8000-000000000010',
  session_id: '00000000-0000-4000-8000-0000000000' + process.argv[2], iat: now, exp: now + 100,
});
console.log(msg + '.' + createHmac('sha256', Buffer.alloc(32, 0x2a)).update(msg).digest('base64url'));
JS
}
quality_fetch() {
  local route=$1 expected=$2 token=$3
  local actual
  actual=$(curl --silent --show-error --max-time 10 --dump-header "$fixture_dir/headers" \
    --header "Authorization: Bearer $token" --output "$fixture_dir/body" \
    --write-out '%{http_code}' "http://127.0.0.1:$port$route")
  if [[ "$actual" != "$expected" ]]; then
    printf 'Synthetic Quality status %s (expected %s)\n' "$actual" "$expected"
    return 1
  fi
  grep -qi '^cache-control: no-store' "$fixture_dir/headers"
}
quality_fetch "$scope" 401 invalid-synthetic-token
quality_fetch "$scope" 403 "$(quality_token 31)"
quality_fetch "$quality?room_id=31&year=2027&limit=1" 403 "$(quality_token 30)"
quality_fetch "$scope" 200 "$(quality_token 30)"
python3 - "$fixture_dir/body" <<'PY'
import json
import sys
with open(sys.argv[1], encoding='utf-8') as f:
    body = json.load(f)
assert (body['room_id'], body['year']) == (30, 2027)
for key in ('profiles', 'month_counts', 'reporting_status'):
    assert (body[key]['room_id'], body[key]['year']) == (30, 2027)
assert body['profiles']['items'][0]['code'] == 'SYN-A'
assert body['month_counts']['items'][0]['total'] == 3
assert body['reporting_status']['items'][0]['latest_period'] == '2027-01-01'
PY
expect /api/v1/quality 404 '{"error":"not_found"}'
cleanup
echo '8/8 Workerd fixture Quality HTTP checks; three typed projections from disposable PostgreSQL'
