-- Transitional set-based queries; verified actor context supplied by Rust only.
-- Read-only invoker functions; never grant direct user execution.
BEGIN;
CREATE FUNCTION aureka_private.native_read_quality_excel_mapping_ai_context(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_room_id bigint, p_profile_year integer)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE
 SECURITY INVOKER
 SET search_path TO ''
AS $function$
DECLARE
  v_role text := p_native_role;
  v_profiles jsonb;
BEGIN
  IF p_native_actor IS NULL THEN RAISE EXCEPTION 'Autentikasi diperlukan.' USING ERRCODE='28000'; END IF;
  IF COALESCE(v_role,'') NOT IN ('ADMIN','PMKP') THEN
    RAISE EXCEPTION 'NARA AI untuk pemetaan Excel massal hanya tersedia bagi Admin/PMKP.' USING ERRCODE='42501';
  END IF;
  IF NOT (p_room_id=ANY(p_native_rooms)) THEN
    RAISE EXCEPTION 'Akses ke unit untuk bantuan NARA tidak diberikan.' USING ERRCODE='42501';
  END IF;
  SELECT COALESCE(jsonb_agg(jsonb_build_object(
    'id',ip.id,'code',ip.code,'title',ip.title,
    'header_label',ip.schema_json->>'header_label',
    'header_aliases',COALESCE(ip.schema_json->'excel_header_aliases','[]'::jsonb),
    'options_count',jsonb_array_length(COALESCE(ip.options_json,'[]'::jsonb))
  ) ORDER BY ip.code),'[]'::jsonb)
  INTO v_profiles
  FROM aureka_quality.indicator_profiles ip
  WHERE ip.room_id=p_room_id AND ip.profile_year=p_profile_year
    AND ip.is_active=true AND ip.status='published';

  RETURN jsonb_build_object('room_id',p_room_id,'profile_year',p_profile_year,'profiles',v_profiles);
END;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_quality_excel_mapping_ai_context(uuid,text,bigint[],text[],bigint, integer) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_quality_import_operation_history(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_room_id bigint, p_year integer)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
DECLARE v_user uuid:=p_native_actor; v_role text:=p_native_role;
BEGIN
 IF v_user IS NULL OR coalesce(v_role,'') NOT IN ('ADMIN','PMKP','PIC')
 OR p_room_id IS NULL OR p_year IS NULL OR p_year NOT BETWEEN 2000 AND 2100
 OR NOT coalesce((p_room_id=ANY(p_native_rooms)),false) THEN
  RAISE EXCEPTION 'Akses riwayat impor tidak diberikan.' USING ERRCODE='42501';
 END IF;
 RETURN jsonb_build_object('room_id',p_room_id,'year',p_year,'rows',
 coalesce((
 SELECT jsonb_agg(jsonb_build_object('id',b.id,'status',b.status,'expected_rows',b.expected_rows,
 'staged_rows',CASE WHEN b.status IN ('validated','committed') THEN b.expected_rows
  WHEN jsonb_typeof(b.summary_json->'staged_rows')='number'
   AND (b.summary_json->>'staged_rows') ~ '^[0-9]{1,5}$'
   THEN least(b.expected_rows,(b.summary_json->>'staged_rows')::integer)
  WHEN b.expected_rows=0 THEN 0 ELSE NULL END,
 'created_at',b.created_at,'updated_at',b.updated_at,'committed_at',b.committed_at)
 ORDER BY b.created_at DESC,b.id DESC)
 FROM (SELECT id,status,expected_rows,summary_json,created_at,updated_at,committed_at
  FROM aureka_quality.quality_import_batches
  WHERE created_by=v_user AND room_id=p_room_id AND profile_year=p_year
  AND (import_mode='data_only' OR v_role='ADMIN')
  ORDER BY created_at DESC,id DESC LIMIT 50) b
 ),'[]'::jsonb));
