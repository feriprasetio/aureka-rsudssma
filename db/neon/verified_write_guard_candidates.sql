-- Inactive candidates. Runtime transaction must set verified actor and
-- session context only from a trusted backend. No role grants or activation.
-- Session IDs are internal; they are never accepted from arbitrary browser input.
BEGIN;
CREATE FUNCTION aureka_private.native_verified_write_actor() RETURNS uuid
LANGUAGE sql STABLE SECURITY INVOKER SET search_path TO '' AS $$
 SELECT p.user_id FROM aureka_system.user_profiles p
 JOIN aureka_auth.auth_users u ON u.id=p.user_id
 JOIN aureka_system.app_roles r ON r.id=p.role_id
 WHERE p.user_id::text=current_setting('app.current_user_id',true)
 AND p.is_active AND p.deactivated_at IS NULL AND u.disabled_at IS NULL AND r.is_active
 AND (EXISTS(SELECT 1 FROM aureka_auth.sessions s WHERE s.user_id=p.user_id AND s.id::text=current_setting('app.current_session_id',true)
    AND s.revoked_at IS NULL AND s.created_at<=now() AND s.expires_at>now())
 OR EXISTS(SELECT 1 FROM aureka_auth.access_sessions s WHERE s.user_id=p.user_id AND s.id::text=current_setting('app.current_session_id',true)
    AND s.revoked_at IS NULL AND s.created_at<=now() AND s.expires_at>now()))
 LIMIT 1
$$;
REVOKE ALL ON FUNCTION aureka_private.native_verified_write_actor() FROM PUBLIC;
CREATE FUNCTION aureka_private.native_verified_write_role() RETURNS text
LANGUAGE sql STABLE SECURITY INVOKER SET search_path TO '' AS $$
 SELECT r.code FROM aureka_system.user_profiles p JOIN aureka_system.app_roles r ON r.id=p.role_id
 WHERE p.user_id=aureka_private.native_verified_write_actor() AND NOT p.must_change_password AND r.is_active
$$;
REVOKE ALL ON FUNCTION aureka_private.native_verified_write_role() FROM PUBLIC;
-- Deliberately metadata-only auditing: never duplicate raw clinical records
-- or free text in a generic audit log. Domain-specific evidence stays in its
-- dedicated restricted audit store.
CREATE FUNCTION aureka_quality.audit_row_change() RETURNS trigger LANGUAGE plpgsql SECURITY INVOKER SET search_path TO '' AS $$
DECLARE actor uuid:=aureka_private.native_verified_write_actor(); b jsonb; a jsonb; key uuid;
BEGIN
 IF actor IS NULL OR aureka_private.native_verified_write_role() IS NULL THEN RAISE EXCEPTION 'Verified write context required' USING ERRCODE='42501'; END IF;
 IF TG_OP<>'INSERT' THEN b:=to_jsonb(OLD); END IF;
 IF TG_OP<>'DELETE' THEN a:=to_jsonb(NEW); END IF;
 key:=coalesce(a->>'id',b->>'id')::uuid;
 INSERT INTO aureka_quality.audit_log(actor_id,action,table_name,record_id,before_json,after_json)
 VALUES(actor,TG_OP,TG_TABLE_SCHEMA||'.'||TG_TABLE_NAME,key,
 CASE WHEN b IS NOT NULL THEN jsonb_strip_nulls(jsonb_build_object('status',b->'status','room_id',b->'room_id','profile_year',b->'profile_year','review_status',b->'review_status','updated_at',b->'updated_at')) END,
 CASE WHEN a IS NOT NULL THEN jsonb_strip_nulls(jsonb_build_object('status',a->'status','room_id',a->'room_id','profile_year',a->'profile_year','review_status',a->'review_status','updated_at',a->'updated_at')) END);
 RETURN CASE WHEN TG_OP='DELETE' THEN OLD ELSE NEW END;
END;
$$;
REVOKE ALL ON FUNCTION aureka_quality.audit_row_change() FROM PUBLIC;
CREATE FUNCTION aureka_quality.capture_spo_action_reference()
 RETURNS trigger
 LANGUAGE plpgsql
 SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare s aureka_quality.standard_operating_procedures%rowtype;
begin
 if new.source_kind<>'sop' then return new;end if;
 if new.unlinked_at is not null then
 update aureka_quality.spo_reference_history set withdrawn_at=new.unlinked_at,withdrawn_by=new.unlinked_by where sop_id=new.source_id and target_kind='action' and target_id=new.action_id and withdrawn_at is null;
 elsif tg_op='INSERT' or old.unlinked_at is not null then
 select * into s from aureka_quality.standard_operating_procedures where id=new.source_id for share;
 if not found or s.status<>'approved' or new.linked_by is null then raise exception 'Sumber SPO tidak tersedia.' using errcode='22023';end if;
 insert into aureka_quality.spo_reference_history(sop_id,target_kind,target_id,snapshot,status_at_link,linked_by,linked_at) values(s.id,'action',new.action_id,aureka_quality.spo_content_snapshot(s),s.status,new.linked_by,new.linked_at);
 end if;
 return new;
end;$function$
;
REVOKE ALL ON FUNCTION aureka_quality.capture_spo_action_reference() FROM PUBLIC;
CREATE FUNCTION aureka_quality.guard_standard_operating_procedure()
 RETURNS trigger
 LANGUAGE plpgsql
 SECURITY INVOKER
 SET search_path TO ''
AS $function$
DECLARE v_actor uuid:=aureka_private.native_verified_write_actor(); v_role text:=aureka_private.native_verified_write_role();
BEGIN
 IF v_actor IS NULL OR coalesce(v_role,'') NOT IN ('ADMIN','PMKP','MANAGEMENT','KABID','DIREKTUR') THEN
  RAISE EXCEPTION 'Akses pengelolaan SPO tidak diizinkan.' USING ERRCODE='42501';
 END IF;
 IF NEW.updated_by IS DISTINCT FROM v_actor THEN RAISE EXCEPTION 'updated_by harus menunjukkan pengguna aktif.' USING ERRCODE='42501'; END IF;
 IF TG_OP='INSERT' THEN
  IF NEW.created_by IS NULL THEN NEW.created_by:=v_actor; ELSIF NEW.created_by IS DISTINCT FROM v_actor THEN RAISE EXCEPTION 'created_by tidak dapat mewakili pengguna lain.' USING ERRCODE='42501'; END IF;
  IF NEW.status<>'draft' THEN RAISE EXCEPTION 'SPO baru harus dimulai sebagai draf.'; END IF;
  NEW.approved_by:=NULL; NEW.approved_at:=NULL;
 ELSE
  IF NEW.created_by IS DISTINCT FROM OLD.created_by THEN RAISE EXCEPTION 'Identitas pembuat SPO tidak dapat diubah.' USING ERRCODE='42501'; END IF;
  IF OLD.status IN ('approved','archived') AND ROW(
   NEW.title,NEW.document_number,NEW.revision_number,NEW.page_count,NEW.issue_date,NEW.approval_title,NEW.approval_name,NEW.approval_identifier,
   NEW.understanding,NEW.purpose,NEW.policy,NEW.procedure_steps,NEW.related_units,NEW.flowchart,NEW.source_file_name,NEW.source_file_mime_type,
   NEW.source_file_size_bytes,NEW.source_storage_path,NEW.source_sha256
  ) IS DISTINCT FROM ROW(
   OLD.title,OLD.document_number,OLD.revision_number,OLD.page_count,OLD.issue_date,OLD.approval_title,OLD.approval_name,OLD.approval_identifier,
   OLD.understanding,OLD.purpose,OLD.policy,OLD.procedure_steps,OLD.related_units,OLD.flowchart,OLD.source_file_name,OLD.source_file_mime_type,
   OLD.source_file_size_bytes,OLD.source_storage_path,OLD.source_sha256
  ) THEN RAISE EXCEPTION 'SPO yang disahkan terkunci. Buat revisi baru untuk mengubah isinya.'; END IF;
  IF OLD.status='archived' AND NEW.status IS DISTINCT FROM 'archived' THEN RAISE EXCEPTION 'Arsip SPO tidak dapat diaktifkan ulang. Buat revisi baru.'; END IF;
  IF OLD.status='approved' AND NEW.status NOT IN ('approved','archived') THEN RAISE EXCEPTION 'SPO yang telah disahkan hanya dapat diarsipkan.'; END IF;
 END IF;
 IF NEW.status='approved' AND (TG_OP='INSERT' OR OLD.status IS DISTINCT FROM 'approved') THEN
  IF coalesce(v_role,'') NOT IN ('ADMIN','PMKP','DIREKTUR') THEN RAISE EXCEPTION 'Pengesahan hanya dapat dilakukan oleh ADMIN, PMKP, atau Direktur.' USING ERRCODE='42501'; END IF;
  IF OLD.created_by=v_actor THEN RAISE EXCEPTION 'Pengesahan mandiri tidak diizinkan.' USING ERRCODE='42501'; END IF;
  IF OLD.status IS DISTINCT FROM 'pending_review' THEN RAISE EXCEPTION 'SPO harus diajukan untuk telaah sebelum pengesahan.'; END IF;
  IF nullif(btrim(NEW.document_number),'') IS NULL OR nullif(btrim(NEW.revision_number),'') IS NULL THEN RAISE EXCEPTION 'Nomor dokumen dan revisi wajib sebelum pengesahan.'; END IF;
  NEW.approved_by:=v_actor; NEW.approved_at:=now();
 END IF;
 IF TG_OP='UPDATE' AND OLD.status IN ('approved','archived') THEN NEW.approved_by:=OLD.approved_by; NEW.approved_at:=OLD.approved_at; ELSIF NEW.status<>'approved' THEN NEW.approved_by:=NULL; NEW.approved_at:=NULL; END IF;
 NEW.updated_at:=now();
 RETURN NEW;
