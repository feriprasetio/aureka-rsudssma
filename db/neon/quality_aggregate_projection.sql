-- Internal migration projection from an authorized, verified data batch.
-- No writes, IDs, raw events, source dependencies, or endpoint registration.
-- $1 selected fields as JSON array; $2 profile year; $3 authorized room ID;
-- $4 optional measurement grain, only for month counts as in the source RPC.
WITH candidate AS MATERIALIZED (
    SELECT r.room_id, r.profile_year, r.measurement_grain, r.status,
           coalesce(r.record_date, r.period_start) AS effective_date,
           coalesce(r.updated_at, r.created_at) AS effective_update
    FROM jsonb_to_recordset($1::jsonb) AS r(
        room_id bigint,
        profile_year integer,
        measurement_grain text,
        status text,
        record_date date,
        period_start date,
        updated_at timestamptz,
        created_at timestamptz,
        archived_at timestamptz
    )
    WHERE r.room_id = $3::bigint AND r.profile_year = $2::integer
      AND r.archived_at IS NULL
      AND r.status <> 'archived'
),
counts AS (
    SELECT room_id, extract(month FROM effective_date)::integer AS month,
           measurement_grain, count(*)::bigint AS total
    FROM candidate
    WHERE $4::text IS NULL OR measurement_grain = $4
    GROUP BY 1, 2, 3
),
reporting AS (
    SELECT room_id, extract(month FROM effective_date)::integer AS month,
           count(*)::bigint AS total, max(effective_update) AS latest_report_at,
           max(effective_date) AS latest_period
    FROM candidate
    WHERE effective_date >= make_date($2, 1, 1)
      AND effective_date < make_date($2 + 1, 1, 1)
    GROUP BY 1, 2
)
SELECT jsonb_build_object(
    'counts', coalesce(
        (SELECT jsonb_agg(to_jsonb(c) ORDER BY room_id, month, measurement_grain) FROM counts c),
        '[]'::jsonb
    ),
    'reporting', coalesce(
        (SELECT jsonb_agg(to_jsonb(r) ORDER BY room_id, month) FROM reporting r),
        '[]'::jsonb
    )
)
