-- Synthetic database only; exercise the exact role and joins used by Worker.
BEGIN;
DO $$ BEGIN
 IF current_database() <> 'aureka_synthetic' THEN RAISE EXCEPTION 'Synthetic database required'; END IF;
END $$;
INSERT INTO aureka_auth.auth_users(id) VALUES
 ('00000000-0000-4000-8000-000000000091'),
 ('00000000-0000-4000-8000-000000000092');
INSERT INTO aureka_system.app_roles(id,code,name) VALUES
 ('00000000-0000-4000-8000-000000000093','PMKP','Synthetic PMKP');
INSERT INTO aureka_system.user_profiles(user_id,full_name,role_id,must_change_password) VALUES
 ('00000000-0000-4000-8000-000000000091','Synthetic A','00000000-0000-4000-8000-000000000093',false),
 ('00000000-0000-4000-8000-000000000092','Synthetic B','00000000-0000-4000-8000-000000000093',false);
INSERT INTO aureka_auth.external_identity_links(issuer,subject,user_id) VALUES
 ('https://fixture.example.invalid','fixture-91','00000000-0000-4000-8000-000000000091'),
 ('https://fixture.example.invalid','fixture-92','00000000-0000-4000-8000-000000000092');
SET LOCAL ROLE aureka_managed_auth_runtime;
DO $$ BEGIN
 IF EXISTS(SELECT 1 FROM aureka_auth.external_identity_links) THEN RAISE EXCEPTION 'Missing context allowed'; END IF;
 IF has_column_privilege(current_user,'aureka_auth.auth_users','password_hash','SELECT')
    OR has_table_privilege(current_user,'aureka_auth.external_identity_links','INSERT')
    OR has_table_privilege(current_user,'aureka_auth.external_identity_links','UPDATE')
    OR has_table_privilege(current_user,'aureka_auth.external_identity_links','DELETE')
 THEN RAISE EXCEPTION 'Excessive grants'; END IF;
END $$;
SELECT set_config('app.managed_issuer','https://fixture.example.invalid',true),set_config('app.managed_subject','fixture-91',true);
DO $$ BEGIN
 IF (SELECT count(*) FROM aureka_auth.external_identity_links m JOIN aureka_auth.auth_users u ON u.id=m.user_id JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id WHERE m.subject='fixture-91' AND r.code='PMKP') <> 1
 THEN RAISE EXCEPTION 'Authorized lookup failed'; END IF;
 IF EXISTS(SELECT 1 FROM aureka_auth.external_identity_links WHERE subject='fixture-92') OR (SELECT count(id) FROM aureka_auth.auth_users)<>1 THEN RAISE EXCEPTION 'Cross-subject access'; END IF;
END $$;
SELECT set_config('app.managed_subject','nonexistent',true);
DO $$ BEGIN
 IF EXISTS(SELECT 1 FROM aureka_auth.external_identity_links) THEN RAISE EXCEPTION 'Unknown subject allowed'; END IF;
END $$;
RESET ROLE;
UPDATE aureka_auth.external_identity_links SET disabled_at=statement_timestamp() WHERE subject='fixture-91';
SET LOCAL ROLE aureka_managed_auth_runtime;
SELECT set_config('app.managed_subject','fixture-91',true);
DO $$ BEGIN
 IF EXISTS(SELECT 1 FROM aureka_auth.external_identity_links) THEN RAISE EXCEPTION 'Revoked subject allowed'; END IF;
END $$;
RESET ROLE;
ROLLBACK;
