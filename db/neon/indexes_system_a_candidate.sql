-- Catalog-derived secondary indexes for aureka_system, system_a.
-- Apply after all table candidates and before FK candidates.
-- Source function-dependent indexes deferred; no runtime parity or verification claim.
BEGIN;
-- Trigram operator classes are required by the catalog-derived text indexes.
CREATE EXTENSION IF NOT EXISTS pg_trgm WITH SCHEMA extensions;
SET LOCAL search_path = pg_catalog, public, extensions;
CREATE INDEX asset_register_room_status_idx ON aureka_system.asset_register USING btree (owner_room_id, lifecycle_status);
CREATE INDEX idx_fk_asset_register_133012c7a3d9 ON aureka_system.asset_register USING btree (updated_by);
CREATE INDEX idx_fk_asset_register_6df010f12e17 ON aureka_system.asset_register USING btree (created_by);
CREATE INDEX idx_fk_asset_register_a93cc9814d36 ON aureka_system.asset_register USING btree (source_document_id);
CREATE INDEX controlled_versions_doc_idx ON aureka_system.controlled_document_versions USING btree (document_id, version_no DESC);
CREATE INDEX idx_fk_controlled_document_versions_ad1de3133902 ON aureka_system.controlled_document_versions USING btree (uploaded_by);
CREATE INDEX controlled_documents_scope_status_idx ON aureka_system.controlled_documents USING btree (owner_room_id, status, document_type);
CREATE INDEX controlled_documents_title_trgm_idx ON aureka_system.controlled_documents USING gin (title gin_trgm_ops);
CREATE INDEX idx_fk_controlled_documents_23b496b8bf44 ON aureka_system.controlled_documents USING btree (created_by);
CREATE INDEX idx_fk_controlled_documents_8f73ecd502ce ON aureka_system.controlled_documents USING btree (updated_by);
CREATE INDEX document_approval_events_request_idx ON aureka_system.document_approval_events USING btree (request_id, created_at DESC);
CREATE INDEX idx_fk_document_approval_events_82b1b8b87efa ON aureka_system.document_approval_events USING btree (actor_id);
CREATE INDEX idx_fk_document_approval_events_c12d84de2be5 ON aureka_system.document_approval_events USING btree (artifact_id);
CREATE INDEX document_approval_requests_pending_idx ON aureka_system.document_approval_requests USING btree (status, required_role);
CREATE INDEX idx_fk_document_approval_requests_a1f760a1a617 ON aureka_system.document_approval_requests USING btree (assigned_user_id);
CREATE INDEX idx_fk_document_approval_requests_a3526d3466f9 ON aureka_system.document_approval_requests USING btree (created_by);
CREATE INDEX idx_fk_document_approval_requests_a442b54e9b6d ON aureka_system.document_approval_requests USING btree (decided_by);
CREATE INDEX idx_fk_document_signature_events_3cb9a1d78d2e ON aureka_system.document_signature_events USING btree (signature_id);
CREATE INDEX idx_fk_document_signature_events_9d800cd9ca83 ON aureka_system.document_signature_events USING btree (actor_id);
CREATE INDEX document_signatures_artifact_idx ON aureka_system.document_signatures USING btree (artifact_id, signed_at DESC);
CREATE INDEX document_signatures_asset_idx ON aureka_system.document_signatures USING btree (signature_asset_id) WHERE (signature_asset_id IS NOT NULL);
CREATE INDEX idx_fk_document_signatures_47b44d17bd9d ON aureka_system.document_signatures USING btree (signature_asset_id);
CREATE INDEX idx_fk_document_signatures_874363fcd754 ON aureka_system.document_signatures USING btree (signer_user_id);
CREATE INDEX idx_fk_education_assessments_6fe9849fa732 ON aureka_system.education_assessments USING btree (event_id);
CREATE INDEX idx_fk_education_assessments_ebc6706d7a0d ON aureka_system.education_assessments USING btree (assessed_by);
CREATE INDEX education_attendance_event_idx ON aureka_system.education_attendance USING btree (event_id, attendance_status);
CREATE INDEX idx_fk_education_attendance_90166e69c297 ON aureka_system.education_attendance USING btree (checked_by);
CREATE INDEX idx_fk_education_certificate_templates_3a19c3bfac8d ON aureka_system.education_certificate_templates USING btree (updated_by);
CREATE INDEX idx_fk_education_certificates_0f3c7f0162bc ON aureka_system.education_certificates USING btree (issued_by);
CREATE INDEX idx_fk_education_certificates_dd35b8ab9f50 ON aureka_system.education_certificates USING btree (participant_id);
CREATE INDEX education_events_type_start_idx ON aureka_system.education_events USING btree (event_type, start_at DESC);
CREATE INDEX idx_fk_education_events_b6b2f577af7f ON aureka_system.education_events USING btree (room_id);
CREATE INDEX idx_fk_education_events_bf267dc74165 ON aureka_system.education_events USING btree (created_by);
CREATE INDEX education_participants_event_idx ON aureka_system.education_participants USING btree (event_id, participant_type);
CREATE INDEX education_participants_source_quality_record_idx ON aureka_system.education_participants USING btree (source_quality_record_id) WHERE (source_quality_record_id IS NOT NULL);
CREATE INDEX idx_fk_education_participants_8c60d227f86e ON aureka_system.education_participants USING btree (created_by);
CREATE INDEX idx_fk_education_participants_a0b8229613ac ON aureka_system.education_participants USING btree (source_quality_record_id);
CREATE INDEX idx_fk_education_participants_b89e5e178763 ON aureka_system.education_participants USING btree (room_id);
CREATE INDEX idx_fk_education_participants_f7548dbb9ad9 ON aureka_system.education_participants USING btree (staff_id);
CREATE INDEX generated_artifacts_room_date_idx ON aureka_system.generated_artifacts USING btree (room_id, created_at DESC);
CREATE INDEX idx_fk_generated_artifacts_77e5e9bbd61e ON aureka_system.generated_artifacts USING btree (created_by);
CREATE INDEX idx_fk_knowledge_chunks_d5a64934c893 ON aureka_system.knowledge_chunks USING btree (document_id);
CREATE INDEX idx_fk_knowledge_chunks_de61d8f7cb12 ON aureka_system.knowledge_chunks USING btree (room_id);
CREATE INDEX knowledge_chunks_embedding_hnsw ON aureka_system.knowledge_chunks USING hnsw (embedding vector_cosine_ops) WITH (m='16', ef_construction='64');
CREATE INDEX knowledge_chunks_search_gin ON aureka_system.knowledge_chunks USING gin (search_vector);
CREATE INDEX knowledge_chunks_title_content_trgm ON aureka_system.knowledge_chunks USING gin ((((title || ' '::text) || content)) gin_trgm_ops);
CREATE INDEX knowledge_jobs_status_available_idx ON aureka_system.knowledge_ingestion_jobs USING btree (status, available_at) WHERE (status = ANY (ARRAY['queued'::text, 'failed'::text]));
CREATE INDEX idx_fk_legal_signature_asset_events_0b3be3ad538d ON aureka_system.legal_signature_asset_events USING btree (actor_id);
CREATE INDEX legal_signature_asset_events_asset_idx ON aureka_system.legal_signature_asset_events USING btree (asset_id, created_at DESC);
CREATE INDEX idx_fk_legal_signature_assets_25bcd98385cc ON aureka_system.legal_signature_assets USING btree (authorized_user_id);
CREATE INDEX legal_signature_assets_status_role_idx ON aureka_system.legal_signature_assets USING btree (status, required_role);
CREATE INDEX idx_meeting_attendance_staff_links_linked_by_fk ON aureka_system.meeting_attendance_staff_links USING btree (linked_by);
CREATE INDEX idx_meeting_attendance_staff_links_staff_id_fk ON aureka_system.meeting_attendance_staff_links USING btree (staff_id);
COMMIT;

-- Deferred indexes:

