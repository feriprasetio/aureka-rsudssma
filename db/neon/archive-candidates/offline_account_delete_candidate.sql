-- Isolated account-maintenance role only. Do not grant to the web runtime.
-- No user data is deleted by installing this candidate. Never run against a
-- role with incomplete visibility of inbound references. Deactivation remains
-- the default for any account that has participated in application activity.
BEGIN;
CREATE FUNCTION aureka_private.native_delete_unused_account(p_actor uuid,p_target uuid)
RETURNS boolean LANGUAGE plpgsql VOLATILE SECURITY INVOKER SET search_path TO '' SET statement_timeout TO '15s' AS $$
DECLARE f record; target_exists boolean; has_reference boolean;
BEGIN
 IF current_user<>'aureka_offline_account_maintenance'
    OR p_actor IS NULL OR p_target IS NULL OR p_actor=p_target
    OR aureka_private.native_verified_write_actor() IS DISTINCT FROM p_actor
    OR aureka_private.native_verified_write_role() IS DISTINCT FROM 'ADMIN'
 THEN RAISE EXCEPTION 'Account maintenance forbidden' USING ERRCODE='42501'; END IF;
 PERFORM pg_advisory_xact_lock(hashtextextended('aureka.admin.identity',0));
 SELECT EXISTS(SELECT 1 FROM aureka_auth.auth_users u JOIN aureka_system.user_profiles p ON p.user_id=u.id
 WHERE u.id=p_target AND u.disabled_at IS NOT NULL AND NOT p.is_active AND p.deactivated_at IS NOT NULL FOR UPDATE OF u,p)
 INTO target_exists;
 IF NOT target_exists THEN RAISE EXCEPTION 'Only disabled inactive accounts may be removed' USING ERRCODE='42501'; END IF;
 -- Enumerate all declared foreign keys to the account or profile, including
 -- SET NULL and CASCADE. Block removal if anything other than its own profile
 -- references the identity. Fail closed on unfamiliar composite constraints.
 FOR f IN
   SELECT c.conrelid relation_id,n.nspname schema_name,t.relname table_name,a.attname column_name,
     c.confrelid referenced_table,c.confkey referenced_keys,c.conkey child_keys,c.confdeltype delete_action
   FROM pg_constraint c JOIN pg_class t ON t.oid=c.conrelid JOIN pg_namespace n ON n.oid=t.relnamespace
   JOIN pg_attribute a ON a.attrelid=c.conrelid AND a.attnum=c.conkey[1]
   WHERE c.contype='f' AND c.confrelid IN ('aureka_auth.auth_users'::regclass,'aureka_system.user_profiles'::regclass)
   ORDER BY c.conrelid,c.oid
 LOOP
   IF cardinality(f.child_keys)<>1 OR cardinality(f.referenced_keys)<>1
     OR NOT EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=f.referenced_table AND a.attnum=f.referenced_keys[1]
       AND a.attname=CASE WHEN f.referenced_table='aureka_auth.auth_users'::regclass THEN 'id' ELSE 'user_id' END)
   THEN RAISE EXCEPTION 'Unreviewed account relationship' USING ERRCODE='23503'; END IF;
   IF f.relation_id='aureka_system.user_profiles'::regclass AND f.referenced_table='aureka_auth.auth_users'::regclass
     AND f.column_name='user_id' THEN CONTINUE; END IF;
   EXECUTE format('LOCK TABLE %I.%I IN SHARE ROW EXCLUSIVE MODE',f.schema_name,f.table_name);
   EXECUTE format('SELECT EXISTS(SELECT 1 FROM %I.%I WHERE %I=$1)',f.schema_name,f.table_name,f.column_name)
     INTO has_reference USING p_target;
   IF has_reference THEN RAISE EXCEPTION 'USER_HAS_DATA: deactivate instead' USING ERRCODE='23503'; END IF;
 END LOOP;
 DELETE FROM aureka_system.user_profiles WHERE user_id=p_target AND NOT is_active;
 IF NOT FOUND THEN RAISE EXCEPTION 'Account state changed' USING ERRCODE='55000'; END IF;
 DELETE FROM aureka_auth.auth_users WHERE id=p_target AND disabled_at IS NOT NULL;
 IF NOT FOUND THEN RAISE EXCEPTION 'Account state changed' USING ERRCODE='55000'; END IF;
 RETURN true;
END;
$$;
REVOKE ALL ON FUNCTION aureka_private.native_delete_unused_account(uuid,uuid) FROM PUBLIC;
COMMIT;
-- Non-FK references and append-only audit evidence require independent
-- inventory before enabling this operation. No production grant provided.
