-- Quality imports: catalog-derived table candidate. No source rows, no runtime access.
-- Apply after canonical storage and relations candidates, before cross-group FK reconciliation.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE TABLE aureka_quality."quality_excel_header_mappings" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "profile_year" integer NOT NULL,
    "importer_key" text NOT NULL,
    "target_type" text NOT NULL,
    "target_key" text NOT NULL,
    "target_label" text NOT NULL,
    "source_header" text NOT NULL,
    "occurrence" integer DEFAULT 1 NOT NULL,
    "transform_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "ai_confidence" numeric(5,4),
    "ai_rationale" text,
    "mapping_status" text DEFAULT 'approved'::text NOT NULL,
    "created_by" uuid NOT NULL,
    "updated_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "quality_excel_header_mappings_ai_confidence_check" CHECK (((ai_confidence IS NULL) OR ((ai_confidence >= (0)::numeric) AND (ai_confidence <= (1)::numeric)))),
    CONSTRAINT "quality_excel_header_mappings_importer_key_check" CHECK (((length(btrim(importer_key)) >= 1) AND (length(btrim(importer_key)) <= 80))),
    CONSTRAINT "quality_excel_header_mappings_mapping_status_check" CHECK ((mapping_status = ANY (ARRAY['approved'::text, 'needs_review'::text]))),
    CONSTRAINT "quality_excel_header_mappings_occurrence_check" CHECK (((occurrence >= 1) AND (occurrence <= 20))),
    CONSTRAINT "quality_excel_header_mappings_profile_year_check" CHECK (((profile_year >= 2000) AND (profile_year <= 2100))),
    CONSTRAINT "quality_excel_header_mappings_source_header_check" CHECK (((length(btrim(source_header)) >= 1) AND (length(btrim(source_header)) <= 240))),
    CONSTRAINT "quality_excel_header_mappings_target_key_check" CHECK (((length(btrim(target_key)) >= 1) AND (length(btrim(target_key)) <= 160))),
    CONSTRAINT "quality_excel_header_mappings_target_label_check" CHECK (((length(btrim(target_label)) >= 1) AND (length(btrim(target_label)) <= 240))),
    CONSTRAINT "quality_excel_header_mappings_target_type_check" CHECK ((target_type = ANY (ARRAY['indicator'::text, 'field'::text]))),
    CONSTRAINT "quality_excel_header_mappings_transform_json_check" CHECK ((jsonb_typeof(transform_json) = 'object'::text)),
    CONSTRAINT "quality_excel_header_mappings_pkey" PRIMARY KEY (id),
    CONSTRAINT "quality_excel_header_mappings_room_id_profile_year_importer_key" UNIQUE (room_id, profile_year, importer_key, target_type, target_key)
);
ALTER TABLE aureka_quality."quality_excel_header_mappings" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_excel_header_mappings" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."quality_excel_header_mappings" FROM PUBLIC;
CREATE TABLE aureka_quality."quality_excel_mapping_audit" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "profile_year" integer NOT NULL,
    "importer_key" text NOT NULL,
    "target_type" text NOT NULL,
    "target_key" text NOT NULL,
    "action_type" text NOT NULL,
    "before_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "after_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "decision_note" text,
    "actor_id" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "quality_excel_mapping_audit_action_type_check" CHECK ((action_type = ANY (ARRAY['created'::text, 'updated'::text, 'deleted'::text, 'profile_updated'::text]))),
    CONSTRAINT "quality_excel_mapping_audit_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."quality_excel_mapping_audit" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_excel_mapping_audit" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."quality_excel_mapping_audit" FROM PUBLIC;
CREATE TABLE aureka_quality."quality_excel_profile_audit" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "profile_id" uuid NOT NULL,
    "room_id" bigint NOT NULL,
    "profile_year" integer NOT NULL,
    "indicator_code" text NOT NULL,
    "before_json" jsonb NOT NULL,
    "after_json" jsonb NOT NULL,
    "decision_note" text NOT NULL,
    "actor_id" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "quality_excel_profile_audit_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."quality_excel_profile_audit" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_excel_profile_audit" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."quality_excel_profile_audit" FROM PUBLIC;
CREATE TABLE aureka_quality."quality_import_batch_errors" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "batch_id" uuid NOT NULL,
    "source_sheet" text,
    "source_row" integer,
    "field_key" text,
    "error_code" text NOT NULL,
    "message" text NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "quality_import_batch_errors_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."quality_import_batch_errors" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_import_batch_errors" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."quality_import_batch_errors" FROM PUBLIC;
CREATE TABLE aureka_quality."quality_import_batch_events" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "batch_id" uuid NOT NULL,
    "event_type" text NOT NULL,
    "actor_id" uuid,
    "detail" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "quality_import_batch_events_event_type_check" CHECK ((event_type = ANY (ARRAY['created'::text, 'rows_staged'::text, 'validated'::text, 'committed'::text, 'cancelled'::text]))),
    CONSTRAINT "quality_import_batch_events_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."quality_import_batch_events" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_import_batch_events" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."quality_import_batch_events" FROM PUBLIC;
CREATE TABLE aureka_quality."quality_import_batch_rows" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "batch_id" uuid NOT NULL,
    "source_key" text NOT NULL,
    "source_sheet" text NOT NULL,
    "source_row" integer NOT NULL,
    "row_payload" jsonb NOT NULL,
    "row_checksum" text NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "quality_import_batch_rows_row_checksum_check" CHECK ((row_checksum ~ '^[a-f0-9]{32}$'::text)),
    CONSTRAINT "quality_import_batch_rows_row_payload_check" CHECK ((jsonb_typeof(row_payload) = 'object'::text)),
    CONSTRAINT "quality_import_batch_rows_source_key_check" CHECK ((source_key ~ '^[a-f0-9]{64}$'::text)),
    CONSTRAINT "quality_import_batch_rows_source_row_check" CHECK ((source_row >= 1)),
    CONSTRAINT "quality_import_batch_rows_source_sheet_check" CHECK (((length(btrim(source_sheet)) >= 1) AND (length(btrim(source_sheet)) <= 120))),
    CONSTRAINT "quality_import_batch_rows_pkey" PRIMARY KEY (id),
    CONSTRAINT "quality_import_batch_rows_batch_id_source_key_key" UNIQUE (batch_id, source_key),
    CONSTRAINT "quality_import_batch_rows_batch_id_source_sheet_source_row__key" UNIQUE (batch_id, source_sheet, source_row, source_key)
);
ALTER TABLE aureka_quality."quality_import_batch_rows" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_import_batch_rows" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."quality_import_batch_rows" FROM PUBLIC;
CREATE TABLE aureka_quality."quality_import_batches" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "profile_year" integer NOT NULL,
    "importer_key" text NOT NULL,
    "file_name" text NOT NULL,
    "file_sha256" text NOT NULL,
    "import_mode" text NOT NULL,
    "data_mode" text DEFAULT 'append'::text NOT NULL,
    "expected_rows" integer DEFAULT 0 NOT NULL,
    "profile_payload" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "status" text DEFAULT 'staging'::text NOT NULL,
    "summary_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "error_count" integer DEFAULT 0 NOT NULL,
    "created_by" uuid NOT NULL,
    "committed_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    "committed_at" timestamp with time zone,
    CONSTRAINT "quality_import_batches_data_mode_check" CHECK ((data_mode = ANY (ARRAY['append'::text, 'upsert'::text]))),
    CONSTRAINT "quality_import_batches_error_count_check" CHECK ((error_count >= 0)),
    CONSTRAINT "quality_import_batches_expected_rows_check" CHECK (((expected_rows >= 0) AND (expected_rows <= 10000))),
    CONSTRAINT "quality_import_batches_file_name_check" CHECK (((length(btrim(file_name)) >= 1) AND (length(btrim(file_name)) <= 255))),
    CONSTRAINT "quality_import_batches_file_sha256_check" CHECK ((file_sha256 ~ '^[a-f0-9]{64}$'::text)),
    CONSTRAINT "quality_import_batches_import_mode_check" CHECK ((import_mode = ANY (ARRAY['profiles_and_data'::text, 'profiles_only'::text, 'data_only'::text]))),
    CONSTRAINT "quality_import_batches_importer_key_check" CHECK (((length(btrim(importer_key)) >= 1) AND (length(btrim(importer_key)) <= 80))),
    CONSTRAINT "quality_import_batches_profile_payload_check" CHECK ((jsonb_typeof(profile_payload) = 'array'::text)),
    CONSTRAINT "quality_import_batches_profile_year_check" CHECK (((profile_year >= 2000) AND (profile_year <= 2100))),
    CONSTRAINT "quality_import_batches_status_check" CHECK ((status = ANY (ARRAY['staging'::text, 'validated'::text, 'committed'::text, 'cancelled'::text]))),
    CONSTRAINT "quality_import_batches_summary_json_check" CHECK ((jsonb_typeof(summary_json) = 'object'::text)),
    CONSTRAINT "quality_import_batches_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."quality_import_batches" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_import_batches" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."quality_import_batches" FROM PUBLIC;
CREATE TABLE aureka_quality."quality_import_mapping_audit" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "profile_year" integer NOT NULL,
    "importer_key" text NOT NULL,
    "action_type" text NOT NULL,
    "target_key" text,
    "before_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "after_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "decision_note" text NOT NULL,
    "actor_id" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "quality_import_mapping_audit_action_type_check" CHECK ((action_type = ANY (ARRAY['unit_mapping_saved'::text, 'indicator_profile_import_metadata_updated'::text, 'nara_mapping_suggestions_accepted'::text]))),
    CONSTRAINT "quality_import_mapping_audit_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."quality_import_mapping_audit" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_import_mapping_audit" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."quality_import_mapping_audit" FROM PUBLIC;
CREATE TABLE aureka_quality."quality_import_mappings" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "profile_year" integer NOT NULL,
    "importer_key" text NOT NULL,
    "sheet_name" text DEFAULT 'Logbook'::text NOT NULL,
    "header_row" integer DEFAULT 3 NOT NULL,
    "data_start_row" integer DEFAULT 4 NOT NULL,
    "field_mappings" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "indicator_mappings" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "workbook_name_hint" text,
    "last_ai_provider" text,
    "last_ai_model" text,
    "last_ai_suggested_at" timestamp with time zone,
    "updated_by" uuid,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "quality_import_mappings_check" CHECK ((data_start_row > header_row)),
    CONSTRAINT "quality_import_mappings_data_start_row_check" CHECK (((data_start_row >= 2) AND (data_start_row <= 101))),
    CONSTRAINT "quality_import_mappings_field_mappings_check" CHECK ((jsonb_typeof(field_mappings) = 'object'::text)),
    CONSTRAINT "quality_import_mappings_header_row_check" CHECK (((header_row >= 1) AND (header_row <= 100))),
    CONSTRAINT "quality_import_mappings_importer_key_check" CHECK (((length(btrim(importer_key)) >= 2) AND (length(btrim(importer_key)) <= 64))),
    CONSTRAINT "quality_import_mappings_indicator_mappings_check" CHECK ((jsonb_typeof(indicator_mappings) = 'object'::text)),
    CONSTRAINT "quality_import_mappings_profile_year_check" CHECK (((profile_year >= 2000) AND (profile_year <= 2100))),
    CONSTRAINT "quality_import_mappings_sheet_name_check" CHECK (((length(btrim(sheet_name)) >= 1) AND (length(btrim(sheet_name)) <= 128))),
    CONSTRAINT "quality_import_mappings_pkey" PRIMARY KEY (id),
    CONSTRAINT "quality_import_mappings_room_id_profile_year_importer_key_key" UNIQUE (room_id, profile_year, importer_key)
);
ALTER TABLE aureka_quality."quality_import_mappings" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_import_mappings" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."quality_import_mappings" FROM PUBLIC;
CREATE TABLE aureka_quality."quality_import_source_rows" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "profile_year" integer NOT NULL,
    "importer_key" text NOT NULL,
    "source_key" text NOT NULL,
    "source_sheet" text NOT NULL,
    "source_row" integer NOT NULL,
    "file_sha256" text NOT NULL,
    "record_id" uuid,
    "batch_id" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "quality_import_source_rows_file_sha256_check" CHECK ((file_sha256 ~ '^[a-f0-9]{64}$'::text)),
    CONSTRAINT "quality_import_source_rows_profile_year_check" CHECK (((profile_year >= 2000) AND (profile_year <= 2100))),
    CONSTRAINT "quality_import_source_rows_source_key_check" CHECK ((source_key ~ '^[a-f0-9]{64}$'::text)),
    CONSTRAINT "quality_import_source_rows_pkey" PRIMARY KEY (id),
    CONSTRAINT "quality_import_source_rows_room_id_profile_year_importer_ke_key" UNIQUE (room_id, profile_year, importer_key, source_key)
);
ALTER TABLE aureka_quality."quality_import_source_rows" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."quality_import_source_rows" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."quality_import_source_rows" FROM PUBLIC;
CREATE TABLE aureka_quality."unified_import_receipts" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "actor_id" uuid NOT NULL,
    "module_key" text NOT NULL,
    "profile_year" integer NOT NULL,
    "file_sha256" text NOT NULL,
    "payload_sha256" text NOT NULL,
    "expected_rows" integer NOT NULL,
    "inserted_rows" integer NOT NULL,
    "updated_rows" integer NOT NULL,
    "unchanged_rows" integer NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "unified_import_receipts_check" CHECK ((expected_rows = ((inserted_rows + updated_rows) + unchanged_rows))),
    CONSTRAINT "unified_import_receipts_expected_rows_check" CHECK (((expected_rows >= 1) AND (expected_rows <= 5000))),
    CONSTRAINT "unified_import_receipts_file_sha256_check" CHECK ((file_sha256 ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT "unified_import_receipts_inserted_rows_check" CHECK ((inserted_rows >= 0)),
    CONSTRAINT "unified_import_receipts_module_key_check" CHECK ((module_key = 'spm'::text)),
    CONSTRAINT "unified_import_receipts_payload_sha256_check" CHECK ((payload_sha256 ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT "unified_import_receipts_profile_year_check" CHECK (((profile_year >= 1900) AND (profile_year <= 2200))),
    CONSTRAINT "unified_import_receipts_unchanged_rows_check" CHECK ((unchanged_rows >= 0)),
    CONSTRAINT "unified_import_receipts_updated_rows_check" CHECK ((updated_rows >= 0)),
    CONSTRAINT "unified_import_receipts_pkey" PRIMARY KEY (id),
    CONSTRAINT "unified_import_receipts_actor_id_module_key_profile_year_fi_key" UNIQUE (actor_id, module_key, profile_year, file_sha256, payload_sha256)
);
ALTER TABLE aureka_quality."unified_import_receipts" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."unified_import_receipts" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."unified_import_receipts" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- quality_excel_header_mappings: quality_excel_header_mappings_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- quality_excel_header_mappings: quality_excel_header_mappings_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE CASCADE
-- quality_excel_header_mappings: quality_excel_header_mappings_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- quality_excel_mapping_audit: quality_excel_mapping_audit_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id)
-- quality_excel_mapping_audit: quality_excel_mapping_audit_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id)
-- quality_excel_profile_audit: quality_excel_profile_audit_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id)
-- quality_excel_profile_audit: quality_excel_profile_audit_profile_id_fkey FOREIGN KEY (profile_id) REFERENCES aureka_quality.indicator_profiles(id) ON DELETE CASCADE
-- quality_excel_profile_audit: quality_excel_profile_audit_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id)
-- quality_import_batch_errors: quality_import_batch_errors_batch_id_fkey FOREIGN KEY (batch_id) REFERENCES aureka_quality.quality_import_batches(id) ON DELETE CASCADE
-- quality_import_batch_events: quality_import_batch_events_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id) ON DELETE SET NULL
-- quality_import_batch_events: quality_import_batch_events_batch_id_fkey FOREIGN KEY (batch_id) REFERENCES aureka_quality.quality_import_batches(id) ON DELETE CASCADE
-- quality_import_batch_rows: quality_import_batch_rows_batch_id_fkey FOREIGN KEY (batch_id) REFERENCES aureka_quality.quality_import_batches(id) ON DELETE CASCADE
-- quality_import_batches: quality_import_batches_committed_by_fkey FOREIGN KEY (committed_by) REFERENCES auth.users(id) ON DELETE SET NULL
-- quality_import_batches: quality_import_batches_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id) ON DELETE RESTRICT
-- quality_import_batches: quality_import_batches_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- quality_import_mapping_audit: quality_import_mapping_audit_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id)
-- quality_import_mapping_audit: quality_import_mapping_audit_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id)
-- quality_import_mappings: quality_import_mappings_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE CASCADE
-- quality_import_mappings: quality_import_mappings_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- quality_import_source_rows: quality_import_source_rows_batch_id_fkey FOREIGN KEY (batch_id) REFERENCES aureka_quality.quality_import_batches(id) ON DELETE RESTRICT
-- quality_import_source_rows: quality_import_source_rows_record_id_fkey FOREIGN KEY (record_id) REFERENCES aureka_quality.quality_records(id) ON DELETE SET NULL
-- quality_import_source_rows: quality_import_source_rows_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- unified_import_receipts: unified_import_receipts_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id)
