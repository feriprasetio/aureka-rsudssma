-- Native row invariant, independent of Supabase identity.
BEGIN;
CREATE FUNCTION aureka_system.native_sync_student_orientation_source()
 RETURNS trigger
 LANGUAGE plpgsql SECURITY INVOKER
 SET search_path TO 'pg_catalog', 'aureka_system', 'aureka_quality'
AS $function$
declare
  v_source aureka_quality.quality_records%rowtype;
  v_event aureka_system.education_events%rowtype;
  v_form jsonb;
  v_name text;
begin
  select * into v_event
    from aureka_system.education_events
   where id = new.event_id;
  if not found or v_event.event_type <> 'orientasi_mahasiswa' or v_event.room_id <> 30 then
    return new;
  end if;

  if new.participant_type <> 'student' then
    if new.source_quality_record_id is not null then
      raise exception 'Narasumber dan peserta non-mahasiswa tidak boleh menggunakan sumber logbook mahasiswa.'
        using errcode = '22023';
    end if;
    if new.participant_role not in ('Peserta', 'Narasumber', 'Sumpah Rekam Medik') then
      raise exception 'Peran orientasi tidak valid.' using errcode = '22023';
    end if;
    if cardinality(new.materials) > 7 or length(new.orientation_notes) > 1000 then
      raise exception 'Jumlah materi atau panjang catatan orientasi melebihi batas.' using errcode = '22023';
    end if;
    return new;
  end if;

  if new.source_quality_record_id is null then
    raise exception 'Peserta mahasiswa wajib ditautkan ke laporan Tim Koordinasi Pendidikan.'
      using errcode = '23503';
  end if;
  if new.participant_role not in ('Peserta', 'Narasumber', 'Sumpah Rekam Medik') then
    raise exception 'Peran orientasi tidak valid.' using errcode = '22023';
  end if;
  if cardinality(new.materials) > 7 or length(new.orientation_notes) > 1000 then
    raise exception 'Jumlah materi atau panjang catatan orientasi melebihi batas.' using errcode = '22023';
  end if;

  select * into v_source
    from aureka_quality.quality_records
   where id = new.source_quality_record_id;
  if not found
     or v_source.room_id <> 30
     or v_source.measurement_grain <> 'activity'
     or v_source.profile_year <> extract(year from v_event.start_at at time zone 'Asia/Pontianak')::integer
     or v_source.status = 'archived'
     or v_source.archived_at is not null then
    raise exception 'Sumber mahasiswa harus berasal dari logbook aktif Tim Koordinasi Pendidikan pada tahun kegiatan.'
      using errcode = '23503';
  end if;

  v_form := coalesce(v_source.core_data->'form_fields', v_source.core_data->'form_data', '{}'::jsonb);
  v_name := nullif(trim(v_form->>'Nama Mahasiswa'), '');
  if v_name is null then
    raise exception 'Nama mahasiswa pada laporan indikator mutu belum tersedia.'
      using errcode = '22023';
  end if;

  new.full_name := v_name;
  new.institution := coalesce(nullif(trim(v_form->>'Kampus'), ''), '');
  new.profession_or_program := coalesce(
    nullif(trim(v_form->>'Profesi/Prodi'), ''),
    nullif(trim(v_form->>'Profesi'), ''),
    nullif(trim(v_form->>'Prodi'), ''),
    ''
  );
  new.room_id := 30;
  new.participant_code := coalesce(nullif(trim(new.participant_code), ''), new.source_quality_record_id::text);
  new.participant_role := coalesce(nullif(trim(new.participant_role), ''), 'Peserta');
  new.activity_name := coalesce(nullif(trim(new.activity_name), ''), v_event.title, 'Orientasi Mahasiswa');
  new.period_label := coalesce(
    nullif(trim(new.period_label), ''),
    concat_ws(' s.d. ',
      nullif(v_form->>'Tanggal Mulai Praktek', ''),
      nullif(v_form->>'Tanggal Selesai Praktek', '')
    )
  );

  return new;
end;
$function$
;
REVOKE ALL ON FUNCTION aureka_system.native_sync_student_orientation_source() FROM PUBLIC;
CREATE TRIGGER native_orientation_source BEFORE INSERT OR UPDATE ON aureka_system.education_participants FOR EACH ROW EXECUTE FUNCTION aureka_system.native_sync_student_orientation_source();
CREATE FUNCTION aureka_system.native_certificate_immutable() RETURNS trigger LANGUAGE plpgsql SECURITY INVOKER SET search_path TO '' AS $$
BEGIN
 IF TG_OP<>'UPDATE' THEN RAISE EXCEPTION 'Certificate history cannot be deleted' USING ERRCODE='23514'; END IF;
 IF (to_jsonb(NEW)-'render_snapshot'-'render_snapshot_sha256'-'object_path'-'file_sha256'-'bucket_id'-'revoked_at'-'revoke_reason') IS DISTINCT FROM
    (to_jsonb(OLD)-'render_snapshot'-'render_snapshot_sha256'-'object_path'-'file_sha256'-'bucket_id'-'revoked_at'-'revoke_reason')
 OR (OLD.render_snapshot IS NOT NULL AND ROW(NEW.render_snapshot,NEW.render_snapshot_sha256) IS DISTINCT FROM ROW(OLD.render_snapshot,OLD.render_snapshot_sha256))
 OR (OLD.file_sha256 IS NOT NULL AND ROW(NEW.object_path,NEW.file_sha256,NEW.bucket_id) IS DISTINCT FROM ROW(OLD.object_path,OLD.file_sha256,OLD.bucket_id))
 OR (OLD.revoked_at IS NOT NULL AND NEW IS DISTINCT FROM OLD)
 THEN RAISE EXCEPTION 'Issued certificate is immutable' USING ERRCODE='23514'; END IF;
 RETURN NEW;
END;
$$;
REVOKE ALL ON FUNCTION aureka_system.native_certificate_immutable() FROM PUBLIC;
CREATE TRIGGER native_certificate_immutable BEFORE UPDATE OR DELETE ON aureka_system.education_certificates FOR EACH ROW EXECUTE FUNCTION aureka_system.native_certificate_immutable();
CREATE TRIGGER native_certificate_no_truncate BEFORE TRUNCATE ON aureka_system.education_certificates FOR EACH STATEMENT EXECUTE FUNCTION aureka_system.native_certificate_immutable();
COMMIT;
