//! Candidate ports of immutable source PostgreSQL routines, catalog 2026-12-10.
//! No authorization, network or persistence. JSON numeric and locale parity are pending.
use serde_json::{Map, Value};

pub fn calculate_risk_score(likelihood: i32, impact: i32) -> Option<i32> {
    const MATRIX: [[i32; 5]; 5] = [
        [1, 3, 6, 12, 20],
        [2, 7, 11, 15, 21],
        [4, 9, 13, 18, 22],
        [5, 10, 16, 19, 24],
        [8, 14, 17, 23, 25],
    ];
    if !(1..=5).contains(&likelihood) || !(1..=5).contains(&impact) {
        return None;
    }
    Some(MATRIX[(likelihood - 1) as usize][(impact - 1) as usize])
}

pub fn risk_level(score: i32) -> &'static str {
    match score {
        20.. => "Sangat Tinggi",
        15..=19 => "Tinggi",
        10..=14 => "Sedang",
        5..=9 => "Rendah",
        _ => "Sangat Rendah",
    }
}

pub fn action_evaluation_contract(
    result: Option<&str>,
    decision: Option<&str>,
    note: Option<&str>,
    has_evidence: bool,
    has_output: bool,
    cycle_complete: bool,
) -> bool {
    matches!(result, Some("efektif" | "sebagian" | "tidak_efektif"))
        && matches!(decision, Some("ditutup" | "dilanjutkan"))
        && note.is_some_and(|s| s.trim_matches(' ').chars().count() >= 10)
        && (decision == Some("dilanjutkan")
            || (result == Some("efektif") && has_evidence && has_output && cycle_complete))
}

pub fn minutes_decisions_valid(value: &Value) -> bool {
    value.as_array().is_some_and(|rows| {
        (1..=50).contains(&rows.len())
            && rows.iter().all(|row| {
                row.as_str()
                    .is_some_and(|s| (5..=2000).contains(&s.trim_matches(' ').chars().count()))
            })
    })
}

pub fn normalize_username(value: Option<&str>) -> Option<String> {
    let normalized: String = value
        .unwrap_or_default()
        .trim_matches(' ')
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
        .collect();
    let normalized = normalized.trim_matches('.');
    (!normalized.is_empty()).then(|| normalized.to_owned())
}

pub fn realcost_canonical_candidate_state(
    identity_complete: Option<bool>,
    batch_keys: Option<i64>,
    patient_matches: Option<i64>,
    encounter_matches: Option<i64>,
) -> &'static str {
    if identity_complete != Some(true) {
        "identity_or_dates_missing"
    } else if batch_keys.is_some_and(|v| v != 1)
        || patient_matches.is_some_and(|v| v > 1)
        || encounter_matches.is_some_and(|v| v > 1)
    {
        "ambiguous"
    } else if patient_matches == Some(0) {
        "patient_not_indexed"
    } else if encounter_matches == Some(0) {
        "no_approved_encounter"
    } else if patient_matches == Some(1) && encounter_matches == Some(1) {
        "unique_approved_encounter_candidate"
    } else {
        "ambiguous"
    }
}

fn project(row: &Value, keys: &[(&str, &str)]) -> Value {
    Value::Object(
        keys.iter()
            .map(|(out, input)| {
                (
                    (*out).to_owned(),
                    row.get(*input).cloned().unwrap_or(Value::Null),
                )
            })
            .collect::<Map<String, Value>>(),
    )
}

pub fn indicator_review_snapshot(row: &Value) -> Value {
    project(
        row,
        &[
            ("version", "version"),
            ("year", "profile_year"),
            ("room_id", "room_id"),
            ("title", "title"),
            ("unit", "unit_of_measure"),
            ("target_operator", "target_operator"),
            ("target_value", "target_value"),
            ("target_text", "target_text"),
            ("numerator", "numerator_definition"),
            ("denominator", "denominator_definition"),
            ("grain", "measurement_grain"),
            ("schema", "schema_json"),
            ("options", "options_json"),
        ],
    )
}

pub fn spo_content_snapshot(row: &Value) -> Value {
    const KEYS: &[&str] = &[
        "title",
        "document_number",
        "revision_number",
        "page_count",
        "issue_date",
        "approval_title",
        "approval_name",
        "approval_identifier",
        "understanding",
        "purpose",
        "policy",
        "procedure_steps",
        "related_units",
        "flowchart",
        "source_sha256",
    ];
    Value::Object(
        KEYS.iter()
            .map(|key| {
                (
                    (*key).to_owned(),
                    row.get(*key).cloned().unwrap_or(Value::Null),
                )
            })
            .collect(),
    )
}

