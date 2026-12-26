-- One transaction. Rehearse with audit/quality-parity/episodes.sh --drafts before approval.
-- No login password, production binding or application role changes in this file.
BEGIN;
CREATE ROLE aureka_episode_runtime NOLOGIN NOINHERIT NOSUPERUSER NOCREATEDB NOCREATEROLE NOBYPASSRLS;
CREATE ROLE aureka_episode_writer NOLOGIN NOINHERIT NOSUPERUSER NOCREATEDB NOCREATEROLE NOBYPASSRLS;
GRANT aureka_episode_writer TO CURRENT_USER;
GRANT USAGE ON SCHEMA aureka_quality TO aureka_episode_runtime, aureka_episode_writer;
-- Private identity lookup. The holder cannot supply a user id or a role.
CREATE FUNCTION aureka_quality.episode_actor(digest text, unit bigint) RETURNS uuid
LANGUAGE sql STABLE SECURITY DEFINER SET search_path=pg_catalog AS $body$
 SELECT i.uid FROM aureka_worksheets.identity_for(digest) i
 JOIN aureka_system.user_profiles p ON p.user_id=i.uid
 JOIN aureka_system.app_roles r ON r.id=p.role_id AND r.is_active
 JOIN public.master_rooms m ON m.id=unit AND m.is_active
 WHERE r.code IN ('ADMIN','PMKP','PIC') AND
   (SELECT count(DISTINCT g.permission)=3 FROM aureka_governance.role_permissions g WHERE g.role_code=r.code
          AND g.permission IN ('quality.read.aggregate','patient.read.identifiable','patient.read.clinical_detail') AND g.granted)
   AND (r.code IN ('ADMIN','PMKP') OR i.scope_room=unit OR EXISTS(
       SELECT FROM aureka_system.user_room_assignments a WHERE a.user_id=i.uid AND a.is_active AND a.room_id=unit))
$body$;
REVOKE ALL ON FUNCTION aureka_quality.episode_actor(text,bigint) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_quality.episode_actor(text,bigint) TO aureka_episode_writer;

-- Independent RLS limits the function owner to the active room, year (2026/2027), and its own drafts.
CREATE POLICY episode_profiles ON aureka_quality.indicator_profiles FOR SELECT TO aureka_episode_writer
 USING (room_id=current_setting('app.episode_room',true)::bigint AND profile_year IN (2026, 2027) AND is_active AND status='published');
CREATE POLICY episode_owner ON aureka_quality.quality_records TO aureka_episode_writer
 USING (entered_by=current_setting('app.episode_actor',true)::uuid AND room_id=current_setting('app.episode_room',true)::bigint
 AND profile_year IN (2026, 2027) AND measurement_grain IN ('patient_episode','event','activity','daily_metric','provider_day')
 AND status='draft' AND archived_at IS NULL
 AND validated_at IS NULL AND validated_by IS NULL AND core_data->>'editor'='episode-v1');
CREATE POLICY episode_answers ON aureka_quality.quality_record_responses TO aureka_episode_writer
 USING (EXISTS(SELECT FROM aureka_quality.quality_records q WHERE q.id=record_id));
CREATE POLICY episode_log ON aureka_quality.audit_log FOR INSERT TO aureka_episode_writer
 WITH CHECK (actor_id=current_setting('app.episode_actor',true)::uuid AND action='episode_draft_save'
 AND table_name='quality_records' AND EXISTS(SELECT FROM aureka_quality.quality_records q WHERE q.id=record_id));
GRANT SELECT ON aureka_quality.indicator_profiles TO aureka_episode_writer;
GRANT SELECT,INSERT,UPDATE(record_date,subject_key,subject_json,core_data,review_required,updated_at)
 ON aureka_quality.quality_records TO aureka_episode_writer;
GRANT SELECT,INSERT,DELETE ON aureka_quality.quality_record_responses TO aureka_episode_writer;
GRANT INSERT ON aureka_quality.audit_log TO aureka_episode_writer;

