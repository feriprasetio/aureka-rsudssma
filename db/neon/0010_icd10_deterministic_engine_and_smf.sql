-- ============================================================================
-- AUREKA RSUD SSMA — Migration 0010: Deterministic ICD-10 (0% AI) & SMF Top 10
-- 100% additive & idempotent. Zero DROP TABLE/COLUMN. RLS + FORCE RLS enabled.
-- ============================================================================

BEGIN;

CREATE SCHEMA IF NOT EXISTS aureka_quality;
CREATE SCHEMA IF NOT EXISTS aureka_worksheets;

CREATE TABLE IF NOT EXISTS aureka_quality.icd10_master_codes (
    code TEXT PRIMARY KEY,
    group_3digit TEXT NOT NULL,
    chapter_code TEXT NOT NULL,
    chapter_name_id TEXT NOT NULL,
    name_en TEXT NOT NULL,
    name_id TEXT NOT NULL,
    is_symptom_only BOOLEAN NOT NULL DEFAULT FALSE,
    default_smf TEXT NULL
);

ALTER TABLE aureka_quality.icd10_master_codes ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.icd10_master_codes FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality.icd10_master_codes FROM PUBLIC;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies
        WHERE schemaname = 'aureka_quality' AND tablename = 'icd10_master_codes' AND policyname = 'icd10_master_codes_runtime_all'
    ) THEN
        CREATE POLICY icd10_master_codes_runtime_all ON aureka_quality.icd10_master_codes
            FOR ALL TO aureka_worksheet_runtime USING (true) WITH CHECK (true);
    END IF;
END $$;

CREATE TABLE IF NOT EXISTS aureka_quality.icd10_synonym_rules (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    pattern TEXT NOT NULL UNIQUE,
    icd10_code TEXT NOT NULL REFERENCES aureka_quality.icd10_master_codes(code),
    priority INT NOT NULL DEFAULT 100,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_by TEXT NOT NULL DEFAULT 'SYSTEM_SEED',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE aureka_quality.icd10_synonym_rules ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.icd10_synonym_rules FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality.icd10_synonym_rules FROM PUBLIC;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies
        WHERE schemaname = 'aureka_quality' AND tablename = 'icd10_synonym_rules' AND policyname = 'icd10_synonym_rules_runtime_all'
    ) THEN
        CREATE POLICY icd10_synonym_rules_runtime_all ON aureka_quality.icd10_synonym_rules
            FOR ALL TO aureka_worksheet_runtime USING (true) WITH CHECK (true);
    END IF;
END $$;

CREATE TABLE IF NOT EXISTS aureka_quality.smf_specialty_rules (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    smf_name TEXT NOT NULL UNIQUE,
    title_patterns JSONB NOT NULL DEFAULT '[]'::jsonb,
    unit_patterns JSONB NOT NULL DEFAULT '[]'::jsonb,
    is_active BOOLEAN NOT NULL DEFAULT TRUE
);

ALTER TABLE aureka_quality.smf_specialty_rules ENABLE ROW LEVEL SECURITY;
ALTER TABLE aureka_quality.smf_specialty_rules FORCE ROW LEVEL SECURITY;
REVOKE ALL ON aureka_quality.smf_specialty_rules FROM PUBLIC;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies
        WHERE schemaname = 'aureka_quality' AND tablename = 'smf_specialty_rules' AND policyname = 'smf_specialty_rules_runtime_all'
    ) THEN
        CREATE POLICY smf_specialty_rules_runtime_all ON aureka_quality.smf_specialty_rules
            FOR ALL TO aureka_worksheet_runtime USING (true) WITH CHECK (true);
    END IF;
END $$;