fn normalized_words(value: &str, ascii: bool) -> String {
    let mut out = String::new();
    let mut separator = false;
    for c in value.chars().flat_map(char::to_lowercase) {
        if if ascii {
            c.is_ascii_alphanumeric()
        } else {
            c.is_alphanumeric()
        } {
            if separator && !out.is_empty() {
                out.push(' ');
            }
            out.push(c);
            separator = false;
        } else {
            separator = true;
        }
    }
    out
}

pub fn nara_normalize_diagnosis(label: &str) -> Option<String> {
    let label = normalized_words(label, false);
    (!label.is_empty()).then_some(label)
}

pub fn quality_reconciliation_normalize_label(value: Option<&str>) -> String {
    let s = value
        .unwrap_or_default()
        .trim_end_matches(char::is_whitespace);
    let mut content = s;
    if let Some((before, suffix)) = s
        .strip_suffix(')')
        .and_then(|prefix| prefix.rsplit_once('('))
    {
        let lower = suffix.trim().to_ascii_lowercase();
        if lower.strip_prefix("code").is_some_and(|rest| {
            let rest = rest.trim();
            !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
        }) {
            content = before;
        }
    }
    normalized_words(content, false)
}

fn phrase(words: &str, candidates: &[&str]) -> bool {
    let padded = format!(" {words} ");
    candidates
        .iter()
        .any(|s| padded.contains(&format!(" {s} ")))
}

const ELECTIVE: &[&str] = &[
    "sectio caesarea elektif",
    "seksio sesarea elektif",
    "sectio cesarea elektif",
    "sc elektif",
    "elektif sc",
    "elective caesarean",
    "elective cesarean",
];

/// Candidate only: a positive match does not establish clinical eligibility.
pub fn clinical_pathway_procedure_match(
    template_code: &str,
    procedure: Option<&str>,
    cancelled: Option<&str>,
) -> bool {
    let cancelled = cancelled
        .unwrap_or_default()
        .trim_matches(' ')
        .to_lowercase();
    if !matches!(
        cancelled.as_str(),
        "" | "tidak" | "no" | "false" | "0" | "tidak batal"
    ) {
        return false;
    }
    let words = normalized_words(procedure.unwrap_or_default(), true);
    if phrase(
        &words,
        &[
            "batal",
            "cancel",
            "cancelled",
            "canceled",
            "tidak jadi",
            "ditunda",
            "bukan",
            "riwayat",
            "suspek",
        ],
    ) {
        return false;
    }
    match template_code {
        "mastektomi-c50-9" => phrase(&words, &["mastektomi", "mastectomy"]),
        "histerektomi-z90-710-z90-711" => phrase(&words, &["histerektomi", "hysterectomy"]),
        "sectio-caesarea-elektif-o82-0" => {
            phrase(&words, ELECTIVE)
                && !phrase(&words, &["cito", "emergency", "darurat", "emergensi"])
        }
        _ => false,
    }
}

fn json_text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        v => Some(v.to_string()),
    }
}

fn first_text(items: &[Option<&Value>], trimmed: bool) -> Option<String> {
    items.iter().find_map(|v| {
        let s = json_text(*v)?;
        if !trimmed {
            return Some(s);
        }
        let s = s.trim_matches(' ');
        (!s.is_empty()).then(|| s.to_owned())
    })
}

/// Projection of already-authorized episode fields. Never a public DTO.
#[derive(Debug, serde::Serialize)]
pub struct PatientDirectoryEpisodeFields {
    pub no_rm: Option<String>,
    pub nama_pasien: Option<String>,
    pub admission: Option<String>,
    pub discharge: Option<String>,
    pub diagnosis: Option<String>,
    pub dpjp: Option<String>,
    pub los: Option<String>,
    pub rawat_inap: Option<bool>,
}

fn json_has(value: &Value, key: &str) -> bool {
    match value {
        Value::Object(o) => o.contains_key(key),
        Value::Array(a) => a.iter().any(|v| v.as_str() == Some(key)),
        Value::String(s) => s == key,
        _ => false,
    }
}

