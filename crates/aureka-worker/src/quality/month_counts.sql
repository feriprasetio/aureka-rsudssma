SELECT row_to_json(item)::text
FROM (
    SELECT room_id, month, measurement_grain, total
    FROM aureka_quality_v1.month_count
    WHERE room_id = $1 AND profile_year = $2
    ORDER BY month, measurement_grain
    LIMIT 769
) AS item
ORDER BY item.month, item.measurement_grain
