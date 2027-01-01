-- Private INM exact numeric/profile validation candidate; Rust owns actor,
-- period eligibility, source attestation consumption, and publication writes.
BEGIN;
CREATE FUNCTION aureka_system.native_validate_inm_publication(p_period text,p_payload jsonb)
RETURNS boolean LANGUAGE plpgsql STABLE SECURITY INVOKER SET search_path TO '' AS $$
DECLARE
 v_year integer; v_row jsonb; v_code text; v_seen text[]:='{}';
 v_actual numeric; v_target numeric; v_n numeric; v_d numeric; v_op text; v_met boolean;
 v_title text; v_profile record;
BEGIN
 IF p_period IS NULL OR jsonb_typeof(p_payload) IS DISTINCT FROM 'object' THEN RETURN false; END IF;
 if p_period !~ '^20[0-9]{2}-(0[1-9]|1[0-2])$' or (p_payload - 'indicators') <> '{}'::jsonb
 or jsonb_typeof(p_payload->'indicators') is distinct from 'array' then raise exception 'Format INM tidak valid.' using errcode='22023';end if;
 v_year:=left(p_period,4)::integer;
 if jsonb_array_length(p_payload->'indicators') not between 1 and 13 then raise exception 'Jumlah INM tidak valid.' using errcode='22023'; end if;
 for v_row in select value from jsonb_array_elements(p_payload->'indicators') loop
   if jsonb_typeof(v_row) is distinct from 'object' or not (v_row ?& array['code','title','actual','target','operator','unit','period','numerator','denominator','status','source'])
   or (v_row - array['code','title','actual','target','operator','unit','period','numerator','denominator','status','source'])<>'{}'::jsonb then
     raise exception 'Field INM tidak valid.' using errcode='22023';
   end if;
   v_code:=v_row->>'code';
   v_title:=case v_code
    when 'KKT' then 'Kepatuhan Kebersihan Tangan'
    when 'KPAPD' then 'Kepatuhan Penggunaan Alat Pelindung Diri'
    when 'KIP' then 'Kepatuhan Identifikasi Pasien'
    when 'WTSC' then 'Waktu Tanggap Seksio Sesarea Emergensi'
    when 'WTRJ' then 'Waktu Tunggu Rawat Jalan'
    when 'POE' then 'Penundaan Operasi Elektif'
    when 'KWVD' then 'Kepatuhan Waktu Visite Dokter'
    when 'PHKL' then 'Pelaporan Hasil Kritis Laboratorium'
    when 'KF' then 'Kepatuhan Penggunaan Formularium Nasional'
    when 'KCP' then 'Kepatuhan terhadap Clinical Pathway'
    when 'KPRPJ' then 'Kepatuhan Upaya Pencegahan Risiko Pasien Jatuh'
    when 'KWTK' then 'Kecepatan Waktu Tanggap terhadap Komplain'
    when 'IKP' then 'Kepuasan Pasien' end;
   if v_title is null or v_code=any(v_seen) or v_row->>'title' is distinct from v_title or v_row->>'period' is distinct from p_period
   or jsonb_typeof(v_row->'actual') is distinct from 'number' or jsonb_typeof(v_row->'target') is distinct from 'number' then
     raise exception 'Katalog atau nilai INM tidak valid.' using errcode='22023';
   end if;
   v_seen:=array_append(v_seen,v_code);
   select i.code,i.target_value,i.target_operator,i.unit_of_measure into strict v_profile
   from aureka_quality.indicator_profiles i where i.profile_year=v_year and i.is_active and i.indicator_type ~* '^INM([[:space:]]|$)'
   and btrim(regexp_replace(lower(i.title),'[^a-z0-9]+',' ','g')) in (lower(v_title),case v_code
     when 'KWTK' then 'kecepatan respon terhadap komplain'
     when 'KWVD' then 'kepatuhan jam visite dokter spesialis'
     when 'KPRPJ' then 'kepatuhan upaya pencegahan risiko cedera akibat pasien jatuh'
     when 'IKP' then 'indeks kepuasan pasien'
     when 'WTSC' then 'waktu tanggap operasi sectio caesarea emergency'
     when 'PHKL' then 'waktu lapor hasil tes kritis laboratorium' else lower(v_title) end);
   v_actual:=(v_row->>'actual')::numeric;v_target:=(v_row->>'target')::numeric;v_op:=v_row->>'operator';
   if v_target is distinct from v_profile.target_value or v_op is distinct from v_profile.target_operator or v_op is null
   or v_op not in ('>=','>','<=','<','=') or v_row->>'source' is distinct from ('Indikator Mutu tervalidasi · profil '||v_profile.code||' · '||p_period) then
     raise exception 'Metadata INM tidak sesuai profil aktif.' using errcode='22023';
   end if;
   if v_row->'numerator'='null'::jsonb and v_row->'denominator'='null'::jsonb then
     if v_row->>'unit' is distinct from v_profile.unit_of_measure or v_actual<0 then raise exception 'Satuan INM tidak valid.' using errcode='22023'; end if;
   else
     if jsonb_typeof(v_row->'numerator') is distinct from 'number' or jsonb_typeof(v_row->'denominator') is distinct from 'number' or v_row->>'unit' is distinct from '%' then
       raise exception 'Rasio INM tidak valid.' using errcode='22023';
     end if;
     v_n:=(v_row->>'numerator')::numeric;v_d:=(v_row->>'denominator')::numeric;
     if v_d<5 or v_n<0 or v_n>v_d or abs(v_actual-round(v_n*100/nullif(v_d,0),2))>0.01 then raise exception 'Rasio INM tidak konsisten.' using errcode='22023'; end if;
   end if;
   v_met:=case v_op when '>=' then v_actual>=v_target when '>' then v_actual>v_target when '<=' then v_actual<=v_target when '<' then v_actual<v_target else v_actual=v_target end;
   if v_row->>'status' is distinct from (case when v_met then 'Memenuhi target' else 'Belum memenuhi target' end) then
     raise exception 'Status INM tidak konsisten.' using errcode='22023';
   end if;
 end loop;
 return true;

EXCEPTION WHEN no_data_found OR too_many_rows THEN
 RETURN false;
END;
$$;
REVOKE ALL ON FUNCTION aureka_system.native_validate_inm_publication(text,jsonb) FROM PUBLIC;
-- Snapshot fields cannot be edited after insertion. Only the Rust-controlled
-- lifecycle may change status and approval/withdrawal timestamps.
CREATE FUNCTION aureka_system.native_publication_immutable() RETURNS trigger LANGUAGE plpgsql SECURITY INVOKER SET search_path TO '' AS $$
BEGIN
 IF TG_OP<>'UPDATE' THEN RAISE EXCEPTION 'Publication history is immutable' USING ERRCODE='23514'; END IF;
 IF (to_jsonb(NEW)-'status'-'approved_by'-'published_at'-'withdrawn_at') IS DISTINCT FROM
    (to_jsonb(OLD)-'status'-'approved_by'-'published_at'-'withdrawn_at')
 OR NOT ((OLD.status='draft' AND NEW.status='published' AND NEW.approved_by IS NOT NULL AND NEW.approved_by<>OLD.created_by AND NEW.published_at IS NOT NULL)
 OR (OLD.status='published' AND NEW.status IN ('superseded','withdrawn') AND NEW.approved_by IS NOT DISTINCT FROM OLD.approved_by AND NEW.published_at IS NOT DISTINCT FROM OLD.published_at))
 THEN RAISE EXCEPTION 'Invalid publication transition' USING ERRCODE='23514'; END IF;
 RETURN NEW;
END;
$$;
REVOKE ALL ON FUNCTION aureka_system.native_publication_immutable() FROM PUBLIC;
CREATE TRIGGER native_publication_immutable BEFORE UPDATE OR DELETE ON aureka_system.public_portal_snapshots FOR EACH ROW EXECUTE FUNCTION aureka_system.native_publication_immutable();
CREATE TRIGGER native_publication_no_truncate BEFORE TRUNCATE ON aureka_system.public_portal_snapshots FOR EACH STATEMENT EXECUTE FUNCTION aureka_system.native_publication_immutable();
COMMIT;
-- No direct write grants. The trigger does not authorize publication.
