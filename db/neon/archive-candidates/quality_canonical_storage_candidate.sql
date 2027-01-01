-- Source-shaped storage candidate; no data, runtime grants, or production application.
-- Explicit imported values, no inferred defaults or automatic source identity remapping.
BEGIN;
CREATE SCHEMA aureka_quality;
REVOKE ALL ON SCHEMA aureka_quality FROM PUBLIC;
CREATE TABLE aureka_quality.indicator_profiles (
    id uuid PRIMARY KEY,
    profile_year integer NOT NULL,
    code text NOT NULL,
    room_id bigint NOT NULL REFERENCES public.master_rooms(id),
    unit_name text NOT NULL,
    title text NOT NULL,
    indicator_type text,
    category text,
    unit_of_measure text,
    target_text text,
    target_operator text NOT NULL,
    target_value numeric,
    numerator_definition text,
    denominator_definition text,
    measurement_grain text NOT NULL,
    schema_json jsonb NOT NULL,
    options_json jsonb NOT NULL,
    version integer NOT NULL,
    status text NOT NULL,
    is_active boolean NOT NULL,
    created_by uuid,
    updated_by uuid,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL
);
CREATE TABLE aureka_quality.quality_records (
    id uuid PRIMARY KEY,
    room_id bigint NOT NULL REFERENCES public.master_rooms(id),
    profile_year integer NOT NULL,
    measurement_grain text NOT NULL,
    record_date date,
    period_start date,
    period_end date,
    subject_key text,
    subject_json jsonb NOT NULL,
    core_data jsonb NOT NULL,
    status text NOT NULL,
    review_required boolean NOT NULL,
    entered_by uuid NOT NULL,
    validated_by uuid,
    validated_at timestamptz,
    archived_at timestamptz,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL,
    validation_note text,
    patient_index_id uuid
);
CREATE TABLE aureka_quality.quality_record_responses (
    id uuid PRIMARY KEY,
    record_id uuid NOT NULL REFERENCES aureka_quality.quality_records(id),
    indicator_id uuid NOT NULL REFERENCES aureka_quality.indicator_profiles(id),
    response_label text,
    response_code smallint,
    raw_value jsonb NOT NULL,
    other_text text,
    review_status text NOT NULL,
    classified_code smallint,
    classification_note text,
    classified_by uuid,
    classified_at timestamptz,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL
);
CREATE INDEX candidate_profiles_scope ON aureka_quality.indicator_profiles(room_id,profile_year,id);
CREATE INDEX candidate_records_scope ON aureka_quality.quality_records(room_id,profile_year,created_at DESC,id);
CREATE INDEX candidate_responses_record ON aureka_quality.quality_record_responses(record_id,indicator_id,id);
CREATE INDEX candidate_responses_indicator ON aureka_quality.quality_record_responses(indicator_id);
ALTER TABLE aureka_quality.indicator_profiles ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.indicator_profiles FORCE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.quality_records ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.quality_records FORCE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.quality_record_responses ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.quality_record_responses FORCE ROW LEVEL SECURITY;
REVOKE ALL ON ALL TABLES IN SCHEMA aureka_quality FROM PUBLIC;
COMMIT;
