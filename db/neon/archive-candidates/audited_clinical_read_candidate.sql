-- Trusted internal query adapters. Only writes are access-audit inserts.
-- No direct client grants. NARA output must pass a separate de-identification gate.
BEGIN;
CREATE FUNCTION aureka_private.native_nara_clinical_summary(p_native_actor uuid,p_native_role text,p_native_rooms bigint[],p_native_permissions text[],p_year integer,p_room bigint,p_limit integer)
 RETURNS jsonb
 LANGUAGE plpgsql
 SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare
  v_year integer := coalesce(p_year, extract(year from (pg_catalog.now() at time zone 'Asia/Pontianak'))::integer);
  v_role text;
  v_rooms bigint[];
  v_patient_source_rows bigint := 0;
  v_patient_index_context jsonb := '{}'::jsonb;
  v_episode_count bigint := 0;
  v_episode_patient_count bigint := 0;
  v_episode_missing_mrn bigint := 0;
  v_episode_diagnosis_rows bigint := 0;
  v_episode_group_count integer := 0;
  v_episode_suppressed_count integer := 0;
  v_episode_reportable_count integer := 0;
  v_episode_context jsonb := '{}'::jsonb;
  v_patient_count bigint := 0;
  v_missing_mrn bigint := 0;
  v_group_count integer := 0;
  v_suppressed integer := 0;
  v_basis text := 'no_clinical_data';
  v_top jsonb := '[]'::jsonb;
  v_limit integer := greatest(1, least(coalesce(p_limit,10),10));
