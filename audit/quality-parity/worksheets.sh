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
run_fixture_sql <<'SQL'
CREATE TABLE cases AS
SELECT gen_random_uuid() AS uid, role_no, n, lpad((role_no*100+n)::text,64,'0') AS token
FROM generate_series(1,38) n CROSS JOIN generate_series(1,8) role_no;
INSERT INTO aureka_system.app_roles
SELECT i,true,r FROM unnest(ARRAY['PMKP','ADMIN','MANAGEMENT','KABID','DIREKTUR','DEWAN_PENGAWAS','VALIDATOR']) WITH ORDINALITY x(r,i0)
CROSS JOIN LATERAL (SELECT i0+1 as i) q;
SQL
run_fixture_sql <<'SQL'
INSERT INTO aureka_auth.auth_users SELECT uid,NULL FROM cases;
INSERT INTO aureka_system.user_profiles SELECT uid,role_no,true,false,NULL,n FROM cases;
INSERT INTO aureka_auth.external_identity_links SELECT uid,'fixture',uid::text,NULL FROM cases;
INSERT INTO aureka_auth.access_sessions SELECT uid,decode(token,'hex'),'fixture',uid::text,now(),now()+interval '1 hour',NULL FROM cases;
SET jit = off;
CREATE UNIQUE INDEX ON aureka_auth.access_sessions(token_digest);
CREATE INDEX ON aureka_auth.external_identity_links(user_id);
CREATE UNIQUE INDEX ON aureka_auth.auth_users(id);
CREATE UNIQUE INDEX ON aureka_system.user_profiles(user_id);
CREATE UNIQUE INDEX ON aureka_system.app_roles(id);
ANALYZE;
DO $test$
DECLARE c record; item record; result jsonb; num int:=0;
BEGIN
  FOR c IN SELECT * FROM cases ORDER BY role_no,n LOOP
    FOR item IN SELECT * FROM (VALUES
      ('patterns',2),('visite',2),('pemulangan',2),('readmisi',2),
      ('quality-overview',2),('result-unit',2),('quality-reporting',2),('audit-indicators',2),
      ('risk-overview',2),('register',2),('fmea',3),('fmea-overview',3),('fmea-reactive',3),
      ('incidents',3),('investigation',3),('spm',3),('realcost',41),('oppe-fppe',5),
      ('audit-pathway',4),('pathway-analysis',4),('pathway-manual',4)
    ) AS t(k,cols) LOOP
      SET LOCAL ROLE aureka_worksheet_runtime;
      ASSERT aureka_worksheets.exchange(c.token,item.k,'2026-12',NULL,NULL)->>'revision'='0';
      result:=aureka_worksheets.exchange(c.token,item.k,'2026-12',0,to_jsonb(array_fill(1,ARRAY[1,item.cols])));
      ASSERT result->>'status'='200' AND result->>'revision'='1';
      ASSERT aureka_worksheets.exchange(c.token,item.k,'2026-12',0,result->'rows')->>'status'='409';
      ASSERT aureka_worksheets.exchange(c.token,item.k,'2026-12',1,'[]')->>'status'='400';
      ASSERT aureka_worksheets.exchange(c.token,item.k,'2026-12',1,result->'rows')->>'revision'='2';
      ASSERT aureka_worksheets.exchange(c.token,item.k,'2026-12',NULL,NULL)->'rows'=result->'rows';
      ASSERT aureka_worksheets.exchange(c.token,item.k,'2026-11',NULL,NULL)->>'revision'='0';
      RESET ROLE;
      num:=num+1;
    END LOOP;
  END LOOP;
  ASSERT num=6384;
  ASSERT (SELECT count(*) FROM aureka_worksheets.changes)=num*2;
  ASSERT (SELECT count(*) FROM aureka_worksheets.sheets)=num;
  ASSERT NOT EXISTS(SELECT FROM aureka_worksheets.sheets s JOIN cases ctx ON s.author=ctx.uid WHERE ctx.n<>s.room);
  RAISE NOTICE 'synthetic worksheet scope combinations %, revisions %',num,num*2;
  UPDATE aureka_system.user_profiles p SET primary_room_id=1+ctx.n%38 FROM cases ctx WHERE p.user_id=ctx.uid;
  FOR c IN SELECT * FROM cases LOOP
    SET LOCAL ROLE aureka_worksheet_runtime;
    ASSERT aureka_worksheets.exchange(c.token,'fmea','2026-12',NULL,NULL)->>'revision'='0';
    RESET ROLE;
  END LOOP;
  UPDATE aureka_system.user_profiles p SET primary_room_id=ctx.n FROM cases ctx WHERE p.user_id=ctx.uid;
  FOR c IN SELECT * FROM cases LOOP
    SET LOCAL ROLE aureka_worksheet_runtime;
    ASSERT aureka_worksheets.exchange(c.token,'fmea','2026-12',NULL,NULL)->>'revision'='2';
    RESET ROLE;
  END LOOP;
  RAISE NOTICE '304 room changes isolated prior versions, 304 reversals restored them';
END
$test$;
CREATE FUNCTION pg_temp.verify_closed() RETURNS void LANGUAGE plpgsql AS $f$
DECLARE c record;
BEGIN
  FOR c IN SELECT * FROM cases LOOP
    SET LOCAL ROLE aureka_worksheet_runtime;
    ASSERT aureka_worksheets.exchange(c.token,'fmea','2026-12',NULL,NULL)->>'status'='401';
    ASSERT aureka_worksheets.exchange(c.token,'fmea','2026-12',2,'[[2,2,2]]')->>'status'='401';
    RESET ROLE;
  END LOOP;
END $f$;
BEGIN;
UPDATE aureka_auth.auth_users SET disabled_at=now();
SELECT pg_temp.verify_closed();
ROLLBACK;
BEGIN;
UPDATE aureka_auth.access_sessions SET revoked_at=now();
SELECT pg_temp.verify_closed();
ROLLBACK;
BEGIN;
UPDATE aureka_auth.access_sessions SET expires_at=now()-interval '1 hour';
SELECT pg_temp.verify_closed();
ROLLBACK;
BEGIN;
UPDATE aureka_system.app_roles SET is_active=false;
SELECT pg_temp.verify_closed();
ROLLBACK;
BEGIN;
UPDATE aureka_system.user_profiles SET must_change_password=true;
SELECT pg_temp.verify_closed();
ROLLBACK;
BEGIN;
UPDATE aureka_system.user_profiles SET is_active=false;
SELECT pg_temp.verify_closed();
ROLLBACK;
BEGIN;
UPDATE aureka_auth.external_identity_links SET disabled_at=now();
SELECT pg_temp.verify_closed();
ROLLBACK;
DO $$ BEGIN
ASSERT (SELECT count(*) FROM aureka_worksheets.changes)=12768;
RAISE NOTICE '304 contexts x seven denial states x read and write passed';
END $$;
SQL
