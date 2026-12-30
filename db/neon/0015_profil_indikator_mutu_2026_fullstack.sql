-- ============================================================================
-- AUREKA RSUD SSMA - Migration 0015: Profil Indikator Mutu 2026 Fullstack
-- 1. Menambahkan seluruh 25 komponen tabel Profil Indikator Mutu ke
--    aureka_quality.indicator_profiles secara idempoten.
-- 2. Memperkaya rpc_gov_profiles dengan seluruh 25 komponen + metrik live
--    Laporan Indikator Mutu yang dikerjakan PIC per indikator.
-- 3. Menambahkan rpc_gov_profile_save untuk tombol "+ Profil Indikator Mutu"
--    (tambah & edit profil lengkap 25 komponen yang langsung tersinkron ke
--    Logbook & Capaian Indikator PIC).
-- 4. Memperkaya quality_catalog agar PIC dapat melihat Profil Indikator Mutu
--    lengkap (25 komponen) langsung di workspace Logbook & Capaian.
-- ============================================================================
BEGIN;

-- 1. Extend aureka_quality.indicator_profiles with all 25 profile table components
ALTER TABLE aureka_quality.indicator_profiles
    ADD COLUMN IF NOT EXISTS nomor_dokumen text,
    ADD COLUMN IF NOT EXISTS dasar_pemikiran text,
    ADD COLUMN IF NOT EXISTS dimensi_mutu text,
    ADD COLUMN IF NOT EXISTS tujuan text,
    ADD COLUMN IF NOT EXISTS definisi_operasional text,
    ADD COLUMN IF NOT EXISTS kriteria_inklusi text,
    ADD COLUMN IF NOT EXISTS kriteria_eksklusi text,
    ADD COLUMN IF NOT EXISTS dropdown_kode_alasan text,
    ADD COLUMN IF NOT EXISTS formula text,
    ADD COLUMN IF NOT EXISTS metode_pengumpulan_data text,
    ADD COLUMN IF NOT EXISTS sumber_data text,
    ADD COLUMN IF NOT EXISTS instrumen_pengambilan_data text,
    ADD COLUMN IF NOT EXISTS besar_populasi_sampel text,
    ADD COLUMN IF NOT EXISTS cara_pengambilan_sampel text,
    ADD COLUMN IF NOT EXISTS periode_pengumpulan_data text,
    ADD COLUMN IF NOT EXISTS penyajian_data text,
    ADD COLUMN IF NOT EXISTS periode_analisis_pelaporan text,
    ADD COLUMN IF NOT EXISTS penanggung_jawab text;

-- 2. Helper: parse structured options_json from free-text Dropdown (Kode Alasan)
CREATE OR REPLACE FUNCTION aureka_worksheets._parse_dropdown_options(
    p_dropdown_text text,
    p_arah_target text DEFAULT 'higher_is_better'
) RETURNS jsonb
LANGUAGE plpgsql
IMMUTABLE
SET search_path = pg_catalog
AS $fn$
DECLARE
    v_line text;
    v_trim text;
    v_code integer := 1;
    v_items jsonb := '[]'::jsonb;
    v_is_lower boolean := lower(coalesce(p_arah_target, '')) = 'lower_is_better';
    v_num boolean;
    v_den boolean;
    v_label text;
BEGIN
    IF p_dropdown_text IS NULL OR btrim(p_dropdown_text) = '' THEN
        RETURN jsonb_build_array(
            jsonb_build_object('code', 1, 'label', 'Sesuai / Patuh / Tepat Waktu (Code 1)', 'numerator', NOT v_is_lower, 'denominator', true, 'eligible', true),
            jsonb_build_object('code', 2, 'label', 'Justified Exception / Pengecualian (Code 2)', 'numerator', false, 'denominator', false, 'eligible', false),
            jsonb_build_object('code', 3, 'label', 'Tidak Sesuai / Keterlambatan / Kelalaian (Code 3)', 'numerator', v_is_lower, 'denominator', true, 'eligible', true)
        );
    END IF;

    FOR v_line IN SELECT unnest(regexp_split_to_array(p_dropdown_text, E'\\r?\\n'))
    LOOP
        v_trim := btrim(v_line);
        IF v_trim = '' THEN CONTINUE; END IF;

        IF v_trim ~* '^CODE\s*1\b' THEN
            v_code := 1;
            CONTINUE;
        ELSIF v_trim ~* '^CODE\s*2\b' THEN
            v_code := 2;
            CONTINUE;
        ELSIF v_trim ~* '^CODE\s*3\b' THEN
            v_code := 3;
            CONTINUE;
        ELSIF v_trim ~* '^(NON-DENOMINATOR|DI LUAR POPULASI|CODE\s*0\b)' THEN
            v_code := 0;
            CONTINUE;
        END IF;

        v_label := btrim(regexp_replace(v_trim, '^[\-\*\•\–\—\s]+', ''));
        IF v_label = '' THEN CONTINUE; END IF;

        IF v_code = 1 THEN
            v_num := NOT v_is_lower;
            v_den := true;
            IF v_label !~* '\(Code\s*1\)' THEN v_label := v_label || ' (Code 1)'; END IF;
        ELSIF v_code = 2 THEN
            v_num := false;
            v_den := false;
            IF v_label !~* '\(Code\s*2\)' THEN v_label := v_label || ' (Code 2)'; END IF;
        ELSIF v_code = 3 THEN
            v_num := v_is_lower;
            v_den := true;
            IF v_label !~* '\(Code\s*3\)' THEN v_label := v_label || ' (Code 3)'; END IF;
        ELSE
            v_num := false;
            v_den := false;
        END IF;

        v_items := v_items || jsonb_build_array(
            jsonb_build_object(
                'code', v_code,
                'label', v_label,
                'numerator', v_num,
                'denominator', v_den,
                'eligible', v_den
            )
        );
    END LOOP;

    IF jsonb_array_length(v_items) = 0 THEN
        RETURN jsonb_build_array(
            jsonb_build_object('code', 1, 'label', 'Sesuai / Patuh / Tepat Waktu (Code 1)', 'numerator', NOT v_is_lower, 'denominator', true, 'eligible', true),
            jsonb_build_object('code', 2, 'label', 'Justified Exception / Pengecualian (Code 2)', 'numerator', false, 'denominator', false, 'eligible', false),
            jsonb_build_object('code', 3, 'label', 'Tidak Sesuai / Keterlambatan / Kelalaian (Code 3)', 'numerator', v_is_lower, 'denominator', true, 'eligible', true)
        );
    END IF;

    RETURN v_items;
