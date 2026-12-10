-- aureka_system system_documents: catalog-derived table candidate. No source rows, no runtime access.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE TABLE "aureka_system"."app_settings" (
    "key" text NOT NULL,
    "value_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "description" text,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "app_settings_pkey" PRIMARY KEY (key)
);
ALTER TABLE "aureka_system"."app_settings" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."app_settings" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."app_settings" FROM PUBLIC;
CREATE TABLE "aureka_system"."asset_register" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "asset_code" text NOT NULL,
    "asset_name" text NOT NULL,
    "asset_category" text NOT NULL,
    "owner_room_id" bigint,
    "asset_location" text DEFAULT ''::text NOT NULL,
    "acquisition_date" date,
    "acquisition_cost" numeric(18,2),
    "condition_status" text DEFAULT 'baik'::text NOT NULL,
    "lifecycle_status" text DEFAULT 'active'::text NOT NULL,
    "serial_number" text,
    "source_document_id" uuid,
    "metadata" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "created_by" uuid NOT NULL,
    "updated_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "asset_register_acquisition_cost_check" CHECK (((acquisition_cost IS NULL) OR (acquisition_cost >= (0)::numeric))),
    CONSTRAINT "asset_register_condition_status_check" CHECK ((condition_status = ANY (ARRAY['baik'::text, 'perlu_perbaikan'::text, 'rusak_ringan'::text, 'rusak_berat'::text, 'dihapuskan'::text]))),
    CONSTRAINT "asset_register_lifecycle_status_check" CHECK ((lifecycle_status = ANY (ARRAY['active'::text, 'maintenance'::text, 'disposed'::text, 'lost'::text]))),
    CONSTRAINT "asset_register_pkey" PRIMARY KEY (id),
    CONSTRAINT "asset_register_asset_code_key" UNIQUE (asset_code)
);
ALTER TABLE "aureka_system"."asset_register" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."asset_register" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."asset_register" FROM PUBLIC;
CREATE TABLE "aureka_system"."controlled_document_versions" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "document_id" uuid NOT NULL,
    "version_no" integer NOT NULL,
    "bucket_id" text DEFAULT 'aureka-documents'::text NOT NULL,
    "object_path" text NOT NULL,
    "original_filename" text NOT NULL,
    "mime_type" text NOT NULL,
    "file_size_bytes" bigint,
    "sha256" text,
    "extracted_text" text DEFAULT ''::text NOT NULL,
    "structured_sections" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "ai_analysis" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "analysis_status" text DEFAULT 'queued'::text NOT NULL,
    "analysis_model" text,
    "analysis_error" text,
    "uploaded_by" uuid NOT NULL,
    "uploaded_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "controlled_document_versions_analysis_status_check" CHECK ((analysis_status = ANY (ARRAY['queued'::text, 'processing'::text, 'completed'::text, 'failed'::text, 'manual_review'::text, 'not_required'::text]))),
    CONSTRAINT "controlled_document_versions_bucket_id_check" CHECK ((bucket_id = 'aureka-documents'::text)),
    CONSTRAINT "controlled_document_versions_file_size_bytes_check" CHECK (((file_size_bytes IS NULL) OR (file_size_bytes >= 0))),
    CONSTRAINT "controlled_document_versions_version_no_check" CHECK ((version_no > 0)),
    CONSTRAINT "controlled_document_versions_pkey" PRIMARY KEY (id),
    CONSTRAINT "controlled_document_versions_bucket_id_object_path_key" UNIQUE (bucket_id, object_path),
    CONSTRAINT "controlled_document_versions_document_id_version_no_key" UNIQUE (document_id, version_no)
);
ALTER TABLE "aureka_system"."controlled_document_versions" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."controlled_document_versions" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."controlled_document_versions" FROM PUBLIC;
CREATE TABLE "aureka_system"."controlled_documents" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "document_code" text NOT NULL,
    "title" text NOT NULL,
    "document_type" text NOT NULL,
    "owner_room_id" bigint,
    "description" text DEFAULT ''::text NOT NULL,
    "effective_date" date,
    "review_due_date" date,
    "current_version" integer DEFAULT 0 NOT NULL,
    "status" text DEFAULT 'draft'::text NOT NULL,
    "tags" text[] DEFAULT '{}'::text[] NOT NULL,
    "created_by" uuid NOT NULL,
    "updated_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "controlled_documents_current_version_check" CHECK ((current_version >= 0)),
    CONSTRAINT "controlled_documents_document_type_check" CHECK ((document_type = ANY (ARRAY['SPO'::text, 'SK'::text, 'pedoman'::text, 'panduan'::text, 'kebijakan'::text, 'formulir'::text, 'regulasi'::text, 'legal'::text, 'lainnya'::text]))),
    CONSTRAINT "controlled_documents_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'under_review'::text, 'approved'::text, 'published'::text, 'retired'::text, 'rejected'::text]))),
    CONSTRAINT "controlled_documents_pkey" PRIMARY KEY (id),
    CONSTRAINT "controlled_documents_document_code_key" UNIQUE (document_code)
);
ALTER TABLE "aureka_system"."controlled_documents" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."controlled_documents" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."controlled_documents" FROM PUBLIC;
CREATE TABLE "aureka_system"."document_approval_events" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "request_id" uuid NOT NULL,
    "artifact_id" uuid NOT NULL,
    "previous_status" text NOT NULL,
    "new_status" text NOT NULL,
    "decision_note" text DEFAULT ''::text NOT NULL,
    "actor_id" uuid NOT NULL,
    "actor_role" text NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "document_approval_events_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_system"."document_approval_events" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."document_approval_events" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."document_approval_events" FROM PUBLIC;
CREATE TABLE "aureka_system"."document_approval_requests" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "artifact_id" uuid NOT NULL,
    "approval_step" integer DEFAULT 1 NOT NULL,
    "required_role" text NOT NULL,
    "status" text DEFAULT 'pending'::text NOT NULL,
    "assigned_user_id" uuid,
    "decision_note" text DEFAULT ''::text NOT NULL,
    "decided_by" uuid,
    "decided_at" timestamp with time zone,
    "created_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "document_approval_requests_approval_step_check" CHECK ((approval_step > 0)),
    CONSTRAINT "document_approval_requests_status_check" CHECK ((status = ANY (ARRAY['pending'::text, 'approved'::text, 'rejected'::text, 'returned'::text, 'cancelled'::text]))),
    CONSTRAINT "document_approval_requests_pkey" PRIMARY KEY (id),
    CONSTRAINT "document_approval_requests_artifact_id_approval_step_key" UNIQUE (artifact_id, approval_step)
);
ALTER TABLE "aureka_system"."document_approval_requests" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."document_approval_requests" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."document_approval_requests" FROM PUBLIC;
CREATE TABLE "aureka_system"."document_signature_events" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "signature_id" uuid NOT NULL,
    "event_type" text NOT NULL,
    "note" text DEFAULT ''::text NOT NULL,
    "actor_id" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "document_signature_events_event_type_check" CHECK ((event_type = ANY (ARRAY['created'::text, 'revoked'::text]))),
    CONSTRAINT "document_signature_events_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_system"."document_signature_events" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."document_signature_events" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."document_signature_events" FROM PUBLIC;
CREATE TABLE "aureka_system"."document_signatures" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "artifact_id" uuid NOT NULL,
    "signer_user_id" uuid NOT NULL,
    "signer_display_name" text NOT NULL,
    "signer_role" text NOT NULL,
    "signature_type" text DEFAULT 'AUREKA_APPROVAL_RECORD'::text NOT NULL,
    "signed_file_sha256" text NOT NULL,
    "verification_code" text DEFAULT ('AUR-VERIFY-'::text || upper(substr(replace((gen_random_uuid())::text, '-'::text, ''::text), 1, 24))) NOT NULL,
    "signed_at" timestamp with time zone DEFAULT now() NOT NULL,
    "revoked_at" timestamp with time zone,
    "revoke_reason" text,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "signature_asset_id" uuid,
    CONSTRAINT "document_signatures_signature_type_check" CHECK ((signature_type = 'AUREKA_APPROVAL_RECORD'::text)),
    CONSTRAINT "document_signatures_signed_file_sha256_check" CHECK ((signed_file_sha256 ~ '^[0-9A-Fa-f]{64}$'::text)),
    CONSTRAINT "document_signatures_pkey" PRIMARY KEY (id),
    CONSTRAINT "document_signatures_artifact_id_signer_user_id_key" UNIQUE (artifact_id, signer_user_id),
    CONSTRAINT "document_signatures_verification_code_key" UNIQUE (verification_code)
);
ALTER TABLE "aureka_system"."document_signatures" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."document_signatures" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."document_signatures" FROM PUBLIC;
CREATE TABLE "aureka_system"."legal_signature_asset_events" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "asset_id" uuid NOT NULL,
    "event_type" text NOT NULL,
    "actor_id" uuid,
    "actor_role" text,
    "note" text DEFAULT ''::text NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "legal_signature_asset_events_event_type_check" CHECK ((event_type = ANY (ARRAY['seeded'::text, 'authorized'::text, 'revoked'::text]))),
    CONSTRAINT "legal_signature_asset_events_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_system"."legal_signature_asset_events" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."legal_signature_asset_events" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."legal_signature_asset_events" FROM PUBLIC;
