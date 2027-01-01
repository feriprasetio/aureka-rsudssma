-- Native database row integrity candidates. Apply only after data import,
-- projection dependencies, review of alternate writers and RLS policies.
-- Staging purge is intentional only after committed/cancelled transition;
-- verify evidence retention and backups before activation. No production grants.
BEGIN;
CREATE FUNCTION aureka_private.sync_episode_diagnosis_read_projection()
 RETURNS trigger
 LANGUAGE plpgsql
 SECURITY INVOKER
 SET search_path TO ''
AS $function$
BEGIN
 IF NEW.measurement_grain='patient_episode' AND NEW.archived_at IS NULL AND NEW.status<>'archived' THEN
  IF TG_OP='UPDATE' THEN
   IF OLD.core_data IS NOT DISTINCT FROM NEW.core_data AND OLD.subject_json IS NOT DISTINCT FROM NEW.subject_json
   AND OLD.measurement_grain=NEW.measurement_grain AND OLD.archived_at IS NOT DISTINCT FROM NEW.archived_at AND OLD.status<>'archived'
   AND EXISTS(SELECT 1 FROM aureka_private.episode_diagnosis_read_projection p WHERE p.record_id=NEW.id AND p.discharge_present IS NOT NULL)
   THEN RETURN NEW; END IF;
  END IF;
  INSERT INTO aureka_private.episode_diagnosis_read_projection(record_id,dob,diagnosis_documents,mrn_normalized,is_inpatient,discharge_present,los_days)
  SELECT NEW.id,p.dob,p.diagnosis_documents,m.mrn_normalized,m.is_inpatient,m.discharge_present,m.los_days
  FROM aureka_private.project_episode_diagnosis(NEW.core_data,NEW.subject_json) p
  CROSS JOIN aureka_private.project_episode_metrics(NEW.core_data) m
  ON CONFLICT(record_id) DO UPDATE SET dob=excluded.dob,diagnosis_documents=excluded.diagnosis_documents,
  mrn_normalized=excluded.mrn_normalized,is_inpatient=excluded.is_inpatient,discharge_present=excluded.discharge_present,los_days=excluded.los_days;
 ELSE
  DELETE FROM aureka_private.episode_diagnosis_read_projection WHERE record_id=NEW.id;
 END IF;
 RETURN NEW;
END;
$function$
;
REVOKE ALL ON FUNCTION aureka_private.sync_episode_diagnosis_read_projection() FROM PUBLIC;

CREATE FUNCTION aureka_quality.clear_system_warning_actor()
 RETURNS trigger
 LANGUAGE plpgsql
 SECURITY INVOKER
 SET search_path TO ''
AS $function$ BEGIN IF NEW.reviewed_by IS NOT NULL THEN NEW.system_actor:=NULL; END IF; RETURN NEW; END $function$
;
REVOKE ALL ON FUNCTION aureka_quality.clear_system_warning_actor() FROM PUBLIC;

CREATE FUNCTION aureka_quality.purge_quality_import_staging_payload()
 RETURNS trigger
 LANGUAGE plpgsql
 SECURITY INVOKER
 SET search_path TO ''
AS $function$
BEGIN
  IF NEW.status IN ('committed','cancelled')
     AND OLD.status IS DISTINCT FROM NEW.status THEN
    DELETE FROM aureka_quality.quality_import_batch_rows WHERE batch_id=NEW.id;
    DELETE FROM aureka_quality.quality_import_batch_errors WHERE batch_id=NEW.id;
  END IF;
  RETURN NEW;
END;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.purge_quality_import_staging_payload() FROM PUBLIC;

CREATE FUNCTION aureka_quality.sync_timestamps()
 RETURNS trigger
 LANGUAGE plpgsql
 SECURITY INVOKER
 SET search_path TO ''
AS $function$ begin new.updated_at = now(); return new; end; $function$
;
REVOKE ALL ON FUNCTION aureka_quality.sync_timestamps() FROM PUBLIC;

CREATE FUNCTION aureka_quality.touch_staff_directory_updated_at()
 RETURNS trigger
 LANGUAGE plpgsql
 SECURITY INVOKER
 SET search_path TO ''
AS $function$
begin
  new.updated_at := now();
  return new;
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_quality.touch_staff_directory_updated_at() FROM PUBLIC;

CREATE FUNCTION aureka_system.track_user_deactivation()
 RETURNS trigger
 LANGUAGE plpgsql
 SECURITY INVOKER
 SET search_path TO ''
AS $function$
begin
  if new.is_active is distinct from old.is_active then
    new.deactivated_at := case when new.is_active then null else now() end;
  end if;
  return new;
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_system.track_user_deactivation() FROM PUBLIC;
CREATE TRIGGER zz_episode_diagnosis_read_projection AFTER INSERT OR UPDATE OF core_data, subject_json, measurement_grain, archived_at, status ON aureka_quality.quality_records FOR EACH ROW EXECUTE FUNCTION aureka_private.sync_episode_diagnosis_read_projection();
CREATE TRIGGER clear_system_warning_actor BEFORE INSERT OR UPDATE ON aureka_quality.quality_reconciliation_warning_reviews FOR EACH ROW EXECUTE FUNCTION aureka_quality.clear_system_warning_actor();
CREATE TRIGGER quality_import_purge_staging_payload AFTER UPDATE OF status ON aureka_quality.quality_import_batches FOR EACH ROW WHEN ((new.status = ANY (ARRAY['committed'::text, 'cancelled'::text])) AND old.status IS DISTINCT FROM new.status) EXECUTE FUNCTION aureka_quality.purge_quality_import_staging_payload();
CREATE TRIGGER trg_qi_profiles_updated BEFORE UPDATE ON aureka_quality.indicator_profiles FOR EACH ROW EXECUTE FUNCTION aureka_quality.sync_timestamps();
CREATE TRIGGER trg_qi_records_updated BEFORE UPDATE ON aureka_quality.quality_records FOR EACH ROW EXECUTE FUNCTION aureka_quality.sync_timestamps();
CREATE TRIGGER trg_qi_responses_updated BEFORE UPDATE ON aureka_quality.quality_record_responses FOR EACH ROW EXECUTE FUNCTION aureka_quality.sync_timestamps();
CREATE TRIGGER staff_directory_touch_updated_at BEFORE UPDATE ON aureka_quality.staff_directory FOR EACH ROW EXECUTE FUNCTION aureka_quality.touch_staff_directory_updated_at();
CREATE TRIGGER track_user_deactivation BEFORE UPDATE ON aureka_system.user_profiles FOR EACH ROW EXECUTE FUNCTION aureka_system.track_user_deactivation();
COMMIT;
