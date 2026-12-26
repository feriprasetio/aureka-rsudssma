-- Run read-only on both catalogs, compare one digest per unit. No records or session metadata.
SELECT room_id, count(*) AS profiles, sum(jsonb_array_length(options_json)) AS choices,
       encode(sha256(convert_to(jsonb_agg(jsonb_build_array(
         profile_year,code,room_id,title,unit_name,indicator_type,category,unit_of_measure,
         target_text,target_operator,target_value,numerator_definition,denominator_definition,
         measurement_grain,schema_json,options_json,version
       ) ORDER BY code COLLATE "C")::text,'UTF8')),'hex') AS checksum
FROM aureka_quality.indicator_profiles
WHERE profile_year=2026 AND is_active AND status='published'
GROUP BY 1 ORDER BY 1;
