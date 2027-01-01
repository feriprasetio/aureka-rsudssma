-- Synthetic identities for the disposable native HTTP/Worker-core test.
DO $$ BEGIN
    IF current_database() <> 'aureka_ci' THEN RAISE EXCEPTION 'disposable test database required'; END IF;
END $$;
CREATE ROLE aureka_ci_worker_runtime LOGIN NOSUPERUSER NOBYPASSRLS NOCREATEROLE NOCREATEDB
    PASSWORD 'ci-worker-fixture-only';
GRANT aureka_identity_reader, aureka_quality_ci_reader TO aureka_ci_worker_runtime;
INSERT INTO aureka_auth.auth_users(id) VALUES
    ('00000000-0000-4000-8000-000000000010'),('00000000-0000-4000-8000-000000000011');
INSERT INTO aureka_system.app_roles(id,code,name) VALUES
    ('00000000-0000-4000-8000-000000000020','PIC','Synthetic PIC');
INSERT INTO aureka_system.user_profiles
    (user_id,full_name,primary_room_id,role_id,must_change_password) VALUES
    ('00000000-0000-4000-8000-000000000010','Synthetic active PIC',30,'00000000-0000-4000-8000-000000000020',false),
    ('00000000-0000-4000-8000-000000000011','Synthetic rotating PIC',30,'00000000-0000-4000-8000-000000000020',true);
INSERT INTO aureka_auth.sessions (id,user_id,refresh_digest,expires_at,revoked_at) VALUES
    ('00000000-0000-4000-8000-000000000030','00000000-0000-4000-8000-000000000010',decode(repeat('10',32),'hex'),now()+interval '1 hour',NULL),
    ('00000000-0000-4000-8000-000000000031','00000000-0000-4000-8000-000000000010',decode(repeat('11',32),'hex'),now()+interval '1 hour',now()),
    ('00000000-0000-4000-8000-000000000032','00000000-0000-4000-8000-000000000011',decode(repeat('12',32),'hex'),now()+interval '1 hour',NULL);
