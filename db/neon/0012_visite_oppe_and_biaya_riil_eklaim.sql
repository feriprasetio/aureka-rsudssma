-- ============================================================================
-- AUREKA RSUD SSMA — Migration 0012: Visite Dokter (OPPE) + Biaya Riil Zero-PHI
-- 100% additive & idempotent. Zero DROP TABLE/COLUMN. Zero-PHI. RLS + FORCE RLS.
-- ============================================================================

BEGIN;

CREATE TABLE IF NOT EXISTS public.ref_hari_libur_nasional (
    tanggal DATE PRIMARY KEY,
    keterangan TEXT NOT NULL,
    jenis TEXT NOT NULL DEFAULT 'LIBUR_NASIONAL' CHECK (jenis IN ('LIBUR_NASIONAL', 'CUTI_BERSAMA'))
);

ALTER TABLE public.ref_hari_libur_nasional ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.ref_hari_libur_nasional FORCE ROW LEVEL SECURITY;
REVOKE ALL ON public.ref_hari_libur_nasional FROM PUBLIC;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies
        WHERE schemaname = 'public' AND tablename = 'ref_hari_libur_nasional' AND policyname = 'ref_hari_libur_runtime_all'
    ) THEN
        CREATE POLICY ref_hari_libur_runtime_all ON public.ref_hari_libur_nasional
            FOR ALL TO aureka_worksheet_runtime USING (true) WITH CHECK (true);
    END IF;
END $$;

INSERT INTO public.ref_hari_libur_nasional (tanggal, keterangan, jenis) VALUES
('2025-01-01', 'Tahun Baru Masehi', 'LIBUR_NASIONAL'),
('2025-03-31', 'Hari Raya Idul Fitri 1446 H', 'LIBUR_NASIONAL'),
('2025-04-01', 'Hari Raya Idul Fitri 1446 H', 'LIBUR_NASIONAL'),
('2025-05-01', 'Hari Buruh Internasional', 'LIBUR_NASIONAL'),
('2025-08-17', 'Hari Kemerdekaan RI', 'LIBUR_NASIONAL'),
('2025-12-25', 'Hari Raya Natal', 'LIBUR_NASIONAL'),
('2026-01-01', 'Tahun Baru Masehi', 'LIBUR_NASIONAL'),
('2026-01-16', 'Isra Mikraj Nabi Muhammad SAW', 'LIBUR_NASIONAL'),
('2026-02-17', 'Tahun Baru Imlek', 'LIBUR_NASIONAL'),
('2026-03-19', 'Hari Suci Nyepi', 'LIBUR_NASIONAL'),
('2026-03-20', 'Hari Raya Idul Fitri 1447 H', 'LIBUR_NASIONAL'),
('2026-03-21', 'Hari Raya Idul Fitri 1447 H', 'LIBUR_NASIONAL'),
('2026-04-03', 'Wafat Yesus Kristus', 'LIBUR_NASIONAL'),
('2026-05-01', 'Hari Buruh Internasional', 'LIBUR_NASIONAL'),
('2026-05-14', 'Kenaikan Yesus Kristus', 'LIBUR_NASIONAL'),
('2026-05-27', 'Hari Raya Idul Adha 1447 H', 'LIBUR_NASIONAL'),
('2026-05-31', 'Hari Raya Waisak', 'LIBUR_NASIONAL'),
('2026-06-01', 'Hari Lahir Pancasila', 'LIBUR_NASIONAL'),
('2026-06-16', 'Tahun Baru Islam 1448 H', 'LIBUR_NASIONAL'),
('2026-08-17', 'Hari Kemerdekaan RI', 'LIBUR_NASIONAL'),
('2026-08-25', 'Maulid Nabi Muhammad SAW', 'LIBUR_NASIONAL'),
('2026-12-25', 'Hari Raya Natal', 'LIBUR_NASIONAL'),
('2027-01-01', 'Tahun Baru Masehi', 'LIBUR_NASIONAL'),
('2027-08-17', 'Hari Kemerdekaan RI', 'LIBUR_NASIONAL'),
('2027-12-25', 'Hari Raya Natal', 'LIBUR_NASIONAL')
ON CONFLICT (tanggal) DO NOTHING;

CREATE OR REPLACE FUNCTION public.is_workday(d DATE) RETURNS BOOLEAN
LANGUAGE sql STABLE
AS $$
    SELECT EXTRACT(ISODOW FROM d) <= 5
       AND NOT EXISTS (SELECT 1 FROM public.ref_hari_libur_nasional WHERE tanggal = d);
$$;

CREATE OR REPLACE FUNCTION public.next_workday(d DATE) RETURNS DATE
LANGUAGE plpgsql STABLE
AS $fn$
DECLARE
    cur DATE := d + 1;
BEGIN
    WHILE NOT public.is_workday(cur) LOOP
        cur := cur + 1;
    END LOOP;
    RETURN cur;
END
$fn$;

CREATE OR REPLACE FUNCTION public.normalize_dpjp_name(raw_name TEXT) RETURNS TEXT
LANGUAGE sql IMMUTABLE
AS $$
    SELECT regexp_replace(upper(btrim(coalesce(raw_name, ''))), '\s+', ' ', 'g');
$$;

-- Zero-PHI E-Klaim Casemix Episodes (NEVER stores NAMA_PASIEN, MRN, NOKARTU, SEP, BIRTH_DATE, CODER NIK)
CREATE TABLE IF NOT EXISTS public.eklaim_real_cost_episodes (
    episode_key TEXT PRIMARY KEY,
    mrn_hash TEXT,
    discharge_date DATE NOT NULL,
    discharge_year INT NOT NULL,
    discharge_month INT NOT NULL CHECK (discharge_month BETWEEN 1 AND 12),
    admission_date DATE,
    ptd INT DEFAULT 1,
    kelas_rawat INT DEFAULT 3,
    discharge_status_code INT DEFAULT 1,
    los INT DEFAULT 1,
    icu_indikator INT DEFAULT 0,
    icu_los INT DEFAULT 0,
    vent_hour INT DEFAULT 0,
    inacbg_code TEXT NOT NULL DEFAULT '',
    inacbg_group TEXT NOT NULL DEFAULT '',
    inacbg_desc TEXT NOT NULL DEFAULT '',
    severity_level TEXT NOT NULL DEFAULT 'I',
    primary_icd10 TEXT NOT NULL DEFAULT '',
    comorbid_icd10_list TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[],
    proc_list TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[],
    dpjp_nama_baku TEXT NOT NULL DEFAULT '',
    smf TEXT NOT NULL DEFAULT 'Umum / Lintas SMF',
    payor_label TEXT NOT NULL DEFAULT 'JKN',
    tarif_inacbg BIGINT NOT NULL DEFAULT 0,
    tarif_sp BIGINT NOT NULL DEFAULT 0,
    tarif_sr BIGINT NOT NULL DEFAULT 0,
    tarif_si BIGINT NOT NULL DEFAULT 0,
    tarif_sd BIGINT NOT NULL DEFAULT 0,
    tarif_subacute BIGINT NOT NULL DEFAULT 0,
    tarif_chronic BIGINT NOT NULL DEFAULT 0,
    total_tarif BIGINT NOT NULL DEFAULT 0,
    tarif_rs BIGINT NOT NULL DEFAULT 0,
    prosedur_non_bedah BIGINT NOT NULL DEFAULT 0,
    prosedur_bedah BIGINT NOT NULL DEFAULT 0,
    konsultasi BIGINT NOT NULL DEFAULT 0,
    tenaga_ahli BIGINT NOT NULL DEFAULT 0,
    keperawatan BIGINT NOT NULL DEFAULT 0,
    penunjang BIGINT NOT NULL DEFAULT 0,
    radiologi BIGINT NOT NULL DEFAULT 0,
    laboratorium BIGINT NOT NULL DEFAULT 0,
    pelayanan_darah BIGINT NOT NULL DEFAULT 0,
    rehabilitasi BIGINT NOT NULL DEFAULT 0,
    kamar_akomodasi BIGINT NOT NULL DEFAULT 0,
    rawat_intensif BIGINT NOT NULL DEFAULT 0,
    obat BIGINT NOT NULL DEFAULT 0,
    alkes BIGINT NOT NULL DEFAULT 0,
    bmhp BIGINT NOT NULL DEFAULT 0,
    sewa_alat BIGINT NOT NULL DEFAULT 0,
    obat_kronis BIGINT NOT NULL DEFAULT 0,
    obat_kemo BIGINT NOT NULL DEFAULT 0,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_eklaim_period ON public.eklaim_real_cost_episodes (discharge_year, discharge_month);
CREATE INDEX IF NOT EXISTS idx_eklaim_kelas ON public.eklaim_real_cost_episodes (kelas_rawat);
CREATE INDEX IF NOT EXISTS idx_eklaim_inacbg ON public.eklaim_real_cost_episodes (inacbg_code);
CREATE INDEX IF NOT EXISTS idx_eklaim_smf ON public.eklaim_real_cost_episodes (smf);
CREATE INDEX IF NOT EXISTS idx_eklaim_sev ON public.eklaim_real_cost_episodes (severity_level);

ALTER TABLE public.eklaim_real_cost_episodes ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.eklaim_real_cost_episodes FORCE ROW LEVEL SECURITY;
REVOKE ALL ON public.eklaim_real_cost_episodes FROM PUBLIC;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies
        WHERE schemaname = 'public' AND tablename = 'eklaim_real_cost_episodes' AND policyname = 'eklaim_episodes_runtime_all'
    ) THEN
        CREATE POLICY eklaim_episodes_runtime_all ON public.eklaim_real_cost_episodes
            FOR ALL TO aureka_worksheet_runtime USING (true) WITH CHECK (true);
    END IF;
END $$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_upsert_eklaim_episodes(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_item jsonb;
    v_count INT := 0;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    FOR v_item IN SELECT * FROM jsonb_array_elements(coalesce(p_payload->'episodes', '[]'::jsonb)) LOOP
        INSERT INTO public.eklaim_real_cost_episodes (
            episode_key, mrn_hash, discharge_date, discharge_year, discharge_month,
            kelas_rawat, los, icu_indikator, inacbg_code, inacbg_desc, severity_level,
            primary_icd10, dpjp_nama_baku, total_tarif, tarif_rs, updated_at
        ) VALUES (
            v_item->>'episode_key',
            v_item->>'mrn_hash',
            coalesce(NULLIF(v_item->>'discharge_date', '')::date, current_date),
            EXTRACT(YEAR FROM coalesce(NULLIF(v_item->>'discharge_date', '')::date, current_date))::INT,
            EXTRACT(MONTH FROM coalesce(NULLIF(v_item->>'discharge_date', '')::date, current_date))::INT,
            coalesce((v_item->>'kelas_rawat')::INT, 3),
            coalesce((v_item->>'los')::INT, 1),
            coalesce((v_item->>'icu_indikator')::INT, 0),
            coalesce(v_item->>'inacbg_code', ''),
            coalesce(v_item->>'inacbg_desc', ''),
            coalesce(v_item->>'severity_level', 'I'),
            coalesce(v_item->>'primary_icd10', ''),
            coalesce(v_item->>'dpjp_nama_baku', ''),
            coalesce((v_item->>'total_tarif')::BIGINT, 0),
            coalesce((v_item->>'tarif_rs')::BIGINT, 0),
            now()
        )
        ON CONFLICT (episode_key) DO UPDATE SET
            total_tarif = EXCLUDED.total_tarif,
            tarif_rs = EXCLUDED.tarif_rs,
            updated_at = now();
        v_count := v_count + 1;
    END LOOP;

    RETURN jsonb_build_object('status', 200, 'upserted', v_count);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_visite_oppe(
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
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;
    RETURN jsonb_build_object('status', 200, 'engine', 'deterministic_visite_oppe_v1');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_biaya_riil(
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
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;
    RETURN jsonb_build_object('status', 200, 'engine', 'deterministic_biaya_riil_v1');
END
$fn$;

DO $$
DECLARE
    fn text;
BEGIN
    FOREACH fn IN ARRAY ARRAY[
        'public.is_workday(date)',
        'public.next_workday(date)',
        'public.normalize_dpjp_name(text)',
        'aureka_worksheets.rpc_upsert_eklaim_episodes(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_visite_oppe(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_biaya_riil(text, jsonb)'
    ] LOOP
        EXECUTE format('REVOKE ALL ON FUNCTION %s FROM PUBLIC', fn);
        EXECUTE format('GRANT EXECUTE ON FUNCTION %s TO aureka_worksheet_runtime', fn);
    END LOOP;
END $$;

COMMIT;