begin
  if p_native_actor is null then
    raise exception 'Autentikasi diperlukan.' using errcode = '28000';
  end if;
  v_role := p_native_role;
  if v_role is null or not coalesce((p_native_actor IS NOT NULL),false) or not coalesce(('quality.read.aggregate'=ANY(p_native_permissions)),false) then
    raise exception 'Profil aktif atau role tidak ditemukan.' using errcode = '42501';
  end if;
  if v_year < 2000 or v_year > 2100 then
    raise exception 'Tahun analisis tidak valid.' using errcode = '22023';
  end if;
  if p_room is not null and not (p_room=ANY(p_native_rooms)) then
    raise exception 'Akses analitik klinis untuk unit ini tidak diberikan.' using errcode = '42501';
  end if;

  select coalesce(pg_catalog.array_agg(r.id order by r.sort_order), '{}'::bigint[])
    into v_rooms
  from public.master_rooms r
  where r.is_active = true
    and (r.id=ANY(p_native_rooms))
    and (p_room is null or r.id = p_room);
  if coalesce(pg_catalog.cardinality(v_rooms),0) = 0 then
    raise exception 'Tidak ada unit yang dapat diakses untuk analitik klinis.' using errcode = '42501';
  end if;

  -- Completeness is measured against all indexed patients in the authorized year/unit scope.
  -- Blank diagnosis is a data gap, not a disease-free patient.
  with patient_cohort as (
    select p.diagnosis_terakhir, r.name as unit_name
    from (SELECT * FROM aureka_quality.patient_index WHERE room_ids <@ p_native_rooms) p
    join public.master_rooms r on r.name = p.unit_terakhir
    where r.id = any(v_rooms)
      and p.last_seen >= pg_catalog.make_date(v_year,1,1)
      and p.last_seen < pg_catalog.make_date(v_year+1,1,1)
  ), unit_summary as (
    select unit_name,
      pg_catalog.count(*)::bigint as patient_count,
      pg_catalog.count(*) filter (where nullif(pg_catalog.btrim(diagnosis_terakhir),'') is not null)::bigint as diagnosed_count,
      pg_catalog.count(*) filter (where nullif(pg_catalog.btrim(diagnosis_terakhir),'') is null)::bigint as missing_count
    from patient_cohort group by unit_name
  ), totals as (
    select
      pg_catalog.count(*)::bigint as total_patients,
      pg_catalog.count(*) filter (where nullif(pg_catalog.btrim(diagnosis_terakhir),'') is not null)::bigint as diagnosed_patients,
      pg_catalog.count(*) filter (where nullif(pg_catalog.btrim(diagnosis_terakhir),'') is null)::bigint as missing_diagnosis
    from patient_cohort
  )
  select pg_catalog.jsonb_build_object(
    'total_patients', totals.total_patients,
    'diagnosed_patients', totals.diagnosed_patients,
    'missing_diagnosis', totals.missing_diagnosis,
    'diagnosis_coverage_pct', case when totals.total_patients > 0
      then pg_catalog.round(100.0 * totals.diagnosed_patients / totals.total_patients, 2) else 0 end,
    'unit_of_analysis', 'satu baris indeks pasien per No. RM',
    'by_unit', coalesce((
      select pg_catalog.jsonb_agg(pg_catalog.jsonb_build_object(
        'unit', u.unit_name,
        'patient_count', u.patient_count,
        'diagnosed_count', u.diagnosed_count,
        'missing_diagnosis', u.missing_count,
        'coverage_pct', case when u.patient_count > 0
          then pg_catalog.round(100.0 * u.diagnosed_count / u.patient_count, 2) else 0 end
      ) order by u.patient_count desc, u.unit_name)
      from unit_summary u where u.patient_count >= 5
    ), '[]'::jsonb)
  )
  into v_patient_index_context
  from totals;

  -- Episode cohort is always calculated separately; it never replaces patient-index ranking.
  with source_rows as (
    select q.id,
      case when dp.record_id is not null and dp.discharge_present is not null then dp.mrn_normalized else (select m.mrn_normalized from aureka_private.project_episode_metrics(q.core_data) m) end as internal_no_rm
    from aureka_quality.quality_records q
    left join aureka_private.episode_diagnosis_read_projection dp on dp.record_id=q.id
    where q.room_id = any(v_rooms)
      and q.measurement_grain = 'patient_episode'
      and q.archived_at is null and q.status <> 'archived'
      and coalesce(q.record_date, q.created_at::date) >= pg_catalog.make_date(v_year,1,1)
      and coalesce(q.record_date, q.created_at::date) < pg_catalog.make_date(v_year+1,1,1)
  ), safe_rows as (
    select distinct s.id,s.internal_no_rm,upper(i.term) diagnosis_label,i.diagnosis_key
    from source_rows s join aureka_quality.historical_diagnosis_items i on i.id=s.id
    where not i.review_required and i.icd10_code is not null
  ), mapped as (
    select s.id, s.internal_no_rm, s.diagnosis_label, s.diagnosis_key,
      d.diagnosis_label as canonical_label, d.icd10_code, d.icd10_title, d.mapping_status,
      case when d.mapping_status = 'validated' and d.icd10_code is not null
        then 'ICD10:' || d.icd10_code else 'TERM:' || s.diagnosis_key end as group_key
    from safe_rows s
    left join aureka_quality.nara_icd10_dictionary d on d.diagnosis_key = s.diagnosis_key
  ), grouped as (
    select group_key,
      case when pg_catalog.bool_or(mapping_status = 'validated')
        then coalesce(pg_catalog.max(canonical_label), pg_catalog.min(diagnosis_label))
        else pg_catalog.min(diagnosis_label) end as diagnosis,
      case when pg_catalog.bool_or(mapping_status = 'validated') then pg_catalog.max(icd10_code) end as icd10_code,
      case when pg_catalog.bool_or(mapping_status = 'validated') then pg_catalog.max(icd10_title) end as icd10_title,
      case when pg_catalog.bool_or(mapping_status = 'validated') then 'validated'
           when pg_catalog.bool_or(mapping_status = 'proposed') then 'proposed'
           when pg_catalog.bool_or(mapping_status = 'rejected') then 'rejected'
           else 'unmapped' end as coding_status,
      pg_catalog.count(distinct id)::bigint as episodes,
      pg_catalog.count(distinct internal_no_rm)::bigint as patients
    from mapped
    group by group_key
  )
  select
    (select pg_catalog.count(*) from source_rows),
    (select pg_catalog.count(distinct internal_no_rm) from source_rows),
    (select pg_catalog.count(*) from source_rows where internal_no_rm is null),
    (select pg_catalog.count(distinct id) from safe_rows),
    (select pg_catalog.count(*) from grouped),
    (select pg_catalog.count(*) from grouped where patients < 5),
    (select pg_catalog.count(*) from grouped where patients >= 5)
  into v_episode_count, v_episode_patient_count, v_episode_missing_mrn,
       v_episode_diagnosis_rows, v_episode_group_count, v_episode_suppressed_count,
       v_episode_reportable_count;

  v_episode_context := pg_catalog.jsonb_build_object(
    'total_episode_records', v_episode_count,
    'unique_patients_with_mrn', v_episode_patient_count,
    'episodes_without_mrn', v_episode_missing_mrn,
    'diagnosis_records_analyzable', v_episode_diagnosis_rows,
    'diagnosis_group_count', v_episode_group_count,
    'suppressed_group_count', v_episode_suppressed_count,
    'reportable_group_count', v_episode_reportable_count,
    'unit_of_analysis', 'episode dan pasien unik dihitung terpisah'
  );

  -- Expand unique documents once and calculate all ranking outputs in one pass.
    with patient_scope as materialized (
      select p.no_rm,p.diagnosis_terakhir,p.nama_pasien
      from (SELECT * FROM aureka_quality.patient_index WHERE room_ids <@ p_native_rooms) p join public.master_rooms r on r.name=p.unit_terakhir
      where r.id=any(v_rooms) and p.last_seen>=make_date(v_year,1,1) and p.last_seen<make_date(v_year+1,1,1)
    ), expanded as materialized (
      select d.diagnosis_terakhir,t.term,t.review_required
      from (select distinct diagnosis_terakhir from patient_scope where diagnosis_terakhir is not null) d
      cross join lateral aureka_quality.expand_clinical_diagnoses(d.diagnosis_terakhir) t
    ), patient_rows as materialized (
      select distinct p.no_rm as internal_no_rm,upper(t.term) diagnosis_label,aureka_quality.nara_normalize_diagnosis(t.term) diagnosis_key
      from patient_scope p join expanded t on t.diagnosis_terakhir=p.diagnosis_terakhir
      join aureka_quality.nara_icd10_dictionary dict on dict.diagnosis_key=aureka_quality.nara_normalize_diagnosis(t.term)
      where not t.review_required and dict.mapping_status in ('proposed','validated') and dict.icd10_code is not null
      and lower(btrim(t.term)) is distinct from lower(btrim(p.nama_pasien))
    ), mapped as (
      select s.internal_no_rm, s.diagnosis_label, s.diagnosis_key,
        d.diagnosis_label as canonical_label, d.icd10_code, d.icd10_title, d.mapping_status,
        case when d.mapping_status = 'validated' and d.icd10_code is not null
          then 'ICD10:' || d.icd10_code else 'TERM:' || s.diagnosis_key end as group_key
      from patient_rows s
      left join aureka_quality.nara_icd10_dictionary d on d.diagnosis_key = s.diagnosis_key
    ), grouped as (
      select group_key,
        case when pg_catalog.bool_or(mapping_status = 'validated')
          then coalesce(pg_catalog.max(canonical_label), pg_catalog.min(diagnosis_label))
          else pg_catalog.min(diagnosis_label) end as diagnosis,
        case when pg_catalog.bool_or(mapping_status = 'validated') then pg_catalog.max(icd10_code) end as icd10_code,
        case when pg_catalog.bool_or(mapping_status = 'validated') then pg_catalog.max(icd10_title) end as icd10_title,
        case when pg_catalog.bool_or(mapping_status = 'validated') then 'validated'
             when pg_catalog.bool_or(mapping_status = 'proposed') then 'proposed'
             when pg_catalog.bool_or(mapping_status = 'rejected') then 'rejected'
             else 'unmapped' end as coding_status,
        pg_catalog.count(distinct internal_no_rm)::bigint as patients
      from mapped
      group by group_key
    )
    select
      (select pg_catalog.count(distinct internal_no_rm) from patient_rows),
      (select pg_catalog.count(*) from grouped),
      (select pg_catalog.count(*) from grouped where patients < 5),
      coalesce((select pg_catalog.jsonb_agg(pg_catalog.jsonb_build_object(
        'diagnosis', diagnosis,
        'icd10_code', icd10_code,
        'icd10_title', icd10_title,
        'coding_status', coding_status,
        'patient_count', patients,
        'episode_count', null
      ) order by patients desc, diagnosis)
      from (select * from grouped where patients >= 5 order by patients desc, diagnosis limit v_limit) top_rows), '[]'::jsonb)
    into v_patient_count, v_group_count, v_suppressed, v_top;
  v_patient_source_rows := v_patient_count;
  if v_patient_source_rows > 0 then
    v_basis := 'patient_index_latest_diagnosis';
    v_missing_mrn := 0;

  elsif v_episode_diagnosis_rows > 0 then
    v_basis := 'episode_records';
    with source_rows as (
      select q.id,
        case when dp.record_id is not null and dp.discharge_present is not null then dp.mrn_normalized else (select m.mrn_normalized from aureka_private.project_episode_metrics(q.core_data) m) end as internal_no_rm
      from aureka_quality.quality_records q
      left join aureka_private.episode_diagnosis_read_projection dp on dp.record_id=q.id
      where q.room_id = any(v_rooms)
        and q.measurement_grain = 'patient_episode'
        and q.archived_at is null and q.status <> 'archived'
        and coalesce(q.record_date, q.created_at::date) >= pg_catalog.make_date(v_year,1,1)
        and coalesce(q.record_date, q.created_at::date) < pg_catalog.make_date(v_year+1,1,1)
    ), safe_rows as (
    select distinct s.id,s.internal_no_rm,upper(i.term) diagnosis_label,i.diagnosis_key
    from source_rows s join aureka_quality.historical_diagnosis_items i on i.id=s.id
    where not i.review_required and i.icd10_code is not null
    ), mapped as (
      select s.id, s.internal_no_rm, s.diagnosis_label, s.diagnosis_key,
        d.diagnosis_label as canonical_label, d.icd10_code, d.icd10_title, d.mapping_status,
        case when d.mapping_status = 'validated' and d.icd10_code is not null
          then 'ICD10:' || d.icd10_code else 'TERM:' || s.diagnosis_key end as group_key
      from safe_rows s
      left join aureka_quality.nara_icd10_dictionary d on d.diagnosis_key = s.diagnosis_key
    ), grouped as (
      select group_key,
        case when pg_catalog.bool_or(mapping_status = 'validated')
          then coalesce(pg_catalog.max(canonical_label), pg_catalog.min(diagnosis_label))
          else pg_catalog.min(diagnosis_label) end as diagnosis,
        case when pg_catalog.bool_or(mapping_status = 'validated') then pg_catalog.max(icd10_code) end as icd10_code,
        case when pg_catalog.bool_or(mapping_status = 'validated') then pg_catalog.max(icd10_title) end as icd10_title,
        case when pg_catalog.bool_or(mapping_status = 'validated') then 'validated'
             when pg_catalog.bool_or(mapping_status = 'proposed') then 'proposed'
             when pg_catalog.bool_or(mapping_status = 'rejected') then 'rejected'
             else 'unmapped' end as coding_status,
        pg_catalog.count(distinct id)::bigint as episodes,
        pg_catalog.count(distinct internal_no_rm)::bigint as patients,
        pg_catalog.count(*) filter (where internal_no_rm is null)::bigint as episodes_without_mrn
      from mapped group by group_key
    )
    select
      (select pg_catalog.count(distinct internal_no_rm) from source_rows),
      (select pg_catalog.count(*) from grouped),
      (select pg_catalog.count(*) from grouped where patients < 5),
      (select pg_catalog.count(*) from source_rows where internal_no_rm is null),
      coalesce((select pg_catalog.jsonb_agg(pg_catalog.jsonb_build_object(
        'diagnosis', diagnosis,
        'icd10_code', icd10_code,
        'icd10_title', icd10_title,
        'coding_status', coding_status,
        'patient_count', patients,
        'episode_count', episodes
      ) order by patients desc, episodes desc, diagnosis)
      from (select * from grouped where patients >= 5 order by patients desc, episodes desc, diagnosis limit v_limit) top_rows), '[]'::jsonb)
    into v_patient_count, v_group_count, v_suppressed, v_missing_mrn, v_top;
  end if;

  if v_basis = 'no_clinical_data' then
    v_patient_count := 0;
    v_episode_count := 0;
  end if;

  insert into aureka_quality.nara_clinical_access_audit(
    user_id, role_code, data_year, room_scope, source_basis,
    patient_count, episode_count, diagnosis_group_count, suppressed_group_count
  ) values (
    p_native_actor, v_role, v_year, p_room, v_basis,
    v_patient_count, v_episode_count, v_group_count, v_suppressed
  );

  return pg_catalog.jsonb_build_object(
    'year', v_year,
    'source_basis', v_basis,
    'scope', case when p_room is null then 'Seluruh unit yang dapat diakses akun' else (select r.name from public.master_rooms r where r.id=p_room) end,
    'patient_count', v_patient_count,
    'patient_index_context', v_patient_index_context,
    'episode_count', v_episode_count,
    'episodes_without_mrn', v_episode_missing_mrn,
    'diagnosis_group_count', v_group_count,
    'suppressed_group_count', v_suppressed,
    'minimum_cell_size', 5,
    'top_diagnoses', v_top,
    'episode_context', v_episode_context,
    'icd10_release', 'WHO ICD-10 2019',
    'limitations', case
      when v_basis = 'patient_index_latest_diagnosis' then
        'Peringkat berdasarkan setiap diagnosis yang dipisahkan dari diagnosis terakhir per pasien, hanya istilah dengan pemetaan kamus. Satu pasien dapat dihitung pada beberapa kelompok. Kode resmi hanya untuk pemetaan tervalidasi. Kelengkapan diagnosis indeks pasien ditampilkan terpisah pada patient_index_context; baris tanpa diagnosis tidak diperlakukan sebagai tidak memiliki penyakit dan tidak masuk peringkat. Ini bukan seluruh riwayat diagnosis maupun jumlah kunjungan. Rekap episode Logbook dilaporkan terpisah pada episode_context dan tidak digabungkan dengan denominator pasien.'
      when v_basis = 'episode_records' then
        'Tidak ditemukan diagnosis terakhir dengan pemetaan kamus pada indeks pasien; peringkat menggunakan diagnosis individual pada episode Logbook. Satu episode dapat dihitung pada beberapa kelompok. Jumlah pasien unik dan episode dilaporkan terpisah. Kode ICD-10 hanya ditampilkan jika telah divalidasi reviewer.'
      else
        'Belum ada diagnosis klinis yang dapat dianalisis pada periode dan cakupan unit ini.'
    end
  );
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_private.native_nara_clinical_summary(uuid,text,bigint[],text[],integer,bigint,integer) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_nara_icd10_review_queue(p_native_actor uuid,p_native_role text,p_native_rooms bigint[],p_native_permissions text[],p_year integer,p_room bigint,p_limit integer)
 RETURNS TABLE(diagnosis text, patient_count bigint, mapping_status text, icd10_code text, icd10_title text, validation_reference text)
 LANGUAGE plpgsql
 SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare v_year integer:=coalesce(p_year,extract(year from now() at time zone 'Asia/Pontianak')::int); v_role text:=p_native_role; v_rows integer; v_quality_rooms bigint[] := p_native_rooms;
