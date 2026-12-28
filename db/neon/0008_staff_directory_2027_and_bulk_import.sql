-- =============================================================================
-- Migration 0008: Direktori SDM RSUD SSMA 2027 (659 Pegawai) & Bulk Import RPC
-- =============================================================================
-- Idempotent migration:
-- 1. Menambahkan kolom golongan_pangkat & tmt_jabatan pada aureka_quality.staff_directory
-- 2. Memperbarui rpc_ops_staff_list & rpc_ops_staff_save dengan metadata lengkap + ringkasan KPI
-- 3. Menambahkan rpc_ops_staff_import untuk impor batch dari Browser Engine (.xlsx / .csv)
-- 4. Mengganti/menyelaraskan isi direktori SDM dengan 659 pegawai resmi (Pegawai 2027.xlsx)
--    secara aman terhadap Foreign Key (hapus data lama tak terpakai, arsipkan jika terikat FK)
-- =============================================================================

BEGIN;

ALTER TABLE aureka_quality.staff_directory
    ADD COLUMN IF NOT EXISTS golongan_pangkat text DEFAULT ''::text NOT NULL;

ALTER TABLE aureka_quality.staff_directory
    ADD COLUMN IF NOT EXISTS tmt_jabatan text DEFAULT ''::text NOT NULL;

CREATE INDEX IF NOT EXISTS idx_staff_directory_group_status
    ON aureka_quality.staff_directory (directory_status, staff_group, profession_group);

-- -----------------------------------------------------------------------------
-- 1. Upgraded rpc_ops_staff_list (returns full metadata + KPI summary)
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_ops_staff_list(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_year integer := CASE WHEN (p_payload->>'profile_year') IN ('2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2027 END;
    v_include_inactive boolean := coalesce((p_payload->>'include_inactive')::boolean, false);
    v_dir jsonb;
    v_detected jsonb;
    v_summary jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', s.id,
        'employee_code', s.employee_code,
        'display_name', s.display_name,
        'profession_group', s.profession_group,
        'position_title', s.position_title,
        'source_unit', s.source_unit,
        'staff_group', s.staff_group,
        'source_sheet', s.source_sheet,
        'source_year', s.source_year,
        'golongan_pangkat', s.golongan_pangkat,
        'tmt_jabatan', s.tmt_jabatan,
        'directory_status', s.directory_status,
        'review_note', s.review_note
    ) ORDER BY
        CASE s.staff_group
            WHEN 'PNS' THEN 1
            WHEN 'PPPK' THEN 2
            WHEN 'PPPK Paruh Waktu' THEN 3
            WHEN 'THL' THEN 4
            WHEN 'Dokter Tamu' THEN 5
            WHEN 'Outsourcing' THEN 6
            ELSE 7
        END,
        s.display_name
    ), '[]'::jsonb)
      INTO v_dir
      FROM aureka_quality.staff_directory s
     WHERE v_include_inactive OR s.directory_status <> 'inactive';

    SELECT jsonb_build_object(
        'total', count(*) FILTER (WHERE directory_status <> 'inactive'),
        'pns', count(*) FILTER (WHERE directory_status <> 'inactive' AND staff_group = 'PNS'),
        'pppk', count(*) FILTER (WHERE directory_status <> 'inactive' AND staff_group = 'PPPK'),
        'pppk_paruh_waktu', count(*) FILTER (WHERE directory_status <> 'inactive' AND staff_group = 'PPPK Paruh Waktu'),
        'thl', count(*) FILTER (WHERE directory_status <> 'inactive' AND staff_group = 'THL'),
        'outsourcing', count(*) FILTER (WHERE directory_status <> 'inactive' AND staff_group = 'Outsourcing'),
        'dokter_tamu', count(*) FILTER (WHERE directory_status <> 'inactive' AND staff_group = 'Dokter Tamu')
    )
      INTO v_summary
      FROM aureka_quality.staff_directory;

    WITH raw_staff AS (
        SELECT sr.raw_name, sr.role_field, coalesce(m.name, 'Unit ' || q.room_id::text) AS unit_name
          FROM (
              SELECT room_id, core_data FROM aureka_quality.quality_records
               WHERE profile_year = v_year AND archived_at IS NULL
               ORDER BY record_date DESC NULLS LAST LIMIT 8000
          ) q
          LEFT JOIN public.master_rooms m ON m.id = q.room_id
          CROSS JOIN LATERAL aureka_quality.fn_extract_staff_roles(q.room_id, q.core_data) sr
    )
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'name', raw_name, 'role_field', role_field, 'unit_name', unit_name, 'records', cnt
    ) ORDER BY cnt DESC), '[]'::jsonb)
      INTO v_detected
      FROM (
          SELECT raw_name, min(role_field) AS role_field, min(unit_name) AS unit_name, count(*) AS cnt
            FROM raw_staff
           GROUP BY raw_name
           ORDER BY count(*) DESC
           LIMIT 80
      ) g;

    RETURN jsonb_build_object('status', 200, 'rows', v_dir, 'summary', v_summary, 'detected', v_detected);
END
$fn$;

-- -----------------------------------------------------------------------------
-- 2. Upgraded rpc_ops_staff_save (upsert with full metadata)
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_ops_staff_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_id uuid;
    v_name text := btrim(coalesce(p_payload->>'display_name', p_payload->>'title', ''));
    v_code text := coalesce(NULLIF(btrim(p_payload->>'employee_code'), ''), 'SDM-' || upper(substr(replace(gen_random_uuid()::text,'-',''),1,8)));
    v_year integer := CASE WHEN (p_payload->>'source_year') ~ '^[0-9]{4}$' THEN (p_payload->>'source_year')::integer ELSE 2027 END;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_name = '' THEN RETURN jsonb_build_object('status', 400, 'error', 'Nama pegawai wajib diisi.'); END IF;

    INSERT INTO aureka_quality.staff_directory (
        employee_code, display_name, normalized_name, profession_group, position_title,
        source_unit, staff_group, source_sheet, source_year, golongan_pangkat, tmt_jabatan,
        directory_status, review_note, created_by, updated_by
    ) VALUES (
        v_code, v_name, lower(v_name),
        coalesce(NULLIF(btrim(p_payload->>'profession_group'), ''), 'Tenaga Kesehatan'),
        coalesce(NULLIF(btrim(p_payload->>'position_title'), ''), ''),
        coalesce(NULLIF(btrim(p_payload->>'source_unit'), ''), NULLIF(btrim(p_payload->>'unit_name'), ''), 'RSUD Sultan Syarif Mohamad Alkadrie'),
        coalesce(NULLIF(btrim(p_payload->>'staff_group'), ''), 'ASN'),
        coalesce(NULLIF(btrim(p_payload->>'source_sheet'), ''), 'Manual'),
        v_year,
        coalesce(btrim(p_payload->>'golongan_pangkat'), ''),
        coalesce(btrim(p_payload->>'tmt_jabatan'), ''),
        'available',
        coalesce(btrim(p_payload->>'review_note'), ''),
        ctx.actor_id, ctx.actor_id
    )
    ON CONFLICT (employee_code) DO UPDATE SET
        display_name = EXCLUDED.display_name,
        normalized_name = EXCLUDED.normalized_name,
        profession_group = EXCLUDED.profession_group,
        position_title = EXCLUDED.position_title,
        source_unit = EXCLUDED.source_unit,
        staff_group = EXCLUDED.staff_group,
        source_sheet = EXCLUDED.source_sheet,
        source_year = EXCLUDED.source_year,
        golongan_pangkat = EXCLUDED.golongan_pangkat,
        tmt_jabatan = EXCLUDED.tmt_jabatan,
        directory_status = 'available',
        review_note = EXCLUDED.review_note,
        updated_by = ctx.actor_id,
        updated_at = now()
    RETURNING id INTO v_id;

    RETURN jsonb_build_object('status', 200, 'id', v_id, 'employee_code', v_code, 'message', 'Data SDM berhasil disimpan.');
END
$fn$;

-- -----------------------------------------------------------------------------
-- 3. New rpc_ops_staff_import (chunked browser-engine Excel/CSV bulk importer)
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_ops_staff_import(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_mode text := lower(coalesce(NULLIF(btrim(p_payload->>'mode'), ''), 'merge'));
    v_year integer := CASE WHEN (p_payload->>'source_year') ~ '^[0-9]{4}$' THEN (p_payload->>'source_year')::integer ELSE 2027 END;
    v_finalize boolean := coalesce((p_payload->>'finalize_replace')::boolean, false);
    v_rows jsonb := coalesce(p_payload->'rows', '[]'::jsonb);
    v_keep_codes text[];
    v_upserted integer := 0;
    v_deleted integer := 0;
    v_archived integer := 0;
    v_rec record;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF jsonb_typeof(v_rows) <> 'array' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Payload rows harus berupa array JSON.');
    END IF;

    IF jsonb_array_length(v_rows) > 0 THEN
        WITH incoming AS (
            SELECT
                coalesce(NULLIF(btrim(r->>'employee_code'), ''), 'SDM-' || upper(substr(replace(gen_random_uuid()::text,'-',''),1,8))) AS employee_code,
                btrim(coalesce(r->>'display_name', '')) AS display_name,
                coalesce(NULLIF(btrim(r->>'profession_group'), ''), 'Operasional & Penunjang Non-Medis') AS profession_group,
                coalesce(btrim(r->>'position_title'), '') AS position_title,
                coalesce(NULLIF(btrim(r->>'source_unit'), ''), 'RSUD Sultan Syarif Mohamad Alkadrie') AS source_unit,
                coalesce(NULLIF(btrim(r->>'staff_group'), ''), 'ASN') AS staff_group,
                coalesce(NULLIF(btrim(r->>'source_sheet'), ''), 'Import') AS source_sheet,
                CASE WHEN (r->>'source_year') ~ '^[0-9]{4}$' THEN (r->>'source_year')::integer ELSE v_year END AS source_year,
                coalesce(btrim(r->>'golongan_pangkat'), '') AS golongan_pangkat,
                coalesce(btrim(r->>'tmt_jabatan'), '') AS tmt_jabatan,
                coalesce(btrim(r->>'review_note'), '') AS review_note
            FROM jsonb_array_elements(v_rows) AS r
            WHERE btrim(coalesce(r->>'display_name', '')) <> ''
        )
        INSERT INTO aureka_quality.staff_directory (
            employee_code, display_name, normalized_name, profession_group, position_title,
            source_unit, staff_group, source_sheet, source_year, golongan_pangkat, tmt_jabatan,
            directory_status, review_note, created_by, updated_by
        )
        SELECT
            employee_code, display_name, lower(display_name), profession_group, position_title,
            source_unit, staff_group, source_sheet, source_year, golongan_pangkat, tmt_jabatan,
            'available', review_note, ctx.actor_id, ctx.actor_id
        FROM incoming
        ON CONFLICT (employee_code) DO UPDATE SET
            display_name = EXCLUDED.display_name,
            normalized_name = EXCLUDED.normalized_name,
            profession_group = EXCLUDED.profession_group,
            position_title = EXCLUDED.position_title,
            source_unit = EXCLUDED.source_unit,
            staff_group = EXCLUDED.staff_group,
            source_sheet = EXCLUDED.source_sheet,
            source_year = EXCLUDED.source_year,
            golongan_pangkat = EXCLUDED.golongan_pangkat,
            tmt_jabatan = EXCLUDED.tmt_jabatan,
            directory_status = 'available',
            review_note = EXCLUDED.review_note,
            updated_by = ctx.actor_id,
            updated_at = now();

        GET DIAGNOSTICS v_upserted = ROW_COUNT;
    END IF;

    IF v_mode = 'replace' AND v_finalize THEN
        SELECT array_agg(val)
          INTO v_keep_codes
          FROM jsonb_array_elements_text(coalesce(p_payload->'keep_codes', '[]'::jsonb)) AS t(val);

        IF v_keep_codes IS NOT NULL AND array_length(v_keep_codes, 1) > 0 THEN
            FOR v_rec IN
                SELECT id FROM aureka_quality.staff_directory
                 WHERE NOT (employee_code = ANY(v_keep_codes))
            LOOP
                BEGIN
                    DELETE FROM aureka_quality.staff_directory WHERE id = v_rec.id;
                    v_deleted := v_deleted + 1;
                EXCEPTION WHEN foreign_key_violation THEN
                    UPDATE aureka_quality.staff_directory
                       SET directory_status = 'inactive',
                           updated_by = ctx.actor_id,
                           updated_at = now()
                     WHERE id = v_rec.id;
                    v_archived := v_archived + 1;
                END;
            END LOOP;
        END IF;
    END IF;

    RETURN jsonb_build_object(
        'status', 200,
        'upserted', v_upserted,
        'deleted', v_deleted,
        'archived', v_archived,
        'message', format('%s data SDM diproses.', v_upserted)
    );
END
$fn$;

GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_ops_staff_list(text, jsonb) TO aureka_worksheet_runtime;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_ops_staff_save(text, jsonb) TO aureka_worksheet_runtime;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_ops_staff_import(text, jsonb) TO aureka_worksheet_runtime;

-- -----------------------------------------------------------------------------
-- 4. Seed & Replace Direktori SDM 2027 (659 Pegawai RSUD SSMA - 11 Sheet)
-- -----------------------------------------------------------------------------
CREATE TEMP TABLE _seed_staff_2027 (
    employee_code text PRIMARY KEY,
    display_name text NOT NULL,
    normalized_name text NOT NULL,
    profession_group text NOT NULL,
    position_title text NOT NULL,
    source_unit text NOT NULL,
    staff_group text NOT NULL,
    source_sheet text NOT NULL,
    source_year integer NOT NULL,
    golongan_pangkat text NOT NULL,
    tmt_jabatan text NOT NULL,
    directory_status text NOT NULL,
    review_note text NOT NULL
) ON COMMIT DROP;

INSERT INTO _seed_staff_2027 (
    employee_code, display_name, normalized_name, profession_group, position_title,
    source_unit, staff_group, source_sheet, source_year, golongan_pangkat, tmt_jabatan,
    directory_status, review_note
) VALUES
    ('197202091992022002', 'DAYANG YULIANI, SKM.MPH', 'dayang yuliani, skm.mph', 'Manajemen & Kesehatan Masyarakat', 'Kepala Bagian Umum', 'Bagian Umum', 'PNS', 'ASN', 2027, 'IV/a', '02 Mar 2026', 'available', ''),
    ('197404182000032006', 'NITA HILDAYANTI, S.Sos', 'nita hildayanti, s.sos', 'Manajemen & Kesehatan Masyarakat', 'Kepala Sub Bagian Umum dan Aparatur', 'Subbag Umum & Aparatur', 'PNS', 'ASN', 2027, 'III/d', '11 Des 2023', 'available', ''),
    ('198511302010011006', 'FAKHRURRAZI, SKM', 'fakhrurrazi, skm', 'Manajemen & Kesehatan Masyarakat', 'Kepala Sub Bagian Perencanaan', 'Subbag Perencanaan', 'PNS', 'ASN', 2027, 'III/d', '31 Des 2021', 'available', ''),
    ('197305041992032001', 'SYARIFAH MARLIANA, S.K.M', 'syarifah marliana, s.k.m', 'Manajemen & Kesehatan Masyarakat', 'Kepala Sub Bagian Keuangan', 'Subbag Keuangan', 'PNS', 'ASN', 2027, 'III/d', '02 Mar 2026', 'available', ''),
    ('197405272002122001', 'dr. EVA NURFARIHAH, Sp.THT-KL., M.Kes', 'dr. eva nurfarihah, sp.tht-kl., m.kes', 'Manajemen & Kesehatan Masyarakat', 'Direktur UPT RSUD Sultan Syarif Mohamad Alkadrie', 'Direktorat / Pimpinan RSUD', 'PNS', 'ASN', 2027, 'IV/c', '06 Jan 2023', 'available', ''),
    ('198903112015011001', 'dr. JOSEPB NUGROHO HALOMOAN SIMARMATA', 'dr. josepb nugroho halomoan simarmata', 'Manajemen & Kesehatan Masyarakat', 'Kepala Seksi Pelayanan Medik', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/d', '06 Jan 2023', 'available', ''),
    ('198001092000032002', 'Ns. TRISNA SAFRIANA, S.Kep.', 'ns. trisna safriana, s.kep.', 'Manajemen & Kesehatan Masyarakat', 'Kepala Seksi Pelayanan Keperawatan dan Kebidanan', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'IV/a', '31 Des 2021', 'available', ''),
    ('197001021989112001', 'SRI MURTINI, SKM, M.Kes', 'sri murtini, skm, m.kes', 'Manajemen & Kesehatan Masyarakat', 'Kepala Bidang Pelayanan Penunjang Medik dan Non Medik', 'Bidang Penunjang Medik & Non-Medik', 'PNS', 'ASN', 2027, 'IV/a', '31 Des 2021', 'available', ''),
    ('197003031991022001', 'RITA HAFIZAH, S.Si.T., M.Kes', 'rita hafizah, s.si.t., m.kes', 'Manajemen & Kesehatan Masyarakat', 'Kepala Seksi Pelayanan Penunjang Medik', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'IV/a', '11 Des 2023', 'available', ''),
    ('197010101992031015', 'SURAHMAD, SKM', 'surahmad, skm', 'Manajemen & Kesehatan Masyarakat', 'Kepala Seksi Pelayanan Penunjang Non Medik', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/d', '11 Des 2023', 'available', ''),
    ('197204021992032007', 'SURIATI, S.Si.T, MPH', 'suriati, s.si.t, mph', 'Manajemen & Kesehatan Masyarakat', 'Kepala Bidang Pengembangan, Pengendalian Mutu, Pemasaran dan Hubungan Masyarakat', 'Bidang Pengembangan, Mutu & Humas', 'PNS', 'ASN', 2027, 'IV/a', '31 Des 2021', 'available', ''),
    ('198211302005012004', 'RIA NOVITA, SKM., MM', 'ria novita, skm., mm', 'Manajemen & Kesehatan Masyarakat', 'Kepala Seksi Pengembangan dan Pengendalian Mutu', 'Seksi Pengembangan & Pengendalian Mutu', 'PNS', 'ASN', 2027, 'IV/a', '31 Des 2021', 'available', ''),
    ('198107022010011003', 'MAULANA YUSUF, S.KOM', 'maulana yusuf, s.kom', 'Manajemen & Kesehatan Masyarakat', 'Kepala Seksi Pemasaran dan Hubungan Masyarakat', 'Seksi Pemasaran & Humas', 'PNS', 'ASN', 2027, 'III/c', '30 Agu 2023', 'available', ''),
    ('197705012006042008', 'RUSMINAH, SKM', 'rusminah, skm', 'Manajemen & Kesehatan Masyarakat', 'Administrator Kesehatan Madya', 'Seksi Pengembangan & Pengendalian Mutu', 'PNS', 'ASN', 2027, 'IV/a', '27 Jun 2023', 'available', ''),
    ('199401062020122016', 'RIA DWI UTARI, S.K.M', 'ria dwi utari, s.k.m', 'Manajemen & Kesehatan Masyarakat', 'Administrator Kesehatan Pertama', 'Seksi Pengembangan & Pengendalian Mutu', 'PNS', 'ASN', 2027, 'III/b', '16 Agu 2022', 'available', ''),
    ('197409042000122002', 'DARYATI, SKM', 'daryati, skm', 'Manajemen & Kesehatan Masyarakat', 'Penyuluh Kesehatan Masyarakat Madya', 'Seksi Pemasaran & Humas', 'PNS', 'ASN', 2027, 'IV/a', '17 Jun 2025', 'available', ''),
    ('199303262020122010', 'SRI FITRI SARI, S.K.M', 'sri fitri sari, s.k.m', 'Manajemen & Kesehatan Masyarakat', 'Penyuluh Kesehatan Masyarakat Pertama', 'Seksi Pemasaran & Humas', 'PNS', 'ASN', 2027, 'III/b', '16 Agu 2022', 'available', ''),
    ('199212262020122009', 'NATALIA MASTIKA, S.K.M', 'natalia mastika, s.k.m', 'Manajemen & Kesehatan Masyarakat', 'Penyuluh Kesehatan Masyarakat Pertama', 'Seksi Pemasaran & Humas', 'PNS', 'ASN', 2027, 'III/b', '03 Okt 2022', 'available', ''),
    ('198203302011012001', 'NAILAL MUFLIHAH, S.Far., Apt', 'nailal muflihah, s.far., apt', 'Kefarmasian', 'Apoteker Madya', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'IV/b', '29 Jan 2021', 'available', ''),
    ('198009042008022001', 'MARTINI, S.Si, Apt', 'martini, s.si, apt', 'Kefarmasian', 'Apoteker Madya', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'IV/b', '29 Jan 2021', 'available', ''),
    ('198407252010012023', 'JULIYASTIN RANDA PAGILING, S.Far, Apt', 'juliyastin randa pagiling, s.far, apt', 'Kefarmasian', 'Apoteker Madya', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'IV/a', '26 Okt 2023', 'available', ''),
    ('198508082011012003', 'FARIDA AGUSTYANI SUPRAPTI, S.Si.Apt', 'farida agustyani suprapti, s.si.apt', 'Kefarmasian', 'Apoteker Madya', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'IV/a', '30 Nov 2021', 'available', ''),
    ('199510232020121008', 'ABDURRACHMAN, S. Farm., Apt.', 'abdurrachman, s. farm., apt.', 'Kefarmasian', 'Apoteker Muda', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/c', '05 Nov 2024', 'available', ''),
    ('199212232024212005', 'Apt. FIKRI DESTARI, S.Farm', 'apt. fikri destari, s.farm', 'Kefarmasian', 'Apoteker Pertama', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('198209172023212002', 'Apt. NIA ELFIANTI, S.Si.', 'apt. nia elfianti, s.si.', 'Kefarmasian', 'Apoteker Pertama', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'X', '24 Mei 2023', 'available', ''),
    ('199105052024212005', 'Apt. BONITA DWI ANGGREINI, S.Farm', 'apt. bonita dwi anggreini, s.farm', 'Kefarmasian', 'Apoteker Pertama', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199204192024212008', 'Apt. FRISKAULI MARBUN, S.Farm.', 'apt. friskauli marbun, s.farm.', 'Kefarmasian', 'Apoteker Pertama', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199612092025042002', 'Apt. PUTRI RARASWATI, S.Farm', 'apt. putri raraswati, s.farm', 'Kefarmasian', 'Apoteker Pertama', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/b', '01 Apr 2026', 'available', ''),
    ('197603091995032003', 'RASYIDAH, A.Md.Farm', 'rasyidah, a.md.farm', 'Kefarmasian', 'Asisten Apoteker Penyelia', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/d', '01 Jun 2015', 'available', ''),
    ('198410222009031004', 'SYARIF MUSA, A.Md.Far', 'syarif musa, a.md.far', 'Kefarmasian', 'Asisten Apoteker Penyelia', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/d', '17 Jul 2020', 'available', ''),
    ('198405072009032004', 'SUTINI, A.Md.Far', 'sutini, a.md.far', 'Kefarmasian', 'Asisten Apoteker Penyelia', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/d', '17 Jul 2020', 'available', ''),
    ('198710212010012006', 'TUTI YULIANA, A.Md.Far', 'tuti yuliana, a.md.far', 'Kefarmasian', 'Asisten Apoteker Penyelia', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/d', '23 Feb 2021', 'available', ''),
    ('198508282010011014', 'MAHENDRA SUPATRA, A.Md.Farm.', 'mahendra supatra, a.md.farm.', 'Kefarmasian', 'Asisten Apoteker Penyelia', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/c', '12 Sep 2024', 'available', ''),
    ('197708272000032005', 'YUNIARTI, A.Md.Farm', 'yuniarti, a.md.farm', 'Kefarmasian', 'Asisten Apoteker Penyelia', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/c', '25 Mei 2023', 'available', ''),
    ('197311142006041005', 'ZEN MAJIDI', 'zen majidi', 'Kefarmasian', 'Asisten Apoteker Penyelia', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/c', '12 Sep 2024', 'available', ''),
    ('198208302002122002', 'KURNIA WANDA', 'kurnia wanda', 'Kefarmasian', 'Asisten Apoteker Mahir', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/b', '14 Jul 2021', 'available', ''),
    ('198407262015012001', 'YULI ASTUTI NINGSIH, A.Md.Far', 'yuli astuti ningsih, a.md.far', 'Kefarmasian', 'Asisten Apoteker Mahir', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/a', '25 Jul 2023', 'available', ''),
    ('199103262015012001', 'LIZZA NURFITRIANA, A.Md.Farm', 'lizza nurfitriana, a.md.farm', 'Kefarmasian', 'Asisten Apoteker Mahir', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/a', '11 Jul 2023', 'available', ''),
    ('198609222025212043', 'RURI SAFRIYANTI, A.Md.Far', 'ruri safriyanti, a.md.far', 'Kefarmasian', 'Asisten Apoteker Terampil', 'Seksi Pelayanan Penunjang Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199008272025211120', 'INDRA SAPUTRA, A.Md.Farm', 'indra saputra, a.md.farm', 'Kefarmasian', 'Asisten Apoteker Terampil', 'Seksi Pelayanan Penunjang Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199508172024211005', 'MUHAMMAD ILHAM, A.Md.Farm', 'muhammad ilham, a.md.farm', 'Kefarmasian', 'Asisten Apoteker Terampil', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('198712292023212003', 'HASRYANTIWI, A.Md.Far.', 'hasryantiwi, a.md.far.', 'Kefarmasian', 'Asisten Apoteker Terampil', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'VII', '24 Mei 2023', 'available', ''),
    ('199412222024212002', 'ANNISA FADHILAH, A. Md. Far', 'annisa fadhilah, a. md. far', 'Kefarmasian', 'Asisten Apoteker Terampil', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199201142024212006', 'IRMA WULANDARI, A.Md.Far', 'irma wulandari, a.md.far', 'Kefarmasian', 'Asisten Apoteker Terampil', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199312152025211010', 'PRAMUDANA SAPUTRA, A.Md. Far', 'pramudana saputra, a.md. far', 'Kefarmasian', 'Asisten Apoteker Terampil', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199207102020121013', 'KABUL SUBRANI, A.Md.Far', 'kabul subrani, a.md.far', 'Kefarmasian', 'Asisten Apoteker Terampil', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'II/d', '30 Agu 2022', 'available', ''),
    ('199411122020121003', 'REZHA ANDHIKA PUTRA, A.Md. Far', 'rezha andhika putra, a.md. far', 'Kefarmasian', 'Asisten Apoteker Terampil', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'II/d', '30 Agu 2022', 'available', ''),
    ('200304102025041001', 'AHMAD DZIKRI NUR WAHID, A.Md.Farm.', 'ahmad dzikri nur wahid, a.md.farm.', 'Kefarmasian', 'Asisten Apoteker Terampil', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'II/c', '01 Apr 2026', 'available', ''),
    ('198105182005012017', 'DWI RAHAYU, S.ST', 'dwi rahayu, s.st', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Muda', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/d', '18 Feb 2020', 'available', ''),
    ('198003052003122006', 'ASMI MARTINI, S.Tr.Kes', 'asmi martini, s.tr.kes', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Muda', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/d', '28 Jul 2025', 'available', ''),
    ('197211071994022001', 'SYARIFAH IDAFITRIANA, S.ST', 'syarifah idafitriana, s.st', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Muda', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/c', '31 Mar 2022', 'available', ''),
    ('198609232020122003', 'ANDI TENRI SILFA SARI ATMA, S.Si', 'andi tenri silfa sari atma, s.si', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Pertama', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/b', '24 Okt 2022', 'available', ''),
    ('199105092015012001', 'DYAH YUANA PUTRI, S.Tr.Kes', 'dyah yuana putri, s.tr.kes', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Pertama', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/a', '05 Des 2025', 'available', ''),
    ('197201041992032007', 'WIDYA', 'widya', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Penyelia', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/d', '01 Okt 2015', 'available', ''),
    ('198410032006042009', 'LISNASARI, A.Md.AK', 'lisnasari, a.md.ak', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Penyelia', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/d', '29 Jun 2018', 'available', ''),
    ('197802282005022004', 'SITI ROHANI, A.Md.AK', 'siti rohani, a.md.ak', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Penyelia', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/d', '21 Agu 2017', 'available', ''),
    ('198409152008032002', 'DEWI CAHYANI, A.Md.AK.', 'dewi cahyani, a.md.ak.', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Penyelia', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/d', '24 Feb 2020', 'available', ''),
    ('198312042009021002', 'DIDIK WICAKSONO, S.Tr.Kes', 'didik wicaksono, s.tr.kes', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Penyelia', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/d', '31 Mei 2022', 'available', ''),
    ('198501312009041003', 'RUDI SAPUTRA, S.Tr.Kes', 'rudi saputra, s.tr.kes', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Penyelia', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/c', '30 Des 2022', 'available', ''),
    ('198107202006041013', 'ADY SETIADY, A.Md.Kes.', 'ady setiady, a.md.kes.', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Mahir', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/b', '02 Apr 2026', 'available', ''),
    ('198012092023212002', 'DECY ISKANDAR, A.Md.AK.', 'decy iskandar, a.md.ak.', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Terampil', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'VII', '24 Mei 2023', 'available', ''),
    ('199211212024212018', 'NOVI HELIANTI, A.Md.AK', 'novi helianti, a.md.ak', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Terampil', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199109022024212013', 'YUNI SAPRISTI, A.Md.AK', 'yuni sapristi, a.md.ak', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Terampil', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199805142020122007', 'ERIKA KUSUMA DARU, A.Md.TLM', 'erika kusuma daru, a.md.tlm', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Terampil', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'II/d', '27 Okt 2022', 'available', ''),
    ('198909192020122006', 'PARWATI, A.Md.A.K', 'parwati, a.md.a.k', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Terampil', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'II/d', '31 Okt 2022', 'available', ''),
    ('199303172025042001', 'AYU RAHMADANI SAFITRI, A.Md.A.K', 'ayu rahmadani safitri, a.md.a.k', 'Penunjang Medis', 'Pranata Laboratorium Kesehatan Terampil', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'II/c', '01 Apr 2026', 'available', ''),
    ('198905302014022001', 'WHESI NURWENDA, S.Tr.Kes', 'whesi nurwenda, s.tr.kes', 'Penunjang Medis', 'Perekam Medis Pertama', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/b', '05 Des 2025', 'available', ''),
    ('199306032015012001', 'WENNY IRMAWATI NURJANAH, S.Tr.Kes', 'wenny irmawati nurjanah, s.tr.kes', 'Penunjang Medis', 'Perekam Medis Pertama', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/a', '05 Des 2025', 'available', ''),
    ('199005102023212005', 'NUR FITRI YENI SUSILO, A.Md.RMIK', 'nur fitri yeni susilo, a.md.rmik', 'Penunjang Medis', 'Perekam Medis Terampil', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'VII', '24 Mei 2023', 'available', ''),
    ('199111162024212003', 'SRI NOPIARNI, A.Md.RMIK', 'sri nopiarni, a.md.rmik', 'Penunjang Medis', 'Perekam Medis Terampil', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199602192024212003', 'ARASH PITRA, A.Md.RMIK.', 'arash pitra, a.md.rmik.', 'Penunjang Medis', 'Perekam Medis Terampil', 'Seksi Pelayanan Penunjang Medik', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199303122020121012', 'REZA KUS RAMADYANTO, A.Md.RMIK', 'reza kus ramadyanto, a.md.rmik', 'Penunjang Medis', 'Perekam Medis Terampil', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'II/d', '08 Nov 2022', 'available', ''),
    ('199703122020122014', 'BERNADETA DWI RETNO WULANDARI, A.Md.Kes', 'bernadeta dwi retno wulandari, a.md.kes', 'Penunjang Medis', 'Perekam Medis Terampil', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'II/d', '08 Nov 2022', 'available', ''),
    ('197301011994032009', 'NURLIA, S.ST', 'nurlia, s.st', 'Penunjang Medis', 'Radiografer Muda', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/c', '05 Des 2025', 'available', ''),
    ('199710012020122011', 'WAHYU INDRIYANI, S.Tr.Kes.(Rad)', 'wahyu indriyani, s.tr.kes.(rad)', 'Penunjang Medis', 'Radiografer Pertama', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/b', '02 Jan 2023', 'available', ''),
    ('198406122006042008', 'NINDY RENYLDE, A.Md.Rad', 'nindy renylde, a.md.rad', 'Penunjang Medis', 'Radiografer Penyelia', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/d', '19 Nov 2021', 'available', ''),
    ('198912222015011001', 'FIKO ARYANTO, AMD.RAD', 'fiko aryanto, amd.rad', 'Penunjang Medis', 'Radiografer Mahir', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/b', '22 Feb 2021', 'available', ''),
    ('199107122015011001', 'RIZKY PURWITO, A.Md', 'rizky purwito, a.md', 'Penunjang Medis', 'Radiografer Mahir', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/b', '19 Nov 2021', 'available', ''),
    ('198605112008021001', 'ANDRIANSYAH, AMR', 'andriansyah, amr', 'Penunjang Medis', 'Radiografer Terampil', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/a', '09 Jul 2012', 'available', ''),
    ('198907202020121009', 'HARJIMAN, A.Md.Rad', 'harjiman, a.md.rad', 'Penunjang Medis', 'Radiografer Terampil', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'II/d', '03 Okt 2022', 'available', ''),
    ('199112102020121012', 'RIDHA AYUB, A. Md. Rad', 'ridha ayub, a. md. rad', 'Penunjang Medis', 'Radiografer Terampil', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'II/d', '24 Okt 2022', 'available', ''),
    ('199309242015011002', 'FAUZAN SEFTIAWAN, S.ST', 'fauzan seftiawan, s.st', 'Penunjang Medis', 'Sanitarian Muda', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/c', '22 Des 2023', 'available', ''),
    ('199510182023212002', 'RABIATUL AWANSYARI, S.Tr.KL.', 'rabiatul awansyari, s.tr.kl.', 'Penunjang Medis', 'Sanitarian Pertama', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK', 'ASN', 2027, 'IX', '24 Mei 2023', 'available', ''),
    ('198007242010011006', 'ROBBY RAMLAN, A.Md.Kesling', 'robby ramlan, a.md.kesling', 'Penunjang Medis', 'Sanitarian Mahir', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/a', '11 Jul 2023', 'available', ''),
    ('197802172000032003', 'VERANITA, S.ST', 'veranita, s.st', 'Penunjang Medis', 'Epidemiolog Kesehatan Muda', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/c', '03 Mar 2021', 'available', ''),
    ('197105081994032007', 'SUHARTATIK, A.Md.Kes', 'suhartatik, a.md.kes', 'Penunjang Medis', 'Epidemiolog Kesehatan Penyelia', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/d', '01 Apr 2020', 'available', ''),
    ('199104202020122014', 'NUR FITRIATI, S.K.M', 'nur fitriati, s.k.m', 'Penunjang Medis', 'Pembimbing Kesehatan Kerja Pertama', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/b', '30 Agu 2022', 'available', ''),
    ('199506292020122012', 'INGGRIANI KURNIATI SUDHIARTO PUTRI, S.Gz', 'inggriani kurniati sudhiarto putri, s.gz', 'Penunjang Medis', 'Nutrisionis Pertama', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/a', '25 Agu 2022', 'available', ''),
    ('196908061990032006', 'WIDAYATI, A.Md.Gizi', 'widayati, a.md.gizi', 'Penunjang Medis', 'Nutrisionis Penyelia', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/d', '04 Jan 2021', 'available', ''),
    ('198801042010012001', 'FITRI EKA NURHASANAH, S.Tr.Gz', 'fitri eka nurhasanah, s.tr.gz', 'Penunjang Medis', 'Nutrisionis Penyelia', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/c', '25 Jul 2023', 'available', ''),
    ('197404142000122003', 'ANI MAULANI, A.Md.Gizi', 'ani maulani, a.md.gizi', 'Penunjang Medis', 'Nutrisionis Penyelia', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/c', '30 Des 2022', 'available', ''),
    ('199311162020122005', 'MUTIA ANISA KAROMAH, A.Md.Gz.', 'mutia anisa karomah, a.md.gz.', 'Penunjang Medis', 'Nutrisionis Terampil', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'II/d', '27 Okt 2022', 'available', ''),
    ('199405052020122021', 'ERNY WULANDA PRATIWI, A.Md.Gz', 'erny wulanda pratiwi, a.md.gz', 'Penunjang Medis', 'Nutrisionis Terampil', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'II/d', '31 Okt 2022', 'available', ''),
    ('199712182020122007', 'DWIKA DESTIARA DEWI, A.Md.Gz', 'dwika destiara dewi, a.md.gz', 'Penunjang Medis', 'Nutrisionis Terampil', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'II/d', '03 Okt 2022', 'available', ''),
    ('197610102011011003', 'M. TOHA SUSILO UTOMO, A.Md.TEM', 'm. toha susilo utomo, a.md.tem', 'Penunjang Medis', 'Teknisi Elektromedis Mahir', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/b', '24 Feb 2020', 'available', ''),
    ('198201272005012004', 'Ns. INANIYAH, S.Kep', 'ns. inaniyah, s.kep', 'Keperawatan & Kebidanan', 'Perawat Madya', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'IV/a', '05 Nov 2024', 'available', ''),
    ('197807101998032003', 'YULIAH, S.Kep., Ns', 'yuliah, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Madya', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/d', '04 Mar 2025', 'available', ''),
    ('198709222015012001', 'SITI RAHIMA HARAHAP, S.Kep, Ns', 'siti rahima harahap, s.kep, ns', 'Keperawatan & Kebidanan', 'Perawat Muda', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/d', '13 Sep 2021', 'available', ''),
    ('198111252006042026', 'U NURDIANTINI, S.Kep., Ns', 'u nurdiantini, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Muda', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/d', '05 Des 2025', 'available', ''),
    ('198009292009032008', 'KHAIRANI, S.Kep., Ns', 'khairani, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Muda', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/d', '01 Sep 2025', 'available', ''),
    ('197703052000032003', 'SARI RUSLIAWATI, S.Kep., Ns', 'sari rusliawati, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Muda', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/d', '26 Des 2022', 'available', ''),
    ('198406072014022001', 'ROSIANA DEWI, S.Kep.Ns', 'rosiana dewi, s.kep.ns', 'Keperawatan & Kebidanan', 'Perawat Muda', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/d', '31 Mar 2021', 'available', ''),
    ('199001202015012002', 'IKA SAPUTRI, S.Kep, Ners', 'ika saputri, s.kep, ners', 'Keperawatan & Kebidanan', 'Perawat Muda', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/c', '12 Sep 2024', 'available', ''),
    ('198906152015012001', 'ADE WAHYUNI, S.Kep, Ners', 'ade wahyuni, s.kep, ners', 'Keperawatan & Kebidanan', 'Perawat Muda', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/c', '12 Sep 2024', 'available', ''),
    ('199308172025212091', 'Ns. AGUSTRI HANDAYANI, S.Kep', 'ns. agustri handayani, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199106182025212071', 'YUNI KURNIATI, S.Kep, Ners', 'yuni kurniati, s.kep, ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199201152025211122', 'MUHAMMAD YUNUS PRAYOGI, S.Kep., Ners.', 'muhammad yunus prayogi, s.kep., ners.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199412022025212083', 'ADE NURUL FAJRIYANI, S.Kep, Ns', 'ade nurul fajriyani, s.kep, ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199310302025211116', 'Ns. MIQDAD AHRARI, S.Kep', 'ns. miqdad ahrari, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199502202025211115', 'Ns. RAMDANI SAPUTRA, S.Kep.', 'ns. ramdani saputra, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199604172025212128', 'Ns. SYF. USTIANI EKA PUTRI, S.Kep.', 'ns. syf. ustiani eka putri, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('198911242025212078', 'DINDA MAY DITHA, S.Kep, Ns', 'dinda may ditha, s.kep, ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('198908272024212005', 'LIA PRADHITYA, S.Kep., Ns', 'lia pradhitya, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('198807242024211002', 'WISNU ADHARI UTOMO, S.Kep., Ners', 'wisnu adhari utomo, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199707052024211003', 'HADEZ MAHENDRA, S.Tr.Kep, Ns', 'hadez mahendra, s.tr.kep, ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199306142024212008', 'SYARIFAH AYU LESTARI, S.Kep., Ners', 'syarifah ayu lestari, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199310052025211009', 'ACHMAD RUSLAN, S.Kep., Ners', 'achmad ruslan, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('198706212025212011', 'SURYA RANTAUMAWATI PERTIWI, S.Kep., Ns', 'surya rantaumawati pertiwi, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('198910192025211011', 'ARRI ALAMSYAH, S.Kep., Ners', 'arri alamsyah, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199211012024212007', 'NOFIA HENING SONGKOWATI, S.Kep., Ns', 'nofia hening songkowati, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199107222025212013', 'FARIHATUN HIDAYATI, S.Kep., Ners', 'farihatun hidayati, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199210232024212008', 'FADLI HUDA, S.Kep, Ns', 'fadli huda, s.kep, ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199103022024211001', 'AVID RIZAL HIMAWAN, S.Kep, Ns', 'avid rizal himawan, s.kep, ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('198812302024211004', 'ARI ASMARA, S.Kep., Ners', 'ari asmara, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199109032024211003', 'Ns. MUHAMMAD ANSYARI, S.Kep.', 'ns. muhammad ansyari, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199303282024212004', 'URAY SELVI RIESVIANTI, S.Kep., Ns', 'uray selvi riesvianti, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199110022024211004', 'SYARIF MUCHABIIR, S.Kep., Ns', 'syarif muchabiir, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199301072025211008', 'ARIS TRI WICAKSONO, S.Kep., Ners', 'aris tri wicaksono, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199301212024211002', 'ARY SETIAWAN, S.Kep, Ns.', 'ary setiawan, s.kep, ns.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199105012025212015', 'FENY FITRIYANI, S.Kep., Ners', 'feny fitriyani, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('198808022025211008', 'ROBBY GUNAWAN, S.Kep., Ners', 'robby gunawan, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('198809202025211011', 'MUHAMMAD IRFAN, S.Kep., Ners', 'muhammad irfan, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199105132025212016', 'MELLY SRIWAHYUNI, S.Kep., Ns', 'melly sriwahyuni, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199404302025212010', 'ERWINITA RUKMANA, S.Kep., Ners', 'erwinita rukmana, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199110232025212013', 'WITA WIDYANTI, S.Kep., Ners', 'wita widyanti, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('198910022025211010', 'FERRY ARIFTO, S.Kep., Ners', 'ferry arifto, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('198907232023212004', 'TUTI SUMARNI, S.Kep', 'tuti sumarni, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '24 Mei 2023', 'available', ''),
    ('199103192025212012', 'NOPA FAJARWATI, S. Kep, Ns', 'nopa fajarwati, s. kep, ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199106292023211001', 'Ns. CHANDRA DWI JUNIANTO, S. Kep.', 'ns. chandra dwi junianto, s. kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '24 Mei 2023', 'available', ''),
    ('199307012025212012', 'WELY JULITA ANGGRAINI, S.Kep., Ners', 'wely julita anggraini, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199306132024212004', 'Ns. NOVITA JUNIARTI, S.Kep', 'ns. novita juniarti, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('198908212023212002', 'Ns. A. IRMAYANTI, S.Kep.', 'ns. a. irmayanti, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '24 Mei 2023', 'available', ''),
    ('198703012025212009', 'Ns. YUANITA QUIZARRINA, S.Kep', 'ns. yuanita quizarrina, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199307102025212021', 'SITI NURBAYA, S. Kep., Ners', 'siti nurbaya, s. kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199309162023212003', 'Ns. LISA SEPTIANTY, S.Kep.', 'ns. lisa septianty, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '24 Mei 2023', 'available', ''),
    ('199406022023211001', 'Ns. MUHAMMAD PRIBADI WICAKSONO, S.Kep', 'ns. muhammad pribadi wicaksono, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '24 Mei 2023', 'available', ''),
    ('199102272025212034', 'NURUL HASANAH, S.Kep., Ners', 'nurul hasanah, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '01 Sep 2025', 'available', ''),
    ('198904152025212018', 'SARESTY RAHMAYANI, S.Kep., Ners', 'saresty rahmayani, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199506232025212041', 'SRI WAHYUNI, S.Kep., Ners', 'sri wahyuni, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '01 Sep 2025', 'available', ''),
    ('199110292025212019', 'UKTININGRUM SUTIARTI, S.Kep., Ns', 'uktiningrum sutiarti, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199001022025212010', 'ARINI DWI HARTANTI, S.Kep., Ners', 'arini dwi hartanti, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199206052025211012', 'AL VIANDI, S. Kep., Ners', 'al viandi, s. kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199310302024212004', 'OCA OKTANIA PUJI LESTARI, S.Kep., Ns', 'oca oktania puji lestari, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('198907142023212004', 'NURAIDHAYANI, S.Kep., Ners', 'nuraidhayani, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '24 Mei 2023', 'available', ''),
    ('199209062024211001', 'WARIHARDI, S.Kep., Ns', 'warihardi, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199206182024211003', 'DADANG SETIAWAN, S.Kep., Ners', 'dadang setiawan, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199201252025212013', 'MERY AMELIA, S.Kep., Ners', 'mery amelia, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199302112024212007', 'Ns. AYU AFRIANI, S.Kep.', 'ns. ayu afriani, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199101072024212009', 'NENI HANDRIANI, S.Kep., Ns', 'neni handriani, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199406292023212002', 'QURNIATIN LATIVAH, S.Kep., Ners.', 'qurniatin lativah, s.kep., ners.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '24 Mei 2023', 'available', ''),
    ('199409142023211001', 'MUHAMMAD MAULIDIANSYAH, S.Kep. Ners.', 'muhammad maulidiansyah, s.kep. ners.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '24 Mei 2023', 'available', ''),
    ('198906182025212013', 'DWI RINI ANGRAINI, S.Kep., Ners', 'dwi rini angraini, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('199310162025211011', 'MANDA HADRIYANSYAH, S.Kep., Ners', 'manda hadriyansyah, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '05 Mei 2025', 'available', ''),
    ('198810022024212004', 'HARMAH OKTAVIANA, S.Kep., Ners', 'harmah oktaviana, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199203272024212009', 'SRI AISYAH MULYATI, S.Kep, NS', 'sri aisyah mulyati, s.kep, ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199403172024211006', 'MUSTAIN, S.Tr.Kep', 'mustain, s.tr.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'IX', '03 Mei 2024', 'available', ''),
    ('199501272025211006', 'KHUSNI ALI, S.Tr.Kep', 'khusni ali, s.tr.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'IX', '05 Mei 2025', 'available', ''),
    ('198710302019032005', 'Ns. EKA YULISTIA SARI, S.Kep.', 'ns. eka yulistia sari, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '30 Apr 2021', 'available', ''),
    ('199110032019032006', 'Ns. ISTAFIYANA RAHAYU, S.Kep', 'ns. istafiyana rahayu, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '30 Apr 2021', 'available', ''),
    ('199110222019032004', 'Ns. SHORAYA, S.Kep.', 'ns. shoraya, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '19 Apr 2021', 'available', ''),
    ('199210222019032006', 'Ns. LUTHFIANA DEWI, S.Kep', 'ns. luthfiana dewi, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '03 Mar 2021', 'available', ''),
    ('199103102015011001', 'U CHANDRA DWIZA, S.Kep.Ners', 'u chandra dwiza, s.kep.ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '31 Mar 2021', 'available', ''),
    ('199103232015012002', 'KARTIKA PUTRI YUWONO, S.Kep.Ns', 'kartika putri yuwono, s.kep.ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '31 Mar 2021', 'available', ''),
    ('199407212019031001', 'Ns. REZA JULIANDI, S.Kep.', 'ns. reza juliandi, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '03 Mar 2021', 'available', ''),
    ('199208122019032005', 'Ns. DWI LESTARI, S.Kep.', 'ns. dwi lestari, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '19 Apr 2021', 'available', ''),
    ('199305272019032009', 'Ns. WIDEA ERNAWATI, S.Kep.', 'ns. widea ernawati, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '19 Apr 2021', 'available', ''),
    ('199403062019032006', 'Ns. TRI DARSIH, S.Kep.', 'ns. tri darsih, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '19 Apr 2021', 'available', ''),
    ('199209222019032005', 'Ns. PRISKA SEPTRIWAHYU PUTRI, S.Kep', 'ns. priska septriwahyu putri, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '30 Apr 2021', 'available', ''),
    ('199210192019032011', 'Ns. NUR ANNISA, S.Kep', 'ns. nur annisa, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '30 Apr 2021', 'available', ''),
    ('199609042019032005', 'Ns. SEPTRI SARI, S.Kep.', 'ns. septri sari, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '30 Apr 2021', 'available', ''),
    ('199204212019032004', 'Ns. DIAN UKHTIANI, S.Kep', 'ns. dian ukhtiani, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '03 Mar 2021', 'available', ''),
    ('199402192019031003', 'Ns. RENDRA TRI SAPUTRA, S.Kep.', 'ns. rendra tri saputra, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '30 Apr 2021', 'available', ''),
    ('199208012019032012', 'Ns. AFRA OLIVIA, S.Kep', 'ns. afra olivia, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '25 Mei 2021', 'available', ''),
    ('199503072019032005', 'Ns. KARILLA PARISTI, S.Kep', 'ns. karilla paristi, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '30 Apr 2021', 'available', ''),
    ('198504202019032003', 'Ns. DEWI ISMIRNA HASANAH, S.Kep', 'ns. dewi ismirna hasanah, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '30 Apr 2021', 'available', ''),
    ('198908042019032005', 'Ns. JUMI AGUS PURNAMA WATI, S.Kep.', 'ns. jumi agus purnama wati, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '19 Apr 2021', 'available', ''),
    ('199211202019031008', 'Ns. EDY NOVRIADI, S.Kep.', 'ns. edy novriadi, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '19 Apr 2021', 'available', ''),
    ('198909202019032005', 'Ns. SEPTI RIA LIYANA, S.Kep.', 'ns. septi ria liyana, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '30 Apr 2021', 'available', ''),
    ('199112072019032005', 'Ns. INDAH WULANDARI, S.Kep.', 'ns. indah wulandari, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '31 Mar 2021', 'available', ''),
    ('199411292019032006', 'Ns. DIAH YULINA SARI NASUTION, S.Kep', 'ns. diah yulina sari nasution, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '30 Apr 2021', 'available', ''),
    ('199404092019032011', 'Ns. AFRIDA VIANNY, S.Kep', 'ns. afrida vianny, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '03 Mar 2021', 'available', ''),
    ('199710262025041001', 'Ns. RAHNU REZKI AL LUTHFI, S.Kep', 'ns. rahnu rezki al luthfi, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '01 Apr 2026', 'available', ''),
    ('199208032019032004', 'Ns. NISWATUL JANNAH, S.Kep', 'ns. niswatul jannah, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '19 Apr 2021', 'available', ''),
    ('199110222019032003', 'Ns. KESARINA KENCANA SIANTURI, S.Kep.', 'ns. kesarina kencana sianturi, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '31 Mar 2021', 'available', ''),
    ('199304232019032009', 'Ns. YENNY APRIYANI, S.Kep.', 'ns. yenny apriyani, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '19 Apr 2021', 'available', ''),
    ('199406292019032005', 'Ns. RICA PUSTIKAWATY, S.Kep.', 'ns. rica pustikawaty, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '19 Apr 2021', 'available', ''),
    ('199402102020122014', 'YOSEPHA, S.Kep.Ners.', 'yosepha, s.kep.ners.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '24 Mei 2023', 'available', ''),
    ('200010092025042004', 'DEWI SAFA OKTARINI, S.Kep., Ners.', 'dewi safa oktarini, s.kep., ners.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '01 Apr 2026', 'available', ''),
    ('199105152020122016', 'MARGEDIANA, S.Kep., Ns', 'margediana, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '24 Mei 2023', 'available', ''),
    ('199501072020122018', 'Ns. FIELDA DWINA SARASWATY, S.Kep.', 'ns. fielda dwina saraswaty, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '24 Mei 2023', 'available', ''),
    ('199406142020122019', 'DINI YUNI ANISA, S.Kep., Ns.', 'dini yuni anisa, s.kep., ns.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '24 Mei 2023', 'available', ''),
    ('199512192020122010', 'DEVI MERRY KRISTINA SINAGA, S.Kep., Ners', 'devi merry kristina sinaga, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '24 Mei 2023', 'available', ''),
    ('199507312020122019', 'TIARA AMALIA MENTARI, S. Kep., Ners.', 'tiara amalia mentari, s. kep., ners.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '24 Mei 2023', 'available', ''),
    ('199404202019032008', 'Ns. VIVI MELIANA SITINJAK, S.Kep', 'ns. vivi meliana sitinjak, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '29 Des 2020', 'available', ''),
    ('199904182025042002', 'ANNISA PIRLAILY PAZRIANI, S.Kep., Ners', 'annisa pirlaily pazriani, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '01 Apr 2026', 'available', ''),
    ('198110032007011003', 'ALVIAN SYUKRONI , S. Kep. Ners', 'alvian syukroni , s. kep. ners', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '09 Agu 2018', 'available', ''),
    ('198803062020121005', 'MARTINO HADI BOWO, S. Kep., Ners.', 'martino hadi bowo, s. kep., ners.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '24 Mei 2023', 'available', ''),
    ('199905172025042004', 'Ns. ELSA ANNISA, S.kep', 'ns. elsa annisa, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '01 Apr 2026', 'available', ''),
    ('199303282020122013', 'RISKA, S.Kep, Ns', 'riska, s.kep, ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '24 Mei 2023', 'available', ''),
    ('199002272020121004', 'FIRWAN SAPUTRA, S.Kep., Ns.', 'firwan saputra, s.kep., ns.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '24 Mei 2023', 'available', ''),
    ('199510182025042001', 'Ns. DAMALISTA, S.Kep.', 'ns. damalista, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '01 Apr 2026', 'available', ''),
    ('198908182019032007', 'Ns. VERCELLI ADUASTY HIRDALANA, S.Kep.', 'ns. vercelli aduasty hirdalana, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '19 Apr 2021', 'available', ''),
    ('199302222019032003', 'Ns. FEBRI TRISNAENI, S.Kep.', 'ns. febri trisnaeni, s.kep.', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '15 Sep 2021', 'available', ''),
    ('199501302020122016', 'Ns. RIFDA ANGELINA WULANDARI, S.Kep', 'ns. rifda angelina wulandari, s.kep', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '24 Mei 2023', 'available', ''),
    ('199405122020121008', 'DENI KURNIAWAN, S.Kep., Ns', 'deni kurniawan, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '24 Jul 2023', 'available', ''),
    ('197808161998031005', 'AHMAD SUNARYA, A.Md.Kep', 'ahmad sunarya, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Penyelia', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/d', '21 Apr 2021', 'available', ''),
    ('197201252000122002', 'MARSAULINA TAMPUBOLON, AMK', 'marsaulina tampubolon, amk', 'Keperawatan & Kebidanan', 'Perawat Penyelia', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/d', '20 Nov 2015', 'available', ''),
    ('197103291989122001', 'MARDIANA, S.Tr.Kep.', 'mardiana, s.tr.kep.', 'Keperawatan & Kebidanan', 'Perawat Penyelia', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/d', '01 Apr 2015', 'available', ''),
    ('197408311998031002', 'TENGKU YULHAIDIR, A.Md.Kep', 'tengku yulhaidir, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Penyelia', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/d', '01 Jun 2015', 'available', ''),
    ('197802011998032002', 'LIDIA SULIYANTI, S.Kep., Ns', 'lidia suliyanti, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Penyelia', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/c', '12 Sep 2024', 'available', ''),
    ('198606222009042003', 'LIZNA ROHANI BATUBARA, S.Kep, Ns', 'lizna rohani batubara, s.kep, ns', 'Keperawatan & Kebidanan', 'Perawat Penyelia', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/c', '12 Sep 2024', 'available', ''),
    ('198912282014022001', 'Ns. YESI, S.Kep', 'ns. yesi, s.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '03 Mar 2021', 'available', ''),
    ('198605082009022006', 'UMMI REZANIA, A.Md.Kep', 'ummi rezania, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '27 Okt 2020', 'available', ''),
    ('198803232010011003', 'M. IQBAL KUSUMA PUTRA, S.Kep., Ns', 'm. iqbal kusuma putra, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '01 Mar 2016', 'available', ''),
    ('198512312011012014', 'LIQA QULBIAH, S.Kep., Ns', 'liqa qulbiah, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '02 Jan 2018', 'available', ''),
    ('198601082009022003', 'SRI WAHYUNINGSIH, A.Md.Kep', 'sri wahyuningsih, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '16 Mar 2021', 'available', ''),
    ('199009052014022001', 'MELUN, S.Kep', 'melun, s.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '27 Agu 2020', 'available', ''),
    ('198609022014022001', 'RONA VITA, A.Md.Kep', 'rona vita, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '03 Mar 2021', 'available', ''),
    ('197811272005021002', 'ENDI, A.Md.Kep', 'endi, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '14 Jul 2021', 'available', ''),
    ('198512152015011001', 'ERWIN, A.Md.Kep', 'erwin, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '12 Sep 2024', 'available', ''),
    ('198712042015011001', 'FERY ROLANDO, A.Md.Kep', 'fery rolando, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '12 Sep 2024', 'available', ''),
    ('198902032015012001', 'VIVIN DEWI ANGGREANI, A.Md.Kep', 'vivin dewi anggreani, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '05 Nov 2024', 'available', ''),
    ('198402212009021001', 'ARIFIN, A.Md.Kep', 'arifin, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '05 Nov 2024', 'available', ''),
    ('199209112015012001', 'NURUL MASYITAH, A.Md.Kep', 'nurul masyitah, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '12 Sep 2024', 'available', ''),
    ('198706152015012001', 'LATIPAH, A.Md.Kep', 'latipah, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '22 Des 2023', 'available', ''),
    ('198612082009021002', 'FARHAT, A.Md.Kep', 'farhat, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '05 Nov 2024', 'available', ''),
    ('197811102000121003', 'JULIANSYAH, A.Md.Kep', 'juliansyah, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '22 Des 2023', 'available', ''),
    ('198811182015012001', 'NOVA HARVIANA, A.Md.Kep', 'nova harviana, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '22 Des 2023', 'available', ''),
    ('198810242025212051', 'LISMIRAWATI, A.Md.Kep', 'lismirawati, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199203032025211173', 'AREF WAHYU BUDIMAN, A.Md.Kep', 'aref wahyu budiman, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199202262025212074', 'WINDA RIANTIKA SARI, A.Md.Kep', 'winda riantika sari, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('198805312025211051', 'KASIANUS ASISVAN, A.Md. Kep', 'kasianus asisvan, a.md. kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('198909172024211002', 'SYARIF FAISAL ARDIANSYAH, A.Md.Kep', 'syarif faisal ardiansyah, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199105282024211003', 'ANDRE DWI WARDANA SAPUTRO, A.Md.Kep', 'andre dwi wardana saputro, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199308062023212003', 'AUSI SWANI AWANTI, A.Md.Kep.', 'ausi swani awanti, a.md.kep.', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '24 Mei 2023', 'available', ''),
    ('199207082023212003', 'FERRITICA ORIZA, A.Md.Kep.', 'ferritica oriza, a.md.kep.', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '24 Mei 2023', 'available', ''),
    ('199202122023212004', 'NUR AZIKIN, A.Md.Kep.', 'nur azikin, a.md.kep.', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '24 Mei 2023', 'available', ''),
    ('198002132023212001', 'SYF ROSIDAH, A.Md.Kep', 'syf rosidah, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '24 Mei 2023', 'available', ''),
    ('198510092023212001', 'MUTIA RAHMA ATIKA, A.Md.Kep', 'mutia rahma atika, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '24 Mei 2023', 'available', ''),
    ('198511032023212001', 'NOVITA SARI, A.Md.Kep.', 'novita sari, a.md.kep.', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '24 Mei 2023', 'available', ''),
    ('198401312023212001', 'NURHATI SARIFAH, A.Md.Kep', 'nurhati sarifah, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '24 Mei 2023', 'available', ''),
    ('199411202024211001', 'ADI PRABOWO, A.Md. Kep', 'adi prabowo, a.md. kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('198912252024211003', 'ANDRI DIAN VAHLEVI, A.Md.Kep', 'andri dian vahlevi, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('198711252024212002', 'SITI HALISA, A.Md.Kep', 'siti halisa, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('198910032024212005', 'NURMALINA ALMAL, A.Md.Kep', 'nurmalina almal, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('198912202024212005', 'RIZKI AMALIA, A. Md. Kep', 'rizki amalia, a. md. kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199011152024212006', 'NOVITASARI. M, A.Md Kep', 'novitasari. m, a.md kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199501082024212005', 'NURYANA, A.Md. Kep.', 'nuryana, a.md. kep.', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199104052024212003', 'AINDY RAHMATIKA SARI HAYATI, A.Md.Kep', 'aindy rahmatika sari hayati, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('198411122024212001', 'DIAN PRANA SARI, A. Md. Kep', 'dian prana sari, a. md. kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199102142024212005', 'DEWI RAHMAWATI PUTRI, A.Md.Kep', 'dewi rahmawati putri, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('198605132024212004', 'MARIA ULFA, A.Md.Kep', 'maria ulfa, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('198701052024212004', 'NURUL FIQIH, A.Md.Kep', 'nurul fiqih, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('198909052024211002', 'CATUR RAHMAT NUGRAHA, A.Md.Kep', 'catur rahmat nugraha, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199504252024212004', 'SELVIA NINGSIH, A.Md. Kep', 'selvia ningsih, a.md. kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199307212024212009', 'YULIA PUSPITASARI, A.Md.Kep', 'yulia puspitasari, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('198810312024212004', 'ENDANG SUMARNI, A.Md.Kep', 'endang sumarni, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199012142024211003', 'PITRUL IKHSAN, A.Md.Kep', 'pitrul ikhsan, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199306042025211008', 'EKA RIFANSYAH, A.Md.Kep', 'eka rifansyah, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199202112025211016', 'M.AZIZI, A.Md.Kep', 'm.azizi, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199407042025212011', 'YULI ANDRIYANI, A.Md.Kep', 'yuli andriyani, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('198910272025211009', 'MOCHAMMAD FAHMI, A.Md. Kep', 'mochammad fahmi, a.md. kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199406062025211011', 'RILO ZIGY RIEVALDI, A.Md.Kep', 'rilo zigy rievaldi, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199002162025212013', 'IRAWATI, A.Md.Kep', 'irawati, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199005042025211010', 'BENNY ASHARY, A.Md.Kep', 'benny ashary, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('198709292025211011', 'HARRI GUNAWAN, A.Md.Kep', 'harri gunawan, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199109142025211010', 'ACHMAT MUSTOFA, A.Md.Kep', 'achmat mustofa, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199205022025211009', 'WIRA CAHYADINATA, A.Md.Kep', 'wira cahyadinata, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199111022025211009', 'HERMAN, A.Md.Kep', 'herman, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199209212025212012', 'SELVI MUZI SEPTIANI, A. Md. Kep', 'selvi muzi septiani, a. md. kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199102252025211007', 'TONNY ALDINO PRATOMO, A.Md. Kep', 'tonny aldino pratomo, a.md. kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('198902172025212011', 'SYARIFAH WARDA, A.Md.Kep', 'syarifah warda, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199409022025211037', 'PRANA SANJAYA, A.Md.Kep', 'prana sanjaya, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '01 Sep 2025', 'available', ''),
    ('198709262025212036', 'URAY DIAY FATMASARI, A.Md.Kep', 'uray diay fatmasari, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '01 Sep 2025', 'available', ''),
    ('199309062025212053', 'TRY NUR HANDAYANI, A.Md.Kep.', 'try nur handayani, a.md.kep.', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '01 Sep 2025', 'available', ''),
    ('199212292025212016', 'ERNI YUSNITA, A.Md.Kep', 'erni yusnita, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199002072020121008', 'FEBLI NOVIANTO.J., A.Md.Kep', 'febli novianto.j., a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '24 Mei 2023', 'available', ''),
    ('198901262020121008', 'JANI SISWANTO, A.Md.Kep', 'jani siswanto, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '24 Okt 2022', 'available', ''),
    ('198911082020122009', 'NOVINA SARI, A.Md.Kep', 'novina sari, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '30 Des 2022', 'available', ''),
    ('198707032015012001', 'AISYAH, A.Md.Kep', 'aisyah, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '31 Mar 2021', 'available', ''),
    ('199401192015012001', 'WINDA PRASTIKA, A.Md.Kep', 'winda prastika, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '31 Mar 2021', 'available', ''),
    ('199510082020122013', 'AYU SETIOWATI, A.Md.Kep', 'ayu setiowati, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '05 Des 2022', 'available', ''),
    ('199602052020121005', 'ABDUH INDRA FIRMANSYAH, A.Md.Kep', 'abduh indra firmansyah, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '24 Okt 2022', 'available', ''),
    ('199109112020122019', 'MIRNA ULFAH, A.Md.Kep', 'mirna ulfah, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '25 Nov 2022', 'available', ''),
    ('199310052020121010', 'GRAND OKA BRIAN BARUS, A.Md.Kep', 'grand oka brian barus, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '24 Mei 2023', 'available', ''),
    ('199507052020122017', 'FLORIDA DWI JULIANTY, A.Md.Kep', 'florida dwi julianty, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '30 Nov 2022', 'available', ''),
    ('199006022020122008', 'ARI YUNI ASTITI, A.Md.Kep', 'ari yuni astiti, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '25 Nov 2022', 'available', ''),
    ('198504022020122007', 'AFRILIA, A.Md.Kep', 'afrilia, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '28 Okt 2022', 'available', ''),
    ('199310252020122011', 'DEVI ANGGRAINI HARAHAP, A.Md.Kep', 'devi anggraini harahap, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '30 Nov 2022', 'available', ''),
    ('199301142020122013', 'UMMI KURNIAWATI, A.Md.Kep', 'ummi kurniawati, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '25 Nov 2022', 'available', ''),
    ('199711152025042003', 'NOVITASARI CITRA HARIANA, A.Md.Kep', 'novitasari citra hariana, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/c', '01 Apr 2026', 'available', ''),
    ('199011022025041001', 'VICTOR CANDRA PURNAWINATA, A.Md.Kep', 'victor candra purnawinata, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/c', '01 Apr 2026', 'available', ''),
    ('199505312025042001', 'MONA YUNIA TEJANINGSIH, A.Md.Kep', 'mona yunia tejaningsih, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/c', '01 Apr 2026', 'available', ''),
    ('200208022025042001', 'ANISA KHAIRIYAH, A.Md.Kep', 'anisa khairiyah, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/c', '01 Apr 2026', 'available', ''),
    ('198709182009042001', 'NARITA, S.Tr.Keb, Bdn.', 'narita, s.tr.keb, bdn.', 'Keperawatan & Kebidanan', 'Bidan Muda', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/c', '27 Jun 2023', 'available', ''),
    ('199504282024212007', 'INTAN APRILLIANTI, S.Tr. Keb', 'intan aprillianti, s.tr. keb', 'Keperawatan & Kebidanan', 'Bidan Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'IX', '03 Mei 2024', 'available', ''),
    ('198903152024212007', 'RURI KURNIANDA SARI, S. Tr. Keb', 'ruri kurnianda sari, s. tr. keb', 'Keperawatan & Kebidanan', 'Bidan Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'IX', '03 Mei 2024', 'available', ''),
    ('199611202020122014', 'DESI WULANDARI, S.Tr.Keb', 'desi wulandari, s.tr.keb', 'Keperawatan & Kebidanan', 'Bidan Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '21 Feb 2023', 'available', ''),
    ('199612242020122012', 'DESY PURWANTI, S.Tr.Keb', 'desy purwanti, s.tr.keb', 'Keperawatan & Kebidanan', 'Bidan Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '24 Feb 2023', 'available', ''),
    ('199603022020122018', 'PUTRI RETNO ANZANI, S.Tr.Keb', 'putri retno anzani, s.tr.keb', 'Keperawatan & Kebidanan', 'Bidan Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '24 Feb 2023', 'available', ''),
    ('199502022020122017', 'KHARISMADHANY, S.Tr.Keb.', 'kharismadhany, s.tr.keb.', 'Keperawatan & Kebidanan', 'Bidan Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '28 Feb 2023', 'available', ''),
    ('199201282020122016', 'MENTARI JANUAR LISYADI, S.Keb.Bd.', 'mentari januar lisyadi, s.keb.bd.', 'Keperawatan & Kebidanan', 'Bidan Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '27 Feb 2023', 'available', ''),
    ('198808162011012004', 'AGUS YULIANI, S.Tr.Keb', 'agus yuliani, s.tr.keb', 'Keperawatan & Kebidanan', 'Bidan Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '05 Des 2025', 'available', ''),
    ('197805092006042013', 'HAIRUNNISYAH, S.Tr.Keb', 'hairunnisyah, s.tr.keb', 'Keperawatan & Kebidanan', 'Bidan Pertama', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '05 Des 2025', 'available', ''),
    ('197107051991012001', 'WIWIK KURNIATI, A.Md.Keb', 'wiwik kurniati, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Penyelia', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/d', '07 Jul 2015', 'available', ''),
    ('198703142008032001', 'RAHMAWATI, A.Md.Keb', 'rahmawati, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Penyelia', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/c', '17 Jul 2020', 'available', ''),
    ('197908292006042013', 'SUSHENDRI YANTI NINGSIH, A.Md.Keb', 'sushendri yanti ningsih, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Penyelia', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/c', '11 Jul 2023', 'available', ''),
    ('198603072015012001', 'KURNIAWATI, S.Tr.Keb.Bdn', 'kurniawati, s.tr.keb.bdn', 'Keperawatan & Kebidanan', 'Bidan Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '12 Sep 2024', 'available', ''),
    ('198411232010012018', 'NOVA ANDRIANA, A.Md.Keb', 'nova andriana, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, '', '21 Agu 2017', 'available', ''),
    ('198611172011012010', 'ADE RESKA NOVALIA, A.Md.Keb', 'ade reska novalia, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '21 Agu 2017', 'available', ''),
    ('199204242014032001', 'NELIS CHAIRUNNISA, A.Md.Keb', 'nelis chairunnisa, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '26 Sep 2022', 'available', ''),
    ('197510292005012004', 'SRI ASIH UTAMI, A.Md.Keb', 'sri asih utami, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '17 Jul 2018', 'available', ''),
    ('197408022006042023', 'NURHANA, A.Md.Keb', 'nurhana, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '17 Jul 2018', 'available', ''),
    ('197508232006042021', 'ASNIARTI, A.Md.Keb', 'asniarti, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '28 Jun 2022', 'available', ''),
    ('198612042010012003', 'DIAN KARTIKA, A.Md.Keb', 'dian kartika, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/a', '12 Sep 2024', 'available', ''),
    ('199312252025212141', 'DINI ALFIANITA, A.Md.Keb', 'dini alfianita, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199012232025212063', 'CICI SUCIATI, A.Md.Keb', 'cici suciati, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('198907082025212026', 'SULISTIYASIH, A.Md.Keb', 'sulistiyasih, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199107092025212017', 'SULISTIYANI, A.Md.Keb', 'sulistiyani, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199003212024212004', 'ELOK WIWIS HANDAYANI, A.Md, Keb', 'elok wiwis handayani, a.md, keb', 'Keperawatan & Kebidanan', 'Bidan Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('198604212024212004', 'ZURIYATI BAWIRZA, A.Md.Keb', 'zuriyati bawirza, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('198912272023212007', 'NANI HARYATI, A.Md.Keb.', 'nani haryati, a.md.keb.', 'Keperawatan & Kebidanan', 'Bidan Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '24 Mei 2023', 'available', ''),
    ('198906192025212010', 'DINI TRISWARDHANI, A.Md.Keb', 'dini triswardhani, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199302192025212008', 'ELI GIA FEBRUWATI, A.Md.Keb', 'eli gia februwati, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '05 Mei 2025', 'available', ''),
    ('199007062014022001', 'NINING DWI PUSPITASARI, A.Md.Keb', 'nining dwi puspitasari, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '09 Agu 2018', 'available', ''),
    ('198709082011012009', 'EVAYANTI TAMBUNAN, A.Md.Keb', 'evayanti tambunan, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '31 Mar 2021', 'available', ''),
    ('199208262015012001', 'ERIKA FITRIANY, A.Md.Keb', 'erika fitriany, a.md.keb', 'Keperawatan & Kebidanan', 'Bidan Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '31 Mar 2021', 'available', ''),
    ('197501011996032002', 'MEGAWATI, A.Md.KG', 'megawati, a.md.kg', 'Keperawatan & Kebidanan', 'Terapis Gigi dan Mulut Penyelia', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/d', '27 Apr 2022', 'available', ''),
    ('198303082006042011', 'ESTI, A.Md.Kg', 'esti, a.md.kg', 'Keperawatan & Kebidanan', 'Terapis Gigi dan Mulut Penyelia', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/d', '27 Apr 2022', 'available', ''),
    ('196904131989111001', 'EKO PRIYATMO, A.Md.KG', 'eko priyatmo, a.md.kg', 'Keperawatan & Kebidanan', 'Terapis Gigi dan Mulut Penyelia', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/d', '27 Apr 2022', 'available', ''),
    ('197310101995012001', 'EVA TRIANA, A.Md.KG', 'eva triana, a.md.kg', 'Keperawatan & Kebidanan', 'Terapis Gigi dan Mulut Penyelia', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/c', '27 Apr 2022', 'available', ''),
    ('198507202009022001', 'HENNI, A.Md.KG', 'henni, a.md.kg', 'Keperawatan & Kebidanan', 'Terapis Gigi dan Mulut Mahir', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/b', '05 Agu 2026', 'available', ''),
    ('197508301997032002', 'LINDAWATI, A.Md.KG', 'lindawati, a.md.kg', 'Keperawatan & Kebidanan', 'Terapis Gigi dan Mulut Terampil', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/d', '27 Apr 2022', 'available', ''),
    ('197109222001121004', 'dr. JOHNSON, Sp.S., M.Kes', 'dr. johnson, sp.s., m.kes', 'Medis', 'Dokter Utama', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/c', '01 Agu 2024', 'available', ''),
    ('197006052001122002', 'dr. NIHAYATUS SOLIKHAH', 'dr. nihayatus solikhah', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/c', '12 Jul 2018', 'available', ''),
    ('197909062006042010', 'dr. SRI HARTATI', 'dr. sri hartati', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/c', '24 Jan 2025', 'available', ''),
    ('197509172002122009', 'dr. VIDIA SARI, Sp.OG., Subsp.F.E.R', 'dr. vidia sari, sp.og., subsp.f.e.r', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/c', '23 Nov 2023', 'available', ''),
    ('197704082003122006', 'dr. NENY DWI ANGGRAENI, Sp.OG', 'dr. neny dwi anggraeni, sp.og', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/c', '29 Jun 2018', 'available', ''),
    ('198402212008022001', 'drAMANDA TRIXIE HARDIGALOEH, Sp.P.D.(K).', 'dramanda trixie hardigaloeh, sp.p.d.(k).', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/c', '16 Mei 2023', 'available', ''),
    ('196805082000031007', 'dr. I KETUT SUJANA, Sp.PD', 'dr. i ketut sujana, sp.pd', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/c', '22 Jul 2020', 'available', ''),
    ('198412132009021005', 'dr. ROSYADI AKBARRI, Sp.A', 'dr. rosyadi akbarri, sp.a', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/b', '09 Mei 2022', 'available', ''),
    ('198409282010011005', 'dr. BOBY EKO NUGROHO, Sp.B', 'dr. boby eko nugroho, sp.b', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/b', '31 Mei 2022', 'available', ''),
    ('197807032003122007', 'dr. RISTA LESTARI, M.Sc', 'dr. rista lestari, m.sc', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/b', '29 Jan 2021', 'available', ''),
    ('198005162009021002', 'dr. ACHMAD FAQIH, Sp.S', 'dr. achmad faqih, sp.s', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/b', '31 Mei 2022', 'available', ''),
    ('197501022006042005', 'dr. RADEN YUTTA INTEN, Sp.A., M.Kes', 'dr. raden yutta inten, sp.a., m.kes', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/b', '09 Mei 2022', 'available', ''),
    ('197705122006042028', 'drNURITA KUSUMAWATI', 'drnurita kusumawati', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/b', '01 Agu 2016', 'available', ''),
    ('197603112008042001', 'dr. MADYAWATI, Sp.Rad', 'dr. madyawati, sp.rad', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/a', '31 Mei 2022', 'available', ''),
    ('198303062009021002', 'dr. WIDY SETIAWAN, M.Sc., Sp.A', 'dr. widy setiawan, m.sc., sp.a', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/a', '25 Mei 2022', 'available', ''),
    ('197205142003121006', 'dr. SAMPAN BERLIAN DWI KUNCOROYEKTI, SP.An', 'dr. sampan berlian dwi kuncoroyekti, sp.an', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/a', '24 Jan 2025', 'available', ''),
    ('197207072002122005', 'dr. SRI YULIANI ELIDA, Sp.M., M.Sc.', 'dr. sri yuliani elida, sp.m., m.sc.', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/a', '25 Jul 2023', 'available', ''),
    ('198008192009022001', 'dr. HERNI, Sp-KK', 'dr. herni, sp-kk', 'Medis', 'Dokter Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/a', '29 Jan 2021', 'available', ''),
    ('198110222008032002', 'dr. ARIE RAKHMINI', 'dr. arie rakhmini', 'Medis', 'Dokter Muda', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/d', '19 Feb 2020', 'available', ''),
    ('198906082015011001', 'dr. TOMMY ALEXANDER, Sp.JP', 'dr. tommy alexander, sp.jp', 'Medis', 'Dokter Muda', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/c', '01 Des 2025', 'available', ''),
    ('198308162010012007', 'dr. NUR ANNISA, Sp.P', 'dr. nur annisa, sp.p', 'Medis', 'Dokter Muda', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/c', '25 Mei 2022', 'available', ''),
    ('198406122009022003', 'dr. SUSY MELANIE, Sp.An', 'dr. susy melanie, sp.an', 'Medis', 'Dokter Muda', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/c', '20 Mei 2024', 'available', ''),
    ('198610082020122005', 'dr. INDAH PUSVITASARI, M.A.R.S', 'dr. indah pusvitasari, m.a.r.s', 'Medis', 'Dokter Muda', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/c', '04 Mar 2025', 'available', ''),
    ('197309112002121003', 'dr. MITSU DAPOT PARLINDUNGAN SIJABAT, Sp.BS', 'dr. mitsu dapot parlindungan sijabat, sp.bs', 'Medis', 'Dokter Muda', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/c', '31 Mei 2022', 'available', ''),
    ('198502152019032007', 'dr. ANJANGSARI WIJAYANTI, Sp.An.', 'dr. anjangsari wijayanti, sp.an.', 'Medis', 'Dokter Muda', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/c', '20 Mei 2024', 'available', ''),
    ('198905292024211004', 'dr. WELDA ALFIANSYAH', 'dr. welda alfiansyah', 'Medis', 'Dokter Pertama', 'Seksi Pelayanan Medik', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('198610202024212002', 'dr. INDAH WIDYASMARA', 'dr. indah widyasmara', 'Medis', 'Dokter Pertama', 'Seksi Pelayanan Medik', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('198802112024212002', 'dr. IKA BELINDA PERMATA SARI', 'dr. ika belinda permata sari', 'Medis', 'Dokter Pertama', 'Seksi Pelayanan Medik', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('199011162024211006', 'dr. ABDULLAH', 'dr. abdullah', 'Medis', 'Dokter Pertama', 'Seksi Pelayanan Medik', 'PPPK', 'ASN', 2027, 'X', '03 Mei 2024', 'available', ''),
    ('198710142023212004', 'dr. RATIH KUMALASARI', 'dr. ratih kumalasari', 'Medis', 'Dokter Pertama', 'Seksi Pelayanan Medik', 'PPPK', 'ASN', 2027, 'X', '24 Mei 2023', 'available', ''),
    ('198705112023211002', 'dr. BAYU Z. WIRASAKTI', 'dr. bayu z. wirasakti', 'Medis', 'Dokter Pertama', 'Seksi Pelayanan Medik', 'PPPK', 'ASN', 2027, 'X', '24 Mei 2023', 'available', ''),
    ('198608232019031002', 'dr. VIDIATMA AGBARI, Sp.OG', 'dr. vidiatma agbari, sp.og', 'Medis', 'Dokter Pertama', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/c', '29 Okt 2024', 'available', ''),
    ('198805142015011001', 'dr. RHOMADON APDANI, Sp.KJ', 'dr. rhomadon apdani, sp.kj', 'Medis', 'Dokter Pertama', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/c', '30 Jul 2026', 'available', ''),
    ('199103052019031004', 'dr. IVAN HISAR MAROLOP SIHOMBING', 'dr. ivan hisar marolop sihombing', 'Medis', 'Dokter Pertama', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/c', '28 Jun 2022', 'available', ''),
    ('198612232015012001', 'dr. DEBBIE YOURNITA, Sp.P.A', 'dr. debbie yournita, sp.p.a', 'Medis', 'Dokter Pertama', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/c', '05 Jun 2025', 'available', ''),
    ('199311302025042002', 'dr. GITA RISTI NOVIANTI', 'dr. gita risti novianti', 'Medis', 'Dokter Pertama', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/b', '01 Apr 2026', 'available', ''),
    ('198511262015011002', 'dr. MUHAMMAD BAYU MAULIDIAN', 'dr. muhammad bayu maulidian', 'Medis', 'Dokter Pertama', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/b', '25 Sep 2024', 'available', ''),
    ('198006022008022001', 'drg. TRIESKA ANNISA, Sp.K.G.A', 'drg. trieska annisa, sp.k.g.a', 'Medis', 'Dokter Gigi Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/b', '29 Jan 2021', 'available', ''),
    ('198005052008022002', 'drgMAJDIYANA', 'drgmajdiyana', 'Medis', 'Dokter Gigi Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/a', '21 Agu 2017', 'available', ''),
    ('198605092011012004', 'drg. LULUK YULIANANI, Sp.BM', 'drg. luluk yulianani, sp.bm', 'Medis', 'Dokter Gigi Muda', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/d', '27 Feb 2023', 'available', ''),
    ('197706052005022011', 'drgRR. RATRI DINI PRASIWI', 'drgrr. ratri dini prasiwi', 'Medis', 'Dokter Gigi Muda', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/d', '07 Jan 2019', 'available', ''),
    ('199012142015012001', 'drg. DESY MARLIN PARSAULIAN BR SITUMORANG, Sp.Perio', 'drg. desy marlin parsaulian br situmorang, sp.perio', 'Medis', 'Dokter Gigi Muda', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/c', '24 Jul 2023', 'available', ''),
    ('198111032009022001', 'MARIA NOFAOLA, S.Psi, M.Psi', 'maria nofaola, s.psi, m.psi', 'Penunjang Medis', 'Psikolog Klinis Madya', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'IV/a', '16 Mar 2022', 'available', ''),
    ('199603162020122018', 'NABILA CLAUDIA, S.Tr.Ftr', 'nabila claudia, s.tr.ftr', 'Penunjang Medis', 'Fisioterapis Pertama', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/b', '02 Jan 2023', 'available', ''),
    ('198307162006042007', 'DENI DWI YULIANTI, A.MF', 'deni dwi yulianti, a.mf', 'Penunjang Medis', 'Fisioterapis Penyelia', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/c', '25 Sep 2024', 'available', ''),
    ('197809282009021001', 'SUDRAJAT, AMF', 'sudrajat, amf', 'Penunjang Medis', 'Fisioterapis Mahir', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/a', '25 Jul 2023', 'available', ''),
    ('199306122020122011', 'DEWI LARASATI TRISTIANA, AMF', 'dewi larasati tristiana, amf', 'Penunjang Medis', 'Fisioterapis Terampil', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'II/d', '02 Jan 2023', 'available', ''),
    ('199208212020122011', 'ENDANG SARI PURWATININGSIH, AMF.', 'endang sari purwatiningsih, amf.', 'Penunjang Medis', 'Fisioterapis Terampil', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'II/d', '01 Sep 2025', 'available', ''),
    ('199703242019032001', 'ERWINDA CINTIA PINANTRI, A.Md.Ft.', 'erwinda cintia pinantri, a.md.ft.', 'Penunjang Medis', 'Fisioterapis Terampil', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'II/c', '01 Sep 2025', 'available', ''),
    ('196912191991031008', 'HILMAN CHANDRA, S.ST', 'hilman chandra, s.st', 'Keperawatan & Kebidanan', 'Penata Anestesi Muda', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/d', '04 Jan 2021', 'available', ''),
    ('199109182024211004', 'FAJAR ANSHARI, S.Kep., Ns', 'fajar anshari, s.kep., ns', 'Keperawatan & Kebidanan', 'Penata Anestesi Pertama', 'Seksi Pelayanan Medik', 'PPPK', 'ASN', 2027, 'IX', '03 Mei 2024', 'available', ''),
    ('199101072019031003', 'ANDREAN BUDI LUQMANA, ST', 'andrean budi luqmana, st', 'Keperawatan & Kebidanan', 'Penata Anestesi Pertama', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/b', '15 Des 2020', 'available', ''),
    ('199001132019031006', 'ARIF MULIA, ST.Kep.', 'arif mulia, st.kep.', 'Keperawatan & Kebidanan', 'Penata Anestesi Pertama', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/b', '15 Des 2020', 'available', ''),
    ('200106022025042003', 'SITI FAIQAH MAULIDIA, S.Tr.Kes', 'siti faiqah maulidia, s.tr.kes', 'Keperawatan & Kebidanan', 'Penata Anestesi Pertama', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/a', '01 Apr 2026', 'available', ''),
    ('199001142019032004', 'dr. YENI ANGGRAINI', 'dr. yeni anggraini', 'Medis', 'Dokter KJ9', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/c', '01 Okt 2026', 'available', ''),
    ('198405202009022003', 'DINA FITRIANA, SKM', 'dina fitriana, skm', 'Manajemen & Kesehatan Masyarakat', 'Analis Sumber Daya Manusia Aparatur Muda', 'Subbag Umum & Aparatur', 'PNS', 'ASN', 2027, 'III/d', '17 Nov 2023', 'available', ''),
    ('199502222020122015', 'LAILY FEBRIANI, S.S.T', 'laily febriani, s.s.t', 'Manajemen & Kesehatan Masyarakat', 'Analis Sumber Daya Manusia Aparatur Pertama', 'Subbag Umum & Aparatur', 'PNS', 'ASN', 2027, 'III/b', '17 Nov 2023', 'available', ''),
    ('199005152024211018', 'RIAN SUGISMAN, A.Md.Kom', 'rian sugisman, a.md.kom', 'Administrasi & Keuangan', 'Pranata Komputer Terampil', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('199004202024211013', 'ROYANDRI, A.Md', 'royandri, a.md', 'Administrasi & Keuangan', 'Pranata Komputer Terampil', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK', 'ASN', 2027, 'VII', '03 Mei 2024', 'available', ''),
    ('200008112025041003', 'ABDURRAHMAN HADI, A.Md.Kom', 'abdurrahman hadi, a.md.kom', 'Administrasi & Keuangan', 'Pranata Komputer Terampil', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'II/c', '01 Apr 2026', 'available', ''),
    ('197907292009021001', 'ARIEF BUDIMAN, SH', 'arief budiman, sh', 'Manajemen & Kesehatan Masyarakat', 'Penelaah Teknis Kebijakan', 'Subbag Umum & Aparatur', 'PNS', 'ASN', 2027, 'III/d', '01 Apr 2025', 'available', ''),
    ('199101102020121003', 'dr. MUHAMMAD SHIDDIQ', 'dr. muhammad shiddiq', 'Manajemen & Kesehatan Masyarakat', 'Penelaah Teknis Kebijakan', 'Subbag Umum & Aparatur', 'PNS', 'ASN', 2027, 'III/c', '05 Des 2025', 'available', ''),
    ('198206172012122003', 'JULIA, SH', 'julia, sh', 'Manajemen & Kesehatan Masyarakat', 'Penelaah Teknis Kebijakan', 'Subbag Umum & Aparatur', 'PNS', 'ASN', 2027, 'III/c', '01 Apr 2025', 'available', ''),
    ('198509242009022006', 'SRI RAHAYU, SKM', 'sri rahayu, skm', 'Manajemen & Kesehatan Masyarakat', 'Penelaah Teknis Kebijakan', 'Subbag Perencanaan', 'PNS', 'ASN', 2027, 'III/d', '01 Apr 2025', 'available', ''),
    ('197008061992032007', 'WIWIN KUSUMA DEWI, S.ST', 'wiwin kusuma dewi, s.st', 'Manajemen & Kesehatan Masyarakat', 'Penelaah Teknis Kebijakan', 'Subbag Keuangan', 'PNS', 'ASN', 2027, 'III/d', '01 Apr 2025', 'available', ''),
    ('197709202010012009', 'SYARIFAH FITRIANY, SE', 'syarifah fitriany, se', 'Manajemen & Kesehatan Masyarakat', 'Penelaah Teknis Kebijakan', 'Subbag Keuangan', 'PNS', 'ASN', 2027, 'III/d', '01 Apr 2025', 'available', ''),
    ('198107052008032001', 'WISUDA WATI, SE', 'wisuda wati, se', 'Manajemen & Kesehatan Masyarakat', 'Penelaah Teknis Kebijakan', 'Subbag Keuangan', 'PNS', 'ASN', 2027, 'III/d', '01 Apr 2025', 'available', ''),
    ('198205202006042016', 'SOFIA WAHYU LESTARI, S.Akun', 'sofia wahyu lestari, s.akun', 'Manajemen & Kesehatan Masyarakat', 'Penelaah Teknis Kebijakan', 'Subbag Keuangan', 'PNS', 'ASN', 2027, 'III/d', '01 Apr 2025', 'available', ''),
    ('198007012025212010', 'ANI SARTIKA, S.H.', 'ani sartika, s.h.', 'Administrasi & Keuangan', 'Penata Layanan Operasional', 'Subbag Umum & Aparatur', 'PPPK', 'ASN', 2027, 'IX', '01 Mar 2025', 'available', ''),
    ('198601102025211005', 'ADHITYA FERNANDA, S.H.', 'adhitya fernanda, s.h.', 'Administrasi & Keuangan', 'Penata Layanan Operasional', 'Subbag Umum & Aparatur', 'PPPK', 'ASN', 2027, 'IX', '01 Mar 2025', 'available', ''),
    ('197905092025212021', 'NELLY SURYANI, S.E.', 'nelly suryani, s.e.', 'Administrasi & Keuangan', 'Penata Layanan Operasional', 'Subbag Keuangan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199409282025212013', 'SUNDARI PRATIWI, S.Ak.', 'sundari pratiwi, s.ak.', 'Administrasi & Keuangan', 'Penata Layanan Operasional', 'Subbag Keuangan', 'PPPK', 'ASN', 2027, 'IX', '01 Mar 2025', 'available', ''),
    ('199404042019032009', 'ERINA LIA, A.Md.', 'erina lia, a.md.', 'Administrasi & Keuangan', 'Pengolah Data dan Informasi', 'Subbag Umum & Aparatur', 'PNS', 'ASN', 2027, 'II/d', '01 Apr 2025', 'available', ''),
    ('198607162025211016', 'ANDI KURNIAWAN', 'andi kurniawan', 'Administrasi & Keuangan', 'Pengadministrasi Perkantoran', 'Subbag Umum & Aparatur', 'PPPK', 'ASN', 2027, 'V', '01 Mar 2025', 'available', ''),
    ('197007271991032011', 'ERNY YUSLIANTI', 'erny yuslianti', 'Administrasi & Keuangan', 'Pengadministrasi Perkantoran', 'Subbag Umum & Aparatur', 'PNS', 'ASN', 2027, 'III/b', '01 Apr 2025', 'available', ''),
    ('197708162007012022', 'SURYA RAMDANIAH', 'surya ramdaniah', 'Administrasi & Keuangan', 'Pengadministrasi Perkantoran', 'Subbag Umum & Aparatur', 'PNS', 'ASN', 2027, 'III/a', '01 Apr 2025', 'available', ''),
    ('198705012025212055', 'MIA PRAMITA', 'mia pramita', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Subbag Umum & Aparatur', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('198201252025211040', 'YANUAR TRI SETIABUDI, SH', 'yanuar tri setiabudi, sh', 'Administrasi & Keuangan', 'Penata Layanan Operasional', 'Subbag Perencanaan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199102202025212012', 'DWI SUKMA PERMATA SARI, S.E.', 'dwi sukma permata sari, s.e.', 'Administrasi & Keuangan', 'Penata Layanan Operasional', 'Subbag Perencanaan', 'PPPK', 'ASN', 2027, 'IX', '01 Mar 2025', 'available', ''),
    ('198007032025212003', 'ARTATI SETIATI, SE', 'artati setiati, se', 'Administrasi & Keuangan', 'Penata Layanan Operasional', 'Subbag Perencanaan', 'PPPK', 'ASN', 2027, 'IX', '01 Mar 2025', 'available', ''),
    ('200110022025042006', 'TASYA MASITA, S.Kom', 'tasya masita, s.kom', 'Administrasi & Keuangan', 'Penata Kelola Sistem dan Teknologi Informasi', 'Subbag Keuangan', 'PNS', 'ASN', 2027, 'III/a', '01 Apr 2025', 'available', ''),
    ('199705122025211103', 'KURNIA DWICAHYO, A.Md.Kom', 'kurnia dwicahyo, a.md.kom', 'Administrasi & Keuangan', 'Pengelola Layanan Operasional', 'Subbag Keuangan', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('197801202025211004', 'WIWIK ANDRIYANTO, A.Md', 'wiwik andriyanto, a.md', 'Administrasi & Keuangan', 'Pengelola Layanan Operasional', 'Subbag Keuangan', 'PPPK', 'ASN', 2027, 'VII', '01 Mar 2025', 'available', ''),
    ('199904182025212008', 'AYU DWI HAPSARI, A.Md.Ak', 'ayu dwi hapsari, a.md.ak', 'Administrasi & Keuangan', 'Pengelola Layanan Operasional', 'Subbag Keuangan', 'PPPK', 'ASN', 2027, 'VII', '01 Mar 2025', 'available', ''),
    ('199412112020122011', 'DEVI YULIANTI, S.FARM., APT', 'devi yulianti, s.farm., apt', 'Manajemen & Kesehatan Masyarakat', 'Penelaah Teknis Kebijakan', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/b', '08 Okt 2025', 'available', ''),
    ('199006152025212005', 'MILDA ANTONI, A.Md.Keb', 'milda antoni, a.md.keb', 'Administrasi & Keuangan', 'Pengelola Layanan Operasional', 'Seksi Pelayanan Medik', 'PPPK', 'ASN', 2027, 'VII', '01 Mar 2025', 'available', ''),
    ('198810232010011002', 'MUHAMMAD EDWIN HAFIIZH, A.Md.Fis', 'muhammad edwin hafiizh, a.md.fis', 'Administrasi & Keuangan', 'Pengelola Layanan Operasional', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/a', '01 Apr 2025', 'available', ''),
    ('199203162025212007', 'SARI WAHYUNI, S.M', 'sari wahyuni, s.m', 'Administrasi & Keuangan', 'Penata Layanan Operasional', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'IX', '01 Mar 2025', 'available', ''),
    ('197502281997032003', 'SYARIFAH LENI FEBRIANY, A.Md.KG', 'syarifah leni febriany, a.md.kg', 'Administrasi & Keuangan', 'Pengelola Layanan Kesehatan', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'III/c', '01 Apr 2025', 'available', ''),
    ('199101052025042001', 'ZELVI JANIAR, A.Md.Kep', 'zelvi janiar, a.md.kep', 'Administrasi & Keuangan', 'Pengelola Layanan Kesehatan', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PNS', 'ASN', 2027, 'II/c', '01 Apr 2025', 'available', ''),
    ('199404232025212011', 'DIAN APRIANTI, AMd. Keb', 'dian aprianti, amd. keb', 'Administrasi & Keuangan', 'Pengelola Layanan Operasional', 'Seksi Pelayanan Keperawatan & Kebidanan', 'PPPK', 'ASN', 2027, 'VII', '01 Mar 2025', 'available', ''),
    ('197511081997032001', 'RATIH ANTIKTA, SKM', 'ratih antikta, skm', 'Manajemen & Kesehatan Masyarakat', 'Penelaah Teknis Kebijakan', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/d', '01 Apr 2025', 'available', ''),
    ('198501022010012025', 'RENI MAWARNI, A.Md.Far.', 'reni mawarni, a.md.far.', 'Administrasi & Keuangan', 'Pengelola Layanan Operasional', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/d', '16 Mar 2026', 'available', ''),
    ('198305122002121004', 'ENDRA KUSUMAWIJAYA, A.Md.Far', 'endra kusumawijaya, a.md.far', 'Administrasi & Keuangan', 'Pengelola Layanan Operasional', 'Seksi Pelayanan Penunjang Medik', 'PNS', 'ASN', 2027, 'III/b', '01 Okt 2025', 'available', ''),
    ('198606182025211019', 'INDRA DARMAWAN, S.Kep', 'indra darmawan, s.kep', 'Administrasi & Keuangan', 'Penata Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK', 'ASN', 2027, 'IX', '01 Mar 2025', 'available', ''),
    ('199207012025212018', 'DINDA FUJI LESTARI, S.Tr.Kesling', 'dinda fuji lestari, s.tr.kesling', 'Administrasi & Keuangan', 'Penata Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK', 'ASN', 2027, 'IX', '01 Mar 2025', 'available', ''),
    ('199102262014022001', 'NENI FEBRIANTI, A.Md', 'neni febrianti, a.md', 'Administrasi & Keuangan', 'Pengolah Data dan Informasi', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/a', '01 Apr 2025', 'available', ''),
    ('199706042025042007', 'RISKA SU''AINI, A.Md.Farm', 'riska su''aini, a.md.farm', 'Administrasi & Keuangan', 'Pengelola Layanan Kesehatan', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'II/c', '01 Apr 2025', 'available', ''),
    ('199502272025042001', 'RIZKA FEBRIANI LESTARI, A.Md.Farm', 'rizka febriani lestari, a.md.farm', 'Administrasi & Keuangan', 'Pengelola Layanan Kesehatan', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'II/c', '01 Apr 2025', 'available', ''),
    ('199410162025211047', 'RIZKY OKTARIANDY, A.Md.', 'rizky oktariandy, a.md.', 'Administrasi & Keuangan', 'Pengelola Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('197307201993032004', 'ROULY NAPITUPULU, A.Md.Keb', 'rouly napitupulu, a.md.keb', 'Administrasi & Keuangan', 'Pengelola Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/c', '01 Apr 2025', 'available', ''),
    ('197007171992032010', 'NANA HAIRIYANA, A.Md.Gizi', 'nana hairiyana, a.md.gizi', 'Administrasi & Keuangan', 'Pengelola Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/c', '01 Apr 2025', 'available', ''),
    ('197401091993032006', 'YOSEPHINE SONYA', 'yosephine sonya', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Kesehatan', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/d', '01 Apr 2025', 'available', ''),
    ('199110062025211062', 'IBRAHIM', 'ibrahim', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199204082025211066', 'ANDRI KURNIAWAN', 'andri kurniawan', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('198105152025211066', 'MUHAMMAD HARRY', 'muhammad harry', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('197501192025211022', 'HAFID SARBAINI', 'hafid sarbaini', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('197805212025211043', 'RAFIQ RACHMAN', 'rafiq rachman', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199410282025212083', 'OKY OCTAVIANTI', 'oky octavianti', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('198812232025211056', 'MUHAMMAD UMRAH', 'muhammad umrah', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199103182025212063', 'DESY RAMADHANI', 'desy ramadhani', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199009232025211050', 'RICKY JAYASEPTIADI', 'ricky jayaseptiadi', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199101112025211055', 'JOKO WIGIANTO', 'joko wigianto', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('198407012025212047', 'YANTI', 'yanti', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('198503112025212013', 'YOLANDA', 'yolanda', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK', 'ASN', 2027, 'V', '01 Mar 2025', 'available', ''),
    ('198509152025212004', 'ERNAWATI', 'ernawati', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK', 'ASN', 2027, 'V', '01 Mar 2025', 'available', ''),
    ('198012272025212007', 'NURHAYATI', 'nurhayati', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK', 'ASN', 2027, 'V', '01 Mar 2025', 'available', ''),
    ('197711262025212004', 'LILIK PRADIASTUTI', 'lilik pradiastuti', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK', 'ASN', 2027, 'V', '01 Mar 2025', 'available', ''),
    ('197008021993032005', 'SAPTIARTI UTAMI', 'saptiarti utami', 'Operasional & Penunjang Non-Medis', 'Operator Layanan Operasional', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/b', '01 Apr 2025', 'available', ''),
    ('198612102015011001', 'dr. ADITYA PRADHANA, Sp.JP', 'dr. aditya pradhana, sp.jp', 'Manajemen & Kesehatan Masyarakat', 'Penelaah Teknis Kebijakan', 'Seksi Pengembangan & Pengendalian Mutu', 'PNS', 'ASN', 2027, 'III/d', '30 Jan 2026', 'available', ''),
    ('198706212025212104', 'SYARIFAH FITRI ASIH LIVIA, S.E.', 'syarifah fitri asih livia, s.e.', 'Administrasi & Keuangan', 'Penata Layanan Operasional', 'Seksi Pemasaran & Humas', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('197908112025212004', 'FLORINA, S.Kom', 'florina, s.kom', 'Administrasi & Keuangan', 'Penata Layanan Operasional', 'Seksi Pemasaran & Humas', 'PPPK', 'ASN', 2027, 'IX', '01 Mar 2025', 'available', ''),
    ('198602272019031002', 'ESHA KUSWO PAMUNGKAS, A.Md.OT', 'esha kuswo pamungkas, a.md.ot', 'Penunjang Medis', 'Okupasi Terapis Terampil', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'II/d', '16 Mar 2026', 'available', ''),
    ('199312032020122007', 'TWINNA ADVENTORA, A.Md.O.T.', 'twinna adventora, a.md.o.t.', 'Penunjang Medis', 'Okupasi Terapis Terampil', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'II/d', '01 Sep 2025', 'available', ''),
    ('199405242019031006', 'RIDWAN SANJAYA, A.Md.TW', 'ridwan sanjaya, a.md.tw', 'Penunjang Medis', 'Terapis Wicara Terampil', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'II/d', '16 Mar 2026', 'available', ''),
    ('199707222020122010', 'ISMI DALILAH, A.Md. Kes.', 'ismi dalilah, a.md. kes.', 'Penunjang Medis', 'Terapis Wicara Terampil', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'II/d', '01 Sep 2025', 'available', ''),
    ('199004262025211107', 'URAY IRWAN, A.Md.KL', 'uray irwan, a.md.kl', 'Penunjang Medis', 'Tenaga Sanitasi Lingkungan Terampil', 'Seksi Pelayanan Penunjang Non-Medik', 'PPPK Paruh Waktu', 'ASN', 2027, '', '01 Okt 2025', 'available', ''),
    ('199912192025041003', 'ACHMAD FAUZI, S.Tr.T', 'achmad fauzi, s.tr.t', 'Penunjang Medis', 'Teknisi Elektromedis Pertama', 'Seksi Pelayanan Penunjang Non-Medik', 'PNS', 'ASN', 2027, 'III/a', '01 Apr 2026', 'available', ''),
    ('199802202025042002', 'FRANSISCA CERIANING PANGASTUTI, A.Md.A.B', 'fransisca cerianing pangastuti, a.md.a.b', 'Administrasi & Keuangan', 'Pranata Sumber Daya Manusia Aparatur Terampil', 'Subbag Umum & Aparatur', 'PNS', 'ASN', 2027, 'II/c', '01 Apr 2026', 'available', ''),
    ('198403222011011002', 'drg. PUTRA QADRI FATH, Sp.K.G', 'drg. putra qadri fath, sp.k.g', 'Medis', 'Dokter Gigi (CLTN)', 'Seksi Pelayanan Medik', 'PNS', 'ASN', 2027, 'III/d', '01 Sep 2026', 'available', ''),
    ('198703222025042001', 'dr. DITHA PRARITAMA SEBAYANG, Sp.N', 'dr. ditha praritama sebayang, sp.n', 'Administrasi & Keuangan', 'Pengolah Data dan Informasi (Tugas Belajar)', 'Bagian Umum', 'PNS', 'ASN', 2027, 'III/b', '19 Agu 2026', 'available', ''),
    ('THL-001', 'Linda Suri Yulianti, A.Md. Keb', 'linda suri yulianti, a.md. keb', 'Keperawatan & Kebidanan', 'Bidan', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-002', 'A. Juri, A.Md.Far', 'a. juri, a.md.far', 'Kefarmasian', 'Asisten Apoteker', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-003', 'Diah Rusmaidar', 'diah rusmaidar', 'Administrasi & Keuangan', 'Kasir Penerimaan', 'Subbag Keuangan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-004', 'Rahmaniyah, S.M', 'rahmaniyah, s.m', 'Administrasi & Keuangan', 'Kasir Penerimaan', 'Subbag Keuangan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-005', 'Roidhatul Qodariah, A.Md.Kom', 'roidhatul qodariah, a.md.kom', 'Administrasi & Keuangan', 'Kasir Penerimaan', 'Subbag Keuangan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-006', 'Feni Pratiwi Apfrianti, S.Sos', 'feni pratiwi apfrianti, s.sos', 'Penunjang Medis', 'Admin Laboratorium', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-007', 'Binsar Maraden Buwono Lubis', 'binsar maraden buwono lubis', 'Penunjang Medis', 'Petugas CSSD', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-008', 'Dharmansyah', 'dharmansyah', 'Operasional & Penunjang Non-Medis', 'Teknisi Pemeliharaan Sarana dan Prasarana', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-009', 'Harfian Vinandar', 'harfian vinandar', 'Operasional & Penunjang Non-Medis', 'Teknisi Pemeliharaan Sarana dan Prasarana', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-010', 'Yudi Rahmadani', 'yudi rahmadani', 'Operasional & Penunjang Non-Medis', 'Teknisi Pemeliharaan Sarana dan Prasarana', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-011', 'Deni Permana, A.Md. Kom', 'deni permana, a.md. kom', 'Kefarmasian', 'Pengadministrasi Gudang Farmasi', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-012', 'Muhammad Ridwan', 'muhammad ridwan', 'Operasional & Penunjang Non-Medis', 'Pengelola Limbah', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-013', 'Ridho Zikrullah', 'ridho zikrullah', 'Penunjang Medis', 'Petugas CSSD', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-014', 'Rizka Maulidia, A.Md. Keb', 'rizka maulidia, a.md. keb', 'Penunjang Medis', 'Assembling', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-015', 'Safariani, A.Md. Kep', 'safariani, a.md. kep', 'Penunjang Medis', 'Assembling', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-016', 'Winarni', 'winarni', 'Penunjang Medis', 'Petugas CSSD', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-017', 'Muhammad Sukron', 'muhammad sukron', 'Administrasi & Keuangan', 'Kasir Ranap dan Rajal', 'Subbag Keuangan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-018', 'Supiansyah', 'supiansyah', 'Operasional & Penunjang Non-Medis', 'Petugas Kamar Jenazah', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-019', 'Zainuddin, A.Md. Kep', 'zainuddin, a.md. kep', 'Keperawatan & Kebidanan', 'Perawat (OK)', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-020', 'Nadia Sofiah, A.Md. Kep', 'nadia sofiah, a.md. kep', 'Keperawatan & Kebidanan', 'Perawat (Isolasi)', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-021', 'Wahyu Putra, A.Md.Kep', 'wahyu putra, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat (Ranap Saraf)', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-022', 'Budi JV', 'budi jv', 'Operasional & Penunjang Non-Medis', 'Petugas Parkir', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-023', 'Jondri', 'jondri', 'Operasional & Penunjang Non-Medis', 'Petugas Kamar Jenazah', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-024', 'Wuri Amanda Putri, A.Md', 'wuri amanda putri, a.md', 'Administrasi & Keuangan', 'Pelaksana Pelayanan Medik', 'Seksi Pelayanan Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-025', 'Cahya Dwi Kurniawan, A.Md. Kep', 'cahya dwi kurniawan, a.md. kep', 'Keperawatan & Kebidanan', 'Perawat Isolasi', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-026', 'Syarifah Zella Havisa Hadad, S.Kep., Ners', 'syarifah zella havisa hadad, s.kep., ners', 'Keperawatan & Kebidanan', 'Perawat Lab', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-027', 'Apt. Melfa Dewita Ines, S.Farm', 'apt. melfa dewita ines, s.farm', 'Kefarmasian', 'Apoteker (Apotik Ranap)', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-028', 'Hasanah, A.Md.Kep', 'hasanah, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat Penyakit Dalam', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-029', 'Murdani, S.Tr.Kes', 'murdani, s.tr.kes', 'Keperawatan & Kebidanan', 'Penata Anestesi (Ruang OK)', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-030', 'Venty Indah Rahayu, S.Tr.Keb', 'venty indah rahayu, s.tr.keb', 'Keperawatan & Kebidanan', 'Bidan', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-031', 'Edwin Selvian, A.Md.Far', 'edwin selvian, a.md.far', 'Kefarmasian', 'Asisten Apoteker (Apotik Rajal)', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-032', 'Rahmawati, A.Md.Farm', 'rahmawati, a.md.farm', 'Kefarmasian', 'Asisten Apoteker (Apotik Rajal)', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-033', 'Citra Anastasia, S.Psi', 'citra anastasia, s.psi', 'Administrasi & Keuangan', 'Petugas Pengaduan dan Informasi', 'Seksi Pemasaran & Humas', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-034', 'Muhammad Nur Fathan Rasyad, A.Md', 'muhammad nur fathan rasyad, a.md', 'Administrasi & Keuangan', 'Pelaksana Keuangan', 'Subbag Keuangan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-035', 'Qahfi Hermawan, SKM', 'qahfi hermawan, skm', 'Administrasi & Keuangan', 'Pelaksana Pemasaran dan Humas', 'Seksi Pemasaran & Humas', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-036', 'Fery Prastio, S.Stat', 'fery prastio, s.stat', 'Administrasi & Keuangan', 'Pelaksana Pengembangan dan Pengendalian Mutu', 'Seksi Pengembangan & Pengendalian Mutu', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-037', 'I Made Pani', 'i made pani', 'Kefarmasian', 'Pengadministrasi Gudang Farmasi', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-038', 'Rezki Andini, A.Md.Keb', 'rezki andini, a.md.keb', 'Administrasi & Keuangan', 'Pelaksana Penunjang Medik', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-039', 'Muhamad Dhafi Yunan, S.Sn', 'muhamad dhafi yunan, s.sn', 'Administrasi & Keuangan', 'Pelaksana Dokumentasi dan Multimedia', 'Seksi Pemasaran & Humas', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-040', 'Safei', 'safei', 'Operasional & Penunjang Non-Medis', 'Petugas Parkir', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-041', 'Kuncoro Wicaksono, S.Psi', 'kuncoro wicaksono, s.psi', 'Kefarmasian', 'Pengadministrasi Gudang Farmasi', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-042', 'Tamara', 'tamara', 'Operasional & Penunjang Non-Medis', 'Petugas Parkir', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-043', 'Sahmad', 'sahmad', 'Operasional & Penunjang Non-Medis', 'Petugas Kamar Jenazah', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-044', 'dr. Theresia Cesa Puteri Wongkar', 'dr. theresia cesa puteri wongkar', 'Medis', 'Dokter Umum', 'Seksi Pelayanan Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-045', 'dr. Charina Geofhany Debora', 'dr. charina geofhany debora', 'Medis', 'Dokter Umum', 'Seksi Pelayanan Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-046', 'Iwan Ramadhan', 'iwan ramadhan', 'Operasional & Penunjang Non-Medis', 'Pengelola Limbah', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-047', 'Nabil Austin Al Ghiffary, S.Tr.Tem', 'nabil austin al ghiffary, s.tr.tem', 'Penunjang Medis', 'Teknisi Elektromedis', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-048', 'dr. Shella Suristia', 'dr. shella suristia', 'Medis', 'Dokter Umum', 'Seksi Pelayanan Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-049', 'dr. Tri Fitri Sari', 'dr. tri fitri sari', 'Medis', 'Dokter Umum', 'Seksi Pelayanan Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-050', 'dr. Syarifah Amirah Nabiellah Alqadrie', 'dr. syarifah amirah nabiellah alqadrie', 'Medis', 'Dokter Umum', 'Seksi Pelayanan Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-051', 'Ns. Dina Nurlailati Karamina, S.Kep', 'ns. dina nurlailati karamina, s.kep', 'Keperawatan & Kebidanan', 'Perawat (Ranap Bedah)', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-052', 'Endah Tri Andriyani, S.Kep., Ns', 'endah tri andriyani, s.kep., ns', 'Keperawatan & Kebidanan', 'Perawat (Perina)', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-053', 'Erdiani, S.Kep. Ners', 'erdiani, s.kep. ners', 'Keperawatan & Kebidanan', 'Perawat (Ranap Anak)', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-054', 'Ns. Priska Yolanda, S.Kep', 'ns. priska yolanda, s.kep', 'Keperawatan & Kebidanan', 'Perawat (Ranap Saraf)', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-055', 'Januardi, A.Md.Kep', 'januardi, a.md.kep', 'Keperawatan & Kebidanan', 'Perawat (Ranap Bedah)', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-056', 'Ns. Mada Wibowo, S.Kep', 'ns. mada wibowo, s.kep', 'Keperawatan & Kebidanan', 'Perawat (Ranap Saraf)', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-057', 'Merdiko, A.Md. Kep', 'merdiko, a.md. kep', 'Keperawatan & Kebidanan', 'Perawat (Laboratorium)', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-058', 'Puji Astuti, S.Tr.Kep', 'puji astuti, s.tr.kep', 'Keperawatan & Kebidanan', 'Perawat (Ranap Penyakit Dalam)', 'Seksi Pelayanan Keperawatan & Kebidanan', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-059', 'Dodo Wilovo, A.Md. Kes', 'dodo wilovo, a.md. kes', 'Penunjang Medis', 'Pranata Laboratorium', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-060', 'Erna Andira, S.Tr.Kes', 'erna andira, s.tr.kes', 'Penunjang Medis', 'Pranata Laboratorium', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-061', 'Ilham Gunawan, A.Md. Kes', 'ilham gunawan, a.md. kes', 'Penunjang Medis', 'Pranata Laboratorium', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-062', 'Nyoman Astawe, A.Md. Kes', 'nyoman astawe, a.md. kes', 'Penunjang Medis', 'Pranata Laboratorium', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-063', 'Muhammad Saputro', 'muhammad saputro', 'Operasional & Penunjang Non-Medis', 'Petugas Parkir', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-064', 'Muhammad Ridho Pratama', 'muhammad ridho pratama', 'Operasional & Penunjang Non-Medis', 'Pengelola Limbah', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-065', 'dr. Muhammad Fathur Arief Kurniawan', 'dr. muhammad fathur arief kurniawan', 'Medis', 'Dokter Umum', 'Seksi Pelayanan Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-066', 'dr. Andika Ponco Wibowo', 'dr. andika ponco wibowo', 'Medis', 'Dokter Umum', 'Seksi Pelayanan Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-067', 'Apt. Ike Fitria Ningrum, S.Farm', 'apt. ike fitria ningrum, s.farm', 'Kefarmasian', 'Apoteker (Apotek Rajal)', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-068', 'Annuar, A.Md. Far', 'annuar, a.md. far', 'Kefarmasian', 'Assisten Apoteker (Apotek Ranap)', 'Seksi Pelayanan Penunjang Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-069', 'Yoga Firmansyah', 'yoga firmansyah', 'Operasional & Penunjang Non-Medis', 'Petugas Parkir', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('THL-070', 'Muhammad Rizqhan Ghifari', 'muhammad rizqhan ghifari', 'Operasional & Penunjang Non-Medis', 'Petugas Parkir', 'Seksi Pelayanan Penunjang Non-Medik', 'THL', 'THL', 2027, '', '', 'available', ''),
    ('OUT-KEB-001', 'Jamilah', 'jamilah', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0011'),
    ('OUT-KEB-002', 'Syarifah Sumiarni', 'syarifah sumiarni', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6112••••••••0010'),
    ('OUT-KEB-003', 'Utin Febrianti Eliansari', 'utin febrianti eliansari', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0009'),
    ('OUT-KEB-004', 'Nur Ikhsan', 'nur ikhsan', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0006'),
    ('OUT-KEB-005', 'Rachmat Maulana Yusuf', 'rachmat maulana yusuf', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0004'),
    ('OUT-KEB-006', 'Firmansyah', 'firmansyah', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6112••••••••0012'),
    ('OUT-KEB-007', 'Kurniati', 'kurniati', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6112••••••••0002'),
    ('OUT-KEB-008', 'Fahmi', 'fahmi', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0008'),
    ('OUT-KEB-009', 'Nurasma', 'nurasma', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0023'),
    ('OUT-KEB-010', 'Dian Kusuma Wardani', 'dian kusuma wardani', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0014'),
    ('OUT-KEB-011', 'Deska Setiawan', 'deska setiawan', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0007'),
    ('OUT-KEB-012', 'Ari Mandala Putra', 'ari mandala putra', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0011'),
    ('OUT-KEB-013', 'Aftiana Febrianti', 'aftiana febrianti', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0003'),
    ('OUT-KEB-014', 'Fauziah', 'fauziah', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0019'),
    ('OUT-KEB-015', 'Siti Damayanti Wahyuni', 'siti damayanti wahyuni', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0014'),
    ('OUT-KEB-016', 'Nurul Wahyuni', 'nurul wahyuni', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0005'),
    ('OUT-KEB-017', 'Janih', 'janih', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6112••••••••0004'),
    ('OUT-KEB-018', 'Agustinah', 'agustinah', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0002'),
    ('OUT-KEB-019', 'Lina Fitriani', 'lina fitriani', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6112••••••••0006'),
    ('OUT-KEB-020', 'Aris Munandar', 'aris munandar', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6112••••••••0008'),
    ('OUT-KEB-021', 'Dewi Kartika', 'dewi kartika', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0002'),
    ('OUT-KEB-022', 'Aminudin', 'aminudin', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0005'),
    ('OUT-KEB-023', 'Herman', 'herman', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0006'),
    ('OUT-KEB-024', 'Nurbani', 'nurbani', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0014'),
    ('OUT-KEB-025', 'Marlina', 'marlina', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0003'),
    ('OUT-KEB-026', 'Nurbani', 'nurbani', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6102••••••••0001'),
    ('OUT-KEB-027', 'Indah Sari', 'indah sari', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0007'),
    ('OUT-KEB-028', 'Iren Anggraini', 'iren anggraini', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6112••••••••0004'),
    ('OUT-KEB-029', 'Sri Wahyuni', 'sri wahyuni', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0010'),
    ('OUT-KEB-030', 'Syahrul', 'syahrul', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6112••••••••0005'),
    ('OUT-KEB-031', 'Febriyadi Maulana', 'febriyadi maulana', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6112••••••••0010'),
    ('OUT-KEB-032', 'Yeni Yuniarti', 'yeni yuniarti', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0002'),
    ('OUT-KEB-033', 'Riski Wanda', 'riski wanda', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6112••••••••0005'),
    ('OUT-KEB-034', 'Nuraini', 'nuraini', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6112••••••••0003'),
    ('OUT-KEB-035', 'SYF.Weny Maulinda', 'syf.weny maulinda', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6112••••••••0005'),
    ('OUT-KEB-036', 'Siti Maulidia', 'siti maulidia', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6112••••••••0001'),
    ('OUT-KEB-037', 'Yanti Maryati', 'yanti maryati', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0018'),
    ('OUT-KEB-038', 'Andi Ismail Abdul Haya', 'andi ismail abdul haya', 'Operasional & Penunjang Non-Medis', 'Tenaga Kebersihan', 'Instalasi Kebersihan & Sanitasi', 'Outsourcing', 'TENAGA KEBERSIHAN', 2027, '', '', 'available', 'NIK: 6171••••••••0009'),
    ('OUT-POS-001', 'Kartini', 'kartini', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6171••••••••0008'),
    ('OUT-POS-002', 'Sumiati', 'sumiati', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6171••••••••0009'),
    ('OUT-POS-003', 'Kholifah', 'kholifah', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6171••••••••0007'),
    ('OUT-POS-004', 'Ridha Miftahul Jannah', 'ridha miftahul jannah', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6171••••••••0003'),
    ('OUT-POS-005', 'Rusiana Rahayu', 'rusiana rahayu', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6171••••••••0002'),
    ('OUT-POS-006', 'Ummi Anzelmi', 'ummi anzelmi', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6171••••••••0002'),
    ('OUT-POS-007', 'Saedah', 'saedah', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6171••••••••0006'),
    ('OUT-POS-008', 'Nurul Indah Ramadhani', 'nurul indah ramadhani', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6171••••••••0008'),
    ('OUT-POS-009', 'Marlinda', 'marlinda', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6112••••••••0002'),
    ('OUT-POS-010', 'Azizah Jamaluddin', 'azizah jamaluddin', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6112••••••••0005'),
    ('OUT-POS-011', 'Imelda Yanti Chaniago', 'imelda yanti chaniago', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6171••••••••0003'),
    ('OUT-POS-012', 'Linda', 'linda', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6171••••••••0007'),
    ('OUT-POS-013', 'Novi Safarini', 'novi safarini', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6171••••••••0003'),
    ('OUT-POS-014', 'Henisa', 'henisa', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6171••••••••0002'),
    ('OUT-POS-015', 'Mariam', 'mariam', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6171••••••••0009'),
    ('OUT-POS-016', 'Sahara', 'sahara', 'Operasional & Penunjang Non-Medis', 'Tenaga Penolong Orang Sakit (POS)', 'Pelayanan Pasien (POS)', 'Outsourcing', 'POS', 2027, '', '', 'available', 'NIK: 6171••••••••0004'),
    ('OUT-SUP-001', 'Wahyu Dwi Santoso', 'wahyu dwi santoso', 'Operasional & Penunjang Non-Medis', 'Pengemudi / Supir', 'Transportasi & Ambulans', 'Outsourcing', 'SUPIR', 2027, '', '', 'available', 'NIK: 6171••••••••0008'),
    ('OUT-SUP-002', 'Syamsul Bahri', 'syamsul bahri', 'Operasional & Penunjang Non-Medis', 'Pengemudi / Supir', 'Transportasi & Ambulans', 'Outsourcing', 'SUPIR', 2027, '', '', 'available', 'NIK: 6171••••••••0001'),
    ('OUT-SUP-003', 'M.Riadi', 'm.riadi', 'Operasional & Penunjang Non-Medis', 'Pengemudi / Supir', 'Transportasi & Ambulans', 'Outsourcing', 'SUPIR', 2027, '', '', 'available', 'NIK: 6171••••••••0004'),
    ('OUT-SUP-004', 'Maslan', 'maslan', 'Operasional & Penunjang Non-Medis', 'Pengemudi / Supir', 'Transportasi & Ambulans', 'Outsourcing', 'SUPIR', 2027, '', '', 'available', 'NIK: 6171••••••••0007'),
    ('OUT-SUP-005', 'Muhammad Nur', 'muhammad nur', 'Operasional & Penunjang Non-Medis', 'Pengemudi / Supir', 'Transportasi & Ambulans', 'Outsourcing', 'SUPIR', 2027, '', '', 'available', 'NIK: 6112••••••••0010'),
    ('OUT-LND-001', 'Rina Komala Ningsih', 'rina komala ningsih', 'Operasional & Penunjang Non-Medis', 'Tenaga Laundry', 'Instalasi Laundry & Linen', 'Outsourcing', 'LAUNDRY', 2027, '', '', 'available', 'NIK: 6171••••••••0018'),
    ('OUT-LND-002', 'Lina Rosanti', 'lina rosanti', 'Operasional & Penunjang Non-Medis', 'Tenaga Laundry', 'Instalasi Laundry & Linen', 'Outsourcing', 'LAUNDRY', 2027, '', '', 'available', 'NIK: 6171••••••••0005'),
    ('OUT-LND-003', 'Ike Wulandari', 'ike wulandari', 'Operasional & Penunjang Non-Medis', 'Tenaga Laundry', 'Instalasi Laundry & Linen', 'Outsourcing', 'LAUNDRY', 2027, '', '', 'available', 'NIK: 6112••••••••0005'),
    ('OUT-LND-004', 'Ida', 'ida', 'Operasional & Penunjang Non-Medis', 'Tenaga Laundry', 'Instalasi Laundry & Linen', 'Outsourcing', 'LAUNDRY', 2027, '', '', 'available', 'NIK: 6171••••••••0012'),
    ('OUT-LND-005', 'Agustina Merdeka Wati', 'agustina merdeka wati', 'Operasional & Penunjang Non-Medis', 'Tenaga Laundry', 'Instalasi Laundry & Linen', 'Outsourcing', 'LAUNDRY', 2027, '', '', 'available', 'NIK: 6171••••••••0002'),
    ('OUT-PRM-001', 'Sittiatul Imanah', 'sittiatul imanah', 'Operasional & Penunjang Non-Medis', 'Pramusaji', 'Instalasi Gizi', 'Outsourcing', 'PRAMUSAJI', 2027, '', '', 'available', 'NIK: 3528••••••••0001'),
    ('OUT-PRM-002', 'Isrianti Haditsa', 'isrianti haditsa', 'Operasional & Penunjang Non-Medis', 'Pramusaji', 'Instalasi Gizi', 'Outsourcing', 'PRAMUSAJI', 2027, '', '', 'available', 'NIK: 6171••••••••0003'),
    ('OUT-PRM-003', 'Muhammad Suhartanto', 'muhammad suhartanto', 'Operasional & Penunjang Non-Medis', 'Pramusaji', 'Instalasi Gizi', 'Outsourcing', 'PRAMUSAJI', 2027, '', '', 'available', 'NIK: 6171••••••••0007'),
    ('OUT-PRM-004', 'Akbar Ridho Dwiputra', 'akbar ridho dwiputra', 'Operasional & Penunjang Non-Medis', 'Pramusaji', 'Instalasi Gizi', 'Outsourcing', 'PRAMUSAJI', 2027, '', '', 'available', 'NIK: 6171••••••••0004'),
    ('OUT-PRM-005', 'Maryuliana', 'maryuliana', 'Operasional & Penunjang Non-Medis', 'Pramusaji', 'Instalasi Gizi', 'Outsourcing', 'PRAMUSAJI', 2027, '', '', 'available', 'NIK: 6171••••••••0011'),
    ('OUT-PRM-006', 'Rony', 'rony', 'Operasional & Penunjang Non-Medis', 'Pramusaji', 'Instalasi Gizi', 'Outsourcing', 'PRAMUSAJI', 2027, '', '', 'available', 'NIK: 6101••••••••0001'),
    ('OUT-PRM-007', 'Ircha Duhita', 'ircha duhita', 'Operasional & Penunjang Non-Medis', 'Pramusaji', 'Instalasi Gizi', 'Outsourcing', 'PRAMUSAJI', 2027, '', '', 'available', 'NIK: 6171••••••••0013'),
    ('OUT-PRM-008', 'Abdul Hafizhuddin', 'abdul hafizhuddin', 'Operasional & Penunjang Non-Medis', 'Pramusaji', 'Instalasi Gizi', 'Outsourcing', 'PRAMUSAJI', 2027, '', '', 'available', 'NIK: 6112••••••••0005'),
    ('OUT-PRM-009', 'Ratu Dya Ulhaq', 'ratu dya ulhaq', 'Operasional & Penunjang Non-Medis', 'Pramusaji', 'Instalasi Gizi', 'Outsourcing', 'PRAMUSAJI', 2027, '', '', 'available', 'NIK: 6101••••••••0004'),
    ('OUT-PRM-010', 'Neni Trinovianti', 'neni trinovianti', 'Operasional & Penunjang Non-Medis', 'Pramusaji', 'Instalasi Gizi', 'Outsourcing', 'PRAMUSAJI', 2027, '', '', 'available', 'NIK: 6102••••••••0001'),
    ('OUT-PRM-011', 'Muhamad', 'muhamad', 'Operasional & Penunjang Non-Medis', 'Pramusaji', 'Instalasi Gizi', 'Outsourcing', 'PRAMUSAJI', 2027, '', '', 'available', 'NIK: 6112••••••••0005'),
    ('OUT-JRM-001', 'Rini Salmiah', 'rini salmiah', 'Operasional & Penunjang Non-Medis', 'Juru Masak', 'Instalasi Gizi', 'Outsourcing', 'JURU MASAK', 2027, '', '', 'available', 'NIK: 6171••••••••0001'),
    ('OUT-JRM-002', 'Selviana', 'selviana', 'Operasional & Penunjang Non-Medis', 'Juru Masak', 'Instalasi Gizi', 'Outsourcing', 'JURU MASAK', 2027, '', '', 'available', 'NIK: 6171••••••••0003'),
    ('OUT-JRM-003', 'Selviya Savitri', 'selviya savitri', 'Operasional & Penunjang Non-Medis', 'Juru Masak', 'Instalasi Gizi', 'Outsourcing', 'JURU MASAK', 2027, '', '', 'available', 'NIK: 6171••••••••0001'),
    ('OUT-SAC-001', 'Syarul Ramadhan', 'syarul ramadhan', 'Operasional & Penunjang Non-Medis', 'Teknisi Sarpras AC', 'Instalasi Pemeliharaan Sarana (AC)', 'Outsourcing', 'SARPRAS AC', 2027, '', '', 'available', 'NIK: 6112••••••••0005'),
    ('OUT-SAC-002', 'Muhammad Ramadani', 'muhammad ramadani', 'Operasional & Penunjang Non-Medis', 'Teknisi Sarpras AC', 'Instalasi Pemeliharaan Sarana (AC)', 'Outsourcing', 'SARPRAS AC', 2027, '', '', 'available', 'NIK: 6112••••••••0003'),
    ('OUT-SAC-003', 'Fikar Agung Syah Putra', 'fikar agung syah putra', 'Operasional & Penunjang Non-Medis', 'Teknisi Sarpras AC', 'Instalasi Pemeliharaan Sarana (AC)', 'Outsourcing', 'SARPRAS AC', 2027, '', '', 'available', 'NIK: 6112••••••••0005'),
    ('OUT-SAC-004', 'Nur Huda', 'nur huda', 'Operasional & Penunjang Non-Medis', 'Teknisi Sarpras AC', 'Instalasi Pemeliharaan Sarana (AC)', 'Outsourcing', 'SARPRAS AC', 2027, '', '', 'available', 'NIK: 6171••••••••0018'),
    ('OUT-SAC-005', 'Herman Sutriadi', 'herman sutriadi', 'Operasional & Penunjang Non-Medis', 'Teknisi Sarpras AC', 'Instalasi Pemeliharaan Sarana (AC)', 'Outsourcing', 'SARPRAS AC', 2027, '', '', 'available', 'NIK: 6171••••••••0002'),
    ('OUT-SAC-006', 'Rio Adrian', 'rio adrian', 'Operasional & Penunjang Non-Medis', 'Teknisi Sarpras AC', 'Instalasi Pemeliharaan Sarana (AC)', 'Outsourcing', 'SARPRAS AC', 2027, '', '', 'available', 'NIK: 6112••••••••0005'),
    ('OUT-SAC-007', 'Muhammad Yani', 'muhammad yani', 'Operasional & Penunjang Non-Medis', 'Teknisi Sarpras AC', 'Instalasi Pemeliharaan Sarana (AC)', 'Outsourcing', 'SARPRAS AC', 2027, '', '', 'available', 'NIK: 6171••••••••0017'),
    ('OUT-SEC-001', 'M.Ilyas', 'm.ilyas', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6171••••••••0011'),
    ('OUT-SEC-002', 'Afriyadi', 'afriyadi', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6171••••••••0004'),
    ('OUT-SEC-003', 'Rusmiyadi Rizky', 'rusmiyadi rizky', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6112••••••••0002'),
    ('OUT-SEC-004', 'Pardiansyah', 'pardiansyah', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6171••••••••0007'),
    ('OUT-SEC-005', 'Juniardy', 'juniardy', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6171••••••••0002'),
    ('OUT-SEC-006', 'Rio Hendrawan', 'rio hendrawan', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6171••••••••0012'),
    ('OUT-SEC-007', 'Alamsyah Dwi Putra', 'alamsyah dwi putra', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6112••••••••0004'),
    ('OUT-SEC-008', 'Faturahman', 'faturahman', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6108••••••••0002'),
    ('OUT-SEC-009', 'Zulaji', 'zulaji', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6171••••••••0003'),
    ('OUT-SEC-010', 'Hendra', 'hendra', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6112••••••••0002'),
    ('OUT-SEC-011', 'Dimas', 'dimas', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6171••••••••0011'),
    ('OUT-SEC-012', 'Matheus Herkulanus Indrayadi', 'matheus herkulanus indrayadi', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6103••••••••0001'),
    ('OUT-SEC-013', 'M.Ardiansyah', 'm.ardiansyah', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6171••••••••0002'),
    ('OUT-SEC-014', 'Helmy Mardiansyah', 'helmy mardiansyah', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6171••••••••0008'),
    ('OUT-SEC-015', 'Muhammad Murdani', 'muhammad murdani', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6171••••••••0007'),
    ('OUT-SEC-016', 'Hairul Fikri', 'hairul fikri', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6112••••••••0006'),
    ('OUT-SEC-017', 'Rhinaldie Ashari', 'rhinaldie ashari', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6171••••••••0002'),
    ('OUT-SEC-018', 'Fidia Rama Dhani', 'fidia rama dhani', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6112••••••••0007'),
    ('OUT-SEC-019', 'Septian Dwi Fajrianto', 'septian dwi fajrianto', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6171••••••••0010'),
    ('OUT-SEC-020', 'Teguh Afriansyah', 'teguh afriansyah', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6171••••••••0002'),
    ('OUT-SEC-021', 'Muhammad Firdaus', 'muhammad firdaus', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6171••••••••0004'),
    ('OUT-SEC-022', 'Sy.Alfiansyah', 'sy.alfiansyah', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6112••••••••0010'),
    ('OUT-SEC-023', 'Bujang', 'bujang', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6108••••••••0005'),
    ('OUT-SEC-024', 'Aligatra Algatar', 'aligatra algatar', 'Operasional & Penunjang Non-Medis', 'Tenaga Keamanan (Security)', 'Keamanan & Ketertiban (Security)', 'Outsourcing', 'SECURITY', 2027, '', '', 'available', 'NIK: 6172••••••••0004'),
    ('DTM-001', 'dr. Eko R. Suhardiman, M.Si, Med, Sp.B.(K) -Onk', 'dr. eko r. suhardiman, m.si, med, sp.b.(k) -onk', 'Medis', 'Spesialis Bedah Sub Spesialis Onkologi', 'Pelayanan Medik Spesialis (Dokter Tamu)', 'Dokter Tamu', 'dr tamu', 2027, '', '', 'available', ''),
    ('DTM-002', 'dr. Nurul Fathiya, Sp.Rad', 'dr. nurul fathiya, sp.rad', 'Medis', 'Spesialis Radiologi', 'Pelayanan Medik Spesialis (Dokter Tamu)', 'Dokter Tamu', 'dr tamu', 2027, '', '', 'available', ''),
    ('DTM-003', 'dr. Anton Suwito, Sp.OG', 'dr. anton suwito, sp.og', 'Medis', 'Spesialis Obstetri dan Ginekologi', 'Pelayanan Medik Spesialis (Dokter Tamu)', 'Dokter Tamu', 'dr tamu', 2027, '', '', 'available', ''),
    ('DTM-004', 'dr. Lilie Fransiska, Sp.B', 'dr. lilie fransiska, sp.b', 'Medis', 'Spesialis Bedah', 'Pelayanan Medik Spesialis (Dokter Tamu)', 'Dokter Tamu', 'dr tamu', 2027, '', '', 'available', ''),
    ('DTM-005', 'dr. Christina Chandra, Sp.JP', 'dr. christina chandra, sp.jp', 'Medis', 'Spesialis Jantung dan Pembuluh Darah', 'Pelayanan Medik Spesialis (Dokter Tamu)', 'Dokter Tamu', 'dr tamu', 2027, '', '', 'available', ''),
    ('DTM-006', 'dr. Agus Suwandi Gandra, Sp.KFR', 'dr. agus suwandi gandra, sp.kfr', 'Medis', 'Spesialis Ilmu Kedokteran Fisik dan Rehabilitasi', 'Pelayanan Medik Spesialis (Dokter Tamu)', 'Dokter Tamu', 'dr tamu', 2027, '', '', 'available', '');

INSERT INTO aureka_quality.staff_directory (
    employee_code, display_name, normalized_name, profession_group, position_title,
    source_unit, staff_group, source_sheet, source_year, golongan_pangkat, tmt_jabatan,
    directory_status, review_note
)
SELECT
    employee_code, display_name, normalized_name, profession_group, position_title,
    source_unit, staff_group, source_sheet, source_year, golongan_pangkat, tmt_jabatan,
    directory_status, review_note
FROM _seed_staff_2027
ON CONFLICT (employee_code) DO UPDATE SET
    display_name = EXCLUDED.display_name,
    normalized_name = EXCLUDED.normalized_name,
    profession_group = EXCLUDED.profession_group,
    position_title = EXCLUDED.position_title,
    source_unit = EXCLUDED.source_unit,
    staff_group = EXCLUDED.staff_group,
    source_sheet = EXCLUDED.source_sheet,
    source_year = EXCLUDED.source_year,
    golongan_pangkat = EXCLUDED.golongan_pangkat,
    tmt_jabatan = EXCLUDED.tmt_jabatan,
    directory_status = 'available',
    review_note = EXCLUDED.review_note,
    updated_at = now();

-- Safely remove unreferenced obsolete rows; archive FK-referenced legacy rows as 'inactive'
DO $$
DECLARE
    v_rec record;
BEGIN
    FOR v_rec IN
        SELECT s.id
          FROM aureka_quality.staff_directory s
         WHERE NOT EXISTS (
             SELECT 1 FROM _seed_staff_2027 t WHERE t.employee_code = s.employee_code
         )
    LOOP
        BEGIN
            DELETE FROM aureka_quality.staff_directory WHERE id = v_rec.id;
        EXCEPTION WHEN foreign_key_violation THEN
            UPDATE aureka_quality.staff_directory
               SET directory_status = 'inactive', updated_at = now()
             WHERE id = v_rec.id;
        END;
    END LOOP;
END
$$;

COMMIT;
