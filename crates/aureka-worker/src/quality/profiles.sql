SELECT row_to_json(profile)::text, profile.id::text
FROM (
    SELECT id, room_id, profile_year, code, title, indicator_type, unit_of_measure,
           target_operator, target_value, measurement_grain, status, is_active
    FROM aureka_quality_v1.indicator_profile
    WHERE room_id = $1 AND profile_year = $2 AND status = 'published' AND is_active
      AND (NULLIF($3::text, '') IS NULL OR id > NULLIF($3::text, '')::uuid)
    ORDER BY id
    LIMIT $4
) AS profile
ORDER BY profile.id
