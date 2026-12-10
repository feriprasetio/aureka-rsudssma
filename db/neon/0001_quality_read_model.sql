-- First PostgreSQL-only read-model schema. No source/production data is included.
-- Apply as the schema owner in a newly created, authorized database after review.
BEGIN;
CREATE SCHEMA aureka_quality_v1;
REVOKE ALL ON SCHEMA aureka_quality_v1 FROM PUBLIC;
CREATE TABLE aureka_quality_v1.unit (
    room_id bigint PRIMARY KEY CHECK (room_id BETWEEN 1 AND 9007199254740991)
);
CREATE TABLE aureka_quality_v1.indicator_profile (
    id uuid PRIMARY KEY CHECK (id <> '00000000-0000-0000-0000-000000000000'),
    room_id bigint NOT NULL REFERENCES aureka_quality_v1.unit(room_id),
    profile_year integer NOT NULL CHECK (profile_year BETWEEN 2000 AND 2100),
    code text NOT NULL CHECK (octet_length(code) BETWEEN 1 AND 128),
    title text NOT NULL CHECK (octet_length(title) BETWEEN 1 AND 512),
    indicator_type text CHECK (octet_length(indicator_type) <= 128),
    unit_of_measure text CHECK (octet_length(unit_of_measure) <= 128),
    target_operator text CHECK (octet_length(target_operator) <= 128),
    target_value jsonb CHECK (jsonb_typeof(target_value) = 'number'
      OR (jsonb_typeof(target_value) = 'string' AND octet_length(target_value #>> '{}') <= 128)),
    measurement_grain text CHECK (octet_length(measurement_grain) <= 128),
    status text NOT NULL CHECK (status IN ('draft','published','retired')),
    is_active boolean NOT NULL
);
CREATE INDEX quality_profile_room_year_page ON aureka_quality_v1.indicator_profile
    (room_id, profile_year, id) WHERE status = 'published' AND is_active;
CREATE TABLE aureka_quality_v1.month_count (
    room_id bigint NOT NULL REFERENCES aureka_quality_v1.unit(room_id),
    profile_year integer NOT NULL CHECK (profile_year BETWEEN 2000 AND 2100),
    month smallint NOT NULL CHECK (month BETWEEN 1 AND 12),
    measurement_grain text NOT NULL CHECK (octet_length(measurement_grain) BETWEEN 1 AND 64),
    total bigint NOT NULL CHECK (total BETWEEN 0 AND 9007199254740991),
    PRIMARY KEY (room_id,profile_year,month,measurement_grain)
);
CREATE TABLE aureka_quality_v1.reporting_status (
    room_id bigint NOT NULL REFERENCES aureka_quality_v1.unit(room_id),
    profile_year integer NOT NULL CHECK (profile_year BETWEEN 2000 AND 2100),
    month smallint NOT NULL CHECK (month BETWEEN 1 AND 12),
    total bigint NOT NULL CHECK (total BETWEEN 0 AND 9007199254740991),
    latest_report_at timestamptz CHECK (isfinite(latest_report_at)
      AND latest_report_at >= '2000-01-01T00:00:00Z'::timestamptz
      AND latest_report_at < '2101-01-01T00:00:00Z'::timestamptz),
    latest_period date CHECK (isfinite(latest_period)
      AND EXTRACT(YEAR FROM latest_period) = profile_year
      AND EXTRACT(MONTH FROM latest_period) = month),
    PRIMARY KEY (room_id,profile_year,month)
);
-- No role grants here. An application principal receives only SELECT via a
-- separate reviewed grant. Import/ingestion is separate and not implemented.
REVOKE ALL ON ALL TABLES IN SCHEMA aureka_quality_v1 FROM PUBLIC;
ALTER TABLE aureka_quality_v1.unit ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality_v1.unit FORCE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality_v1.indicator_profile ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality_v1.indicator_profile FORCE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality_v1.month_count ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality_v1.month_count FORCE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality_v1.reporting_status ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality_v1.reporting_status FORCE ROW LEVEL SECURITY;
-- Canonical string equality fails closed when the context is absent, empty,
-- invalid, or from another room. Only the trusted server may set this context.
CREATE POLICY quality_profile_read ON aureka_quality_v1.indicator_profile
    FOR SELECT USING (
       room_id::text = current_setting('aureka.verified_room_id', true)
       AND status = 'published' AND is_active
    );
CREATE POLICY quality_count_read ON aureka_quality_v1.month_count
    FOR SELECT USING (room_id::text = current_setting('aureka.verified_room_id', true));
CREATE POLICY quality_reporting_read ON aureka_quality_v1.reporting_status
    FOR SELECT USING (room_id::text = current_setting('aureka.verified_room_id', true));
COMMIT;