INSERT INTO aureka_quality.icd10_master_codes (code, group_3digit, chapter_code, chapter_name_id, name_en, name_id, is_symptom_only, default_smf) VALUES
('I63.9', 'I63', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Cerebral infarction, unspecified', 'Infark Serebral / Stroke Non Hemoragik (SNH)', FALSE, 'SMF Saraf (Neurologi)'),
('I61.9', 'I61', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Intracerebral haemorrhage, unspecified', 'Perdarahan Intraserebral / Stroke Hemoragik (SH)', FALSE, 'SMF Saraf (Neurologi)'),
('I69.3', 'I69', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Sequelae of cerebral infarction', 'Riwayat / Sekuele Stroke', FALSE, 'SMF Saraf (Neurologi)'),
('I21.0', 'I21', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Acute transmural MI of anterior wall', 'STEMI Anterior', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I21.1', 'I21', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Acute transmural MI of inferior wall', 'STEMI Inferior', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I21.3', 'I21', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Acute transmural MI, unspecified', 'STEMI (Infark Miokard Akut)', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I21.4', 'I21', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Acute subendocardial MI', 'NSTEMI', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I50.9', 'I50', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Heart failure, unspecified', 'Gagal Jantung (CHF / ADHF)', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I10',   'I10', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Essential hypertension', 'Hipertensi Esensial', FALSE, 'SMF Penyakit Dalam'),
('I46.9', 'I46', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Cardiac arrest, unspecified', 'Henti Jantung (Cardiac Arrest)', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('R57.2', 'R57', 'XVIII', 'Bab XVIII · Gejala & Tanda (R00–R99)', 'Septic shock', 'Syok Sepsis', FALSE, 'SMF Anestesi & Terapi Intensif (ICU/HCU)'),
('A41.9', 'A41', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Sepsis, unspecified', 'Sepsis', FALSE, 'SMF Penyakit Dalam'),
('J18.9', 'J18', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Pneumonia, unspecified', 'Pneumonia', FALSE, 'SMF Paru (Pulmonologi)'),
('J44.1', 'J44', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'COPD with acute exacerbation', 'PPOK Eksaserbasi Akut (COPD AE)', FALSE, 'SMF Paru (Pulmonologi)'),
('J81',   'J81', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Pulmonary oedema', 'Edema Paru Akut (ALO)', FALSE, 'SMF Paru (Pulmonologi)'),
('J90',   'J90', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Pleural effusion', 'Efusi Pleura', FALSE, 'SMF Paru (Pulmonologi)'),
('J96.0', 'J96', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Acute respiratory failure', 'Gagal Napas Akut', TRUE, 'SMF Anestesi & Terapi Intensif (ICU/HCU)'),
('N18.5', 'N18', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Chronic kidney disease, stage 5', 'CKD Stage 5', FALSE, 'SMF Penyakit Dalam'),
('N17.9', 'N17', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Acute renal failure', 'Gagal Ginjal Akut (AKI)', FALSE, 'SMF Penyakit Dalam'),
('E11.9', 'E11', 'IV', 'Bab IV · Endokrin & Metabolik (E00–E90)', 'Type 2 diabetes mellitus', 'Diabetes Melitus Tipe 2 (DMT2)', FALSE, 'SMF Penyakit Dalam'),
('E78.5', 'E78', 'IV', 'Bab IV · Endokrin & Metabolik (E00–E90)', 'Hyperlipidaemia, unspecified', 'Dislipidemia', FALSE, 'SMF Penyakit Dalam'),
('K35.8', 'K35', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Acute appendicitis', 'Apendisitis Akut', FALSE, 'SMF Bedah'),
('O00.9', 'O00', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Ectopic pregnancy', 'Kehamilan Ektopik Terganggu (KET)', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('R40.2', 'R40', 'XVIII', 'Bab XVIII · Gejala & Tanda (R00–R99)', 'Decreased consciousness', 'Penurunan Kesadaran (DOC)', TRUE, 'SMF Saraf (Neurologi)')
ON CONFLICT (code) DO NOTHING;

INSERT INTO aureka_quality.icd10_synonym_rules (pattern, icd10_code, priority) VALUES
('stemi anterior', 'I21.0', 200),
('stemi inferior', 'I21.1', 200),
('nstemi', 'I21.4', 190),
('stemi', 'I21.3', 150),
('snh', 'I63.9', 150),
('stroke non hemoragik', 'I63.9', 200),
('cva infark', 'I63.9', 190),
('sh', 'I61.9', 120),
('stroke hemoragik', 'I61.9', 200),
('adhf', 'I50.9', 180),
('chf', 'I50.9', 170),
('syok sepsis', 'R57.2', 210),
('sepsis', 'A41.9', 150),
('pneumonia', 'J18.9', 180),
('copd ae', 'J44.1', 200),
('ppok ae', 'J44.1', 200),
('edema paru', 'J81', 180),
('alo', 'J81', 150),
('efusi pleura', 'J90', 190),
('gagal napas', 'J96.0', 170),
('ckd st 5', 'N18.5', 200),
('aki', 'N17.9', 150),
('dmt2', 'E11.9', 180),
('ht', 'I10', 110),
('apendicitis', 'K35.8', 180),
('ket', 'O00.9', 160),
('penurunan kesadaran', 'R40.2', 160)
ON CONFLICT (pattern) DO NOTHING;

INSERT INTO aureka_quality.smf_specialty_rules (smf_name, title_patterns, unit_patterns) VALUES
('SMF Penyakit Dalam', '["Sp.PD"]'::jsonb, '["Penyakit Dalam","Interna"]'::jsonb),
('SMF Bedah', '["Sp.B"]'::jsonb, '["Bedah","IBS"]'::jsonb),
('SMF Ilmu Kesehatan Anak', '["Sp.A"]'::jsonb, '["Anak","Perinatologi","NICU","PICU"]'::jsonb),
('SMF Obstetri & Ginekologi (Obgyn)', '["Sp.OG"]'::jsonb, '["VK","Kebidanan","Nifas","Obgyn"]'::jsonb),
('SMF Saraf (Neurologi)', '["Sp.N","Sp.S"]'::jsonb, '["Saraf","Stroke"]'::jsonb),
('SMF Jantung & Pembuluh Darah (Kardiologi)', '["Sp.JP"]'::jsonb, '["Jantung","ICCU"]'::jsonb),
('SMF Paru (Pulmonologi)', '["Sp.P"]'::jsonb, '["Paru","DOTS"]'::jsonb),
('SMF Anestesi & Terapi Intensif (ICU/HCU)', '["Sp.An"]'::jsonb, '["ICU","HCU"]'::jsonb)
ON CONFLICT (smf_name) DO NOTHING;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_patients_icd10_synonyms_list(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_rows jsonb := '[]'::jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;
    SELECT coalesce(jsonb_agg(jsonb_build_object(
        'id', r.id, 'pattern', r.pattern, 'icd10_code', r.icd10_code, 'priority', r.priority, 'created_by', r.created_by
    ) ORDER BY r.priority DESC, r.pattern ASC), '[]'::jsonb)
      INTO v_rows
      FROM aureka_quality.icd10_synonym_rules r
     WHERE r.is_active = TRUE;
    RETURN jsonb_build_object('status', 200, 'rows', v_rows);
END
$fn$;

CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_patients_icd10_synonyms_save(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $fn$
DECLARE
    ctx record;
    v_pattern TEXT := lower(btrim(coalesce(p_payload->>'pattern', '')));
    v_code TEXT := upper(btrim(coalesce(p_payload->>'icd10_code', '')));
    v_prio INT := coalesce(NULLIF((p_payload->>'priority')::INT, 0), 180);
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;
    IF v_pattern = '' OR v_code = '' THEN
        RETURN '{"status":400,"error":"pattern dan icd10_code wajib diisi"}'::jsonb;
    END IF;
    INSERT INTO aureka_quality.icd10_synonym_rules (pattern, icd10_code, priority, created_by)
    VALUES (v_pattern, v_code, v_prio, ctx.actor_id::text)
    ON CONFLICT (pattern) DO UPDATE SET icd10_code = EXCLUDED.icd10_code, priority = EXCLUDED.priority, updated_at = now();
    RETURN jsonb_build_object('status', 200, 'message', 'Aturan sinonim ICD-10 berhasil disimpan.');
END
$fn$;

DO $$
DECLARE
    fn text;
BEGIN
    FOREACH fn IN ARRAY ARRAY[
        'aureka_worksheets.rpc_patients_icd10_synonyms_list(text, jsonb)',
        'aureka_worksheets.rpc_patients_icd10_synonyms_save(text, jsonb)'
    ] LOOP
        EXECUTE format('REVOKE ALL ON FUNCTION %s FROM PUBLIC', fn);
        EXECUTE format('GRANT EXECUTE ON FUNCTION %s TO aureka_worksheet_runtime', fn);
    END LOOP;
END $$;

COMMIT;
