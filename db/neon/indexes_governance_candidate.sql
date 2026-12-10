-- Catalog-derived secondary indexes for aureka_governance, governance.
-- Apply after all table candidates and before FK candidates.
-- Source function-dependent indexes deferred; no runtime parity or verification claim.
BEGIN;
SET LOCAL search_path = pg_catalog, public, extensions;
CREATE INDEX idx_aureka_action_evaluations_action_id_fk ON aureka_governance.action_evaluations USING btree (action_id);
CREATE INDEX action_source_links_reverse_idx ON aureka_governance.action_source_links USING btree (source_kind, source_id) WHERE (unlinked_at IS NULL);
CREATE INDEX actions_level_idx ON aureka_governance.actions USING btree (responsible_level, status);
CREATE INDEX actions_rec_idx ON aureka_governance.actions USING btree (recommendation_id);
CREATE INDEX idx_aureka_actions_assigned_room_id_fk ON aureka_governance.actions USING btree (assigned_room_id);
CREATE INDEX idx_aureka_actions_parent_action_id_fk ON aureka_governance.actions USING btree (parent_action_id);
CREATE INDEX annual_priority_areas_year_idx ON aureka_governance.annual_priority_areas USING btree (program_year, priority, created_at DESC);
CREATE INDEX idx_aureka_annual_priority_areas_owner_room_id_fk ON aureka_governance.annual_priority_areas USING btree (owner_room_id);
CREATE INDEX annual_program_activities_room_year_idx ON aureka_governance.annual_program_activities USING btree (owner_room_id, program_year);
CREATE INDEX annual_program_activities_year_dates_idx ON aureka_governance.annual_program_activities USING btree (program_year, start_date, end_date);
CREATE INDEX idx_fk_annual_program_activities_4d3d6b894010 ON aureka_governance.annual_program_activities USING btree (updated_by);
CREATE INDEX idx_fk_annual_program_activities_5db129759c41 ON aureka_governance.annual_program_activities USING btree (created_by);
CREATE INDEX audit_log_created_idx ON aureka_governance.audit_log USING btree (created_at DESC);
CREATE INDEX audit_log_object_idx ON aureka_governance.audit_log USING btree (object_type, object_id);
CREATE INDEX indicator_proposal_events_actor_user_id_idx ON aureka_governance.indicator_proposal_events USING btree (actor_user_id);
CREATE INDEX indicator_proposal_events_proposal_idx ON aureka_governance.indicator_proposal_events USING btree (proposal_id, created_at DESC);
CREATE INDEX indicator_proposals_activated_by_idx ON aureka_governance.indicator_proposals USING btree (activated_by);
CREATE INDEX indicator_proposals_activated_profile_id_idx ON aureka_governance.indicator_proposals USING btree (activated_profile_id);
CREATE INDEX indicator_proposals_reviewed_by_idx ON aureka_governance.indicator_proposals USING btree (reviewed_by);
CREATE INDEX indicator_proposals_room_status_idx ON aureka_governance.indicator_proposals USING btree (room_id, status, submitted_at DESC);
CREATE INDEX indicator_proposals_submitter_idx ON aureka_governance.indicator_proposals USING btree (submitted_by, submitted_at DESC);
CREATE INDEX recommendations_issuer_year_idx ON aureka_governance.recommendations USING btree (issued_by_level, program_year, given_at DESC);
CREATE INDEX idx_aureka_role_permissions_permission_fk ON aureka_governance.role_permissions USING btree (permission);
CREATE INDEX idx_source_action_requests_action_id_fk ON aureka_governance.source_action_requests USING btree (action_id);
COMMIT;

-- Deferred indexes:

