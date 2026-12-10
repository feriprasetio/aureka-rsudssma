-- Catalog-derived FK candidate for aureka_risk; apply after every table candidate and prerequisite unique index.
-- Source auth.users(id) mapped to aureka_auth.auth_users(id). No identity/data migration implied.
-- Not applied or tested; confirm target key types and constraints before runtime activation.
BEGIN;
ALTER TABLE "aureka_risk"."fmea_analyses" ADD CONSTRAINT "fmea_analyses_created_by_fkey" FOREIGN KEY (created_by) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_risk"."fmea_analyses" ADD CONSTRAINT "fmea_analyses_risk_register_id_fkey" FOREIGN KEY (risk_register_id) REFERENCES "aureka_risk"."risk_register"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_risk"."fmea_analyses" ADD CONSTRAINT "fmea_analyses_source_incident_id_fkey" FOREIGN KEY (source_incident_id) REFERENCES "aureka_patient_safety"."incidents"(id) ON DELETE SET NULL;
ALTER TABLE "aureka_risk"."fmea_analyses" ADD CONSTRAINT "fmea_analyses_updated_by_fkey" FOREIGN KEY (updated_by) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_risk"."mitigation_plan_risks" ADD CONSTRAINT "mitigation_plan_risks_plan_id_fkey" FOREIGN KEY (plan_id) REFERENCES "aureka_risk"."mitigation_plans"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_risk"."mitigation_plan_risks" ADD CONSTRAINT "mitigation_plan_risks_risk_id_fkey" FOREIGN KEY (risk_id) REFERENCES "aureka_risk"."risk_register"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_risk"."mitigation_plans" ADD CONSTRAINT "mitigation_plans_board_acknowledged_by_fkey" FOREIGN KEY (board_acknowledged_by) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_risk"."mitigation_plans" ADD CONSTRAINT "mitigation_plans_created_by_fkey" FOREIGN KEY (created_by) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_risk"."mitigation_plans" ADD CONSTRAINT "mitigation_plans_director_approved_by_fkey" FOREIGN KEY (director_approved_by) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_risk"."mitigation_plans" ADD CONSTRAINT "mitigation_plans_kabid_approved_by_fkey" FOREIGN KEY (kabid_approved_by) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_risk"."mitigation_plans" ADD CONSTRAINT "mitigation_plans_owner_room_id_fkey" FOREIGN KEY (owner_room_id) REFERENCES "public"."master_rooms"(id);
ALTER TABLE "aureka_risk"."risk_register" ADD CONSTRAINT "risk_register_created_by_fkey" FOREIGN KEY (created_by) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_risk"."risk_register" ADD CONSTRAINT "risk_register_unit_id_fkey" FOREIGN KEY (unit_id) REFERENCES "public"."master_rooms"(id);
ALTER TABLE "aureka_risk"."risk_register" ADD CONSTRAINT "risk_register_updated_by_fkey" FOREIGN KEY (updated_by) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_risk"."risk_relationships" ADD CONSTRAINT "risk_relationships_created_by_fkey" FOREIGN KEY (created_by) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_risk"."risk_relationships" ADD CONSTRAINT "risk_relationships_source_risk_id_fkey" FOREIGN KEY (source_risk_id) REFERENCES "aureka_risk"."risk_register"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_risk"."risk_relationships" ADD CONSTRAINT "risk_relationships_target_risk_id_fkey" FOREIGN KEY (target_risk_id) REFERENCES "aureka_risk"."risk_register"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_risk"."risk_workflow_events" ADD CONSTRAINT "risk_workflow_events_actor_id_fkey" FOREIGN KEY (actor_id) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_risk"."risk_workflow_events" ADD CONSTRAINT "risk_workflow_events_plan_id_fkey" FOREIGN KEY (plan_id) REFERENCES "aureka_risk"."mitigation_plans"(id) ON DELETE RESTRICT;
COMMIT;

-- Deferred dependencies:

