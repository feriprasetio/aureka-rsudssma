-- Quality realcost: catalog-derived table candidate. No source rows, no runtime access.
-- Apply after canonical storage and relations candidates, before cross-group FK reconciliation.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE TABLE aureka_quality."realcost_audits" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "audit_code" text DEFAULT ((('RC-'::text || to_char(now(), 'YYYY'::text)) || '-'::text) || upper(substr(replace((gen_random_uuid())::text, '-'::text, ''::text), 1, 10))) NOT NULL,
    "import_batch_id" uuid,
    "room_id" bigint NOT NULL,
    "patient_index_id" uuid,
    "encounter_ref" text,
    "service_date" date,
    "discharge_date" date,
    "payer_type" text DEFAULT 'Belum diklasifikasikan'::text NOT NULL,
    "cost_center" text DEFAULT ''::text NOT NULL,
    "case_mix_group" text,
    "icd10_code" text,
    "primary_diagnosis" text,
    "claim_amount" numeric(18,2) DEFAULT 0 NOT NULL,
    "total_revenue" numeric(18,2) DEFAULT 0 NOT NULL,
    "total_cost" numeric(18,2) DEFAULT 0 NOT NULL,
    "cost_variance" numeric(18,2),
    "cost_to_revenue_ratio" numeric(10,4),
    "analysis_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "source_row" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "status" text DEFAULT 'draft'::text NOT NULL,
    "review_note" text,
    "created_by" uuid NOT NULL,
    "updated_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "realcost_audits_claim_amount_check" CHECK ((claim_amount >= (0)::numeric)),
    CONSTRAINT "realcost_audits_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'validated'::text, 'reviewed'::text, 'closed'::text, 'archived'::text]))),
    CONSTRAINT "realcost_audits_total_cost_check" CHECK ((total_cost >= (0)::numeric)),
    CONSTRAINT "realcost_audits_total_revenue_check" CHECK ((total_revenue >= (0)::numeric)),
    CONSTRAINT "realcost_audits_pkey" PRIMARY KEY (id),
    CONSTRAINT "realcost_audits_audit_code_key" UNIQUE (audit_code)
);
ALTER TABLE aureka_quality."realcost_audits" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."realcost_audits" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."realcost_audits" FROM PUBLIC;
CREATE TABLE aureka_quality."realcost_cost_items" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "audit_id" uuid NOT NULL,
    "cost_category" text NOT NULL,
    "item_code" text,
    "item_name" text NOT NULL,
    "quantity" numeric(16,4) DEFAULT 1 NOT NULL,
    "unit_name" text DEFAULT 'unit'::text NOT NULL,
    "unit_cost" numeric(18,2) DEFAULT 0 NOT NULL,
    "total_cost" numeric(18,2),
    "source_reference" text,
    "created_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "realcost_cost_items_cost_category_check" CHECK ((cost_category = ANY (ARRAY['SDM'::text, 'OBAT'::text, 'BMHP'::text, 'LABORATORIUM'::text, 'RADIOLOGI'::text, 'KAMAR_OPERASI'::text, 'AKOMODASI'::text, 'ALAT_MEDIS'::text, 'OVERHEAD'::text, 'LAINNYA'::text]))),
    CONSTRAINT "realcost_cost_items_quantity_check" CHECK ((quantity >= (0)::numeric)),
    CONSTRAINT "realcost_cost_items_unit_cost_check" CHECK ((unit_cost >= (0)::numeric)),
    CONSTRAINT "realcost_cost_items_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."realcost_cost_items" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."realcost_cost_items" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."realcost_cost_items" FROM PUBLIC;
CREATE TABLE aureka_quality."realcost_episodes" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "import_id" uuid NOT NULL,
    "source_row" integer NOT NULL,
    "episode_key_hash" text NOT NULL,
    "admission_date" date,
    "discharge_date" date NOT NULL,
    "class_code" text DEFAULT ''::text NOT NULL,
    "inacbg_code" text DEFAULT ''::text NOT NULL,
    "inacbg_description" text DEFAULT ''::text NOT NULL,
    "tariff_inacbg" numeric(20,2) DEFAULT 0 NOT NULL,
    "tarif_rs" numeric(20,2) DEFAULT 0 NOT NULL,
    "total_tarif" numeric(20,2) DEFAULT 0 NOT NULL,
    "tarif_poli_eks" numeric(20,2) DEFAULT 0 NOT NULL,
    "los" numeric(10,2) DEFAULT 0 NOT NULL,
    "icu_indicator" boolean DEFAULT false NOT NULL,
    "icu_los" numeric(10,2) DEFAULT 0 NOT NULL,
    "vent_hour" numeric(10,2) DEFAULT 0 NOT NULL,
    "discharge_status" text DEFAULT ''::text NOT NULL,
    "diagnosis_codes" text[] DEFAULT '{}'::text[] NOT NULL,
    "procedure_codes" text[] DEFAULT '{}'::text[] NOT NULL,
    "cost_components" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "billing_group" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "billing_group_total_tarif_rs" numeric(20,2),
    "source_payload" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "realcost_episodes_billing_group_check" CHECK ((jsonb_typeof(billing_group) = 'object'::text)),
    CONSTRAINT "realcost_episodes_cost_components_check" CHECK ((jsonb_typeof(cost_components) = 'object'::text)),
    CONSTRAINT "realcost_episodes_episode_key_hash_check" CHECK ((episode_key_hash ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT "realcost_episodes_icu_los_check" CHECK ((icu_los >= (0)::numeric)),
    CONSTRAINT "realcost_episodes_los_check" CHECK ((los >= (0)::numeric)),
    CONSTRAINT "realcost_episodes_source_payload_check" CHECK ((jsonb_typeof(source_payload) = 'object'::text)),
    CONSTRAINT "realcost_episodes_source_row_check" CHECK ((source_row > 0)),
    CONSTRAINT "realcost_episodes_vent_hour_check" CHECK ((vent_hour >= (0)::numeric)),
    CONSTRAINT "realcost_episodes_pkey" PRIMARY KEY (id),
    CONSTRAINT "realcost_episodes_import_id_episode_key_hash_key" UNIQUE (import_id, episode_key_hash),
    CONSTRAINT "realcost_episodes_import_id_source_row_key" UNIQUE (import_id, source_row)
);
ALTER TABLE aureka_quality."realcost_episodes" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."realcost_episodes" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."realcost_episodes" FROM PUBLIC;
CREATE TABLE aureka_quality."realcost_import_batches" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint,
    "fiscal_year" integer NOT NULL,
    "source_filename" text NOT NULL,
    "source_bucket" text DEFAULT 'aureka-quality-source-workbooks'::text NOT NULL,
    "source_object_path" text NOT NULL,
    "source_sha256" text,
    "mapping_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "validation_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "status" text DEFAULT 'uploaded'::text NOT NULL,
    "row_count" integer DEFAULT 0 NOT NULL,
    "created_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "realcost_import_batches_fiscal_year_check" CHECK (((fiscal_year >= 2000) AND (fiscal_year <= 2100))),
    CONSTRAINT "realcost_import_batches_row_count_check" CHECK ((row_count >= 0)),
    CONSTRAINT "realcost_import_batches_status_check" CHECK ((status = ANY (ARRAY['uploaded'::text, 'validated'::text, 'importing'::text, 'imported'::text, 'failed'::text, 'archived'::text]))),
    CONSTRAINT "realcost_import_batches_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."realcost_import_batches" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."realcost_import_batches" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."realcost_import_batches" FROM PUBLIC;
CREATE TABLE aureka_quality."realcost_imports" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "source_name" text NOT NULL,
    "source_sheet" text NOT NULL,
    "source_sha256" text NOT NULL,
    "period_start" date,
    "period_end" date,
    "source_rows" integer NOT NULL,
    "imported_rows" integer DEFAULT 0 NOT NULL,
    "status" text DEFAULT 'processing'::text NOT NULL,
    "imported_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "completed_at" timestamp with time zone,
    "failure_note" text DEFAULT ''::text NOT NULL,
    CONSTRAINT "realcost_imports_check" CHECK (((period_end IS NULL) OR (period_start IS NULL) OR (period_end >= period_start))),
    CONSTRAINT "realcost_imports_check1" CHECK ((imported_rows <= source_rows)),
    CONSTRAINT "realcost_imports_imported_rows_check" CHECK ((imported_rows >= 0)),
    CONSTRAINT "realcost_imports_source_rows_check" CHECK ((source_rows >= 0)),
    CONSTRAINT "realcost_imports_source_sha256_check" CHECK ((source_sha256 ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT "realcost_imports_status_check" CHECK ((status = ANY (ARRAY['processing'::text, 'completed'::text, 'failed'::text]))),
    CONSTRAINT "realcost_imports_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."realcost_imports" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."realcost_imports" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."realcost_imports" FROM PUBLIC;
CREATE TABLE aureka_quality."realcost_patient_identity" (
    "episode_id" uuid NOT NULL,
    "patient_name" text,
    "medical_record_number" text,
    "sep_number" text,
    "insurance_number" text,
    "attending_physician" text,
    "coder_id" text,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "realcost_patient_identity_pkey" PRIMARY KEY (episode_id)
);
ALTER TABLE aureka_quality."realcost_patient_identity" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."realcost_patient_identity" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."realcost_patient_identity" FROM PUBLIC;
CREATE TABLE aureka_quality."realcost_revenue_items" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "audit_id" uuid NOT NULL,
    "revenue_category" text NOT NULL,
    "item_name" text NOT NULL,
    "quantity" numeric(16,4) DEFAULT 1 NOT NULL,
    "unit_price" numeric(18,2) DEFAULT 0 NOT NULL,
    "total_revenue" numeric(18,2),
    "source_reference" text,
    "created_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "realcost_revenue_items_quantity_check" CHECK ((quantity >= (0)::numeric)),
    CONSTRAINT "realcost_revenue_items_unit_price_check" CHECK ((unit_price >= (0)::numeric)),
    CONSTRAINT "realcost_revenue_items_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."realcost_revenue_items" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."realcost_revenue_items" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."realcost_revenue_items" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- realcost_audits.cost_variance: generated expression (total_revenue - total_cost)
-- realcost_audits.cost_to_revenue_ratio: generated expression  CASE     WHEN (total_revenue > (0)::numeric) THEN (total_cost / total_revenue)     ELSE NULL::numeric END
-- realcost_audits.created_by: default auth.uid()
-- realcost_audits: realcost_audits_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- realcost_audits: realcost_audits_import_batch_id_fkey FOREIGN KEY (import_batch_id) REFERENCES aureka_quality.realcost_import_batches(id) ON DELETE SET NULL
-- realcost_audits: realcost_audits_patient_index_id_fkey FOREIGN KEY (patient_index_id) REFERENCES aureka_quality.patient_index(patient_id) ON DELETE SET NULL
-- realcost_audits: realcost_audits_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- realcost_audits: realcost_audits_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- realcost_cost_items.total_cost: generated expression round((quantity * unit_cost), 2)
-- realcost_cost_items.created_by: default auth.uid()
-- realcost_cost_items: realcost_cost_items_audit_id_fkey FOREIGN KEY (audit_id) REFERENCES aureka_quality.realcost_audits(id) ON DELETE CASCADE
-- realcost_cost_items: realcost_cost_items_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- realcost_episodes: realcost_episodes_import_id_fkey FOREIGN KEY (import_id) REFERENCES aureka_quality.realcost_imports(id) ON DELETE CASCADE
-- realcost_import_batches.created_by: default auth.uid()
-- realcost_import_batches: realcost_import_batches_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- realcost_import_batches: realcost_import_batches_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- realcost_imports.imported_by: default auth.uid()
-- realcost_imports: realcost_imports_imported_by_fkey FOREIGN KEY (imported_by) REFERENCES auth.users(id)
-- realcost_patient_identity: realcost_patient_identity_episode_id_fkey FOREIGN KEY (episode_id) REFERENCES aureka_quality.realcost_episodes(id) ON DELETE CASCADE
-- realcost_revenue_items.total_revenue: generated expression round((quantity * unit_price), 2)
-- realcost_revenue_items.created_by: default auth.uid()
-- realcost_revenue_items: realcost_revenue_items_audit_id_fkey FOREIGN KEY (audit_id) REFERENCES aureka_quality.realcost_audits(id) ON DELETE CASCADE
-- realcost_revenue_items: realcost_revenue_items_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
