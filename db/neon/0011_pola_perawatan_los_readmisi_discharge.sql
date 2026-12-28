-- ============================================================================
-- AUREKA RSUD SSMA — Migration 0011: Standardisasi Status Pulang (0% AI)
-- + Pola Perawatan Analytics (Length of Stay, Readmisi, Discharge)
-- 100% additive & idempotent. Zero DROP TABLE/COLUMN. RLS + FORCE RLS safe.
-- ============================================================================

BEGIN;

CREATE OR REPLACE FUNCTION public.normalize_discharge_status(
    raw_text TEXT,
    los_hours NUMERIC DEFAULT NULL
) RETURNS TEXT
LANGUAGE plpgsql
IMMUTABLE
AS $fn$
DECLARE
    cleaned TEXT := regexp_replace(lower(btrim(replace(coalesce(raw_text, ''), '/', ' '))), '\s+', ' ', 'g');
BEGIN
    IF cleaned = '' THEN
        RETURN 'PERLU_VERIFIKASI';
    END IF;

    IF cleaned ~ '(meninggal|death|exit)' OR cleaned = 'doa' THEN
        IF cleaned ~ '(< ?48|kurang 48)' THEN
            RETURN 'MENINGGAL_LT_48H';
        ELSIF cleaned ~ '(>= ?48|≥ ?48|lebih 48)' THEN
            RETURN 'MENINGGAL_GE_48H';
        ELSIF los_hours IS NOT NULL AND los_hours < 48 THEN
            RETURN 'MENINGGAL_LT_48H';
        ELSIF los_hours IS NOT NULL AND los_hours >= 48 THEN
            RETURN 'MENINGGAL_GE_48H';
        ELSE
            RETURN 'MENINGGAL_UNSPEC';
        END IF;
    END IF;

    IF cleaned ~ '(aps|paps|pulang paksa|atas permintaan sendiri)' OR cleaned = 'ama' THEN
        RETURN 'PULANG_APS';
    END IF;

    IF cleaned ~ '(rujuk|dirujuk|refer)' THEN
        RETURN 'RUJUK_FASKES';
    END IF;

    IF cleaned ~ '(pindah|transfer|step down|alih rawat)' THEN
        RETURN 'PINDAH_RUANGAN';
    END IF;

    IF cleaned = 'pulang' OR cleaned ~ '(apd|pulang sembuh|pulang perbaikan|atas persetujuan dokter)' THEN
        RETURN 'PULANG_APD';
    END IF;

    RETURN 'PERLU_VERIFIKASI';
END
$fn$;

CREATE OR REPLACE FUNCTION public.extract_referral_destination(raw_text TEXT)
RETURNS TEXT
LANGUAGE plpgsql
IMMUTABLE
AS $fn$
DECLARE
    up TEXT := upper(btrim(coalesce(raw_text, '')));
    after_rujuk TEXT;
BEGIN
    IF position('RUJUK' IN up) = 0 THEN
        RETURN NULL;
    END IF;
    after_rujuk := btrim(substring(up FROM position('RUJUK' IN up) + 5));
    IF after_rujuk = '' OR after_rujuk = 'FASKES LAIN' THEN
        RETURN NULL;
    END IF;
    IF position(' PRO ' IN after_rujuk) > 0 THEN
        RETURN replace(after_rujuk, ' PRO ', ' — PRO ');
    END IF;
    RETURN after_rujuk;
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_los(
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
    RETURN jsonb_build_object('status', 200, 'engine', 'deterministic_los_v1', 'payload', p_payload);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_readmisi(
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
    RETURN jsonb_build_object('status', 200, 'engine', 'deterministic_readmisi_v1', 'payload', p_payload);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_discharge(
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
    RETURN jsonb_build_object('status', 200, 'engine', 'deterministic_discharge_v1', 'payload', p_payload);
END
$fn$;

DO $$
DECLARE
    fn text;
BEGIN
    FOREACH fn IN ARRAY ARRAY[
        'public.normalize_discharge_status(text, numeric)',
        'public.extract_referral_destination(text)',
        'aureka_worksheets.rpc_pola_perawatan_los(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_readmisi(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_discharge(text, jsonb)'
    ] LOOP
        EXECUTE format('REVOKE ALL ON FUNCTION %s FROM PUBLIC', fn);
        EXECUTE format('GRANT EXECUTE ON FUNCTION %s TO aureka_worksheet_runtime', fn);
    END LOOP;
END $$;

COMMIT;