pub fn patient_directory_episode_fields(core: Option<&Value>) -> PatientDirectoryEpisodeFields {
    let c = core.unwrap_or(&Value::Null);
    let f = c
        .get("form_fields")
        .or_else(|| c.get("form_data"))
        .unwrap_or(&Value::Null);
    let calc = c.get("calculated_fields").unwrap_or(&Value::Null);
    PatientDirectoryEpisodeFields {
        no_rm: first_text(
            &[
                c.get("medical_record_no"),
                f.get("No. Rekam Medis"),
                f.get("No. RM"),
            ],
            false,
        ),
        nama_pasien: first_text(&[c.get("patient_name"), f.get("Nama Pasien")], true),
        admission: first_text(
            &[
                c.get("admission_at"),
                f.get("Tanggal Masuk"),
                f.get("Waktu Masuk"),
                f.get("Tanggal Dilayani"),
            ],
            true,
        ),
        discharge: first_text(&[c.get("discharge_at"), f.get("Tanggal Keluar")], true),
        diagnosis: first_text(
            &[
                c.get("diagnosis"),
                f.get("Diagnosa Tegak"),
                f.get("Diagnosa IGD"),
                f.get("Diagnosa"),
                f.get("Diagnosa Operasi"),
            ],
            true,
        ),
        dpjp: first_text(
            &[
                c.get("dpjp"),
                f.get("DPJP"),
                f.get("Dpjp"),
                f.get("Nama Dokter"),
                f.get("Dokter Umum"),
                f.get("Petugas"),
                f.get("Nama Terapis"),
                f.get("Nutrisionis"),
            ],
            true,
        ),
        los: first_text(
            &[
                c.get("los_days"),
                calc.get("Length of Stay"),
                calc.get("Lenght of Stay"),
                f.get("Length of Stay"),
                f.get("Lenght of Stay"),
            ],
            false,
        ),
        rawat_inap: core.map(|v| json_has(v, "discharge_at") || json_has(f, "Tanggal Keluar")),
    }
}

#[derive(Debug, serde::Serialize)]
pub struct EpisodeDiagnosisProjection {
    pub dob: Option<String>,
    pub diagnosis_documents: Vec<Option<String>>,
}

/// Contains private clinical fields. The caller must authorize and scope rows.
pub fn project_episode_diagnosis(core: &Value, subject: &Value) -> EpisodeDiagnosisProjection {
    let ff = core.get("form_fields").unwrap_or(&Value::Null);
    let fd = core.get("form_data").unwrap_or(&Value::Null);
    let dob = first_text(&[ff.get("Tanggal Lahir"), fd.get("Tanggal Lahir")], true)
        .and_then(|s| crate::encounter_trace::history_iso_day(&s).map(str::to_owned));
    let mut diagnosis_documents = vec![
        json_text(core.get("diagnosis")),
        json_text(subject.get("diagnosis")),
    ];
    for key in [
        "Diagnosa Tegak",
        "Diagnosa IGD",
        "Diagnosa Primer",
        "Diagnosa Utama",
        "Diagnosa",
        "Diagnosa Operasi",
        "Diagnosa Sekunder",
        "Diagnosis Sekunder",
        "Diagnosa Pasien",
        "Diagnosis Medis",
    ] {
        diagnosis_documents.push(json_text(ff.get(key)));
        diagnosis_documents.push(json_text(fd.get(key)));
    }
    EpisodeDiagnosisProjection {
        dob,
        diagnosis_documents,
    }
}

fn has_date_shape(s: &str, separator: u8, sizes: [std::ops::RangeInclusive<usize>; 3]) -> bool {
    let bytes = s.as_bytes();
    for start in 0..bytes.len() {
        let mut pos = start;
        let mut matched = true;
        for (part, range) in sizes.iter().enumerate() {
            let begin = pos;
            while pos < bytes.len() && bytes[pos].is_ascii_digit() && pos - begin < *range.end() {
                pos += 1;
            }
            if !range.contains(&(pos - begin)) {
                matched = false;
                break;
            }
            if part != 2 {
                if bytes.get(pos) != Some(&separator) {
                    matched = false;
                    break;
                }
                pos += 1;
            }
        }
        if matched {
            return true;
        }
    }
    false
}

/// Candidate port; reject date-like strings, preserve leading zeros.
pub fn normalize_no_rm(value: Option<&str>) -> Option<String> {
    let raw = value.unwrap_or_default();
    if raw.bytes().any(|b| b.is_ascii_alphabetic())
        || has_date_shape(raw, b'-', [4..=4, 1..=2, 1..=2])
        || has_date_shape(raw, b'/', [1..=2, 1..=2, 2..=4])
    {
        return None;
    }
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    match digits.len() {
        1..=6 => {
            let padded = format!("{digits:0>6}");
            Some(format!(
                "{}-{}-{}",
                &padded[..2],
                &padded[2..4],
                &padded[4..]
            ))
        }
        7..=12 => Some(digits),
        _ => None,
    }
}

/// Privacy-preserving candidate: non-integral counts are rejected rather than
/// potentially passing a rounded value across the small-cell threshold.
pub fn publication_safe_partition(rows: &Value) -> Value {
    let Some(items) = rows.as_array() else {
        return Value::Array(vec![]);
    };
    let mut positive = false;
    for item in items {
        let Some(count) = item.get("count").and_then(Value::as_u64) else {
            return Value::Array(vec![]);
        };
        if (1..=4).contains(&count) {
            return Value::Array(vec![]);
        }
        positive |= count > 0;
    }
    if positive {
        rows.clone()
    } else {
        Value::Array(vec![])
    }
}
