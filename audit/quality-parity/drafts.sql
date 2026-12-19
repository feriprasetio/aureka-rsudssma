-- Only the disposable PostgreSQL instance in episodes.sh.
ALTER TABLE public.master_rooms ADD COLUMN is_active boolean DEFAULT true;
ALTER TABLE aureka_quality.audit_log ADD COLUMN id uuid PRIMARY KEY;
ALTER TABLE aureka_quality.audit_log ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.audit_log FORCE ROW LEVEL SECURITY;
CREATE SCHEMA aureka_governance;
CREATE TABLE aureka_governance.role_permissions(role_code text,permission text,granted boolean);
INSERT INTO aureka_governance.role_permissions SELECT code,unnest(ARRAY['quality.read.aggregate','patient.read.identifiable','patient.read.clinical_detail']),true FROM aureka_system.app_roles;
CREATE SCHEMA aureka_worksheets;
CREATE FUNCTION aureka_worksheets.identity_for(digest text) RETURNS TABLE(uid uuid,scope_room bigint) LANGUAGE sql AS $$
 SELECT user_id,primary_room_id FROM aureka_system.user_profiles WHERE is_active AND NOT must_change_password
 AND deactivated_at IS NULL AND encode(sha256(convert_to(user_id::text,'UTF8')),'hex')=digest
$$;
UPDATE aureka_quality.indicator_profiles SET options_json='[{"label":"Sesuai","code":1},{"label":"Tinjau","code":null,"review_required":true}]';
CREATE FUNCTION public.test_session(n int) RETURNS text LANGUAGE sql AS $$
 SELECT encode(sha256(convert_to(lpad(n::text,32,'0')::uuid::text,'UTF8')),'hex')
$$;

UPDATE aureka_quality.indicator_profiles SET indicator_type='IMP-Unit Audit Medis Stroke' WHERE code='26.2';
UPDATE aureka_quality.indicator_profiles SET indicator_type='IMP-Unit Audit Medis Carcinoma Mammae' WHERE code='34.2';
INSERT INTO aureka_system.app_roles VALUES
 (5,true,'PMKP'),(6,true,'DIREKTUR'),(7,true,'KABID'),(8,true,'MANAGEMENT'),(9,true,'DEWAN_PENGAWAS');
INSERT INTO aureka_system.user_profiles SELECT lpad(n::text,32,'0')::uuid,n,true,false,NULL,6 FROM generate_series(5,9) n;
INSERT INTO aureka_governance.role_permissions SELECT code,unnest(ARRAY['quality.read.aggregate','patient.read.identifiable','patient.read.clinical_detail']),true FROM aureka_system.app_roles WHERE id>=5;

UPDATE aureka_quality.indicator_profiles SET schema_json='{"input_mode":"free_text_event"}',
 options_json='[{"label":"Terjadi kekosongan obat","code":3},{"label":"Tidak terjadi kekosongan obat","code":1}]'
 WHERE code IN ('22.2','23.2');
