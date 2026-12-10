-- Catalog-derived secondary indexes for aureka_risk, risk.
-- Apply after all table candidates and before FK candidates.
-- Source function-dependent indexes deferred; no runtime parity or verification claim.
BEGIN;
SET LOCAL search_path = pg_catalog, public, extensions;
CREATE INDEX aureka_fk_fmea_analyses_created_by_idx ON aureka_risk.fmea_analyses USING btree (created_by);
CREATE INDEX aureka_fk_fmea_analyses_updated_by_idx ON aureka_risk.fmea_analyses USING btree (updated_by);
CREATE INDEX fmea_analyses_risk_idx ON aureka_risk.fmea_analyses USING btree (risk_register_id);
CREATE INDEX fmea_analyses_rpn_idx ON aureka_risk.fmea_analyses USING btree (rpn DESC);
CREATE UNIQUE INDEX fmea_analyses_source_incident_unique ON aureka_risk.fmea_analyses USING btree (source_incident_id) WHERE ((analysis_type = 'reactive'::text) AND (source_incident_id IS NOT NULL));
CREATE UNIQUE INDEX fmea_analyses_source_row_uidx ON aureka_risk.fmea_analyses USING btree (source_sheet, source_row_number) WHERE ((source_sheet IS NOT NULL) AND (source_row_number IS NOT NULL));
CREATE INDEX idx_fk_fmea_analyses_b47ab3d7b085 ON aureka_risk.fmea_analyses USING btree (source_incident_id);
CREATE INDEX mitigation_plan_risks_plan_idx ON aureka_risk.mitigation_plan_risks USING btree (plan_id);
CREATE INDEX mitigation_plan_risks_risk_idx ON aureka_risk.mitigation_plan_risks USING btree (risk_id);
CREATE INDEX aureka_fk_mitigation_plans_board_acknowledged_by_idx ON aureka_risk.mitigation_plans USING btree (board_acknowledged_by);
CREATE INDEX aureka_fk_mitigation_plans_created_by_idx ON aureka_risk.mitigation_plans USING btree (created_by);
CREATE INDEX aureka_fk_mitigation_plans_director_approved_by_idx ON aureka_risk.mitigation_plans USING btree (director_approved_by);
CREATE INDEX aureka_fk_mitigation_plans_kabid_approved_by_idx ON aureka_risk.mitigation_plans USING btree (kabid_approved_by);
CREATE INDEX mitigation_plans_room_idx ON aureka_risk.mitigation_plans USING btree (owner_room_id, updated_at DESC);
CREATE INDEX mitigation_plans_status_target_idx ON aureka_risk.mitigation_plans USING btree (status, target_date);
CREATE INDEX risk_import_reference_sheet_idx ON aureka_risk.risk_import_reference USING btree (source_sheet, source_row_number);
CREATE INDEX aureka_fk_risk_register_created_by_idx ON aureka_risk.risk_register USING btree (created_by);
CREATE INDEX aureka_fk_risk_register_updated_by_idx ON aureka_risk.risk_register USING btree (updated_by);
CREATE INDEX risk_register_category_idx ON aureka_risk.risk_register USING btree (category);
CREATE INDEX risk_register_priority_rank_idx ON aureka_risk.risk_register USING btree (is_priority, priority_rank) WHERE (is_priority = true);
CREATE INDEX risk_register_score_idx ON aureka_risk.risk_register USING btree (risk_score DESC, updated_at DESC);
CREATE UNIQUE INDEX risk_register_source_row_uidx ON aureka_risk.risk_register USING btree (source_sheet, source_row_number) WHERE ((source_sheet IS NOT NULL) AND (source_row_number IS NOT NULL));
CREATE INDEX risk_register_source_score_idx ON aureka_risk.risk_register USING btree (source_risk_score, source_risk_level);
CREATE INDEX risk_register_status_due_idx ON aureka_risk.risk_register USING btree (status, due_date);
CREATE INDEX risk_register_unit_level_idx ON aureka_risk.risk_register USING btree (unit_id, risk_level);
CREATE INDEX aureka_fk_risk_relationships_created_by_idx ON aureka_risk.risk_relationships USING btree (created_by);
CREATE INDEX risk_relationships_source_idx ON aureka_risk.risk_relationships USING btree (source_risk_id);
CREATE INDEX risk_relationships_target_risk_id_idx ON aureka_risk.risk_relationships USING btree (target_risk_id);
CREATE INDEX aureka_fk_risk_workflow_events_actor_id_idx ON aureka_risk.risk_workflow_events USING btree (actor_id);
CREATE INDEX risk_workflow_events_plan_idx ON aureka_risk.risk_workflow_events USING btree (plan_id, created_at DESC);
COMMIT;

-- Deferred indexes:

