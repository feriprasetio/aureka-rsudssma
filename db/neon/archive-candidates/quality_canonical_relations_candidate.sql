-- Candidate continuation, after 0001_identity_foundation.sql and quality_canonical_storage_candidate.sql.
-- Catalog-derived definitions only, no source rows. Auth FK target adapted to aureka_auth.auth_users.
-- No runtime grant or policies. Not applied or tested. The history_iso_day expression index and triggers remain pending.
BEGIN;
CREATE TABLE aureka_quality."patient_index" (
    "no_rm" text NOT NULL,
    "nama_pasien" text,
    "nik" text,
    "no_ihs" text,
    "simrs_patient_id" text,
    "tanggal_lahir" date,
    "jenis_kelamin" text,
    "alamat" text,
    "telepon" text,
    "first_seen" date,
    "last_seen" date,
    "total_episode" integer DEFAULT 0 NOT NULL,
    "room_ids" bigint[] DEFAULT '{}'::bigint[] NOT NULL,
    "unit_terakhir" text,
    "diagnosis_terakhir" text,
    "bridging_status" text DEFAULT 'belum_terhubung'::text NOT NULL,
    "bridging_at" timestamp with time zone,
    "bridging_note" text,
    "source" text DEFAULT 'aureka_logbook'::text NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    "patient_id" uuid DEFAULT gen_random_uuid() NOT NULL
);
CREATE TABLE aureka_quality."staff_directory" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "employee_code" text NOT NULL,
    "display_name" text NOT NULL,
    "normalized_name" text NOT NULL,
    "name_prefix" text DEFAULT ''::text NOT NULL,
    "credentials" text DEFAULT ''::text NOT NULL,
    "profession_group" text DEFAULT 'Tenaga pelayanan/pendukung'::text NOT NULL,
    "position_title" text DEFAULT ''::text NOT NULL,
    "source_unit" text DEFAULT ''::text NOT NULL,
    "staff_group" text DEFAULT ''::text NOT NULL,
    "source_sheet" text DEFAULT ''::text NOT NULL,
    "source_year" integer,
    "directory_status" text DEFAULT 'needs_review'::text NOT NULL,
    "review_note" text DEFAULT ''::text NOT NULL,
    "created_by" uuid,
    "updated_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL
);
CREATE TABLE aureka_quality."quality_record_staff_attributions" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "record_id" uuid NOT NULL,
    "staff_id" uuid NOT NULL,
    "field_key" text NOT NULL,
    "attribution_type" text DEFAULT 'related_provider'::text NOT NULL,
    "created_by" uuid,
    "updated_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL
);
ALTER TABLE aureka_quality."indicator_profiles" ALTER COLUMN "id" SET DEFAULT gen_random_uuid();
ALTER TABLE aureka_quality."indicator_profiles" ALTER COLUMN "target_operator" SET DEFAULT '='::text;
ALTER TABLE aureka_quality."indicator_profiles" ALTER COLUMN "measurement_grain" SET DEFAULT 'activity'::text;
ALTER TABLE aureka_quality."indicator_profiles" ALTER COLUMN "schema_json" SET DEFAULT '{}'::jsonb;
ALTER TABLE aureka_quality."indicator_profiles" ALTER COLUMN "options_json" SET DEFAULT '[]'::jsonb;
ALTER TABLE aureka_quality."indicator_profiles" ALTER COLUMN "version" SET DEFAULT 1;
ALTER TABLE aureka_quality."indicator_profiles" ALTER COLUMN "status" SET DEFAULT 'published'::text;
ALTER TABLE aureka_quality."indicator_profiles" ALTER COLUMN "is_active" SET DEFAULT true;
ALTER TABLE aureka_quality."indicator_profiles" ALTER COLUMN "created_at" SET DEFAULT now();
ALTER TABLE aureka_quality."indicator_profiles" ALTER COLUMN "updated_at" SET DEFAULT now();
ALTER TABLE aureka_quality."quality_record_responses" ALTER COLUMN "id" SET DEFAULT gen_random_uuid();
ALTER TABLE aureka_quality."quality_record_responses" ALTER COLUMN "raw_value" SET DEFAULT '{}'::jsonb;
ALTER TABLE aureka_quality."quality_record_responses" ALTER COLUMN "review_status" SET DEFAULT 'not_required'::text;
ALTER TABLE aureka_quality."quality_record_responses" ALTER COLUMN "created_at" SET DEFAULT now();
ALTER TABLE aureka_quality."quality_record_responses" ALTER COLUMN "updated_at" SET DEFAULT now();
ALTER TABLE aureka_quality."quality_records" ALTER COLUMN "id" SET DEFAULT gen_random_uuid();
ALTER TABLE aureka_quality."quality_records" ALTER COLUMN "subject_json" SET DEFAULT '{}'::jsonb;
ALTER TABLE aureka_quality."quality_records" ALTER COLUMN "core_data" SET DEFAULT '{}'::jsonb;
ALTER TABLE aureka_quality."quality_records" ALTER COLUMN "status" SET DEFAULT 'draft'::text;
ALTER TABLE aureka_quality."quality_records" ALTER COLUMN "review_required" SET DEFAULT false;
ALTER TABLE aureka_quality."quality_records" ALTER COLUMN "created_at" SET DEFAULT now();
ALTER TABLE aureka_quality."quality_records" ALTER COLUMN "updated_at" SET DEFAULT now();
ALTER TABLE aureka_quality.quality_record_responses DROP CONSTRAINT quality_record_responses_record_id_fkey;
ALTER TABLE aureka_quality."indicator_profiles" ADD CONSTRAINT "indicator_profiles_measurement_grain_check" CHECK ((measurement_grain = ANY (ARRAY['patient_episode'::text, 'provider_day'::text, 'daily_metric'::text, 'event'::text, 'activity'::text, 'aggregate'::text])));
ALTER TABLE aureka_quality."indicator_profiles" ADD CONSTRAINT "indicator_profiles_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'published'::text, 'retired'::text])));
ALTER TABLE aureka_quality."indicator_profiles" ADD CONSTRAINT "indicator_profiles_profile_year_code_version_key" UNIQUE (profile_year, code, version);
ALTER TABLE aureka_quality."patient_index" ADD CONSTRAINT "patient_index_bridging_status_check" CHECK ((bridging_status = ANY (ARRAY['belum_terhubung'::text, 'menunggu'::text, 'terhubung'::text, 'gagal'::text, 'konflik'::text])));
ALTER TABLE aureka_quality."patient_index" ADD CONSTRAINT "patient_index_jenis_kelamin_check" CHECK (((jenis_kelamin IS NULL) OR (jenis_kelamin = ANY (ARRAY['L'::text, 'P'::text]))));
ALTER TABLE aureka_quality."patient_index" ADD CONSTRAINT "patient_index_nik_check" CHECK (((nik IS NULL) OR (nik ~ '^[0-9]{16}$'::text)));
ALTER TABLE aureka_quality."patient_index" ADD CONSTRAINT "patient_index_no_rm_check" CHECK ((no_rm ~ '^([0-9]{2}-[0-9]{2}-[0-9]{2}|[0-9]{7,12})$'::text));
ALTER TABLE aureka_quality."patient_index" ADD CONSTRAINT "patient_index_pkey" PRIMARY KEY (no_rm);
ALTER TABLE aureka_quality."quality_record_responses" ADD CONSTRAINT "quality_record_responses_classified_code_check" CHECK (((classified_code IS NULL) OR ((classified_code >= 1) AND (classified_code <= 3))));
ALTER TABLE aureka_quality."quality_record_responses" ADD CONSTRAINT "quality_record_responses_response_code_check" CHECK (((response_code IS NULL) OR ((response_code >= 1) AND (response_code <= 3))));
ALTER TABLE aureka_quality."quality_record_responses" ADD CONSTRAINT "quality_record_responses_review_status_check" CHECK ((review_status = ANY (ARRAY['not_required'::text, 'pending'::text, 'classified'::text])));
ALTER TABLE aureka_quality."quality_record_responses" ADD CONSTRAINT "quality_record_responses_record_id_indicator_id_key" UNIQUE (record_id, indicator_id);
ALTER TABLE aureka_quality."quality_record_staff_attributions" ADD CONSTRAINT "quality_record_staff_attributions_attribution_type_check" CHECK ((attribution_type = ANY (ARRAY['responsible_provider'::text, 'reporter'::text, 'involved_person'::text, 'evaluator'::text, 'clinical_team_member'::text, 'related_provider'::text, 'other'::text])));
ALTER TABLE aureka_quality."quality_record_staff_attributions" ADD CONSTRAINT "quality_record_staff_attributions_pkey" PRIMARY KEY (id);
ALTER TABLE aureka_quality."quality_record_staff_attributions" ADD CONSTRAINT "quality_record_staff_attributions_record_id_field_key_key" UNIQUE (record_id, field_key);
ALTER TABLE aureka_quality."quality_records" ADD CONSTRAINT "quality_records_measurement_grain_check" CHECK ((measurement_grain = ANY (ARRAY['patient_episode'::text, 'provider_day'::text, 'daily_metric'::text, 'event'::text, 'activity'::text, 'aggregate'::text])));
ALTER TABLE aureka_quality."quality_records" ADD CONSTRAINT "quality_records_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'ready'::text, 'validated'::text, 'archived'::text, 'reopened'::text])));
ALTER TABLE aureka_quality."staff_directory" ADD CONSTRAINT "staff_directory_directory_status_check" CHECK ((directory_status = ANY (ARRAY['available'::text, 'needs_review'::text, 'inactive'::text])));
ALTER TABLE aureka_quality."staff_directory" ADD CONSTRAINT "staff_directory_pkey" PRIMARY KEY (id);
ALTER TABLE aureka_quality."staff_directory" ADD CONSTRAINT "staff_directory_employee_code_key" UNIQUE (employee_code);
CREATE INDEX aureka_fk_indicator_profiles_created_by_idx ON aureka_quality.indicator_profiles USING btree (created_by);
CREATE INDEX aureka_fk_indicator_profiles_updated_by_idx ON aureka_quality.indicator_profiles USING btree (updated_by);
CREATE INDEX idx_qi_profiles_code ON aureka_quality.indicator_profiles USING btree (profile_year, code);
CREATE INDEX idx_qi_profiles_room_year_active ON aureka_quality.indicator_profiles USING btree (room_id, profile_year, is_active);
CREATE UNIQUE INDEX uq_qi_active_published_profile ON aureka_quality.indicator_profiles USING btree (profile_year, code) WHERE ((is_active = true) AND (status = 'published'::text));
CREATE INDEX patient_index_last_seen_idx ON aureka_quality.patient_index USING btree (last_seen DESC);
CREATE INDEX patient_index_nama_idx ON aureka_quality.patient_index USING btree (lower(nama_pasien));
CREATE UNIQUE INDEX patient_index_patient_id_uidx ON aureka_quality.patient_index USING btree (patient_id);
CREATE INDEX patient_index_room_ids_idx ON aureka_quality.patient_index USING gin (room_ids);
CREATE INDEX aureka_fk_quality_record_responses_classified_by_idx ON aureka_quality.quality_record_responses USING btree (classified_by);
CREATE INDEX idx_qi_responses_indicator ON aureka_quality.quality_record_responses USING btree (indicator_id);
CREATE INDEX idx_qi_responses_pending ON aureka_quality.quality_record_responses USING btree (review_status) WHERE (review_status = 'pending'::text);
CREATE INDEX aureka_fk_quality_record_staff_attributions_created_by_idx ON aureka_quality.quality_record_staff_attributions USING btree (created_by);
CREATE INDEX aureka_fk_quality_record_staff_attributions_updated_by_idx ON aureka_quality.quality_record_staff_attributions USING btree (updated_by);
CREATE INDEX quality_record_staff_attr_record_idx ON aureka_quality.quality_record_staff_attributions USING btree (record_id);
CREATE INDEX quality_record_staff_attr_staff_idx ON aureka_quality.quality_record_staff_attributions USING btree (staff_id, attribution_type);
CREATE INDEX aureka_fk_quality_records_validated_by_idx ON aureka_quality.quality_records USING btree (validated_by);
CREATE INDEX idx_fk_quality_records_1838384e958b ON aureka_quality.quality_records USING btree (patient_index_id);
CREATE INDEX idx_qi_records_date ON aureka_quality.quality_records USING btree (record_date);
CREATE INDEX idx_qi_records_entered_by ON aureka_quality.quality_records USING btree (entered_by);
CREATE INDEX idx_qi_records_room_year_status ON aureka_quality.quality_records USING btree (room_id, profile_year, status);
CREATE INDEX quality_records_grain_created_cursor_idx ON aureka_quality.quality_records USING btree (measurement_grain, created_at DESC, id) INCLUDE (room_id, status);
CREATE INDEX quality_records_patient_index_idx ON aureka_quality.quality_records USING btree (patient_index_id, record_date DESC) WHERE (patient_index_id IS NOT NULL);
CREATE INDEX quality_records_room_year_created_desc_idx ON aureka_quality.quality_records USING btree (room_id, profile_year, created_at DESC);
CREATE INDEX quality_records_room_year_grain_date_idx ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, record_date DESC, created_at DESC) WHERE (archived_at IS NULL);
CREATE INDEX quality_records_warning_scope_idx ON aureka_quality.quality_records USING btree (profile_year, room_id) WHERE ((status <> 'archived'::text) AND (jsonb_typeof(((core_data -> 'source_import'::text) -> 'source_warnings'::text)) = 'array'::text) AND (((core_data -> 'source_import'::text) -> 'source_warnings'::text) <> '[]'::jsonb));
CREATE INDEX quality_records_year_created_id_read_idx ON aureka_quality.quality_records USING btree (profile_year, created_at DESC, id) INCLUDE (room_id, status, review_required);
CREATE INDEX quality_records_year_grain_room_idx ON aureka_quality.quality_records USING btree (profile_year, measurement_grain, room_id) WHERE (archived_at IS NULL);
CREATE INDEX quality_records_year_grain_room_read_idx ON aureka_quality.quality_records USING btree (profile_year, measurement_grain, room_id) INCLUDE (id, status, record_date, period_start, created_at, updated_at) WHERE (archived_at IS NULL);
CREATE INDEX quality_records_year_id_active_cover_idx ON aureka_quality.quality_records USING btree (profile_year, id) INCLUDE (room_id, status, record_date, period_start, measurement_grain) WHERE (archived_at IS NULL);
CREATE UNIQUE INDEX uq_quality_records_ambulance_excel_row ON aureka_quality.quality_records USING btree (room_id, profile_year, subject_key) WHERE ((room_id = 3) AND (subject_key ~~ 'excel-pmkp-ambulance-2026:row:%'::text));
CREATE UNIQUE INDEX uq_quality_records_complaint_excel_row ON aureka_quality.quality_records USING btree (room_id, profile_year, subject_key) WHERE (subject_key ~~ 'excel-pmkp-informasi-pengaduan-2026:row:%'::text);
CREATE UNIQUE INDEX uq_quality_records_gizi_excel_row ON aureka_quality.quality_records USING btree (room_id, profile_year, subject_key) WHERE ((room_id = 7) AND (profile_year = 2026) AND (subject_key ~~ 'excel-pmkp-gizi-2026:row:%'::text));
CREATE UNIQUE INDEX uq_quality_records_ibs_excel_row ON aureka_quality.quality_records USING btree (room_id, profile_year, subject_key) WHERE ((room_id = 4) AND (profile_year = 2026) AND (subject_key ~~ 'excel-pmkp-ibs-2026:row:%'::text));
CREATE UNIQUE INDEX uq_quality_records_icu_excel_source_row ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 14) AND (profile_year = 2026) AND (measurement_grain = 'patient_episode'::text) AND (subject_key ~~ 'excel-pmkp-icu-2026:row:%'::text) AND (status <> 'archived'::text));
CREATE UNIQUE INDEX uq_quality_records_igd_excel_row_2026 ON aureka_quality.quality_records USING btree (room_id, profile_year, subject_key) WHERE ((room_id = 6) AND (profile_year = 2026) AND (subject_key ~~ 'excel-pmkp-igd-2026:%:row:%'::text));
CREATE UNIQUE INDEX uq_quality_records_isolasi_inpatient_excel_source_row ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 24) AND (profile_year = 2026) AND (measurement_grain = 'patient_episode'::text) AND (subject_key ~~ 'excel-pmkp-rawat-inap-isolasi-2026:row:%'::text) AND (status <> 'archived'::text));
CREATE UNIQUE INDEX uq_quality_records_it_excel_source_no ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 2) AND (profile_year = 2026) AND (measurement_grain = 'activity'::text) AND (subject_key ~~ 'excel-pmkp-informatika-teknologi-2026:no:%'::text) AND (status <> 'archived'::text) AND (archived_at IS NULL));
CREATE UNIQUE INDEX uq_quality_records_laboratorium_excel_row ON aureka_quality.quality_records USING btree (room_id, profile_year, subject_key) WHERE ((room_id = 9) AND (profile_year = 2026) AND (subject_key ~~ 'excel-pmkp-laboratorium-2026:row:%'::text));
CREATE UNIQUE INDEX uq_quality_records_nicu_excel_source_row ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 18) AND (profile_year = 2026) AND (measurement_grain = 'patient_episode'::text) AND (subject_key ~~ 'excel-pmkp-nicu-2026:row:%'::text) AND (status <> 'archived'::text));
CREATE UNIQUE INDEX uq_quality_records_nifas_excel_source_row ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 19) AND (profile_year = 2026) AND (measurement_grain = 'patient_episode'::text) AND (subject_key ~~ 'excel-pmkp-nifas-2026:row:%'::text) AND (status <> 'archived'::text));
CREATE UNIQUE INDEX uq_quality_records_outpatient_subject ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 11) AND (measurement_grain = 'provider_day'::text) AND (subject_key IS NOT NULL) AND (status <> 'archived'::text));
CREATE UNIQUE INDEX uq_quality_records_pediatric_inpatient_excel_source_row ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 22) AND (profile_year = 2026) AND (measurement_grain = 'patient_episode'::text) AND (subject_key ~~ 'excel-pmkp-rawat-inap-anak-2026:row:%'::text) AND (status <> 'archived'::text));
CREATE UNIQUE INDEX uq_quality_records_penyakit_dalam_inpatient_excel_source_row ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 25) AND (profile_year = 2026) AND (measurement_grain = 'patient_episode'::text) AND (subject_key ~~ 'excel-pmkp-rawat-inap-penyakit-dalam-2026:row:%'::text) AND (status <> 'archived'::text));
CREATE UNIQUE INDEX uq_quality_records_perinatology_excel_source_row ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 20) AND (profile_year = 2026) AND (measurement_grain = 'patient_episode'::text) AND (subject_key ~~ 'excel-pmkp-perinatologi-2026:row:%'::text) AND (status <> 'archived'::text));
CREATE UNIQUE INDEX uq_quality_records_pharmacy_daily_metric_2026 ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 5) AND (profile_year = 2026) AND (measurement_grain = 'daily_metric'::text) AND (status <> 'archived'::text) AND (subject_key IS NOT NULL));
CREATE UNIQUE INDEX uq_quality_records_ponek_excel_source_row ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 33) AND (profile_year = 2026) AND (measurement_grain = 'patient_episode'::text) AND (subject_key ~~ 'excel-pmkp-ponek-2026:row:%'::text) AND (status <> 'archived'::text));
CREATE UNIQUE INDEX uq_quality_records_rehab_medik_source_row ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 12) AND (measurement_grain = 'patient_episode'::text) AND (subject_key IS NOT NULL) AND (status <> 'archived'::text));
CREATE UNIQUE INDEX uq_quality_records_rekam_medis_excel_source_row ON aureka_quality.quality_records USING btree (room_id, profile_year, subject_key) WHERE ((room_id = 13) AND (profile_year = 2026) AND (subject_key ~~ 'excel-pmkp-rekam-medis-2026:row:%'::text));
CREATE UNIQUE INDEX uq_quality_records_saraf_inpatient_excel_source_row ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 26) AND (profile_year = 2026) AND (measurement_grain = 'patient_episode'::text) AND (subject_key ~~ 'excel-pmkp-rawat-inap-saraf-2026:row:%'::text) AND (status <> 'archived'::text));
CREATE UNIQUE INDEX uq_quality_records_surgical_inpatient_excel_source_row ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 23) AND (profile_year = 2026) AND (measurement_grain = 'patient_episode'::text) AND (subject_key ~~ 'excel-pmkp-rawat-inap-bedah-2026:row:%'::text) AND (status <> 'archived'::text));
CREATE UNIQUE INDEX uq_quality_records_timkordik_excel_source_no ON aureka_quality.quality_records USING btree (room_id, profile_year, measurement_grain, subject_key) WHERE ((room_id = 30) AND (profile_year = 2026) AND (measurement_grain = 'activity'::text) AND (subject_key ~~ 'excel-pmkp-timkordik-2026:no:%'::text) AND (status <> 'archived'::text) AND (archived_at IS NULL));
CREATE INDEX aureka_fk_staff_directory_created_by_idx ON aureka_quality.staff_directory USING btree (created_by);
CREATE INDEX aureka_fk_staff_directory_updated_by_idx ON aureka_quality.staff_directory USING btree (updated_by);
CREATE INDEX staff_directory_group_idx ON aureka_quality.staff_directory USING btree (staff_group, source_year);
CREATE INDEX staff_directory_normalized_name_idx ON aureka_quality.staff_directory USING btree (normalized_name);
CREATE INDEX staff_directory_selection_idx ON aureka_quality.staff_directory USING btree (directory_status, profession_group, display_name);
ALTER TABLE aureka_quality."indicator_profiles" ADD CONSTRAINT "indicator_profiles_created_by_fkey" FOREIGN KEY (created_by) REFERENCES aureka_auth.auth_users(id);
ALTER TABLE aureka_quality."indicator_profiles" ADD CONSTRAINT "indicator_profiles_updated_by_fkey" FOREIGN KEY (updated_by) REFERENCES aureka_auth.auth_users(id);
ALTER TABLE aureka_quality."quality_record_responses" ADD CONSTRAINT "quality_record_responses_classified_by_fkey" FOREIGN KEY (classified_by) REFERENCES aureka_auth.auth_users(id);
ALTER TABLE aureka_quality."quality_record_responses" ADD CONSTRAINT "quality_record_responses_record_id_fkey" FOREIGN KEY (record_id) REFERENCES aureka_quality.quality_records(id) ON DELETE CASCADE;
ALTER TABLE aureka_quality."quality_record_staff_attributions" ADD CONSTRAINT "quality_record_staff_attributions_created_by_fkey" FOREIGN KEY (created_by) REFERENCES aureka_auth.auth_users(id) ON DELETE SET NULL;
ALTER TABLE aureka_quality."quality_record_staff_attributions" ADD CONSTRAINT "quality_record_staff_attributions_record_id_fkey" FOREIGN KEY (record_id) REFERENCES aureka_quality.quality_records(id) ON DELETE CASCADE;
ALTER TABLE aureka_quality."quality_record_staff_attributions" ADD CONSTRAINT "quality_record_staff_attributions_staff_id_fkey" FOREIGN KEY (staff_id) REFERENCES aureka_quality.staff_directory(id) ON DELETE RESTRICT;
ALTER TABLE aureka_quality."quality_record_staff_attributions" ADD CONSTRAINT "quality_record_staff_attributions_updated_by_fkey" FOREIGN KEY (updated_by) REFERENCES aureka_auth.auth_users(id) ON DELETE SET NULL;
ALTER TABLE aureka_quality."quality_records" ADD CONSTRAINT "quality_records_entered_by_fkey" FOREIGN KEY (entered_by) REFERENCES aureka_auth.auth_users(id);
ALTER TABLE aureka_quality."quality_records" ADD CONSTRAINT "quality_records_patient_index_id_fkey" FOREIGN KEY (patient_index_id) REFERENCES aureka_quality.patient_index(patient_id) ON UPDATE CASCADE ON DELETE SET NULL;
ALTER TABLE aureka_quality."quality_records" ADD CONSTRAINT "quality_records_validated_by_fkey" FOREIGN KEY (validated_by) REFERENCES aureka_auth.auth_users(id);
ALTER TABLE aureka_quality."staff_directory" ADD CONSTRAINT "staff_directory_created_by_fkey" FOREIGN KEY (created_by) REFERENCES aureka_auth.auth_users(id) ON DELETE SET NULL;
ALTER TABLE aureka_quality."staff_directory" ADD CONSTRAINT "staff_directory_updated_by_fkey" FOREIGN KEY (updated_by) REFERENCES aureka_auth.auth_users(id) ON DELETE SET NULL;
ALTER TABLE aureka_quality."patient_index" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."patient_index" FORCE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."staff_directory" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."staff_directory" FORCE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_record_staff_attributions" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_record_staff_attributions" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON ALL TABLES IN SCHEMA aureka_quality FROM PUBLIC;
COMMIT;
