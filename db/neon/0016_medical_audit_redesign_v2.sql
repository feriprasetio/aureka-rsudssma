-- Migration 0016: Medical Audit Redesign v2 (Kemenkes Code 1/2/3 Aggregator, Dual-Cutoff, Permanent NARA AI Reviews)
-- 100% additive & idempotent. Zero destructive DDL. Read-only access to aureka_quality.quality_records & indicator_profiles.

BEGIN;

CREATE TABLE IF NOT EXISTS public.medical_audit_topic_reviews (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    review_year integer NOT NULL,
    reporting_window text NOT NULL CHECK (reporting_window IN ('kemenkes_jan_nov', 'internal_jan_des')),
    topic_id text NOT NULL,
    topic_name text NOT NULL,
    analysis_text text NOT NULL DEFAULT '',
    recommendation_text text NOT NULL DEFAULT '',
    kemenkes_feedback_text text NOT NULL DEFAULT '',
    review_status text NOT NULL DEFAULT 'draft' CHECK (
        review_status IN ('draft', 'reviewed_pmkp', 'final_ready', 'submitted_kemenkes')
    ),
    generated_by_nara_at timestamptz NULL,
    nara_source_hash text NULL,
    nara_snapshot_json jsonb NULL,
    edited_by uuid NULL,
    edited_at timestamptz NULL,
    approved_by uuid NULL,
    approved_at timestamptz NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT uq_medical_audit_topic_reviews_period UNIQUE (review_year, reporting_window, topic_id)
);

CREATE INDEX IF NOT EXISTS idx_medical_audit_reviews_year_window
    ON public.medical_audit_topic_reviews (review_year, reporting_window);

ALTER TABLE public.medical_audit_topic_reviews ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.medical_audit_topic_reviews FORCE ROW LEVEL SECURITY;
REVOKE ALL ON public.medical_audit_topic_reviews FROM PUBLIC;

DROP POLICY IF EXISTS medical_audit_topic_reviews_runtime_select ON public.medical_audit_topic_reviews;
CREATE POLICY medical_audit_topic_reviews_runtime_select
    ON public.medical_audit_topic_reviews
    FOR SELECT
    USING (true);

