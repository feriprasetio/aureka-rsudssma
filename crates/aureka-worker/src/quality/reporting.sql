SELECT row_to_json(item)::text
FROM (
    SELECT room_id, month, total,
           to_char(latest_report_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS latest_report_at,
           to_char(latest_period,'YYYY-MM-DD') AS latest_period
    FROM aureka_quality_v1.reporting_status
    WHERE room_id = $1 AND profile_year = $2
) AS item
ORDER BY item.month