begin
 if p_native_actor is null or coalesce(v_role,'') not in ('ADMIN','PMKP') or not coalesce((p_native_actor IS NOT NULL),false)
 or not coalesce(('quality.read.aggregate'=ANY(p_native_permissions)),false) or v_year not between 2000 and 2100
 or not exists(select 1 from public.master_rooms m where m.is_active and (p_room is null or m.id=p_room) and (m.id=ANY(p_native_rooms)))
 then raise exception 'Antrian koding hanya tersedia bagi akun berwenang.' using errcode='42501';end if;
 return query
 with all_terms as (
  select d.patient_index_id pid,d.diagnosis_key k,d.term label from aureka_quality.historical_diagnosis_items d
  where d.profile_year=v_year and d.patient_index_id is not null and not d.review_required and (p_room is null or d.room_id=p_room) and d.room_id = ANY(v_quality_rooms)
  union
  select p.patient_id,aureka_quality.nara_normalize_diagnosis(t.term),t.term from (SELECT * FROM aureka_quality.patient_index WHERE room_ids <@ p_native_rooms) p
  join public.master_rooms m on m.name=p.unit_terakhir cross join lateral aureka_quality.expand_clinical_diagnoses(p.diagnosis_terakhir) t
  where p.last_seen>=make_date(v_year,1,1) and p.last_seen<make_date(v_year+1,1,1) and (p_room is null or m.id=p_room) and (m.id=ANY(p_native_rooms))
  and not t.review_required and lower(btrim(t.term)) is distinct from lower(btrim(p.nama_pasien))
 ), grouped as (
  select k,min(label) label,count(distinct pid) n from all_terms
  where length(label) between 2 and 80 and label !~ '[0-9]{6,}' and label !~* '(NIK|NO[. ]*RM|NOMOR REKAM MEDIS|MRN|TELP|TELEPON|EMAIL)[[:space:]:#=-]'
  group by k having count(distinct pid)>=5
 )
 select upper(g.label),g.n,coalesce(d.mapping_status,'unmapped'),d.icd10_code,d.icd10_title,d.validation_reference
 from grouped g left join aureka_quality.nara_icd10_dictionary d on d.diagnosis_key=g.k
 where coalesce(d.mapping_status,'unmapped')<>'validated' order by g.n desc,g.label limit greatest(1,least(coalesce(p_limit,100),200));
 get diagnostics v_rows=row_count;
 insert into aureka_quality.nara_clinical_access_audit(user_id,role_code,data_year,room_scope,source_basis,patient_count,episode_count,diagnosis_group_count,suppressed_group_count)
 values(p_native_actor,v_role,v_year,p_room,'episode_records',0,0,v_rows,0);
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_private.native_nara_icd10_review_queue(uuid,text,bigint[],text[],integer,bigint,integer) FROM PUBLIC;
CREATE FUNCTION aureka_private.native_patient_detail_bundle(p_native_actor uuid,p_native_role text,p_native_rooms bigint[],p_native_permissions text[],p_patient_id uuid,p_purpose text)
 RETURNS jsonb
 LANGUAGE plpgsql
 SECURITY INVOKER
 SET search_path TO ''