END;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_quality_import_operation_history(uuid,text,bigint[],text[],bigint, integer) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_unified_import_history(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[])
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
DECLARE v_uid uuid:=p_native_actor; v_role text:=p_native_role; v_result jsonb;
BEGIN
 IF v_uid IS NULL OR NOT coalesce((p_native_actor IS NOT NULL),false) OR coalesce(v_role,'') NOT IN ('ADMIN','PMKP','PIC','MANAGEMENT','KABID','DIREKTUR') THEN RAISE EXCEPTION 'Akses riwayat impor ditolak.' USING ERRCODE='42501'; END IF;
 SELECT coalesce(jsonb_agg(to_jsonb(t) ORDER BY t.created_at DESC),'[]'::jsonb) INTO v_result FROM (
 SELECT id,'mutu'::text module_key,profile_year,room_id,status,expected_rows,created_at,committed_at FROM aureka_quality.quality_import_batches WHERE created_by=v_uid AND (room_id=ANY(p_native_rooms))
 UNION ALL SELECT id,module_key,profile_year,NULL::bigint,'committed',expected_rows,created_at,created_at FROM aureka_quality.unified_import_receipts WHERE actor_id=v_uid
 ORDER BY created_at DESC LIMIT 100
 ) t;
 RETURN v_result;
END $function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_unified_import_history(uuid,text,bigint[],text[]) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_list_import_summary_jobs(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_room_id bigint, p_year integer)
 RETURNS jsonb
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
DECLARE u uuid:=p_native_actor; v_role text;
BEGIN
 v_role:=aureka_private.quality_import_summary_role(u,p_room_id);
 IF u IS NULL OR p_room_id IS NULL OR p_room_id<=0 OR p_year IS NULL OR p_year NOT BETWEEN 2000 AND 2100 OR v_role IS NULL THEN
 RAISE EXCEPTION 'Akses pekerjaan tidak diberikan.' USING ERRCODE='42501'; END IF;
 RETURN jsonb_build_object('room_id',p_room_id,'year',p_year,'rows',coalesce((
 SELECT jsonb_agg(jsonb_build_object('id',j.id,'status',j.status,'created_at',j.created_at,'finished_at',j.finished_at,
 'result',CASE WHEN j.status='completed' AND (v_role='ADMIN' OR j.result->>'scope'='data_only') THEN j.result ELSE NULL END)
 ORDER BY j.created_at DESC,j.id DESC)
 FROM (SELECT id,status,created_at,finished_at,result FROM aureka_private.quality_import_summary_jobs
 WHERE owner_id=u AND room_id=p_room_id AND profile_year=p_year ORDER BY created_at DESC,id DESC LIMIT 30) j
 ),'[]'::jsonb));
END;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_list_import_summary_jobs(uuid,text,bigint[],text[],bigint, integer) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_pmkp_list_pic_recipients(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_room_id bigint)
 RETURNS TABLE(user_id uuid, display_name text, email text, room_id bigint, room_name text, role_code text)
 LANGUAGE plpgsql
 STABLE SECURITY INVOKER
 SET search_path TO ''
AS $function$
begin
  if p_native_actor is null or not (p_native_role IN ('ADMIN','PMKP','MANAGEMENT')) then
    raise exception 'Hanya pengelola Sekretariat yang dapat memilih PIC penerima.' using errcode='42501';
  end if;
  return query
  select distinct up.user_id,up.full_name,coalesce(up.email,au.email),mr.id,mr.name,ar.code
  from aureka_system.user_profiles up
  join aureka_system.app_roles ar on ar.id=up.role_id and ar.is_active
  JOIN aureka_auth.auth_users au on au.id=up.user_id
  join lateral (
    select up.primary_room_id as assigned_room_id where up.primary_room_id is not null
    union
    select ura.room_id from aureka_system.user_room_assignments ura
      where ura.user_id=up.user_id and ura.is_active=true
  ) assignments on true
  join public.master_rooms mr on mr.id=assignments.assigned_room_id
  where mr.is_active AND mr.id=ANY(p_native_rooms) AND au.disabled_at IS NULL AND up.deactivated_at IS NULL AND up.is_active=true and not coalesce(up.must_change_password,true)
    and ar.code='PIC'
    and (p_room_id is null or mr.id=p_room_id)
    and (p_room_id is null or ((p_room_id IS NULL AND p_native_role IN ('ADMIN','PMKP')) OR p_room_id=ANY(p_native_rooms)))
  order by up.full_name,mr.name;
