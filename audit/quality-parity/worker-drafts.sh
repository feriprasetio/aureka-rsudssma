# Sourced only by episodes.sh --worker-drafts. Uses an ephemeral PG18 server
# and loopback workerd. No real session, persistent Worker or external database.
# Install the pinned workspace wasm-bindgen and CI Wrangler versions first.
umask 077
draft_dir="$(mktemp -d)"
pid=""
finish_episode_test(){
  if [[ -n "$pid" ]]; then
    kill -- "-$pid" 2>/dev/null || true
    wait "$pid" || true
  fi
  docker stop "$id" >/dev/null
  python3 -c 'import shutil,sys; shutil.rmtree(sys.argv[1])' "$draft_dir"
}
trap finish_episode_test EXIT
dbpass="$(openssl rand -hex 16)"
run_episode_sql <<SQL
ALTER ROLE aureka_episode_runtime LOGIN PASSWORD '$dbpass';
CREATE OR REPLACE FUNCTION aureka_worksheets.identity_for(digest text) RETURNS TABLE(uid uuid,scope_room bigint) LANGUAGE sql AS '
 SELECT user_id,primary_room_id FROM aureka_system.user_profiles WHERE is_active AND NOT must_change_password
 AND deactivated_at IS NULL AND user_id=lpad(''1'',32,''0'')::uuid AND digest=encode(sha256(convert_to(repeat(''a'',64),''UTF8'')),''hex'')';
SQL
worker_port="$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')"
export AUREKA_DRAFT_TEST_PORT="$worker_port"
wasm-bindgen --target bundler --out-dir "$draft_dir" crates/aureka-worker/target/wasm32-unknown-unknown/release/aureka_worker.wasm
test "$(wc -c < "$draft_dir/aureka_worker_bg.wasm")" -lt 3000000
cat > "$draft_dir/index.mjs" <<'JS'
import binary from "./aureka_worker_bg.wasm";
import * as wasmImports from "./aureka_worker_bg.js";
const instance = new WebAssembly.Instance(binary,{"./aureka_worker_bg.js":wasmImports});
wasmImports.__wbg_set_wasm(instance.exports);
instance.exports.__wbindgen_start();
export default {fetch:wasmImports.fetch,scheduled:wasmImports.scheduled};
JS
cat > "$draft_dir/wrangler.toml" <<TOML
name = "aureka-episode-synthetic"
main = "index.mjs"
compatibility_date = "2026-06-01"
workers_dev = false
preview_urls = false
[vars]
AUREKA_EPISODE_DRAFTS_ENABLED = "1"
[[hyperdrive]]
binding = "EPISODE_HYPERDRIVE"
id = "00000000000000000000000000000000"
localConnectionString = "postgresql://aureka_episode_runtime:$dbpass@127.0.0.1:$port/neondb"
[[ratelimits]]
name = "EPISODE_RATE_LIMITER"
namespace_id = "99999"
simple = { limit = 200, period = 60 }
TOML
export WRANGLER_SEND_METRICS=false
setsid wrangler dev --local --ip 127.0.0.1 --port "$worker_port" --config "$draft_dir/wrangler.toml" > "$draft_dir/wrangler.log" 2>&1 &
pid=$!
ready=0
for attempt in {1..60}; do
  kill -0 "$pid" || break
  if curl -fsS "http://127.0.0.1:$worker_port/healthz" >/dev/null 2>&1; then ready=1; break; fi
  sleep 1
done
test "$ready" = 1
if [[ -n ${AUREKA_DRAFT_DRIVER:-} ]]; then
  AUREKA_AUTH_PROVIDER=supabase node "$AUREKA_DRAFT_DRIVER" apps/web/dist
else
  node audit/quality-parity/worker-drafts.mjs
fi
