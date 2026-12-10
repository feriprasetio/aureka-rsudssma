-- Catalog-derived FK candidate for aureka_patient_safety; apply after every table candidate and prerequisite unique index.
-- Source auth.users(id) mapped to aureka_auth.auth_users(id). No identity/data migration implied.
-- Not applied or tested; confirm target key types and constraints before runtime activation.
BEGIN;
ALTER TABLE "aureka_patient_safety"."audit_log" ADD CONSTRAINT "audit_log_actor_user_id_fkey" FOREIGN KEY (actor_user_id) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_patient_safety"."culture_responses" ADD CONSTRAINT "culture_responses_respondent_person_id_fkey" FOREIGN KEY (respondent_person_id) REFERENCES "aureka_quality"."staff_directory"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_patient_safety"."culture_responses" ADD CONSTRAINT "culture_responses_respondent_room_id_fkey" FOREIGN KEY (respondent_room_id) REFERENCES "public"."master_rooms"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_patient_safety"."culture_responses" ADD CONSTRAINT "culture_responses_submitted_by_user_id_fkey" FOREIGN KEY (submitted_by_user_id) REFERENCES "aureka_auth"."auth_users"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_patient_safety"."incidents" ADD CONSTRAINT "incidents_created_by_fkey" FOREIGN KEY (created_by) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_patient_safety"."incidents" ADD CONSTRAINT "incidents_patient_index_id_fkey" FOREIGN KEY (patient_index_id) REFERENCES "aureka_quality"."patient_index"(patient_id) ON UPDATE CASCADE ON DELETE SET NULL;
ALTER TABLE "aureka_patient_safety"."incidents" ADD CONSTRAINT "incidents_room_id_fkey" FOREIGN KEY (room_id) REFERENCES "public"."master_rooms"(id) ON UPDATE CASCADE ON DELETE RESTRICT;
ALTER TABLE "aureka_patient_safety"."investigations" ADD CONSTRAINT "investigations_created_by_fkey" FOREIGN KEY (created_by) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_patient_safety"."investigations" ADD CONSTRAINT "investigations_incident_id_fkey" FOREIGN KEY (incident_id) REFERENCES "aureka_patient_safety"."incidents"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_patient_safety"."public_incident_reports" ADD CONSTRAINT "public_incident_reports_link_id_fkey" FOREIGN KEY (link_id) REFERENCES "aureka_patient_safety"."public_report_links"(id);
ALTER TABLE "aureka_patient_safety"."public_incident_reports" ADD CONSTRAINT "public_incident_reports_room_id_fkey" FOREIGN KEY (room_id) REFERENCES "public"."master_rooms"(id);
ALTER TABLE "aureka_patient_safety"."public_report_links" ADD CONSTRAINT "public_report_links_room_id_fkey" FOREIGN KEY (room_id) REFERENCES "public"."master_rooms"(id);
COMMIT;

-- Deferred dependencies:

