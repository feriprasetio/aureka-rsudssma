-- Catalog-derived secondary indexes for aureka_system, system_b.
-- Apply after all table candidates and before FK candidates.
-- Source function-dependent indexes deferred; no runtime parity or verification claim.
BEGIN;
SET LOCAL search_path = pg_catalog, public, extensions;
CREATE INDEX idx_fk_pmkp_meeting_attendance_01677d3efc99 ON aureka_system.pmkp_meeting_attendance USING btree (attendee_user_id);
CREATE INDEX idx_fk_pmkp_meeting_attendance_17c21815708d ON aureka_system.pmkp_meeting_attendance USING btree (attendee_room_id);
CREATE INDEX idx_fk_pmkp_meeting_attendance_6dd6f3c137c6 ON aureka_system.pmkp_meeting_attendance USING btree (invitee_id);
CREATE INDEX idx_fk_pmkp_meeting_attendance_bbd2c95a4c5c ON aureka_system.pmkp_meeting_attendance USING btree (created_by);
CREATE INDEX idx_fk_pmkp_meeting_attendance_bf809fa056f8 ON aureka_system.pmkp_meeting_attendance USING btree (meeting_id);
CREATE INDEX idx_fk_pmkp_meeting_documents_4cbb3a25c19a ON aureka_system.pmkp_meeting_documents USING btree (uploaded_by);
CREATE INDEX pmkp_meeting_documents_meeting_idx ON aureka_system.pmkp_meeting_documents USING btree (meeting_id, document_type);
CREATE INDEX pmkp_meeting_documents_number_idx ON aureka_system.pmkp_meeting_documents USING btree (lower(document_number)) WHERE ((document_number IS NOT NULL) AND (btrim(document_number) <> ''::text));
CREATE INDEX pmkp_meeting_documents_type_idx ON aureka_system.pmkp_meeting_documents USING btree (meeting_id, document_type, uploaded_at DESC);
CREATE INDEX idx_fk_pmkp_meeting_events_795ce162e2cd ON aureka_system.pmkp_meeting_events USING btree (actor_id);
CREATE INDEX idx_fk_pmkp_meeting_events_a93c006c6e39 ON aureka_system.pmkp_meeting_events USING btree (meeting_id);
CREATE INDEX idx_fk_pmkp_meeting_invitees_6856f182cd12 ON aureka_system.pmkp_meeting_invitees USING btree (invited_room_id);
CREATE INDEX idx_fk_pmkp_meeting_invitees_fbc0424e5669 ON aureka_system.pmkp_meeting_invitees USING btree (created_by);
CREATE INDEX pmkp_meeting_invitees_user_idx ON aureka_system.pmkp_meeting_invitees USING btree (invited_user_id, delivery_status);
CREATE INDEX idx_fk_pmkp_meeting_minutes_5e8e8bc36050 ON aureka_system.pmkp_meeting_minutes USING btree (created_by);
CREATE INDEX idx_fk_pmkp_meeting_minutes_df2b720e0646 ON aureka_system.pmkp_meeting_minutes USING btree (finalized_by);
CREATE INDEX idx_fk_pmkp_meetings_1f8239d42398 ON aureka_system.pmkp_meetings USING btree (created_by);
CREATE INDEX idx_fk_pmkp_meetings_59d0e3398ec3 ON aureka_system.pmkp_meetings USING btree (room_id);
CREATE INDEX pmkp_meetings_date_idx ON aureka_system.pmkp_meetings USING btree (meeting_date DESC, status);
CREATE INDEX pmkp_meetings_document_date_idx ON aureka_system.pmkp_meetings USING btree (document_date DESC, register_no DESC);
CREATE INDEX pmkp_meetings_document_number_idx ON aureka_system.pmkp_meetings USING btree (lower(document_number)) WHERE ((document_number IS NOT NULL) AND (btrim(document_number) <> ''::text));
CREATE INDEX pmkp_meetings_meeting_type_idx ON aureka_system.pmkp_meetings USING btree (meeting_type, meeting_date DESC);
CREATE UNIQUE INDEX pmkp_meetings_register_no_uidx ON aureka_system.pmkp_meetings USING btree (register_no);
CREATE INDEX idx_pmkp_minutes_decision_links_action_id_fk ON aureka_system.pmkp_minutes_decision_links USING btree (action_id);
CREATE INDEX idx_pmkp_minutes_decision_links_linked_by_fk ON aureka_system.pmkp_minutes_decision_links USING btree (linked_by);
CREATE INDEX idx_pmkp_minutes_revisions_finalized_by_fk ON aureka_system.pmkp_minutes_revisions USING btree (finalized_by);
CREATE INDEX idx_pmkp_minutes_revisions_minutes_id_fk ON aureka_system.pmkp_minutes_revisions USING btree (minutes_id);
CREATE INDEX aureka_portal_latest_idx ON aureka_system.public_portal_snapshots USING btree (domain, published_at DESC) WHERE (status = 'published'::text);
CREATE UNIQUE INDEX aureka_portal_one_published_per_domain_idx ON aureka_system.public_portal_snapshots USING btree (domain) WHERE (status = 'published'::text);
CREATE INDEX aureka_fk_support_conversations_created_by_idx ON aureka_system.support_conversations USING btree (created_by);
CREATE INDEX support_conversations_room_updated_idx ON aureka_system.support_conversations USING btree (room_id, updated_at DESC);
CREATE INDEX aureka_fk_support_messages_sender_id_idx ON aureka_system.support_messages USING btree (sender_id);
CREATE INDEX support_messages_conversation_created_idx ON aureka_system.support_messages USING btree (conversation_id, created_at);
CREATE INDEX support_reminder_reads_user_read_at_idx ON aureka_system.support_reminder_reads USING btree (user_id, read_at DESC);
COMMIT;

-- Deferred indexes:

