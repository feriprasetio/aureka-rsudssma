//! Candidate ports of immutable source PostgreSQL routines, catalog 2026-12-10.
//! No authorization, network or persistence. JSON numeric and locale parity are pending.
use serde_json::{Map, Value};

pub fn calculate_risk_score(likelihood: i32, impact: i32) -> Option<i32> {
    const MATRIX: [[i32; 5]; 5] = [
        [1, 3, 6, 12, 20], [2, 7, 11, 15, 21], [4, 9, 13, 18, 22],
        [5, 10, 16, 19, 24], [8, 14, 17, 23, 25],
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
    result: Option<&str>, decision: Option<&str>, note: Option<&str>,
    has_evidence: bool, has_output: bool, cycle_complete: bool,
) -> bool {
    matches!(result, Some("efektif" | "sebagian" | "tidak_efektif"))
        && matches!(decision, Some("ditutup" | "dilanjutkan"))
        && note.is_some_and(|s| s.trim_matches(' ').chars().count() >= 10)
        && (decision == Some("dilanjutkan")
            || (result == Some("efektif") && has_evidence && has_output && cycle_complete))
}

pub fn minutes_decisions_valid(value: &Value) -> bool {
    value.as_array().is_some_and(|rows| {
        (1..=50).contains(&rows.len()) && rows.iter().all(|row| {
            row.as_str().is_some_and(|s| (5..=2000).contains(&s.trim_matches(' ').chars().count()))
        })
    })
}

pub fn normalize_username(value: Option<&str>) -> Option<String> {
    let normalized: String = value.unwrap_or_default().trim_matches(' ')
        .chars().flat_map(char::to_lowercase)
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
        .collect();
    let normalized = normalized.trim_matches('.');
    (!normalized.is_empty()).then(|| normalized.to_owned())
}

pub fn realcost_canonical_candidate_state(
    identity_complete: Option<bool>, batch_keys: Option<i64>,
    patient_matches: Option<i64>, encounter_matches: Option<i64>,
) -> &'static str {
    if identity_complete != Some(true) { "identity_or_dates_missing" }
    else if batch_keys.is_some_and(|v| v != 1)
        || patient_matches.is_some_and(|v| v > 1)
        || encounter_matches.is_some_and(|v| v > 1) { "ambiguous" }
    else if patient_matches == Some(0) { "patient_not_indexed" }
    else if encounter_matches == Some(0) { "no_approved_encounter" }
    else if patient_matches == Some(1) && encounter_matches == Some(1) {
        "unique_approved_encounter_candidate"
    } else { "ambiguous" }
}

fn project(row: &Value, keys: &[(&str, &str)]) -> Value {
    Value::Object(keys.iter().map(|(out, input)| {
        ((*out).to_owned(), row.get(*input).cloned().unwrap_or(Value::Null))
    }).collect::<Map<String, Value>>())
}

pub fn indicator_review_snapshot(row: &Value) -> Value {
    project(row, &[
        ("version","version"), ("year","profile_year"), ("room_id","room_id"),
        ("title","title"), ("unit","unit_of_measure"), ("target_operator","target_operator"),
        ("target_value","target_value"), ("target_text","target_text"),
        ("numerator","numerator_definition"), ("denominator","denominator_definition"),
        ("grain","measurement_grain"), ("schema","schema_json"), ("options","options_json"),
    ])
}

pub fn spo_content_snapshot(row: &Value) -> Value {
    const KEYS: &[&str] = &["title","document_number","revision_number","page_count",
        "issue_date","approval_title","approval_name","approval_identifier","understanding",
        "purpose","policy","procedure_steps","related_units","flowchart","source_sha256"];
    Value::Object(KEYS.iter().map(|key| {
        ((*key).to_owned(), row.get(*key).cloned().unwrap_or(Value::Null))
    }).collect())
}

fn normalized_words(value: &str, ascii: bool) -> String {
    let mut out = String::new();
    let mut separator = false;
    for c in value.chars().flat_map(char::to_lowercase) {
        if if ascii { c.is_ascii_alphanumeric() } else { c.is_alphanumeric() } {
            if separator && !out.is_empty() { out.push(' '); }
            out.push(c);
            separator = false;
        } else { separator = true; }
    }
    out
}

pub fn nara_normalize_diagnosis(label: &str) -> Option<String> {
    let label = normalized_words(label, false);
    (!label.is_empty()).then_some(label)
}

pub fn quality_reconciliation_normalize_label(value: Option<&str>) -> String {
    let s = value.unwrap_or_default().trim_end_matches(char::is_whitespace);
    let mut content = s;
    if let Some(prefix) = s.strip_suffix(')') {
        if let Some((before, suffix)) = prefix.rsplit_once('(') {
            let lower = suffix.trim().to_ascii_lowercase();
            if lower.strip_prefix("code").is_some_and(|rest| {
                let rest = rest.trim();
                !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
            }) {
                content = before;
            }
        }
    }
    normalized_words(content, false)
}

fn phrase(words: &str, candidates: &[&str]) -> bool {
    let padded = format!(" {words} ");
    candidates.iter().any(|s| padded.contains(&format!(" {s} ")))
}

const ELECTIVE: &[&str] = &["sectio caesarea elektif", "seksio sesarea elektif",
    "sectio cesarea elektif", "sc elektif", "elektif sc",
    "elective caesarean", "elective cesarean"];

/// Candidate only: a positive match does not establish clinical eligibility.
pub fn clinical_pathway_procedure_match(
    template_code: &str, procedure: Option<&str>, cancelled: Option<&str>,
) -> bool {
    let cancelled = cancelled.unwrap_or_default().trim_matches(' ').to_lowercase();
    if !matches!(cancelled.as_str(), "" | "tidak" | "no" | "false" | "0" | "tidak batal") {
        return false;
    }
    let words = normalized_words(procedure.unwrap_or_default(), true);
    if phrase(&words, &["batal","cancel","cancelled","canceled","tidak jadi",
        "ditunda","bukan","riwayat","suspek"]) { return false; }
    match template_code {
        "mastektomi-c50-9" => phrase(&words, &["mastektomi","mastectomy"]),
        "histerektomi-z90-710-z90-711" => phrase(&words, &["histerektomi","hysterectomy"]),
        "sectio-caesarea-elektif-o82-0" => phrase(&words, ELECTIVE)
            && !phrase(&words, &["cito","emergency","darurat","emergensi"]),
        _ => false,
    }
}