DROP POLICY IF EXISTS medical_audit_topic_reviews_runtime_write ON public.medical_audit_topic_reviews;
CREATE POLICY medical_audit_topic_reviews_runtime_write
    ON public.medical_audit_topic_reviews
    FOR ALL
    USING (true)
    WITH CHECK (true);

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_medical_audit_summary(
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
    v_year integer := CASE
        WHEN (p_payload->>'profile_year') ~ '^[0-9]{4}$' THEN (p_payload->>'profile_year')::integer
        ELSE 2026
    END;
    v_window text := CASE
        WHEN (p_payload->>'reporting_window') = 'internal_jan_des' THEN 'internal_jan_des'
        ELSE 'kemenkes_jan_nov'
    END;
    v_include_ready boolean := coalesce((p_payload->>'include_ready')::boolean, false);
    v_req_room bigint := CASE
        WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint
        ELSE NULL
    END;
    v_room bigint;
    v_start_date date := make_date(v_year, 1, 1);
    v_end_date date := CASE
        WHEN v_window = 'internal_jan_des' THEN make_date(v_year, 12, 31)
        ELSE make_date(v_year, 11, 30)
    END;
    v_criteria jsonb := '[]'::jsonb;
    v_reviews jsonb := '[]'::jsonb;
    v_kemenkes_reviews jsonb := '[]'::jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN
        RETURN '{"status":401}'::jsonb;
    END IF;
    IF NOT aureka_worksheets._room_allowed(ctx.actor_id, ctx.primary_room_id, ctx.can_read_all, v_req_room) THEN
        RETURN '{"status":403}'::jsonb;
    END IF;
    v_room := CASE WHEN ctx.can_read_all THEN v_req_room ELSE coalesce(v_req_room, ctx.primary_room_id) END;

    WITH audit_profiles AS (
        SELECT
            p.id AS indicator_id,
            p.code,
            p.title,
            p.indicator_type,
            p.room_id,
            coalesce(m.name, p.unit_name, 'Unit ' || p.room_id::text) AS unit_name
        FROM aureka_quality.indicator_profiles p
        LEFT JOIN public.master_rooms m ON m.id = p.room_id
        WHERE p.profile_year = v_year
          AND p.is_active = true
          AND coalesce(p.indicator_type, '') ILIKE 'IMP-Unit Audit Medis%'
          AND p.code NOT IN ('6.5', '7.1', '25.13', '28.1', '37.9')
          AND (v_room IS NULL OR p.room_id = v_room)
    ),
    scoped_responses AS (
        SELECT
            ap.indicator_id,
            coalesce(q.record_date, q.period_start, q.created_at::date) AS obs_date,
            coalesce(r.classified_code, r.response_code) AS eff_code,
            lower(coalesce(r.review_status, '')) AS rev_status,
            coalesce(NULLIF(btrim(r.response_label), ''), NULLIF(btrim(r.other_text), ''), NULLIF(btrim(r.raw_value::text), ''), '') AS answer_text,
            coalesce((r.raw_value->>'eligible')::boolean, true) AS is_eligible,
            coalesce((r.raw_value->>'denominator_excluded')::boolean, false) AS is_denom_excluded
        FROM audit_profiles ap
        JOIN aureka_quality.quality_record_responses r ON r.indicator_id = ap.indicator_id
        JOIN aureka_quality.quality_records q ON q.id = r.record_id
        WHERE q.profile_year = v_year
          AND q.archived_at IS NULL
          AND coalesce((q.core_data->'source_import'->>'exclude_from_profile_year_metrics')::boolean, false) = false
          AND (
              (v_include_ready AND lower(coalesce(q.status, '')) IN ('validated', 'ready'))
              OR (NOT v_include_ready AND lower(coalesce(q.status, '')) = 'validated')
          )
          AND coalesce(q.record_date, q.period_start, q.created_at::date) BETWEEN v_start_date AND v_end_date
          AND (v_room IS NULL OR q.room_id = v_room)
    ),
    bucketed AS (
        SELECT
            sr.indicator_id,
            sr.obs_date,
            sr.answer_text,
            CASE
                WHEN sr.rev_status IN ('not_in_master', 'review_required', 'source_code_conflict', 'pending') THEN 'pending'
                WHEN NOT sr.is_eligible OR sr.is_denom_excluded THEN 'uncoded'
                WHEN sr.eff_code = 1 THEN 'code1'
                WHEN sr.eff_code = 2 THEN 'code2'
                WHEN sr.eff_code = 3 THEN 'code3'
                WHEN sr.answer_text <> '' AND sr.eff_code IS NULL THEN 'pending'
                ELSE 'uncoded'
            END AS bucket
        FROM scoped_responses sr
    ),
    agg_counts AS (
        SELECT
            b.indicator_id,
            count(*) FILTER (WHERE b.bucket = 'code1') AS code1,
            count(*) FILTER (WHERE b.bucket = 'code2') AS code2,
            count(*) FILTER (WHERE b.bucket = 'code3') AS code3,
            count(*) FILTER (WHERE b.bucket = 'uncoded') AS uncoded,
            count(*) FILTER (WHERE b.bucket = 'pending') AS pending,
            max(b.obs_date) AS last_data_date
        FROM bucketed b
        GROUP BY b.indicator_id
    ),
    top_reasons AS (
        SELECT
            sub.indicator_id,
            sub.bucket,
            jsonb_agg(jsonb_build_object('reason', sub.answer_text, 'count', sub.cnt) ORDER BY sub.cnt DESC, sub.answer_text ASC) AS reasons
        FROM (
            SELECT
                b.indicator_id,
                b.bucket,
                b.answer_text,
                count(*) AS cnt,
                row_number() OVER (PARTITION BY b.indicator_id, b.bucket ORDER BY count(*) DESC, b.answer_text ASC) AS rn
            FROM bucketed b
            WHERE b.bucket IN ('code2', 'code3') AND b.answer_text <> ''
            GROUP BY b.indicator_id, b.bucket, b.answer_text
        ) sub
        WHERE sub.rn <= 5
        GROUP BY sub.indicator_id, sub.bucket
    )
    SELECT coalesce(
        jsonb_agg(
            jsonb_build_object(
                'indicator_id', ap.indicator_id,
                'code', ap.code,
                'title', ap.title,
                'indicator_type', ap.indicator_type,
                'room_id', ap.room_id,
                'unit_name', ap.unit_name,
                'code1', coalesce(ac.code1, 0),
                'code2', coalesce(ac.code2, 0),
                'code3', coalesce(ac.code3, 0),
                'uncoded', coalesce(ac.uncoded, 0),
                'pending', coalesce(ac.pending, 0),
                'last_data_date', ac.last_data_date,
                'code2_reasons', coalesce(r2.reasons, '[]'::jsonb),
                'code3_reasons', coalesce(r3.reasons, '[]'::jsonb)
            ) ORDER BY ap.code ASC
        ),
        '[]'::jsonb
    )
    INTO v_criteria
    FROM audit_profiles ap
    LEFT JOIN agg_counts ac ON ac.indicator_id = ap.indicator_id
    LEFT JOIN top_reasons r2 ON r2.indicator_id = ap.indicator_id AND r2.bucket = 'code2'
    LEFT JOIN top_reasons r3 ON r3.indicator_id = ap.indicator_id AND r3.bucket = 'code3';

    SELECT coalesce(
        jsonb_agg(
            jsonb_build_object(
                'id', t.id,
                'review_year', t.review_year,
                'reporting_window', t.reporting_window,
                'topic_id', t.topic_id,
                'topic_name', t.topic_name,
                'analysis_text', t.analysis_text,
                'recommendation_text', t.recommendation_text,
                'kemenkes_feedback_text', t.kemenkes_feedback_text,
                'review_status', t.review_status,
                'generated_by_nara_at', t.generated_by_nara_at,
                'nara_source_hash', t.nara_source_hash,
                'edited_at', t.edited_at,
                'approved_at', t.approved_at,
                'updated_at', t.updated_at
            ) ORDER BY t.topic_id ASC
        ),
        '[]'::jsonb
    )
    INTO v_reviews
    FROM public.medical_audit_topic_reviews t
    WHERE t.review_year = v_year
      AND t.reporting_window = v_window;

    IF v_window = 'internal_jan_des' THEN
        SELECT coalesce(
            jsonb_agg(
                jsonb_build_object(
                    'topic_id', t.topic_id,
                    'analysis_text', t.analysis_text,
                    'recommendation_text', t.recommendation_text,
                    'review_status', t.review_status,
                    'updated_at', t.updated_at
                ) ORDER BY t.topic_id ASC
            ),
            '[]'::jsonb
        )
        INTO v_kemenkes_reviews
        FROM public.medical_audit_topic_reviews t
        WHERE t.review_year = v_year
          AND t.reporting_window = 'kemenkes_jan_nov';
    END IF;

    RETURN jsonb_build_object(
        'status', 200,
        'profile_year', v_year,
        'reporting_window', v_window,
        'include_ready', v_include_ready,
        'cutoff_start', v_start_date,
        'cutoff_end', v_end_date,
        'criteria', v_criteria,
        'reviews', v_reviews,
        'kemenkes_reviews', v_kemenkes_reviews
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_medical_audit_review_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_year integer := CASE
        WHEN (p_payload->>'review_year') ~ '^[0-9]{4}$' THEN (p_payload->>'review_year')::integer
        ELSE 2026
    END;
    v_window text := CASE
        WHEN (p_payload->>'reporting_window') = 'internal_jan_des' THEN 'internal_jan_des'
        ELSE 'kemenkes_jan_nov'
    END;
    v_topic_id text := btrim(coalesce(p_payload->>'topic_id', ''));
    v_topic_name text := btrim(coalesce(p_payload->>'topic_name', ''));
    v_analysis text := coalesce(p_payload->>'analysis_text', '');
    v_recommendation text := coalesce(p_payload->>'recommendation_text', '');
    v_feedback text := coalesce(p_payload->>'kemenkes_feedback_text', '');
    v_status text := CASE
        WHEN (p_payload->>'review_status') IN ('draft', 'reviewed_pmkp', 'final_ready', 'submitted_kemenkes')
        THEN (p_payload->>'review_status')
        ELSE 'draft'
    END;
    v_is_nara boolean := coalesce((p_payload->>'is_nara_generated')::boolean, false);
    v_nara_hash text := NULLIF(btrim(coalesce(p_payload->>'nara_source_hash', '')), '');
    v_nara_snapshot jsonb := p_payload->'nara_snapshot_json';
    v_id uuid;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN
        RETURN '{"status":401}'::jsonb;
    END IF;
    IF NOT (ctx.is_admin_or_pmkp OR ctx.can_read_all OR lower(coalesce(ctx.role_code, '')) IN ('komite_medik', 'pmkp', 'admin', 'superadmin', 'ketua_pmkp', 'direktur')) THEN
        RETURN '{"status":403,"error":"Hanya PMKP, Komite Medik, atau Admin yang berwenang menyimpan telaah Audit Medis."}'::jsonb;
    END IF;
    IF v_topic_id = '' THEN
        RETURN '{"status":400,"error":"topic_id wajib diisi."}'::jsonb;
    END IF;
    IF v_topic_name = '' THEN
        v_topic_name := v_topic_id;
    END IF;

    INSERT INTO public.medical_audit_topic_reviews (
        review_year,
        reporting_window,
        topic_id,
        topic_name,
        analysis_text,
        recommendation_text,
        kemenkes_feedback_text,
        review_status,
        generated_by_nara_at,
        nara_source_hash,
        nara_snapshot_json,
        edited_by,
        edited_at,
        approved_by,
        approved_at,
        created_at,
        updated_at
    ) VALUES (
        v_year,
        v_window,
        v_topic_id,
        v_topic_name,
        v_analysis,
        v_recommendation,
        v_feedback,
        v_status,
        CASE WHEN v_is_nara THEN now() ELSE NULL END,
        v_nara_hash,
        v_nara_snapshot,
        ctx.actor_id,
        now(),
        CASE WHEN v_status IN ('final_ready', 'submitted_kemenkes') THEN ctx.actor_id ELSE NULL END,
        CASE WHEN v_status IN ('final_ready', 'submitted_kemenkes') THEN now() ELSE NULL END,
        now(),
        now()
    )
    ON CONFLICT (review_year, reporting_window, topic_id)
    DO UPDATE SET
        topic_name = EXCLUDED.topic_name,
        analysis_text = EXCLUDED.analysis_text,
        recommendation_text = EXCLUDED.recommendation_text,
        kemenkes_feedback_text = EXCLUDED.kemenkes_feedback_text,
        review_status = EXCLUDED.review_status,
        generated_by_nara_at = CASE WHEN v_is_nara THEN now() ELSE public.medical_audit_topic_reviews.generated_by_nara_at END,
        nara_source_hash = coalesce(EXCLUDED.nara_source_hash, public.medical_audit_topic_reviews.nara_source_hash),
        nara_snapshot_json = coalesce(EXCLUDED.nara_snapshot_json, public.medical_audit_topic_reviews.nara_snapshot_json),
        edited_by = ctx.actor_id,
        edited_at = now(),
        approved_by = CASE
            WHEN EXCLUDED.review_status IN ('final_ready', 'submitted_kemenkes') THEN ctx.actor_id
            ELSE public.medical_audit_topic_reviews.approved_by
        END,
        approved_at = CASE
            WHEN EXCLUDED.review_status IN ('final_ready', 'submitted_kemenkes') THEN now()
            ELSE public.medical_audit_topic_reviews.approved_at
        END,
        updated_at = now()
    RETURNING id INTO v_id;

    RETURN jsonb_build_object(
        'status', 200,
        'id', v_id,
        'review_year', v_year,
        'reporting_window', v_window,
        'topic_id', v_topic_id,
        'review_status', v_status,
        'message', 'Telaah Audit Medis tersimpan permanen.'
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_medical_audit_review_copy_kemenkes(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_year integer := CASE
        WHEN (p_payload->>'review_year') ~ '^[0-9]{4}$' THEN (p_payload->>'review_year')::integer
        ELSE 2026
    END;
    v_topic_id text := btrim(coalesce(p_payload->>'topic_id', ''));
    src record;
    v_id uuid;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN
        RETURN '{"status":401}'::jsonb;
    END IF;
    IF NOT (ctx.is_admin_or_pmkp OR ctx.can_read_all OR lower(coalesce(ctx.role_code, '')) IN ('komite_medik', 'pmkp', 'admin', 'superadmin', 'ketua_pmkp', 'direktur')) THEN
        RETURN '{"status":403,"error":"Akses ditolak."}'::jsonb;
    END IF;
    IF v_topic_id = '' THEN
        RETURN '{"status":400,"error":"topic_id wajib diisi."}'::jsonb;
    END IF;

    SELECT * INTO src
    FROM public.medical_audit_topic_reviews
    WHERE review_year = v_year
      AND reporting_window = 'kemenkes_jan_nov'
      AND topic_id = v_topic_id;

    IF src.id IS NULL THEN
        RETURN '{"status":404,"error":"Draft Kemenkes (Jan-Nov) belum tersedia untuk topik ini."}'::jsonb;
    END IF;

    INSERT INTO public.medical_audit_topic_reviews (
        review_year,
        reporting_window,
        topic_id,
        topic_name,
        analysis_text,
        recommendation_text,
        kemenkes_feedback_text,
        review_status,
        nara_source_hash,
        edited_by,
        edited_at,
        created_at,
        updated_at
    ) VALUES (
        v_year,
        'internal_jan_des',
        src.topic_id,
        src.topic_name,
        src.analysis_text,
        src.recommendation_text,
        '',
        'draft',
        src.nara_source_hash,
        ctx.actor_id,
        now(),
        now(),
        now()
    )
    ON CONFLICT (review_year, reporting_window, topic_id)
    DO UPDATE SET
        analysis_text = EXCLUDED.analysis_text,
        recommendation_text = EXCLUDED.recommendation_text,
        review_status = 'draft',
        edited_by = ctx.actor_id,
        edited_at = now(),
        updated_at = now()
    RETURNING id INTO v_id;

    RETURN jsonb_build_object(
        'status', 200,
        'id', v_id,
        'analysis_text', src.analysis_text,
        'recommendation_text', src.recommendation_text,
        'message', 'Draft Kemenkes (Jan-Nov) berhasil disalin ke periode Tahunan RS (Jan-Des).'
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_medical_audit_cases(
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
    v_year integer := CASE
        WHEN (p_payload->>'profile_year') ~ '^[0-9]{4}$' THEN (p_payload->>'profile_year')::integer
        ELSE 2026
    END;
    v_window text := CASE
        WHEN (p_payload->>'reporting_window') = 'internal_jan_des' THEN 'internal_jan_des'
        ELSE 'kemenkes_jan_nov'
    END;
    v_include_ready boolean := coalesce((p_payload->>'include_ready')::boolean, false);
    v_indicator_id uuid;
    v_bucket text := lower(btrim(coalesce(p_payload->>'bucket', 'code3')));
    v_page integer := GREATEST(coalesce((p_payload->>'page')::integer, 1), 1);
    v_page_size integer := LEAST(GREATEST(coalesce((p_payload->>'page_size')::integer, 20), 1), 100);
    v_offset integer := (v_page - 1) * v_page_size;
    v_start_date date := make_date(v_year, 1, 1);
    v_end_date date := CASE
        WHEN v_window = 'internal_jan_des' THEN make_date(v_year, 12, 31)
        ELSE make_date(v_year, 11, 30)
    END;
    v_total integer := 0;
    v_rows jsonb := '[]'::jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN
        RETURN '{"status":401}'::jsonb;
    END IF;

    BEGIN
        v_indicator_id := (p_payload->>'indicator_id')::uuid;
    EXCEPTION WHEN others THEN
        RETURN '{"status":400,"error":"indicator_id tidak valid."}'::jsonb;
    END;

    WITH matched AS (
        SELECT
            q.id AS quality_record_id,
            q.room_id,
            coalesce(m.name, 'Unit ' || q.room_id::text) AS room_name,
            coalesce(q.record_date, q.period_start, q.created_at::date) AS record_date,
            coalesce(aureka_quality.fn_norm_rm(q.core_data, q.subject_json), '—') AS mrn,
            coalesce(NULLIF(btrim(q.core_data->'form_fields'->>'Nama Pasien'), ''), 'Pasien') AS patient_name,
            coalesce(
                NULLIF(btrim(q.core_data->'form_fields'->>'DPJP'), ''),
                NULLIF(btrim(q.core_data->'form_fields'->>'Dokter'), ''),
                '—'
            ) AS dpjp,
            coalesce(NULLIF(btrim(r.response_label), ''), NULLIF(btrim(r.other_text), ''), NULLIF(btrim(r.raw_value::text), ''), '—') AS raw_answer,
            coalesce(r.review_status, '') AS review_status,
            CASE
                WHEN lower(coalesce(r.review_status, '')) IN ('not_in_master', 'review_required', 'source_code_conflict', 'pending') THEN 'pending'
                WHEN NOT coalesce((r.raw_value->>'eligible')::boolean, true) OR coalesce((r.raw_value->>'denominator_excluded')::boolean, false) THEN 'uncoded'
                WHEN coalesce(r.classified_code, r.response_code) = 1 THEN 'code1'
                WHEN coalesce(r.classified_code, r.response_code) = 2 THEN 'code2'
                WHEN coalesce(r.classified_code, r.response_code) = 3 THEN 'code3'
                WHEN coalesce(NULLIF(btrim(r.response_label), ''), NULLIF(btrim(r.other_text), ''), '') <> '' AND coalesce(r.classified_code, r.response_code) IS NULL THEN 'pending'
                ELSE 'uncoded'
            END AS bucket
        FROM aureka_quality.quality_record_responses r
        JOIN aureka_quality.quality_records q ON q.id = r.record_id
        LEFT JOIN public.master_rooms m ON m.id = q.room_id
        WHERE r.indicator_id = v_indicator_id
          AND q.profile_year = v_year
          AND q.archived_at IS NULL
          AND coalesce((q.core_data->'source_import'->>'exclude_from_profile_year_metrics')::boolean, false) = false
          AND (
              (v_include_ready AND lower(coalesce(q.status, '')) IN ('validated', 'ready'))
              OR (NOT v_include_ready AND lower(coalesce(q.status, '')) = 'validated')
          )
          AND coalesce(q.record_date, q.period_start, q.created_at::date) BETWEEN v_start_date AND v_end_date
          AND (ctx.can_read_all OR q.room_id = ctx.primary_room_id)
    ),
    filtered AS (
        SELECT *
        FROM matched
        WHERE (v_bucket = 'code3' AND bucket = 'code3')
           OR (v_bucket = 'tanpa_code' AND bucket IN ('uncoded', 'pending'))
           OR (v_bucket = 'uncoded' AND bucket = 'uncoded')
           OR (v_bucket = 'pending' AND bucket = 'pending')
    )
    SELECT
        (SELECT count(*) FROM filtered),
        coalesce((
            SELECT jsonb_agg(
                jsonb_build_object(
                    'quality_record_id', f.quality_record_id,
                    'room_id', f.room_id,
                    'room_name', f.room_name,
                    'record_date', f.record_date,
                    'mrn', f.mrn,
                    'patient_name', f.patient_name,
                    'dpjp', f.dpjp,
                    'raw_answer', f.raw_answer,
                    'review_status', f.review_status,
                    'bucket', f.bucket
                ) ORDER BY f.record_date DESC NULLS LAST, f.quality_record_id ASC
            )
            FROM (
                SELECT * FROM filtered
                ORDER BY record_date DESC NULLS LAST, quality_record_id ASC
                LIMIT v_page_size OFFSET v_offset
            ) f
        ), '[]'::jsonb)
    INTO v_total, v_rows;

    RETURN jsonb_build_object(
        'status', 200,
        'page', v_page,
        'page_size', v_page_size,
        'total', v_total,
        'rows', v_rows
    );
END
$fn$;

REVOKE ALL ON FUNCTION aureka_worksheets.rpc_medical_audit_summary(text, jsonb) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_medical_audit_review_save(text, jsonb) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_medical_audit_review_copy_kemenkes(text, jsonb) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_medical_audit_cases(text, jsonb) FROM PUBLIC;

GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_medical_audit_summary(text, jsonb) TO aureka_worksheet_runtime;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_medical_audit_review_save(text, jsonb) TO aureka_worksheet_runtime;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_medical_audit_review_copy_kemenkes(text, jsonb) TO aureka_worksheet_runtime;
GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_medical_audit_cases(text, jsonb) TO aureka_worksheet_runtime;

COMMIT;
