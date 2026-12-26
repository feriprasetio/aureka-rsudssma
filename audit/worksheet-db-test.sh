#!/usr/bin/env bash
# Disposable PG 18 only. No ports, real identities, or cloud credentials.
set -euo pipefail
id=$(docker run --rm --network none -d -e POSTGRES_PASSWORD=ephemeral -e POSTGRES_DB=aureka_ci postgres:18-alpine)
trap 'docker stop "$id" >/dev/null' EXIT
for i in {1..60}; do
  if docker exec "$id" pg_isready -h 127.0.0.1 -U postgres -d aureka_ci >/dev/null; then break; fi
  sleep 1
done
function run_fixture_sql(){ docker exec -i "$id" psql -qX -v ON_ERROR_STOP=1 -U postgres -d aureka_ci; }
run_fixture_sql <<'SQL'
CREATE SCHEMA aureka_auth;
CREATE SCHEMA aureka_system;
CREATE TABLE aureka_auth.auth_users(id uuid, disabled_at timestamptz);
CREATE TABLE aureka_auth.access_sessions(user_id uuid,token_digest bytea,provider_issuer text,provider_subject text,created_at timestamptz,expires_at timestamptz,revoked_at timestamptz);
CREATE TABLE aureka_auth.external_identity_links(user_id uuid,issuer text,subject text,disabled_at timestamptz);
CREATE TABLE aureka_system.app_roles(id int,is_active boolean,code text);
CREATE TABLE aureka_system.user_profiles(user_id uuid,role_id int,is_active boolean,must_change_password boolean,deactivated_at timestamptz,primary_room_id bigint);
INSERT INTO aureka_system.app_roles VALUES (1,true,'PIC');
INSERT INTO aureka_auth.auth_users SELECT gen_random_uuid(),NULL FROM generate_series(1,2);
INSERT INTO aureka_system.user_profiles SELECT id,1,true,false,NULL,30 FROM aureka_auth.auth_users;
INSERT INTO aureka_auth.external_identity_links SELECT id,'fixture',id::text,NULL FROM aureka_auth.auth_users;
INSERT INTO aureka_auth.access_sessions SELECT id,decode(repeat(row_number() over()::text,64),'hex'),'fixture',id::text,now(),now()+interval '1 hour',NULL FROM aureka_auth.auth_users;
SQL
run_fixture_sql < db/neon/staff_worksheets.sql
run_fixture_sql < audit/quality-catalog-fixture.sql
sed -n '/^CREATE TABLE aureka_quality.indicator_profiles (/,/^);/p' db/neon/quality_canonical_storage_candidate.sql | run_fixture_sql
sed -n '/^CREATE TABLE aureka_quality."spm_indicators" (/,/^);/p' db/neon/quality_oppe_spm_tables_candidate.sql | run_fixture_sql
sed -n '/^CREATE TABLE aureka_quality."quality_excel_header_mappings" (/,/^);/p' db/neon/quality_imports_tables_candidate.sql | run_fixture_sql
run_fixture_sql < db/neon/quality_catalog.sql
run_fixture_sql < audit/quality-catalog-check.sql
run_fixture_sql < audit/quality-catalog-grid.sql
run_fixture_sql <<'SQL'
SET ROLE aureka_worksheet_runtime;
DO $$
DECLARE a text:=repeat('1',64); b text:=repeat('2',64);
BEGIN
ASSERT NOT has_table_privilege(current_user,'aureka_worksheets.sheets','SELECT');
ASSERT NOT has_function_privilege(current_user,'aureka_worksheets.identity_for(text)','EXECUTE');
ASSERT aureka_worksheets.exchange(a,'fmea','2026-12',0,'[[4,1,1]]')->>'revision'='1';
ASSERT aureka_worksheets.exchange(a,'fmea','2026-12',1,'[[1,1,1]]')->>'revision'='2';
ASSERT aureka_worksheets.exchange(a,'fmea','2026-12',1,'[[4,1,1]]')->>'status'='409';
ASSERT aureka_worksheets.exchange(a,'fmea','2026-12',0,'[[4,1,1]]')->>'status'='409';
ASSERT aureka_worksheets.exchange(a,'fmea','2026-12',null,null)->'rows'='[[1,1,1]]'::jsonb;
ASSERT aureka_worksheets.exchange(b,'fmea','2026-12',null,null)->>'revision'='0';
ASSERT aureka_worksheets.exchange(a,'fmea','2026-11',null,null)->>'revision'='0';
ASSERT aureka_worksheets.exchange(a,'fmea','2026-12',2,'[[6,2,1]]')->>'status'='400';
ASSERT aureka_worksheets.exchange(a,'spm','2026-12',0,'[[1,1,2],[1,1,2]]')->>'status'='400';
ASSERT aureka_worksheets.exchange(a,'spm','2026-12',0,'[[1,"1",2]]')->>'status'='400';
ASSERT aureka_worksheets.exchange(a,'spm','2026-12',0,'[[1,0,1],[3,1,2]]')->>'status'='200';
ASSERT aureka_worksheets.exchange(a,'realcost','2026-12',0,'[[1]]')->>'status'='400';
ASSERT aureka_worksheets.exchange(a,'realcost','2026-12',0,
  (SELECT jsonb_agg(to_jsonb(array_fill(123456::bigint,ARRAY[41]))) FROM generate_series(1,240)))->>'status'='400';
ASSERT aureka_worksheets.exchange(a,'fmea','2026-12',2147483647,'[[1,1,1]]')->>'status'='400';
ASSERT aureka_worksheets.exchange(a,'fake','2026-12',null,null)->>'status'='400';
END $$;
RESET ROLE;
UPDATE aureka_system.user_profiles SET primary_room_id=32;
DO $$ BEGIN ASSERT aureka_worksheets.exchange(repeat('1',64),'fmea','2026-12',null,null)->>'revision'='0'; END $$;
UPDATE aureka_auth.access_sessions SET revoked_at=now();
DO $$ BEGIN
ASSERT aureka_worksheets.exchange(repeat('1',64),'fmea','2026-12',null,null)->>'status'='401';
ASSERT aureka_worksheets.quality_catalog(repeat('1',64))->>'status'='401';
ASSERT (SELECT count(*) FROM aureka_worksheets.changes)=3;
END $$;
SQL
echo 'Worksheet isolation, revision checks, validation and audit passed'
run_fixture_sql <<'SQL'
UPDATE aureka_auth.access_sessions SET revoked_at=NULL,token_digest=sha256(convert_to(repeat('a',64),'UTF8')) WHERE token_digest=decode(repeat('1',64),'hex');
SQL
WORKSHEET_TEST_CONTAINER="$id" node audit/worksheet-roundtrip.mjs
