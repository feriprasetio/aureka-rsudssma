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
  local actual
  actual=$(curl --silent --max-time 10 --dump-header "$fixture_dir/headers" \
    --output "$fixture_dir/body" --write-out '%{http_code}' "http://127.0.0.1:$port$route")
  if [[ "$actual" != "$status" ]]; then
    printf 'Unexpected status for %s: %s vs %s\n' "$route" "$actual" "$status"
    tail -20 "$fixture_dir/workerd.log" || true
    return 1
  fi
  test "$(cat "$fixture_dir/body")" = "$body"
  grep -qi '^cache-control: no-store' "$fixture_dir/headers"
}
make_config build/ci-default aureka-ci-local-probe-v1 "$fixture_dir/default.toml"
start "$fixture_dir/default.toml"
expect /healthz 200 '{"status":"ok"}'
expect /readyz 503 '{"status":"unavailable"}'
expect /api/v1/quality 404 '{"error":"not_found"}'
cleanup
make_config build/ci-local off "$fixture_dir/disabled.toml"
start "$fixture_dir/disabled.toml"
expect /readyz 503 '{"status":"unavailable"}'
cleanup
make_config build/ci-local aureka-ci-local-probe-v1 "$fixture_dir/local.toml"
start "$fixture_dir/local.toml"
expect /healthz 200 '{"status":"ok"}'
expect /readyz 200 '{"status":"ok"}'
expect /api/v1/quality 404 '{"error":"not_found"}'
expect /readyz 200 '{"status":"ok"}'
PGPASSWORD="$PG_ADMIN_FIXTURE_PASSWORD" psql -XAt -h 127.0.0.1 -U postgres -d aureka_ci \
  -v ON_ERROR_STOP=1 -c 'REVOKE SELECT ON aureka_probe.unit_probe FROM aureka_ci_workerd_probe'
expect /readyz 503 '{"status":"unavailable"}'
cleanup
echo '9/9 local workerd HTTP checks; disposable PostgreSQL; no provider deployment'
