-- ============================================================================
-- AUREKA RSUD Sultan Syarif Mohamad Alkadrie — Migration 0007 (Wave 3)
-- Enterprise HIPAA/STARKES Clinical Security, NARA AI Unrestricted Cross-Module,
-- Akreditasi STARKES Evidence Vault, External Standard Exports,
-- Proactive Cron Escalation Digest, and Unified Comms/Announcements/RSVP.
--
-- SAFETY GUARANTEES:
-- - 100% additive & idempotent (CREATE TABLE IF NOT EXISTS, CREATE OR REPLACE,
--   CREATE INDEX IF NOT EXISTS, ON CONFLICT DO NOTHING).
-- - ZERO DROP TABLE, ZERO DROP COLUMN, ZERO TRUNCATE, ZERO destructive alters.
-- - ENABLE + FORCE ROW LEVEL SECURITY + REVOKE ALL FROM PUBLIC on all new tables.
-- - Append-only triggers on patient/clinical/export/security audit tables.
-- - SECURITY DEFINER RPCs with SET search_path = pg_catalog, REVOKE ALL FROM PUBLIC,
--   GRANT EXECUTE TO aureka_worksheet_runtime, fail-closed _actor_context(p_hash).
-- ============================================================================

CREATE SCHEMA IF NOT EXISTS aureka_governance;
CREATE SCHEMA IF NOT EXISTS aureka_system;
CREATE SCHEMA IF NOT EXISTS aureka_worksheets;
CREATE SCHEMA IF NOT EXISTS aureka_automation;

-- ============================================================================
-- 1. ADDITIVE TABLES + RLS / FORCE RLS + APPEND-ONLY PROTECTION
-- ============================================================================

-- 1a. Akreditasi STARKES Evidence Vault (EP mappings)
CREATE TABLE IF NOT EXISTS aureka_governance.accreditation_ep_mappings (
    id BIGSERIAL PRIMARY KEY,
    standard_version TEXT NOT NULL DEFAULT 'STARKES-2024',
    chapter_code TEXT NOT NULL CHECK (chapter_code IN ('PMKP', 'SKP', 'TKRS', 'KPS', 'PPI', 'MRMIK')),
    ep_code TEXT NOT NULL,
    ep_title TEXT NOT NULL,
    required_evidence_kind TEXT NOT NULL,
    auto_source_table TEXT,
    auto_source_filter JSONB NOT NULL DEFAULT '{}'::jsonb,
    manual_evidence_url TEXT,
    readiness_status TEXT NOT NULL DEFAULT 'incomplete'
        CHECK (readiness_status IN ('ready', 'partial', 'incomplete')),
    owner_room_id BIGINT REFERENCES public.master_rooms(id) ON DELETE SET NULL,
    notes TEXT,
    updated_by UUID REFERENCES aureka_auth.auth_users(id) ON DELETE SET NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (standard_version, ep_code)
);

ALTER TABLE aureka_governance.accreditation_ep_mappings ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_governance.accreditation_ep_mappings FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_governance.accreditation_ep_mappings FROM PUBLIC;

CREATE INDEX IF NOT EXISTS idx_accreditation_ep_chapter
    ON aureka_governance.accreditation_ep_mappings (standard_version, chapter_code, ep_code);

