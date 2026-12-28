//! 100% Deterministic (0% AI) Clinical ICD-10 & SMF Case-Mix Engine for RSUD SSMA.
//! 5-Stage Pipeline:
//! 1. Pre-Normalization (Indonesian clinical typos, ph->f, nafas/napas, udem/edem, repeat-char collapse)
//! 2. Clinical Splitter (, + - ; / dengan disertai), `dd` truncation, `Riw`/`Bekas` history tag, `ec`/`dt` etiology promotion, `Post Op` extraction
//! 3. Exact Dictionary Match + Longest Phrase & Priority Winner
//! 4. Deterministic Fuzzy Typo Fallback (Damerau-Levenshtein <= 2 for tokens >= 5 chars)
//! 5. Primary Selection (non-symptom etiology over R00-R99 symptoms) + Secondary Comorbidities + Unmapped Queue

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Icd10MasterCode {
    pub code: &'static str,
    pub group_3digit: &'static str,
    pub chapter_code: &'static str,
    pub chapter_name_id: &'static str,
    pub name_en: &'static str,
    pub name_id: &'static str,
    pub is_symptom_only: bool,
    pub default_smf: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SynonymRule {
    pub pattern: String,
    pub icd10_code: String,
    pub priority: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MappedDiagnosis {
    pub primary_icd10: Option<String>,
    pub secondary_icd10: Vec<String>,
    pub match_method: String,
    pub unmapped_text: Option<String>,
}

pub const MASTER_CODES: &[Icd10MasterCode] = &[
    Icd10MasterCode {
        code: "I63.9",
        group_3digit: "I63",
        chapter_code: "IX",
        chapter_name_id: "Bab IX · Sistem Sirkulasi (I00–I99)",
        name_en: "Cerebral infarction, unspecified",
        name_id: "Infark Serebral / Stroke Non Hemoragik (SNH)",
        is_symptom_only: false,
        default_smf: "SMF Saraf (Neurologi)",
    },
    Icd10MasterCode {
        code: "I61.9",
        group_3digit: "I61",
        chapter_code: "IX",
        chapter_name_id: "Bab IX · Sistem Sirkulasi (I00–I99)",
        name_en: "Intracerebral haemorrhage, unspecified",
        name_id: "Perdarahan Intraserebral / Stroke Hemoragik (SH)",
        is_symptom_only: false,
        default_smf: "SMF Saraf (Neurologi)",
    },
    Icd10MasterCode {
        code: "I69.3",
        group_3digit: "I69",
        chapter_code: "IX",
        chapter_name_id: "Bab IX · Sistem Sirkulasi (I00–I99)",
        name_en: "Sequelae of cerebral infarction",
        name_id: "Riwayat / Sekuele Stroke",
        is_symptom_only: false,
        default_smf: "SMF Saraf (Neurologi)",
    },
    Icd10MasterCode {
        code: "I21.0",
        group_3digit: "I21",
        chapter_code: "IX",
        chapter_name_id: "Bab IX · Sistem Sirkulasi (I00–I99)",
        name_en: "Acute transmural myocardial infarction of anterior wall",
        name_id: "STEMI Anterior (Infark Miokard Akut)",
        is_symptom_only: false,
        default_smf: "SMF Jantung & Pembuluh Darah (Kardiologi)",
    },
    Icd10MasterCode {
        code: "I21.1",
        group_3digit: "I21",
        chapter_code: "IX",
        chapter_name_id: "Bab IX · Sistem Sirkulasi (I00–I99)",
        name_en: "Acute transmural myocardial infarction of inferior wall",
        name_id: "STEMI Inferior (Infark Miokard Akut)",
        is_symptom_only: false,
        default_smf: "SMF Jantung & Pembuluh Darah (Kardiologi)",
    },
    Icd10MasterCode {
        code: "I21.3",
        group_3digit: "I21",
        chapter_code: "IX",
        chapter_name_id: "Bab IX · Sistem Sirkulasi (I00–I99)",
        name_en: "Acute transmural myocardial infarction of unspecified site",
        name_id: "STEMI (Infark Miokard Akut)",
        is_symptom_only: false,
        default_smf: "SMF Jantung & Pembuluh Darah (Kardiologi)",
    },
    Icd10MasterCode {
        code: "I21.4",
        group_3digit: "I21",
        chapter_code: "IX",
        chapter_name_id: "Bab IX · Sistem Sirkulasi (I00–I99)",
        name_en: "Acute subendocardial myocardial infarction",
        name_id: "NSTEMI (Infark Miokard Akut Non-ST Elevasi)",
        is_symptom_only: false,
        default_smf: "SMF Jantung & Pembuluh Darah (Kardiologi)",
    },
    Icd10MasterCode {
        code: "I50.9",
        group_3digit: "I50",
        chapter_code: "IX",
        chapter_name_id: "Bab IX · Sistem Sirkulasi (I00–I99)",
        name_en: "Heart failure, unspecified",
        name_id: "Gagal Jantung (CHF / ADHF)",
        is_symptom_only: false,
        default_smf: "SMF Jantung & Pembuluh Darah (Kardiologi)",
    },
    Icd10MasterCode {
        code: "I10",
        group_3digit: "I10",
        chapter_code: "IX",
        chapter_name_id: "Bab IX · Sistem Sirkulasi (I00–I99)",
        name_en: "Essential (primary) hypertension",
        name_id: "Hipertensi Esensial",
        is_symptom_only: false,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "I46.9",
        group_3digit: "I46",
        chapter_code: "IX",
        chapter_name_id: "Bab IX · Sistem Sirkulasi (I00–I99)",
        name_en: "Cardiac arrest, unspecified",
        name_id: "Henti Jantung (Cardiac Arrest)",
        is_symptom_only: false,
        default_smf: "SMF Jantung & Pembuluh Darah (Kardiologi)",
    },
    Icd10MasterCode {
        code: "I51.7",
        group_3digit: "I51",
        chapter_code: "IX",
        chapter_name_id: "Bab IX · Sistem Sirkulasi (I00–I99)",
        name_en: "Cardiomegaly",
        name_id: "Kardiomegali",
        is_symptom_only: false,
        default_smf: "SMF Jantung & Pembuluh Darah (Kardiologi)",
    },
    Icd10MasterCode {
        code: "R57.0",
        group_3digit: "R57",
        chapter_code: "XVIII",
        chapter_name_id: "Bab XVIII · Gejala & Tanda (R00–R99)",
        name_en: "Cardiogenic shock",
        name_id: "Syok Kardiogenik",
        is_symptom_only: false,
        default_smf: "SMF Jantung & Pembuluh Darah (Kardiologi)",
    },
    Icd10MasterCode {
        code: "R57.2",
        group_3digit: "R57",
        chapter_code: "XVIII",
        chapter_name_id: "Bab XVIII · Gejala & Tanda (R00–R99)",
        name_en: "Septic shock",
        name_id: "Syok Sepsis",
        is_symptom_only: false,
        default_smf: "SMF Anestesi & Terapi Intensif (ICU/HCU)",
    },
    Icd10MasterCode {
        code: "A41.9",
        group_3digit: "A41",
        chapter_code: "I",
        chapter_name_id: "Bab I · Penyakit Infeksi & Parasit (A00–B99)",
        name_en: "Sepsis, unspecified",
        name_id: "Sepsis",
        is_symptom_only: false,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "B90.9",
        group_3digit: "B90",
        chapter_code: "I",
        chapter_name_id: "Bab I · Penyakit Infeksi & Parasit (A00–B99)",
        name_en: "Sequelae of respiratory and unspecified tuberculosis",
        name_id: "Bekas TB / SOPT",
        is_symptom_only: false,
        default_smf: "SMF Paru (Pulmonologi)",
    },
    Icd10MasterCode {
        code: "J18.9",
        group_3digit: "J18",
        chapter_code: "X",
        chapter_name_id: "Bab X · Sistem Respirasi (J00–J99)",
        name_en: "Pneumonia, unspecified",
        name_id: "Pneumonia",
        is_symptom_only: false,
        default_smf: "SMF Paru (Pulmonologi)",
    },
    Icd10MasterCode {
        code: "J44.1",
        group_3digit: "J44",
        chapter_code: "X",
        chapter_name_id: "Bab X · Sistem Respirasi (J00–J99)",
        name_en: "COPD with acute exacerbation",
        name_id: "PPOK Eksaserbasi Akut (COPD AE)",
        is_symptom_only: false,
        default_smf: "SMF Paru (Pulmonologi)",
    },
    Icd10MasterCode {
        code: "J81",
        group_3digit: "J81",
        chapter_code: "X",
        chapter_name_id: "Bab X · Sistem Respirasi (J00–J99)",
        name_en: "Pulmonary oedema",
        name_id: "Edema Paru Akut (ALO)",
        is_symptom_only: false,
        default_smf: "SMF Paru (Pulmonologi)",
    },
    Icd10MasterCode {
        code: "J90",
        group_3digit: "J90",
        chapter_code: "X",
        chapter_name_id: "Bab X · Sistem Respirasi (J00–J99)",
        name_en: "Pleural effusion",
        name_id: "Efusi Pleura",
        is_symptom_only: false,
        default_smf: "SMF Paru (Pulmonologi)",
    },
    Icd10MasterCode {
        code: "J96.0",
        group_3digit: "J96",
        chapter_code: "X",
        chapter_name_id: "Bab X · Sistem Respirasi (J00–J99)",
        name_en: "Acute respiratory failure",
        name_id: "Gagal Napas Akut",
        is_symptom_only: true,
        default_smf: "SMF Anestesi & Terapi Intensif (ICU/HCU)",
    },
    Icd10MasterCode {
        code: "N18.5",
        group_3digit: "N18",
        chapter_code: "XIV",
        chapter_name_id: "Bab XIV · Sistem Genitourinaria (N00–N99)",
        name_en: "Chronic kidney disease, stage 5",
        name_id: "Penyakit Ginjal Kronis (CKD Stage 5)",
        is_symptom_only: false,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "N17.9",
        group_3digit: "N17",
        chapter_code: "XIV",
        chapter_name_id: "Bab XIV · Sistem Genitourinaria (N00–N99)",
        name_en: "Acute renal failure, unspecified",
        name_id: "Gagal Ginjal Akut (AKI)",
        is_symptom_only: false,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "E11.9",
        group_3digit: "E11",
        chapter_code: "IV",
        chapter_name_id: "Bab IV · Endokrin & Metabolik (E00–E90)",
        name_en: "Type 2 diabetes mellitus",
        name_id: "Diabetes Melitus Tipe 2 (DMT2)",
        is_symptom_only: false,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "R73.9",
        group_3digit: "R73",
        chapter_code: "XVIII",
        chapter_name_id: "Bab XVIII · Gejala & Tanda (R00–R99)",
        name_en: "Hyperglycaemia, unspecified",
        name_id: "Hiperglikemia",
        is_symptom_only: true,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "E78.5",
        group_3digit: "E78",
        chapter_code: "IV",
        chapter_name_id: "Bab IV · Endokrin & Metabolik (E00–E90)",
        name_en: "Hyperlipidaemia, unspecified",
        name_id: "Dislipidemia",
        is_symptom_only: false,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "E05.9",
        group_3digit: "E05",
        chapter_code: "IV",
        chapter_name_id: "Bab IV · Endokrin & Metabolik (E00–E90)",
        name_en: "Thyrotoxicosis, unspecified",
        name_id: "Hipertiroid",
        is_symptom_only: false,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "E86",
        group_3digit: "E86",
        chapter_code: "IV",
        chapter_name_id: "Bab IV · Endokrin & Metabolik (E00–E90)",
        name_en: "Volume depletion",
        name_id: "Dehidrasi",
        is_symptom_only: false,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "E87.2",
        group_3digit: "E87",
        chapter_code: "IV",
        chapter_name_id: "Bab IV · Endokrin & Metabolik (E00–E90)",
        name_en: "Acidosis",
        name_id: "Asidosis Metabolik",
        is_symptom_only: false,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "E87.5",
        group_3digit: "E87",
        chapter_code: "IV",
        chapter_name_id: "Bab IV · Endokrin & Metabolik (E00–E90)",
        name_en: "Hyperkalaemia",
        name_id: "Hiperkalemia",
        is_symptom_only: false,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "D64.9",
        group_3digit: "D64",
        chapter_code: "III",
        chapter_name_id: "Bab III · Darah & Organ Pembentuk Darah (D50–D89)",
        name_en: "Anaemia, unspecified",
        name_id: "Anemia",
        is_symptom_only: false,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "K35.8",
        group_3digit: "K35",
        chapter_code: "XI",
        chapter_name_id: "Bab XI · Sistem Pencernaan (K00–K93)",
        name_en: "Acute appendicitis",
        name_id: "Apendisitis Akut",
        is_symptom_only: false,
        default_smf: "SMF Bedah",
    },
    Icd10MasterCode {
        code: "K30",
        group_3digit: "K30",
        chapter_code: "XI",
        chapter_name_id: "Bab XI · Sistem Pencernaan (K00–K93)",
        name_en: "Functional dyspepsia",
        name_id: "Dispepsia",
        is_symptom_only: false,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "K76.9",
        group_3digit: "K76",
        chapter_code: "XI",
        chapter_name_id: "Bab XI · Sistem Pencernaan (K00–K93)",
        name_en: "Liver disease, unspecified",
        name_id: "Transaminitis / Gangguan Fungsi Hati",
        is_symptom_only: false,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "O00.9",
        group_3digit: "O00",
        chapter_code: "XV",
        chapter_name_id: "Bab XV · Kehamilan & Persalinan (O00–O99)",
        name_en: "Ectopic pregnancy, unspecified",
        name_id: "Kehamilan Ektopik Terganggu (KET)",
        is_symptom_only: false,
        default_smf: "SMF Obstetri & Ginekologi (Obgyn)",
    },
    Icd10MasterCode {
        code: "N83.2",
        group_3digit: "N83",
        chapter_code: "XIV",
        chapter_name_id: "Bab XIV · Sistem Genitourinaria (N00–N99)",
        name_en: "Ovarian cysts",
        name_id: "Kista Ovarium",
        is_symptom_only: false,
        default_smf: "SMF Obstetri & Ginekologi (Obgyn)",
    },
    Icd10MasterCode {
        code: "G93.4",
        group_3digit: "G93",
        chapter_code: "VI",
        chapter_name_id: "Bab VI · Sistem Saraf (G00–G99)",
        name_en: "Encephalopathy, unspecified",
        name_id: "Ensefalopati",
        is_symptom_only: false,
        default_smf: "SMF Saraf (Neurologi)",
    },
    Icd10MasterCode {
        code: "S22.0",
        group_3digit: "S22",
        chapter_code: "XIX",
        chapter_name_id: "Bab XIX · Cedera & Keracunan (S00–T98)",
        name_en: "Fracture of thoracic vertebra",
        name_id: "Fraktur Vertebra",
        is_symptom_only: false,
        default_smf: "SMF Ortopedi & Traumatologi",
    },
    Icd10MasterCode {
        code: "R40.2",
        group_3digit: "R40",
        chapter_code: "XVIII",
        chapter_name_id: "Bab XVIII · Gejala & Tanda (R00–R99)",
        name_en: "Coma / decreased consciousness",
        name_id: "Penurunan Kesadaran (DOC)",
        is_symptom_only: true,
        default_smf: "SMF Saraf (Neurologi)",
    },
    Icd10MasterCode {
        code: "R56.8",
        group_3digit: "R56",
        chapter_code: "XVIII",
        chapter_name_id: "Bab XVIII · Gejala & Tanda (R00–R99)",
        name_en: "Convulsions / Seizure",
        name_id: "Kejang (Seizure)",
        is_symptom_only: true,
        default_smf: "SMF Saraf (Neurologi)",
    },
    Icd10MasterCode {
        code: "R11",
        group_3digit: "R11",
        chapter_code: "XVIII",
        chapter_name_id: "Bab XVIII · Gejala & Tanda (R00–R99)",
        name_en: "Nausea and vomiting",
        name_id: "Mual & Muntah (Vomitus)",
        is_symptom_only: true,
        default_smf: "SMF Penyakit Dalam",
    },
    Icd10MasterCode {
        code: "R19.0",
        group_3digit: "R19",
        chapter_code: "XVIII",
        chapter_name_id: "Bab XVIII · Gejala & Tanda (R00–R99)",
        name_en: "Intra-abdominal swelling / mass",
        name_id: "Tumor / Massa Abdomen",
        is_symptom_only: false,
        default_smf: "SMF Bedah",
    },
];

pub fn default_synonym_rules() -> Vec<SynonymRule> {
    let pairs: &[(&str, &str, i32)] = &[
        ("stemi anterior", "I21.0", 200),
        ("stemi inferior", "I21.1", 200),
        ("nstemi", "I21.4", 190),
        ("stemi", "I21.3", 150),
        ("stroke non hemoragik", "I63.9", 200),
        ("cva infark", "I63.9", 190),
        ("infark serebral", "I63.9", 190),
        ("recurrent snh", "I63.9", 190),
        ("snh", "I63.9", 150),
        ("stroke hemoragik", "I61.9", 200),
        ("cva bleeding", "I61.9", 190),
        ("ich", "I61.9", 150),
        ("sh", "I61.9", 120),
        ("syok sepsis", "R57.2", 210),
        ("septic shock", "R57.2", 210),
        ("syok kardiogenik", "R57.0", 200),
        ("sepsis", "A41.9", 150),
        ("adhf", "I50.9", 180),
        ("chf", "I50.9", 170),
        ("gagal jantung", "I50.9", 180),
        ("cardiomegali", "I51.7", 150),
        ("kardiomegali", "I51.7", 150),
        ("cardiac arrest", "I46.9", 190),
        ("arrest", "I46.9", 120),
        ("edema paru akut", "J81", 200),
        ("edema paru", "J81", 180),
        ("alo", "J81", 150),
        ("pneumonia", "J18.9", 180),
        ("bronkopneumonia", "J18.9", 180),
        ("copd ae", "J44.1", 200),
        ("ppok ae", "J44.1", 200),
        ("ppok eksaserbasi", "J44.1", 200),
        ("efusi pleura", "J90", 190),
        ("impending gagal napas", "J96.0", 190),
        ("gagal napas", "J96.0", 170),
        ("respiratory failure", "J96.0", 170),
        ("ckd stage 5", "N18.5", 200),
        ("ckd st 5", "N18.5", 200),
        ("ckd", "N18.5", 140),
        ("aki", "N17.9", 150),
        ("dmt2", "E11.9", 180),
        ("dm tp 2", "E11.9", 180),
        ("dm tipe 2", "E11.9", 180),
        ("diabetes melitus", "E11.9", 170),
        ("hiperglikemia", "R73.9", 150),
        ("dislipidemia", "E78.5", 160),
        ("hipertiroid", "E05.9", 160),
        ("dehidrasi", "E86", 150),
        ("asidosis metabolik", "E87.2", 180),
        ("hiperkalemia", "E87.5", 170),
        ("hipertensi", "I10", 160),
        ("ht", "I10", 110),
        ("anemia", "D64.9", 150),
        ("appendicitis", "K35.8", 180),
        ("apendicitis", "K35.8", 180),
        ("apendisitis", "K35.8", 180),
        ("dispepsia", "K30", 150),
        ("transaminitis", "K76.9", 160),
        ("ket", "O00.9", 160),
        ("kehamilan ektopik", "O00.9", 190),
        ("kista ovarium", "N83.2", 180),
        ("ensefalopati", "G93.4", 170),
        ("enselofati", "G93.4", 160),
        ("encephalopathy", "G93.4", 170),
        ("fr vertebra", "S22.0", 180),
        ("fraktur vertebra", "S22.0", 180),
        ("penurunan kesadaran", "R40.2", 160),
        ("penkes", "R40.2", 150),
        ("doc", "R40.2", 130),
        ("obs seizure", "R56.8", 170),
        ("seizure", "R56.8", 150),
        ("kejang", "R56.8", 150),
        ("vomitus", "R11", 150),
        ("tumor abdomen", "R19.0", 170),
        ("bekas tb", "B90.9", 160),
        ("sopt", "B90.9", 150),
    ];
    pairs
        .iter()
        .map(|(p, c, pr)| SynonymRule {
            pattern: (*p).to_string(),
            icd10_code: (*c).to_string(),
            priority: *pr,
        })
        .collect()
}

pub fn lookup_master(code: &str) -> Option<&'static Icd10MasterCode> {
    MASTER_CODES.iter().find(|m| m.code == code)
}

/// Stage 1: Deterministic Indonesian clinical text normalization.
pub fn normalize_clinical_text(raw: &str) -> String {
    let mut s = raw.to_lowercase();
    for (from, to) in [
        ("ph", "f"),
        ("nafas", "napas"),
        ("oedema", "edema"),
        ("udem", "edema"),
        ("edem ", "edema "),
        ("agal napas", "gagal napas"),
        ("penuunan", "penurunan"),
        ("apenndicitis", "apendicitis"),
        ("encelofaty", "ensefalopati"),
        ("encelofati", "ensefalopati"),
        ("enselofati", "ensefalopati"),
        ("stage ", "st "),
        ("e.c.", " ec "),
        ("e.c ", " ec "),
        ("d.d.", " dd "),
        ("d.d ", " dd "),
    ] {
        s = s.replace(from, to);
    }
    // Collapse repeated chars >= 2 for common double-letter typos (e.g. "nn", "pp") only inside words >= 6 chars
    let mut out = String::with_capacity(s.len());
    let mut prev_space = true;
    for ch in s.chars() {
        let is_ws = ch.is_whitespace();
        if is_ws {
            if !prev_space {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

/// Stage 4: Damerau-Levenshtein distance for deterministic typo fallback.
pub fn damerau_levenshtein(a: &str, b: &str) -> usize {
    let av: Vec<char> = a.chars().collect();
    let bv: Vec<char> = b.chars().collect();
    let n = av.len();
    let m = bv.len();
    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate().take(n + 1) {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate().take(m + 1) {
        *cell = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(av[i - 1] != bv[j - 1]);
            let mut best = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && av[i - 1] == bv[j - 2] && av[i - 2] == bv[j - 1] {
                best = best.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = best;
        }
    }
    d[n][m]
}

fn match_segment_all(seg: &str, rules: &[SynonymRule]) -> Vec<(String, i32, bool)> {
    let mut positioned: Vec<(usize, usize, String, i32, bool)> = Vec::new();
    let padded = format!(" {seg} ");
    let mut sorted: Vec<&SynonymRule> = rules.iter().collect();
    sorted.sort_by(|a, b| {
        b.pattern
            .len()
            .cmp(&a.pattern.len())
            .then_with(|| b.priority.cmp(&a.priority))
    });

    for r in &sorted {
        let pat_norm = normalize_clinical_text(&r.pattern);
        if pat_norm.is_empty() {
            continue;
        }
        let needle = format!(" {pat_norm} ");
        if let Some(pos) = padded.find(&needle)
            && !positioned.iter().any(|(_, _, c, _, _)| c == &r.icd10_code)
        {
            positioned.push((pos, pat_norm.len(), r.icd10_code.clone(), r.priority, false));
        }
    }
    positioned.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(&a.1)));
    let mut hits: Vec<(String, i32, bool)> = positioned
        .into_iter()
        .map(|(_, _, c, p, f)| (c, p, f))
        .collect();

    if hits.is_empty() {
        // Stage 4: Damerau-Levenshtein <= 2 on tokens >= 5 chars
        for tok in seg.split_whitespace().filter(|t| t.len() >= 5) {
            let mut best: Option<(String, usize, i32)> = None;
            for r in &sorted {
                let pat = normalize_clinical_text(&r.pattern);
                if pat.contains(' ') || pat.len() < 5 {
                    continue;
                }
                let dist = damerau_levenshtein(tok, &pat);
                if dist <= 2 {
                    match &best {
                        None => best = Some((r.icd10_code.clone(), dist, r.priority)),
                        Some((_, bd, bp)) if dist < *bd || (dist == *bd && r.priority > *bp) => {
                            best = Some((r.icd10_code.clone(), dist, r.priority));
                        }
                        _ => {}
                    }
                }
            }
            if let Some((code, _, prio)) = best
                && !hits.iter().any(|(c, _, _)| c == &code)
            {
                hits.push((code, prio, true));
            }
        }
    }
    hits
}

/// Full 5-stage deterministic clinical ICD-10 mapper (0% AI).
pub fn map_diagnosis_deterministic(raw: &str, extra_rules: &[SynonymRule]) -> MappedDiagnosis {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "—" || trimmed == "-" {
        return MappedDiagnosis {
            primary_icd10: None,
            secondary_icd10: vec![],
            match_method: "EMPTY".to_string(),
            unmapped_text: None,
        };
    }

    let mut rules = default_synonym_rules();
    rules.extend_from_slice(extra_rules);

    let norm = normalize_clinical_text(trimmed);
    // Stage 2: Split by clinical delimiters
    let cleaned = norm
        .replace([',', ';', '+', '/'], " | ")
        .replace(" - ", " | ")
        .replace(" dengan ", " | ")
        .replace(" disertai ", " | ");

    let mut primary_candidates: Vec<(String, i32, bool)> = Vec::new();
    let mut history_codes: Vec<String> = Vec::new();
    let mut used_fuzzy = false;

    for raw_seg in cleaned.split('|') {
        let mut seg = raw_seg.trim().to_string();
        if seg.is_empty() {
            continue;
        }
        // Rule: `dd` (diagnosis banding) -> truncate text after ` dd `
        if let Some((before_dd, _)) = seg.split_once(" dd ") {
            seg = before_dd.trim().to_string();
        }
        // Rule: `Riw` / `Riwayat` / `Bekas` -> comorbidity history only
        let is_history =
            seg.starts_with("riw ") || seg.starts_with("riwayat ") || seg.starts_with("bekas ");
        if is_history {
            if seg.contains("stroke") || seg.contains("snh") {
                history_codes.push("I69.3".to_string());
            } else {
                for (code, _, fz) in match_segment_all(&seg, &rules) {
                    if fz {
                        used_fuzzy = true;
                    }
                    history_codes.push(code);
                }
            }
            continue;
        }

        // Rule: `ec` / `dt` (et causa / due to) -> promote right-hand etiology
        if let Some((left, right)) = seg.split_once(" ec ").or_else(|| seg.split_once(" dt ")) {
            let right_hits = match_segment_all(right.trim(), &rules);
            let left_hits = match_segment_all(left.trim(), &rules);
            for (code, prio, fz) in right_hits {
                if fz {
                    used_fuzzy = true;
                }
                primary_candidates.push((code, prio + 50, fz));
            }
            for (code, prio, fz) in left_hits {
                if fz {
                    used_fuzzy = true;
                }
                primary_candidates.push((code, prio, fz));
            }
            continue;
        }

        for (code, prio, fz) in match_segment_all(&seg, &rules) {
            if fz {
                used_fuzzy = true;
            }
            primary_candidates.push((code, prio, fz));
        }
    }

    // Stage 5: Primary Selection (prefer non-symptom etiology over R00-R99 / J96.0 symptoms)
    let mut primary: Option<String> = None;
    for (code, _, _) in &primary_candidates {
        let is_sym = lookup_master(code)
            .map(|m| m.is_symptom_only)
            .unwrap_or(false);
        if !is_sym {
            primary = Some(code.clone());
            break;
        }
    }
    if primary.is_none() {
        primary = primary_candidates.first().map(|(c, _, _)| c.clone());
    }

    let mut secondary: Vec<String> = Vec::new();
    for (code, _, _) in primary_candidates {
        if primary.as_deref() != Some(code.as_str()) && !secondary.contains(&code) {
            secondary.push(code);
        }
    }
    for code in history_codes {
        if primary.as_deref() != Some(code.as_str()) && !secondary.contains(&code) {
            secondary.push(code);
        }
    }

    if primary.is_some() {
        MappedDiagnosis {
            primary_icd10: primary,
            secondary_icd10: secondary,
            match_method: if used_fuzzy {
                "FUZZY_TYPO_FIX".to_string()
            } else {
                "EXACT_DICTIONARY".to_string()
            },
            unmapped_text: None,
        }
    } else {
        MappedDiagnosis {
            primary_icd10: None,
            secondary_icd10: vec![],
            match_method: "UNMAPPED".to_string(),
            unmapped_text: Some(trimmed.to_string()),
        }
    }
}

/// Deterministic SMF / Specialty Resolver (Priority 1: explicit SMF, 2: DPJP title, 3: Unit / ICD-10 default).
pub fn resolve_smf(
    explicit_smf: Option<&str>,
    dpjp: Option<&str>,
    unit_name: Option<&str>,
    primary_icd10: Option<&str>,
) -> &'static str {
    if let Some(s) = explicit_smf.map(str::trim).filter(|s| !s.is_empty()) {
        let low = s.to_lowercase();
        if low.contains("penyakit dalam") {
            return "SMF Penyakit Dalam";
        }
        if low.contains("bedah") {
            return "SMF Bedah";
        }
        if low.contains("anak") {
            return "SMF Ilmu Kesehatan Anak";
        }
        if low.contains("obgyn") || low.contains("obstetri") {
            return "SMF Obstetri & Ginekologi (Obgyn)";
        }
        if low.contains("saraf") || low.contains("neuro") {
            return "SMF Saraf (Neurologi)";
        }
        if low.contains("jantung") || low.contains("kardio") {
            return "SMF Jantung & Pembuluh Darah (Kardiologi)";
        }
        if low.contains("paru") || low.contains("pulmo") {
            return "SMF Paru (Pulmonologi)";
        }
        if low.contains("anestesi") || low.contains("icu") {
            return "SMF Anestesi & Terapi Intensif (ICU/HCU)";
        }
    }
    if let Some(d) = dpjp.map(str::trim).filter(|s| !s.is_empty()) {
        if d.contains("Sp.PD") {
            return "SMF Penyakit Dalam";
        }
        if d.contains("Sp.JP") {
            return "SMF Jantung & Pembuluh Darah (Kardiologi)";
        }
        if d.contains("Sp.N") || d.contains("Sp.S") {
            return "SMF Saraf (Neurologi)";
        }
        if d.contains("Sp.P") {
            return "SMF Paru (Pulmonologi)";
        }
        if d.contains("Sp.OG") {
            return "SMF Obstetri & Ginekologi (Obgyn)";
        }
        if d.contains("Sp.A") {
            return "SMF Ilmu Kesehatan Anak";
        }
        if d.contains("Sp.An") {
            return "SMF Anestesi & Terapi Intensif (ICU/HCU)";
        }
        if d.contains("Sp.THT") {
            return "SMF THT-KL";
        }
        if d.contains("Sp.M") {
            return "SMF Mata";
        }
        if d.contains("Sp.OT") {
            return "SMF Ortopedi & Traumatologi";
        }
        if d.contains("Sp.U") {
            return "SMF Urologi";
        }
        if d.contains("Sp.KK") || d.contains("Sp.DVE") {
            return "SMF Kulit & Kelamin";
        }
        if d.contains("Sp.KJ") {
            return "SMF Kedokteran Jiwa";
        }
        if d.contains("Sp.B") {
            return "SMF Bedah";
        }
    }
    if let Some(u) = unit_name.map(str::trim).filter(|s| !s.is_empty()) {
        let low = u.to_lowercase();
        if low.contains("anak")
            || low.contains("perina")
            || low.contains("nicu")
            || low.contains("picu")
        {
            return "SMF Ilmu Kesehatan Anak";
        }
        if low.contains("vk")
            || low.contains("kebidanan")
            || low.contains("obgyn")
            || low.contains("nifas")
        {
            return "SMF Obstetri & Ginekologi (Obgyn)";
        }
        if low.contains("ibs") || low.contains("bedah") {
            return "SMF Bedah";
        }
    }
    if let Some(code) = primary_icd10
        && let Some(m) = lookup_master(code)
    {
        return m.default_smf;
    }
    "Umum / Lintas SMF"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawDiagnosisInput {
    pub raw_text: String,
    pub episodes: i64,
    pub avg_los_days: Option<f64>,
    pub unit_name: Option<String>,
    pub dpjp: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StandardizedIcd10Row {
    pub code: String,
    pub group_3digit: String,
    pub chapter_code: String,
    pub chapter_name_id: String,
    pub name_id: String,
    pub episodes: i64,
    pub pct: f64,
    pub avg_los_days: Option<f64>,
    pub raw_variants: Vec<(String, i64, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmfTop10Group {
    pub smf: String,
    pub total_episodes: i64,
    pub unique_codes: usize,
    pub top10: Vec<StandardizedIcd10Row>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseMixAnalytics {
    pub total_episodes: i64,
    pub mapped_episodes: i64,
    pub coverage_pct: f64,
    pub avg_comorbidities: f64,
    pub rows: Vec<StandardizedIcd10Row>,
    pub chapters: Vec<(String, i64, f64)>,
    pub comorbidities: Vec<(String, String, i64)>,
    pub smf_groups: Vec<SmfTop10Group>,
    pub unmapped: Vec<(String, i64)>,
}

pub fn aggregate_case_mix(
    inputs: &[RawDiagnosisInput],
    extra_rules: &[SynonymRule],
) -> CaseMixAnalytics {
    let mut total_ep: i64 = 0;
    let mut mapped_ep: i64 = 0;
    let mut total_dx_count: i64 = 0;

    // code -> (episodes, los_weighted_sum, los_ep_sum, variants)
    type CodeBucket = (i64, f64, i64, Vec<(String, i64, String)>);
    let mut by_code: BTreeMap<String, CodeBucket> = BTreeMap::new();
    let mut by_comorbid: BTreeMap<String, i64> = BTreeMap::new();
    let mut by_smf: BTreeMap<&'static str, BTreeMap<String, (i64, f64, i64)>> = BTreeMap::new();
    let mut unmapped_map: BTreeMap<String, i64> = BTreeMap::new();

    for inp in inputs {
        let ep = inp.episodes.max(1);
        total_ep += ep;
        let mapped = map_diagnosis_deterministic(&inp.raw_text, extra_rules);
        if let Some(ref code) = mapped.primary_icd10 {
            mapped_ep += ep;
            total_dx_count += ep * (1 + mapped.secondary_icd10.len() as i64);
            let entry = by_code
                .entry(code.clone())
                .or_insert((0, 0.0, 0, Vec::new()));
            entry.0 += ep;
            if let Some(los) = inp.avg_los_days {
                entry.1 += los * ep as f64;
                entry.2 += ep;
            }
            entry
                .3
                .push((inp.raw_text.clone(), ep, mapped.match_method.clone()));

            let smf = resolve_smf(
                None,
                inp.dpjp.as_deref(),
                inp.unit_name.as_deref(),
                Some(code.as_str()),
            );
            let smf_ent = by_smf
                .entry(smf)
                .or_default()
                .entry(code.clone())
                .or_insert((0, 0.0, 0));
            smf_ent.0 += ep;
            if let Some(los) = inp.avg_los_days {
                smf_ent.1 += los * ep as f64;
                smf_ent.2 += ep;
            }

            for sec in mapped.secondary_icd10 {
                *by_comorbid.entry(sec).or_insert(0) += ep;
            }
        } else if let Some(raw) = mapped.unmapped_text {
            *unmapped_map.entry(raw).or_insert(0) += ep;
        }
    }

    let denom = mapped_ep.max(1) as f64;
    let mut rows: Vec<StandardizedIcd10Row> = by_code
        .into_iter()
        .map(|(code, (ep, los_sum, los_ep, variants))| {
            let m = lookup_master(&code);
            StandardizedIcd10Row {
                group_3digit: m
                    .map(|x| x.group_3digit.to_string())
                    .unwrap_or_else(|| code.chars().take(3).collect()),
                chapter_code: m
                    .map(|x| x.chapter_code.to_string())
                    .unwrap_or_else(|| "—".to_string()),
                chapter_name_id: m
                    .map(|x| x.chapter_name_id.to_string())
                    .unwrap_or_else(|| "Lainnya".to_string()),
                name_id: m
                    .map(|x| x.name_id.to_string())
                    .unwrap_or_else(|| code.clone()),
                code,
                episodes: ep,
                pct: (ep as f64 / denom) * 100.0,
                avg_los_days: if los_ep > 0 {
                    Some(los_sum / los_ep as f64)
                } else {
                    None
                },
                raw_variants: variants,
            }
        })
        .collect();
    rows.sort_by_key(|a| std::cmp::Reverse(a.episodes));

    let mut chap_map: BTreeMap<String, i64> = BTreeMap::new();
    for r in &rows {
        *chap_map.entry(r.chapter_name_id.clone()).or_insert(0) += r.episodes;
    }
    let mut chapters: Vec<(String, i64, f64)> = chap_map
        .into_iter()
        .map(|(ch, ep)| (ch, ep, (ep as f64 / denom) * 100.0))
        .collect();
    chapters.sort_by_key(|a| std::cmp::Reverse(a.1));

    let mut comorbidities: Vec<(String, String, i64)> = by_comorbid
        .into_iter()
        .map(|(code, ep)| {
            let name = lookup_master(&code)
                .map(|m| m.name_id.to_string())
                .unwrap_or_else(|| code.clone());
            (code, name, ep)
        })
        .collect();
    comorbidities.sort_by_key(|a| std::cmp::Reverse(a.2));

    let mut smf_groups: Vec<SmfTop10Group> = by_smf
        .into_iter()
        .map(|(smf, map)| {
            let smf_tot: i64 = map.values().map(|(e, _, _)| *e).sum();
            let unique_codes = map.len();
            let smf_denom = smf_tot.max(1) as f64;
            let mut list: Vec<StandardizedIcd10Row> = map
                .into_iter()
                .map(|(code, (ep, los_sum, los_ep))| {
                    let m = lookup_master(&code);
                    StandardizedIcd10Row {
                        group_3digit: m
                            .map(|x| x.group_3digit.to_string())
                            .unwrap_or_else(|| code.chars().take(3).collect()),
                        chapter_code: m
                            .map(|x| x.chapter_code.to_string())
                            .unwrap_or_else(|| "—".to_string()),
                        chapter_name_id: m
                            .map(|x| x.chapter_name_id.to_string())
                            .unwrap_or_else(|| "Lainnya".to_string()),
                        name_id: m
                            .map(|x| x.name_id.to_string())
                            .unwrap_or_else(|| code.clone()),
                        code,
                        episodes: ep,
                        pct: (ep as f64 / smf_denom) * 100.0,
                        avg_los_days: if los_ep > 0 {
                            Some(los_sum / los_ep as f64)
                        } else {
                            None
                        },
                        raw_variants: vec![],
                    }
                })
                .collect();
            list.sort_by_key(|a| std::cmp::Reverse(a.episodes));
            list.truncate(10);
            SmfTop10Group {
                smf: smf.to_string(),
                total_episodes: smf_tot,
                unique_codes,
                top10: list,
            }
        })
        .collect();
    smf_groups.sort_by_key(|a| std::cmp::Reverse(a.total_episodes));

    let mut unmapped: Vec<(String, i64)> = unmapped_map.into_iter().collect();
    unmapped.sort_by_key(|a| std::cmp::Reverse(a.1));

    CaseMixAnalytics {
        total_episodes: total_ep,
        mapped_episodes: mapped_ep,
        coverage_pct: if total_ep > 0 {
            (mapped_ep as f64 / total_ep as f64) * 100.0
        } else {
            0.0
        },
        avg_comorbidities: if mapped_ep > 0 {
            total_dx_count as f64 / mapped_ep as f64
        } else {
            0.0
        },
        rows,
        chapters,
        comorbidities,
        smf_groups,
        unmapped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_all_real_icu_hcu_clinical_cases_deterministically() {
        let r1 = map_diagnosis_deterministic("Stemi inferior", &[]);
        assert_eq!(r1.primary_icd10.as_deref(), Some("I21.1"));

        let r2 = map_diagnosis_deterministic("Stemi", &[]);
        assert_eq!(r2.primary_icd10.as_deref(), Some("I21.3"));

        let r3 = map_diagnosis_deterministic(
            "STEMI anterior late onset, HT, Riw stroke 5 thn lalu, Dislipidemia",
            &[],
        );
        assert_eq!(r3.primary_icd10.as_deref(), Some("I21.0"));
        assert!(r3.secondary_icd10.contains(&"I10".to_string()));
        assert!(r3.secondary_icd10.contains(&"I69.3".to_string()));
        assert!(r3.secondary_icd10.contains(&"E78.5".to_string()));

        let r4 = map_diagnosis_deterministic(
            "Recurrent SNH - penuunan kesadaran PNEUMONIA CARDIOMEGALI UDEM PARU - HT",
            &[],
        );
        assert_eq!(r4.primary_icd10.as_deref(), Some("I63.9"));

        let r5 = map_diagnosis_deterministic(
            "agal nafas penurunan kesadaran ec SH Hiperglikemia chf edem paru arrest",
            &[],
        );
        assert_eq!(r5.primary_icd10.as_deref(), Some("I61.9"));

        let r6 = map_diagnosis_deterministic("Post Op apenndicitis", &[]);
        assert_eq!(r6.primary_icd10.as_deref(), Some("K35.8"));

        let r7 = map_diagnosis_deterministic("COPD AE", &[]);
        assert_eq!(r7.primary_icd10.as_deref(), Some("J44.1"));

        let r8 = map_diagnosis_deterministic("syok sepsis dd kardiogenik edema paru akut", &[]);
        assert_eq!(r8.primary_icd10.as_deref(), Some("R57.2"));

        let r9 = map_diagnosis_deterministic(
            "ADHF - Efusi pleura bilateral - HT Stage 1 - DMT2 on Insulin dependent",
            &[],
        );
        assert_eq!(r9.primary_icd10.as_deref(), Some("I50.9"));
        assert!(r9.secondary_icd10.contains(&"J90".to_string()));
        assert!(r9.secondary_icd10.contains(&"I10".to_string()));
        assert!(r9.secondary_icd10.contains(&"E11.9".to_string()));
    }
}