CREATE TABLE "aureka_system"."legal_signature_assets" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "asset_code" text NOT NULL,
    "signer_name" text NOT NULL,
    "signer_position" text NOT NULL,
    "required_role" text NOT NULL,
    "source_file_name" text NOT NULL,
    "source_sha256" text NOT NULL,
    "image_mime_type" text NOT NULL,
    "image_data_base64" text NOT NULL,
    "image_sha256" text NOT NULL,
    "status" text DEFAULT 'pending_authorization'::text NOT NULL,
    "authorized_user_id" uuid,
    "authorized_at" timestamp with time zone,
    "revoked_at" timestamp with time zone,
    "revoke_reason" text,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "legal_signature_assets_check" CHECK ((((status = 'pending_authorization'::text) AND (authorized_user_id IS NULL) AND (authorized_at IS NULL)) OR ((status = 'active'::text) AND (authorized_user_id IS NOT NULL) AND (authorized_at IS NOT NULL)) OR (status = 'revoked'::text))),
    CONSTRAINT "legal_signature_assets_image_mime_type_check" CHECK ((image_mime_type = ANY (ARRAY['image/webp'::text, 'image/png'::text]))),
    CONSTRAINT "legal_signature_assets_image_sha256_check" CHECK ((image_sha256 ~ '^[0-9A-Fa-f]{64}$'::text)),
    CONSTRAINT "legal_signature_assets_required_role_check" CHECK ((required_role = ANY (ARRAY['PMKP'::text, 'DIREKTUR'::text]))),
    CONSTRAINT "legal_signature_assets_source_sha256_check" CHECK ((source_sha256 ~ '^[0-9A-Fa-f]{64}$'::text)),
    CONSTRAINT "legal_signature_assets_status_check" CHECK ((status = ANY (ARRAY['pending_authorization'::text, 'active'::text, 'revoked'::text]))),
    CONSTRAINT "legal_signature_assets_pkey" PRIMARY KEY (id),
    CONSTRAINT "legal_signature_assets_asset_code_key" UNIQUE (asset_code)
);
ALTER TABLE "aureka_system"."legal_signature_assets" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_system"."legal_signature_assets" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_system"."legal_signature_assets" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- asset_register.created_by: default auth.uid()
-- asset_register: asset_register_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- asset_register: asset_register_owner_room_id_fkey FOREIGN KEY (owner_room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- asset_register: asset_register_source_document_id_fkey FOREIGN KEY (source_document_id) REFERENCES aureka_system.controlled_documents(id) ON DELETE SET NULL
-- asset_register: asset_register_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- controlled_document_versions.uploaded_by: default auth.uid()
-- controlled_document_versions: controlled_document_versions_document_id_fkey FOREIGN KEY (document_id) REFERENCES aureka_system.controlled_documents(id) ON DELETE CASCADE
-- controlled_document_versions: controlled_document_versions_uploaded_by_fkey FOREIGN KEY (uploaded_by) REFERENCES auth.users(id)
-- controlled_documents.created_by: default auth.uid()
-- controlled_documents: controlled_documents_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- controlled_documents: controlled_documents_owner_room_id_fkey FOREIGN KEY (owner_room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- controlled_documents: controlled_documents_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- document_approval_events: document_approval_events_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id) ON DELETE RESTRICT
-- document_approval_events: document_approval_events_artifact_id_fkey FOREIGN KEY (artifact_id) REFERENCES aureka_system.generated_artifacts(id) ON DELETE RESTRICT
-- document_approval_events: document_approval_events_request_id_fkey FOREIGN KEY (request_id) REFERENCES aureka_system.document_approval_requests(id) ON DELETE RESTRICT
-- document_approval_requests.created_by: default auth.uid()
-- document_approval_requests: document_approval_requests_artifact_id_fkey FOREIGN KEY (artifact_id) REFERENCES aureka_system.generated_artifacts(id) ON DELETE RESTRICT
-- document_approval_requests: document_approval_requests_assigned_user_id_fkey FOREIGN KEY (assigned_user_id) REFERENCES auth.users(id) ON DELETE SET NULL
-- document_approval_requests: document_approval_requests_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- document_approval_requests: document_approval_requests_decided_by_fkey FOREIGN KEY (decided_by) REFERENCES auth.users(id)
-- document_signature_events: document_signature_events_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id)
-- document_signature_events: document_signature_events_signature_id_fkey FOREIGN KEY (signature_id) REFERENCES aureka_system.document_signatures(id) ON DELETE RESTRICT
-- document_signatures: document_signatures_artifact_id_fkey FOREIGN KEY (artifact_id) REFERENCES aureka_system.generated_artifacts(id) ON DELETE RESTRICT
-- document_signatures: document_signatures_signature_asset_id_fkey FOREIGN KEY (signature_asset_id) REFERENCES aureka_system.legal_signature_assets(id) ON DELETE RESTRICT
-- document_signatures: document_signatures_signer_user_id_fkey FOREIGN KEY (signer_user_id) REFERENCES auth.users(id) ON DELETE RESTRICT
-- legal_signature_asset_events: legal_signature_asset_events_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id) ON DELETE RESTRICT
-- legal_signature_asset_events: legal_signature_asset_events_asset_id_fkey FOREIGN KEY (asset_id) REFERENCES aureka_system.legal_signature_assets(id) ON DELETE RESTRICT
-- legal_signature_assets: legal_signature_assets_authorized_user_id_fkey FOREIGN KEY (authorized_user_id) REFERENCES auth.users(id) ON DELETE RESTRICT