END;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.guard_standard_operating_procedure() FROM PUBLIC;
CREATE FUNCTION aureka_system.guard_user_profile_security_fields() RETURNS trigger LANGUAGE plpgsql SECURITY INVOKER SET search_path TO '' AS $$
DECLARE actor uuid:=aureka_private.native_verified_write_actor(); role_code text:=aureka_private.native_verified_write_role();
BEGIN
 IF actor IS NULL THEN RAISE EXCEPTION 'Verified write context required' USING ERRCODE='42501'; END IF;
 IF role_code IS DISTINCT FROM 'ADMIN' THEN
  IF NEW.user_id<>actor OR NEW.role_id IS DISTINCT FROM OLD.role_id OR NEW.is_active IS DISTINCT FROM OLD.is_active
    OR NEW.primary_room_id IS DISTINCT FROM OLD.primary_room_id OR NEW.deactivated_at IS DISTINCT FROM OLD.deactivated_at
  THEN RAISE EXCEPTION 'Security fields are not editable' USING ERRCODE='42501'; END IF;
  IF ROW(NEW.must_change_password,NEW.must_change_password_at) IS DISTINCT FROM ROW(OLD.must_change_password,OLD.must_change_password_at)
    AND NOT (current_user='aureka_native_password_writer' AND OLD.must_change_password AND NOT NEW.must_change_password AND NEW.must_change_password_at IS NULL)
  THEN RAISE EXCEPTION 'Password flag requires verified rotation service' USING ERRCODE='42501'; END IF;
 END IF;
 IF NEW.user_id IS DISTINCT FROM OLD.user_id THEN RAISE EXCEPTION 'Profile identity is immutable' USING ERRCODE='42501'; END IF;
 IF NEW.username IS NOT NULL THEN
  NEW.username:=lower(btrim(NEW.username));
  IF NEW.username !~ '^[a-z0-9][a-z0-9._-]{2,29}$' THEN RAISE EXCEPTION 'USERNAME_INVALID' USING ERRCODE='22023'; END IF;
 END IF;
 RETURN NEW;
END;
$$;
REVOKE ALL ON FUNCTION aureka_system.guard_user_profile_security_fields() FROM PUBLIC;
-- Apply trigger registration only after all Rust writers establish native
-- verified session context, migrations and dedicated role grants.
-- CREATE TRIGGER trg_qi_profiles_audit AFTER INSERT OR DELETE OR UPDATE ON aureka_quality.indicator_profiles FOR EACH ROW EXECUTE FUNCTION aureka_quality.audit_row_change();
-- CREATE TRIGGER trg_qi_records_audit AFTER INSERT OR DELETE OR UPDATE ON aureka_quality.quality_records FOR EACH ROW EXECUTE FUNCTION aureka_quality.audit_row_change();
-- CREATE TRIGGER trg_qi_responses_audit AFTER INSERT OR DELETE OR UPDATE ON aureka_quality.quality_record_responses FOR EACH ROW EXECUTE FUNCTION aureka_quality.audit_row_change();
-- CREATE TRIGGER capture_spo_action_reference AFTER INSERT OR UPDATE OF unlinked_at ON aureka_governance.action_source_links FOR EACH ROW EXECUTE FUNCTION aureka_quality.capture_spo_action_reference();
-- CREATE TRIGGER standard_operating_procedures_guard BEFORE INSERT OR UPDATE ON aureka_quality.standard_operating_procedures FOR EACH ROW EXECUTE FUNCTION aureka_quality.guard_standard_operating_procedure();
-- CREATE TRIGGER guard_user_profile_security_fields BEFORE UPDATE ON aureka_system.user_profiles FOR EACH ROW EXECUTE FUNCTION aureka_system.guard_user_profile_security_fields();
COMMIT;
