-- Independent Neon PostgreSQL RPCs for Budaya Keselamatan Pasien & Kesejahteraan Staf.
-- Uses existing aureka_patient_safety.culture_responses table with zero external dependencies.
-- Recap access is strictly enforced for SUPER_ADMIN / SUPERADMIN / ADMIN sessions at the DB layer.
BEGIN;

CREATE OR REPLACE FUNCTION aureka_patient_safety.submit_culture_response(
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
    v_period text;
    v_unit text;
    v_profession text;
    v_hospital_tenure text;
    v_unit_tenure text;
    v_shift text;
    v_role text;
    v_contact text;
    v_identity_mode text;
    v_answers jsonb;
    v_count integer;
    v_code text;
    v_id uuid;
BEGIN
    SELECT s.user_id,
           pg_catalog.upper(pg_catalog.btrim(coalesce(r.code, '')))
    INTO v_user_id, v_role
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

    IF p_payload IS NULL OR pg_catalog.jsonb_typeof(p_payload) <> 'object' THEN
        RETURN pg_catalog.jsonb_build_object('status', 400, 'error', 'invalid_payload');
    END IF;

    v_period := coalesce(nullif(pg_catalog.btrim(p_payload->>'survey_period'), ''), '2026');
    v_unit := pg_catalog.btrim(coalesce(p_payload->>'unit_name', ''));
    v_profession := pg_catalog.btrim(coalesce(p_payload->>'profession_group', ''));
    v_hospital_tenure := pg_catalog.btrim(coalesce(p_payload->>'hospital_tenure', ''));
    v_unit_tenure := pg_catalog.btrim(coalesce(p_payload->>'unit_tenure', ''));
    v_shift := pg_catalog.btrim(coalesce(p_payload->>'shift_pattern', ''));
    -- Never trust client-supplied primary_role; always use server-resolved role from user_profiles + app_roles.
    v_contact := pg_catalog.btrim(coalesce(p_payload->>'direct_patient_contact', ''));
    v_identity_mode := coalesce(nullif(pg_catalog.btrim(p_payload->>'identity_mode'), ''), 'anonymous');
    v_answers := coalesce(p_payload->'answers', '{}'::jsonb);

    IF v_unit = '' OR v_profession = '' OR pg_catalog.jsonb_typeof(v_answers) <> 'object' THEN
        RETURN pg_catalog.jsonb_build_object('status', 400, 'error', 'missing_required_fields');
    END IF;

    IF v_identity_mode NOT IN ('anonymous', 'named', 'legacy_anonymous') THEN
        v_identity_mode := 'anonymous';
    END IF;

    SELECT pg_catalog.count(*)::integer INTO v_count FROM pg_catalog.jsonb_object_keys(v_answers);

    INSERT INTO aureka_patient_safety.culture_responses (
        survey_period,
        unit_name,
        profession_group,
        hospital_tenure,
        unit_tenure,
        shift_pattern,
        primary_role,
        direct_patient_contact,
        answers,
        answered_item_count,
        submitted_by_user_id,
        identity_mode
    )
    VALUES (
        v_period,
        v_unit,
        v_profession,
        v_hospital_tenure,
        v_unit_tenure,
        v_shift,
        v_role,
        v_contact,
        v_answers,
        LEAST(GREATEST(v_count, 0), 100),
        v_user_id,
        v_identity_mode
    )
    RETURNING response_id, response_code INTO v_id, v_code;

    RETURN pg_catalog.jsonb_build_object(
        'status', 200,
        'response_id', v_id,
        'response_code', v_code,
        'answered_item_count', v_count
    );
END;
$$;

CREATE OR REPLACE FUNCTION aureka_patient_safety.list_culture_recap(
    p_session_digest text,
    p_period text DEFAULT '2026'
)
RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
SET row_security = on
AS $$
DECLARE
    v_role text;
    v_period text;
    v_rows jsonb;
BEGIN
    SELECT pg_catalog.upper(pg_catalog.btrim(coalesce(r.code, '')))
    INTO v_role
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

    IF v_role IS NULL THEN
        RETURN pg_catalog.jsonb_build_object('status', 401, 'error', 'unauthorized');
    END IF;

    IF v_role NOT IN ('SUPER_ADMIN', 'SUPERADMIN', 'ADMIN') THEN
        RETURN pg_catalog.jsonb_build_object('status', 403, 'error', 'forbidden_superadmin_only');
    END IF;

    v_period := coalesce(nullif(pg_catalog.btrim(p_period), ''), '2026');

    SELECT coalesce(
        pg_catalog.jsonb_agg(
            pg_catalog.jsonb_build_object(
                'response_code', r.response_code,
                'survey_period', r.survey_period,
                'submitted_at', pg_catalog.to_char(r.submitted_at AT TIME ZONE 'Asia/Jakarta', 'YYYY-MM-DD HH24:MI'),
                'unit_name', r.unit_name,
                'profession_group', r.profession_group,
                'hospital_tenure', r.hospital_tenure,
                'unit_tenure', r.unit_tenure,
                'shift_pattern', r.shift_pattern,
                'primary_role', r.primary_role,
                'direct_patient_contact', r.direct_patient_contact,
                'answered_item_count', r.answered_item_count,
                'answers', r.answers
            )
            ORDER BY r.submitted_at DESC
        ),
        '[]'::jsonb
    )
    INTO v_rows
    FROM aureka_patient_safety.culture_responses r
    WHERE r.survey_period = v_period;

    RETURN pg_catalog.jsonb_build_object(
        'status', 200,
        'survey_period', v_period,
        'responses', v_rows
    );
END;
$$;

REVOKE ALL ON FUNCTION aureka_patient_safety.submit_culture_response(text, jsonb) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_patient_safety.list_culture_recap(text, text) FROM PUBLIC;

COMMIT;