end;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_pmkp_list_pic_recipients(uuid,text,bigint[],text[],bigint) FROM PUBLIC;

CREATE FUNCTION aureka_private.native_read_indicator_result_read_page(p_native_actor uuid, p_native_role text, p_native_rooms bigint[], p_native_permissions text[], p_year integer, p_room bigint, p_after_created_at timestamp with time zone, p_after_id uuid, p_limit integer)
 RETURNS jsonb
 LANGUAGE plpgsql
 SECURITY INVOKER
 STABLE
 SET search_path TO ''
 SET plan_cache_mode TO 'force_custom_plan'
AS $function$
begin
  return (
  with bounded as materialized (
    select r.id, r.room_id, r.profile_year, r.record_date, r.status, r.created_at,
      r.updated_at, r.measurement_grain, r.core_data
    from aureka_quality.quality_records r
    where r.room_id=ANY(p_native_rooms) AND r.profile_year = p_year
      and (p_room is null or r.room_id = p_room)
      and r.archived_at is null
      and r.status <> 'archived'
      and r.created_at <= coalesce(p_after_created_at, 'infinity'::timestamptz)
      and (
        (p_after_created_at is null and p_after_id is null)
        or (
          r.created_at <= p_after_created_at
          and (r.created_at < p_after_created_at or r.id > p_after_id)
        )
      )
    order by r.created_at desc, r.id
    limit least(greatest(coalesce(p_limit, 1), 1), 500)
  ), page as materialized (
    select b.id, b.room_id, b.profile_year, b.record_date, b.status, b.created_at,
      b.updated_at, b.measurement_grain,
      b.core_data->'indicator_values' as indicator_values,
      b.core_data->'source_import' as source_import,
      b.core_data->>'record_date' as core_record_date,
      b.core_data->>'admission_at' as admission_at,
      b.core_data->>'admit' as admit
    from bounded b
  ), profiles as materialized (
    select ip.id, ip.code
    from aureka_quality.indicator_profiles ip
    where ip.room_id=ANY(p_native_rooms) AND ip.profile_year = p_year and ip.status = 'published' and ip.is_active
      and (p_room is null or ip.room_id = p_room)
  ), page_responses as materialized (
    select rr.record_id, rr.indicator_id, rr.id, rr.review_status,
      rr.response_code, rr.response_label, rr.raw_value
    from aureka_quality.quality_record_responses rr
    where rr.record_id = any(array(select page.id from page))
  ), responses as (
    select rr.record_id, jsonb_agg(jsonb_build_object(
      'record_id', rr.record_id,
      'indicator_id', rr.indicator_id,
      'review_status', rr.review_status,
      'response_code', case when not stored.present then rr.response_code end,
      'response_label', case when not stored.present then rr.response_label end,
      'raw_value', case when not stored.present then rr.raw_value end
    ) order by rr.indicator_id, rr.id) as summary
    from page_responses rr
    join page p on p.id = rr.record_id
    join profiles ip on ip.id = rr.indicator_id
    cross join lateral (
      select coalesce(jsonb_typeof(coalesce(
        p.indicator_values->ip.code,
        p.indicator_values->ip.id::text
      )) in ('object', 'array'), false) as present
    ) stored
    group by rr.record_id
  )
  select coalesce(jsonb_agg(
    jsonb_build_object(
      'id', p.id,
      'room_id', p.room_id,
      'profile_year', p.profile_year,
      'record_date', p.record_date,
      'status', p.status,
      'created_at', p.created_at,
      'updated_at', p.updated_at,
      'measurement_grain', p.measurement_grain,
      'indicator_values', p.indicator_values,
      'source_import', p.source_import,
      'core_record_date', p.core_record_date,
      'admission_at', p.admission_at,
      'admit', p.admit,
      'review_rows', coalesce(responses.summary, '[]'::jsonb)
    ) order by p.created_at desc, p.id
  ), '[]'::jsonb)
  from page p
  left join responses on responses.record_id = p.id
  );
end;
$function$;
REVOKE ALL ON FUNCTION aureka_private.native_read_indicator_result_read_page(uuid,text,bigint[],text[],integer, bigint, timestamp with time zone, uuid, integer) FROM PUBLIC;

COMMIT;
