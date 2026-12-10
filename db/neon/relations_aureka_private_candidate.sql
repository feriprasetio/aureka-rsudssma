-- Catalog-derived FK candidate for aureka_private; apply after every table candidate and prerequisite unique index.
-- Source auth.users(id) mapped to aureka_auth.auth_users(id). No identity/data migration implied.
-- Not applied or tested; confirm target key types and constraints before runtime activation.
BEGIN;
ALTER TABLE "aureka_private"."edge_rate_limit_windows" ADD CONSTRAINT "edge_rate_limit_windows_user_id_fkey" FOREIGN KEY (user_id) REFERENCES "aureka_auth"."auth_users"(id) ON DELETE CASCADE;
ALTER TABLE "aureka_private"."episode_diagnosis_read_projection" ADD CONSTRAINT "episode_diagnosis_read_projection_record_id_fkey" FOREIGN KEY (record_id) REFERENCES "aureka_quality"."quality_records"(id) ON DELETE CASCADE;
ALTER TABLE "aureka_private"."quality_domain_reset_backup_rows" ADD CONSTRAINT "quality_domain_reset_backup_rows_backup_id_fkey" FOREIGN KEY (backup_id) REFERENCES "aureka_private"."quality_domain_reset_runs"(id) ON DELETE RESTRICT;
ALTER TABLE "aureka_private"."quality_domain_reset_table_manifest" ADD CONSTRAINT "quality_domain_reset_table_manifest_backup_id_fkey" FOREIGN KEY (backup_id) REFERENCES "aureka_private"."quality_domain_reset_runs"(id) ON DELETE RESTRICT;
COMMIT;

-- Deferred dependencies:

