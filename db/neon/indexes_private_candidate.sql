-- Catalog-derived secondary indexes for aureka_private, private.
-- Apply after all table candidates and before FK candidates.
-- Source function-dependent indexes deferred; no runtime parity or verification claim.
BEGIN;
SET LOCAL search_path = pg_catalog, public, extensions;
CREATE INDEX quality_domain_reset_backup_lookup_idx ON aureka_private.quality_domain_reset_backup_rows USING btree (backup_id, table_name, row_key);
CREATE INDEX quality_import_summary_jobs_owner_created ON aureka_private.quality_import_summary_jobs USING btree (owner_id, created_at DESC);
CREATE INDEX quality_import_summary_jobs_pending ON aureka_private.quality_import_summary_jobs USING btree (created_at, id) WHERE (status = 'queued'::text);
COMMIT;

-- Deferred indexes:

