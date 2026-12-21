#!/usr/bin/env bash
# Synthetic fixture only: no provider credentials, live resources or browser token.
set -euo pipefail
: "${GITHUB_WORKSPACE:?}" "${RUNNER_TEMP:?}" "${AUREKA_QUALITY_BROWSER_DRIVER:?}"
cd "$GITHUB_WORKSPACE/crates/aureka-worker"
tmp="$(mktemp -d "$PWD/aureka-browser-ci.XXXXXX")"
cleanup() {
  for pid in "${worker_pid:-}" "${frontend_pid:-}"; do
    if [[ -n "$pid" ]]; then
      kill -- "-$pid" 2>/dev/null || true
      wait "$pid" 2>/dev/null || true
    fi
  done
  rm -rf "$tmp"
}
trap cleanup EXIT
failed() {
  tail -20 "$tmp/workerd.log" >&2 || true
}
trap failed ERR
export WRANGLER_SEND_METRICS=false
unset CLOUDFLARE_API_TOKEN CLOUDFLARE_API_KEY CLOUDFLARE_ACCOUNT_ID
export CLOUDFLARE_HYPERDRIVE_LOCAL_CONNECTION_STRING_HYPERDRIVE="postgres://aureka_ci_worker_runtime:ci-worker-fixture-only@127.0.0.1:5432/aureka_ci"
export WRANGLER_HYPERDRIVE_LOCAL_CONNECTION_STRING_HYPERDRIVE="$CLOUDFLARE_HYPERDRIVE_LOCAL_CONNECTION_STRING_HYPERDRIVE"
worker_main="$(find build/browser-workerd -name shim.mjs -type f -print -quit)"
test -n "$worker_main"
cat > "$tmp/wrangler.toml" <<TOML
name = "aureka-workerd-browser-synthetic"
main = "../$worker_main"
compatibility_date = "2026-12-01"
workers_dev = false
preview_urls = false
[vars]
AUREKA_CI_WORKERD_QUALITY = "aureka-ci-workerd-quality-v1"
[[hyperdrive]]
binding = "HYPERDRIVE"
id = "00000000000000000000000000000000"
TOML
worker_port="$(python3 - <<'PY'
import socket
with socket.socket() as s:
    s.bind(("127.0.0.1", 0))
    print(s.getsockname()[1])
PY
)"
setsid npx --yes --package=wrangler@4.172.1 wrangler dev --local \
  --config "$tmp/wrangler.toml" --ip 127.0.0.1 --port "$worker_port" >"$tmp/workerd.log" 2>&1 &
worker_pid=$!
setsid python3 -u -c 'import functools, http.server, sys; server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(http.server.SimpleHTTPRequestHandler, directory=sys.argv[1])); print(server.server_port, flush=True); server.serve_forever()' \
  "$GITHUB_WORKSPACE/apps/web/dist" >"$tmp/frontend.log" 2>&1 &
frontend_pid=$!
frontend_port=""
ready=0
for _ in $(seq 1 90); do
  frontend_port="$(head -n 1 "$tmp/frontend.log")"
  if [[ "$frontend_port" =~ ^[0-9]+$ ]] &&
    curl --silent --fail --max-time 2 "http://127.0.0.1:$frontend_port/" >/dev/null &&
    curl --silent --fail --max-time 2 "http://127.0.0.1:$worker_port/healthz" >/dev/null; then
    ready=1
    break
  fi
  if ! kill -0 "$worker_pid" "$frontend_pid" 2>/dev/null; then
    break
  fi
  sleep 1
done
test "$ready" = 1
export AUREKA_QUALITY_BROWSER_FRONTEND_URL="http://127.0.0.1:$frontend_port/"
export AUREKA_QUALITY_BROWSER_HARNESS_URL="http://127.0.0.1:$worker_port/__ci/workerd-quality?room_id=30&year=2027&limit=1"
# Only the Node interceptor uses the public synthetic test vector. Browser requests contain no token.
token="$(node <<'JS'
const { createHmac } = require('node:crypto');
const b64 = (obj) => Buffer.from(JSON.stringify(obj)).toString('base64url');
const now = Math.floor(Date.now() / 1000);
const message = b64({ alg: 'HS256', typ: 'JWT' }) + '.' + b64({
  iss: 'https://quality-fixture.invalid/auth/v1', aud: 'authenticated', role: 'authenticated',
  is_anonymous: false, sub: '00000000-0000-4000-8000-000000000010',
  session_id: '00000000-0000-4000-8000-000000000030', iat: now, exp: now + 100,
});
console.log(message + '.' + createHmac('sha256', Buffer.alloc(32, 0x2a)).update(message).digest('base64url'));
JS
)"
AUREKA_QUALITY_BROWSER_SYNTHETIC_TOKEN="$token" node "$AUREKA_QUALITY_BROWSER_DRIVER"
echo 'Chromium → local Workerd → disposable PostgreSQL: three projections rendered; no provider deployment'

# Use the same quality-ci WASM artifact. The write test is a separate native
# harness on a new synthetic database, never a production Worker write route.
cd "$GITHUB_WORKSPACE"
episode_driver="$(dirname "$AUREKA_QUALITY_BROWSER_DRIVER")/episodes.mjs"
cp audit/quality-parity/episodes.mjs "$episode_driver"
AUREKA_EPISODE_DRIVER="$episode_driver" AUREKA_EPISODE_DIST="$PWD/apps/web/dist" \
  bash audit/quality-parity/episodes.sh
bash audit/quality-parity/episodes.sh --drafts
