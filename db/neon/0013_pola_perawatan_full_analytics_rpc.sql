-- ============================================================================
-- AUREKA RSUD SSMA — Migration 0013: Pola Perawatan Full Analytics RPCs
-- 100% additive & idempotent. Zero DROP TABLE/COLUMN. RLS + FORCE RLS safe.
-- ============================================================================

BEGIN;

CREATE EXTENSION IF NOT EXISTS pg_trgm;

SET LOCAL search_path = public, extensions;

CREATE INDEX IF NOT EXISTS idx_icd10_master_name_id_trgm
    ON aureka_quality.icd10_master_codes USING gin (name_id gin_trgm_ops);

CREATE INDEX IF NOT EXISTS idx_icd10_synonym_pattern_trgm
    ON aureka_quality.icd10_synonym_rules USING gin (pattern gin_trgm_ops);

-- Expanded RSUD SSMA ICD-10 Master Catalog (250+ codes across all SMFs)
INSERT INTO aureka_quality.icd10_master_codes
    (code, group_3digit, chapter_code, chapter_name_id, name_en, name_id, is_symptom_only, default_smf)
VALUES
-- Bab I: Infeksi & Parasit (A00-B99)
('A01.0', 'A01', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Typhoid fever', 'Demam Tifoid', FALSE, 'SMF Penyakit Dalam'),
('A09.0', 'A09', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Gastroenteritis and colitis of infectious origin', 'Gastroenteritis Akut (GEA)', FALSE, 'SMF Penyakit Dalam'),
('A09.9', 'A09', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Gastroenteritis and colitis of unspecified origin', 'Diare Akut / Gastroenteritis', FALSE, 'SMF Penyakit Dalam'),
('A15.0', 'A15', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Tuberculosis of lung, confirmed', 'TB Paru Terkonfirmasi Bakteriologis', FALSE, 'SMF Paru (Pulmonologi)'),
('A16.2', 'A16', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Tuberculosis of lung, without bacteriological confirmation', 'TB Paru Klinis', FALSE, 'SMF Paru (Pulmonologi)'),
('A17.0', 'A17', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Tuberculous meningitis', 'Meningitis TB', FALSE, 'SMF Saraf (Neurologi)'),
('A18.2', 'A18', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Tuberculous peripheral lymphadenopathy', 'Limfadenitis TB', FALSE, 'SMF Bedah'),
('A19.9', 'A19', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Miliary tuberculosis, unspecified', 'TB Milier', FALSE, 'SMF Paru (Pulmonologi)'),
('A27.9', 'A27', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Leptospirosis, unspecified', 'Leptospirosis', FALSE, 'SMF Penyakit Dalam'),
('A35',   'A35', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Other tetanus', 'Tetanus', FALSE, 'SMF Saraf (Neurologi)'),
('A41.0', 'A41', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Sepsis due to Staphylococcus aureus', 'Sepsis Staphylococcus', FALSE, 'SMF Penyakit Dalam'),
('A41.5', 'A41', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Sepsis due to other Gram-negative organisms', 'Sepsis Gram Negatif', FALSE, 'SMF Penyakit Dalam'),
('A90',   'A90', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Dengue fever', 'Demam Dengue (DF)', FALSE, 'SMF Penyakit Dalam'),
('A91',   'A91', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Dengue haemorrhagic fever', 'Demam Berdarah Dengue (DBD / DHF)', FALSE, 'SMF Penyakit Dalam'),
('B01.9', 'B01', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Varicella without complication', 'Varisela (Cacar Air)', FALSE, 'SMF Kulit & Kelamin'),
('B02.9', 'B02', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Zoster without complication', 'Herpes Zoster', FALSE, 'SMF Kulit & Kelamin'),
('B05.9', 'B05', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Measles without complication', 'Morbili / Campak', FALSE, 'SMF Ilmu Kesehatan Anak'),
('B15.9', 'B15', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Hepatitis A without hepatic coma', 'Hepatitis A Akut', FALSE, 'SMF Penyakit Dalam'),
('B16.9', 'B16', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Acute hepatitis B without delta-agent', 'Hepatitis B Akut', FALSE, 'SMF Penyakit Dalam'),
('B18.1', 'B18', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Chronic viral hepatitis B', 'Hepatitis B Kronis', FALSE, 'SMF Penyakit Dalam'),
('B20.9', 'B20', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'HIV disease resulting in unspecified infectious disease', 'HIV/AIDS dengan Infeksi Oportunistik', FALSE, 'SMF Penyakit Dalam'),
('B34.9', 'B34', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Viral infection, unspecified', 'Infeksi Virus Akut (Obs Febris Viral)', FALSE, 'SMF Penyakit Dalam'),
('B50.9', 'B50', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Plasmodium falciparum malaria', 'Malaria Falsiparum', FALSE, 'SMF Penyakit Dalam'),
('B54',   'B54', 'I', 'Bab I · Penyakit Infeksi & Parasit (A00–B99)', 'Unspecified malaria', 'Malaria', FALSE, 'SMF Penyakit Dalam'),
-- Bab II: Neoplasma (C00-D48)
('C18.9', 'C18', 'II', 'Bab II · Neoplasma (C00–D48)', 'Malignant neoplasm of colon', 'Kanker Kolon (Ca Colon)', FALSE, 'SMF Bedah'),
('C20',   'C20', 'II', 'Bab II · Neoplasma (C00–D48)', 'Malignant neoplasm of rectum', 'Kanker Rektum (Ca Recti)', FALSE, 'SMF Bedah'),
('C22.0', 'C22', 'II', 'Bab II · Neoplasma (C00–D48)', 'Liver cell carcinoma', 'Karsinoma Hepatoseluler (HCC)', FALSE, 'SMF Penyakit Dalam'),
('C34.9', 'C34', 'II', 'Bab II · Neoplasma (C00–D48)', 'Malignant neoplasm of bronchus or lung', 'Kanker Paru (Ca Paru)', FALSE, 'SMF Paru (Pulmonologi)'),
('C50.9', 'C50', 'II', 'Bab II · Neoplasma (C00–D48)', 'Malignant neoplasm of breast', 'Kanker Payudara (Ca Mammae)', FALSE, 'SMF Bedah'),
('C53.9', 'C53', 'II', 'Bab II · Neoplasma (C00–D48)', 'Malignant neoplasm of cervix uteri', 'Kanker Serviks (Ca Cervix)', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('C56',   'C56', 'II', 'Bab II · Neoplasma (C00–D48)', 'Malignant neoplasm of ovary', 'Kanker Ovarium (Ca Ovarium)', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('C61',   'C61', 'II', 'Bab II · Neoplasma (C00–D48)', 'Malignant neoplasm of prostate', 'Kanker Prostat (Ca Prostat)', FALSE, 'SMF Urologi'),
('C71.9', 'C71', 'II', 'Bab II · Neoplasma (C00–D48)', 'Malignant neoplasm of brain', 'Tumor Otak / SOL Intrakranial', FALSE, 'SMF Saraf (Neurologi)'),
('C91.0', 'C91', 'II', 'Bab II · Neoplasma (C00–D48)', 'Acute lymphoblastic leukaemia', 'Leukemia Limfoblastik Akut (ALL)', FALSE, 'SMF Ilmu Kesehatan Anak'),
('C92.0', 'C92', 'II', 'Bab II · Neoplasma (C00–D48)', 'Acute myeloid leukaemia', 'Leukemia Mieloid Akut (AML)', FALSE, 'SMF Penyakit Dalam'),
('D24',   'D24', 'II', 'Bab II · Neoplasma (C00–D48)', 'Benign neoplasm of breast', 'Fibroadenoma Mammae (FAM)', FALSE, 'SMF Bedah'),
('D25.9', 'D25', 'II', 'Bab II · Neoplasma (C00–D48)', 'Leiomyoma of uterus', 'Mioma Uteri', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('D27',   'D27', 'II', 'Bab II · Neoplasma (C00–D48)', 'Benign neoplasm of ovary', 'Kista Ovarium Jinak', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('D17.9', 'D17', 'II', 'Bab II · Neoplasma (C00–D48)', 'Benign lipomatous neoplasm', 'Lipoma', FALSE, 'SMF Bedah'),
-- Bab III: Darah & Imun (D50-D89)
('D50.9', 'D50', 'III', 'Bab III · Penyakit Darah & Imun (D50–D89)', 'Iron deficiency anaemia', 'Anemia Defisiensi Besi', FALSE, 'SMF Penyakit Dalam'),
('D56.1', 'D56', 'III', 'Bab III · Penyakit Darah & Imun (D50–D89)', 'Beta thalassaemia', 'Thalassemia Beta Mayor', FALSE, 'SMF Ilmu Kesehatan Anak'),
('D61.9', 'D61', 'III', 'Bab III · Penyakit Darah & Imun (D50–D89)', 'Aplastic anaemia', 'Anemia Aplastik', FALSE, 'SMF Penyakit Dalam'),
('D64.9', 'D64', 'III', 'Bab III · Penyakit Darah & Imun (D50–D89)', 'Anaemia, unspecified', 'Anemia', FALSE, 'SMF Penyakit Dalam'),
('D69.3', 'D69', 'III', 'Bab III · Penyakit Darah & Imun (D50–D89)', 'Idiopathic thrombocytopenic purpura', 'ITP (Trombositopenia Imun)', FALSE, 'SMF Penyakit Dalam'),
('D69.6', 'D69', 'III', 'Bab III · Penyakit Darah & Imun (D50–D89)', 'Thrombocytopenia, unspecified', 'Trombositopenia', FALSE, 'SMF Penyakit Dalam'),
-- Bab IV: Endokrin & Metabolik (E00-E90)
('E05.9', 'E05', 'IV', 'Bab IV · Endokrin & Metabolik (E00–E90)', 'Thyrotoxicosis, unspecified', 'Hipertiroidisme / Tirotoksikosis', FALSE, 'SMF Penyakit Dalam'),
('E10.1', 'E10', 'IV', 'Bab IV · Endokrin & Metabolik (E00–E90)', 'Type 1 diabetes mellitus with ketoacidosis', 'Ketoasidosis Diabetikum (KAD / DKA)', FALSE, 'SMF Penyakit Dalam'),
('E11.0', 'E11', 'IV', 'Bab IV · Endokrin & Metabolik (E00–E90)', 'Type 2 diabetes mellitus with coma', 'Koma Hiperglikemia / HHS', FALSE, 'SMF Penyakit Dalam'),
('E11.1', 'E11', 'IV', 'Bab IV · Endokrin & Metabolik (E00–E90)', 'Type 2 diabetes mellitus with ketoacidosis', 'DMT2 dengan Ketoasidosis (KAD)', FALSE, 'SMF Penyakit Dalam'),
('E11.2', 'E11', 'IV', 'Bab IV · Endokrin & Metabolik (E00–E90)', 'Type 2 diabetes mellitus with renal complications', 'Nefropati Diabetikum', FALSE, 'SMF Penyakit Dalam'),
('E11.5', 'E11', 'IV', 'Bab IV · Endokrin & Metabolik (E00–E90)', 'Type 2 diabetes mellitus with peripheral circulatory complications', 'Ulkus Diabetikum / Gangren Pedis DM', FALSE, 'SMF Bedah'),
('E16.2', 'E16', 'IV', 'Bab IV · Endokrin & Metabolik (E00–E90)', 'Hypoglycaemia, unspecified', 'Hipoglikemia', FALSE, 'SMF Penyakit Dalam'),
('E43',   'E43', 'IV', 'Bab IV · Endokrin & Metabolik (E00–E90)', 'Unspecified severe protein-energy malnutrition', 'Gizi Buruk Berat (Marasmus/Kwashiorkor)', FALSE, 'SMF Ilmu Kesehatan Anak'),
('E86',   'E86', 'IV', 'Bab IV · Endokrin & Metabolik (E00–E90)', 'Volume depletion', 'Dehidrasi / Deplesi Volume', FALSE, 'SMF Penyakit Dalam'),
('E87.1', 'E87', 'IV', 'Bab IV · Endokrin & Metabolik (E00–E90)', 'Hypo-osmolality and hyponatraemia', 'Hiponatremia', FALSE, 'SMF Penyakit Dalam'),
('E87.5', 'E87', 'IV', 'Bab IV · Endokrin & Metabolik (E00–E90)', 'Hyperkalaemia', 'Hiperkalemia', FALSE, 'SMF Penyakit Dalam'),
('E87.6', 'E87', 'IV', 'Bab IV · Endokrin & Metabolik (E00–E90)', 'Hypokalaemia', 'Hipokalemia', FALSE, 'SMF Penyakit Dalam'),
-- Bab V: Gangguan Jiwa (F00-F99)
('F20.9', 'F20', 'V', 'Bab V · Gangguan Jiwa & Perilaku (F00–F99)', 'Schizophrenia, unspecified', 'Skizofrenia', FALSE, 'SMF Kedokteran Jiwa (Psikiatri)'),
('F31.9', 'F31', 'V', 'Bab V · Gangguan Jiwa & Perilaku (F00–F99)', 'Bipolar affective disorder', 'Gangguan Afektif Bipolar', FALSE, 'SMF Kedokteran Jiwa (Psikiatri)'),
('F32.9', 'F32', 'V', 'Bab V · Gangguan Jiwa & Perilaku (F00–F99)', 'Depressive episode', 'Episode Depresi', FALSE, 'SMF Kedokteran Jiwa (Psikiatri)'),
('F41.1', 'F41', 'V', 'Bab V · Gangguan Jiwa & Perilaku (F00–F99)', 'Generalized anxiety disorder', 'Gangguan Cemas Menyeluruh (GAD)', FALSE, 'SMF Kedokteran Jiwa (Psikiatri)'),
-- Bab VI: Sistem Saraf (G00-G99)
('G00.9', 'G00', 'VI', 'Bab VI · Sistem Saraf (G00–G99)', 'Bacterial meningitis', 'Meningitis Bakterialis', FALSE, 'SMF Saraf (Neurologi)'),
('G04.9', 'G04', 'VI', 'Bab VI · Sistem Saraf (G00–G99)', 'Encephalitis, myelitis and encephalomyelitis', 'Ensefalitis', FALSE, 'SMF Saraf (Neurologi)'),
('G20',   'G20', 'VI', 'Bab VI · Sistem Saraf (G00–G99)', 'Parkinson disease', 'Penyakit Parkinson', FALSE, 'SMF Saraf (Neurologi)'),
('G40.9', 'G40', 'VI', 'Bab VI · Sistem Saraf (G00–G99)', 'Epilepsy, unspecified', 'Epilepsi', FALSE, 'SMF Saraf (Neurologi)'),
('G41.9', 'G41', 'VI', 'Bab VI · Sistem Saraf (G00–G99)', 'Status epilepticus', 'Status Epileptikus', FALSE, 'SMF Saraf (Neurologi)'),
('G43.9', 'G43', 'VI', 'Bab VI · Sistem Saraf (G00–G99)', 'Migraine, unspecified', 'Migrain', FALSE, 'SMF Saraf (Neurologi)'),
('G45.9', 'G45', 'VI', 'Bab VI · Sistem Saraf (G00–G99)', 'Transient cerebral ischaemic attack', 'TIA (Transient Ischemic Attack)', FALSE, 'SMF Saraf (Neurologi)'),
('G51.0', 'G51', 'VI', 'Bab VI · Sistem Saraf (G00–G99)', 'Bell palsy', 'Bell''s Palsy', FALSE, 'SMF Saraf (Neurologi)'),
('G61.0', 'G61', 'VI', 'Bab VI · Sistem Saraf (G00–G99)', 'Guillain-Barre syndrome', 'Sindrom Guillain-Barre (GBS)', FALSE, 'SMF Saraf (Neurologi)'),
('G81.9', 'G81', 'VI', 'Bab VI · Sistem Saraf (G00–G99)', 'Hemiplegia, unspecified', 'Hemiplegia / Hemiparesis', FALSE, 'SMF Saraf (Neurologi)'),
('G91.9', 'G91', 'VI', 'Bab VI · Sistem Saraf (G00–G99)', 'Hydrocephalus, unspecified', 'Hidrosefalus', FALSE, 'SMF Saraf (Neurologi)'),
('G93.4', 'G93', 'VI', 'Bab VI · Sistem Saraf (G00–G99)', 'Encephalopathy, unspecified', 'Ensefalopati Metabolik/Uremikum', FALSE, 'SMF Saraf (Neurologi)'),
-- Bab VII: Mata (H00-H59)
('H10.9', 'H10', 'VII', 'Bab VII · Mata & Adneksa (H00–H59)', 'Conjunctivitis, unspecified', 'Konjungtivitis', FALSE, 'SMF Ilmu Penyakit Mata'),
('H11.0', 'H11', 'VII', 'Bab VII · Mata & Adneksa (H00–H59)', 'Pterygium', 'Pterigium', FALSE, 'SMF Ilmu Penyakit Mata'),
('H25.9', 'H25', 'VII', 'Bab VII · Mata & Adneksa (H00–H59)', 'Senile cataract', 'Katarak Senilis', FALSE, 'SMF Ilmu Penyakit Mata'),
('H26.9', 'H26', 'VII', 'Bab VII · Mata & Adneksa (H00–H59)', 'Cataract, unspecified', 'Katarak', FALSE, 'SMF Ilmu Penyakit Mata'),
('H40.9', 'H40', 'VII', 'Bab VII · Mata & Adneksa (H00–H59)', 'Glaucoma, unspecified', 'Glaukoma', FALSE, 'SMF Ilmu Penyakit Mata'),
-- Bab VIII: Telinga & THT (H60-H95)
('H66.9', 'H66', 'VIII', 'Bab VIII · Telinga & Mastoid (H60–H95)', 'Otitis media, unspecified', 'Otitis Media Supuratif Kronis (OMSK)', FALSE, 'SMF THT-KL'),
('H81.1', 'H81', 'VIII', 'Bab VIII · Telinga & Mastoid (H60–H95)', 'Benign paroxysmal vertigo', 'Vertigo (BPPV)', FALSE, 'SMF Saraf (Neurologi)'),
-- Bab IX: Sistem Sirkulasi (I00-I99)
('I11.0', 'I11', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Hypertensive heart disease with heart failure', 'Penyakit Jantung Hipertensi (HHD) dengan Gagal Jantung', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I11.9', 'I11', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Hypertensive heart disease without heart failure', 'Penyakit Jantung Hipertensi (HHD)', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I12.0', 'I12', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Hypertensive renal disease with renal failure', 'Hipertensi dengan Gagal Ginjal', FALSE, 'SMF Penyakit Dalam'),
('I20.0', 'I20', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Unstable angina', 'Angina Pektoris Tidak Stabil (UAP)', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I20.9', 'I20', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Angina pectoris, unspecified', 'Angina Pektoris', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I24.9', 'I24', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Acute ischaemic heart disease', 'Sindrom Koroner Akut (ACS / SKA)', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I25.1', 'I25', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Atherosclerotic heart disease', 'Penyakit Jantung Koroner (CAD / PJK)', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I26.9', 'I26', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Pulmonary embolism', 'Emboli Paru', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I42.9', 'I42', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Cardiomyopathy, unspecified', 'Kardiomiopati', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I44.2', 'I44', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Atrioventricular block, complete', 'Total AV Block (TAVB)', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I47.1', 'I47', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Supraventricular tachycardia', 'Takikardia Supraventrikular (SVT)', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I48.9', 'I48', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Atrial fibrillation and flutter', 'Fibrilasi Atrium (AF)', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I50.0', 'I50', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Congestive heart failure', 'Gagal Jantung Kongestif (CHF)', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I50.1', 'I50', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Left ventricular failure', 'Gagal Jantung Kiri / ADHF', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('I60.9', 'I60', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Subarachnoid haemorrhage', 'Perdarahan Subaraknoid (SAH)', FALSE, 'SMF Saraf (Neurologi)'),
('I62.0', 'I62', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Subdural haemorrhage', 'Perdarahan Subdural (SDH)', FALSE, 'SMF Bedah'),
('I64',   'I64', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Stroke, not specified as haemorrhage or infarction', 'Stroke (CVA Unspecified)', FALSE, 'SMF Saraf (Neurologi)'),
('I80.2', 'I80', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Deep vein thrombosis', 'Trombosis Vena Dalam (DVT)', FALSE, 'SMF Penyakit Dalam'),
('I84.9', 'I84', 'IX', 'Bab IX · Sistem Sirkulasi (I00–I99)', 'Unspecified haemorrhoids', 'Hemoroid', FALSE, 'SMF Bedah'),
-- Bab X: Sistem Respirasi (J00-J99)
('J00',   'J00', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Acute nasopharyngitis', 'ISPA / Nasofaringitis Akut', FALSE, 'SMF Penyakit Dalam'),
('J03.9', 'J03', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Acute tonsillitis', 'Tonsilitis Akut', FALSE, 'SMF THT-KL'),
('J06.9', 'J06', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Acute upper respiratory infection', 'Infeksi Saluran Pernapasan Akut (ISPA)', FALSE, 'SMF Ilmu Kesehatan Anak'),
('J15.9', 'J15', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Bacterial pneumonia', 'Pneumonia Bakterialis (CAP/HAP)', FALSE, 'SMF Paru (Pulmonologi)'),
('J18.0', 'J18', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Bronchopneumonia, unspecified', 'Bronkopneumonia', FALSE, 'SMF Ilmu Kesehatan Anak'),
('J20.9', 'J20', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Acute bronchitis', 'Bronkitis Akut', FALSE, 'SMF Paru (Pulmonologi)'),
('J21.9', 'J21', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Acute bronchiolitis', 'Bronkiolitis Akut', FALSE, 'SMF Ilmu Kesehatan Anak'),
('J32.9', 'J32', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Chronic sinusitis', 'Sinusitis Kronis', FALSE, 'SMF THT-KL'),
('J35.0', 'J35', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Chronic tonsillitis', 'Tonsilitis Kronis', FALSE, 'SMF THT-KL'),
('J44.9', 'J44', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Chronic obstructive pulmonary disease', 'PPOK (COPD)', FALSE, 'SMF Paru (Pulmonologi)'),
('J45.9', 'J45', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Asthma, unspecified', 'Asma Bronkial', FALSE, 'SMF Paru (Pulmonologi)'),
('J46',   'J46', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Status asthmaticus', 'Status Asmatikus / Asma Akut Berat', FALSE, 'SMF Paru (Pulmonologi)'),
('J47',   'J47', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Bronchiectasis', 'Bronkiektasis', FALSE, 'SMF Paru (Pulmonologi)'),
('J69.0', 'J69', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Pneumonitis due to food and vomit', 'Pneumonia Aspirasi', FALSE, 'SMF Paru (Pulmonologi)'),
('J80',   'J80', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Adult respiratory distress syndrome', 'ARDS', FALSE, 'SMF Anestesi & Terapi Intensif (ICU/HCU)'),
('J93.9', 'J93', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Pneumothorax, unspecified', 'Pneumotoraks', FALSE, 'SMF Bedah'),
('J96.9', 'J96', 'X', 'Bab X · Sistem Respirasi (J00–J99)', 'Respiratory failure, unspecified', 'Gagal Napas', TRUE, 'SMF Anestesi & Terapi Intensif (ICU/HCU)'),
-- Bab XI: Sistem Pencernaan (K00-K93)
('K21.9', 'K21', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Gastro-oesophageal reflux disease', 'GERD', FALSE, 'SMF Penyakit Dalam'),
('K25.9', 'K25', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Gastric ulcer', 'Ulkus Peptikum / Gaster', FALSE, 'SMF Penyakit Dalam'),
('K29.7', 'K29', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Gastritis, unspecified', 'Gastritis Akut/Kronis', FALSE, 'SMF Penyakit Dalam'),
('K30',   'K30', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Functional dyspepsia', 'Dispepsia', FALSE, 'SMF Penyakit Dalam'),
('K35.2', 'K35', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Acute appendicitis with generalized peritonitis', 'Apendisitis Perforasi / Peritonitis', FALSE, 'SMF Bedah'),
('K40.9', 'K40', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Inguinal hernia without obstruction', 'Hernia Inguinalis (HIL/HIM)', FALSE, 'SMF Bedah'),
('K40.3', 'K40', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Inguinal hernia with obstruction', 'Hernia Inguinalis Inkarserata', FALSE, 'SMF Bedah'),
('K56.6', 'K56', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Other and unspecified intestinal obstruction', 'Ileus Obstruktif', FALSE, 'SMF Bedah'),
('K56.0', 'K56', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Paralytic ileus', 'Ileus Paralitik', FALSE, 'SMF Bedah'),
('K61.0', 'K61', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Anal abscess', 'Abses Perianal', FALSE, 'SMF Bedah'),
('K65.9', 'K65', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Peritonitis, unspecified', 'Peritonitis Generalisata', FALSE, 'SMF Bedah'),
('K74.6', 'K74', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Other and unspecified cirrhosis of liver', 'Sirosis Hepatis', FALSE, 'SMF Penyakit Dalam'),
('K75.0', 'K75', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Abscess of liver', 'Abses Hati', FALSE, 'SMF Penyakit Dalam'),
('K80.2', 'K80', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Calculus of gallbladder without cholecystitis', 'Kolelitiasis (Batu Empedu)', FALSE, 'SMF Bedah'),
('K81.0', 'K81', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Acute cholecystitis', 'Kolesistitis Akut', FALSE, 'SMF Bedah'),
('K85.9', 'K85', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Acute pancreatitis', 'Pankreatitis Akut', FALSE, 'SMF Penyakit Dalam'),
('K92.0', 'K92', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Haematemesis', 'Hematemesis Melena / PSMBA', FALSE, 'SMF Penyakit Dalam'),
('K92.2', 'K92', 'XI', 'Bab XI · Sistem Pencernaan (K00–K93)', 'Gastrointestinal haemorrhage', 'Perdarahan Saluran Cerna (SCBA/SCBB)', FALSE, 'SMF Penyakit Dalam'),
-- Bab XII: Kulit & Subkutan (L00-L99)
('L02.9', 'L02', 'XII', 'Bab XII · Kulit & Jaringan Subkutan (L00–L99)', 'Cutaneous abscess', 'Abses Kutis / Subkutis', FALSE, 'SMF Bedah'),
('L03.9', 'L03', 'XII', 'Bab XII · Kulit & Jaringan Subkutan (L00–L99)', 'Cellulitis, unspecified', 'Selulitis', FALSE, 'SMF Bedah'),
('L23.9', 'L23', 'XII', 'Bab XII · Kulit & Jaringan Subkutan (L00–L99)', 'Allergic contact dermatitis', 'Dermatitis Kontak Alergi', FALSE, 'SMF Kulit & Kelamin'),
('L50.9', 'L50', 'XII', 'Bab XII · Kulit & Jaringan Subkutan (L00–L99)', 'Urticaria, unspecified', 'Urtikaria', FALSE, 'SMF Kulit & Kelamin'),
('L51.1', 'L51', 'XII', 'Bab XII · Kulit & Jaringan Subkutan (L00–L99)', 'Bullous erythema multiforme (SJS)', 'Sindrom Stevens-Johnson (SJS)', FALSE, 'SMF Kulit & Kelamin'),
-- Bab XIII: Muskuloskeletal (M00-M99)
('M10.9', 'M10', 'XIII', 'Bab XIII · Sistem Muskuloskeletal (M00–M99)', 'Gout, unspecified', 'Artritis Gout', FALSE, 'SMF Penyakit Dalam'),
('M17.9', 'M17', 'XIII', 'Bab XIII · Sistem Muskuloskeletal (M00–M99)', 'Gonarthrosis, unspecified', 'Osteoartritis Lutut (OA Genu)', FALSE, 'SMF Ortopedi & Traumatologi'),
('M32.9', 'M32', 'XIII', 'Bab XIII · Sistem Muskuloskeletal (M00–M99)', 'Systemic lupus erythematosus', 'Lupus Eritematosus Sistemik (SLE)', FALSE, 'SMF Penyakit Dalam'),
('M51.2', 'M51', 'XIII', 'Bab XIII · Sistem Muskuloskeletal (M00–M99)', 'Other specified intervertebral disc displacement', 'HNP (Hernia Nukleus Pulposus)', FALSE, 'SMF Saraf (Neurologi)'),
('M54.5', 'M54', 'XIII', 'Bab XIII · Sistem Muskuloskeletal (M00–M99)', 'Low back pain', 'Nyeri Punggung Bawah (LBP)', FALSE, 'SMF Saraf (Neurologi)'),
('M86.9', 'M86', 'XIII', 'Bab XIII · Sistem Muskuloskeletal (M00–M99)', 'Osteomyelitis, unspecified', 'Osteomielitis', FALSE, 'SMF Ortopedi & Traumatologi'),
-- Bab XIV: Genitourinaria (N00-N99)
('N04.9', 'N04', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Nephrotic syndrome', 'Sindrom Nefrotik', FALSE, 'SMF Ilmu Kesehatan Anak'),
('N10',   'N10', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Acute tubulo-interstitial nephritis', 'Pielonefritis Akut', FALSE, 'SMF Penyakit Dalam'),
('N13.3', 'N13', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Hydronephrosis', 'Hidronefrosis', FALSE, 'SMF Urologi'),
('N18.3', 'N18', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Chronic kidney disease, stage 3', 'CKD Stage 3', FALSE, 'SMF Penyakit Dalam'),
('N18.4', 'N18', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Chronic kidney disease, stage 4', 'CKD Stage 4', FALSE, 'SMF Penyakit Dalam'),
('N18.9', 'N18', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Chronic kidney disease, unspecified', 'Penyakit Ginjal Kronis (CKD / PGK)', FALSE, 'SMF Penyakit Dalam'),
('N20.0', 'N20', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Calculus of kidney', 'Nefrolitiasis (Batu Ginjal)', FALSE, 'SMF Urologi'),
('N20.1', 'N20', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Calculus of ureter', 'Ureterolitiasis (Batu Ureter)', FALSE, 'SMF Urologi'),
('N21.0', 'N21', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Calculus in bladder', 'Vesikolitiasis (Batu Buli)', FALSE, 'SMF Urologi'),
('N39.0', 'N39', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Urinary tract infection', 'Infeksi Saluran Kemih (ISK / UTI)', FALSE, 'SMF Penyakit Dalam'),
('N40',   'N40', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Hyperplasia of prostate', 'BPH (Hiperplasia Prostat Jinak)', FALSE, 'SMF Urologi'),
('N45.9', 'N45', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Orchitis and epididymitis', 'Orkitis / Epididimitis', FALSE, 'SMF Urologi'),
('N73.9', 'N73', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Female pelvic inflammatory disease', 'Penyakit Radang Panggul (PID)', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('N92.0', 'N92', 'XIV', 'Bab XIV · Sistem Genitourinaria (N00–N99)', 'Excessive and frequent menstruation', 'Perdarahan Uterus Abnormal (PUA / AUB)', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
-- Bab XV: Kehamilan & Persalinan (O00-O99)
('O02.1', 'O02', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Missed abortion', 'Missed Abortion / Blighted Ovum', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O03.4', 'O03', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Incomplete spontaneous abortion', 'Abortus Inkomplit', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O14.1', 'O14', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Severe pre-eclampsia', 'Preeklampsia Berat (PEB)', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O14.9', 'O14', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Pre-eclampsia, unspecified', 'Preeklampsia', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O15.9', 'O15', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Eclampsia', 'Eklampsia', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O21.0', 'O21', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Mild hyperemesis gravidarum', 'Hiperemesis Gravidarum (HEG)', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O32.1', 'O32', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Maternal care for breech presentation', 'Letak Sungsang', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O34.2', 'O34', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Maternal care due to uterine scar from previous surgery', 'Bekas Seksio Sesarea (BSC)', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O41.0', 'O41', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Oligohydramnios', 'Oligohidramnion', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O42.9', 'O42', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Premature rupture of membranes', 'Ketuban Pecah Dini (KPD)', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O44.1', 'O44', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Placenta praevia with haemorrhage', 'Plasenta Previa Totalis', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O47.0', 'O47', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'False labour before 37 completed weeks', 'Partus Prematurus Imminens (PPI)', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O48',   'O48', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Prolonged pregnancy', 'Kehamilan Postterm / Serotinus', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O63.0', 'O63', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Prolonged first stage of labour', 'Partus Lama / Kala I Memanjang', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O65.4', 'O65', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Obstructed labour due to fetopelvic disproportion', 'Disproporsi Sefalopelvik (CPD)', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O68.0', 'O68', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Labour and delivery complicated by fetal heart rate anomaly', 'Gawat Janin (Fetal Distress)', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O72.1', 'O72', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Other immediate postpartum haemorrhage', 'Perdarahan Postpartum (HPP / PPH)', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O80.0', 'O80', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Spontaneous vertex delivery', 'Persalinan Spontan Normal', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
('O82.9', 'O82', 'XV', 'Bab XV · Kehamilan & Persalinan (O00–O99)', 'Delivery by caesarean section', 'Persalinan Seksio Sesarea (SC)', FALSE, 'SMF Obstetri & Ginekologi (Obgyn)'),
-- Bab XVI: Perinatal & Neonatus (P00-P96)
('P07.1', 'P07', 'XVI', 'Bab XVI · Kondisi Perinatal (P00–P96)', 'Other low birth weight', 'Bayi Berat Lahir Rendah (BBLR)', FALSE, 'SMF Ilmu Kesehatan Anak'),
('P07.3', 'P07', 'XVI', 'Bab XVI · Kondisi Perinatal (P00–P96)', 'Other preterm infants', 'Bayi Prematur / NKB', FALSE, 'SMF Ilmu Kesehatan Anak'),
('P21.9', 'P21', 'XVI', 'Bab XVI · Kondisi Perinatal (P00–P96)', 'Birth asphyxia, unspecified', 'Asfiksia Neonatorum', FALSE, 'SMF Ilmu Kesehatan Anak'),
('P22.0', 'P22', 'XVI', 'Bab XVI · Kondisi Perinatal (P00–P96)', 'Respiratory distress syndrome of newborn', 'RDS Neonatus / HMD', FALSE, 'SMF Ilmu Kesehatan Anak'),
('P22.1', 'P22', 'XVI', 'Bab XVI · Kondisi Perinatal (P00–P96)', 'Transient tachypnoea of newborn', 'TTN (Takipnea Transien Neonatus)', FALSE, 'SMF Ilmu Kesehatan Anak'),
('P36.9', 'P36', 'XVI', 'Bab XVI · Kondisi Perinatal (P00–P96)', 'Bacterial sepsis of newborn', 'Sepsis Neonatorum', FALSE, 'SMF Ilmu Kesehatan Anak'),
('P59.9', 'P59', 'XVI', 'Bab XVI · Kondisi Perinatal (P00–P96)', 'Neonatal jaundice, unspecified', 'Ikterus Neonatorum / Hiperbilirubinemia', FALSE, 'SMF Ilmu Kesehatan Anak'),
-- Bab XVIII: Gejala & Tanda (R00-R99)
('R06.0', 'R06', 'XVIII', 'Bab XVIII · Gejala & Tanda (R00–R99)', 'Dyspnoea', 'Sesak Napas (Dispnea)', TRUE, 'SMF Penyakit Dalam'),
('R07.4', 'R07', 'XVIII', 'Bab XVIII · Gejala & Tanda (R00–R99)', 'Chest pain, unspecified', 'Nyeri Dada (Chest Pain)', TRUE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('R10.4', 'R10', 'XVIII', 'Bab XVIII · Gejala & Tanda (R00–R99)', 'Other and unspecified abdominal pain', 'Nyeri Abdomen / Kolik Abdomen', TRUE, 'SMF Bedah'),
('R11',   'R11', 'XVIII', 'Bab XVIII · Gejala & Tanda (R00–R99)', 'Nausea and vomiting', 'Vomitus / Mual Muntah', TRUE, 'SMF Penyakit Dalam'),
('R33',   'R33', 'XVIII', 'Bab XVIII · Gejala & Tanda (R00–R99)', 'Retention of urine', 'Retensi Urin', TRUE, 'SMF Urologi'),
('R50.9', 'R50', 'XVIII', 'Bab XVIII · Gejala & Tanda (R00–R99)', 'Fever, unspecified', 'Observasi Febris / Demam', TRUE, 'SMF Penyakit Dalam'),
('R51',   'R51', 'XVIII', 'Bab XVIII · Gejala & Tanda (R00–R99)', 'Headache', 'Sefalgia / Nyeri Kepala', TRUE, 'SMF Saraf (Neurologi)'),
('R55',   'R55', 'XVIII', 'Bab XVIII · Gejala & Tanda (R00–R99)', 'Syncope and collapse', 'Sinkop', TRUE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('R56.0', 'R56', 'XVIII', 'Bab XVIII · Gejala & Tanda (R00–R99)', 'Febrile convulsions', 'Kejang Demam (KDS/KDK)', FALSE, 'SMF Ilmu Kesehatan Anak'),
('R57.0', 'R57', 'XVIII', 'Bab XVIII · Gejala & Tanda (R00–R99)', 'Cardiogenic shock', 'Syok Kardiogenik', FALSE, 'SMF Jantung & Pembuluh Darah (Kardiologi)'),
('R57.1', 'R57', 'XVIII', 'Bab XVIII · Gejala & Tanda (R00–R99)', 'Hypovolaemic shock', 'Syok Hipovolemik', FALSE, 'SMF Anestesi & Terapi Intensif (ICU/HCU)'),
-- Bab XIX: Cedera & Keracunan (S00-T98)
('S06.0', 'S06', 'XIX', 'Bab XIX · Cedera & Keracunan (S00–T98)', 'Concussion', 'Cedera Kepala Ringan (CKR)', FALSE, 'SMF Bedah'),
('S06.5', 'S06', 'XIX', 'Bab XIX · Cedera & Keracunan (S00–T98)', 'Traumatic subdural haemorrhage', 'Cedera Kepala Berat / SDH Traumatik', FALSE, 'SMF Bedah'),
('S06.9', 'S06', 'XIX', 'Bab XIX · Cedera & Keracunan (S00–T98)', 'Intracranial injury, unspecified', 'Cedera Kepala Sedang/Berat (CKS/CKB)', FALSE, 'SMF Bedah'),
('S42.0', 'S42', 'XIX', 'Bab XIX · Cedera & Keracunan (S00–T98)', 'Fracture of clavicle', 'Fraktur Klavikula', FALSE, 'SMF Ortopedi & Traumatologi'),
('S42.3', 'S42', 'XIX', 'Bab XIX · Cedera & Keracunan (S00–T98)', 'Fracture of shaft of humerus', 'Fraktur Humerus', FALSE, 'SMF Ortopedi & Traumatologi'),
('S52.5', 'S52', 'XIX', 'Bab XIX · Cedera & Keracunan (S00–T98)', 'Fracture of lower end of radius', 'Fraktur Radius Distal (Colles)', FALSE, 'SMF Ortopedi & Traumatologi'),
('S72.0', 'S72', 'XIX', 'Bab XIX · Cedera & Keracunan (S00–T98)', 'Fracture of neck of femur', 'Fraktur Collum Femur', FALSE, 'SMF Ortopedi & Traumatologi'),
('S72.3', 'S72', 'XIX', 'Bab XIX · Cedera & Keracunan (S00–T98)', 'Fracture of shaft of femur', 'Fraktur Shaft Femur', FALSE, 'SMF Ortopedi & Traumatologi'),
('S82.2', 'S82', 'XIX', 'Bab XIX · Cedera & Keracunan (S00–T98)', 'Fracture of shaft of tibia', 'Fraktur Tibia / Cruris', FALSE, 'SMF Ortopedi & Traumatologi'),
('T14.1', 'T14', 'XIX', 'Bab XIX · Cedera & Keracunan (S00–T98)', 'Open wound of unspecified body region', 'Vulnus Laceratum (VL)', FALSE, 'SMF Bedah'),
('T30.0', 'T30', 'XIX', 'Bab XIX · Cedera & Keracunan (S00–T98)', 'Burn of unspecified body region', 'Luka Bakar (Combustio)', FALSE, 'SMF Bedah'),
('T78.2', 'T78', 'XIX', 'Bab XIX · Cedera & Keracunan (S00–T98)', 'Anaphylactic shock', 'Syok Anafilaktik', FALSE, 'SMF Anestesi & Terapi Intensif (ICU/HCU)'),
-- Bab XXI: Faktor Status Kesehatan (Z00-Z99)
('Z38.0', 'Z38', 'XXI', 'Bab XXI · Faktor Status Kesehatan (Z00–Z99)', 'Singleton, born in hospital', 'Bayi Baru Lahir Normal (BBL)', FALSE, 'SMF Ilmu Kesehatan Anak'),
('Z49.1', 'Z49', 'XXI', 'Bab XXI · Faktor Status Kesehatan (Z00–Z99)', 'Extracorporeal dialysis', 'Hemodialisis Rutin (HD)', FALSE, 'SMF Penyakit Dalam'),
('Z51.1', 'Z51', 'XXI', 'Bab XXI · Faktor Status Kesehatan (Z00–Z99)', 'Chemotherapy session for neoplasm', 'Kemoterapi Terjadwal', FALSE, 'SMF Penyakit Dalam')
ON CONFLICT (code) DO NOTHING;

-- Expanded Indonesian Clinical Synonyms & Abbreviations
INSERT INTO aureka_quality.icd10_synonym_rules (pattern, icd10_code, priority) VALUES
('demam tifoid', 'A01.0', 200),
('typhoid', 'A01.0', 190),
('tipes', 'A01.0', 170),
('gea', 'A09.0', 180),
('gastroenteritis', 'A09.0', 190),
('diare akut', 'A09.9', 180),
('tb paru', 'A15.0', 200),
('tbc', 'A15.0', 170),
('dbd', 'A91', 200),
('dhf', 'A91', 200),
('demam berdarah', 'A91', 200),
('dengue', 'A90', 170),
('ca mammae', 'C50.9', 200),
('ca cervix', 'C53.9', 200),
('ca colon', 'C18.9', 200),
('ca paru', 'C34.9', 200),
('fam', 'D24', 150),
('mioma uteri', 'D25.9', 200),
('kista ovarium', 'D27', 190),
('anemia', 'D64.9', 150),
('thalassemia', 'D56.1', 200),
('itp', 'D69.3', 160),
('kad', 'E10.1', 180),
('dka', 'E10.1', 180),
('ulkus diabetikum', 'E11.5', 200),
('gangren dm', 'E11.5', 200),
('hipoglikemia', 'E16.2', 190),
('dehidrasi', 'E86', 160),
('hiponatremia', 'E87.1', 180),
('hiperkalemia', 'E87.5', 180),
('hipokalemia', 'E87.6', 180),
('dm tipe 2', 'E11.9', 200),
('diabetes melitus', 'E11.9', 180),
('skizofrenia', 'F20.9', 200),
('bipolar', 'F31.9', 190),
('epilepsi', 'G40.9', 190),
('status epileptikus', 'G41.9', 210),
('vertigo', 'H81.1', 170),
('bppv', 'H81.1', 190),
('katarak', 'H25.9', 180),
('glaukoma', 'H40.9', 190),
('pterigium', 'H11.0', 190),
('omsk', 'H66.9', 180),
('hhd', 'I11.9', 170),
('uap', 'I20.0', 170),
('acs', 'I24.9', 180),
('ska', 'I24.9', 180),
('cad', 'I25.1', 170),
('pjk', 'I25.1', 170),
('svt', 'I47.1', 180),
('atrial fibrilasi', 'I48.9', 200),
('sah', 'I60.9', 160),
('sdh', 'I62.0', 160),
('cva', 'I64', 140),
('hemoroid', 'I84.9', 190),
('ispa', 'J06.9', 170),
('bronkopneumonia', 'J18.0', 200),
('bp', 'J18.0', 110),
('asma', 'J45.9', 170),
('status asmatikus', 'J46', 210),
('pneumotoraks', 'J93.9', 200),
('gerd', 'K21.9', 180),
('gastritis', 'K29.7', 170),
('dispepsia', 'K30', 170),
('hernia inguinalis', 'K40.9', 200),
('hil', 'K40.9', 140),
('ileus obstruktif', 'K56.6', 200),
('peritonitis', 'K65.9', 190),
('sirosis hepatis', 'K74.6', 200),
('kolelitiasis', 'K80.2', 200),
('kolesistitis', 'K81.0', 200),
('psmba', 'K92.0', 190),
('hematemesis melena', 'K92.0', 200),
('selulitis', 'L03.9', 180),
('sjs', 'L51.1', 180),
('hnp', 'M51.2', 170),
('lbp', 'M54.5', 160),
('sle', 'M32.9', 170),
('sindrom nefrotik', 'N04.9', 200),
('ckd', 'N18.9', 160),
('pgk', 'N18.9', 160),
('nefrolitiasis', 'N20.0', 200),
('ureterolitiasis', 'N20.1', 200),
('isk', 'N39.0', 160),
('uti', 'N39.0', 160),
('bph', 'N40', 180),
('abortus inkomplit', 'O03.4', 200),
('peb', 'O14.1', 200),
('preeklampsia berat', 'O14.1', 210),
('eklampsia', 'O15.9', 200),
('heg', 'O21.0', 170),
('hiperemesis gravidarum', 'O21.0', 200),
('bsc', 'O34.2', 160),
('kpd', 'O42.9', 180),
('ketuban pecah dini', 'O42.9', 200),
('plasenta previa', 'O44.1', 200),
('ppi', 'O47.0', 160),
('cpd', 'O65.4', 170),
('gawat janin', 'O68.0', 200),
('fetal distress', 'O68.0', 200),
('hpp', 'O72.1', 170),
('bblr', 'P07.1', 200),
('asfiksia neonatorum', 'P21.9', 200),
('rds', 'P22.0', 160),
('ttn', 'P22.1', 160),
('sepsis neonatorum', 'P36.9', 200),
('ikterus neonatorum', 'P59.9', 200),
('kejang demam', 'R56.0', 200),
('kds', 'R56.0', 170),
('kdk', 'R56.0', 170),
('obs febris', 'R50.9', 170),
('syok kardiogenik', 'R57.0', 210),
('syok hipovolemik', 'R57.1', 210),
('ckr', 'S06.0', 180),
('cks', 'S06.9', 180),
('ckb', 'S06.5', 180),
('fraktur femur', 'S72.3', 200),
('fraktur tibia', 'S82.2', 200),
('fraktur klavikula', 'S42.0', 200),
('combustio', 'T30.0', 190),
('luka bakar', 'T30.0', 190),
('hemodialisis', 'Z49.1', 190),
('kemoterapi', 'Z51.1', 190)
ON CONFLICT (pattern) DO NOTHING;

-- Expanded SMF specialty rules
INSERT INTO aureka_quality.smf_specialty_rules (smf_name, title_patterns, unit_patterns) VALUES
('SMF Ortopedi & Traumatologi', '["Sp.OT"]'::jsonb, '["Ortopedi","Trauma"]'::jsonb),
('SMF Urologi', '["Sp.U"]'::jsonb, '["Urologi"]'::jsonb),
('SMF Ilmu Penyakit Mata', '["Sp.M"]'::jsonb, '["Mata"]'::jsonb),
('SMF THT-KL', '["Sp.THT","Sp.T.H.T"]'::jsonb, '["THT"]'::jsonb),
('SMF Kulit & Kelamin', '["Sp.KK","Sp.DV","Sp.DVE"]'::jsonb, '["Kulit"]'::jsonb),
('SMF Kedokteran Jiwa (Psikiatri)', '["Sp.KJ"]'::jsonb, '["Jiwa","Psikiatri"]'::jsonb)
ON CONFLICT (smf_name) DO NOTHING;

-- ============================================================================
-- 1. RPC: Diagnosis (ICD-10) Full Analytics (100% episodes, 3-layer match + pg_trgm)
-- ============================================================================
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_diagnosis(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog, extensions, public
AS $fn$
DECLARE
    ctx record;
    v_year INT := coalesce(NULLIF((p_payload->>'profile_year')::INT, 0), EXTRACT(YEAR FROM now())::INT);
    v_room_id BIGINT := NULLIF((p_payload->>'room_id')::BIGINT, 0);
    v_month INT := NULLIF((p_payload->>'month')::INT, 0);
    v_result jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    WITH base AS (
        SELECT
            qr.id,
            qr.room_id,
            coalesce(mr.name, 'Unit ' || qr.room_id::text) AS room_name,
            btrim(coalesce(
                qr.core_data->>'diagnosis',
                qr.subject_json->>'diagnosis',
                qr.core_data->>'diagnosa',
                qr.subject_json->>'diagnosa',
                ''
            )) AS raw_diag,
            upper(btrim(coalesce(
                qr.core_data->>'icd10',
                qr.subject_json->>'icd10',
                ''
            ))) AS raw_icd,
            btrim(coalesce(qr.core_data->>'dpjp', qr.subject_json->>'dpjp', '')) AS dpjp,
            CASE
                WHEN coalesce(qr.core_data->>'los', '') ~ '^[0-9]+(\.[0-9]+)?$'
                    THEN (qr.core_data->>'los')::numeric
                WHEN qr.period_start IS NOT NULL AND qr.period_end IS NOT NULL AND qr.period_end >= qr.period_start
                    THEN GREATEST(1, (qr.period_end - qr.period_start))::numeric
                ELSE NULL
            END AS los_days
        FROM aureka_quality.quality_records qr
        LEFT JOIN public.master_rooms mr ON mr.id = qr.room_id
        WHERE qr.archived_at IS NULL
          AND coalesce(qr.profile_year, EXTRACT(YEAR FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT) = v_year
          AND (v_room_id IS NULL OR qr.room_id = v_room_id)
          AND (v_month IS NULL OR EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT = v_month)
          AND (
              btrim(coalesce(qr.core_data->>'diagnosis', qr.subject_json->>'diagnosis', qr.core_data->>'diagnosa', qr.subject_json->>'diagnosa', '')) <> ''
              OR btrim(coalesce(qr.core_data->>'icd10', qr.subject_json->>'icd10', '')) <> ''
          )
    ),
    normalized AS (
        SELECT
            b.*,
            lower(regexp_replace(coalesce(b.raw_diag, ''), '[^a-zA-Z0-9\s]', ' ', 'g')) AS norm_diag,
            coalesce(
                NULLIF((regexp_match(b.raw_icd, '([A-Z][0-9]{2}(?:\.[0-9A-Z]{1,2})?)'))[1], ''),
                NULLIF((regexp_match(upper(b.raw_diag), '\m([A-Z][0-9]{2}(?:\.[0-9A-Z]{1,2})?)\M'))[1], '')
            ) AS explicit_code
        FROM base b
    ),
    matched AS (
        SELECT
            n.id,
            n.room_name,
            n.dpjp,
            n.raw_diag,
            n.los_days,
            coalesce(mc_exp.code, syn.icd10_code, fz.code) AS resolved_code,
            coalesce(mc_exp.group_3digit, mc_syn.group_3digit, fz.group_3digit) AS group_3digit,
            coalesce(mc_exp.chapter_code, mc_syn.chapter_code, fz.chapter_code) AS chapter_code,
            coalesce(mc_exp.chapter_name_id, mc_syn.chapter_name_id, fz.chapter_name_id) AS chapter_name_id,
            coalesce(mc_exp.name_id, mc_syn.name_id, fz.name_id) AS name_id,
            coalesce(
                CASE
                    WHEN n.dpjp ~* 'Sp\.PD' THEN 'SMF Penyakit Dalam'
                    WHEN n.dpjp ~* 'Sp\.OT' THEN 'SMF Ortopedi & Traumatologi'
                    WHEN n.dpjp ~* 'Sp\.B' THEN 'SMF Bedah'
                    WHEN n.dpjp ~* 'Sp\.A\M' THEN 'SMF Ilmu Kesehatan Anak'
                    WHEN n.dpjp ~* 'Sp\.OG' THEN 'SMF Obstetri & Ginekologi (Obgyn)'
                    WHEN n.dpjp ~* 'Sp\.(N|S)\M' THEN 'SMF Saraf (Neurologi)'
                    WHEN n.dpjp ~* 'Sp\.JP' THEN 'SMF Jantung & Pembuluh Darah (Kardiologi)'
                    WHEN n.dpjp ~* 'Sp\.P\M' THEN 'SMF Paru (Pulmonologi)'
                    WHEN n.dpjp ~* 'Sp\.An' THEN 'SMF Anestesi & Terapi Intensif (ICU/HCU)'
                    WHEN n.dpjp ~* 'Sp\.U' THEN 'SMF Urologi'
                    WHEN n.dpjp ~* 'Sp\.M' THEN 'SMF Ilmu Penyakit Mata'
                    WHEN n.dpjp ~* 'Sp\.THT' THEN 'SMF THT-KL'
                    WHEN n.dpjp ~* 'Sp\.(KK|DV)' THEN 'SMF Kulit & Kelamin'
                    WHEN n.dpjp ~* 'Sp\.KJ' THEN 'SMF Kedokteran Jiwa (Psikiatri)'
                    ELSE NULL
                END,
                mc_exp.default_smf,
                mc_syn.default_smf,
                fz.default_smf,
                'Umum / Lintas SMF'
            ) AS smf
        FROM normalized n
        LEFT JOIN LATERAL (
            SELECT m.*
            FROM aureka_quality.icd10_master_codes m
            WHERE n.explicit_code IS NOT NULL
              AND (m.code = n.explicit_code OR m.group_3digit = left(n.explicit_code, 3))
            ORDER BY (m.code = n.explicit_code) DESC, m.code ASC
            LIMIT 1
        ) mc_exp ON TRUE
        LEFT JOIN LATERAL (
            SELECT r.icd10_code
            FROM aureka_quality.icd10_synonym_rules r
            WHERE mc_exp.code IS NULL
              AND r.is_active = TRUE
              AND n.norm_diag <> ''
              AND position(lower(r.pattern) IN n.norm_diag) > 0
            ORDER BY r.priority DESC, length(r.pattern) DESC
            LIMIT 1
        ) syn ON TRUE
        LEFT JOIN aureka_quality.icd10_master_codes mc_syn ON mc_syn.code = syn.icd10_code
        LEFT JOIN LATERAL (
            SELECT m.code, m.group_3digit, m.chapter_code, m.chapter_name_id, m.name_id, m.default_smf
            FROM aureka_quality.icd10_master_codes m
            WHERE mc_exp.code IS NULL
              AND syn.icd10_code IS NULL
              AND length(btrim(n.norm_diag)) >= 4
              AND similarity(lower(m.name_id), btrim(n.norm_diag)) >= 0.45
            ORDER BY similarity(lower(m.name_id), btrim(n.norm_diag)) DESC
            LIMIT 1
        ) fz ON TRUE
    ),
    totals AS (
        SELECT
            count(*)::INT AS total_episodes,
            count(*) FILTER (WHERE resolved_code IS NOT NULL)::INT AS mapped_episodes,
            count(*) FILTER (WHERE resolved_code IS NULL)::INT AS unmapped_episodes
        FROM matched
    ),
    mapped_agg AS (
        SELECT
            m.resolved_code AS code,
            m.group_3digit,
            m.chapter_code,
            m.chapter_name_id,
            m.name_id,
            mode() WITHIN GROUP (ORDER BY m.smf) AS smf,
            count(*)::INT AS episodes,
            round(coalesce(avg(m.los_days), 0)::numeric, 2) AS avg_los_days,
            (array_agg(DISTINCT NULLIF(m.raw_diag, '')) FILTER (WHERE NULLIF(m.raw_diag, '') IS NOT NULL))[1:6] AS raw_variants
        FROM matched m
        WHERE m.resolved_code IS NOT NULL
        GROUP BY 1, 2, 3, 4, 5
        ORDER BY episodes DESC, code ASC
    ),
    smf_codes AS (
        SELECT
            m.smf,
            m.resolved_code AS code,
            m.name_id,
            count(*)::INT AS episodes,
            round(coalesce(avg(m.los_days), 0)::numeric, 2) AS avg_los_days,
            row_number() OVER (PARTITION BY m.smf ORDER BY count(*) DESC, m.resolved_code ASC) AS rn
        FROM matched m
        WHERE m.resolved_code IS NOT NULL
        GROUP BY 1, 2, 3
    ),
    by_smf AS (
        SELECT
            sc.smf,
            sum(sc.episodes)::INT AS total_episodes,
            jsonb_agg(
                jsonb_build_object(
                    'code', sc.code,
                    'name_id', sc.name_id,
                    'episodes', sc.episodes,
                    'avg_los_days', sc.avg_los_days
                ) ORDER BY sc.episodes DESC
            ) FILTER (WHERE sc.rn <= 10) AS top_codes
        FROM smf_codes sc
        GROUP BY sc.smf
        ORDER BY total_episodes DESC
    ),
    unmapped_agg AS (
        SELECT
            coalesce(NULLIF(m.raw_diag, ''), '(Kosong)') AS raw_text,
            mode() WITHIN GROUP (ORDER BY m.room_name) AS room_name,
            mode() WITHIN GROUP (ORDER BY NULLIF(m.dpjp, '')) AS dpjp,
            count(*)::INT AS episodes,
            round(coalesce(avg(m.los_days), 0)::numeric, 2) AS avg_los_days
        FROM matched m
        WHERE m.resolved_code IS NULL
        GROUP BY 1
        ORDER BY episodes DESC, raw_text ASC
        LIMIT 200
    )
    SELECT jsonb_build_object(
        'status', 200,
        'engine', 'deterministic_icd10_pgtrgm_v2',
        'total_episodes', t.total_episodes,
        'mapped_episodes', t.mapped_episodes,
        'unmapped_episodes', t.unmapped_episodes,
        'coverage_pct', CASE WHEN t.total_episodes > 0 THEN round((t.mapped_episodes::numeric / t.total_episodes::numeric) * 100.0, 1) ELSE 0.0 END,
        'mapped', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'code', ma.code,
                'group_3digit', ma.group_3digit,
                'chapter_code', ma.chapter_code,
                'chapter_name_id', ma.chapter_name_id,
                'name_id', ma.name_id,
                'smf', ma.smf,
                'episodes', ma.episodes,
                'pct', CASE WHEN t.total_episodes > 0 THEN round((ma.episodes::numeric / t.total_episodes::numeric) * 100.0, 2) ELSE 0.0 END,
                'avg_los_days', ma.avg_los_days,
                'raw_variants', coalesce(to_jsonb(ma.raw_variants), '[]'::jsonb)
            ))
            FROM mapped_agg ma
        ), '[]'::jsonb),
        'by_smf', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'smf', bs.smf,
                'total_episodes', bs.total_episodes,
                'top_codes', coalesce(bs.top_codes, '[]'::jsonb)
            ))
            FROM by_smf bs
        ), '[]'::jsonb),
        'unmapped', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'raw_text', ua.raw_text,
                'room_name', ua.room_name,
                'dpjp', coalesce(ua.dpjp, '—'),
                'episodes', ua.episodes,
                'avg_los_days', ua.avg_los_days
            ))
            FROM unmapped_agg ua
        ), '[]'::jsonb)
    )
    INTO v_result
    FROM totals t;

    RETURN v_result;
END
$fn$;

-- ============================================================================
-- 2. RPC: Length of Stay (LOS) Full Analytics
-- ============================================================================
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_los(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog, public
AS $fn$
DECLARE
    ctx record;
    v_year INT := coalesce(NULLIF((p_payload->>'profile_year')::INT, 0), EXTRACT(YEAR FROM now())::INT);
    v_room_id BIGINT := NULLIF((p_payload->>'room_id')::BIGINT, 0);
    v_month INT := NULLIF((p_payload->>'month')::INT, 0);
    v_cohort TEXT := upper(coalesce(NULLIF(btrim(p_payload->>'cohort'), ''), 'ALL'));
    v_target_los NUMERIC := 5.0;
    v_result jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    WITH raw_ep AS (
        SELECT
            qr.id,
            qr.room_id,
            coalesce(mr.name, 'Unit ' || qr.room_id::text) AS room_name,
            EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT AS m,
            CASE
                WHEN coalesce(qr.core_data->>'los', '') ~ '^[0-9]+(\.[0-9]+)?$'
                    THEN (qr.core_data->>'los')::numeric
                WHEN qr.period_start IS NOT NULL AND qr.period_end IS NOT NULL AND qr.period_end >= qr.period_start
                    THEN (qr.period_end - qr.period_start)::numeric
                ELSE NULL
            END AS los_days,
            coalesce(qr.core_data->>'discharge_status', qr.subject_json->>'discharge_status', '') AS discharge_status,
            upper(btrim(coalesce(qr.core_data->>'icd10', qr.subject_json->>'icd10', ''))) AS icd10_code,
            btrim(coalesce(qr.core_data->>'diagnosis', qr.subject_json->>'diagnosis', 'Tidak tercatat')) AS diagnosis_name,
            btrim(coalesce(qr.core_data->>'dpjp', qr.subject_json->>'dpjp', '')) AS dpjp
        FROM aureka_quality.quality_records qr
        LEFT JOIN public.master_rooms mr ON mr.id = qr.room_id
        WHERE qr.archived_at IS NULL
          AND coalesce(qr.profile_year, EXTRACT(YEAR FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT) = v_year
          AND (v_room_id IS NULL OR qr.room_id = v_room_id)
          AND (v_month IS NULL OR EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT = v_month)
    ),
    ep AS (
        SELECT
            r.*,
            CASE
                WHEN r.dpjp ~* 'Sp\.PD' THEN 'SMF Penyakit Dalam'
                WHEN r.dpjp ~* 'Sp\.OT' THEN 'SMF Ortopedi & Traumatologi'
                WHEN r.dpjp ~* 'Sp\.B' THEN 'SMF Bedah'
                WHEN r.dpjp ~* 'Sp\.A\M' THEN 'SMF Ilmu Kesehatan Anak'
                WHEN r.dpjp ~* 'Sp\.OG' THEN 'SMF Obstetri & Ginekologi (Obgyn)'
                WHEN r.dpjp ~* 'Sp\.(N|S)\M' THEN 'SMF Saraf (Neurologi)'
                WHEN r.dpjp ~* 'Sp\.JP' THEN 'SMF Jantung & Pembuluh Darah (Kardiologi)'
                WHEN r.dpjp ~* 'Sp\.P\M' THEN 'SMF Paru (Pulmonologi)'
                WHEN r.dpjp ~* 'Sp\.An' THEN 'SMF Anestesi & Terapi Intensif (ICU/HCU)'
                ELSE 'Umum / Lintas SMF'
            END AS smf
        FROM raw_ep r
        WHERE r.los_days IS NOT NULL
          AND r.los_days >= 0
          AND (
              v_cohort <> 'SURVIVOR'
              OR public.normalize_discharge_status(r.discharge_status, r.los_days * 24) NOT LIKE 'MENINGGAL%'
          )
    ),
    kpi AS (
        SELECT
            count(*)::INT AS cnt,
            round(coalesce(avg(los_days), 0)::numeric, 2) AS mean_los,
            round(coalesce(percentile_cont(0.5) WITHIN GROUP (ORDER BY los_days), 0)::numeric, 2) AS median_los,
            round(coalesce(percentile_cont(0.25) WITHIN GROUP (ORDER BY los_days), 0)::numeric, 2) AS p25_los,
            round(coalesce(percentile_cont(0.75) WITHIN GROUP (ORDER BY los_days), 0)::numeric, 2) AS p75_los,
            round(coalesce(sum(los_days), 0)::numeric, 1) AS total_patient_days,
            round(coalesce(sum(GREATEST(los_days - v_target_los, 0)), 0)::numeric, 1) AS excess_bed_days,
            count(*) FILTER (WHERE los_days >= 8)::INT AS long_stay_8,
            count(*) FILTER (WHERE los_days >= 14)::INT AS long_stay_14
        FROM ep
    ),
    bands AS (
        SELECT
            b.label,
            b.ord,
            count(e.id)::INT AS cnt
        FROM (VALUES
            ('0 hari', 1),
            ('1–3 hari', 2),
            ('4–7 hari', 3),
            ('8–13 hari', 4),
            ('≥ 14 hari', 5)
        ) AS b(label, ord)
        LEFT JOIN ep e ON (
            (b.ord = 1 AND e.los_days = 0)
            OR (b.ord = 2 AND e.los_days > 0 AND e.los_days <= 3)
            OR (b.ord = 3 AND e.los_days > 3 AND e.los_days <= 7)
            OR (b.ord = 4 AND e.los_days > 7 AND e.los_days < 14)
            OR (b.ord = 5 AND e.los_days >= 14)
        )
        GROUP BY 1, 2
        ORDER BY 2
    ),
    monthly AS (
        SELECT
            gs.m AS month,
            count(e.id)::INT AS episodes,
            round(coalesce(avg(e.los_days), 0)::numeric, 2) AS alos
        FROM generate_series(1, 12) AS gs(m)
        LEFT JOIN ep e ON e.m = gs.m
        GROUP BY 1
        ORDER BY 1
    ),
    spc AS (
        SELECT
            round(coalesce(avg(alos) FILTER (WHERE episodes > 0), 0)::numeric, 2) AS mean_val,
            round(coalesce(stddev_pop(alos) FILTER (WHERE episodes > 0), 0)::numeric, 2) AS sd_val
        FROM monthly
    ),
    by_ward AS (
        SELECT
            room_name,
            count(*)::INT AS episodes,
            round(sum(los_days)::numeric, 1) AS patient_days,
            round(avg(los_days)::numeric, 2) AS alos,
            round(percentile_cont(0.5) WITHIN GROUP (ORDER BY los_days)::numeric, 2) AS median_los,
            round(sum(GREATEST(los_days - v_target_los, 0))::numeric, 1) AS excess_days,
            count(*) FILTER (WHERE los_days >= 8)::INT AS long_stay_8
        FROM ep
        GROUP BY 1
        ORDER BY patient_days DESC, episodes DESC
    ),
    by_icd_smf AS (
        SELECT
            coalesce(NULLIF(icd10_code, ''), '—') AS icd10_code,
            diagnosis_name,
            smf,
            count(*)::INT AS episodes,
            round(sum(los_days)::numeric, 1) AS patient_days,
            round(avg(los_days)::numeric, 2) AS alos,
            round(sum(GREATEST(los_days - v_target_los, 0))::numeric, 1) AS excess_days
        FROM ep
        GROUP BY 1, 2, 3
        ORDER BY episodes DESC, patient_days DESC
        LIMIT 100
    )
    SELECT jsonb_build_object(
        'status', 200,
        'engine', 'deterministic_los_v2',
        'cohort', v_cohort,
        'count', k.cnt,
        'mean', k.mean_los,
        'median', k.median_los,
        'p25', k.p25_los,
        'p75', k.p75_los,
        'total_patient_days', k.total_patient_days,
        'excess_bed_days', k.excess_bed_days,
        'long_stay_8', k.long_stay_8,
        'long_stay_14', k.long_stay_14,
        'bands', coalesce((SELECT jsonb_agg(jsonb_build_object('label', label, 'count', cnt) ORDER BY ord) FROM bands), '[]'::jsonb),
        'spc', jsonb_build_object(
            'mean', s.mean_val,
            'sd', s.sd_val,
            'ucl', round((s.mean_val + 3 * s.sd_val)::numeric, 2),
            'lcl', round(GREATEST(0, s.mean_val - 3 * s.sd_val)::numeric, 2)
        ),
        'monthly_trend', coalesce((SELECT jsonb_agg(jsonb_build_object('month', month, 'episodes', episodes, 'alos', alos) ORDER BY month) FROM monthly), '[]'::jsonb),
        'by_ward', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'room_name', room_name, 'episodes', episodes, 'patient_days', patient_days,
            'alos', alos, 'median_los', median_los, 'excess_days', excess_days, 'long_stay_8', long_stay_8
        )) FROM by_ward), '[]'::jsonb),
        'by_icd_smf', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'icd10_code', icd10_code, 'diagnosis_name', diagnosis_name, 'smf', smf,
            'episodes', episodes, 'patient_days', patient_days, 'alos', alos, 'excess_days', excess_days
        )) FROM by_icd_smf), '[]'::jsonb)
    )
    INTO v_result
    FROM kpi k CROSS JOIN spc s;

    RETURN v_result;
END
$fn$;

-- ============================================================================
-- 3. RPC: Readmisi 30 Hari Full Analytics
-- ============================================================================
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_readmisi(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog, public
AS $fn$
DECLARE
    ctx record;
    v_year INT := coalesce(NULLIF((p_payload->>'profile_year')::INT, 0), EXTRACT(YEAR FROM now())::INT);
    v_room_id BIGINT := NULLIF((p_payload->>'room_id')::BIGINT, 0);
    v_month INT := NULLIF((p_payload->>'month')::INT, 0);
    v_mode TEXT := upper(coalesce(NULLIF(btrim(p_payload->>'mode'), ''), 'UNPLANNED'));
    v_result jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    WITH ep AS (
        SELECT
            qr.id,
            coalesce(NULLIF(btrim(qr.subject_key), ''), qr.id::text) AS rm_norm,
            coalesce(mr.name, 'Unit ' || qr.room_id::text) AS room_name,
            coalesce(qr.period_start, qr.record_date, qr.created_at::date) AS adm_date,
            coalesce(qr.period_end, qr.record_date, qr.created_at::date) AS dis_date,
            upper(btrim(coalesce(qr.core_data->>'icd10', qr.subject_json->>'icd10', ''))) AS icd10,
            btrim(coalesce(qr.core_data->>'diagnosis', qr.subject_json->>'diagnosis', 'Tidak tercatat')) AS diag,
            CASE
                WHEN coalesce(qr.core_data->>'los', '') ~ '^[0-9]+(\.[0-9]+)?$'
                    THEN (qr.core_data->>'los')::numeric
                ELSE 1
            END AS los_days,
            (
                lower(coalesce(qr.core_data->>'diagnosis', qr.subject_json->>'diagnosis', '')) ~ '(hemodialisis|\mhd\M|kemoterapi|kontrol terencana|cabut pen|aff implant)'
                OR upper(coalesce(qr.core_data->>'icd10', qr.subject_json->>'icd10', '')) IN ('Z49.1', 'Z51.1', 'Z47.0')
            ) AS is_planned
        FROM aureka_quality.quality_records qr
        LEFT JOIN public.master_rooms mr ON mr.id = qr.room_id
        WHERE qr.archived_at IS NULL
          AND coalesce(qr.profile_year, EXTRACT(YEAR FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT) = v_year
          AND (v_room_id IS NULL OR qr.room_id = v_room_id)
          AND (v_month IS NULL OR EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT = v_month)
    ),
    ordered AS (
        SELECT
            e.*,
            lag(e.dis_date) OVER (PARTITION BY e.rm_norm ORDER BY e.adm_date, e.id) AS prev_dis_date,
            lag(e.room_name) OVER (PARTITION BY e.rm_norm ORDER BY e.adm_date, e.id) AS prev_room,
            lag(e.diag) OVER (PARTITION BY e.rm_norm ORDER BY e.adm_date, e.id) AS prev_diag,
            lag(e.icd10) OVER (PARTITION BY e.rm_norm ORDER BY e.adm_date, e.id) AS prev_icd10
        FROM ep e
    ),
    pairs AS (
        SELECT
            o.*,
            (o.adm_date - o.prev_dis_date)::INT AS gap_days
        FROM ordered o
        WHERE o.prev_dis_date IS NOT NULL
          AND (o.adm_date - o.prev_dis_date) BETWEEN 0 AND 30
          AND (v_mode = 'ALL' OR NOT o.is_planned)
    ),
    mpp AS (
        SELECT
            rm_norm,
            count(*)::INT AS episode_count,
            mode() WITHIN GROUP (ORDER BY room_name) AS dominant_unit,
            mode() WITHIN GROUP (ORDER BY diag) AS main_diag,
            round(sum(los_days)::numeric, 1) AS total_los
        FROM ep
        GROUP BY rm_norm
        HAVING count(*) >= 3
        ORDER BY episode_count DESC, total_los DESC
        LIMIT 100
    ),
    causes AS (
        SELECT
            diag AS diagnosis,
            coalesce(NULLIF(icd10, ''), '—') AS icd10,
            count(*)::INT AS cases,
            round(percentile_cont(0.5) WITHIN GROUP (ORDER BY gap_days)::numeric, 1) AS median_gap,
            CASE
                WHEN percentile_cont(0.5) WITHIN GROUP (ORDER BY gap_days) <= 3 THEN '1–3 hr (Klinis / Pemulangan Dini)'
                WHEN percentile_cont(0.5) WITHIN GROUP (ORDER BY gap_days) <= 7 THEN '4–7 hr (Transisi & Obat)'
                WHEN percentile_cont(0.5) WITHIN GROUP (ORDER BY gap_days) <= 14 THEN '8–14 hr (Kontrol Rawat Jalan)'
                ELSE '15–30 hr (Komorbid / Kronis)'
            END AS staar_class
        FROM pairs
        WHERE gap_days >= 1
        GROUP BY 1, 2
        ORDER BY cases DESC
        LIMIT 20
    )
    SELECT jsonb_build_object(
        'status', 200,
        'engine', 'deterministic_readmisi_v2',
        'mode', v_mode,
        'eligible_episodes', (SELECT count(*)::INT FROM ep),
        'repeat_30d', (SELECT count(*) FILTER (WHERE gap_days BETWEEN 1 AND 30)::INT FROM pairs),
        'rate_pct', CASE
            WHEN (SELECT count(*) FROM ep) > 0
            THEN round(((SELECT count(*) FILTER (WHERE gap_days BETWEEN 1 AND 30)::numeric FROM pairs) / (SELECT count(*)::numeric FROM ep)) * 100.0, 2)
            ELSE 0.0
        END,
        'same_day_or_overlap', (SELECT count(*) FILTER (WHERE gap_days = 0)::INT FROM pairs),
        'early_7d', (SELECT count(*) FILTER (WHERE gap_days BETWEEN 1 AND 7)::INT FROM pairs),
        'same_icd10_count', (SELECT count(*) FILTER (WHERE gap_days BETWEEN 1 AND 30 AND (
            (icd10 <> '' AND icd10 = prev_icd10) OR lower(diag) = lower(prev_diag)
        ))::INT FROM pairs),
        'frequent_flyers_count', (SELECT count(*)::INT FROM mpp),
        'staar_zones', jsonb_build_array(
            jsonb_build_object('label', '1–3 hr', 'count', (SELECT count(*) FILTER (WHERE gap_days BETWEEN 1 AND 3)::INT FROM pairs)),
            jsonb_build_object('label', '4–7 hr', 'count', (SELECT count(*) FILTER (WHERE gap_days BETWEEN 4 AND 7)::INT FROM pairs)),
            jsonb_build_object('label', '8–14 hr', 'count', (SELECT count(*) FILTER (WHERE gap_days BETWEEN 8 AND 14)::INT FROM pairs)),
            jsonb_build_object('label', '15–30 hr', 'count', (SELECT count(*) FILTER (WHERE gap_days BETWEEN 15 AND 30)::INT FROM pairs))
        ),
        'top_causes', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'diagnosis', diagnosis, 'icd10', icd10, 'cases', cases, 'median_gap', median_gap, 'staar_class', staar_class
        )) FROM causes), '[]'::jsonb),
        'audit_log', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'rm_masked', 'RM-****' || right(rm_norm, 4),
                'unit_flow', prev_room || ' → ' || room_name,
                'gap_days', gap_days,
                'diag_flow', prev_diag || ' → ' || diag,
                'staar', CASE
                    WHEN gap_days <= 3 THEN '1–3 hr'
                    WHEN gap_days <= 7 THEN '4–7 hr'
                    WHEN gap_days <= 14 THEN '8–14 hr'
                    ELSE '15–30 hr'
                END,
                'planned', is_planned
            ) ORDER BY gap_days ASC)
            FROM (SELECT * FROM pairs WHERE gap_days >= 1 ORDER BY gap_days ASC LIMIT 100) p
        ), '[]'::jsonb),
        'mpp_list', coalesce((
            SELECT jsonb_agg(jsonb_build_object(
                'rm_masked', 'RM-****' || right(rm_norm, 4),
                'episodes', episode_count,
                'dominant_unit', dominant_unit,
                'main_diag', main_diag,
                'total_los', total_los
            ))
            FROM mpp
        ), '[]'::jsonb)
    )
    INTO v_result;

    RETURN v_result;
END
$fn$;

-- ============================================================================
-- 4. RPC: Discharge & Luaran Klinis Full Analytics
-- ============================================================================
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_discharge(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog, public
AS $fn$
DECLARE
    ctx record;
    v_year INT := coalesce(NULLIF((p_payload->>'profile_year')::INT, 0), EXTRACT(YEAR FROM now())::INT);
    v_room_id BIGINT := NULLIF((p_payload->>'room_id')::BIGINT, 0);
    v_month INT := NULLIF((p_payload->>'month')::INT, 0);
    v_segment TEXT := upper(coalesce(NULLIF(btrim(p_payload->>'segment'), ''), 'ALL'));
    v_result jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    WITH ep AS (
        SELECT
            qr.id,
            coalesce(mr.name, 'Unit ' || qr.room_id::text) AS room_name,
            (lower(coalesce(mr.name, '')) ~ '(icu|hcu|nicu|picu|iccu|intensif)') AS is_intensive,
            coalesce(qr.period_end, qr.record_date, qr.created_at::date) AS dis_date,
            EXTRACT(MONTH FROM coalesce(qr.period_end, qr.record_date, qr.created_at::date))::INT AS m,
            EXTRACT(ISODOW FROM coalesce(qr.period_end, qr.record_date, qr.created_at::date))::INT AS dow,
            public.normalize_discharge_status(
                coalesce(qr.core_data->>'discharge_status', qr.subject_json->>'discharge_status', ''),
                CASE
                    WHEN coalesce(qr.core_data->>'los', '') ~ '^[0-9]+(\.[0-9]+)?$'
                        THEN (qr.core_data->>'los')::numeric * 24
                    ELSE NULL
                END
            ) AS norm_status,
            CASE
                WHEN coalesce(qr.core_data->>'discharge_time', qr.subject_json->>'discharge_time', '') ~ '^[0-2]?[0-9]:[0-5][0-9]'
                    THEN split_part(coalesce(qr.core_data->>'discharge_time', qr.subject_json->>'discharge_time'), ':', 1)::INT
                ELSE NULL
            END AS dis_hour
        FROM aureka_quality.quality_records qr
        LEFT JOIN public.master_rooms mr ON mr.id = qr.room_id
        WHERE qr.archived_at IS NULL
          AND coalesce(qr.profile_year, EXTRACT(YEAR FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT) = v_year
          AND (v_room_id IS NULL OR qr.room_id = v_room_id)
          AND (v_month IS NULL OR EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT = v_month)
    ),
    scoped AS (
        SELECT *
        FROM ep
        WHERE v_segment = 'ALL'
           OR (v_segment = 'INTENSIF' AND is_intensive)
           OR (v_segment = 'REGULER' AND NOT is_intensive)
    ),
    totals AS (
        SELECT
            count(*)::INT AS total,
            count(*) FILTER (WHERE norm_status = 'PULANG_APD')::INT AS apd,
            count(*) FILTER (WHERE norm_status = 'PULANG_APS')::INT AS aps,
            count(*) FILTER (WHERE norm_status = 'RUJUK_FASKES')::INT AS rujuk,
            count(*) FILTER (WHERE norm_status = 'PINDAH_RUANGAN')::INT AS pindah,
            count(*) FILTER (WHERE norm_status = 'MENINGGAL_LT_48H')::INT AS m_lt48,
            count(*) FILTER (WHERE norm_status = 'MENINGGAL_GE_48H')::INT AS m_ge48,
            count(*) FILTER (WHERE norm_status LIKE 'MENINGGAL%')::INT AS m_all,
            count(*) FILTER (WHERE dis_hour IS NOT NULL)::INT AS time_obs,
            count(*) FILTER (WHERE dis_hour IS NOT NULL AND dis_hour < 12)::INT AS before_noon,
            count(*) FILTER (WHERE dow BETWEEN 1 AND 5)::NUMERIC AS wkday_cnt,
            count(*) FILTER (WHERE dow IN (6, 7))::NUMERIC AS wkend_cnt
        FROM scoped
    ),
    by_unit AS (
        SELECT
            room_name,
            count(*)::INT AS total,
            count(*) FILTER (WHERE norm_status = 'PULANG_APD')::INT AS apd,
            count(*) FILTER (WHERE norm_status = 'PULANG_APS')::INT AS aps,
            round(coalesce(count(*) FILTER (WHERE norm_status = 'PULANG_APS')::numeric / NULLIF(count(*), 0) * 100.0, 0), 2) AS aps_pct,
            count(*) FILTER (WHERE norm_status = 'RUJUK_FASKES')::INT AS rujuk,
            count(*) FILTER (WHERE norm_status = 'PINDAH_RUANGAN')::INT AS pindah,
            count(*) FILTER (WHERE norm_status = 'MENINGGAL_LT_48H')::INT AS m_lt48,
            count(*) FILTER (WHERE norm_status = 'MENINGGAL_GE_48H')::INT AS m_ge48,
            round(coalesce(count(*) FILTER (WHERE norm_status = 'MENINGGAL_GE_48H')::numeric / NULLIF(count(*), 0) * 1000.0, 1), 1) AS ndr,
            round(coalesce(count(*) FILTER (WHERE norm_status LIKE 'MENINGGAL%')::numeric / NULLIF(count(*), 0) * 1000.0, 1), 1) AS gdr
        FROM scoped
        GROUP BY 1
        ORDER BY total DESC
    ),
    by_weekday AS (
        SELECT
            d.dow,
            d.label,
            count(s.id)::INT AS cnt
        FROM (VALUES (1,'Sen'),(2,'Sel'),(3,'Rab'),(4,'Kam'),(5,'Jum'),(6,'Sab'),(7,'Min')) AS d(dow, label)
        LEFT JOIN scoped s ON s.dow = d.dow
        GROUP BY 1, 2
        ORDER BY 1
    ),
    ndr_trend AS (
        SELECT
            gs.m AS month,
            count(s.id)::INT AS total,
            round(coalesce(count(s.id) FILTER (WHERE s.norm_status = 'MENINGGAL_GE_48H')::numeric / NULLIF(count(s.id), 0) * 1000.0, 0), 1) AS ndr
        FROM generate_series(1, 12) AS gs(m)
        LEFT JOIN scoped s ON s.m = gs.m
        GROUP BY 1
        ORDER BY 1
    )
    SELECT jsonb_build_object(
        'status', 200,
        'engine', 'deterministic_discharge_v2',
        'segment', v_segment,
        'total', t.total,
        'apd', t.apd,
        'aps', t.aps,
        'aps_pct', CASE WHEN t.total > 0 THEN round((t.aps::numeric / t.total::numeric) * 100.0, 2) ELSE 0.0 END,
        'rujuk', t.rujuk,
        'pindah', t.pindah,
        'm_lt48', t.m_lt48,
        'm_ge48', t.m_ge48,
        'ndr', CASE WHEN t.total > 0 THEN round((t.m_ge48::numeric / t.total::numeric) * 1000.0, 1) ELSE 0.0 END,
        'gdr', CASE WHEN t.total > 0 THEN round((t.m_all::numeric / t.total::numeric) * 1000.0, 1) ELSE 0.0 END,
        'time_observations', t.time_obs,
        'before_noon_pct', CASE WHEN t.time_obs > 0 THEN round((t.before_noon::numeric / t.time_obs::numeric) * 100.0, 1) ELSE NULL END,
        'weekend_discharge_gap_pct', CASE
            WHEN (t.wkday_cnt / 5.0) > 0
            THEN round((((t.wkend_cnt / 2.0) - (t.wkday_cnt / 5.0)) / (t.wkday_cnt / 5.0)) * 100.0, 1)
            ELSE 0.0
        END,
        'by_unit', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'room_name', room_name, 'total', total, 'apd', apd, 'aps', aps, 'aps_pct', aps_pct,
            'rujuk', rujuk, 'pindah', pindah, 'm_lt48', m_lt48, 'm_ge48', m_ge48, 'ndr', ndr, 'gdr', gdr
        )) FROM by_unit), '[]'::jsonb),
        'by_weekday', coalesce((SELECT jsonb_agg(jsonb_build_object('label', label, 'count', cnt) ORDER BY dow) FROM by_weekday), '[]'::jsonb),
        'monthly_ndr_trend', coalesce((SELECT jsonb_agg(jsonb_build_object('month', month, 'total', total, 'ndr', ndr) ORDER BY month) FROM ndr_trend), '[]'::jsonb)
    )
    INTO v_result
    FROM totals t;

    RETURN v_result;
END
$fn$;

-- ============================================================================
-- 5. RPC: Visite Dokter (OPPE) Full Analytics
-- ============================================================================
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_visite_oppe(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog, public
AS $fn$
DECLARE
    ctx record;
    v_year INT := coalesce(NULLIF((p_payload->>'profile_year')::INT, 0), EXTRACT(YEAR FROM now())::INT);
    v_room_id BIGINT := NULLIF((p_payload->>'room_id')::BIGINT, 0);
    v_month INT := NULLIF((p_payload->>'month')::INT, 0);
    v_result jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    WITH raw_v AS (
        SELECT
            qr.id,
            coalesce(mr.name, 'Unit ' || qr.room_id::text) AS room_name,
            coalesce(NULLIF(btrim(coalesce(qr.core_data->>'dpjp', qr.subject_json->>'dpjp', '')), ''), 'DPJP Belum Tercatat') AS dpjp,
            coalesce(qr.record_date, qr.period_start, qr.created_at::date) AS rec_date,
            EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT AS m,
            coalesce(qr.core_data->>'visite_time', qr.subject_json->>'visite_time', qr.core_data->>'jam_visite', '') AS visite_time,
            lower(coalesce(qr.core_data->>'visite_status', qr.subject_json->>'visite_status', '')) AS visite_status
        FROM aureka_quality.quality_records qr
        LEFT JOIN public.master_rooms mr ON mr.id = qr.room_id
        WHERE qr.archived_at IS NULL
          AND coalesce(qr.profile_year, EXTRACT(YEAR FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT) = v_year
          AND (v_room_id IS NULL OR qr.room_id = v_room_id)
          AND (v_month IS NULL OR EXTRACT(MONTH FROM coalesce(qr.record_date, qr.period_start, qr.created_at::date))::INT = v_month)
          AND lower(coalesce(mr.name, '')) !~ '(igd|poli|rawat jalan|farmasi|lab|radiologi|gizi|cssd|laundry|ipsrs|rekam medis|umum|keuangan|sdm|mutu)'
    ),
    parsed AS (
        SELECT
            r.*,
            CASE
                WHEN r.dpjp ~* 'Sp\.PD' THEN 'SMF Penyakit Dalam'
                WHEN r.dpjp ~* 'Sp\.OT' THEN 'SMF Ortopedi & Traumatologi'
                WHEN r.dpjp ~* 'Sp\.B' THEN 'SMF Bedah'
                WHEN r.dpjp ~* 'Sp\.A\M' THEN 'SMF Ilmu Kesehatan Anak'
                WHEN r.dpjp ~* 'Sp\.OG' THEN 'SMF Obstetri & Ginekologi (Obgyn)'
                WHEN r.dpjp ~* 'Sp\.(N|S)\M' THEN 'SMF Saraf (Neurologi)'
                WHEN r.dpjp ~* 'Sp\.JP' THEN 'SMF Jantung & Pembuluh Darah (Kardiologi)'
                WHEN r.dpjp ~* 'Sp\.P\M' THEN 'SMF Paru (Pulmonologi)'
                WHEN r.dpjp ~* 'Sp\.An' THEN 'SMF Anestesi & Terapi Intensif (ICU/HCU)'
                ELSE 'Umum / Lintas SMF'
            END AS smf,
            public.is_workday(r.rec_date) AS is_wkday,
            CASE
                WHEN r.visite_time ~ '^[0-2]?[0-9]:[0-5][0-9]'
                    THEN split_part(r.visite_time, ':', 1)::INT * 60 + split_part(r.visite_time, ':', 2)::INT
                ELSE NULL
            END AS visite_mins,
            CASE
                WHEN r.visite_time ~ '^[0-2]?[0-9]:[0-5][0-9]'
                    THEN split_part(r.visite_time, ':', 1)::INT
                ELSE NULL
            END AS visite_hour,
            (r.visite_status ~ '(tidak visite|belum visite|no visit)') AS is_no_visit
        FROM raw_v r
    ),
    scored AS (
        SELECT
            p.*,
            (
                (p.visite_mins IS NOT NULL AND p.visite_mins BETWEEN 360 AND 840)
                OR p.visite_status ~ '(06\.00|06:00|tepat waktu|patuh)'
            ) AS is_compliant
        FROM parsed p
    ),
    kpi AS (
        SELECT
            count(*)::INT AS total_obs,
            count(*) FILTER (WHERE visite_mins IS NOT NULL)::INT AS time_obs,
            count(*) FILTER (WHERE is_wkday AND (visite_mins IS NOT NULL OR visite_status <> ''))::INT AS wkday_obs,
            count(*) FILTER (WHERE is_wkday AND is_compliant)::INT AS wkday_compliant,
            count(DISTINCT dpjp) FILTER (WHERE NOT is_wkday AND (visite_mins IS NOT NULL OR is_compliant))::INT AS holiday_dpjp_count,
            count(*) FILTER (WHERE is_no_visit)::INT AS never_visited_count,
            percentile_cont(0.5) WITHIN GROUP (ORDER BY visite_mins) FILTER (WHERE visite_mins IS NOT NULL) AS median_mins
        FROM scored
    ),
    by_hour AS (
        SELECT
            gs.h AS hour,
            count(s.id)::INT AS cnt
        FROM generate_series(6, 22) AS gs(h)
        LEFT JOIN scored s ON s.visite_hour = gs.h
        GROUP BY 1
        ORDER BY 1
    ),
    monthly AS (
        SELECT
            gs.m AS month,
            count(s.id) FILTER (WHERE s.is_wkday AND (s.visite_mins IS NOT NULL OR s.visite_status <> ''))::INT AS obs,
            CASE
                WHEN count(s.id) FILTER (WHERE s.is_wkday AND (s.visite_mins IS NOT NULL OR s.visite_status <> '')) > 0
                THEN round(
                    count(s.id) FILTER (WHERE s.is_wkday AND s.is_compliant)::numeric
                    / count(s.id) FILTER (WHERE s.is_wkday AND (s.visite_mins IS NOT NULL OR s.visite_status <> ''))::numeric * 100.0,
                    1
                )
                ELSE 0.0
            END AS compliance_pct
        FROM generate_series(1, 12) AS gs(m)
        LEFT JOIN scored s ON s.m = gs.m
        GROUP BY 1
        ORDER BY 1
    ),
    by_dpjp AS (
        SELECT
            dpjp,
            smf,
            count(*)::INT AS total_episodes,
            count(*) FILTER (WHERE is_wkday AND is_compliant)::INT AS compliant_count,
            CASE
                WHEN count(*) FILTER (WHERE is_wkday AND (visite_mins IS NOT NULL OR visite_status <> '')) > 0
                THEN round(
                    count(*) FILTER (WHERE is_wkday AND is_compliant)::numeric
                    / count(*) FILTER (WHERE is_wkday AND (visite_mins IS NOT NULL OR visite_status <> ''))::numeric * 100.0,
                    1
                )
                ELSE NULL
            END AS compliance_pct,
            percentile_cont(0.5) WITHIN GROUP (ORDER BY visite_mins) FILTER (WHERE visite_mins IS NOT NULL) AS med_mins
        FROM scored
        GROUP BY 1, 2
        ORDER BY total_episodes DESC
        LIMIT 100
    ),
    by_smf AS (
        SELECT
            smf,
            count(DISTINCT dpjp)::INT AS dpjp_count,
            count(*)::INT AS total_episodes,
            CASE
                WHEN count(*) FILTER (WHERE is_wkday AND (visite_mins IS NOT NULL OR visite_status <> '')) > 0
                THEN round(
                    count(*) FILTER (WHERE is_wkday AND is_compliant)::numeric
                    / count(*) FILTER (WHERE is_wkday AND (visite_mins IS NOT NULL OR visite_status <> ''))::numeric * 100.0,
                    1
                )
                ELSE NULL
            END AS compliance_pct
        FROM scored
        GROUP BY 1
        ORDER BY total_episodes DESC
    ),
    by_ward AS (
        SELECT
            room_name,
            count(*)::INT AS total_episodes,
            CASE
                WHEN count(*) FILTER (WHERE is_wkday AND (visite_mins IS NOT NULL OR visite_status <> '')) > 0
                THEN round(
                    count(*) FILTER (WHERE is_wkday AND is_compliant)::numeric
                    / count(*) FILTER (WHERE is_wkday AND (visite_mins IS NOT NULL OR visite_status <> ''))::numeric * 100.0,
                    1
                )
                ELSE NULL
            END AS compliance_pct
        FROM scored
        GROUP BY 1
        ORDER BY total_episodes DESC
    )
    SELECT jsonb_build_object(
        'status', 200,
        'engine', 'deterministic_visite_oppe_v2',
        'has_time_data', (k.time_obs > 0 OR k.wkday_obs > 0),
        'total_observations', k.total_obs,
        'inm_compliance_pct', CASE WHEN k.wkday_obs > 0 THEN round((k.wkday_compliant::numeric / k.wkday_obs::numeric) * 100.0, 1) ELSE NULL END,
        'median_visite_time', CASE
            WHEN k.median_mins IS NOT NULL
            THEN lpad((k.median_mins::INT / 60)::text, 2, '0') || ':' || lpad((k.median_mins::INT % 60)::text, 2, '0')
            ELSE NULL
        END,
        'holiday_dpjp_count', k.holiday_dpjp_count,
        'never_visited_count', k.never_visited_count,
        'by_hour', coalesce((SELECT jsonb_agg(jsonb_build_object('hour', hour, 'count', cnt) ORDER BY hour) FROM by_hour), '[]'::jsonb),
        'monthly_trend', coalesce((SELECT jsonb_agg(jsonb_build_object('month', month, 'obs', obs, 'compliance_pct', compliance_pct) ORDER BY month) FROM monthly), '[]'::jsonb),
        'by_dpjp', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'dpjp', dpjp, 'smf', smf, 'total_episodes', total_episodes,
            'compliant_count', compliant_count, 'compliance_pct', compliance_pct,
            'median_time', CASE WHEN med_mins IS NOT NULL THEN lpad((med_mins::INT / 60)::text, 2, '0') || ':' || lpad((med_mins::INT % 60)::text, 2, '0') ELSE NULL END
        )) FROM by_dpjp), '[]'::jsonb),
        'by_smf', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'smf', smf, 'dpjp_count', dpjp_count, 'total_episodes', total_episodes, 'compliance_pct', compliance_pct
        )) FROM by_smf), '[]'::jsonb),
        'by_ward', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'room_name', room_name, 'total_episodes', total_episodes, 'compliance_pct', compliance_pct
        )) FROM by_ward), '[]'::jsonb)
    )
    INTO v_result
    FROM kpi k;

    RETURN v_result;
END
$fn$;

-- ============================================================================
-- 6. RPC: Upsert E-Klaim Episodes (18 Cost Components + Special CMG + SMF)
-- ============================================================================
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_upsert_eklaim_episodes(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog, public
AS $fn$
DECLARE
    ctx record;
    v_item jsonb;
    v_count INT := 0;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    FOR v_item IN SELECT * FROM jsonb_array_elements(coalesce(p_payload->'episodes', '[]'::jsonb)) LOOP
        INSERT INTO public.eklaim_real_cost_episodes (
            episode_key, mrn_hash, discharge_date, discharge_year, discharge_month,
            kelas_rawat, los, icu_indikator, inacbg_code, inacbg_desc, severity_level,
            primary_icd10, dpjp_nama_baku, smf,
            tarif_inacbg, tarif_sp, tarif_sr, tarif_si, tarif_sd, tarif_subacute, tarif_chronic,
            total_tarif, tarif_rs,
            prosedur_non_bedah, prosedur_bedah, konsultasi, tenaga_ahli, keperawatan,
            penunjang, radiologi, laboratorium, pelayanan_darah, rehabilitasi,
            kamar_akomodasi, rawat_intensif, obat, alkes, bmhp, sewa_alat, obat_kronis, obat_kemo,
            updated_at
        ) VALUES (
            v_item->>'episode_key',
            v_item->>'mrn_hash',
            coalesce(NULLIF(v_item->>'discharge_date', '')::date, current_date),
            EXTRACT(YEAR FROM coalesce(NULLIF(v_item->>'discharge_date', '')::date, current_date))::INT,
            EXTRACT(MONTH FROM coalesce(NULLIF(v_item->>'discharge_date', '')::date, current_date))::INT,
            coalesce((v_item->>'kelas_rawat')::INT, 3),
            coalesce((v_item->>'los')::INT, 1),
            coalesce((v_item->>'icu_indikator')::INT, 0),
            coalesce(v_item->>'inacbg_code', ''),
            coalesce(v_item->>'inacbg_desc', ''),
            coalesce(NULLIF(v_item->>'severity_level', ''), 'I'),
            coalesce(v_item->>'primary_icd10', ''),
            coalesce(v_item->>'dpjp_nama_baku', ''),
            coalesce(NULLIF(v_item->>'smf', ''), 'Umum / Lintas SMF'),
            coalesce((v_item->>'tarif_inacbg')::BIGINT, coalesce((v_item->>'total_tarif')::BIGINT, 0)),
            coalesce((v_item->>'tarif_sp')::BIGINT, 0),
            coalesce((v_item->>'tarif_sr')::BIGINT, 0),
            coalesce((v_item->>'tarif_si')::BIGINT, 0),
            coalesce((v_item->>'tarif_sd')::BIGINT, 0),
            coalesce((v_item->>'tarif_subacute')::BIGINT, 0),
            coalesce((v_item->>'tarif_chronic')::BIGINT, 0),
            coalesce((v_item->>'total_tarif')::BIGINT, 0),
            coalesce((v_item->>'tarif_rs')::BIGINT, 0),
            coalesce((v_item->>'prosedur_non_bedah')::BIGINT, 0),
            coalesce((v_item->>'prosedur_bedah')::BIGINT, 0),
            coalesce((v_item->>'konsultasi')::BIGINT, 0),
            coalesce((v_item->>'tenaga_ahli')::BIGINT, 0),
            coalesce((v_item->>'keperawatan')::BIGINT, 0),
            coalesce((v_item->>'penunjang')::BIGINT, 0),
            coalesce((v_item->>'radiologi')::BIGINT, 0),
            coalesce((v_item->>'laboratorium')::BIGINT, 0),
            coalesce((v_item->>'pelayanan_darah')::BIGINT, 0),
            coalesce((v_item->>'rehabilitasi')::BIGINT, 0),
            coalesce((v_item->>'kamar_akomodasi')::BIGINT, 0),
            coalesce((v_item->>'rawat_intensif')::BIGINT, 0),
            coalesce((v_item->>'obat')::BIGINT, 0),
            coalesce((v_item->>'alkes')::BIGINT, 0),
            coalesce((v_item->>'bmhp')::BIGINT, 0),
            coalesce((v_item->>'sewa_alat')::BIGINT, 0),
            coalesce((v_item->>'obat_kronis')::BIGINT, 0),
            coalesce((v_item->>'obat_kemo')::BIGINT, 0),
            now()
        )
        ON CONFLICT (episode_key) DO UPDATE SET
            smf = EXCLUDED.smf,
            tarif_inacbg = EXCLUDED.tarif_inacbg,
            tarif_sp = EXCLUDED.tarif_sp,
            tarif_sr = EXCLUDED.tarif_sr,
            tarif_si = EXCLUDED.tarif_si,
            tarif_sd = EXCLUDED.tarif_sd,
            tarif_subacute = EXCLUDED.tarif_subacute,
            tarif_chronic = EXCLUDED.tarif_chronic,
            total_tarif = EXCLUDED.total_tarif,
            tarif_rs = EXCLUDED.tarif_rs,
            prosedur_non_bedah = EXCLUDED.prosedur_non_bedah,
            prosedur_bedah = EXCLUDED.prosedur_bedah,
            konsultasi = EXCLUDED.konsultasi,
            tenaga_ahli = EXCLUDED.tenaga_ahli,
            keperawatan = EXCLUDED.keperawatan,
            penunjang = EXCLUDED.penunjang,
            radiologi = EXCLUDED.radiologi,
            laboratorium = EXCLUDED.laboratorium,
            pelayanan_darah = EXCLUDED.pelayanan_darah,
            rehabilitasi = EXCLUDED.rehabilitasi,
            kamar_akomodasi = EXCLUDED.kamar_akomodasi,
            rawat_intensif = EXCLUDED.rawat_intensif,
            obat = EXCLUDED.obat,
            alkes = EXCLUDED.alkes,
            bmhp = EXCLUDED.bmhp,
            sewa_alat = EXCLUDED.sewa_alat,
            obat_kronis = EXCLUDED.obat_kronis,
            obat_kemo = EXCLUDED.obat_kemo,
            updated_at = now();
        v_count := v_count + 1;
    END LOOP;

    RETURN jsonb_build_object('status', 200, 'upserted', v_count);
END
$fn$;

-- ============================================================================
-- 7. RPC: Biaya Riil & Casemix INA-CBG Full Analytics
-- ============================================================================
CREATE OR REPLACE FUNCTION aureka_worksheets.rpc_pola_perawatan_biaya_riil(
    p_hash text,
    p_payload jsonb DEFAULT '{}'::jsonb
) RETURNS jsonb
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog, public
AS $fn$
DECLARE
    ctx record;
    v_year INT := coalesce(NULLIF((p_payload->>'profile_year')::INT, 0), EXTRACT(YEAR FROM now())::INT);
    v_month INT := NULLIF((p_payload->>'month')::INT, 0);
    v_kelas TEXT := upper(coalesce(NULLIF(btrim(p_payload->>'kelas'), ''), 'ALL'));
    v_result jsonb;
BEGIN
    SELECT * INTO ctx FROM aureka_worksheets._actor_context(p_hash);
    IF ctx.actor_id IS NULL THEN RETURN '{"status":401,"error":"unauthorized"}'::jsonb; END IF;

    WITH ek AS (
        SELECT *
        FROM public.eklaim_real_cost_episodes e
        WHERE e.discharge_year = v_year
          AND (v_month IS NULL OR e.discharge_month = v_month)
          AND (v_kelas = 'ALL' OR e.kelas_rawat::text = v_kelas)
    ),
    kpi AS (
        SELECT
            count(*)::INT AS matched_episodes,
            coalesce(sum(tarif_rs), 0)::BIGINT AS total_tarif_rs,
            coalesce(sum(total_tarif), 0)::BIGINT AS total_tariff_inacbg,
            coalesce(sum(total_tarif - tarif_rs), 0)::BIGINT AS total_selisih,
            count(*) FILTER (WHERE severity_level = 'I')::INT AS severity_i,
            count(*) FILTER (WHERE severity_level = 'II')::INT AS severity_ii,
            count(*) FILTER (WHERE severity_level = 'III')::INT AS severity_iii,
            coalesce(sum(GREATEST(tarif_rs - total_tarif, 0)), 0)::BIGINT AS efficiency_potential,
            count(*) FILTER (WHERE severity_level = 'I' AND (icu_indikator > 0 OR tarif_rs > total_tarif * 1.5))::INT AS sev1_high_cost,
            count(*) FILTER (WHERE (tarif_sp + tarif_sr + tarif_si + tarif_sd + tarif_subacute + tarif_chronic) = 0 AND tarif_rs > total_tarif)::INT AS special_cmg_candidate,
            count(*) FILTER (WHERE tarif_rs > total_tarif AND los > 5)::INT AS deficit_over_los
        FROM ek
    ),
    by_inacbg AS (
        SELECT
            inacbg_code AS label,
            max(inacbg_desc) AS description,
            count(*)::INT AS episodes,
            sum(tarif_rs)::BIGINT AS tarif_rs,
            sum(total_tarif)::BIGINT AS total_tarif,
            sum(total_tarif - tarif_rs)::BIGINT AS selisih
        FROM ek
        GROUP BY 1
        ORDER BY abs(sum(total_tarif - tarif_rs)) DESC
        LIMIT 25
    ),
    by_smf AS (
        SELECT
            smf AS label,
            count(*)::INT AS episodes,
            sum(tarif_rs)::BIGINT AS tarif_rs,
            sum(total_tarif)::BIGINT AS total_tarif,
            sum(total_tarif - tarif_rs)::BIGINT AS selisih
        FROM ek
        GROUP BY 1
        ORDER BY abs(sum(total_tarif - tarif_rs)) DESC
    ),
    by_kelas AS (
        SELECT
            'Kelas ' || kelas_rawat::text AS label,
            count(*)::INT AS episodes,
            sum(tarif_rs)::BIGINT AS tarif_rs,
            sum(total_tarif)::BIGINT AS total_tarif,
            sum(total_tarif - tarif_rs)::BIGINT AS selisih
        FROM ek
        GROUP BY kelas_rawat
        ORDER BY kelas_rawat
    ),
    pareto AS (
        SELECT label, amount FROM (
            SELECT 'Obat' AS label, coalesce(sum(obat), 0)::BIGINT AS amount FROM ek
            UNION ALL SELECT 'Kamar / Akomodasi', coalesce(sum(kamar_akomodasi), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Prosedur Bedah', coalesce(sum(prosedur_bedah), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Laboratorium', coalesce(sum(laboratorium), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Keperawatan', coalesce(sum(keperawatan), 0)::BIGINT FROM ek
            UNION ALL SELECT 'BMHP', coalesce(sum(bmhp), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Rawat Intensif', coalesce(sum(rawat_intensif), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Radiologi', coalesce(sum(radiologi), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Prosedur Non Bedah', coalesce(sum(prosedur_non_bedah), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Konsultasi', coalesce(sum(konsultasi), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Alkes', coalesce(sum(alkes), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Penunjang', coalesce(sum(penunjang), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Pelayanan Darah', coalesce(sum(pelayanan_darah), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Tenaga Ahli', coalesce(sum(tenaga_ahli), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Rehabilitasi', coalesce(sum(rehabilitasi), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Sewa Alat', coalesce(sum(sewa_alat), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Obat Kronis', coalesce(sum(obat_kronis), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Obat Kemoterapi', coalesce(sum(obat_kemo), 0)::BIGINT FROM ek
        ) x
        WHERE amount > 0
        ORDER BY amount DESC
    ),
    scmg AS (
        SELECT label, amount FROM (
            SELECT 'Special Procedure (SP)' AS label, coalesce(sum(tarif_sp), 0)::BIGINT AS amount FROM ek
            UNION ALL SELECT 'Special Prosthesis (SR)', coalesce(sum(tarif_sr), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Special Investigation (SI)', coalesce(sum(tarif_si), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Special Drug (SD)', coalesce(sum(tarif_sd), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Subacute', coalesce(sum(tarif_subacute), 0)::BIGINT FROM ek
            UNION ALL SELECT 'Chronic', coalesce(sum(tarif_chronic), 0)::BIGINT FROM ek
        ) x
        ORDER BY amount DESC
    )
    SELECT jsonb_build_object(
        'status', 200,
        'engine', 'deterministic_biaya_riil_v2',
        'kelas', v_kelas,
        'matched_episodes', k.matched_episodes,
        'total_tarif_rs', k.total_tarif_rs,
        'total_tariff_inacbg', k.total_tariff_inacbg,
        'total_selisih', k.total_selisih,
        'severity_i', k.severity_i,
        'severity_ii', k.severity_ii,
        'severity_iii', k.severity_iii,
        'efficiency_potential', k.efficiency_potential,
        'by_inacbg', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'label', label, 'description', description, 'episodes', episodes,
            'tarif_rs', tarif_rs, 'total_tarif', total_tarif, 'selisih', selisih
        )) FROM by_inacbg), '[]'::jsonb),
        'by_smf', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'label', label, 'episodes', episodes, 'tarif_rs', tarif_rs, 'total_tarif', total_tarif, 'selisih', selisih
        )) FROM by_smf), '[]'::jsonb),
        'by_kelas', coalesce((SELECT jsonb_agg(jsonb_build_object(
            'label', label, 'episodes', episodes, 'tarif_rs', tarif_rs, 'total_tarif', total_tarif, 'selisih', selisih
        )) FROM by_kelas), '[]'::jsonb),
        'pareto_18_components', coalesce((SELECT jsonb_agg(jsonb_build_object('label', label, 'amount', amount)) FROM pareto), '[]'::jsonb),
        'special_cmg_breakdown', coalesce((SELECT jsonb_agg(jsonb_build_object('label', label, 'amount', amount)) FROM scmg), '[]'::jsonb),
        'optimization_queue', jsonb_build_object(
            'sev1_high_cost', k.sev1_high_cost,
            'special_cmg_candidate', k.special_cmg_candidate,
            'deficit_over_los', k.deficit_over_los
        )
    )
    INTO v_result
    FROM kpi k;

    RETURN v_result;
END
$fn$;

DO $$
DECLARE
    fn text;
BEGIN
    FOREACH fn IN ARRAY ARRAY[
        'aureka_worksheets.rpc_pola_perawatan_diagnosis(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_los(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_readmisi(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_discharge(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_visite_oppe(text, jsonb)',
        'aureka_worksheets.rpc_upsert_eklaim_episodes(text, jsonb)',
        'aureka_worksheets.rpc_pola_perawatan_biaya_riil(text, jsonb)'
    ] LOOP
        EXECUTE format('REVOKE ALL ON FUNCTION %s FROM PUBLIC', fn);
        EXECUTE format('GRANT EXECUTE ON FUNCTION %s TO aureka_worksheet_runtime', fn);
    END LOOP;
END $$;

COMMIT;