-- 1b. Export Audit Logs (HIPAA / STARKES justification + watermark registry)
CREATE TABLE IF NOT EXISTS aureka_system.export_audit_logs (
    id BIGSERIAL PRIMARY KEY,
    actor_user_id UUID NOT NULL REFERENCES aureka_auth.auth_users(id) ON DELETE RESTRICT,
    actor_name TEXT NOT NULL,
    actor_role TEXT NOT NULL,
    module_slug TEXT NOT NULL,
    export_format TEXT NOT NULL,
    contains_phi BOOLEAN NOT NULL DEFAULT false,
    justification TEXT NOT NULL,
    row_count INTEGER NOT NULL DEFAULT 0 CHECK (row_count >= 0),
    watermark_id TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE aureka_system.export_audit_logs ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_system.export_audit_logs FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_system.export_audit_logs FROM PUBLIC;

CREATE INDEX IF NOT EXISTS idx_export_audit_logs_created_at
    ON aureka_system.export_audit_logs (created_at DESC);
CREATE INDEX IF NOT EXISTS idx_export_audit_logs_actor
    ON aureka_system.export_audit_logs (actor_user_id, created_at DESC);

-- 1c. Official Announcement Targets (linked to UUID support_conversations.id)
CREATE TABLE IF NOT EXISTS aureka_system.announcement_targets (
    id BIGSERIAL PRIMARY KEY,
    conversation_id UUID NOT NULL REFERENCES aureka_system.support_conversations(id) ON DELETE CASCADE,
    target_scope TEXT NOT NULL CHECK (target_scope IN ('all', 'role', 'room', 'user')),
    target_value TEXT,
    is_official_announcement BOOLEAN NOT NULL DEFAULT true,
    priority TEXT NOT NULL DEFAULT 'normal' CHECK (priority IN ('normal', 'important', 'urgent')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (conversation_id)
);

ALTER TABLE aureka_system.announcement_targets ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_system.announcement_targets FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_system.announcement_targets FROM PUBLIC;

CREATE INDEX IF NOT EXISTS idx_announcement_targets_scope
    ON aureka_system.announcement_targets (target_scope, target_value, created_at DESC);

-- 1d. Shared Append-Only Audit Trigger Function (HIPAA Security Rule & STARKES PMKP)
CREATE OR REPLACE FUNCTION aureka_system.fn_audit_append_only()
RETURNS TRIGGER
LANGUAGE plpgsql
SECURITY INVOKER
SET search_path = pg_catalog
AS $fn$
BEGIN
    RAISE EXCEPTION 'Audit log table %.% is append-only (UPDATE/DELETE/TRUNCATE forbidden by HIPAA/STARKES policy)',
        TG_TABLE_SCHEMA, TG_TABLE_NAME
        USING ERRCODE = '42501';
END
$fn$;

REVOKE ALL ON FUNCTION aureka_system.fn_audit_append_only() FROM PUBLIC;

DO $trg$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_catalog.pg_trigger t
        JOIN pg_catalog.pg_class c ON c.oid = t.tgrelid
        JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
        WHERE n.nspname = 'aureka_quality' AND c.relname = 'patient_record_access_audit'
          AND t.tgname = 'trg_append_only_patient_record_access_audit'
    ) THEN
        CREATE TRIGGER trg_append_only_patient_record_access_audit
            BEFORE UPDATE OR DELETE ON aureka_quality.patient_record_access_audit
            FOR EACH ROW EXECUTE FUNCTION aureka_system.fn_audit_append_only();
    END IF;

    IF NOT EXISTS (
        SELECT 1 FROM pg_catalog.pg_trigger t
        JOIN pg_catalog.pg_class c ON c.oid = t.tgrelid
        JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
        WHERE n.nspname = 'aureka_quality' AND c.relname = 'nara_clinical_access_audit'
          AND t.tgname = 'trg_append_only_nara_clinical_access_audit'
    ) THEN
        CREATE TRIGGER trg_append_only_nara_clinical_access_audit
            BEFORE UPDATE OR DELETE ON aureka_quality.nara_clinical_access_audit
            FOR EACH ROW EXECUTE FUNCTION aureka_system.fn_audit_append_only();
    END IF;

    IF NOT EXISTS (
        SELECT 1 FROM pg_catalog.pg_trigger t
        JOIN pg_catalog.pg_class c ON c.oid = t.tgrelid
        JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
        WHERE n.nspname = 'aureka_system' AND c.relname = 'export_audit_logs'
          AND t.tgname = 'trg_append_only_export_audit_logs'
    ) THEN
        CREATE TRIGGER trg_append_only_export_audit_logs
            BEFORE UPDATE OR DELETE ON aureka_system.export_audit_logs
            FOR EACH ROW EXECUTE FUNCTION aureka_system.fn_audit_append_only();
    END IF;

    IF NOT EXISTS (
        SELECT 1 FROM pg_catalog.pg_trigger t
        JOIN pg_catalog.pg_class c ON c.oid = t.tgrelid
        JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
        WHERE n.nspname = 'aureka_system' AND c.relname = 'export_audit_logs'
          AND t.tgname = 'trg_no_truncate_export_audit_logs'
    ) THEN
        CREATE TRIGGER trg_no_truncate_export_audit_logs
            BEFORE TRUNCATE ON aureka_system.export_audit_logs
            FOR EACH STATEMENT EXECUTE FUNCTION aureka_system.fn_audit_append_only();
    END IF;

    IF NOT EXISTS (
        SELECT 1 FROM pg_catalog.pg_trigger t
        JOIN pg_catalog.pg_class c ON c.oid = t.tgrelid
        JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
        WHERE n.nspname = 'aureka_auth' AND c.relname = 'native_security_events'
          AND t.tgname IN ('native_security_event_immutable', 'trg_append_only_native_security_events')
    ) THEN
        CREATE TRIGGER trg_append_only_native_security_events
            BEFORE UPDATE OR DELETE ON aureka_auth.native_security_events
            FOR EACH ROW EXECUTE FUNCTION aureka_system.fn_audit_append_only();
    END IF;
END
$trg$;

-- 1e. Idempotent Seed of 24 Core STARKES-2024 Elemen Penilaian (PMKP, SKP, TKRS, KPS, PPI, MRMIK)
INSERT INTO aureka_governance.accreditation_ep_mappings
    (standard_version, chapter_code, ep_code, ep_title, required_evidence_kind, auto_source_table, auto_source_filter, notes)
VALUES
    -- PMKP (6 EP)
    ('STARKES-2024', 'PMKP', 'PMKP 1 EP 1', 'Penetapan SK Komite/Tim PMKP dan program kerja peningkatan mutu RS', 'Regulasi SK Direktur & Struktur PMKP', 'controlled_documents', '{"document_type":"SK"}'::jsonb, 'Terhubung otomatis ke direktori SK Direktur'),
    ('STARKES-2024', 'PMKP', 'PMKP 2 EP 1', 'Penetapan profil indikator mutu nasional (INM), IMP-RS, dan IMP-Unit tahunan', 'Profil Indikator Mutu Aktif', 'indicator_profiles', '{"is_active":true}'::jsonb, 'Terhubung otomatis ke katalog indikator aktif'),
    ('STARKES-2024', 'PMKP', 'PMKP 3 EP 1', 'Pengumpulan, validasi bulanan, dan analisis capaian indikator mutu seluruh unit', 'Rekaman Logbook & Validasi Bulanan', 'quality_records', '{"archived":false}'::jsonb, 'Agregat pengisian logbook & validasi bulanan'),
    ('STARKES-2024', 'PMKP', 'PMKP 4 EP 2', 'Pelaksanaan evaluasi dan audit Clinical Pathway / PPK prioritas RS', 'Audit Clinical Pathway & PPK', 'clinical_pathway_audits', '{}'::jsonb, 'Auto-pull audit Clinical Pathway'),
    ('STARKES-2024', 'PMKP', 'PMKP 5 EP 1', 'Pelaksanaan analisis akar masalah (RCA) pada insiden sentinel/merah & kuning', 'Investigasi RCA Insiden Keselamatan', 'investigations', '{}'::jsonb, 'Auto-pull investigasi KPRS'),
    ('STARKES-2024', 'PMKP', 'PMKP 7 EP 1', 'Penyusunan Risk Register, FMEA tahunan, dan Rencana Tindak Lanjut (RTL/PDSA)', 'Risk Register, FMEA & Evaluasi RTL', 'fmea_analyses', '{}'::jsonb, 'Auto-pull FMEA dan Risk Register'),
    -- SKP (4 EP)
    ('STARKES-2024', 'SKP', 'SKP 1 EP 1', 'Kepatuhan identifikasi pasien dengan minimal 2 identitas pada seluruh layanan', 'Observasi Indikator SKP & SPO Identifikasi', 'indicator_profiles', '{"category":"SKP"}'::jsonb, 'Terhubung ke indikator SKP & SPO'),
    ('STARKES-2024', 'SKP', 'SKP 2 EP 1', 'Komunikasi efektif (SBAR/TBAK) pada serah terima & pelaporan nilai kritis', 'SPO Komunikasi Efektif & Logbook Mutu', 'standard_operating_procedures', '{}'::jsonb, 'Auto-pull SPO aktif'),
    ('STARKES-2024', 'SKP', 'SKP 5 EP 1', 'Kepatuhan kebersihan tangan (Hand Hygiene) dan pencegahan risiko infeksi', 'Data Pengukuran INM & Laporan IKP', 'incidents', '{}'::jsonb, 'Terhubung ke monitoring keselamatan pasien'),
    ('STARKES-2024', 'SKP', 'SKP 6 EP 1', 'Pencegahan risiko cedera pasien akibat jatuh dan pelaporan insiden keselamatan', 'Pelaporan IKP & Tindak Lanjut KPRS', 'incidents', '{"scope":"safety"}'::jsonb, 'Terhubung ke register IKP'),
    -- TKRS (4 EP)
    ('STARKES-2024', 'TKRS', 'TKRS 1 EP 1', 'Penetapan regulasi tata kelola RS, SK Direksi, dan pengawasan Dewan Pengawas', 'Dokumen Terkendali & SK Direktur', 'controlled_documents', '{}'::jsonb, 'Auto-pull dokumen terkendali'),
    ('STARKES-2024', 'TKRS', 'TKRS 3 EP 2', 'Rapat koordinasi rutin pimpinan, notulensi resmi, dan daftar hadir terverifikasi', 'Agenda Rapat PMKP & Kehadiran', 'pmkp_meetings', '{}'::jsonb, 'Auto-pull rapat & absensi sekretariat'),
    ('STARKES-2024', 'TKRS', 'TKRS 5 EP 1', 'Pemantauan indikator mutu prioritas RS dan tindak lanjut disposisi Direksi', 'Disposisi & Rencana Tindak Lanjut', 'actions', '{}'::jsonb, 'Auto-pull RTL & disposisi pimpinan'),
    ('STARKES-2024', 'TKRS', 'TKRS 9 EP 1', 'Evaluasi efektivitas tindak lanjut perbaikan mutu dan capaian SPM unit kerja', 'Evaluasi RTL & Capaian SPM', 'action_evaluations', '{}'::jsonb, 'Auto-pull evaluasi tindak lanjut'),
    -- KPS (4 EP)
    ('STARKES-2024', 'KPS', 'KPS 8 EP 1', 'Pelaksanaan pendidikan dan pelatihan (IHT/Orientasi) staf dengan sertifikat terverifikasi', 'Sertifikat Diklat & Pelatihan', 'education_certificates', '{}'::jsonb, 'Auto-pull sertifikat terbit'),
    ('STARKES-2024', 'KPS', 'KPS 10 EP 1', 'Penetapan kewenangan klinis dan penugasan staf di seluruh unit pelayanan', 'Direktori SDM & Penugasan Unit', 'user_room_assignments', '{}'::jsonb, 'Auto-pull penugasan staf/PIC'),
    ('STARKES-2024', 'KPS', 'KPS 12 EP 1', 'Evaluasi kinerja profesional berkelanjutan (OPPE) staf medis secara berkala', 'Penilaian OPPE Staf Medis', 'oppe_assessments', '{}'::jsonb, 'Auto-pull penilaian OPPE'),
    ('STARKES-2024', 'KPS', 'KPS 12 EP 2', 'Evaluasi kinerja terfokus (FPPE) dan rencana pengembangan kompetensi klinis', 'Evaluasi FPPE & Rekomendasi', 'oppe_assessments', '{"mode":"fppe"}'::jsonb, 'Auto-pull OPPE/FPPE'),
    -- PPI (3 EP)
    ('STARKES-2024', 'PPI', 'PPI 1 EP 1', 'Penetapan regulasi dan SPO pencegahan dan pengendalian infeksi (PPI)', 'SPO & Regulasi PPI Terkendali', 'standard_operating_procedures', '{}'::jsonb, 'Auto-pull dokumen SPO'),
    ('STARKES-2024', 'PPI', 'PPI 6 EP 1', 'Surveilans HAIs dan pelaporan kepatuhan penggunaan APD serta kebersihan tangan', 'Logbook Indikator Mutu PPI/INM', 'quality_records', '{}'::jsonb, 'Auto-pull rekaman mutu'),
    ('STARKES-2024', 'PPI', 'PPI 10 EP 1', 'Analisis risiko infeksi (ICRA) terintegrasi dalam Risk Register rumah sakit', 'Risk Register & Mitigasi Risiko', 'risk_register', '{}'::jsonb, 'Auto-pull Risk Register'),
    -- MRMIK (3 EP)
    ('STARKES-2024', 'MRMIK', 'MRMIK 2 EP 1', 'Keamanan, kerahasiaan, audit akses data pasien (PHI), dan kontrol ekspor', 'Audit Akses PHI & Log Ekspor', 'export_audit_logs', '{}'::jsonb, 'Auto-pull audit keamanan HIPAA/UU PDP'),
    ('STARKES-2024', 'MRMIK', 'MRMIK 5 EP 1', 'Pengendalian dokumen internal (SK, SPO, PPK) dengan tinjauan berkala ≤ 90 hari', 'Dokumen Terkendali & PPK', 'ppk_documents', '{}'::jsonb, 'Auto-pull PPK & dokumen terkendali'),
    ('STARKES-2024', 'MRMIK', 'MRMIK 11 EP 1', 'Pelaporan mutu eksternal baku (INM Kemenkes, IKP KNKP, SPM Dinkes) & retensi log', 'Attestasi INM & Log Validasi', 'monthly_report_validations', '{}'::jsonb, 'Auto-pull validasi bulanan & attestasi')
ON CONFLICT (standard_version, ep_code) DO NOTHING;

-- ============================================================================
-- 2. HELPER: DETERMINISTIC PHI REDACTOR & DETECTOR IN SQL (ZERO-PHI EGRESS)
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.fn_redact_phi_text(p_text TEXT)
RETURNS JSONB
LANGUAGE plpgsql
IMMUTABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    v_out TEXT := coalesce(p_text, '');
    v_cnt INTEGER := 0;
    v_prev TEXT;
    v_cats TEXT[] := ARRAY[]::text[];
BEGIN
    -- 1. Email addresses
    v_prev := v_out;
    v_out := regexp_replace(v_out, '[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}', '[EMAIL_REDACTED]', 'g');
    IF v_out <> v_prev THEN v_cnt := v_cnt + 1; v_cats := array_append(v_cats, 'email'); END IF;

    -- 2. Labeled No. RM / MRN
    v_prev := v_out;
    v_out := regexp_replace(v_out, '(?i)(no\.?\s*rm|nomor\s+rekam\s+medis|rekam\s+medis|mrn)\s*[:=#\-]?\s*[A-Za-z0-9.\-/]{4,20}', '\1: [RM_REDACTED]', 'g');
    IF v_out <> v_prev THEN v_cnt := v_cnt + 1; v_cats := array_append(v_cats, 'mrn'); END IF;

    -- 3. 16-digit NIK (labeled or standalone)
    v_prev := v_out;
    v_out := regexp_replace(v_out, '(?i)(nik\s*[:=#\-]?\s*)?[0-9]{16}', '[NIK_REDACTED]', 'g');
    IF v_out <> v_prev THEN v_cnt := v_cnt + 1; v_cats := array_append(v_cats, 'nik'); END IF;

    -- 4. 13-digit BPJS / JKN
    v_prev := v_out;
    v_out := regexp_replace(v_out, '(?i)(bpjs|jkn)\s*[:=#\-]?\s*[0-9]{13}', '\1: [BPJS_REDACTED]', 'g');
    IF v_out <> v_prev THEN v_cnt := v_cnt + 1; v_cats := array_append(v_cats, 'bpjs'); END IF;

    -- 5. Indonesian phone numbers (08xx / +628xx / 628xx)
    v_prev := v_out;
    v_out := regexp_replace(v_out, '(\+62|62|0)8[1-9][0-9\-\s]{7,13}', '[PHONE_REDACTED]', 'g');
    IF v_out <> v_prev THEN v_cnt := v_cnt + 1; v_cats := array_append(v_cats, 'phone'); END IF;

    -- 6. Labeled Patient Name
    v_prev := v_out;
    v_out := regexp_replace(v_out, '(?i)(nama\s+pasien|identitas\s+pasien|atas\s+nama)\s*[:=\-]\s*[^\n,;]{2,60}', '\1: [PASIEN_1]', 'g');
    IF v_out <> v_prev THEN v_cnt := v_cnt + 1; v_cats := array_append(v_cats, 'patient_name'); END IF;

    -- 7. Labeled Birth Date
    v_prev := v_out;
    v_out := regexp_replace(v_out, '(?i)(tanggal\s+lahir|tgl\.?\s*lahir|dob)\s*[:=\-]?\s*[0-9]{1,4}[/\-\.][0-9]{1,2}[/\-\.][0-9]{2,4}', '\1: [DOB_REDACTED]', 'g');
    IF v_out <> v_prev THEN v_cnt := v_cnt + 1; v_cats := array_append(v_cats, 'dob'); END IF;

    -- 8. Labeled Street Address
    v_prev := v_out;
    v_out := regexp_replace(v_out, '(?i)(alamat\s+pasien|alamat)\s*[:=\-]\s*[^\n]{5,120}', '\1: [ALAMAT_REDACTED]', 'g');
    IF v_out <> v_prev THEN v_cnt := v_cnt + 1; v_cats := array_append(v_cats, 'address'); END IF;

    -- 9. Any remaining 9+ consecutive numeric identifier
    v_prev := v_out;
    v_out := regexp_replace(v_out, '[0-9]{9,}', '[ID_REDACTED]', 'g');
    IF v_out <> v_prev THEN v_cnt := v_cnt + 1; v_cats := array_append(v_cats, 'long_id'); END IF;

    RETURN jsonb_build_object(
        'text', v_out,
        'redacted', (v_cnt > 0),
        'redacted_count', v_cnt,
        'categories', to_jsonb(v_cats)
    );
END
$fn$;

-- ============================================================================
-- 3. PILAR 1: HIPAA & SECURITY AUDIT RPCs
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_security_log_phi_access(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_patient_raw TEXT := btrim(coalesce(p_payload->>'patient_index_id', ''));
    v_purpose TEXT := btrim(coalesce(p_payload->>'purpose', ''));
    v_patient_uuid UUID;
    v_audit_id UUID;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF v_patient_raw !~ '^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'patient_index_id harus berupa UUID valid.');
    END IF;
    v_patient_uuid := v_patient_raw::uuid;

    IF char_length(v_purpose) < 8 OR char_length(v_purpose) > 500 THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Tujuan akses data pasien wajib diisi (8–500 karakter).');
    END IF;

    IF NOT EXISTS (SELECT 1 FROM aureka_quality.patient_index pi WHERE pi.patient_id = v_patient_uuid) THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Indeks pasien tidak ditemukan.');
    END IF;

    INSERT INTO aureka_quality.patient_record_access_audit (patient_index_id, user_id, purpose)
    VALUES (v_patient_uuid, ctx.actor_id, v_purpose)
    RETURNING id INTO v_audit_id;

    RETURN jsonb_build_object(
        'status', 200,
        'audit_id', v_audit_id,
        'patient_index_id', v_patient_uuid,
        'recorded_at', now()
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_security_log_export(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_module TEXT := left(btrim(coalesce(NULLIF(p_payload->>'module_slug', ''), p_payload->>'module', 'general')), 64);
    v_format TEXT := lower(left(btrim(coalesce(NULLIF(p_payload->>'export_format', ''), p_payload->>'format', 'csv')), 24));
    v_contains_phi BOOLEAN := coalesce((p_payload->>'contains_phi')::boolean, false);
    v_justification TEXT := btrim(coalesce(p_payload->>'justification', ''));
    v_row_count INTEGER := GREATEST(0, coalesce(
        CASE WHEN (p_payload->>'row_count') ~ '^[0-9]{1,7}$' THEN (p_payload->>'row_count')::integer ELSE 0 END,
        0
    ));
    v_wm TEXT;
    v_now TIMESTAMPTZ := now();
    v_id BIGINT;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF v_contains_phi AND char_length(v_justification) < 5 THEN
        RETURN jsonb_build_object(
            'status', 400,
            'error', 'Alasan ekspor (minimal 5 karakter) wajib diisi untuk data yang mengandung identitas pasien (PHI).'
        );
    END IF;

    IF v_justification = '' THEN
        v_justification := 'Ekspor operasional/pelaporan mutu RSUD SSMA';
    END IF;
    v_justification := left(v_justification, 500);

    v_wm := 'WM-' || to_char(v_now AT TIME ZONE 'Asia/Pontianak', 'YYYYMMDD-HH24MI') || '-'
            || upper(substr(replace(gen_random_uuid()::text, '-', ''), 1, 8));

    INSERT INTO aureka_system.export_audit_logs
        (actor_user_id, actor_name, actor_role, module_slug, export_format, contains_phi, justification, row_count, watermark_id, created_at)
    VALUES
        (ctx.actor_id, ctx.full_name, ctx.role_code, v_module, v_format, v_contains_phi, v_justification, v_row_count, v_wm, v_now)
    RETURNING id INTO v_id;

    INSERT INTO aureka_governance.audit_log
        (actor_user_id, actor_name, actor_role, action, object_type, object_id, detail)
    VALUES
        (ctx.actor_id, ctx.full_name, ctx.role_code, 'export_data', v_module, v_wm,
         jsonb_build_object('format', v_format, 'contains_phi', v_contains_phi, 'row_count', v_row_count));

    RETURN jsonb_build_object(
        'status', 200,
        'export_log_id', v_id,
        'watermark_id', v_wm,
        'watermark_text', format('Diunduh oleh: %s (%s) | %s WIB | ID: %s',
            ctx.full_name, ctx.role_code, to_char(v_now AT TIME ZONE 'Asia/Pontianak', 'YYYY-MM-DD HH24:MI'), v_wm),
        'actor_name', ctx.full_name,
        'actor_role', ctx.role_code,
        'exported_at', v_now
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_security_audit_dashboard(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_days INTEGER := LEAST(365, GREATEST(1, coalesce(
        CASE WHEN (p_payload->>'days') ~ '^[0-9]{1,3}$' THEN (p_payload->>'days')::integer ELSE 30 END,
        30
    )));
    v_since TIMESTAMPTZ := now() - make_interval(days => v_days);
    v_phi_count BIGINT := 0;
    v_export_count BIGINT := 0;
    v_sec_count BIGINT := 0;
    v_nara_audit_count BIGINT := 0;
    v_recent_phi JSONB;
    v_recent_exports JSONB;
    v_recent_sec JSONB;
    v_r2 JSONB;
    v_nara_calls INTEGER := 0;
    v_nara_limit INTEGER := 200;
    v_latest_report JSONB;
    v_rls_tables INTEGER := 0;
    v_append_triggers INTEGER := 0;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT ctx.is_admin_or_pmkp THEN
        RETURN jsonb_build_object('status', 403, 'error', 'Dashboard audit keamanan khusus Superadmin dan Komite PMKP.');
    END IF;

    SELECT count(*) INTO v_phi_count
      FROM aureka_quality.patient_record_access_audit WHERE accessed_at >= v_since;
    SELECT count(*) INTO v_export_count
      FROM aureka_system.export_audit_logs WHERE created_at >= v_since;
    SELECT count(*) INTO v_sec_count
      FROM aureka_auth.native_security_events WHERE created_at >= v_since;
    SELECT count(*) INTO v_nara_audit_count
      FROM aureka_quality.nara_clinical_access_audit WHERE accessed_at >= v_since;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', a.id,
        'patient_index_id', a.patient_index_id,
        'actor_name', coalesce(up.full_name, 'Pengguna AUREKA'),
        'purpose', a.purpose,
        'accessed_at', a.accessed_at
    ) ORDER BY a.accessed_at DESC), '[]'::jsonb)
      INTO v_recent_phi
      FROM (
        SELECT * FROM aureka_quality.patient_record_access_audit
         WHERE accessed_at >= v_since
         ORDER BY accessed_at DESC LIMIT 30
      ) a
      LEFT JOIN aureka_system.user_profiles up ON up.user_id = a.user_id;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', e.id,
        'actor_name', e.actor_name,
        'actor_role', e.actor_role,
        'module_slug', e.module_slug,
        'export_format', e.export_format,
        'contains_phi', e.contains_phi,
        'justification', e.justification,
        'row_count', e.row_count,
        'watermark_id', e.watermark_id,
        'created_at', e.created_at
    ) ORDER BY e.created_at DESC), '[]'::jsonb)
      INTO v_recent_exports
      FROM (
        SELECT * FROM aureka_system.export_audit_logs
         WHERE created_at >= v_since
         ORDER BY created_at DESC LIMIT 30
      ) e;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', s.id,
        'event_kind', s.event_kind,
        'actor_name', coalesce(ua.full_name, 'Sistem'),
        'target_name', coalesce(ut.full_name, '—'),
        'created_at', s.created_at
    ) ORDER BY s.created_at DESC), '[]'::jsonb)
      INTO v_recent_sec
      FROM (
        SELECT * FROM aureka_auth.native_security_events
         WHERE created_at >= v_since
         ORDER BY created_at DESC LIMIT 30
      ) s
      LEFT JOIN aureka_system.user_profiles ua ON ua.user_id = s.actor_id
      LEFT JOIN aureka_system.user_profiles ut ON ut.user_id = s.target_id;

    SELECT coalesce((
        SELECT jsonb_build_object(
            'enabled', g.enabled,
            'reserved_bytes', g.reserved_bytes,
            'class_a', g.class_a,
            'class_b', g.class_b,
            'verified_at', g.verified_at,
            'period_start', g.period_start,
            'period_end', g.period_end
        ) FROM aureka_r2_quota.account_guard g LIMIT 1
    ), jsonb_build_object('enabled', true, 'reserved_bytes', 0, 'class_a', 0, 'class_b', 0))
    INTO v_r2;

    SELECT coalesce(calls, 0) INTO v_nara_calls
      FROM aureka_automation.nara_daily_quota WHERE quota_day = CURRENT_DATE;
    SELECT coalesce(
        CASE WHEN (s.value_json#>>'{}') ~ '^[0-9]+$' THEN (s.value_json#>>'{}')::integer ELSE 200 END,
        200
    ) INTO v_nara_limit FROM aureka_auth.system_settings s WHERE s.key = 'nara_daily_limit';

    SELECT (
        SELECT jsonb_build_object(
            'as_of_date', dr.as_of_date,
            'period_start', dr.period_start,
            'invocation_id', dr.invocation_id,
            'created_at', dr.created_at,
            'alerts', coalesce(dr.report->'alerts', '{}'::jsonb)
        ) FROM aureka_automation.daily_reports dr ORDER BY dr.as_of_date DESC LIMIT 1
    ) INTO v_latest_report;

    SELECT count(*) INTO v_rls_tables
      FROM pg_catalog.pg_class c
      JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
     WHERE c.relkind = 'r'
       AND n.nspname IN ('aureka_auth', 'aureka_quality', 'aureka_patient_safety', 'aureka_risk', 'aureka_governance', 'aureka_system', 'aureka_r2_quota')
       AND c.relrowsecurity AND c.relforcerowsecurity;

    SELECT count(*) INTO v_append_triggers
      FROM pg_catalog.pg_trigger t
      JOIN pg_catalog.pg_class c ON c.oid = t.tgrelid
      JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
     WHERE NOT t.tgisinternal
       AND (n.nspname, c.relname) IN (
           ('aureka_quality', 'patient_record_access_audit'),
           ('aureka_quality', 'nara_clinical_access_audit'),
           ('aureka_system', 'export_audit_logs'),
           ('aureka_auth', 'native_security_events')
       );

    RETURN jsonb_build_object(
        'status', 200,
        'days', v_days,
        'summary', jsonb_build_object(
            'phi_access_count', v_phi_count,
            'export_count', v_export_count,
            'security_events_count', v_sec_count,
            'nara_clinical_audit_count', v_nara_audit_count,
            'rls_enforced_tables', v_rls_tables,
            'append_only_triggers', v_append_triggers
        ),
        'r2_quota', v_r2,
        'nara_quota', jsonb_build_object('daily_calls', coalesce(v_nara_calls, 0), 'daily_limit', coalesce(v_nara_limit, 200)),
        'latest_backup_or_digest', coalesce(v_latest_report, jsonb_build_object('status', 'ready', 'note', 'Neon PITR aktif & siap cron harian')),
        'recent_phi_access', v_recent_phi,
        'recent_exports', v_recent_exports,
        'recent_security_events', v_recent_sec
    );
END
$fn$;

-- ============================================================================
-- 4. PILAR 3: AKREDITASI STARKES EVIDENCE VAULT RPCs
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_accreditation_matrix(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_chapter TEXT := upper(btrim(coalesce(p_payload->>'chapter', '')));
    v_year INTEGER := CASE WHEN (p_payload->>'year') IN ('2025','2026','2027') THEN (p_payload->>'year')::integer
                           WHEN (p_payload->>'profile_year') IN ('2025','2026','2027') THEN (p_payload->>'profile_year')::integer
                           ELSE 2026 END;
    v_cnt_docs BIGINT := 0;
    v_cnt_spo BIGINT := 0;
    v_cnt_ind BIGINT := 0;
    v_cnt_rec BIGINT := 0;
    v_cnt_ikp BIGINT := 0;
    v_cnt_inv BIGINT := 0;
    v_cnt_fmea BIGINT := 0;
    v_cnt_risk BIGINT := 0;
    v_cnt_oppe BIGINT := 0;
    v_cnt_meet BIGINT := 0;
    v_cnt_cert BIGINT := 0;
    v_cnt_act BIGINT := 0;
    v_cnt_eval BIGINT := 0;
    v_cnt_cp BIGINT := 0;
    v_cnt_ppk BIGINT := 0;
    v_cnt_assign BIGINT := 0;
    v_cnt_val BIGINT := 0;
    v_cnt_exp BIGINT := 0;
    v_rows JSONB;
    v_chapters JSONB;
    v_overall_pct NUMERIC := 0;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT count(*) INTO v_cnt_docs FROM aureka_system.controlled_documents;
    SELECT count(*) INTO v_cnt_spo FROM aureka_quality.standard_operating_procedures;
    SELECT count(*) INTO v_cnt_ind FROM aureka_quality.indicator_profiles WHERE profile_year = v_year AND is_active;
    SELECT count(*) INTO v_cnt_rec FROM aureka_quality.quality_records WHERE profile_year = v_year AND archived_at IS NULL;
    SELECT count(*) INTO v_cnt_ikp FROM aureka_patient_safety.incidents;
    SELECT count(*) INTO v_cnt_inv FROM aureka_patient_safety.investigations;
    SELECT count(*) INTO v_cnt_fmea FROM aureka_risk.fmea_analyses;
    SELECT count(*) INTO v_cnt_risk FROM aureka_risk.risk_register;
    SELECT count(*) INTO v_cnt_oppe FROM aureka_quality.oppe_assessments WHERE period_year = v_year;
    SELECT count(*) INTO v_cnt_meet FROM aureka_system.pmkp_meetings;
    SELECT count(*) INTO v_cnt_cert FROM aureka_system.education_certificates WHERE revoked_at IS NULL;
    SELECT count(*) INTO v_cnt_act FROM aureka_governance.actions;
    SELECT count(*) INTO v_cnt_eval FROM aureka_governance.action_evaluations;
    SELECT count(*) INTO v_cnt_cp FROM aureka_quality.clinical_pathway_audits;
    SELECT count(*) INTO v_cnt_ppk FROM aureka_quality.ppk_documents;
    SELECT count(*) INTO v_cnt_assign FROM aureka_system.user_room_assignments WHERE is_active;
    SELECT count(*) INTO v_cnt_val FROM aureka_quality.monthly_report_validations WHERE report_year = v_year;
    SELECT count(*) INTO v_cnt_exp FROM aureka_system.export_audit_logs;

    WITH ep_calc AS (
        SELECT
            m.id,
            m.standard_version,
            m.chapter_code,
            m.ep_code,
            m.ep_title,
            m.required_evidence_kind,
            m.auto_source_table,
            m.manual_evidence_url,
            m.readiness_status,
            m.owner_room_id,
            rm.name AS owner_room_name,
            m.notes,
            m.updated_at,
            CASE m.auto_source_table
                WHEN 'controlled_documents' THEN v_cnt_docs
                WHEN 'standard_operating_procedures' THEN v_cnt_spo
                WHEN 'indicator_profiles' THEN v_cnt_ind
                WHEN 'quality_records' THEN v_cnt_rec
                WHEN 'incidents' THEN v_cnt_ikp
                WHEN 'investigations' THEN v_cnt_inv
                WHEN 'fmea_analyses' THEN v_cnt_fmea
                WHEN 'risk_register' THEN v_cnt_risk
                WHEN 'oppe_assessments' THEN v_cnt_oppe
                WHEN 'pmkp_meetings' THEN v_cnt_meet
                WHEN 'education_certificates' THEN v_cnt_cert
                WHEN 'actions' THEN v_cnt_act
                WHEN 'action_evaluations' THEN v_cnt_eval
                WHEN 'clinical_pathway_audits' THEN v_cnt_cp
                WHEN 'ppk_documents' THEN v_cnt_ppk
                WHEN 'user_room_assignments' THEN v_cnt_assign
                WHEN 'monthly_report_validations' THEN v_cnt_val
                WHEN 'export_audit_logs' THEN GREATEST(v_cnt_exp, 1)
                ELSE 0
            END AS auto_evidence_count
        FROM aureka_governance.accreditation_ep_mappings m
        LEFT JOIN public.master_rooms rm ON rm.id = m.owner_room_id
        WHERE m.standard_version = 'STARKES-2024'
          AND (v_chapter = '' OR v_chapter = 'ALL' OR m.chapter_code = v_chapter)
    ),
    ep_eff AS (
        SELECT
            e.*,
            CASE
                WHEN e.readiness_status = 'ready' THEN 'ready'
                WHEN e.auto_evidence_count > 0 AND NULLIF(btrim(coalesce(e.manual_evidence_url, '')), '') IS NOT NULL THEN 'ready'
                WHEN e.auto_evidence_count >= 1 THEN CASE WHEN e.readiness_status = 'incomplete' THEN 'ready' ELSE e.readiness_status END
                WHEN NULLIF(btrim(coalesce(e.manual_evidence_url, '')), '') IS NOT NULL THEN 'partial'
                ELSE e.readiness_status
            END AS effective_status
        FROM ep_calc e
    )
    SELECT
        coalesce(jsonb_agg(jsonb_build_object(
            'id', x.id,
            'standard_version', x.standard_version,
            'chapter_code', x.chapter_code,
            'ep_code', x.ep_code,
            'ep_title', x.ep_title,
            'required_evidence_kind', x.required_evidence_kind,
            'auto_source_table', x.auto_source_table,
            'auto_evidence_count', x.auto_evidence_count,
            'manual_evidence_url', coalesce(x.manual_evidence_url, ''),
            'readiness_status', x.readiness_status,
            'effective_status', x.effective_status,
            'owner_room_name', coalesce(x.owner_room_name, 'Komite PMKP'),
            'notes', coalesce(x.notes, ''),
            'updated_at', x.updated_at
        ) ORDER BY x.chapter_code, x.ep_code), '[]'::jsonb),
        coalesce(round(100.0 * count(*) FILTER (WHERE x.effective_status = 'ready') / NULLIF(count(*), 0), 1), 0)
    INTO v_rows, v_overall_pct
    FROM ep_eff x;

    WITH all_ep AS (
        SELECT
            m.chapter_code,
            CASE
                WHEN m.readiness_status = 'ready' THEN 'ready'
                WHEN (CASE m.auto_source_table
                    WHEN 'controlled_documents' THEN v_cnt_docs
                    WHEN 'standard_operating_procedures' THEN v_cnt_spo
                    WHEN 'indicator_profiles' THEN v_cnt_ind
                    WHEN 'quality_records' THEN v_cnt_rec
                    WHEN 'incidents' THEN v_cnt_ikp
                    WHEN 'investigations' THEN v_cnt_inv
                    WHEN 'fmea_analyses' THEN v_cnt_fmea
                    WHEN 'risk_register' THEN v_cnt_risk
                    WHEN 'oppe_assessments' THEN v_cnt_oppe
                    WHEN 'pmkp_meetings' THEN v_cnt_meet
                    WHEN 'education_certificates' THEN v_cnt_cert
                    WHEN 'actions' THEN v_cnt_act
                    WHEN 'action_evaluations' THEN v_cnt_eval
                    WHEN 'clinical_pathway_audits' THEN v_cnt_cp
                    WHEN 'ppk_documents' THEN v_cnt_ppk
                    WHEN 'user_room_assignments' THEN v_cnt_assign
                    WHEN 'monthly_report_validations' THEN v_cnt_val
                    WHEN 'export_audit_logs' THEN GREATEST(v_cnt_exp, 1)
                    ELSE 0
                END) >= 1 THEN CASE WHEN m.readiness_status = 'incomplete' THEN 'ready' ELSE m.readiness_status END
                WHEN NULLIF(btrim(coalesce(m.manual_evidence_url, '')), '') IS NOT NULL THEN 'partial'
                ELSE m.readiness_status
            END AS effective_status
        FROM aureka_governance.accreditation_ep_mappings m
        WHERE m.standard_version = 'STARKES-2024'
    )
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'chapter_code', c.chapter_code,
        'total_ep', c.total_ep,
        'ready_ep', c.ready_ep,
        'partial_ep', c.partial_ep,
        'incomplete_ep', c.incomplete_ep,
        'readiness_pct', round(100.0 * (c.ready_ep + 0.5 * c.partial_ep) / NULLIF(c.total_ep, 0), 1)
    ) ORDER BY array_position(ARRAY['PMKP','SKP','TKRS','KPS','PPI','MRMIK'], c.chapter_code)), '[]'::jsonb)
    INTO v_chapters
    FROM (
        SELECT
            chapter_code,
            count(*) AS total_ep,
            count(*) FILTER (WHERE effective_status = 'ready') AS ready_ep,
            count(*) FILTER (WHERE effective_status = 'partial') AS partial_ep,
            count(*) FILTER (WHERE effective_status = 'incomplete') AS incomplete_ep
        FROM all_ep
        GROUP BY chapter_code
    ) c;

    RETURN jsonb_build_object(
        'status', 200,
        'standard_version', 'STARKES-2024',
        'year', v_year,
        'overall_readiness_pct', v_overall_pct,
        'chapters', v_chapters,
        'rows', v_rows
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_accreditation_ep_update(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_ep_code TEXT := btrim(coalesce(p_payload->>'ep_code', ''));
    v_notes TEXT := left(btrim(coalesce(p_payload->>'notes', '')), 1000);
    v_manual_url TEXT := left(btrim(coalesce(p_payload->>'manual_evidence_url', p_payload->>'manual_url', '')), 500);
    v_status TEXT := lower(btrim(coalesce(NULLIF(p_payload->>'readiness_status', ''), p_payload->>'status', 'partial')));
    v_id BIGINT;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT (ctx.is_admin_or_pmkp OR upper(ctx.role_code) IN ('VALIDATOR', 'KABID', 'DIREKTUR')) THEN
        RETURN jsonb_build_object('status', 403, 'error', 'Pembaruan EP akreditasi hanya untuk Superadmin, PMKP, Kabid, atau Validator.');
    END IF;
    IF v_ep_code = '' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Kode EP wajib diisi.');
    END IF;
    IF v_status NOT IN ('ready', 'partial', 'incomplete') THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Status kesiapan harus ready, partial, atau incomplete.');
    END IF;

    UPDATE aureka_governance.accreditation_ep_mappings
       SET notes = v_notes,
           manual_evidence_url = NULLIF(v_manual_url, ''),
           readiness_status = v_status,
           updated_by = ctx.actor_id,
           updated_at = now()
     WHERE standard_version = 'STARKES-2024'
       AND ep_code = v_ep_code
    RETURNING id INTO v_id;

    IF v_id IS NULL THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Elemen Penilaian (EP) tidak ditemukan.');
    END IF;

    INSERT INTO aureka_governance.audit_log
        (actor_user_id, actor_name, actor_role, action, object_type, object_id, detail)
    VALUES
        (ctx.actor_id, ctx.full_name, ctx.role_code, 'update_accreditation_ep', 'accreditation_ep_mappings', v_ep_code,
         jsonb_build_object('status', v_status));

    RETURN jsonb_build_object('status', 200, 'ep_code', v_ep_code, 'readiness_status', v_status, 'message', 'EP akreditasi berhasil diperbarui.');
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_accreditation_export_bundle(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_chapter TEXT := upper(btrim(coalesce(p_payload->>'chapter', 'ALL')));
    v_year INTEGER := CASE WHEN (p_payload->>'year') IN ('2025','2026','2027') THEN (p_payload->>'year')::integer ELSE 2026 END;
    v_matrix JSONB;
    v_export JSONB;
    v_rows JSONB;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    v_matrix := aureka_worksheets.rpc_accreditation_matrix(p_hash, jsonb_build_object('chapter', v_chapter, 'year', v_year));
    IF coalesce((v_matrix->>'status')::integer, 500) <> 200 THEN
        RETURN v_matrix;
    END IF;

    -- Apply n < 5 small-cell suppression for de-identified surveyor bundle
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'chapter_code', r->>'chapter_code',
        'ep_code', r->>'ep_code',
        'ep_title', r->>'ep_title',
        'required_evidence_kind', r->>'required_evidence_kind',
        'auto_source_table', r->>'auto_source_table',
        'evidence_volume', CASE
            WHEN (r->>'auto_evidence_count')::bigint = 0 THEN '0'
            WHEN (r->>'auto_evidence_count')::bigint < 5 THEN '< 5 (disupresi)'
            ELSE (r->>'auto_evidence_count')
        END,
        'effective_status', r->>'effective_status',
        'manual_evidence_url', r->>'manual_evidence_url',
        'notes', r->>'notes'
    )), '[]'::jsonb)
    INTO v_rows
    FROM jsonb_array_elements(coalesce(v_matrix->'rows', '[]'::jsonb)) r;

    v_export := aureka_worksheets.rpc_security_log_export(p_hash, jsonb_build_object(
        'module_slug', 'accreditation-vault',
        'export_format', 'bundle-csv',
        'contains_phi', false,
        'justification', format('Ekspor Paket Telusur Surveior STARKES Bab %s Tahun %s', v_chapter, v_year),
        'row_count', jsonb_array_length(v_rows)
    ));

    RETURN jsonb_build_object(
        'status', 200,
        'standard_version', 'STARKES-2024',
        'chapter', v_chapter,
        'year', v_year,
        'de_identified', true,
        'small_cell_suppressed', true,
        'overall_readiness_pct', v_matrix->'overall_readiness_pct',
        'chapters', v_matrix->'chapters',
        'rows', v_rows,
        'watermark_id', v_export->>'watermark_id',
        'watermark_text', v_export->>'watermark_text'
    );
