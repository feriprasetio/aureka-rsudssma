-- Quality oppe_spm: catalog-derived table candidate. No source rows, no runtime access.
-- Apply after canonical storage and relations candidates, before cross-group FK reconciliation.
-- Deferred functions, sequences, triggers, policies and foreign keys are not yet runtime parity.
BEGIN;
CREATE TABLE aureka_quality."oppe_assessment_events" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "assessment_id" uuid NOT NULL,
    "event_type" text NOT NULL,
    "from_status" text,
    "to_status" text NOT NULL,
    "actor_id" uuid,
    "source_records_count" integer DEFAULT 0 NOT NULL,
    "score_snapshot_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "oppe_assessment_events_event_type_check" CHECK ((event_type = ANY (ARRAY['created'::text, 'draft_saved'::text, 'submitted'::text, 'validated'::text, 'reopened'::text, 'archived'::text, 'updated'::text]))),
    CONSTRAINT "oppe_assessment_events_score_snapshot_json_check" CHECK ((jsonb_typeof(score_snapshot_json) = 'object'::text)),
    CONSTRAINT "oppe_assessment_events_source_records_count_check" CHECK ((source_records_count >= 0)),
    CONSTRAINT "oppe_assessment_events_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."oppe_assessment_events" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."oppe_assessment_events" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."oppe_assessment_events" FROM PUBLIC;
CREATE TABLE aureka_quality."oppe_assessments" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "staff_key" text NOT NULL,
    "staff_identifier" text,
    "staff_name" text NOT NULL,
    "profession" text NOT NULL,
    "period_year" integer NOT NULL,
    "period_quarter" smallint NOT NULL,
    "status" text DEFAULT 'draft'::text NOT NULL,
    "behavior_json" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "professionalism_json" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "clinical_snapshot_json" jsonb DEFAULT '[]'::jsonb NOT NULL,
    "score_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "source_records_count" integer DEFAULT 0 NOT NULL,
    "evaluator_name" text DEFAULT ''::text NOT NULL,
    "evaluator_role" text DEFAULT ''::text NOT NULL,
    "assessment_notes" text DEFAULT ''::text NOT NULL,
    "development_plan" text DEFAULT ''::text NOT NULL,
    "submitted_at" timestamp with time zone,
    "validated_by" uuid,
    "validated_at" timestamp with time zone,
    "created_by" uuid NOT NULL,
    "updated_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    "staff_id" uuid,
    CONSTRAINT "oppe_assessments_behavior_json_check" CHECK ((jsonb_typeof(behavior_json) = 'array'::text)),
    CONSTRAINT "oppe_assessments_clinical_snapshot_json_check" CHECK ((jsonb_typeof(clinical_snapshot_json) = 'array'::text)),
    CONSTRAINT "oppe_assessments_period_quarter_check" CHECK (((period_quarter >= 1) AND (period_quarter <= 4))),
    CONSTRAINT "oppe_assessments_period_year_check" CHECK (((period_year >= 2000) AND (period_year <= 2200))),
    CONSTRAINT "oppe_assessments_professionalism_json_check" CHECK ((jsonb_typeof(professionalism_json) = 'array'::text)),
    CONSTRAINT "oppe_assessments_score_json_check" CHECK ((jsonb_typeof(score_json) = 'object'::text)),
    CONSTRAINT "oppe_assessments_source_records_count_check" CHECK ((source_records_count >= 0)),
    CONSTRAINT "oppe_assessments_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'submitted'::text, 'validated'::text, 'reopened'::text, 'archived'::text]))),
    CONSTRAINT "oppe_assessments_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."oppe_assessments" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."oppe_assessments" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."oppe_assessments" FROM PUBLIC;
CREATE TABLE aureka_quality."oppe_fppe_evaluation_events" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "evaluation_id" uuid NOT NULL,
    "event_type" text NOT NULL,
    "from_status" text,
    "to_status" text NOT NULL,
    "actor_id" uuid,
    "summary_snapshot_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "oppe_fppe_evaluation_events_event_type_check" CHECK ((event_type = ANY (ARRAY['created'::text, 'draft_saved'::text, 'submitted'::text, 'validated'::text, 'reopened'::text, 'archived'::text, 'updated'::text]))),
    CONSTRAINT "oppe_fppe_evaluation_events_summary_snapshot_json_check" CHECK ((jsonb_typeof(summary_snapshot_json) = 'object'::text)),
    CONSTRAINT "oppe_fppe_evaluation_events_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."oppe_fppe_evaluation_events" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."oppe_fppe_evaluation_events" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."oppe_fppe_evaluation_events" FROM PUBLIC;
CREATE TABLE aureka_quality."oppe_fppe_evaluations" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "room_id" bigint NOT NULL,
    "staff_id" uuid NOT NULL,
    "staff_code_snapshot" text NOT NULL,
    "staff_name_snapshot" text NOT NULL,
    "profession_snapshot" text DEFAULT ''::text NOT NULL,
    "position_snapshot" text DEFAULT ''::text NOT NULL,
    "unit_snapshot" text DEFAULT ''::text NOT NULL,
    "evaluation_type" text DEFAULT 'initial'::text NOT NULL,
    "trigger_reason" text DEFAULT ''::text NOT NULL,
    "trigger_detail" text DEFAULT ''::text NOT NULL,
    "period_start" date,
    "period_end" date,
    "scope_text" text DEFAULT ''::text NOT NULL,
    "status" text DEFAULT 'draft'::text NOT NULL,
    "form_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "summary_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "review_note" text DEFAULT ''::text NOT NULL,
    "submitted_at" timestamp with time zone,
    "validated_by" uuid,
    "validated_at" timestamp with time zone,
    "created_by" uuid NOT NULL,
    "updated_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "oppe_fppe_evaluations_evaluation_type_check" CHECK ((evaluation_type = ANY (ARRAY['initial'::text, 'triggered'::text]))),
    CONSTRAINT "oppe_fppe_evaluations_form_json_check" CHECK ((jsonb_typeof(form_json) = 'object'::text)),
    CONSTRAINT "oppe_fppe_evaluations_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'submitted'::text, 'validated'::text, 'reopened'::text, 'archived'::text]))),
    CONSTRAINT "oppe_fppe_evaluations_summary_json_check" CHECK ((jsonb_typeof(summary_json) = 'object'::text)),
    CONSTRAINT "oppe_fppe_period_dates_valid" CHECK (((period_start IS NULL) OR (period_end IS NULL) OR (period_end >= period_start))),
    CONSTRAINT "oppe_fppe_evaluations_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."oppe_fppe_evaluations" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."oppe_fppe_evaluations" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."oppe_fppe_evaluations" FROM PUBLIC;
CREATE TABLE aureka_quality."oppe_indicator_rules" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "profile_id" uuid NOT NULL,
    "room_id" bigint NOT NULL,
    "profile_year" integer NOT NULL,
    "is_oppe_eligible" boolean DEFAULT false NOT NULL,
    "profession_label" text DEFAULT ''::text NOT NULL,
    "responsibility_field" text DEFAULT ''::text NOT NULL,
    "measurement_method" text DEFAULT 'manual_review'::text NOT NULL,
    "minimum_observations" integer DEFAULT 5 NOT NULL,
    "criticality" text DEFAULT 'standard'::text NOT NULL,
    "status" text DEFAULT 'draft'::text NOT NULL,
    "notes" text DEFAULT ''::text NOT NULL,
    "created_by" uuid NOT NULL,
    "updated_by" uuid NOT NULL,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "oppe_indicator_rules_criticality_check" CHECK ((criticality = ANY (ARRAY['standard'::text, 'high'::text, 'critical'::text]))),
    CONSTRAINT "oppe_indicator_rules_measurement_method_check" CHECK ((measurement_method = ANY (ARRAY['numerator_denominator'::text, 'option_response'::text, 'numeric_target'::text, 'manual_review'::text]))),
    CONSTRAINT "oppe_indicator_rules_minimum_observations_check" CHECK (((minimum_observations >= 1) AND (minimum_observations <= 5000))),
    CONSTRAINT "oppe_indicator_rules_profile_year_check" CHECK (((profile_year >= 2000) AND (profile_year <= 2200))),
    CONSTRAINT "oppe_indicator_rules_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'active'::text, 'retired'::text]))),
    CONSTRAINT "oppe_rule_active_requires_configuration" CHECK (((status <> 'active'::text) OR ((is_oppe_eligible = true) AND (length(btrim(profession_label)) > 0) AND (length(btrim(responsibility_field)) > 0)))),
    CONSTRAINT "oppe_indicator_rules_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."oppe_indicator_rules" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."oppe_indicator_rules" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."oppe_indicator_rules" FROM PUBLIC;
CREATE TABLE aureka_quality."spm_audit_log" (
    "id" bigint GENERATED ALWAYS AS IDENTITY NOT NULL,
    "entity_type" text NOT NULL,
    "entity_id" uuid NOT NULL,
    "action" text NOT NULL,
    "before_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "after_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "actor_id" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "spm_audit_log_action_check" CHECK ((action = ANY (ARRAY['INSERT'::text, 'UPDATE'::text]))),
    CONSTRAINT "spm_audit_log_entity_type_check" CHECK ((entity_type = ANY (ARRAY['indicator_config'::text, 'monthly_measurement'::text]))),
    CONSTRAINT "spm_audit_log_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."spm_audit_log" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."spm_audit_log" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."spm_audit_log" FROM PUBLIC;
CREATE TABLE aureka_quality."spm_indicators" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "profile_year" integer NOT NULL,
    "code" text NOT NULL,
    "group_name" text NOT NULL,
    "group_order" integer NOT NULL,
    "indicator_order" integer NOT NULL,
    "title" text NOT NULL,
    "target_operator" text DEFAULT '='::text NOT NULL,
    "target_value" numeric,
    "target_text" text,
    "unit_of_measure" text,
    "numerator_definition" text,
    "denominator_definition" text,
    "owner_room_id" bigint,
    "source_mode" text DEFAULT 'standalone'::text NOT NULL,
    "source_config" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "calculation_config" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "is_active" boolean DEFAULT true NOT NULL,
    "created_by" uuid,
    "updated_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT "spm_indicators_calculation_config_check" CHECK ((jsonb_typeof(calculation_config) = 'object'::text)),
    CONSTRAINT "spm_indicators_code_check" CHECK (((length(btrim(code)) >= 1) AND (length(btrim(code)) <= 24))),
    CONSTRAINT "spm_indicators_group_name_check" CHECK (((length(btrim(group_name)) >= 1) AND (length(btrim(group_name)) <= 160))),
    CONSTRAINT "spm_indicators_group_order_check" CHECK (((group_order >= 1) AND (group_order <= 99))),
    CONSTRAINT "spm_indicators_indicator_order_check" CHECK (((indicator_order >= 1) AND (indicator_order <= 999))),
    CONSTRAINT "spm_indicators_profile_year_check" CHECK (((profile_year >= 1900) AND (profile_year <= 2200))),
    CONSTRAINT "spm_indicators_source_config_check" CHECK ((jsonb_typeof(source_config) = 'object'::text)),
    CONSTRAINT "spm_indicators_source_mode_check" CHECK ((source_mode = ANY (ARRAY['standalone'::text, 'quality_linked'::text, 'quality_denominator_linked'::text]))),
    CONSTRAINT "spm_indicators_title_check" CHECK (((length(btrim(title)) >= 1) AND (length(btrim(title)) <= 500))),
    CONSTRAINT "spm_indicators_pkey" PRIMARY KEY (id),
    CONSTRAINT "spm_indicators_profile_year_code_key" UNIQUE (profile_year, code)
);
ALTER TABLE aureka_quality."spm_indicators" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."spm_indicators" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."spm_indicators" FROM PUBLIC;
CREATE TABLE aureka_quality."spm_monthly_measurements" (
    "id" uuid DEFAULT gen_random_uuid() NOT NULL,
    "indicator_id" uuid NOT NULL,
    "profile_year" integer NOT NULL,
    "period_month" smallint NOT NULL,
    "input_json" jsonb DEFAULT '{}'::jsonb NOT NULL,
    "status" text DEFAULT 'draft'::text NOT NULL,
    "notes" text,
    "entered_by" uuid NOT NULL,
    "updated_by" uuid,
    "created_at" timestamp with time zone DEFAULT now() NOT NULL,
    "updated_at" timestamp with time zone DEFAULT now() NOT NULL,
    "room_id" bigint,
    CONSTRAINT "spm_monthly_measurements_input_json_check" CHECK ((jsonb_typeof(input_json) = 'object'::text)),
    CONSTRAINT "spm_monthly_measurements_period_month_check" CHECK (((period_month >= 1) AND (period_month <= 12))),
    CONSTRAINT "spm_monthly_measurements_profile_year_check" CHECK (((profile_year >= 1900) AND (profile_year <= 2200))),
    CONSTRAINT "spm_monthly_measurements_status_check" CHECK ((status = ANY (ARRAY['draft'::text, 'submitted'::text, 'validated'::text]))),
    CONSTRAINT "spm_monthly_measurements_pkey" PRIMARY KEY (id)
);
ALTER TABLE aureka_quality."spm_monthly_measurements" ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality."spm_monthly_measurements" FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality."spm_monthly_measurements" FROM PUBLIC;
COMMIT;

-- Deferred definitions, not executed by this candidate:
-- oppe_assessment_events: oppe_assessment_events_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id)
-- oppe_assessment_events: oppe_assessment_events_assessment_id_fkey FOREIGN KEY (assessment_id) REFERENCES aureka_quality.oppe_assessments(id) ON DELETE CASCADE
-- oppe_assessments.created_by: default auth.uid()
-- oppe_assessments.updated_by: default auth.uid()
-- oppe_assessments: oppe_assessments_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- oppe_assessments: oppe_assessments_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id)
-- oppe_assessments: oppe_assessments_staff_id_fkey FOREIGN KEY (staff_id) REFERENCES aureka_quality.staff_directory(id) ON DELETE RESTRICT
-- oppe_assessments: oppe_assessments_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- oppe_assessments: oppe_assessments_validated_by_fkey FOREIGN KEY (validated_by) REFERENCES auth.users(id)
-- oppe_fppe_evaluation_events: oppe_fppe_evaluation_events_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id)
-- oppe_fppe_evaluation_events: oppe_fppe_evaluation_events_evaluation_id_fkey FOREIGN KEY (evaluation_id) REFERENCES aureka_quality.oppe_fppe_evaluations(id) ON DELETE CASCADE
-- oppe_fppe_evaluations.created_by: default auth.uid()
-- oppe_fppe_evaluations.updated_by: default auth.uid()
-- oppe_fppe_evaluations: oppe_fppe_evaluations_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- oppe_fppe_evaluations: oppe_fppe_evaluations_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id)
-- oppe_fppe_evaluations: oppe_fppe_evaluations_staff_id_fkey FOREIGN KEY (staff_id) REFERENCES aureka_quality.staff_directory(id) ON DELETE RESTRICT
-- oppe_fppe_evaluations: oppe_fppe_evaluations_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- oppe_fppe_evaluations: oppe_fppe_evaluations_validated_by_fkey FOREIGN KEY (validated_by) REFERENCES auth.users(id)
-- oppe_indicator_rules.created_by: default auth.uid()
-- oppe_indicator_rules.updated_by: default auth.uid()
-- oppe_indicator_rules: oppe_indicator_rules_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- oppe_indicator_rules: oppe_indicator_rules_profile_id_fkey FOREIGN KEY (profile_id) REFERENCES aureka_quality.indicator_profiles(id) ON DELETE CASCADE
-- oppe_indicator_rules: oppe_indicator_rules_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id)
-- oppe_indicator_rules: oppe_indicator_rules_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- spm_audit_log: spm_audit_log_actor_id_fkey FOREIGN KEY (actor_id) REFERENCES auth.users(id)
-- spm_indicators: spm_indicators_created_by_fkey FOREIGN KEY (created_by) REFERENCES auth.users(id)
-- spm_indicators: spm_indicators_owner_room_id_fkey FOREIGN KEY (owner_room_id) REFERENCES master_rooms(id) ON DELETE SET NULL
-- spm_indicators: spm_indicators_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
-- spm_monthly_measurements.entered_by: default auth.uid()
-- spm_monthly_measurements: spm_monthly_measurements_entered_by_fkey FOREIGN KEY (entered_by) REFERENCES auth.users(id)
-- spm_monthly_measurements: spm_monthly_measurements_indicator_id_fkey FOREIGN KEY (indicator_id) REFERENCES aureka_quality.spm_indicators(id) ON DELETE RESTRICT
-- spm_monthly_measurements: spm_monthly_measurements_room_id_fkey FOREIGN KEY (room_id) REFERENCES master_rooms(id) ON DELETE RESTRICT
-- spm_monthly_measurements: spm_monthly_measurements_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES auth.users(id)
