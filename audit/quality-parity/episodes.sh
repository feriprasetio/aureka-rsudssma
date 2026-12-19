#!/usr/bin/env bash
# Isolated candidate schema only. No live database setting is consumed.
set -euo pipefail
database=aureka_episode_ci
if [[ ${1:-} == --worker-drafts ]]; then
  database=neondb
  cargo build --manifest-path crates/aureka-worker/Cargo.toml --locked --release --target wasm32-unknown-unknown
fi
password="$(openssl rand -hex 16)"
id=$(docker run --rm -d --tmpfs /var/lib/postgresql:rw,size=256m -e POSTGRES_PASSWORD="$password" -e POSTGRES_DB="$database" -p 127.0.0.1::5432 postgres:18-alpine)
trap 'docker stop "$id" >/dev/null' EXIT
for i in {1..60}; do
  if docker exec "$id" pg_isready -h 127.0.0.1 -U postgres -d "$database" >/dev/null; then break; fi
  sleep 1
done
port=$(docker port "$id" 5432/tcp | sed -n 's/^127\.0\.0\.1://p')
[[ $port =~ ^[0-9]+$ ]]
function run_episode_sql(){ docker exec -i "$id" psql -qX -v ON_ERROR_STOP=1 -U postgres -d "$database"; }
run_episode_sql <<'SQL'
CREATE SCHEMA aureka_auth;
CREATE SCHEMA aureka_system;
CREATE TABLE public.master_rooms(id bigint PRIMARY KEY,name text);
INSERT INTO public.master_rooms SELECT n,'Unit '||n FROM generate_series(1,38) n;
CREATE TABLE aureka_auth.auth_users(id uuid PRIMARY KEY,disabled_at timestamptz);
CREATE TABLE aureka_system.app_roles(id int,is_active boolean,code text);
CREATE TABLE aureka_system.user_profiles(user_id uuid,role_id int,is_active boolean,must_change_password boolean,deactivated_at timestamptz,primary_room_id bigint);
CREATE TABLE aureka_system.user_room_assignments(id uuid,user_id uuid,room_id bigint,is_active boolean);
INSERT INTO aureka_system.app_roles VALUES (1,true,'ADMIN'),(2,true,'PIC'),(3,true,'VALIDATOR');
INSERT INTO aureka_system.user_profiles SELECT lpad(n::text,32,'0')::uuid,CASE WHEN n=4 THEN 2 ELSE n END,true,false,NULL,6 FROM generate_series(1,4) n;
INSERT INTO aureka_auth.auth_users SELECT user_id,NULL FROM aureka_system.user_profiles;
SQL
run_episode_sql < db/neon/quality_canonical_storage_candidate.sql
run_episode_sql < db/neon/quality_canonical_relations_candidate.sql
run_episode_sql <<'SQL'
CREATE TABLE aureka_quality.audit_log(actor_id uuid,action text,table_name text,record_id uuid,before_json jsonb,after_json jsonb);
INSERT INTO aureka_quality.indicator_profiles (profile_year,room_id,unit_name,code,title,target_operator,measurement_grain)
SELECT 2026,id,name,id||'.'||n,'Synthetic '||n,'>=',CASE id WHEN 5 THEN 'daily_metric' WHEN 11 THEN 'provider_day' WHEN 1 THEN 'event' WHEN 2 THEN 'activity' ELSE 'patient_episode' END
FROM public.master_rooms CROSS JOIN generate_series(1,2) n;
SQL
if [[ ${1:-} == --drafts || ${1:-} == --worker-drafts ]]; then
  run_episode_sql < audit/quality-parity/drafts.sql
  run_episode_sql < db/neon/episode_drafts_candidate.sql
  if [[ ${1:-} == --worker-drafts ]]; then
    # shellcheck source=audit/quality-parity/worker-drafts.sh
    source audit/quality-parity/worker-drafts.sh
    exit 0
  fi
  run_episode_sql < audit/quality-parity/draft-checks.sql
  echo "Scoped draft PostgreSQL checks passed"
  exit 0
fi
AUREKA_EPISODE_PORT="$port" PGPASSWORD="$password" cargo test --locked -p aureka-api --test logbook_postgres -- --ignored
