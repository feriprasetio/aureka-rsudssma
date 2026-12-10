-- Catalog-derived secondary indexes for aureka_patient_safety, patient_safety.
-- Apply after all table candidates and before FK candidates.
-- Source function-dependent indexes deferred; no runtime parity or verification claim.
BEGIN;
SET LOCAL search_path = pg_catalog, public, extensions;
CREATE INDEX audit_log_actor_user_id_idx ON aureka_patient_safety.audit_log USING btree (actor_user_id);
CREATE INDEX patient_safety_audit_entity_idx ON aureka_patient_safety.audit_log USING btree (entity_type, entity_id, created_at DESC);
CREATE INDEX culture_responses_named_person_period_idx ON aureka_patient_safety.culture_responses USING btree (respondent_person_id, survey_period) WHERE (identity_mode = 'named'::text);
CREATE INDEX culture_responses_named_room_period_idx ON aureka_patient_safety.culture_responses USING btree (respondent_room_id, survey_period) WHERE (identity_mode = 'named'::text);
CREATE INDEX culture_responses_period_unit_idx ON aureka_patient_safety.culture_responses USING btree (survey_period, unit_name);
CREATE INDEX culture_responses_submitted_at_idx ON aureka_patient_safety.culture_responses USING btree (submitted_at DESC);
CREATE INDEX culture_responses_submitter_idx ON aureka_patient_safety.culture_responses USING btree (submitted_by_user_id, submitted_at DESC) WHERE (submitted_by_user_id IS NOT NULL);
CREATE INDEX idx_fk_culture_responses_9b25db7dc85c ON aureka_patient_safety.culture_responses USING btree (respondent_room_id);
CREATE INDEX idx_fk_culture_responses_9dd575f7c36b ON aureka_patient_safety.culture_responses USING btree (respondent_person_id);
CREATE INDEX idx_fk_culture_responses_b3e83230d885 ON aureka_patient_safety.culture_responses USING btree (submitted_by_user_id);
CREATE INDEX idx_fk_incidents_5a86c32f0eef ON aureka_patient_safety.incidents USING btree (patient_index_id);
CREATE INDEX idx_fk_incidents_db5a2529658d ON aureka_patient_safety.incidents USING btree (room_id);
CREATE INDEX incidents_created_by_created_at_idx ON aureka_patient_safety.incidents USING btree (created_by, created_at DESC);
CREATE INDEX incidents_patient_index_room_idx ON aureka_patient_safety.incidents USING btree (patient_index_id, room_id, incident_date DESC) WHERE (patient_index_id IS NOT NULL);
CREATE INDEX incidents_status_created_at_idx ON aureka_patient_safety.incidents USING btree (status, created_at DESC);
CREATE INDEX incidents_unit_date_idx ON aureka_patient_safety.incidents USING btree (unit_name, incident_date DESC);
CREATE INDEX investigations_created_by_idx ON aureka_patient_safety.investigations USING btree (created_by);
CREATE INDEX investigations_status_updated_at_idx ON aureka_patient_safety.investigations USING btree (status, updated_at DESC);
CREATE INDEX public_incident_reports_created_at_idx ON aureka_patient_safety.public_incident_reports USING btree (created_at DESC);
CREATE INDEX public_incident_reports_link_time_idx ON aureka_patient_safety.public_incident_reports USING btree (link_id, created_at DESC);
CREATE INDEX public_incident_reports_room_id_idx ON aureka_patient_safety.public_incident_reports USING btree (room_id);
CREATE INDEX public_incident_reports_status_idx ON aureka_patient_safety.public_incident_reports USING btree (status, created_at DESC);
CREATE INDEX public_report_links_room_id_idx ON aureka_patient_safety.public_report_links USING btree (room_id);
COMMIT;

-- Deferred indexes:

