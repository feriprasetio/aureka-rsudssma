-- Independent Neon PostgreSQL RPC for Formulir Laporan Insiden Keselamatan Pasien (IKP).
-- Uses existing aureka_patient_safety.incidents table with session validation.
BEGIN;

CREATE OR REPLACE FUNCTION aureka_patient_safety.submit_incident_report(
    p_session_digest text,
    p_payload jsonb
)
RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog, aureka_patient_safety, aureka_system
AS $$
DECLARE
    v_user_id uuid;
    v_summary text;
    v_date_text text;
    v_time_text text;
    v_incident_date date;
    v_incident_time time without time zone;
    v_unit_name text;
    v_incident_type text;
    v_id uuid;
    v_code text;
BEGIN
    SELECT s.user_id
    INTO v_user_id
    FROM aureka_system.native_auth_sessions s
    WHERE s.token_digest = p_session_digest
      AND s.revoked_at IS NULL
      AND s.expires_at > now()
    LIMIT 1;

    IF v_user_id IS NULL THEN
        RETURN jsonb_build_object('status', 401, 'error', 'unauthorized');
    END IF;

    IF p_payload IS NULL OR jsonb_typeof(p_payload) <> 'object' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'invalid_payload');
    END IF;

    v_summary := btrim(coalesce(p_payload->>'a1_title', ''));
    v_date_text := btrim(coalesce(p_payload->>'a2_date', ''));
    v_time_text := btrim(coalesce(p_payload->>'a3_time', ''));
    v_unit_name := btrim(coalesce(p_payload->>'a4_location', ''));
    v_incident_type := btrim(coalesce(p_payload->>'a8_incident_type', ''));

    IF v_summary = '' OR v_date_text = '' OR v_unit_name = '' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'missing_required_fields');
    END IF;

    BEGIN
        v_incident_date := v_date_text::date;
    EXCEPTION WHEN others THEN
        RETURN jsonb_build_object('status', 400, 'error', 'invalid_incident_date');
    END;

    IF v_time_text <> '' THEN
        BEGIN
            v_incident_time := v_time_text::time;
        EXCEPTION WHEN others THEN
            v_incident_time := NULL;
        END;
    END IF;

    INSERT INTO aureka_patient_safety.incidents (
        incident_date,
        incident_time,
        unit_name,
        incident_type,
        summary,
        status,
        form_data,
        created_by,
        submitted_at
    )
    VALUES (
        v_incident_date,
        v_incident_time,
        v_unit_name,
        v_incident_type,
        v_summary,
        'submitted',
        p_payload,
        v_user_id,
        now()
    )
    RETURNING id, incident_code INTO v_id, v_code;

    RETURN jsonb_build_object(
        'status', 200,
        'id', v_id,
        'incident_code', v_code
    );
END;
$$;

REVOKE ALL ON FUNCTION aureka_patient_safety.submit_incident_report(text, jsonb) FROM PUBLIC;

COMMIT;
