-- aureka_private private: catalog-derived table candidate. No source rows, no runtime access.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE SCHEMA IF NOT EXISTS "aureka_private";
REVOKE ALL ON SCHEMA "aureka_private" FROM PUBLIC;
CREATE TABLE "aureka_private"."edge_rate_limit_windows" (
    "user_id" uuid NOT NULL,
    "bucket" text NOT NULL,
    "window_start" timestamp with time zone NOT NULL,
    "hit_count" integer NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "edge_rate_limit_windows_bucket_check" CHECK ((bucket = ANY (ARRAY['tanya'::text, 'document_ingest'::text, 'admin_password_reset'::text]))),
    CONSTRAINT "edge_rate_limit_windows_hit_count_check" CHECK ((hit_count >= 1)),
    CONSTRAINT "edge_rate_limit_windows_pkey" PRIMARY KEY (user_id, bucket)
);
ALTER TABLE "aureka_private"."edge_rate_limit_windows" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_private"."edge_rate_limit_windows" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_private"."edge_rate_limit_windows" FROM PUBLIC;
CREATE TABLE "aureka_private"."episode_diagnosis_read_projection" (
    "record_id" uuid NOT NULL,
    "dob" date,
    "diagnosis_documents" text[] NOT NULL,
    "mrn_normalized" text,
    "is_inpatient" boolean,
    "discharge_present" boolean,
    "los_days" numeric,
    CONSTRAINT "episode_diagnosis_read_projection_pkey" PRIMARY KEY (record_id)
);
ALTER TABLE "aureka_private"."episode_diagnosis_read_projection" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_private"."episode_diagnosis_read_projection" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_private"."episode_diagnosis_read_projection" FROM PUBLIC;
CREATE TABLE "aureka_private"."public_auth_rate_windows" (
    "bucket" text NOT NULL,
    "subject_hash" text NOT NULL,
    "window_start" timestamp with time zone NOT NULL,
    "hit_count" integer NOT NULL,
    CONSTRAINT "public_auth_rate_windows_hit_count_check" CHECK ((hit_count > 0)),
    CONSTRAINT "public_auth_rate_windows_pkey" PRIMARY KEY (bucket, subject_hash)
);
ALTER TABLE "aureka_private"."public_auth_rate_windows" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_private"."public_auth_rate_windows" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_private"."public_auth_rate_windows" FROM PUBLIC;
CREATE TABLE "aureka_private"."quality_domain_reset_backup_rows" (
    "backup_id" uuid NOT NULL,
    "table_name" text NOT NULL,
    "row_number" bigint NOT NULL,
    "row_key" text NOT NULL,
    "row_payload" jsonb NOT NULL,
    "row_checksum" text NOT NULL,
    CONSTRAINT "quality_domain_reset_backup_rows_pkey" PRIMARY KEY (backup_id, table_name, row_number)
);
ALTER TABLE "aureka_private"."quality_domain_reset_backup_rows" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_private"."quality_domain_reset_backup_rows" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_private"."quality_domain_reset_backup_rows" FROM PUBLIC;
CREATE TABLE "aureka_private"."quality_domain_reset_runs" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "status" text NOT NULL,
    "confirmation_label" text NOT NULL,
    "executed_as" text NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "completed_at" timestamp with time zone,
    "total_rows" bigint DEFAULT 0 NOT NULL,
    "summary_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    CONSTRAINT "quality_domain_reset_runs_status_check" CHECK ((status = ANY (ARRAY['backing_up'::text, 'committed'::text, 'restored'::text]))),
    CONSTRAINT "quality_domain_reset_runs_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_private"."quality_domain_reset_runs" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_private"."quality_domain_reset_runs" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_private"."quality_domain_reset_runs" FROM PUBLIC;
CREATE TABLE "aureka_private"."quality_domain_reset_table_manifest" (
    "backup_id" uuid NOT NULL,
    "table_name" text NOT NULL,
    "row_count" bigint NOT NULL,
    "rows_checksum" text NOT NULL,
    CONSTRAINT "quality_domain_reset_table_manifest_pkey" PRIMARY KEY (backup_id, table_name)
);
ALTER TABLE "aureka_private"."quality_domain_reset_table_manifest" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_private"."quality_domain_reset_table_manifest" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_private"."quality_domain_reset_table_manifest" FROM PUBLIC;
CREATE TABLE "aureka_private"."quality_import_summary_jobs" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "owner_id" uuid NOT NULL,
    "request_id" uuid NOT NULL,
    "room_id" bigint NOT NULL,
    "profile_year" integer NOT NULL,
    "status" text DEFAULT 'queued'::text NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "finished_at" timestamp with time zone,
    "result" jsonb,
    CONSTRAINT "quality_import_summary_jobs_check" CHECK ((((status = 'queued'::text) AND (finished_at IS NULL) AND (result IS NULL)) OR ((status = 'completed'::text) AND (finished_at IS NOT NULL) AND (result IS NOT NULL)) OR ((status = ANY (ARRAY['failed'::text, 'cancelled'::text])) AND (finished_at IS NOT NULL) AND (result IS NULL)))),
    CONSTRAINT "quality_import_summary_jobs_profile_year_check" CHECK (((profile_year >= 2000) AND (profile_year <= 2100))),
    CONSTRAINT "quality_import_summary_jobs_room_id_check" CHECK ((room_id > 0)),
    CONSTRAINT "quality_import_summary_jobs_status_check" CHECK ((status = ANY (ARRAY['queued'::text, 'completed'::text, 'failed'::text, 'cancelled'::text]))),
    CONSTRAINT "quality_import_summary_jobs_pkey" PRIMARY KEY (id),
    CONSTRAINT "quality_import_summary_jobs_owner_id_request_id_key" UNIQUE (owner_id, request_id)
);
ALTER TABLE "aureka_private"."quality_import_summary_jobs" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_private"."quality_import_summary_jobs" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_private"."quality_import_summary_jobs" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- edge_rate_limit_windows: edge_rate_limit_windows_user_id_fkey FOREIGN KEY (user_id) REFERENCES auth.users(id) ON DELETE CASCADE
-- episode_diagnosis_read_projection: episode_diagnosis_read_projection_record_id_fkey FOREIGN KEY (record_id) REFERENCES aureka_quality.quality_records(id) ON DELETE CASCADE
-- quality_domain_reset_backup_rows: quality_domain_reset_backup_rows_backup_id_fkey FOREIGN KEY (backup_id) REFERENCES aureka_private.quality_domain_reset_runs(id) ON DELETE RESTRICT
-- quality_domain_reset_table_manifest: quality_domain_reset_table_manifest_backup_id_fkey FOREIGN KEY (backup_id) REFERENCES aureka_private.quality_domain_reset_runs(id) ON DELETE RESTRICT