AS $function$
declare
  v_patient aureka_quality.patient_index%rowtype;
  v_rooms bigint[];
  v_result jsonb;
begin
  if p_native_actor is null then raise exception 'Autentikasi diperlukan.' using errcode = '28000'; end if;
  if length(trim(coalesce(p_purpose,''))) < 8 then raise exception 'Tujuan akses klinis wajib diisi (minimal 8 karakter).' using errcode = '22023'; end if;
  if coalesce(p_native_role,'') not in ('ADMIN','PMKP','MANAGEMENT','KABID','DIREKTUR','PIC','VALIDATOR') then
    raise exception 'Role tidak memiliki kewenangan untuk melihat detail pasien.' using errcode = '42501';
  end if;

  select p.* into v_patient
  from aureka_quality.patient_index p
  where p.patient_id = p_patient_id
    and p.room_ids <@ p_native_rooms AND cardinality(p.room_ids)>0
  limit 1;
  if not found then raise exception 'Pasien tidak ditemukan dalam cakupan unit yang dapat diakses.' using errcode = '42501'; end if;

  insert into aureka_quality.patient_record_access_audit(patient_index_id,user_id,purpose)
  values (v_patient.patient_id,p_native_actor,trim(p_purpose));

  select coalesce(array_agg(rid), '{}'::bigint[]) into v_rooms
  from unnest(v_patient.room_ids) as rid where (rid=ANY(p_native_rooms));

  select jsonb_build_object(
    'patient', jsonb_build_object(
      'patient_id',v_patient.patient_id,'no_rm',v_patient.no_rm,'nama_pasien',v_patient.nama_pasien,
      'tanggal_lahir',v_patient.tanggal_lahir,'jenis_kelamin',v_patient.jenis_kelamin,
      'first_seen',v_patient.first_seen,'last_seen',v_patient.last_seen,'total_episode',v_patient.total_episode,
      'unit_terakhir',v_patient.unit_terakhir,'diagnosis_terakhir',v_patient.diagnosis_terakhir
    ),
    'quality_records', coalesce((
      select jsonb_agg(jsonb_build_object(
        'record_id',q.id,'room_id',q.room_id,'unit',mr.name,'record_date',q.record_date,
        'period_start',q.period_start,'period_end',q.period_end,'status',q.status,
        'responses',coalesce((
          select jsonb_agg(jsonb_build_object(
            'indicator_code',ip.code,'indicator_title',ip.title,'category',ip.category,
            'response_label',rr.response_label,'response_code',rr.response_code,
            'raw_value',rr.raw_value,'review_status',rr.review_status
          ) order by ip.code)
          from aureka_quality.quality_record_responses rr
          join aureka_quality.indicator_profiles ip on ip.id=rr.indicator_id
          where rr.record_id=q.id
        ),'[]'::jsonb)
      ) order by coalesce(q.record_date,q.created_at::date) desc)
      from aureka_quality.quality_records q
      join public.master_rooms mr on mr.id=q.room_id
      where q.patient_index_id=v_patient.patient_id and q.room_id=any(v_rooms)
        and q.archived_at is null and q.status <> 'archived'
    ),'[]'::jsonb),
    'clinical_pathway_audits',coalesce((
      select jsonb_agg(jsonb_build_object('id',c.id,'template_name',c.template_name,
        'admission_date',c.admission_date,'discharge_date',c.discharge_date,
        'unit_name',c.unit_name,'dpjp',c.dpjp,'status',c.status,'calculation',c.calculation_json)
        order by c.created_at desc)
      from aureka_quality.clinical_pathway_audits c
      where c.patient_index_id=v_patient.patient_id and c.room_id=any(v_rooms)
    ),'[]'::jsonb),
    'clinical_death_audits',coalesce((
      select jsonb_agg(jsonb_build_object('id',d.id,'audit_type',d.audit_type,
        'review_period',d.review_period,'overall_care_score',d.overall_care_score,
        'avoidability_score',d.avoidability_score,'status',d.status) order by d.created_at desc)
      from aureka_quality.clinical_death_audits d
      where d.patient_index_id=v_patient.patient_id and d.room_id=any(v_rooms)
    ),'[]'::jsonb),
    'incidents',coalesce((
      select jsonb_agg(jsonb_build_object('id',i.id,'incident_code',i.incident_code,
        'incident_date',i.incident_date,'incident_type',i.incident_type,'status',i.status,
        'summary',i.summary,'unit_name',i.unit_name) order by i.incident_date desc nulls last)
      from aureka_patient_safety.incidents i
      where 'incident.read'=ANY(p_native_permissions) AND 'incident.read.investigation_detail'=ANY(p_native_permissions) AND i.patient_index_id=v_patient.patient_id and i.room_id=any(v_rooms)
    ),'[]'::jsonb),
    'realcost_audits',coalesce((
      select jsonb_agg(jsonb_build_object('id',r.id,'audit_code',r.audit_code,
        'service_date',r.service_date,'room_id',r.room_id,'cost_center',r.cost_center,
        'case_mix_group',r.case_mix_group,'total_cost',r.total_cost,
        'total_revenue',r.total_revenue,'cost_variance',r.cost_variance,'status',r.status)
        order by r.service_date desc nulls last)
      from aureka_quality.realcost_audits r
      where 'realcost.read.detail'=ANY(p_native_permissions) AND 'realcost.read.aggregate'=ANY(p_native_permissions) AND r.patient_index_id=v_patient.patient_id and r.room_id=any(v_rooms)
    ),'[]'::jsonb)
  ) into v_result;
  return v_result;
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_private.native_patient_detail_bundle(uuid,text,bigint[],text[],uuid,text) FROM PUBLIC;
COMMIT;
