-- Native verified evidence projection. Requires encounter_query_dependencies_candidate.sql.
BEGIN;
CREATE VIEW aureka_quality.historical_verified_evidence WITH (security_invoker=true,security_barrier=true) AS
 SELECT c.id,
    c.room_id,
    c.profile_year,
    c.status,
    c.episode_state,
    c.dpjp_state,
        CASE
            WHEN c.episode_state = 'source_unique'::text AND e.patient_id = c.patient_index_id AND e.admission_day = c.admission_day AND e.discharge_day = c.discharge_day THEN e.episode_id
            ELSE NULL::uuid
        END AS episode_id,
        CASE
            WHEN c.dpjp_state = 'source_exact'::text AND a.staff_id = c.staff_id AND a.source_key_hash = c.dpjp_hash THEN a.staff_id
            ELSE NULL::uuid
        END AS historical_staff_id,
    c.admission_day,
    c.discharge_day
   FROM aureka_quality.historical_record_candidates c
     LEFT JOIN aureka_quality.historical_episode_evidence e ON e.record_id = c.id
     LEFT JOIN aureka_quality.historical_dpjp_evidence a ON a.record_id = c.id;
REVOKE ALL ON aureka_quality.historical_verified_evidence FROM PUBLIC;
COMMIT;