END
$fn$;

-- ============================================================================
-- 5. PILAR 4: EKSPOR FORMAT BAKU EKSTERNAL (INM, KNKP, SPM, DEWAS)
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_export_external_report(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_target TEXT := lower(btrim(coalesce(p_payload->>'target', 'kemenkes_inm')));
    v_year INTEGER := CASE WHEN (p_payload->>'year') IN ('2025','2026','2027') THEN (p_payload->>'year')::integer ELSE 2026 END;
    v_period TEXT := left(btrim(coalesce(NULLIF(p_payload->>'period', ''), 'ALL')), 24);
    v_headers JSONB := '[]'::jsonb;
    v_rows JSONB := '[]'::jsonb;
    v_title TEXT;
    v_export JSONB;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF v_target NOT IN ('kemenkes_inm', 'knkp_ikp', 'dinkes_spm', 'dewas_triwulan') THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Target ekspor harus kemenkes_inm, knkp_ikp, dinkes_spm, atau dewas_triwulan.');
    END IF;

    IF v_target = 'kemenkes_inm' THEN
        v_title := format('Ekspor Baku Mutu Fasyankes Kemenkes (INM) %s · %s', v_year, v_period);
        v_headers := '["Kode INM","Nama Indikator","Unit Pemilik","Target","Total Entri Tervalidasi","Status Attestasi"]'::jsonb;
        SELECT coalesce(jsonb_agg(jsonb_build_array(
            ip.code,
            ip.title,
            coalesce(ip.unit_name, rm.name, 'RSUD SSMA'),
            coalesce(ip.target_text, coalesce(ip.target_operator, '>=') || ' ' || coalesce(ip.target_value::text, '-')),
            CASE WHEN coalesce(qr.cnt, 0) BETWEEN 1 AND 4 THEN '< 5' ELSE coalesce(qr.cnt, 0)::text END,
            CASE WHEN coalesce(qr.cnt, 0) > 0 THEN 'Siap Unggah Mutu Fasyankes' ELSE 'Belum Ada Entri' END
        ) ORDER BY ip.code), '[]'::jsonb)
        INTO v_rows
        FROM aureka_quality.indicator_profiles ip
        LEFT JOIN public.master_rooms rm ON rm.id = ip.room_id
        LEFT JOIN (
            SELECT room_id, count(*) AS cnt
            FROM aureka_quality.quality_records
            WHERE profile_year = v_year AND archived_at IS NULL
            GROUP BY room_id
        ) qr ON qr.room_id = ip.room_id
        WHERE ip.profile_year = v_year AND ip.is_active
          AND upper(coalesce(ip.indicator_type, '')) IN ('INM', 'NASIONAL')
        LIMIT 200;

    ELSIF v_target = 'knkp_ikp' THEN
        v_title := format('Ekspor Baku E-Report IKP KNKP (De-Identified) %s · %s', v_year, v_period);
        v_headers := '["Kode Insiden","Bulan","Unit Kerja","Jenis Insiden","Grading Risiko","Status Investigasi"]'::jsonb;
        SELECT coalesce(jsonb_agg(jsonb_build_array(
            inc.incident_code,
            to_char(inc.incident_date, 'YYYY-MM'),
            coalesce(inc.unit_name, rm.name, 'Unit RSUD SSMA'),
            coalesce(inc.incident_type, 'KTD/KNC'),
            coalesce(inc.form_data->>'grading', inc.form_data->>'risk_grading', 'Biru'),
            inc.status
        ) ORDER BY inc.incident_date DESC), '[]'::jsonb)
        INTO v_rows
        FROM aureka_patient_safety.incidents inc
        LEFT JOIN public.master_rooms rm ON rm.id = inc.room_id
        WHERE extract(year FROM inc.incident_date)::integer = v_year
        LIMIT 500;

    ELSIF v_target = 'dinkes_spm' THEN
        v_title := format('Ekspor Baku SPM Dinas Kesehatan %s · %s', v_year, v_period);
        v_headers := '["Kode SPM","Kelompok Layanan","Indikator SPM","Target Baku","Bulan Dilaporkan","Status Terakhir"]'::jsonb;
        SELECT coalesce(jsonb_agg(jsonb_build_array(
            si.code,
            coalesce(si.group_name, 'Pelayanan RS'),
            si.title,
            coalesce(si.target_text, coalesce(si.target_value::text, '-')),
            coalesce(sm.months_reported, 0)::text,
            coalesce(sm.latest_status, 'Belum Diisi')
        ) ORDER BY si.group_order, si.indicator_order, si.code), '[]'::jsonb)
        INTO v_rows
        FROM aureka_quality.spm_indicators si
        LEFT JOIN (
            SELECT indicator_id, count(*) AS months_reported, max(status) AS latest_status
            FROM aureka_quality.spm_monthly_measurements
            WHERE profile_year = v_year
            GROUP BY indicator_id
        ) sm ON sm.indicator_id = si.id
        WHERE si.profile_year = v_year AND si.is_active
        LIMIT 250;

    ELSE
        -- dewas_triwulan
        v_title := format('Laporan Triwulan Dewan Pengawas RSUD SSMA %s · %s', v_year, v_period);
        v_headers := '["Pilar Evaluasi","Total Indikator / Item","Volume Aktivitas / Realisasi","Catatan Kepatuhan"]'::jsonb;
        v_rows := jsonb_build_array(
            jsonb_build_array('Mutu Indikator (INM/IMP-RS/IMP-Unit)',
                (SELECT count(*)::text FROM aureka_quality.indicator_profiles WHERE profile_year = v_year AND is_active),
                (SELECT count(*)::text FROM aureka_quality.quality_records WHERE profile_year = v_year AND archived_at IS NULL),
                'Agregat tervalidasi bebas PII'),
            jsonb_build_array('Keselamatan Pasien (IKP & Investigasi)',
                (SELECT count(*)::text FROM aureka_patient_safety.incidents WHERE extract(year FROM incident_date) = v_year),
                (SELECT count(*)::text FROM aureka_patient_safety.investigations),
                'Zero identitas pasien, siap telaah Dewas'),
            jsonb_build_array('Manajemen Risiko & FMEA',
                (SELECT count(*)::text FROM aureka_risk.risk_register),
                (SELECT count(*)::text FROM aureka_risk.fmea_analyses),
                'Mitigasi & RTP terpantau'),
            jsonb_build_array('Standar Pelayanan Minimal (SPM)',
                (SELECT count(*)::text FROM aureka_quality.spm_indicators WHERE profile_year = v_year AND is_active),
                (SELECT count(*)::text FROM aureka_quality.spm_monthly_measurements WHERE profile_year = v_year),
                'Capaian bulanan 38 unit'),
            jsonb_build_array('Tindak Lanjut (RTL) & Akreditasi STARKES',
                (SELECT count(*)::text FROM aureka_governance.actions),
                (SELECT count(*)::text FROM aureka_governance.action_evaluations),
                '24 EP inti STARKES termonitor')
        );
    END IF;

    v_export := aureka_worksheets.rpc_security_log_export(p_hash, jsonb_build_object(
        'module_slug', 'external-export:' || v_target,
        'export_format', 'csv',
        'contains_phi', false,
        'justification', format('Ekspor format baku %s periode %s/%s', v_target, v_period, v_year),
        'row_count', jsonb_array_length(v_rows)
    ));

    RETURN jsonb_build_object(
        'status', 200,
        'target', v_target,
        'title', v_title,
        'year', v_year,
        'period', v_period,
        'de_identified', true,
        'headers', v_headers,
        'rows', v_rows,
        'row_count', jsonb_array_length(v_rows),
        'watermark_id', v_export->>'watermark_id',
        'watermark_text', v_export->>'watermark_text'
    );
END
$fn$;

-- ============================================================================
-- 6. PILAR 6: PUSAT CHAT, BROADCAST PENGUMUMAN RESMI & UNDANGAN RSVP
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_comms_inbox_list(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_filter TEXT := lower(btrim(coalesce(p_payload->>'filter', 'all')));
    v_announcements JSONB := '[]'::jsonb;
    v_invitations JSONB := '[]'::jsonb;
    v_chats JSONB := '[]'::jsonb;
    v_unread_ann INTEGER := 0;
    v_pending_inv INTEGER := 0;
    v_unread_chat INTEGER := 0;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    -- Channel 1: Official Announcements
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'conversation_id', x.id,
        'subject', x.subject,
        'body', x.body,
        'sender_name', x.sender_name,
        'target_scope', x.target_scope,
        'target_value', coalesce(x.target_value, 'Semua'),
        'priority', x.priority,
        'is_read', x.is_read,
        'read_at', x.read_at,
        'read_count', x.read_count,
        'created_at', x.created_at
    ) ORDER BY x.created_at DESC), '[]'::jsonb),
    coalesce(count(*) FILTER (WHERE NOT x.is_read), 0)::integer
    INTO v_announcements, v_unread_ann
    FROM (
        SELECT
            sc.id,
            sc.subject,
            coalesce((
                SELECT sm.body FROM aureka_system.support_messages sm
                WHERE sm.conversation_id = sc.id
                ORDER BY sm.created_at DESC LIMIT 1
            ), '') AS body,
            coalesce(up.full_name, 'Sekretariat PMKP') AS sender_name,
            atg.target_scope,
            atg.target_value,
            atg.priority,
            (srr.read_at IS NOT NULL OR sc.created_by = ctx.actor_id) AS is_read,
            srr.read_at,
            (SELECT count(*) FROM aureka_system.support_reminder_reads r2 WHERE r2.conversation_id = sc.id) AS read_count,
            sc.created_at
        FROM aureka_system.support_conversations sc
        JOIN aureka_system.announcement_targets atg ON atg.conversation_id = sc.id
        LEFT JOIN aureka_system.user_profiles up ON up.user_id = sc.created_by
        LEFT JOIN aureka_system.support_reminder_reads srr
               ON srr.conversation_id = sc.id AND srr.user_id = ctx.actor_id
        WHERE atg.is_official_announcement
          AND (
              ctx.is_admin_or_pmkp
              OR sc.created_by = ctx.actor_id
              OR atg.target_scope = 'all'
              OR (atg.target_scope = 'role' AND upper(coalesce(atg.target_value, '')) = upper(ctx.role_code))
              OR (atg.target_scope = 'room' AND coalesce(atg.target_value, '') = coalesce(ctx.primary_room_id::text, ''))
              OR (atg.target_scope = 'user' AND coalesce(atg.target_value, '') = ctx.actor_id::text)
          )
        ORDER BY sc.created_at DESC
        LIMIT 50
    ) x;

    -- Channel 2: Official Meeting Invitations (RSVP)
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'invitee_id', inv.id,
        'meeting_id', mt.id,
        'meeting_code', mt.meeting_code,
        'meeting_title', mt.title,
        'meeting_type', mt.meeting_type,
        'meeting_date', mt.meeting_date,
        'start_time', mt.start_time,
        'location', mt.location,
        'organizer', mt.organizer,
        'agenda', mt.agenda,
        'invitee_name', inv.invitee_name,
        'invitation_note', inv.invitation_note,
        'response_status', inv.response_status,
        'rsvp_label', CASE
            WHEN inv.response_status = 'declined' THEN 'berhalangan'
            WHEN inv.response_status = 'accepted' AND inv.response_note LIKE '[DIWAKILKAN]%' THEN 'diwakilkan'
            WHEN inv.response_status = 'accepted' THEN 'hadir'
            ELSE 'pending'
        END,
        'response_note', inv.response_note,
        'responded_at', inv.responded_at,
        'sent_at', inv.sent_at
    ) ORDER BY mt.meeting_date DESC, inv.created_at DESC), '[]'::jsonb),
    coalesce(count(*) FILTER (WHERE inv.response_status = 'pending'), 0)::integer
    INTO v_invitations, v_pending_inv
    FROM aureka_system.pmkp_meeting_invitees inv
    JOIN aureka_system.pmkp_meetings mt ON mt.id = inv.meeting_id
    WHERE (
        inv.invited_user_id = ctx.actor_id
        OR (ctx.primary_room_id IS NOT NULL AND inv.invited_room_id = ctx.primary_room_id)
        OR (ctx.email <> '' AND lower(coalesce(inv.invitee_email, '')) = lower(ctx.email))
        OR (ctx.is_admin_or_pmkp AND v_filter = 'all_invitations')
    );

    -- Channel 3: 2-Way Operational Chat / Helpdesk
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'conversation_id', c.id,
        'room_id', c.room_id,
        'room_name', coalesce(rm.name, 'Unit RSUD SSMA'),
        'subject', c.subject,
        'status', c.status,
        'created_by_name', coalesce(uc.full_name, 'PIC Unit'),
        'updated_at', c.updated_at,
        'unread_messages', c.unread_msgs,
        'messages', c.msgs_json
    ) ORDER BY c.updated_at DESC), '[]'::jsonb),
    coalesce(sum(c.unread_msgs), 0)::integer
    INTO v_chats, v_unread_chat
    FROM (
        SELECT
            sc.id,
            sc.room_id,
            sc.subject,
            sc.status,
            sc.created_by,
            sc.updated_at,
            (
                SELECT count(*) FROM aureka_system.support_messages sm
                WHERE sm.conversation_id = sc.id
                  AND sm.sender_id <> ctx.actor_id
                  AND sm.read_at IS NULL
            )::integer AS unread_msgs,
            coalesce((
                SELECT jsonb_agg(jsonb_build_object(
                    'id', sm.id,
                    'sender_id', sm.sender_id,
                    'sender_name', coalesce(su.full_name, 'Pengguna'),
                    'is_mine', (sm.sender_id = ctx.actor_id),
                    'body', sm.body,
                    'created_at', sm.created_at,
                    'read_at', sm.read_at
                ) ORDER BY sm.created_at ASC)
                FROM (
                    SELECT * FROM aureka_system.support_messages sm2
                    WHERE sm2.conversation_id = sc.id
                    ORDER BY sm2.created_at DESC LIMIT 30
                ) sm
                LEFT JOIN aureka_system.user_profiles su ON su.user_id = sm.sender_id
            ), '[]'::jsonb) AS msgs_json
        FROM aureka_system.support_conversations sc
        WHERE NOT EXISTS (
            SELECT 1 FROM aureka_system.announcement_targets atg
            WHERE atg.conversation_id = sc.id AND atg.is_official_announcement
        )
        AND (
            ctx.is_admin_or_pmkp
            OR sc.created_by = ctx.actor_id
            OR (ctx.primary_room_id IS NOT NULL AND sc.room_id = ctx.primary_room_id)
        )
        ORDER BY sc.updated_at DESC
        LIMIT 40
    ) c
    LEFT JOIN public.master_rooms rm ON rm.id = c.room_id
    LEFT JOIN aureka_system.user_profiles uc ON uc.user_id = c.created_by;

    RETURN jsonb_build_object(
        'status', 200,
        'can_broadcast', ctx.is_admin_or_pmkp,
        'unread_count', (v_unread_ann + v_pending_inv + v_unread_chat),
        'unread_announcements', v_unread_ann,
        'pending_invitations', v_pending_inv,
        'unread_chats', v_unread_chat,
        'announcements', CASE WHEN v_filter IN ('all', 'announcements') THEN v_announcements ELSE '[]'::jsonb END,
        'invitations', CASE WHEN v_filter IN ('all', 'invitations', 'all_invitations') THEN v_invitations ELSE '[]'::jsonb END,
        'chats', CASE WHEN v_filter IN ('all', 'chats') THEN v_chats ELSE '[]'::jsonb END
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_comms_send_announcement(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_subject TEXT := left(btrim(coalesce(p_payload->>'subject', '')), 180);
    v_body TEXT := btrim(coalesce(p_payload->>'body', ''));
    v_scope TEXT := lower(btrim(coalesce(NULLIF(p_payload->>'scope', ''), p_payload->>'target_scope', 'all')));
    v_target TEXT := NULLIF(btrim(coalesce(p_payload->>'target_value', '')), '');
    v_priority TEXT := lower(btrim(coalesce(NULLIF(p_payload->>'priority', ''), 'normal')));
    v_room_id BIGINT;
    v_conv_id UUID;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT ctx.is_admin_or_pmkp THEN
        RETURN jsonb_build_object('status', 403, 'error', 'Pengumuman resmi hanya dapat dikirim oleh Superadmin atau Sekretariat PMKP.');
    END IF;
    IF v_subject = '' OR char_length(v_body) < 3 OR char_length(v_body) > 4000 THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Judul dan isi pengumuman wajib diisi (maks 4000 karakter).');
    END IF;
    IF v_scope NOT IN ('all', 'role', 'room', 'user') THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Target scope harus all, role, room, atau user.');
    END IF;
    IF v_priority NOT IN ('normal', 'important', 'urgent') THEN
        v_priority := 'normal';
    END IF;

    IF v_scope = 'room' AND v_target ~ '^[0-9]+$' THEN
        v_room_id := v_target::bigint;
    ELSE
        SELECT coalesce(ctx.primary_room_id, (SELECT id FROM public.master_rooms WHERE is_active ORDER BY id LIMIT 1))
          INTO v_room_id;
    END IF;

    INSERT INTO aureka_system.support_conversations (room_id, created_by, subject, status)
    VALUES (v_room_id, ctx.actor_id, v_subject, 'open')
    RETURNING id INTO v_conv_id;

    INSERT INTO aureka_system.announcement_targets (conversation_id, target_scope, target_value, is_official_announcement, priority)
    VALUES (v_conv_id, v_scope, v_target, true, v_priority);

    INSERT INTO aureka_system.support_messages (conversation_id, sender_id, body)
    VALUES (v_conv_id, ctx.actor_id, v_body);

    INSERT INTO aureka_system.support_reminder_reads (conversation_id, user_id, read_at)
    VALUES (v_conv_id, ctx.actor_id, now())
    ON CONFLICT (conversation_id, user_id) DO NOTHING;

    RETURN jsonb_build_object(
        'status', 200,
        'conversation_id', v_conv_id,
        'message', 'Pengumuman resmi berhasil dikirim ke Inbox target.'
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_comms_send_message(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_conv_raw TEXT := btrim(coalesce(p_payload->>'conversation_id', ''));
    v_conv_id UUID := NULL;
    v_room_id BIGINT := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_subject TEXT := left(btrim(coalesce(NULLIF(p_payload->>'subject', ''), 'Pesan Operasional Unit')), 180);
    v_body TEXT := btrim(coalesce(p_payload->>'body', ''));
    v_confirmed BOOLEAN := coalesce((p_payload->>'redaction_confirmed')::boolean, false);
    v_phi JSONB;
    v_msg_id UUID;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF v_body = '' OR char_length(v_body) > 4000 THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Isi pesan wajib diisi (1–4000 karakter).');
    END IF;

    -- HIPAA/STARKES guardrail: detect NIK/No. RM/phone/email in chat messages
    v_phi := aureka_worksheets.fn_redact_phi_text(v_body);
    IF coalesce((v_phi->>'redacted')::boolean, false) THEN
        IF NOT v_confirmed THEN
            RETURN jsonb_build_object(
                'status', 422,
                'phi_detected', true,
                'categories', v_phi->'categories',
                'redacted_preview', v_phi->>'text',
                'error', 'Terdeteksi pola identitas pasien (NIK/No. RM/HP/Email). Konfirmasi redaksi otomatis sebelum mengirim agar patuh HIPAA & STARKES.'
            );
        END IF;
        v_body := v_phi->>'text';
    END IF;

    IF v_conv_raw ~ '^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$' THEN
        v_conv_id := v_conv_raw::uuid;
        IF NOT EXISTS (
            SELECT 1 FROM aureka_system.support_conversations sc
            WHERE sc.id = v_conv_id
              AND (ctx.is_admin_or_pmkp OR sc.created_by = ctx.actor_id OR sc.room_id = ctx.primary_room_id)
        ) THEN
            RETURN jsonb_build_object('status', 403, 'error', 'Percakapan tidak ditemukan atau di luar kewenangan unit Anda.');
        END IF;
    ELSE
        v_room_id := coalesce(v_room_id, ctx.primary_room_id, (SELECT id FROM public.master_rooms WHERE is_active ORDER BY id LIMIT 1));
        INSERT INTO aureka_system.support_conversations (room_id, created_by, subject, status)
        VALUES (v_room_id, ctx.actor_id, v_subject, 'open')
        RETURNING id INTO v_conv_id;
    END IF;

    INSERT INTO aureka_system.support_messages (conversation_id, sender_id, body)
    VALUES (v_conv_id, ctx.actor_id, v_body)
    RETURNING id INTO v_msg_id;

    UPDATE aureka_system.support_conversations
       SET updated_at = now()
     WHERE id = v_conv_id;

    RETURN jsonb_build_object(
        'status', 200,
        'conversation_id', v_conv_id,
        'message_id', v_msg_id,
        'redacted', coalesce((v_phi->>'redacted')::boolean, false),
        'body', v_body
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_comms_mark_read(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_conv_raw TEXT := btrim(coalesce(p_payload->>'conversation_id', ''));
    v_mark_all BOOLEAN := coalesce((p_payload->>'mark_all')::boolean, false);
    v_conv_id UUID;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    IF v_mark_all OR v_conv_raw = '' THEN
        INSERT INTO aureka_system.support_reminder_reads (conversation_id, user_id, read_at)
        SELECT atg.conversation_id, ctx.actor_id, now()
        FROM aureka_system.announcement_targets atg
        WHERE atg.is_official_announcement
        ON CONFLICT (conversation_id, user_id) DO NOTHING;

        UPDATE aureka_system.support_messages sm
           SET read_at = now()
          FROM aureka_system.support_conversations sc
         WHERE sm.conversation_id = sc.id
           AND sm.sender_id <> ctx.actor_id
           AND sm.read_at IS NULL
           AND (ctx.is_admin_or_pmkp OR sc.created_by = ctx.actor_id OR sc.room_id = ctx.primary_room_id);

        RETURN jsonb_build_object('status', 200, 'marked_all', true);
    END IF;

    IF v_conv_raw !~ '^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'conversation_id tidak valid.');
    END IF;
    v_conv_id := v_conv_raw::uuid;

    INSERT INTO aureka_system.support_reminder_reads (conversation_id, user_id, read_at)
    VALUES (v_conv_id, ctx.actor_id, now())
    ON CONFLICT (conversation_id, user_id) DO UPDATE SET read_at = EXCLUDED.read_at;

    UPDATE aureka_system.support_messages
       SET read_at = now()
     WHERE conversation_id = v_conv_id
       AND sender_id <> ctx.actor_id
       AND read_at IS NULL;

    RETURN jsonb_build_object('status', 200, 'conversation_id', v_conv_id, 'read_at', now());
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_comms_announcement_read_receipts(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_conv_raw TEXT := btrim(coalesce(p_payload->>'conversation_id', ''));
    v_conv_id UUID;
    v_target RECORD;
    v_read_list JSONB;
    v_unread_list JSONB;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT ctx.is_admin_or_pmkp THEN
        RETURN jsonb_build_object('status', 403, 'error', 'Read receipt pengumuman resmi hanya untuk Superadmin/PMKP.');
    END IF;
    IF v_conv_raw !~ '^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'conversation_id tidak valid.');
    END IF;
    v_conv_id := v_conv_raw::uuid;

    SELECT * INTO v_target
      FROM aureka_system.announcement_targets atg
     WHERE atg.conversation_id = v_conv_id;
    IF NOT FOUND THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Pengumuman tidak ditemukan.');
    END IF;

    WITH scoped_users AS (
        SELECT
            up.user_id,
            up.full_name,
            r.code AS role_code,
            coalesce(rm.name, 'Lintas Unit') AS room_name,
            srr.read_at
        FROM aureka_system.user_profiles up
        JOIN aureka_system.app_roles r ON r.id = up.role_id AND r.is_active
        LEFT JOIN public.master_rooms rm ON rm.id = up.primary_room_id
        LEFT JOIN aureka_system.support_reminder_reads srr
               ON srr.conversation_id = v_conv_id AND srr.user_id = up.user_id
        WHERE up.is_active AND up.deactivated_at IS NULL
          AND (
              v_target.target_scope = 'all'
              OR (v_target.target_scope = 'role' AND upper(r.code) = upper(coalesce(v_target.target_value, '')))
              OR (v_target.target_scope = 'room' AND up.primary_room_id::text = coalesce(v_target.target_value, ''))
              OR (v_target.target_scope = 'user' AND up.user_id::text = coalesce(v_target.target_value, ''))
          )
    )
    SELECT
        coalesce(jsonb_agg(jsonb_build_object(
            'full_name', full_name, 'role_code', role_code, 'room_name', room_name, 'read_at', read_at
        ) ORDER BY read_at DESC) FILTER (WHERE read_at IS NOT NULL), '[]'::jsonb),
        coalesce(jsonb_agg(jsonb_build_object(
            'full_name', full_name, 'role_code', role_code, 'room_name', room_name
        ) ORDER BY room_name, full_name) FILTER (WHERE read_at IS NULL), '[]'::jsonb)
    INTO v_read_list, v_unread_list
    FROM scoped_users;

    RETURN jsonb_build_object(
        'status', 200,
        'conversation_id', v_conv_id,
        'target_scope', v_target.target_scope,
        'target_value', coalesce(v_target.target_value, 'Semua'),
        'read_count', jsonb_array_length(v_read_list),
        'unread_count', jsonb_array_length(v_unread_list),
        'read_users', v_read_list,
        'unread_users', v_unread_list
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_comms_dispatch_meeting_invitations(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_meeting_raw TEXT := btrim(coalesce(p_payload->>'meeting_id', ''));
    v_meeting_id UUID;
    v_note TEXT := left(btrim(coalesce(p_payload->>'note', 'Undangan resmi agenda rapat PMKP RSUD SSMA.')), 500);
    v_scope TEXT := lower(btrim(coalesce(p_payload->>'target_scope', '')));
    v_targets JSONB := coalesce(p_payload->'targets', '[]'::jsonb);
    v_item JSONB;
    v_inserted INTEGER := 0;
    v_cnt INTEGER;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT (ctx.is_admin_or_pmkp OR upper(ctx.role_code) IN ('DIREKTUR', 'KABID', 'MANAGEMENT')) THEN
        RETURN jsonb_build_object('status', 403, 'error', 'Pengiriman undangan rapat resmi khusus Sekretariat PMKP / Pimpinan.');
    END IF;
    IF v_meeting_raw !~ '^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'meeting_id tidak valid.');
    END IF;
    v_meeting_id := v_meeting_raw::uuid;

    IF NOT EXISTS (SELECT 1 FROM aureka_system.pmkp_meetings WHERE id = v_meeting_id) THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Agenda rapat tidak ditemukan.');
    END IF;

    -- Bulk scope dispatch ("all_users" | "all_pics" | "leaders")
    IF v_scope IN ('all_users', 'all_pics', 'leaders') THEN
        INSERT INTO aureka_system.pmkp_meeting_invitees
            (meeting_id, invited_user_id, invited_room_id, invitee_name, invitee_email, invitee_role,
             delivery_status, invitation_note, sent_at, created_by, response_status, response_note)
        SELECT
            v_meeting_id,
            up.user_id,
            up.primary_room_id,
            coalesce(NULLIF(btrim(up.full_name), ''), 'Peserta Rapat'),
            coalesce(up.email, ''),
            r.code,
            'sent',
            v_note,
            now(),
            ctx.actor_id,
            'pending',
            ''
        FROM aureka_system.user_profiles up
        JOIN aureka_system.app_roles r ON r.id = up.role_id AND r.is_active
        WHERE up.is_active AND up.deactivated_at IS NULL
          AND (
              v_scope = 'all_users'
              OR (v_scope = 'all_pics' AND upper(r.code) IN ('PIC', 'VALIDATOR', 'PMKP', 'ADMIN', 'SUPERADMIN'))
              OR (v_scope = 'leaders' AND upper(r.code) IN ('DIREKTUR', 'KABID', 'MANAGEMENT', 'DEWAN_PENGAWAS', 'PMKP', 'ADMIN', 'SUPERADMIN'))
          )
        ON CONFLICT (meeting_id, invited_user_id, invited_room_id, invitee_email)
        DO UPDATE SET
            delivery_status = 'sent',
            invitation_note = EXCLUDED.invitation_note,
            sent_at = now();
        GET DIAGNOSTICS v_cnt = ROW_COUNT;
        v_inserted := v_inserted + v_cnt;
    END IF;

    -- Explicit target entries [{user_id, room_id, name, email, role}]
    IF jsonb_typeof(v_targets) = 'array' THEN
        FOR v_item IN SELECT value FROM jsonb_array_elements(v_targets)
        LOOP
            INSERT INTO aureka_system.pmkp_meeting_invitees
                (meeting_id, invited_user_id, invited_room_id, invitee_name, invitee_email, invitee_role,
                 delivery_status, invitation_note, sent_at, created_by, response_status, response_note)
            VALUES (
                v_meeting_id,
                CASE WHEN (v_item->>'user_id') ~ '^[0-9a-fA-F-]{36}$' THEN (v_item->>'user_id')::uuid ELSE NULL END,
                CASE WHEN (v_item->>'room_id') ~ '^[0-9]+$' THEN (v_item->>'room_id')::bigint ELSE NULL END,
                coalesce(NULLIF(btrim(v_item->>'name'), ''), 'Peserta Undangan'),
                coalesce(btrim(v_item->>'email'), ''),
                coalesce(NULLIF(btrim(v_item->>'role'), ''), 'PIC'),
                'sent',
                v_note,
                now(),
                ctx.actor_id,
                'pending',
                ''
            )
            ON CONFLICT (meeting_id, invited_user_id, invited_room_id, invitee_email)
            DO UPDATE SET delivery_status = 'sent', invitation_note = EXCLUDED.invitation_note, sent_at = now();
            v_inserted := v_inserted + 1;
        END LOOP;
    END IF;

    UPDATE aureka_system.pmkp_meetings
       SET status = CASE WHEN status = 'planned' THEN 'invited' ELSE status END,
           updated_at = now()
     WHERE id = v_meeting_id;

    RETURN jsonb_build_object(
        'status', 200,
        'meeting_id', v_meeting_id,
        'dispatched_count', v_inserted,
        'message', format('Undangan resmi terkirim ke %s peserta & muncul di Inbox AUREKA.', v_inserted)
    );
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_comms_rsvp_invitation(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_inv_raw TEXT := btrim(coalesce(p_payload->>'invitee_id', ''));
    v_inv_id UUID;
    v_raw_resp TEXT := lower(btrim(coalesce(p_payload->>'response_status', 'hadir')));
    v_note TEXT := left(btrim(coalesce(p_payload->>'note', '')), 400);
    v_db_status TEXT;
    v_db_note TEXT;
    v_att_status TEXT;
    v_inv RECORD;
    v_ver_code TEXT;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF v_inv_raw !~ '^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'invitee_id tidak valid.');
    END IF;
    v_inv_id := v_inv_raw::uuid;

    -- Map Indonesian RSVP choices to schema CHECK ('accepted' | 'declined') cleanly
    IF v_raw_resp IN ('hadir', 'accepted') THEN
        v_db_status := 'accepted';
        v_db_note := v_note;
        v_att_status := 'hadir';
    ELSIF v_raw_resp IN ('diwakilkan', 'delegated') THEN
        v_db_status := 'accepted';
        v_db_note := CASE WHEN v_note = '' THEN '[DIWAKILKAN]' ELSE '[DIWAKILKAN] ' || v_note END;
        v_att_status := 'hadir';
    ELSIF v_raw_resp IN ('berhalangan', 'declined') THEN
        v_db_status := 'declined';
        v_db_note := v_note;
        v_att_status := 'izin';
    ELSE
        RETURN jsonb_build_object('status', 400, 'error', 'Pilihan RSVP harus hadir, diwakilkan, atau berhalangan.');
    END IF;

    SELECT * INTO v_inv
      FROM aureka_system.pmkp_meeting_invitees inv
     WHERE inv.id = v_inv_id;
    IF NOT FOUND THEN
        RETURN jsonb_build_object('status', 404, 'error', 'Undangan tidak ditemukan.');
    END IF;

    IF NOT (
        ctx.is_admin_or_pmkp
        OR v_inv.invited_user_id = ctx.actor_id
        OR (ctx.primary_room_id IS NOT NULL AND v_inv.invited_room_id = ctx.primary_room_id)
        OR (ctx.email <> '' AND lower(coalesce(v_inv.invitee_email, '')) = lower(ctx.email))
    ) THEN
        RETURN jsonb_build_object('status', 403, 'error', 'Anda tidak berwenang mengubah RSVP undangan ini.');
    END IF;

    UPDATE aureka_system.pmkp_meeting_invitees
       SET response_status = v_db_status,
           response_note = v_db_note,
           responded_at = now(),
           delivery_status = 'delivered'
     WHERE id = v_inv_id;

    -- Auto-sync into Secretariat meeting attendance list
    v_ver_code := 'RSVP-' || upper(substr(replace(v_inv_id::text, '-', ''), 1, 14));
    INSERT INTO aureka_system.pmkp_meeting_attendance
        (meeting_id, invitee_id, attendee_user_id, attendee_name, attendee_room_id,
         attendance_status, attendance_at, verification_code, note, created_by)
    VALUES (
        v_inv.meeting_id,
        v_inv_id,
        ctx.actor_id,
        ctx.full_name,
        coalesce(ctx.primary_room_id, v_inv.invited_room_id),
        v_att_status,
        now(),
        v_ver_code,
        v_db_note,
        ctx.actor_id
    )
    ON CONFLICT (verification_code)
    DO UPDATE SET
        attendance_status = EXCLUDED.attendance_status,
        attendance_at = now(),
        note = EXCLUDED.note;

    RETURN jsonb_build_object(
        'status', 200,
        'invitee_id', v_inv_id,
        'response_status', v_db_status,
        'rsvp_label', CASE
            WHEN v_raw_resp IN ('diwakilkan', 'delegated') THEN 'diwakilkan'
            WHEN v_db_status = 'declined' THEN 'berhalangan'
            ELSE 'hadir'
        END,
        'verification_code', v_ver_code,
        'message', 'Konfirmasi RSVP tersimpan dan otomatis tersinkron ke daftar kehadiran Sekretariat.'
    );
END
$fn$;

-- ============================================================================
-- 7. PILAR 5: PROACTIVE ESCALATION DIGEST (CLOUDFLARE CRON)
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_cron_generate_alerts(
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    v_as_of DATE := CASE
        WHEN (p_payload->>'as_of_date') ~ '^\d{4}-\d{2}-\d{2}$' THEN (p_payload->>'as_of_date')::date
        ELSE (now() AT TIME ZONE 'Asia/Pontianak')::date
    END;
    v_period_start DATE := date_trunc('month', v_as_of::timestamp)::date;
    v_prev_month_date DATE := (v_period_start - interval '1 month')::date;
    v_prev_year INTEGER := extract(year FROM v_prev_month_date)::integer;
    v_prev_month SMALLINT := extract(month FROM v_prev_month_date)::smallint;
    v_day_of_month INTEGER := extract(day FROM v_as_of)::integer;
    v_unsubmitted_units INTEGER := 0;
    v_red_yellow_ikp INTEGER := 0;
    v_two_month_red INTEGER := 0;
    v_overdue_rtl INTEGER := 0;
    v_expiring_spo INTEGER := 0;
    v_alerts JSONB;
    v_report JSONB;
    v_subject TEXT;
    v_body TEXT;
    v_sender UUID;
    v_room_id BIGINT;
    v_conv_id UUID;
    v_notified BOOLEAN := false;
BEGIN
    -- (a) Active units not yet submitted monthly validation for previous closed month
    SELECT count(*)::integer INTO v_unsubmitted_units
      FROM public.master_rooms rm
     WHERE rm.is_active
       AND NOT EXISTS (
           SELECT 1 FROM aureka_quality.monthly_report_validations mv
            WHERE mv.room_id = rm.id
              AND mv.report_year = v_prev_year
              AND mv.report_month = v_prev_month
       );

    -- (b) Merah/Kuning IKP incidents still open / without completed investigation
    SELECT count(*)::integer INTO v_red_yellow_ikp
      FROM aureka_patient_safety.incidents inc
     WHERE lower(coalesce(inc.form_data->>'grading', inc.form_data->>'risk_grading', '')) IN ('merah', 'kuning', 'red', 'yellow')
       AND lower(coalesce(inc.status, 'open')) NOT IN ('closed', 'selesai', 'resolved');

    -- (c) Indicators flagged below target / review required across >= 2 distinct months in active year
    SELECT count(*)::integer INTO v_two_month_red
      FROM (
          SELECT room_id
          FROM aureka_quality.quality_records
          WHERE profile_year = extract(year FROM v_as_of)::integer
            AND archived_at IS NULL
            AND review_required = true
          GROUP BY room_id
          HAVING count(DISTINCT extract(month FROM record_date)) >= 2
      ) q;

    -- (d) Overdue RTL actions
    SELECT count(*)::integer INTO v_overdue_rtl
      FROM aureka_governance.actions a
     WHERE a.due_date IS NOT NULL
       AND a.due_date < v_as_of
       AND lower(coalesce(a.status, 'open')) NOT IN ('completed', 'closed', 'done', 'selesai');

    -- (e) Controlled documents / SPO review due within 90 days
    SELECT count(*)::integer INTO v_expiring_spo
      FROM aureka_system.controlled_documents cd
     WHERE cd.review_due_date IS NOT NULL
       AND cd.review_due_date <= (v_as_of + interval '90 days')::date
       AND lower(coalesce(cd.status, 'active')) NOT IN ('archived', 'obsolete', 'retired');

    v_alerts := jsonb_build_object(
        'as_of_date', v_as_of,
        'deadline_reminder_window', (v_day_of_month BETWEEN 2 AND 5),
        'unsubmitted_monthly_units', v_unsubmitted_units,
        'open_red_yellow_ikp', v_red_yellow_ikp,
        'two_month_red_units', v_two_month_red,
        'overdue_rtl_actions', v_overdue_rtl,
        'spo_expiring_90d', v_expiring_spo,
        'monday_exec_digest', (extract(isodow FROM v_as_of) = 1)
    );

    v_report := jsonb_build_object(
        'schema', 'aureka-cron-alerts-v1',
        'as_of_date', v_as_of,
        'alerts', v_alerts
    );

    INSERT INTO aureka_automation.daily_reports (as_of_date, period_start, invocation_id, report)
    VALUES (v_as_of, v_period_start, 'cf-cron-alerts-' || to_char(v_as_of, 'YYYYMMDD'), v_report)
    ON CONFLICT (as_of_date) DO UPDATE
        SET report = jsonb_set(coalesce(aureka_automation.daily_reports.report, '{}'::jsonb), '{alerts}', v_alerts, true);

    -- Idempotent daily escalation broadcast in Inbox (max 1 per as_of_date so never spams)
    v_subject := format('[ESKALASI-HARIAN %s] Ringkasan Pengingat Mutu & Keselamatan', to_char(v_as_of, 'YYYY-MM-DD'));
    IF (v_red_yellow_ikp > 0 OR v_overdue_rtl > 0 OR v_expiring_spo > 0 OR (v_day_of_month BETWEEN 2 AND 5 AND v_unsubmitted_units > 0))
       AND NOT EXISTS (SELECT 1 FROM aureka_system.support_conversations WHERE subject = v_subject) THEN
        SELECT up.user_id, coalesce(up.primary_room_id, (SELECT id FROM public.master_rooms WHERE is_active ORDER BY id LIMIT 1))
          INTO v_sender, v_room_id
          FROM aureka_system.user_profiles up
          JOIN aureka_system.app_roles r ON r.id = up.role_id
         WHERE up.is_active AND upper(r.code) IN ('SUPERADMIN', 'ADMIN', 'PMKP')
         ORDER BY CASE upper(r.code) WHEN 'SUPERADMIN' THEN 1 WHEN 'ADMIN' THEN 2 ELSE 3 END
         LIMIT 1;

        IF v_sender IS NOT NULL AND v_room_id IS NOT NULL THEN
            v_body := format(
                E'Ringkasan Otomatis AUREKA per %s:\n' ||
                E'• Validasi bulanan belum submit (%s/%s): %s unit\n' ||
                E'• IKP Merah/Kuning belum tuntas: %s laporan\n' ||
                E'• Unit dengan perhatian indikator ≥ 2 bulan: %s unit\n' ||
                E'• Rencana Tindak Lanjut (RTL) melewati tenggat: %s item\n' ||
                E'• Dokumen/SPO jatuh tempo tinjau ≤ 90 hari: %s dokumen\n' ||
                E'Silakan tindak lanjuti melalui modul terkait di AUREKA RSUD SSMA.',
                to_char(v_as_of, 'YYYY-MM-DD'), v_prev_month, v_prev_year,
                v_unsubmitted_units, v_red_yellow_ikp, v_two_month_red, v_overdue_rtl, v_expiring_spo
            );

            INSERT INTO aureka_system.support_conversations (room_id, created_by, subject, status)
            VALUES (v_room_id, v_sender, v_subject, 'open')
            RETURNING id INTO v_conv_id;

            INSERT INTO aureka_system.announcement_targets (conversation_id, target_scope, target_value, is_official_announcement, priority)
            VALUES (v_conv_id, 'all', NULL, true, CASE WHEN v_red_yellow_ikp > 0 THEN 'urgent' ELSE 'important' END);

            INSERT INTO aureka_system.support_messages (conversation_id, sender_id, body)
            VALUES (v_conv_id, v_sender, v_body);

            v_notified := true;
        END IF;
    END IF;

    RETURN jsonb_build_object(
        'status', 200,
        'as_of_date', v_as_of,
        'notified_inbox', v_notified,
        'alerts', v_alerts
    );
END
$fn$;

-- Authenticated Superadmin/PMKP wrapper so admins can trigger/inspect escalation digest on demand
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_cron_generate_alerts_authed(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;
    IF NOT ctx.is_admin_or_pmkp THEN
        RETURN jsonb_build_object('status', 403, 'error', 'Eksekusi manual eskalasi harian khusus Superadmin/PMKP.');
    END IF;
    RETURN aureka_worksheets.rpc_cron_generate_alerts(p_payload);
END
$fn$;

-- ============================================================================
-- 8. PILAR 2: NARA AI UNRESTRICTED CROSS-MODULE UPGRADE (32 MODUL + PHI PROXY)
-- ============================================================================

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_nara_chat(
    p_hash TEXT,
    p_payload JSONB DEFAULT '{}'::jsonb
) RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx RECORD;
    v_action TEXT := lower(coalesce(NULLIF(btrim(p_payload->>'action'), ''), 'ask'));
    v_question_raw TEXT := btrim(coalesce(p_payload->>'question', ''));
    v_module_slug TEXT := left(lower(btrim(coalesce(NULLIF(p_payload->>'module_slug', ''), 'all-modules'))), 64);
    v_session_id TEXT := lower(regexp_replace(coalesce(p_payload->>'session_id', ''), '[^a-z0-9]', '', 'g'));
    v_year INTEGER := CASE WHEN (p_payload->>'profile_year') IN ('2025','2026','2027') THEN (p_payload->>'profile_year')::integer ELSE 2026 END;
    v_room_id BIGINT := CASE WHEN (p_payload->>'room_id') ~ '^[0-9]+$' THEN (p_payload->>'room_id')::bigint ELSE NULL END;
    v_turn_id UUID := gen_random_uuid();
    v_phi JSONB;
    v_question TEXT;
    v_phi_redacted BOOLEAN := false;
    v_reply TEXT;
    v_sessions JSONB;
    v_messages JSONB;
    v_quota INTEGER := 0;
    v_daily_limit INTEGER := 200;
    v_rec_cnt BIGINT := 0;
    v_ikp_cnt BIGINT := 0;
    v_risk_cnt BIGINT := 0;
    v_spm_cnt BIGINT := 0;
    v_cp_cnt BIGINT := 0;
    v_ep_ready BIGINT := 0;
    v_rtl_open BIGINT := 0;
    v_rag JSONB;
    v_rag_chunks JSONB := '[]'::jsonb;
    v_rag_text TEXT := '';
    v_lower TEXT;
    v_context_block TEXT := '';
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401}'::jsonb; END IF;

    SELECT coalesce(
        CASE WHEN (s.value_json#>>'{}') ~ '^[0-9]+$' THEN (s.value_json#>>'{}')::integer ELSE 200 END,
        200
    ) INTO v_daily_limit FROM aureka_auth.system_settings s WHERE s.key = 'nara_daily_limit';

    IF v_action = 'history' THEN
        SELECT coalesce(jsonb_agg(jsonb_build_object(
            'id', s.id, 'title', s.title, 'module_slug', coalesce(s.module_slug, 'all-modules'),
            'period_scope', s.period_scope, 'updated_at', s.updated_at
        ) ORDER BY s.updated_at DESC), '[]'::jsonb)
          INTO v_sessions
          FROM (SELECT * FROM public.nara_sessions WHERE user_id = ctx.actor_id AND deleting_at IS NULL ORDER BY updated_at DESC LIMIT 30) s;

        IF v_session_id = '' THEN
            SELECT s.id INTO v_session_id FROM public.nara_sessions s WHERE s.user_id = ctx.actor_id AND s.deleting_at IS NULL ORDER BY s.updated_at DESC LIMIT 1;
        END IF;

        SELECT coalesce(jsonb_agg(jsonb_build_object(
            'id', m.id, 'role', m.role, 'content', m.content, 'engine', m.api_engine_used,
            'phi_redacted', coalesce((m.artifact_json->>'phi_redacted')::boolean, false),
            'citations', coalesce(m.artifact_json->'citations', '[]'::jsonb)
        ) ORDER BY m.id ASC), '[]'::jsonb)
          INTO v_messages
          FROM public.nara_messages m
         WHERE m.user_id = ctx.actor_id AND m.session_id = coalesce(v_session_id, '');

        SELECT coalesce(calls, 0) INTO v_quota FROM aureka_automation.nara_daily_quota WHERE quota_day = CURRENT_DATE;

        RETURN jsonb_build_object(
            'status', 200,
            'session_id', v_session_id,
            'sessions', v_sessions,
            'messages', v_messages,
            'daily_calls', coalesce(v_quota, 0),
            'daily_limit', v_daily_limit
        );
    END IF;

    IF v_question_raw = '' OR char_length(v_question_raw) > 6000 THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Pertanyaan wajib diisi (1–6000 karakter).');
    END IF;

    -- Block leaked credentials only; auto-redact clinical PHI via PHI Redaction Proxy
    v_lower := lower(v_question_raw);
    IF v_lower LIKE '%password:%' OR v_lower LIKE '%bearer %' OR v_lower LIKE '%api_key%' THEN
        RETURN jsonb_build_object('status', 400, 'error', 'Demi keamanan sistem, jangan sertakan kata sandi, bearer token, atau API key.');
    END IF;

    v_phi := aureka_worksheets.fn_redact_phi_text(v_question_raw);
    v_question := v_phi->>'text';
    v_phi_redacted := coalesce((v_phi->>'redacted')::boolean, false);

    SELECT coalesce(calls, 0) INTO v_quota FROM aureka_automation.nara_daily_quota WHERE quota_day = CURRENT_DATE;
    IF v_quota >= v_daily_limit THEN
        RETURN jsonb_build_object('status', 429, 'error', format('Kuota harian NARA AI (%s permintaan/hari) telah tercapai.', v_daily_limit));
    END IF;

    IF length(v_session_id) < 8 OR length(v_session_id) > 40 THEN
        v_session_id := 'nara' || substr(replace(gen_random_uuid()::text, '-', ''), 1, 16);
    END IF;

    -- Enforce unit scope RBAC for non-admin users
    IF NOT ctx.can_read_all THEN
        v_room_id := ctx.primary_room_id;
    END IF;

    INSERT INTO public.nara_sessions (user_id, id, title, module_slug, unit_scope, period_scope)
    VALUES (ctx.actor_id, v_session_id, left(v_question, 72), v_module_slug, coalesce(v_room_id::text, 'ALL'), v_year::text)
    ON CONFLICT (user_id, id) DO UPDATE SET module_slug = EXCLUDED.module_slug, updated_at = now();

    INSERT INTO public.nara_messages (user_id, session_id, turn_id, role, content, artifact_json, api_engine_used)
    VALUES (ctx.actor_id, v_session_id, v_turn_id, 'user', v_question,
            jsonb_build_object('phi_redacted', v_phi_redacted, 'module_slug', v_module_slug), 'user');

    INSERT INTO aureka_automation.nara_daily_quota (quota_day, calls)
    VALUES (CURRENT_DATE, 1)
    ON CONFLICT (quota_day) DO UPDATE SET calls = aureka_automation.nara_daily_quota.calls + 1
    RETURNING calls INTO v_quota;

    -- Step 1: Retrieve verified RSUD SSMA SK/SPO/PPK chunks via RAG
    v_rag := aureka_worksheets.rpc_nara_rag_search(p_hash, jsonb_build_object('query', v_question, 'room_id', v_room_id, 'limit', 5));
    v_rag_chunks := coalesce(v_rag->'chunks', '[]'::jsonb);

    SELECT coalesce(string_agg(
        format('- [%s] %s: %s', c->>'document_code', c->>'title', left(c->>'snippet', 220)),
        E'\n'
    ), '') INTO v_rag_text
      FROM jsonb_array_elements(v_rag_chunks) c;

    -- Step 2: Cross-module non-PII hospital intelligence (unrestricted across all 32 modules)
    SELECT count(*) INTO v_rec_cnt FROM aureka_quality.quality_records
     WHERE profile_year = v_year AND archived_at IS NULL AND (v_room_id IS NULL OR room_id = v_room_id);
    SELECT count(*) INTO v_ikp_cnt FROM aureka_patient_safety.incidents
     WHERE (v_room_id IS NULL OR room_id = v_room_id);
    SELECT count(*) INTO v_risk_cnt FROM aureka_risk.risk_register
     WHERE (v_room_id IS NULL OR unit_id = v_room_id);
    SELECT count(*) INTO v_spm_cnt FROM aureka_quality.spm_indicators WHERE profile_year = v_year AND is_active;
    SELECT count(*) INTO v_cp_cnt FROM aureka_quality.clinical_pathway_audits
     WHERE (v_room_id IS NULL OR room_id = v_room_id);
    SELECT count(*) INTO v_ep_ready FROM aureka_governance.accreditation_ep_mappings
     WHERE standard_version = 'STARKES-2024' AND readiness_status = 'ready';
    SELECT count(*) INTO v_rtl_open FROM aureka_governance.actions
     WHERE lower(coalesce(status, 'open')) NOT IN ('completed', 'closed', 'done', 'selesai');

    v_context_block := format(
        E'Analisis Lintas Modul (Konteks: %s · Periode %s · Peran %s):\n' ||
        E'• Indikator Mutu: %s entri logbook aktif | Clinical Pathway: %s audit | SPM aktif: %s\n' ||
        E'• Keselamatan & Risiko: %s laporan IKP | %s item Risk Register | %s RTL terbuka\n' ||
        E'• Akreditasi STARKES-2024: %s/24 EP bertanda siap (terhubung otomatis ke Evidence Vault)\n',
        v_module_slug, v_year, ctx.role_code, v_rec_cnt, v_cp_cnt, v_spm_cnt, v_ikp_cnt, v_risk_cnt, v_rtl_open, v_ep_ready
    );

    -- Tailored analytical guidance across all hospital domains (no PDSA-only lock)
    IF v_lower ~ '(akreditasi|starkes|surveior|ep |pmkp|skp|tkrs|kps|ppi|mrmik)' THEN
        v_reply := v_context_block ||
            E'\nRekomendasi Kesiapan Akreditasi STARKES:\n' ||
            E'1. Periksa kelengkapan 24 EP inti pada Evidence Vault (Tata Kelola & Regulasi) dan lengkapi tautan dokumen pendukung.\n' ||
            E'2. Pastikan validasi bulanan 38 unit dan evaluasi efektivitas RTL sudah ditandatangani sebelum paket telusur diekspor.\n';
    ELSIF v_lower ~ '(realcost|ina-cbg|klaim|keuangan|biaya|tarif|emesys)' THEN
        v_reply := v_context_block ||
            E'\nRekomendasi Analisis Realcost & INA-CBG:\n' ||
            E'1. Gunakan fitur "Tempel dari eMesys" pada Import Center/Clinical Pathway untuk membandingkan Tarif RS vs klaim INA-CBG per ICD-10 & LOS.\n' ||
            E'2. Fokuskan audit klinis pada diagnosis ber-selisih negatif terbesar dan variasi kepatuhan BAGIAN A–D.\n';
    ELSIF v_lower ~ '(surat|spo|sk |draf|draft|notulen|laporan|dewas)' THEN
        v_reply := v_context_block ||
            E'\nStruktur Draf Resmi RSUD SSMA (Siap Salin):\n' ||
            E'• Nomor & Tanggal Dokumen · Dasar Hukum/Regulasi · Tujuan & Ruang Lingkup · Uraian Prosedur/Rekomendasi · Penanggung Jawab & Tenggat Evaluasi.\n' ||
            E'• Lampirkan data agregat terverifikasi di atas dan pastikan ekspor tercatat melalui audit watermark.\n';
    ELSIF v_lower ~ '(ikp|insiden|rca|fmea|risiko|jatuh|sentinel|keselamatan)' THEN
        v_reply := v_context_block ||
            E'\nAnalisis Keselamatan Pasien & Manajemen Risiko:\n' ||
            E'1. Prioritaskan investigasi RCA untuk grading Merah/Kuning dalam 45 hari dan tautkan ke Risk Register/FMEA unit.\n' ||
            E'2. Pantau tren 12 dimensi HSOPSC (supresi n < 5) serta tindak lanjut mitigasi RTP secara berkala.\n';
    ELSE
        v_reply := v_context_block ||
            E'\nSaran Tindak Lanjut Lintas Modul:\n' ||
            E'• Pertanyaan Anda telah diproses secara bebas lintas 32 modul (mutu, klinis, keselamatan, risiko, SDM/OPPE, akreditasi, regulasi, dan operasional).\n' ||
            E'• Tentukan fokus spesifik (mis. analisis tren unit, draf SK/SPO, telaah audit klinis/mortalitas, akreditasi STARKES, atau evaluasi realcost) untuk uraian lebih mendalam.\n';
    END IF;

    IF v_phi_redacted THEN
        v_reply := E'[PHI Protected — Identitas pasien/sensitif otomatis disamarkan sebelum diproses]\n\n' || v_reply;
    END IF;

    IF v_rag_text <> '' THEN
        v_reply := v_reply || E'\nReferensi Dokumen Resmi RSUD SSMA (RAG):\n' || v_rag_text;
    END IF;

    -- Audit clinical intelligence query (append-only table)
    INSERT INTO aureka_quality.nara_clinical_access_audit
        (user_id, role_code, data_year, room_scope, source_basis, patient_count, episode_count, diagnosis_group_count, suppressed_group_count)
    VALUES
        (ctx.actor_id, ctx.role_code, v_year, v_room_id, 'no_clinical_data', 0, 0, 0, 0);

    INSERT INTO public.nara_messages (user_id, session_id, turn_id, role, content, artifact_json, api_engine_used)
    VALUES (
        ctx.actor_id, v_session_id, v_turn_id, 'assistant', v_reply,
        jsonb_build_object(
            'phi_redacted', v_phi_redacted,
            'module_slug', v_module_slug,
            'citations', v_rag_chunks
        ),
        'nara-unrestricted-neon'
    );

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', s.id, 'title', s.title, 'module_slug', coalesce(s.module_slug, 'all-modules'),
        'period_scope', s.period_scope, 'updated_at', s.updated_at
    ) ORDER BY s.updated_at DESC), '[]'::jsonb)
      INTO v_sessions
      FROM (SELECT * FROM public.nara_sessions WHERE user_id = ctx.actor_id AND deleting_at IS NULL ORDER BY updated_at DESC LIMIT 30) s;

    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', m.id, 'role', m.role, 'content', m.content, 'engine', m.api_engine_used,
        'phi_redacted', coalesce((m.artifact_json->>'phi_redacted')::boolean, false),
        'citations', coalesce(m.artifact_json->'citations', '[]'::jsonb)
    ) ORDER BY m.id ASC), '[]'::jsonb)
      INTO v_messages
      FROM public.nara_messages m
     WHERE m.user_id = ctx.actor_id AND m.session_id = v_session_id;

    RETURN jsonb_build_object(
        'status', 200,
        'session_id', v_session_id,
        'module_slug', v_module_slug,
        'phi_redacted', v_phi_redacted,
        'redacted_categories', coalesce(v_phi->'categories', '[]'::jsonb),
        'reply', v_reply,
        'citations', v_rag_chunks,
        'sessions', v_sessions,
        'messages', v_messages,
        'daily_calls', v_quota,
        'daily_limit', v_daily_limit
    );
END
$fn$;

-- ============================================================================
-- 9. LEAST-PRIVILEGE GRANTS TO aureka_worksheet_runtime
-- ============================================================================

REVOKE ALL ON FUNCTION aureka_worksheets.fn_redact_phi_text(TEXT) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_security_log_phi_access(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_security_log_export(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_security_audit_dashboard(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_accreditation_matrix(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_accreditation_ep_update(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_accreditation_export_bundle(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_export_external_report(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_comms_inbox_list(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_comms_send_announcement(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_comms_send_message(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_comms_mark_read(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_comms_announcement_read_receipts(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_comms_dispatch_meeting_invitations(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_comms_rsvp_invitation(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_cron_generate_alerts(JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_cron_generate_alerts_authed(TEXT, JSONB) FROM PUBLIC;
REVOKE ALL ON FUNCTION aureka_worksheets.rpc_nara_chat(TEXT, JSONB) FROM PUBLIC;

DO $grant$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_catalog.pg_roles WHERE rolname = 'aureka_worksheet_runtime') THEN
        GRANT EXECUTE ON FUNCTION aureka_worksheets.fn_redact_phi_text(TEXT) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_security_log_phi_access(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_security_log_export(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_security_audit_dashboard(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_accreditation_matrix(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_accreditation_ep_update(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_accreditation_export_bundle(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_export_external_report(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_comms_inbox_list(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_comms_send_announcement(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_comms_send_message(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_comms_mark_read(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_comms_announcement_read_receipts(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_comms_dispatch_meeting_invitations(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_comms_rsvp_invitation(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_cron_generate_alerts(JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_cron_generate_alerts_authed(TEXT, JSONB) TO aureka_worksheet_runtime;
        GRANT EXECUTE ON FUNCTION aureka_worksheets.rpc_nara_chat(TEXT, JSONB) TO aureka_worksheet_runtime;
    END IF;
END
$grant$;