END
$fn$;

-- 3. Upgrade rpc_gov_profiles to return all 25 components + live PIC reporting stats
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_gov_profiles(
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
    v_tab text := lower(coalesce(NULLIF(btrim(p_payload->>'tab'), ''), 'rs'));
    v_year integer := CASE WHEN (p_payload->>'profile_year') ~ '^\d{4}$' THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_data jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF v_tab IN ('rs', 'profil-rs') THEN
        SELECT jsonb_build_object(
            'hospital_name', 'RSUD Sultan Syarif Mohamad Alkadrie Kota Pontianak',
            'hospital_class', 'Rumah Sakit Umum Daerah Kelas C · Akreditasi Paripurna',
            'total_units', (SELECT count(*) FROM public.master_rooms WHERE is_active),
            'total_staff', (SELECT count(*) FROM aureka_quality.staff_directory WHERE directory_status <> 'inactive'),
            'total_indicators', (SELECT count(*) FROM aureka_quality.indicator_profiles WHERE profile_year = v_year AND is_active),
            'units', coalesce((
                SELECT jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name) ORDER BY sort_order, id)
                  FROM public.master_rooms WHERE is_active
            ), '[]'::jsonb)
        ) INTO v_data;
    ELSIF v_tab IN ('mutu', 'profil-mutu') THEN
        WITH pic_stats AS (
            SELECT
                r.indicator_id,
                count(*) AS total_responses,
                count(*) FILTER (
                    WHERE (
                        lower(coalesce(p.arah_target, 'higher_is_better')) = 'lower_is_better'
                        AND r.response_code = 3
                    ) OR (
                        lower(coalesce(p.arah_target, 'higher_is_better')) <> 'lower_is_better'
                        AND r.response_code = 1
                    )
                ) AS numerator_cnt,
                count(*) FILTER (WHERE r.response_code IN (1, 3)) AS denominator_cnt,
                count(DISTINCT to_char(q.record_date, 'YYYY-MM')) FILTER (WHERE q.record_date IS NOT NULL) AS months_reported,
                max(q.record_date) AS latest_record_date
            FROM aureka_quality.quality_record_responses r
            JOIN aureka_quality.quality_records q ON q.id = r.record_id
            JOIN aureka_quality.indicator_profiles p ON p.id = r.indicator_id
            WHERE q.profile_year = v_year
              AND q.archived_at IS NULL
              AND q.status IN ('ready', 'validated', 'imported', 'submitted')
            GROUP BY r.indicator_id
        ),
        enriched AS (
            SELECT
                p.id,
                p.profile_year,
                p.code,
                coalesce(p.nomor_dokumen, 'Indikator ' || p.code) AS nomor_dokumen,
                p.room_id,
                coalesce(m.name, p.unit_name) AS room_name,
                p.unit_name,
                p.title,
                aureka_quality.fn_indicator_bucket(p.indicator_type, p.category) AS bucket,
                aureka_quality.fn_indicator_domain(p.indicator_type, p.category, p.title) AS domain,
                coalesce(p.dasar_pemikiran, '') AS dasar_pemikiran,
                coalesce(p.dimensi_mutu, '') AS dimensi_mutu,
                coalesce(p.tujuan, '') AS tujuan,
                coalesce(p.definisi_operasional, '') AS definisi_operasional,
                coalesce(p.indicator_type, '') AS indicator_type,
                coalesce(p.category, '') AS category,
                coalesce(p.unit_of_measure, p.satuan, '%') AS unit_of_measure,
                coalesce(p.numerator_definition, '') AS numerator_definition,
                coalesce(p.denominator_definition, '') AS denominator_definition,
                coalesce(p.target_text, '') AS target_text,
                coalesce(p.target_operator, '>=') AS target_operator,
                p.target_value,
                coalesce(p.arah_target, 'higher_is_better') AS arah_target,
                coalesce(p.kriteria_inklusi, '') AS kriteria_inklusi,
                coalesce(p.kriteria_eksklusi, '') AS kriteria_eksklusi,
                coalesce(p.dropdown_kode_alasan, '') AS dropdown_kode_alasan,
                coalesce(p.options_json, '[]'::jsonb) AS options_json,
                coalesce(p.formula, '') AS formula,
                coalesce(p.metode_pengumpulan_data, '') AS metode_pengumpulan_data,
                coalesce(p.sumber_data, '') AS sumber_data,
                coalesce(p.instrumen_pengambilan_data, '') AS instrumen_pengambilan_data,
                coalesce(p.besar_populasi_sampel, '') AS besar_populasi_sampel,
                coalesce(p.cara_pengambilan_sampel, '') AS cara_pengambilan_sampel,
                coalesce(p.periode_pengumpulan_data, '') AS periode_pengumpulan_data,
                coalesce(p.penyajian_data, '') AS penyajian_data,
                coalesce(p.periode_analisis_pelaporan, '') AS periode_analisis_pelaporan,
                coalesce(p.penanggung_jawab, '') AS penanggung_jawab,
                p.measurement_grain,
                p.version,
                p.status,
                coalesce(ps.total_responses, 0) AS pic_total_records,
                coalesce(ps.numerator_cnt, 0) AS pic_numerator,
                coalesce(ps.denominator_cnt, 0) AS pic_denominator,
                CASE
                    WHEN coalesce(ps.denominator_cnt, 0) > 0
                    THEN round((ps.numerator_cnt::numeric / ps.denominator_cnt::numeric) * 100.0, 2)
                    ELSE NULL
                END AS pic_rate,
                coalesce(ps.months_reported, 0) AS pic_months_reported,
                ps.latest_record_date AS pic_latest_date
            FROM aureka_quality.indicator_profiles p
            LEFT JOIN public.master_rooms m ON m.id = p.room_id
            LEFT JOIN pic_stats ps ON ps.indicator_id = p.id
            WHERE p.profile_year = v_year
              AND p.is_active
              AND p.status = 'published'
        )
        SELECT jsonb_build_object(
            'profile_year', v_year,
            'total_profiles', (SELECT count(*) FROM enriched),
            'linked_with_pic_count', (SELECT count(*) FROM enriched WHERE pic_total_records > 0),
            'total_pic_observations', coalesce((SELECT sum(pic_total_records) FROM enriched), 0),
            'total_units', (SELECT count(DISTINCT room_id) FROM enriched),
            'can_manage', (ctx.role_code IN ('ADMIN', 'SUPER_ADMIN', 'PMKP', 'MANAGEMENT', 'KABID', 'DIREKTUR')),
            'units', coalesce((
                SELECT jsonb_agg(jsonb_build_object('id', id, 'code', code, 'name', name) ORDER BY sort_order, id)
                  FROM public.master_rooms WHERE is_active
            ), '[]'::jsonb),
            'rows', coalesce((
                SELECT jsonb_agg(
                    jsonb_build_object(
                        'id', e.id,
                        'profile_year', e.profile_year,
                        'code', e.code,
                        'nomor_dokumen', e.nomor_dokumen,
                        'room_id', e.room_id,
                        'room_name', e.room_name,
                        'unit_name', e.unit_name,
                        'title', e.title,
                        'bucket', e.bucket,
                        'domain', e.domain,
                        'dasar_pemikiran', e.dasar_pemikiran,
                        'dimensi_mutu', e.dimensi_mutu,
                        'tujuan', e.tujuan,
                        'definisi_operasional', e.definisi_operasional,
                        'indicator_type', e.indicator_type,
                        'category', e.category,
                        'unit_of_measure', e.unit_of_measure,
                        'numerator_definition', e.numerator_definition,
                        'denominator_definition', e.denominator_definition,
                        'target_text', e.target_text,
                        'target_operator', e.target_operator,
                        'target_value', e.target_value,
                        'arah_target', e.arah_target,
                        'kriteria_inklusi', e.kriteria_inklusi,
                        'kriteria_eksklusi', e.kriteria_eksklusi,
                        'dropdown_kode_alasan', e.dropdown_kode_alasan,
                        'options_json', e.options_json,
                        'formula', e.formula,
                        'metode_pengumpulan_data', e.metode_pengumpulan_data,
                        'sumber_data', e.sumber_data,
                        'instrumen_pengambilan_data', e.instrumen_pengambilan_data,
                        'besar_populasi_sampel', e.besar_populasi_sampel,
                        'cara_pengambilan_sampel', e.cara_pengambilan_sampel,
                        'periode_pengumpulan_data', e.periode_pengumpulan_data,
                        'penyajian_data', e.penyajian_data,
                        'periode_analisis_pelaporan', e.periode_analisis_pelaporan,
                        'penanggung_jawab', e.penanggung_jawab,
                        'measurement_grain', e.measurement_grain,
                        'version', e.version,
                        'status', e.status,
                        'pic_total_records', e.pic_total_records,
                        'pic_numerator', e.pic_numerator,
                        'pic_denominator', e.pic_denominator,
                        'pic_rate', e.pic_rate,
                        'pic_months_reported', e.pic_months_reported,
                        'pic_latest_date', e.pic_latest_date,
                        'pic_status', CASE
                            WHEN e.pic_denominator = 0 THEN 'belum_lapor'
                            WHEN e.target_value IS NULL THEN 'terlapor'
                            WHEN e.target_operator IN ('<=', '<') AND e.pic_rate <= e.target_value THEN 'tercapai'
                            WHEN e.target_operator IN ('>=', '>', '=') AND e.pic_rate >= e.target_value THEN 'tercapai'
                            ELSE 'perhatian'
                        END
                    )
                    ORDER BY e.room_id, length(e.code), e.code
                )
                FROM enriched e
            ), '[]'::jsonb)
        ) INTO v_data;
    ELSE
        SELECT jsonb_build_object(
            'priority_risks', coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'risk_code', risk_code, 'unit_name', unit_name, 'category', category,
                    'risk_event', risk_event, 'risk_score', risk_score, 'risk_level', risk_level, 'status', status
                ) ORDER BY risk_score DESC)
                  FROM (SELECT * FROM aureka_risk.risk_register ORDER BY risk_score DESC LIMIT 20) r
            ), '[]'::jsonb),
            'by_level', coalesce((
                SELECT jsonb_agg(jsonb_build_object('level', risk_level, 'count', cnt))
                  FROM (SELECT risk_level, count(*) AS cnt FROM aureka_risk.risk_register GROUP BY risk_level) g
            ), '[]'::jsonb)
        ) INTO v_data;
    END IF;

    RETURN jsonb_build_object('status', 200, 'tab', v_tab, 'profile_year', v_year, 'data', v_data);
END
$fn$;

-- 4. Create rpc_gov_profile_save for "+ Profil Indikator Mutu" (Create & Update)
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_gov_profile_save(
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
    v_year integer;
    v_room_id bigint;
    v_room_name text;
    v_unit_name text;
    v_code text;
    v_title text;
    v_indicator_type text;
    v_category text;
    v_uom text;
    v_satuan text;
    v_target_text text;
    v_target_op text;
    v_target_val numeric;
    v_arah text;
    v_grain text;
    v_dropdown text;
    v_options jsonb;
    v_max_seq integer;
    v_exists boolean;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF ctx.role_code NOT IN ('ADMIN', 'SUPER_ADMIN', 'PMKP', 'MANAGEMENT', 'KABID', 'DIREKTUR') THEN
        RETURN jsonb_build_object('status', 403, 'error', 'Akses ditolak: hanya Komite PMKP / Admin / Manajemen yang dapat menambah atau mengubah Profil Indikator Mutu.');
    END IF;

    v_year := CASE
        WHEN (p_payload->>'profile_year') ~ '^\d{4}$' THEN (p_payload->>'profile_year')::integer
        ELSE 2026
    END;
    IF v_year NOT BETWEEN 2020 AND 2099 THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Tahun profil indikator tidak valid.');
    END IF;

    v_room_id := NULLIF(btrim(coalesce(p_payload->>'room_id', '')), '')::bigint;
    IF v_room_id IS NULL THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Unit kerja (room_id) wajib dipilih.');
    END IF;

    SELECT name INTO v_room_name FROM public.master_rooms WHERE id = v_room_id;
    IF v_room_name IS NULL THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Unit kerja tidak ditemukan di master_rooms.');
    END IF;

    v_unit_name := coalesce(NULLIF(btrim(p_payload->>'unit_name'), ''), v_room_name);
    v_title := btrim(coalesce(p_payload->>'title', ''));
    IF v_title = '' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Judul Indikator wajib diisi.');
    END IF;

    v_indicator_type := coalesce(NULLIF(btrim(p_payload->>'indicator_type'), ''), '(IMP-Unit) Lokal Unit Pelayanan');
    v_category := coalesce(NULLIF(btrim(p_payload->>'category'), ''), 'Proses');
    v_uom := coalesce(NULLIF(btrim(p_payload->>'unit_of_measure'), ''), 'Persentase (%)');
    v_satuan := CASE
        WHEN v_uom ILIKE '%menit%' THEN 'menit'
        WHEN v_uom ILIKE '%jam%' THEN 'jam'
        WHEN v_uom ILIKE '%hari%' THEN 'hari'
        WHEN v_uom ILIKE '%permil%' OR v_uom ILIKE '%‰%' THEN '‰'
        ELSE '%'
    END;

    v_target_text := coalesce(NULLIF(btrim(p_payload->>'target_text'), ''), '≥ 80%');
    v_target_op := NULLIF(btrim(coalesce(p_payload->>'target_operator', '')), '');
    IF v_target_op IS NULL OR v_target_op NOT IN ('>=', '<=', '=', '>', '<') THEN
        IF v_target_text ~ '(≤|<=)' THEN v_target_op := '<=';
        ELSIF v_target_text ~ '<' THEN v_target_op := '<';
        ELSIF v_target_text ~ '(≥|>=)' THEN v_target_op := '>=';
        ELSIF v_target_text ~ '>' THEN v_target_op := '>';
        ELSIF v_target_text ~ '=' THEN v_target_op := '=';
        ELSE v_target_op := '>=';
        END IF;
    END IF;

    BEGIN
        v_target_val := NULLIF(btrim(coalesce(p_payload->>'target_value', '')), '')::numeric;
    EXCEPTION WHEN OTHERS THEN
        v_target_val := NULL;
    END;
    IF v_target_val IS NULL THEN
        BEGIN
            v_target_val := NULLIF(
                replace(substring(v_target_text FROM '([0-9]+([.,][0-9]+)?)'), ',', '.'),
                ''
            )::numeric;
        EXCEPTION WHEN OTHERS THEN
            v_target_val := 80;
        END;
    END IF;

    v_arah := CASE
        WHEN lower(coalesce(p_payload->>'arah_target', '')) IN ('lower_is_better', 'negative')
             OR v_target_op IN ('<=', '<')
        THEN 'lower_is_better'
        ELSE 'higher_is_better'
    END;

    v_grain := coalesce(NULLIF(btrim(p_payload->>'measurement_grain'), ''), 'patient_episode');
    IF v_grain NOT IN ('patient_episode', 'provider_day', 'daily_metric', 'event', 'activity', 'aggregate') THEN
        v_grain := 'patient_episode';
    END IF;

    v_dropdown := coalesce(p_payload->>'dropdown_kode_alasan', '');
    IF jsonb_typeof(p_payload->'options_json') = 'array' AND jsonb_array_length(p_payload->'options_json') > 0 THEN
        v_options := p_payload->'options_json';
    ELSE
        v_options := aureka_worksheets._parse_dropdown_options(v_dropdown, v_arah);
    END IF;

    -- Determine update vs insert
    BEGIN
        v_id := NULLIF(btrim(coalesce(p_payload->>'id', '')), '')::uuid;
    EXCEPTION WHEN OTHERS THEN
        v_id := NULL;
    END;

    IF v_id IS NOT NULL THEN
        SELECT EXISTS(SELECT 1 FROM aureka_quality.indicator_profiles WHERE id = v_id) INTO v_exists;
    ELSE
        v_exists := false;
    END IF;

    v_code := NULLIF(btrim(coalesce(p_payload->>'code', '')), '');
    IF NOT v_exists AND v_code IS NULL THEN
        SELECT coalesce(
            max(
                CASE
                    WHEN split_part(code, '.', 2) ~ '^\d+$' THEN split_part(code, '.', 2)::integer
                    ELSE 0
                END
            ),
            0
        ) INTO v_max_seq
        FROM aureka_quality.indicator_profiles
        WHERE profile_year = v_year AND room_id = v_room_id;

        v_code := v_room_id::text || '.' || (v_max_seq + 1)::text;
    END IF;

    IF v_exists THEN
        UPDATE aureka_quality.indicator_profiles
           SET room_id = v_room_id,
               unit_name = v_unit_name,
               code = coalesce(v_code, code),
               nomor_dokumen = coalesce(NULLIF(btrim(p_payload->>'nomor_dokumen'), ''), nomor_dokumen, 'Indikator ' || coalesce(v_code, code)),
               title = v_title,
               dasar_pemikiran = coalesce(p_payload->>'dasar_pemikiran', dasar_pemikiran),
               dimensi_mutu = coalesce(p_payload->>'dimensi_mutu', dimensi_mutu),
               tujuan = coalesce(p_payload->>'tujuan', tujuan),
               definisi_operasional = coalesce(p_payload->>'definisi_operasional', definisi_operasional),
               indicator_type = v_indicator_type,
               category = v_category,
               unit_of_measure = v_uom,
               satuan = v_satuan,
               numerator_definition = coalesce(p_payload->>'numerator_definition', numerator_definition),
               denominator_definition = coalesce(p_payload->>'denominator_definition', denominator_definition),
               target_text = v_target_text,
               target_operator = v_target_op,
               target_value = v_target_val,
               arah_target = v_arah,
               kriteria_inklusi = coalesce(p_payload->>'kriteria_inklusi', kriteria_inklusi),
               kriteria_eksklusi = coalesce(p_payload->>'kriteria_eksklusi', kriteria_eksklusi),
               dropdown_kode_alasan = v_dropdown,
               options_json = v_options,
               formula = coalesce(p_payload->>'formula', formula),
               metode_pengumpulan_data = coalesce(p_payload->>'metode_pengumpulan_data', metode_pengumpulan_data),
               sumber_data = coalesce(p_payload->>'sumber_data', sumber_data),
               instrumen_pengambilan_data = coalesce(p_payload->>'instrumen_pengambilan_data', instrumen_pengambilan_data),
               besar_populasi_sampel = coalesce(p_payload->>'besar_populasi_sampel', besar_populasi_sampel),
               cara_pengambilan_sampel = coalesce(p_payload->>'cara_pengambilan_sampel', cara_pengambilan_sampel),
               periode_pengumpulan_data = coalesce(p_payload->>'periode_pengumpulan_data', periode_pengumpulan_data),
               penyajian_data = coalesce(p_payload->>'penyajian_data', penyajian_data),
               periode_analisis_pelaporan = coalesce(p_payload->>'periode_analisis_pelaporan', periode_analisis_pelaporan),
               penanggung_jawab = coalesce(p_payload->>'penanggung_jawab', penanggung_jawab),
               measurement_grain = v_grain,
               schema_json = coalesce(schema_json, '{}'::jsonb) || jsonb_build_object(
                   'indicator_direction', CASE WHEN v_arah = 'lower_is_better' THEN 'negative' ELSE 'positive' END,
                   'numerator_code', CASE WHEN v_arah = 'lower_is_better' THEN 3 ELSE 1 END,
                   'measurement_type', 'ratio',
                   'response_capture_mode', 'categorical'
               ),
               updated_by = ctx.actor_id,
               updated_at = now()
         WHERE id = v_id
         RETURNING code INTO v_code;
    ELSE
        v_id := gen_random_uuid();
        INSERT INTO aureka_quality.indicator_profiles (
            id, profile_year, code, nomor_dokumen, room_id, unit_name, title,
            dasar_pemikiran, dimensi_mutu, tujuan, definisi_operasional,
            indicator_type, category, unit_of_measure, satuan, tipe_nilai,
            numerator_definition, denominator_definition,
            target_text, target_operator, target_value, arah_target,
            kriteria_inklusi, kriteria_eksklusi, dropdown_kode_alasan,
            formula, metode_pengumpulan_data, sumber_data, instrumen_pengambilan_data,
            besar_populasi_sampel, cara_pengambilan_sampel, periode_pengumpulan_data,
            penyajian_data, periode_analisis_pelaporan, penanggung_jawab,
            measurement_grain, schema_json, options_json,
            version, status, is_active, created_by, updated_by, created_at, updated_at
        ) VALUES (
            v_id, v_year, v_code,
            coalesce(NULLIF(btrim(p_payload->>'nomor_dokumen'), ''), 'Indikator ' || v_code),
            v_room_id, v_unit_name, v_title,
            coalesce(p_payload->>'dasar_pemikiran', ''),
            coalesce(p_payload->>'dimensi_mutu', ''),
            coalesce(p_payload->>'tujuan', ''),
            coalesce(p_payload->>'definisi_operasional', ''),
            v_indicator_type, v_category, v_uom, v_satuan, 'persentase',
            coalesce(p_payload->>'numerator_definition', ''),
            coalesce(p_payload->>'denominator_definition', ''),
            v_target_text, v_target_op, v_target_val, v_arah,
            coalesce(p_payload->>'kriteria_inklusi', ''),
            coalesce(p_payload->>'kriteria_eksklusi', ''),
            v_dropdown,
            coalesce(p_payload->>'formula', ''),
            coalesce(p_payload->>'metode_pengumpulan_data', ''),
            coalesce(p_payload->>'sumber_data', ''),
            coalesce(p_payload->>'instrumen_pengambilan_data', ''),
            coalesce(p_payload->>'besar_populasi_sampel', ''),
            coalesce(p_payload->>'cara_pengambilan_sampel', ''),
            coalesce(p_payload->>'periode_pengumpulan_data', ''),
            coalesce(p_payload->>'penyajian_data', ''),
            coalesce(p_payload->>'periode_analisis_pelaporan', ''),
            coalesce(p_payload->>'penanggung_jawab', ''),
            v_grain,
            jsonb_build_object(
                'fields', jsonb_build_array('record_date', 'numerator', 'denominator', 'notes'),
                'indicator_direction', CASE WHEN v_arah = 'lower_is_better' THEN 'negative' ELSE 'positive' END,
                'numerator_code', CASE WHEN v_arah = 'lower_is_better' THEN 3 ELSE 1 END,
                'measurement_type', 'ratio',
                'response_capture_mode', 'categorical'
            ),
            v_options,
            1, 'published', true, ctx.actor_id, ctx.actor_id, now(), now()
        )
        ON CONFLICT (profile_year, code, version) DO UPDATE SET
            room_id = EXCLUDED.room_id,
            unit_name = EXCLUDED.unit_name,
            nomor_dokumen = EXCLUDED.nomor_dokumen,
            title = EXCLUDED.title,
            dasar_pemikiran = EXCLUDED.dasar_pemikiran,
            dimensi_mutu = EXCLUDED.dimensi_mutu,
            tujuan = EXCLUDED.tujuan,
            definisi_operasional = EXCLUDED.definisi_operasional,
            indicator_type = EXCLUDED.indicator_type,
            category = EXCLUDED.category,
            unit_of_measure = EXCLUDED.unit_of_measure,
            satuan = EXCLUDED.satuan,
            numerator_definition = EXCLUDED.numerator_definition,
            denominator_definition = EXCLUDED.denominator_definition,
            target_text = EXCLUDED.target_text,
            target_operator = EXCLUDED.target_operator,
            target_value = EXCLUDED.target_value,
            arah_target = EXCLUDED.arah_target,
            kriteria_inklusi = EXCLUDED.kriteria_inklusi,
            kriteria_eksklusi = EXCLUDED.kriteria_eksklusi,
            dropdown_kode_alasan = EXCLUDED.dropdown_kode_alasan,
            formula = EXCLUDED.formula,
            metode_pengumpulan_data = EXCLUDED.metode_pengumpulan_data,
            sumber_data = EXCLUDED.sumber_data,
            instrumen_pengambilan_data = EXCLUDED.instrumen_pengambilan_data,
            besar_populasi_sampel = EXCLUDED.besar_populasi_sampel,
            cara_pengambilan_sampel = EXCLUDED.cara_pengambilan_sampel,
            periode_pengumpulan_data = EXCLUDED.periode_pengumpulan_data,
            penyajian_data = EXCLUDED.penyajian_data,
            periode_analisis_pelaporan = EXCLUDED.periode_analisis_pelaporan,
            penanggung_jawab = EXCLUDED.penanggung_jawab,
            measurement_grain = EXCLUDED.measurement_grain,
            options_json = EXCLUDED.options_json,
            is_active = true,
            status = 'published',
            updated_by = ctx.actor_id,
            updated_at = now()
        RETURNING id, code INTO v_id, v_code;
    END IF;

    RETURN jsonb_build_object(
        'status', 200,
        'saved', true,
        'id', v_id,
        'code', v_code,
        'profile_year', v_year,
        'room_id', v_room_id,
        'room_name', v_room_name
    );
END
$fn$;

-- 5. Enrich quality_catalog so PIC's Laporan Indikator Mutu has all 25 profile fields
CREATE OR REPLACE FUNCTION aureka_worksheets.quality_catalog(p_hash text, p_year integer)
RETURNS jsonb LANGUAGE plpgsql STABLE SECURITY DEFINER
SET search_path=pg_catalog AS $catalog$
DECLARE
    actor uuid;
    primary_room bigint;
    v_role text;
    room_ids bigint[];
    manage boolean;
BEGIN
    IF p_hash IS NULL OR p_hash !~ '^[0-9a-f]{64}$' THEN RETURN '{"status":401}'; END IF;
    IF p_year IS NOT NULL AND p_year NOT BETWEEN 2000 AND 2099 THEN RETURN '{"status":400}'; END IF;
    SELECT i.uid,i.scope_room,r.code INTO actor,primary_room,v_role
      FROM aureka_worksheets.identity_for(p_hash) i
      JOIN aureka_system.user_profiles p ON p.user_id=i.uid
      JOIN aureka_system.app_roles r ON r.id=p.role_id AND r.is_active;
    IF actor IS NULL THEN RETURN '{"status":401}'; END IF;
    IF NOT EXISTS (
        SELECT 1 FROM aureka_governance.role_permissions g WHERE g.role_code=v_role
          AND g.permission='quality.read.aggregate' AND g.granted
    ) THEN RETURN '{"status":401}'; END IF;
    manage := v_role IN ('ADMIN','SUPER_ADMIN','PMKP','MANAGEMENT','KABID','DIREKTUR','DEWAN_PENGAWAS');
    room_ids := ARRAY(
        SELECT m.id FROM public.master_rooms m WHERE m.is_active AND (
          manage OR m.id=primary_room OR EXISTS (
            SELECT 1 FROM aureka_system.user_room_assignments a
             WHERE a.user_id=actor AND a.room_id=m.id AND a.is_active
          )
        )
    );
    RETURN jsonb_build_object(
      'status',200,
      'rooms',coalesce((SELECT jsonb_agg(row_to_json(u) ORDER BY u.sort_order,u.name) FROM (
        SELECT id,code,name,sort_order FROM public.master_rooms WHERE id=ANY(room_ids)
      ) u),'[]'),
      'profiles',coalesce((SELECT jsonb_agg(row_to_json(i) ORDER BY i.profile_year DESC,i.room,length(i.code),i.code,i.version DESC) FROM (
        SELECT p.id,p.room_id,p.profile_year,p.code,coalesce(p.nomor_dokumen,'Indikator '||p.code) AS nomor_dokumen,
               m.name AS room,p.unit_name,p.title,p.indicator_type,p.category,
               p.unit_of_measure,p.target_operator,p.target_value,p.target_text,p.arah_target,
               p.numerator_definition,p.denominator_definition,p.measurement_grain,
               coalesce(p.dasar_pemikiran,'') AS dasar_pemikiran,
               coalesce(p.dimensi_mutu,'') AS dimensi_mutu,
               coalesce(p.tujuan,'') AS tujuan,
               coalesce(p.definisi_operasional,'') AS definisi_operasional,
               coalesce(p.kriteria_inklusi,'') AS kriteria_inklusi,
               coalesce(p.kriteria_eksklusi,'') AS kriteria_eksklusi,
               coalesce(p.dropdown_kode_alasan,'') AS dropdown_kode_alasan,
               coalesce(p.formula,'') AS formula,
               coalesce(p.metode_pengumpulan_data,'') AS metode_pengumpulan_data,
               coalesce(p.sumber_data,'') AS sumber_data,
               coalesce(p.instrumen_pengambilan_data,'') AS instrumen_pengambilan_data,
               coalesce(p.besar_populasi_sampel,'') AS besar_populasi_sampel,
               coalesce(p.cara_pengambilan_sampel,'') AS cara_pengambilan_sampel,
               coalesce(p.periode_pengumpulan_data,'') AS periode_pengumpulan_data,
               coalesce(p.penyajian_data,'') AS penyajian_data,
               coalesce(p.periode_analisis_pelaporan,'') AS periode_analisis_pelaporan,
               coalesce(p.penanggung_jawab,'') AS penanggung_jawab,
               p.options_json,p.schema_json,p.version
          FROM aureka_quality.indicator_profiles p JOIN public.master_rooms m ON m.id=p.room_id
         WHERE p.is_active AND p.status='published' AND p.room_id=ANY(room_ids)
           AND (p_year IS NULL OR p.profile_year=p_year)
      ) i),'[]'),
      'spm',coalesce((SELECT jsonb_agg(row_to_json(s) ORDER BY s.profile_year DESC,s.group_order,s.indicator_order,s.code) FROM (
        SELECT p.profile_year,p.owner_room_id AS room_id,p.code,m.name AS room,p.title,p.group_name,p.group_order,p.indicator_order,
               p.unit_of_measure,p.target_operator,p.target_value,p.target_text,
               p.numerator_definition,p.denominator_definition,p.source_mode,
               jsonb_build_object('method',p.calculation_config->'method','multiplier',p.calculation_config->'multiplier',
                 'result_unit',p.calculation_config->'result_unit','scale_max',p.calculation_config->'scale_max','aggregation',p.calculation_config->'aggregation') AS calculation_config
          FROM aureka_quality.spm_indicators p
          LEFT JOIN public.master_rooms m ON m.id=p.owner_room_id
         WHERE p.is_active
           AND (p_year IS NULL OR p.profile_year=p_year)
           AND (p.owner_room_id IS NULL OR p.owner_room_id=ANY(room_ids)
            OR v_role IN ('ADMIN','SUPER_ADMIN','PMKP','MANAGEMENT','KABID','DIREKTUR','DEWAN_PENGAWAS'))
      ) s),'[]'),
      'mappings',coalesce((SELECT jsonb_agg(row_to_json(h) ORDER BY h.room,h.source_header,h.occurrence) FROM (
        SELECT p.profile_year,p.room_id,m.name AS room,p.target_label,p.source_header,p.occurrence
          FROM aureka_quality.quality_excel_header_mappings p JOIN public.master_rooms m ON m.id=p.room_id
         WHERE manage AND p.room_id=ANY(room_ids) AND p.mapping_status='approved'
           AND (p_year IS NULL OR p.profile_year=p_year)
      ) h),'[]')
    );
END
$catalog$;

-- Grants for runtime role
REVOKE ALL ON FUNCTION aureka_worksheets._parse_dropdown_options(text, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets._parse_dropdown_options(text, text) TO aureka_worksheet_runtime;

REVOKE ALL ON FUNCTION aureka_worksheets.rpc_gov_profiles(text, jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_gov_profiles(text, jsonb) TO aureka_worksheet_runtime;

REVOKE ALL ON FUNCTION aureka_worksheets.rpc_gov_profile_save(text, jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_gov_profile_save(text, jsonb) TO aureka_worksheet_runtime;

REVOKE ALL ON FUNCTION aureka_worksheets.quality_catalog(text, integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.quality_catalog(text, integer) TO aureka_worksheet_runtime;

COMMIT;
