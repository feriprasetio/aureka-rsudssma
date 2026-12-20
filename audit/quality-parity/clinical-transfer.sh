#!/usr/bin/env bash
# Isolated PostgreSQL 18 with throwaway TLS and two synthetic databases.
# No external DSNs, patient fixtures, live service tokens or operator flags.
set -euo pipefail
umask 077
tmp=$(mktemp -d)
id=''
cleanup() {
  if [[ -n "$id" ]]; then docker stop "$id" >/dev/null || true; fi
  rm -rf -- "$tmp"
}
trap cleanup EXIT
cargo build --locked -p aureka-api --bin neon_data_transfer
openssl req -x509 -newkey rsa:2048 -nodes -keyout "$tmp/ca.key" -out "$tmp/ca.pem" -days 1 -subj /CN=local-test-ca 2>/dev/null
openssl req -new -newkey rsa:2048 -nodes -keyout "$tmp/server.key" -out "$tmp/server.csr" -subj /CN=localhost 2>/dev/null
echo 'subjectAltName=DNS:localhost,IP:127.0.0.1' >"$tmp/ext"
openssl x509 -req -days 1 -in "$tmp/server.csr" -CA "$tmp/ca.pem" -CAkey "$tmp/ca.key" -CAcreateserial -extfile "$tmp/ext" -out "$tmp/server.pem" 2>/dev/null
pw=$(openssl rand -hex 18)
id=$(docker run --rm -d --tmpfs /var/lib/postgresql:rw,size=256m -p 127.0.0.1::5432 -e POSTGRES_PASSWORD="$pw" -e POSTGRES_USER=neondb_owner -e POSTGRES_DB=neondb postgres:18-alpine)
for attempt in {1..60}; do
  if docker exec "$id" pg_isready -h 127.0.0.1 -U neondb_owner -d neondb >/dev/null; then break; fi
  sleep 1
done
port=$(docker port "$id" 5432/tcp | sed -n 's/^127\.0\.0\.1://p')
[[ "$port" =~ ^[0-9]+$ ]]
for name in server.key server.pem; do
  docker cp "$tmp/$name" "$id:/tmp/$name"
  docker exec "$id" chown postgres:postgres "/tmp/$name"
done
sql() { docker exec -i "$id" psql -U neondb_owner -qXAt -v ON_ERROR_STOP=1 "$@"; }
sql neondb <<'SQL'
ALTER SYSTEM SET ssl_cert_file='/tmp/server.pem';
ALTER SYSTEM SET ssl_key_file='/tmp/server.key';
ALTER SYSTEM SET ssl='on';
SELECT pg_reload_conf();
CREATE DATABASE legacy;
DO $$ DECLARE label text; BEGIN
 FOREACH label IN ARRAY ARRAY['native_auth','native_quality','nara','calculator','public_feed','document_ingest','pmkp_report','nara_report','episode','worksheet'] LOOP
 EXECUTE format('CREATE ROLE %I NOLOGIN','aureka_'||label||'_runtime');
 END LOOP;
END $$;
SQL
for db in legacy neondb; do
  sql "$db" <<'SQL'
CREATE SCHEMA aureka_quality;
CREATE TABLE public."User"(id int primary key,"passwordHash" text,"createdAt" timestamp,"updatedAt" timestamp,"mustChangePassword" boolean);
CREATE TABLE public.master_rooms(id int primary key);
INSERT INTO public.master_rooms VALUES (1);
CREATE TABLE aureka_quality.patient_index(id int generated always as identity primary key,room int references public.master_rooms(id), label text, derived int generated always as (id+1) stored);
CREATE TABLE aureka_quality.quality_records(id int primary key, patient int references aureka_quality.patient_index(id), data jsonb);
DO $$ BEGIN FOR i IN 1..136 LOOP EXECUTE format('CREATE TABLE public.synthetic_%s(id int)',i); END LOOP; END $$;
SQL
done
sql legacy <<'SQL'
INSERT INTO public."User"(id) VALUES (1);
INSERT INTO aureka_quality.patient_index(room,label) SELECT 1,'synthetic' FROM generate_series(1,101);
INSERT INTO aureka_quality.quality_records VALUES (1,101,'{"synthetic":true}');
SQL
python3 - "$tmp/plan.json" <<'PY'
import json,sys
rows=[('public','User','nonclinical',1),('public','master_rooms','reference',1),('aureka_quality','patient_index','copy',101),('aureka_quality','quality_records','copy',1)]
rows.extend(('public','synthetic_'+str(n),'empty',0) for n in range(1,137))
with open(sys.argv[1],'w') as f:
    json.dump([dict(schema=s,table=t,action=a,rows=n) for s,t,a,n in rows],f)
PY
transfer() {
  env -i PATH="$PATH" AUREKA_SOURCE_HOST=localhost AUREKA_TARGET_HOST=127.0.0.1 \
    AUREKA_SOURCE_DATABASE_URL="postgresql://neondb_owner:$pw@localhost:$port/legacy?sslrootcert=$tmp/ca.pem" \
    AUREKA_TARGET_DATABASE_URL="postgresql://neondb_owner:$pw@127.0.0.1:$port/neondb?sslrootcert=$tmp/ca.pem" \
    AUREKA_CLINICAL_PLAN="$tmp/plan.json" AUREKA_SOURCE_WRITE_FREEZE_CONFIRMED=1 \
    target/debug/neon_data_transfer "$@" >"$tmp/out"
}
transfer --verify-clinical
[[ $(sql neondb -c 'SELECT count(*) FROM aureka_quality.patient_index') == 0 ]]
sql neondb -c 'ALTER ROLE aureka_episode_runtime LOGIN'
if transfer --execute-clinical 2>"$tmp/err"; then exit 1; fi
grep -q 'closed maintenance state' "$tmp/err"
sql neondb -c 'ALTER ROLE aureka_episode_runtime NOLOGIN'
sql neondb -c 'INSERT INTO public."User"(id) VALUES (2)'
# Fail after patient rows were staged. No partial patient import can remain.
sql neondb -c 'ALTER TABLE aureka_quality.quality_records ADD CONSTRAINT synthetic_failure CHECK(id>1)'
if transfer --execute-clinical 2>"$tmp/err"; then exit 1; fi
grep -q 'insert .*quality_records' "$tmp/err"
[[ $(sql neondb -c 'SELECT count(*) FROM aureka_quality.patient_index') == 0 ]]
sql neondb -c 'ALTER TABLE aureka_quality.quality_records DROP CONSTRAINT synthetic_failure'
# A stale plan cannot produce a successful receipt.
sql legacy -c "INSERT INTO aureka_quality.patient_index(room,label) VALUES (1,'extra')"
if transfer --verify-clinical 2>"$tmp/err"; then exit 1; fi
grep -q 'source inventory changed' "$tmp/err"
sql legacy -c 'DELETE FROM aureka_quality.patient_index WHERE id=102'
transfer --execute-clinical
transfer --execute-clinical
[[ $(sql neondb -c 'SELECT count(*) FROM aureka_quality.patient_index WHERE derived=id+1') == 101 ]]
[[ $(sql neondb -c 'SELECT patient FROM aureka_quality.quality_records') == 101 ]]
[[ $(sql neondb -c 'SELECT array_agg(id) FROM public."User"') == '{2}' ]]
[[ $(sql neondb -c 'INSERT INTO aureka_quality.patient_index(room) VALUES(1) RETURNING id') == 102 ]]
echo "Clinical transfer TLS, maintenance, rollback, retry, FK and identity checks passed"
