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
SET search_path = pg_catalog, pg_temp
SET row_security = on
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
      AND s.expires_at > pg_catalog.now()
    LIMIT 1;

    IF v_user_id IS NULL THEN
        RETURN pg_catalog.jsonb_build_object('status', 401, 'error', 'unauthorized');
    END IF;

    IF p_payload IS NULL OR pg_catalog.jsonb_typeof(p_payload) <> 'object' THEN
        RETURN pg_catalog.jsonb_build_object('status', 400, 'error', 'invalid_payload');
    END IF;

    v_summary := pg_catalog.btrim(coalesce(p_payload->>'a1_title', ''));
    v_date_text := pg_catalog.btrim(coalesce(p_payload->>'a2_date', ''));
    v_time_text := pg_catalog.btrim(coalesce(p_payload->>'a3_time', ''));
    v_unit_name := pg_catalog.btrim(coalesce(p_payload->>'a4_location', ''));
    v_incident_type := pg_catalog.btrim(coalesce(p_payload->>'a8_incident_type', ''));

    IF v_summary = '' OR v_date_text = '' OR v_unit_name = '' THEN
        RETURN pg_catalog.jsonb_build_object('status', 400, 'error', 'missing_required_fields');
    END IF;

    BEGIN
        v_incident_date := v_date_text::date;
    EXCEPTION WHEN others THEN
        RETURN pg_catalog.jsonb_build_object('status', 400, 'error', 'invalid_incident_date');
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
        pg_catalog.now()
    )
    RETURNING id, incident_code INTO v_id, v_code;

    RETURN pg_catalog.jsonb_build_object(
        'status', 200,
        'id', v_id,
        'incident_code', v_code
    );
END;
$$;

CREATE OR REPLACE FUNCTION aureka_patient_safety.list_incidents(
    p_session_digest text
)
RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
SET row_security = on
AS $$
DECLARE
    v_user_id uuid;
    v_role text;
    v_primary_room_id bigint;
    v_is_privileged boolean := false;
    v_rows jsonb;
BEGIN
    SELECT s.user_id,
           pg_catalog.upper(pg_catalog.btrim(coalesce(r.code, ''))),
           p.primary_room_id
    INTO v_user_id, v_role, v_primary_room_id
    FROM aureka_system.native_auth_sessions s
    JOIN aureka_system.user_profiles p
      ON p.user_id = s.user_id
     AND p.is_active
     AND p.deactivated_at IS NULL
    JOIN aureka_system.app_roles r
      ON r.id = p.role_id
     AND r.is_active
    WHERE s.token_digest = p_session_digest
      AND s.revoked_at IS NULL
      AND s.expires_at > pg_catalog.now()
    LIMIT 1;

    IF v_user_id IS NULL THEN
        RETURN pg_catalog.jsonb_build_object('status', 401, 'error', 'unauthorized');
    END IF;

    v_is_privileged := v_role IN ('SUPER_ADMIN', 'SUPERADMIN', 'ADMIN', 'PMKP', 'PATIENT_SAFETY');

    SELECT coalesce(
        pg_catalog.jsonb_agg(
            pg_catalog.jsonb_build_object(
                'id', i.id,
                'incident_code', i.incident_code,
                'incident_date', coalesce(pg_catalog.to_char(i.incident_date, 'YYYY-MM-DD'), ''),
                'unit_name', i.unit_name,
                'incident_type', i.incident_type,
                'summary', i.summary,
                'status', i.status
            )
            ORDER BY i.incident_date DESC NULLS LAST, i.submitted_at DESC NULLS LAST, i.created_at DESC
        ),
        '[]'::jsonb
    )
    INTO v_rows
    FROM aureka_patient_safety.incidents i
    WHERE v_is_privileged
       OR i.created_by = v_user_id
       OR (
           i.room_id IS NOT NULL
           AND (
               i.room_id = v_primary_room_id
               OR EXISTS (
                   SELECT 1
                   FROM aureka_system.user_room_assignments ura
                   WHERE ura.user_id = v_user_id
                     AND ura.room_id = i.room_id
                     AND ura.is_active
               )
           )
       );

    RETURN pg_catalog.jsonb_build_object(
        'status', 200,
        'incidents', v_rows
    );
END;
$$;

REVOKE ALL ON FUNCTION aureka_patient_safety.submit_incident_report(text, jsonb) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_patient_safety.list_incidents(text) FROM PUBLIC;

COMMIT;