CREATE FUNCTION aureka_quality.episode_draft(digest text, unit bigint, payload jsonb, p_year integer DEFAULT 2026)
RETURNS jsonb LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $body$
DECLARE
 actor uuid; profiles jsonb; fingerprint text; rec uuid; rev integer;
 fields jsonb; answers jsonb; core jsonb; day date; mr text; entry text;
 resolved jsonb; drafts jsonb; needs_review boolean; v_grain text; v_year integer;
BEGIN
 v_year := coalesce(p_year, 2026);
 IF unit IS NULL OR unit NOT BETWEEN 1 AND 38 OR v_year NOT IN (2026, 2027)
    OR digest IS NULL OR digest !~ '^[0-9a-f]{64}$' THEN RETURN '{"status":403}'; END IF;
 actor:=aureka_quality.episode_actor(digest,unit);
 IF actor IS NULL THEN RETURN '{"status":403}'; END IF;
 IF NOT (SELECT count(*)=4 AND bool_and(c.relrowsecurity AND c.relforcerowsecurity AND NOT pg_has_role(current_user,c.relowner,'MEMBER'))
       FROM pg_class c WHERE c.relnamespace='aureka_quality'::regnamespace
         AND c.relname IN ('indicator_profiles','quality_records','quality_record_responses','audit_log'))
    OR (SELECT rolsuper OR rolbypassrls FROM pg_roles WHERE rolname=current_user)
 THEN RETURN '{"status":503}'; END IF;
 PERFORM set_config('app.episode_room',unit::text,true),set_config('app.episode_actor',actor::text,true);
 v_grain := CASE
   WHEN unit = 5 THEN 'daily_metric'
   WHEN unit = 11 THEN 'provider_day'
   WHEN unit IN (1, 3, 29) THEN 'event'
   WHEN unit IN (2, 15, 16, 17, 28, 30, 38) THEN 'activity'
   ELSE 'patient_episode'
 END;
 SELECT jsonb_agg(jsonb_build_object('id',id,'code',code,'title',title,'version',version,
     'indicator_type',indicator_type,'input_mode',schema_json->>'input_mode','options_json',options_json,
     'measurement_grain',measurement_grain,'target_operator',target_operator,'target_value',target_value,'target_text',target_text)
     ORDER BY length(code),code,id) INTO profiles
 FROM aureka_quality.indicator_profiles
 WHERE room_id=unit AND profile_year=v_year AND status='published' AND is_active
 HAVING count(*) BETWEEN 1 AND 64 AND count(DISTINCT code)=count(*)
    AND bool_and(code ~ ('^'||unit||'[.][0-9]+$') AND jsonb_typeof(options_json)='array');
 IF profiles IS NULL THEN RETURN '{"status":403}'; END IF;
 fingerprint:=encode(sha256(convert_to(profiles::text,'UTF8')),'hex');
 IF payload IS NULL THEN
   SELECT coalesce(jsonb_agg(d),'[]') INTO drafts FROM (
     SELECT id,record_date,core_data->'revision' AS revision,core_data->'form_fields' AS fields,
        core_data->'indicator_values' AS answers,core_data->'catalog' AS catalog
     FROM aureka_quality.quality_records WHERE entered_by=actor AND room_id=unit AND profile_year=v_year
     ORDER BY updated_at DESC,id LIMIT 10
   ) d;
   RETURN jsonb_build_object('status',200,'room',unit,'profile_year',v_year,'grain',v_grain,'id',gen_random_uuid(),'catalog',fingerprint,
     'profiles',profiles,'drafts',drafts);
 END IF;
 IF payload->>'catalog' IS DISTINCT FROM fingerprint THEN RETURN '{"status":409}'; END IF;
 IF jsonb_typeof(payload->'id') IS DISTINCT FROM 'string'
    OR (payload->>'id') !~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
    OR payload->>'id'='00000000-0000-0000-0000-000000000000'
    OR jsonb_typeof(payload->'revision') IS DISTINCT FROM 'number'
    OR (payload->>'revision') !~ '^[0-9]{1,10}$'
    OR octet_length(payload::text)>65536
    OR jsonb_typeof(payload->'fields') IS DISTINCT FROM 'object'
    OR jsonb_typeof(payload->'answers') IS DISTINCT FROM 'object'
    OR payload - ARRAY['id','revision','catalog','answers','fields'] <> '{}'
 THEN RETURN '{"status":400}'; END IF;
 fields:=payload->'fields'; answers:=payload->'answers';
 IF (payload->>'revision')::bigint>=2147483647
    OR EXISTS(SELECT FROM jsonb_each(fields) f WHERE jsonb_typeof(f.value)<>'string'
              OR octet_length(f.value#>>'{}')>2048)
    OR EXISTS(SELECT FROM jsonb_each(answers) a WHERE jsonb_typeof(a.value)<>'object')
 THEN RETURN '{"status":400}'; END IF;
 rec:=(payload->>'id')::uuid; rev:=(payload->>'revision')::integer;
 entry:=fields->>(CASE unit
    WHEN 1 THEN 'Tanggal Aduan' WHEN 2 THEN 'Tanggal Keluhan' WHEN 3 THEN 'Tanggal Permintaan'
    WHEN 5 THEN 'Tanggal pengamatan' WHEN 6 THEN 'Waktu Masuk' WHEN 10 THEN 'Waktu Permintaan'
    WHEN 11 THEN 'Tanggal pengamatan' WHEN 12 THEN 'Tanggal Dilayani' WHEN 15 THEN 'Tanggal Pertemuan'
    WHEN 16 THEN 'Tanggal Pengamatan' WHEN 17 THEN 'Tanggal Pengukuran' WHEN 28 THEN 'Tanggal Audit'
    WHEN 29 THEN 'Tanggal Lapor' WHEN 30 THEN 'Tanggal Mulai Praktek' WHEN 31 THEN 'Tanggal Berkunjung'
    WHEN 34 THEN 'Tanggal Kunjungan' WHEN 35 THEN 'Tanggal Visite' WHEN 38 THEN 'Tanggal pengamatan'
    ELSE 'Tanggal Masuk' END);
 IF entry IS NULL OR NOT pg_input_is_valid(left(entry,10),'date')
    OR left(entry,5) <> (v_year::text || '-')
 THEN RETURN '{"status":400}'; END IF;
 day:=left(entry,10)::date;
 mr:=coalesce(nullif(btrim(fields->>(CASE WHEN unit=36 THEN 'No. RM' ELSE 'No. Rekam Medis' END)),''),
     nullif(btrim(fields->>'Nama Pasien'),''),
     nullif(btrim(fields->>'Gangguan IT'),''),
     nullif(btrim(fields->>'Nama Mahasiswa'),''),
     nullif(btrim(fields->>'Insiden yang Terjadi'),''),
     nullif(btrim(fields->>'Alur layanan'),''),
     nullif(btrim(fields->>'Dokter'),''),
     'draft:' || rec::text);
 IF day IS NULL OR extract(year FROM day)<>v_year THEN RETURN '{"status":400}'; END IF;
 SELECT coalesce(jsonb_agg(jsonb_build_object('id',p->>'id','value',a.value,
    'pending',coalesce((o->>'review_required')::boolean,false) OR o->>'code' IS NULL)),'[]')
 INTO resolved FROM jsonb_each(answers) a
 JOIN jsonb_array_elements(profiles) p ON p->>'code'=a.key
 CROSS JOIN LATERAL jsonb_array_elements(p->'options_json') o
 WHERE jsonb_typeof(a.value->'answer')='string'
    AND octet_length(a.value->>'answer') BETWEEN 1 AND 2048
    AND o->>'label'=a.value->>'answer' AND coalesce(o->'code','null')=a.value->'code'
    AND a.value - ARRAY['answer','code','free_text']='{}'
    AND CASE WHEN p->>'input_mode'='free_text_event'
      THEN (o->>'code'='1' AND (NOT (a.value ? 'free_text') OR a.value->'free_text'='""'::jsonb))
        OR (o->>'code'='3' AND jsonb_typeof(a.value->'free_text')='string'
            AND octet_length(a.value->>'free_text') BETWEEN 1 AND 512
            AND (a.value->>'free_text') ~ '[^[:space:]]')
      ELSE NOT (a.value ? 'free_text') END;
 IF jsonb_array_length(resolved)<>(SELECT count(*) FROM jsonb_object_keys(answers))
    OR jsonb_array_length(resolved)<>(SELECT count(DISTINCT v->>'id') FROM jsonb_array_elements(resolved) v)
    THEN RETURN '{"status":400}'; END IF;
 needs_review:=EXISTS(SELECT FROM jsonb_array_elements(resolved) v WHERE v->'pending'='true');
 core:=jsonb_build_object('editor','episode-v1','catalog',fingerprint,'revision',rev+1,'profile_year',v_year,
   'room_id',unit,'measurement_grain',v_grain,'patient_name',fields->>'Nama Pasien',
   'medical_record_no',mr,'record_date',entry,'admission_at',entry,'form_fields',fields,'indicator_values',answers);
 IF rev=0 THEN
   INSERT INTO aureka_quality.quality_records(id,room_id,profile_year,measurement_grain,record_date,subject_key,
       subject_json,core_data,status,review_required,entered_by)
    VALUES(rec,unit,v_year,v_grain,day,mr,core,core,'draft',needs_review,actor)
    ON CONFLICT DO NOTHING;
 ELSE
   UPDATE aureka_quality.quality_records SET record_date=day,subject_key=mr,subject_json=core,core_data=core,
      review_required=needs_review,updated_at=clock_timestamp()
    WHERE id=rec AND entered_by=actor AND room_id=unit AND profile_year=v_year AND status='draft' AND core_data->>'catalog'=fingerprint
       AND core_data->>'revision'=rev::text AND NOT EXISTS (SELECT FROM aureka_quality.quality_record_responses
          WHERE record_id=rec AND (classified_by IS NOT NULL OR review_status='classified'));
 END IF;
 IF NOT FOUND THEN RETURN '{"status":409}'; END IF;
 DELETE FROM aureka_quality.quality_record_responses WHERE record_id=rec;
 INSERT INTO aureka_quality.quality_record_responses(record_id,indicator_id,response_label,response_code,raw_value,other_text,review_status)
   SELECT rec,(v->>'id')::uuid,v->'value'->>'answer',(v->'value'->>'code')::smallint,v->'value',nullif(btrim(v->'value'->>'free_text'),''),
        CASE WHEN v->'pending'='true' THEN 'pending' ELSE 'not_required' END FROM jsonb_array_elements(resolved) v;
 INSERT INTO aureka_quality.audit_log(id,actor_id,action,table_name,record_id,after_json)
 VALUES(gen_random_uuid(),actor,'episode_draft_save','quality_records',rec,
   jsonb_build_object('revision',rev+1,'room_id',unit,'profile_year',v_year,'responses',jsonb_array_length(resolved)));
 RETURN jsonb_build_object('status',200,'room',unit,'profile_year',v_year,'id',rec,'revision',rev+1,
    'checks',(SELECT coalesce(jsonb_object_agg(p->>'code',coalesce(p->>'indicator_type','')),'{}')
              FROM jsonb_array_elements(profiles) p WHERE answers ? (p->>'code')));
END
$body$;
REVOKE ALL ON FUNCTION aureka_quality.episode_draft(text,bigint,jsonb,integer) FROM PUBLIC;
GRANT CREATE ON SCHEMA aureka_quality TO aureka_episode_writer;
ALTER FUNCTION aureka_quality.episode_draft(text,bigint,jsonb,integer) OWNER TO aureka_episode_writer;
REVOKE CREATE ON SCHEMA aureka_quality FROM aureka_episode_writer;
GRANT EXECUTE ON FUNCTION aureka_quality.episode_draft(text,bigint,jsonb,integer) TO aureka_episode_runtime;
REVOKE aureka_episode_writer FROM CURRENT_USER;
COMMIT;
