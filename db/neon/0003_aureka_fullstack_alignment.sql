-- AUREKA Fullstack Alignment Migration (Idempotent, Zero Data Loss)
-- 1. Register Pasien & Pola Perawatan: Read-only VIEWs derived from aureka_quality.quality_records
-- 2. Audit Medis: Relational table referencing aureka_quality.quality_records(id)
-- 3. Pustaka PPK: Metadata table for Panduan Praktik Klinis (PPK)

BEGIN;

CREATE OR REPLACE VIEW aureka_quality.v_register_pasien_index
WITH (security_invoker = true, security_barrier = true) AS
SELECT
    qr.id AS episode_id,
    qr.subject_key,
    qr.patient_index_id,
    qr.room_id,
    qr.profile_year,
    qr.record_date,
    qr.period_start,
    qr.period_end,
    qr.status,
    qr.subject_json,
    qr.core_data,
    qr.created_at,
    qr.updated_at
FROM aureka_quality.quality_records qr
WHERE qr.archived_at IS NULL;

CREATE OR REPLACE VIEW aureka_quality.v_pola_perawatan_episodes
WITH (security_invoker = true, security_barrier = true) AS
SELECT
    qr.id AS episode_id,
    qr.subject_key,
    qr.room_id,
    qr.profile_year,
    qr.record_date,
    qr.period_start,
    qr.period_end,
    qr.status,
    COALESCE(qr.core_data->>'icd10', qr.subject_json->>'icd10') AS icd10_code,
    COALESCE(qr.core_data->>'diagnosis', qr.subject_json->>'diagnosis') AS diagnosis_name,
    COALESCE(
        NULLIF(qr.core_data->>'los', '')::numeric,
        rc.los
    ) AS length_of_stay,
    COALESCE(
        (qr.core_data->>'readmission')::boolean,
        false
    ) AS is_readmission,
    COALESCE(qr.core_data->>'dpjp', qr.subject_json->>'dpjp') AS dpjp_name,
    COALESCE(qr.core_data->>'discharge_status', rc.discharge_status) AS discharge_status,
    rc.inacbg_code,
    rc.tariff_inacbg,
    rc.tarif_rs,
    rc.total_tarif,
    qr.created_at
FROM aureka_quality.quality_records qr
LEFT JOIN aureka_quality.realcost_episodes rc
    ON rc.episode_key_hash = qr.subject_key
WHERE qr.archived_at IS NULL;

CREATE TABLE IF NOT EXISTS aureka_quality.audit_medis (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    quality_record_id uuid NOT NULL REFERENCES aureka_quality.quality_records(id) ON DELETE RESTRICT,
    status_telaah text NOT NULL DEFAULT 'DRAFT',
    catatan_komite_medik text,
    rekomendasi text,
    hasil_audit text,
    reviewed_by uuid,
    reviewed_at timestamp with time zone,
    created_at timestamp with time zone NOT NULL DEFAULT now(),
    updated_at timestamp with time zone NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_audit_medis_quality_record_id
    ON aureka_quality.audit_medis(quality_record_id);

CREATE TABLE IF NOT EXISTS aureka_quality.ppk_documents (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    code text NOT NULL,
    title text NOT NULL,
    specialty text,
    icd10_codes text[] NOT NULL DEFAULT '{}',
    version text NOT NULL DEFAULT '1.0',
    effective_date date,
    status text NOT NULL DEFAULT 'ACTIVE',
    summary text,
    created_by uuid,
    created_at timestamp with time zone NOT NULL DEFAULT now(),
    updated_at timestamp with time zone NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_ppk_documents_code
    ON aureka_quality.ppk_documents(code);

ALTER TABLE aureka_quality.audit_medis ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.audit_medis FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality.audit_medis FROM PUBLIC;

ALTER TABLE aureka_quality.ppk_documents ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.ppk_documents FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality.ppk_documents FROM PUBLIC;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM pg_catalog.pg_constraint
        WHERE conname = 'audit_medis_reviewed_by_fkey'
          AND conrelid = 'aureka_quality.audit_medis'::regclass
    ) THEN
        ALTER TABLE aureka_quality.audit_medis
            ADD CONSTRAINT audit_medis_reviewed_by_fkey
            FOREIGN KEY (reviewed_by) REFERENCES aureka_auth.auth_users(id) ON DELETE RESTRICT;
    END IF;

    IF NOT EXISTS (
        SELECT 1
        FROM pg_catalog.pg_constraint
        WHERE conname = 'ppk_documents_created_by_fkey'
          AND conrelid = 'aureka_quality.ppk_documents'::regclass
    ) THEN
        ALTER TABLE aureka_quality.ppk_documents
            ADD CONSTRAINT ppk_documents_created_by_fkey
            FOREIGN KEY (created_by) REFERENCES aureka_auth.auth_users(id) ON DELETE RESTRICT;
    END IF;

    IF EXISTS (SELECT 1 FROM pg_catalog.pg_roles WHERE rolname = 'aureka_native_quality_runtime') THEN
        DROP POLICY IF EXISTS audit_medis_quality_read ON aureka_quality.audit_medis;
        CREATE POLICY audit_medis_quality_read ON aureka_quality.audit_medis
            FOR SELECT TO aureka_native_quality_runtime
            USING (
                EXISTS (
                    SELECT 1
                    FROM aureka_quality.quality_records qr
                    WHERE qr.id = audit_medis.quality_record_id
                )
            );

        DROP POLICY IF EXISTS ppk_documents_quality_read ON aureka_quality.ppk_documents;
        CREATE POLICY ppk_documents_quality_read ON aureka_quality.ppk_documents
            FOR SELECT TO aureka_native_quality_runtime
            USING (
                status = 'ACTIVE'
                AND EXISTS (
                    SELECT 1
                    FROM aureka_auth.access_sessions s
                    JOIN aureka_auth.auth_users u ON u.id = s.user_id AND u.disabled_at IS NULL
                    JOIN aureka_system.user_profiles p
                      ON p.user_id = s.user_id
                     AND p.is_active
                     AND p.deactivated_at IS NULL
                     AND NOT p.must_change_password
                    JOIN aureka_system.app_roles r ON r.id = p.role_id AND r.is_active
                )
            );
    END IF;
END
$$;

COMMIT;
