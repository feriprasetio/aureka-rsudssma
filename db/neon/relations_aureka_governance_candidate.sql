-- Catalog-derived FK candidate for aureka_governance; apply after every table candidate and prerequisite unique index.
-- Source auth.users(id) mapped to aureka_auth.auth_users(id). No identity/data migration implied.
-- Not applied or tested; confirm target key types and constraints before runtime activation.
BEGIN;
ALTER TABLE "aureka_governance"."action_evaluations" ADD CONSTRAINT "action_evaluations_action_id_fkey" FOREIGN KEY (action_id) REFERENCES "aureka_governance"."actions"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_governance"."action_source_links" ADD CONSTRAINT "action_source_links_action_id_fkey" FOREIGN KEY (action_id) REFERENCES "aureka_governance"."actions"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_governance"."actions" ADD CONSTRAINT "actions_assigned_room_id_fkey" FOREIGN KEY (assigned_room_id) REFERENCES "public"."master_rooms"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_governance"."actions" ADD CONSTRAINT "actions_parent_action_id_fkey" FOREIGN KEY (parent_action_id) REFERENCES "aureka_governance"."actions"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_governance"."actions" ADD CONSTRAINT "actions_recommendation_id_fkey" FOREIGN KEY (recommendation_id) REFERENCES "aureka_governance"."recommendations"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_governance"."annual_priority_areas" ADD CONSTRAINT "annual_priority_areas_owner_room_id_fkey" FOREIGN KEY (owner_room_id) REFERENCES "public"."master_rooms"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_governance"."annual_program_activities" ADD CONSTRAINT "annual_program_activities_created_by_fkey" FOREIGN KEY (created_by) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_governance"."annual_program_activities" ADD CONSTRAINT "annual_program_activities_owner_room_id_fkey" FOREIGN KEY (owner_room_id) REFERENCES "public"."master_rooms"(id) ON DELETE SET NULL;
ALTER TABLE "aureka_governance"."annual_program_activities" ADD CONSTRAINT "annual_program_activities_updated_by_fkey" FOREIGN KEY (updated_by) REFERENCES "aureka_auth"."auth_users"(id);
ALTER TABLE "aureka_governance"."indicator_proposal_events" ADD CONSTRAINT "indicator_proposal_events_actor_user_id_fkey" FOREIGN KEY (actor_user_id) REFERENCES "aureka_auth"."auth_users"(id) ON DELETE SET NULL;
ALTER TABLE "aureka_governance"."indicator_proposal_events" ADD CONSTRAINT "indicator_proposal_events_proposal_id_fkey" FOREIGN KEY (proposal_id) REFERENCES "aureka_governance"."indicator_proposals"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_governance"."indicator_proposals" ADD CONSTRAINT "indicator_proposals_activated_by_fkey" FOREIGN KEY (activated_by) REFERENCES "aureka_auth"."auth_users"(id) ON DELETE SET NULL;
ALTER TABLE "aureka_governance"."indicator_proposals" ADD CONSTRAINT "indicator_proposals_activated_profile_id_fkey" FOREIGN KEY (activated_profile_id) REFERENCES "aureka_quality"."indicator_profiles"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_governance"."indicator_proposals" ADD CONSTRAINT "indicator_proposals_reviewed_by_fkey" FOREIGN KEY (reviewed_by) REFERENCES "aureka_auth"."auth_users"(id) ON DELETE SET NULL;
ALTER TABLE "aureka_governance"."indicator_proposals" ADD CONSTRAINT "indicator_proposals_room_id_fkey" FOREIGN KEY (room_id) REFERENCES "public"."master_rooms"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_governance"."indicator_proposals" ADD CONSTRAINT "indicator_proposals_submitted_by_fkey" FOREIGN KEY (submitted_by) REFERENCES "aureka_auth"."auth_users"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_governance"."role_permissions" ADD CONSTRAINT "role_permissions_permission_fkey" FOREIGN KEY (permission) REFERENCES "aureka_governance"."permissions"(code) ON DELETE CASCADE;
ALTER TABLE "aureka_governance"."source_action_requests" ADD CONSTRAINT "source_action_requests_action_id_fkey" FOREIGN KEY (action_id) REFERENCES "aureka_governance"."actions"(id) ON DELETE RESTRICT;
COMMIT;

-- Deferred dependencies:

