-- aureka_risk risk: catalog-derived table candidate. No source rows, no runtime access.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE SCHEMA IF NOT EXISTS "aureka_risk";
REVOKE ALL ON SCHEMA "aureka_risk" FROM PUBLIC;
CREATE TABLE "aureka_risk"."fmea_analyses" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "fmea_code" text DEFAULT ((('HFMEA-'::text || to_char(now(), 'YYYY'::text)) || '-'::text) || upper(substr(replace((gen_random_uuid())::text, '-'::text, ''::text), 1, 8))) NOT NULL,
    "risk_register_id" uuid,
    "unit_name" text NOT NULL,
    "process_name" text DEFAULT ''::text NOT NULL,
    "failure_mode" text NOT NULL,
    "failure_effect" text DEFAULT ''::text NOT NULL,
    "causes" text DEFAULT ''::text NOT NULL,
    "existing_controls" text DEFAULT ''::text NOT NULL,
    "severity" smallint DEFAULT 3 NOT NULL,
    "occurrence" smallint DEFAULT 3 NOT NULL,
    "detection" smallint DEFAULT 3 NOT NULL,
    "rpn" smallint DEFAULT 27 NOT NULL,
    "priority" text DEFAULT 'Sedang'::text NOT NULL,
    "action_plan" text DEFAULT ''::text NOT NULL,
    "owner_name" text DEFAULT ''::text NOT NULL,
    "target_date" date,
    "status" text DEFAULT 'Open'::text NOT NULL,
    "created_by" uuid NOT NULL,
    "updated_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    "source_sheet" text,
    "source_row_number" integer,
    "source_record_no" text,
    "source_title" text,
    "source_priority_rank" integer,
    "source_rpn" integer,
    "source_data" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "analysis_type" text DEFAULT 'preventive'::text NOT NULL,
    "source_incident_id" uuid,
    "incident_code_snapshot" text DEFAULT ''::text NOT NULL,
    CONSTRAINT "fmea_analyses_analysis_type_check" CHECK ((analysis_type = ANY (ARRAY['preventive'::text, 'reactive'::text]))),
    CONSTRAINT "fmea_analyses_detection_check" CHECK (((detection >= 1) AND (detection <= 5))),
    CONSTRAINT "fmea_analyses_occurrence_check" CHECK (((occurrence >= 1) AND (occurrence <= 5))),
    CONSTRAINT "fmea_analyses_priority_check" CHECK ((priority = ANY (ARRAY['Rendah'::text, 'Sedang'::text, 'Tinggi'::text]))),
    CONSTRAINT "fmea_analyses_rpn_check" CHECK (((rpn >= 1) AND (rpn <= 125))),
    CONSTRAINT "fmea_analyses_severity_check" CHECK (((severity >= 1) AND (severity <= 5))),
    CONSTRAINT "fmea_analyses_status_check" CHECK ((status = ANY (ARRAY['Open'::text, 'In Progress'::text, 'Evaluated'::text, 'Closed'::text]))),
    CONSTRAINT "fmea_analyses_pkey" PRIMARY KEY (id),
    CONSTRAINT "fmea_analyses_fmea_code_key" UNIQUE (fmea_code)
);
ALTER TABLE "aureka_risk"."fmea_analyses" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_risk"."fmea_analyses" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_risk"."fmea_analyses" FROM PUBLIC;
CREATE TABLE "aureka_risk"."mitigation_plan_risks" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "plan_id" uuid NOT NULL,
    "risk_id" uuid NOT NULL,
    "target_likelihood" smallint,
    "target_impact" smallint,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "mitigation_plan_risks_check" CHECK ((((target_likelihood IS NULL) AND (target_impact IS NULL)) OR ((target_likelihood IS NOT NULL) AND (target_impact IS NOT NULL)))),
    CONSTRAINT "mitigation_plan_risks_target_impact_check" CHECK (((target_impact >= 1) AND (target_impact <= 5))),
    CONSTRAINT "mitigation_plan_risks_target_likelihood_check" CHECK (((target_likelihood >= 1) AND (target_likelihood <= 5))),
    CONSTRAINT "mitigation_plan_risks_pkey" PRIMARY KEY (id),
    CONSTRAINT "mitigation_plan_risks_plan_id_risk_id_key" UNIQUE (plan_id, risk_id)
);
ALTER TABLE "aureka_risk"."mitigation_plan_risks" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_risk"."mitigation_plan_risks" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_risk"."mitigation_plan_risks" FROM PUBLIC;
CREATE TABLE "aureka_risk"."mitigation_plans" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "plan_code" text DEFAULT ((('RTP-'::text || to_char(now(), 'YYYY'::text)) || '-'::text) || upper(substr(replace((gen_random_uuid())::text, '-'::text, ''::text), 1, 8))) NOT NULL,
    "title" text NOT NULL,
    "objective" text DEFAULT ''::text NOT NULL,
    "action_plan" text NOT NULL,
    "expected_output" text DEFAULT ''::text NOT NULL,
    "owner_name" text DEFAULT ''::text NOT NULL,
    "owner_room_id" bigint,
    "target_date" date NOT NULL,
    "target_likelihood" smallint,
    "target_impact" smallint,
    "status" text DEFAULT 'draft'::text NOT NULL,
    "created_by" uuid NOT NULL,
    "kabid_approved_by" uuid,
    "kabid_approved_at" timestamp with time zone,
    "director_approved_by" uuid,
    "director_approved_at" timestamp with time zone,
    "board_acknowledged_by" uuid,
    "board_acknowledged_at" timestamp with time zone,
    "last_return_note" text DEFAULT ''::text NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "mitigation_plans_check" CHECK ((((target_likelihood IS NULL) AND (target_impact IS NULL)) OR ((target_likelihood IS NOT NULL) AND (target_impact IS NOT NULL)))),
    CONSTRAINT "mitigation_plans_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'pending_kabid'::text, 'pending_director'::text, 'pending_board'::text, 'approved'::text, 'in_progress'::text, 'evaluated'::text, 'closed'::text, 'returned_unit'::text, 'returned_kabid'::text, 'returned_director'::text]))),
    CONSTRAINT "mitigation_plans_target_impact_check" CHECK (((target_impact >= 1) AND (target_impact <= 5))),
    CONSTRAINT "mitigation_plans_target_likelihood_check" CHECK (((target_likelihood >= 1) AND (target_likelihood <= 5))),
    CONSTRAINT "mitigation_plans_pkey" PRIMARY KEY (id),
    CONSTRAINT "mitigation_plans_plan_code_key" UNIQUE (plan_code)
);
ALTER TABLE "aureka_risk"."mitigation_plans" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_risk"."mitigation_plans" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_risk"."mitigation_plans" FROM PUBLIC;
CREATE TABLE "aureka_risk"."risk_import_reference" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "source_sheet" text NOT NULL,
    "source_row_number" integer NOT NULL,
    "source_record_no" text,
    "source_headers" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "row_data" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "imported_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "risk_import_reference_source_sheet_check" CHECK ((source_sheet = ANY (ARRAY['U'::text, 'Risiko Prioritas'::text]))),
    CONSTRAINT "risk_import_reference_pkey" PRIMARY KEY (id),
    CONSTRAINT "risk_import_reference_source_sheet_source_row_number_key" UNIQUE (source_sheet, source_row_number)
);
ALTER TABLE "aureka_risk"."risk_import_reference" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_risk"."risk_import_reference" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_risk"."risk_import_reference" FROM PUBLIC;
CREATE TABLE "aureka_risk"."risk_register" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "risk_code" text DEFAULT ((('RS-PMKP-'::text || to_char(now(), 'YYYY'::text)) || '-'::text) || upper(substr(replace((gen_random_uuid())::text, '-'::text, ''::text), 1, 8))) NOT NULL,
    "unit_id" bigint,
    "unit_name" text NOT NULL,
    "category" text DEFAULT 'Operasional'::text NOT NULL,
    "objective" text DEFAULT ''::text NOT NULL,
    "risk_event" text NOT NULL,
    "causes" text DEFAULT ''::text NOT NULL,
    "impacts" text DEFAULT ''::text NOT NULL,
    "existing_controls" text DEFAULT ''::text NOT NULL,
    "likelihood" smallint DEFAULT 3 NOT NULL,
    "impact" smallint DEFAULT 3 NOT NULL,
    "risk_score" smallint DEFAULT 13 NOT NULL,
    "risk_level" text DEFAULT 'Sedang'::text NOT NULL,
    "residual_likelihood" smallint,
    "residual_impact" smallint,
    "residual_score" smallint,
    "residual_level" text,
    "owner_name" text DEFAULT ''::text NOT NULL,
    "due_date" date,
    "status" text DEFAULT 'Open'::text NOT NULL,
    "created_by" uuid NOT NULL,
    "updated_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    "source_sheet" text,
    "source_row_number" integer,
    "source_record_no" text,
    "source_risk_code" text,
    "source_risk_score" integer,
    "source_risk_level" text,
    "source_impact_weight" numeric,
    "source_category_missing" boolean DEFAULT false NOT NULL,
    "is_priority" boolean DEFAULT false NOT NULL,
    "priority_rank" integer,
    "source_rtp_activity" text,
    "source_rtp_target_time" text,
    "source_rtp_owner" text,
    "source_rtp_target_score" text,
    "source_data" jsonb DEFAULT '{}'::jsonb NOT NULL,
    CONSTRAINT "risk_register_check" CHECK ((((residual_likelihood IS NULL) AND (residual_impact IS NULL) AND (residual_score IS NULL) AND (residual_level IS NULL)) OR ((residual_likelihood IS NOT NULL) AND (residual_impact IS NOT NULL) AND (residual_score IS NOT NULL) AND (residual_level IS NOT NULL)))),
    CONSTRAINT "risk_register_impact_check" CHECK (((impact >= 1) AND (impact <= 5))),
    CONSTRAINT "risk_register_likelihood_check" CHECK (((likelihood >= 1) AND (likelihood <= 5))),
    CONSTRAINT "risk_register_residual_impact_check" CHECK (((residual_impact >= 1) AND (residual_impact <= 5))),
    CONSTRAINT "risk_register_residual_level_check" CHECK ((residual_level = ANY (ARRAY['Sangat Rendah'::text, 'Rendah'::text, 'Sedang'::text, 'Tinggi'::text, 'Sangat Tinggi'::text]))),
    CONSTRAINT "risk_register_residual_likelihood_check" CHECK (((residual_likelihood >= 1) AND (residual_likelihood <= 5))),
    CONSTRAINT "risk_register_residual_score_check" CHECK (((residual_score >= 1) AND (residual_score <= 25))),
    CONSTRAINT "risk_register_risk_level_check" CHECK ((risk_level = ANY (ARRAY['Sangat Rendah'::text, 'Rendah'::text, 'Sedang'::text, 'Tinggi'::text, 'Sangat Tinggi'::text]))),
    CONSTRAINT "risk_register_risk_score_check" CHECK (((risk_score >= 1) AND (risk_score <= 25))),
    CONSTRAINT "risk_register_status_check" CHECK ((status = ANY (ARRAY['Open'::text, 'In Progress'::text, 'Controlled'::text, 'Accepted'::text]))),
    CONSTRAINT "risk_register_pkey" PRIMARY KEY (id),
    CONSTRAINT "risk_register_risk_code_key" UNIQUE (risk_code)
);
ALTER TABLE "aureka_risk"."risk_register" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_risk"."risk_register" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_risk"."risk_register" FROM PUBLIC;
CREATE TABLE "aureka_risk"."risk_relationships" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "source_risk_id" uuid NOT NULL,
    "target_risk_id" uuid NOT NULL,
    "relationship_type" text NOT NULL,
    "description" text DEFAULT ''::text NOT NULL,
    "created_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "risk_relationships_check" CHECK ((source_risk_id <> target_risk_id)),
    CONSTRAINT "risk_relationships_relationship_type_check" CHECK ((relationship_type = ANY (ARRAY['shared_cause'::text, 'shared_control'::text, 'upstream_dependency'::text, 'downstream_effect'::text, 'reinforcing'::text, 'duplicate'::text]))),
    CONSTRAINT "risk_relationships_pkey" PRIMARY KEY (id),
    CONSTRAINT "risk_relationships_source_risk_id_target_risk_id_relationsh_key" UNIQUE (source_risk_id, target_risk_id, relationship_type)
);
ALTER TABLE "aureka_risk"."risk_relationships" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_risk"."risk_relationships" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_risk"."risk_relationships" FROM PUBLIC;
CREATE TABLE "aureka_risk"."risk_workflow_events" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "plan_id" uuid NOT NULL,
    "from_status" text NOT NULL,
    "to_status" text NOT NULL,
    "action" text NOT NULL,
    "note" text DEFAULT ''::text NOT NULL,
    "actor_id" uuid,
    "actor_name" text DEFAULT ''::text NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "risk_workflow_events_pkey" PRIMARY KEY (id)
);
ALTER TABLE "aureka_risk"."risk_workflow_events" ENABLE ROW LEVEL SECURITY;
ALTER TABLE "aureka_risk"."risk_workflow_events" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON "aureka_risk"."risk_workflow_events" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- fmea_analyses.created_by: default auth.uid()
-- fmea_analyses: fmea_analyses_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- fmea_analyses: fmea_analyses_risk_register_id_fkey FOREIGN KEY (risk_register_id) REFERENCES aureka_risk.risk_register(id) ON DELETE RESTRICT
-- fmea_analyses: fmea_analyses_source_incident_id_fkey FOREIGN KEY (source_incident_id) REFERENCES aureka_patient_safety.incidents(id) ON DELETE SET NULL
-- fmea_analyses: fmea_analyses_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- mitigation_plan_risks: mitigation_plan_risks_plan_id_fkey FOREIGN KEY (plan_id) REFERENCES aureka_risk.mitigation_plans(id) ON DELETE RESTRICT
-- mitigation_plan_risks: mitigation_plan_risks_risk_id_fkey FOREIGN KEY (risk_id) REFERENCES aureka_risk.risk_register(id) ON DELETE RESTRICT
-- mitigation_plans.created_by: default auth.uid()
-- mitigation_plans: mitigation_plans_board_acknowledged_by_fkey FOREIGN KEY (board_acknowledged_by) REFERENCES auth.users(id)
-- mitigation_plans: mitigation_plans_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- mitigation_plans: mitigation_plans_director_approved_by_fkey FOREIGN KEY (director_approved_by) REFERENCES auth.users(id)
-- mitigation_plans: mitigation_plans_kabid_approved_by_fkey FOREIGN KEY (kabid_approved_by) REFERENCES auth.users(id)
-- mitigation_plans: mitigation_plans_owner_room_id_fkey FOREIGN KEY (owner_room_id) REFERENCES master_rooms(id)
-- risk_register.created_by: default auth.uid()
-- risk_register: risk_register_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- risk_register: risk_register_unit_id_fkey FOREIGN KEY (unit_id) REFERENCES master_rooms(id)
-- risk_register: risk_register_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- risk_relationships.created_by: default auth.uid()
-- risk_relationships: risk_relationships_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- risk_relationships: risk_relationships_source_risk_id_fkey FOREIGN KEY (source_risk_id) REFERENCES aureka_risk.risk_register(id) ON DELETE RESTRICT
-- risk_relationships: risk_relationships_target_risk_id_fkey FOREIGN KEY (target_risk_id) REFERENCES aureka_risk.risk_register(id) ON DELETE RESTRICT
-- risk_workflow_events: risk_workflow_events_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id)
-- risk_workflow_events: risk_workflow_events_plan_id_fkey FOREIGN KEY (plan_id) REFERENCES aureka_risk.mitigation_plans(id) ON DELETE RESTRICT
