-- Apply atomically after staff_worksheets.sql. The login only receives EXECUTE.
-- No dynamic SQL, client scope, free-form configuration, or clinical rows.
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
    manage := v_role IN ('ADMIN','PMKP');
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
        SELECT p.id,p.room_id,p.profile_year,p.code,m.name AS room,p.unit_name,p.title,p.indicator_type,p.category,
               p.unit_of_measure,p.target_operator,p.target_value,p.target_text,
               p.numerator_definition,p.denominator_definition,p.measurement_grain,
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
            OR v_role IN ('ADMIN','PMKP','MANAGEMENT','KABID','DIREKTUR','DEWAN_PENGAWAS'))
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

CREATE OR REPLACE FUNCTION aureka_worksheets.quality_catalog(p_hash text)
RETURNS jsonb LANGUAGE sql STABLE SECURITY DEFINER
SET search_path=pg_catalog AS $wrapper$
    SELECT aureka_worksheets.quality_catalog(p_hash, NULL::integer);
$wrapper$;

REVOKE ALL ON FUNCTION aureka_worksheets.quality_catalog(text, integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.quality_catalog(text, integer) TO aureka_worksheet_runtime;
REVOKE ALL ON FUNCTION aureka_worksheets.quality_catalog(text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION aureka_worksheets.quality_catalog(text) TO aureka_worksheet_runtime;
