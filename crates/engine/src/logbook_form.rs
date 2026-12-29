//! Logbook fields and observations. A recorded answer is not a calculation decision.
//! The caller supplies an authorized, versioned profile and its unit layout.
use crate::{
    indicator::measurement_kind,
    quality_results::{categorical, stored_ratio},
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashSet, sync::LazyLock};
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Grain {
    PatientEpisode,
    Activity,
    Event,
    DailyMetric,
    ProviderDay,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Choice {
    pub key: String,
    pub label: String,
    pub answer: String,
    pub code: Option<i64>,
    pub source_only: bool,
    pub review_required: bool,
    pub source_label: String,
}

fn space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default().trim_matches(space)
}
fn normalize(v: &str) -> String {
    v.nfkc()
        .collect::<String>()
        .split(space)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn code(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| text(v).parse().ok())
}
fn master(p: &Value) -> impl Iterator<Item = &Value> {
    p["options_json"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|o| !text(&o["label"]).is_empty())
}
fn compatible(a: Option<i64>, b: Option<i64>) -> bool {
    a.is_none() || b.is_none() || a == b
}
static SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\(code[\s\u{feff}]*([0-9]+)\)$").unwrap());

pub fn choices(p: &Value, labels: &[String]) -> Vec<Choice> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (i, raw) in labels.iter().enumerate() {
        let label = raw.trim_matches(space);
        if label.is_empty() || !seen.insert(normalize(label)) {
            continue;
        }
        let suffix = SUFFIX.captures(label);
        let base = normalize(
            suffix
                .as_ref()
                .map_or(label, |s| &label[..s.get(0).unwrap().start()]),
        );
        let mut matches = master(p).filter(|o| {
            normalize(text(&o["label"])) == base
                && suffix.as_ref().is_none_or(|s| {
                    s[1].parse::<i64>()
                        .is_ok_and(|n| code(&o["code"]) == Some(n))
                })
        });
        let matched = matches.next().filter(|_| matches.next().is_none());
        out.push(Choice {
            key: format!("excel-{i}"),
            label: label.into(),
            answer: matched
                .and_then(|o| o["label"].as_str())
                .unwrap_or(label)
                .into(),
            code: matched.and_then(|o| code(&o["code"])),
            source_only: matched.is_none(),
            review_required: matched.is_none_or(|o| o["review_required"] == true),
            source_label: label.into(),
        });
    }
    for (i, o) in master(p).enumerate() {
        let Some(label) = o["label"].as_str() else {
            continue;
        };
        let c = code(&o["code"]);
        if out
            .iter()
            .any(|e| !e.source_only && e.answer == label && compatible(e.code, c))
        {
            continue;
        }
        out.push(Choice {
            key: format!("master-{i}"),
            label: label.into(),
            answer: label.into(),
            code: c,
            source_only: false,
            review_required: o["review_required"] == true,
            source_label: label.into(),
        });
    }
    out
}
pub fn selected(options: &[Choice], r: &Value) -> Option<usize> {
    let answer = text(&r["answer"]);
    if !answer.is_empty()
        && let Some(idx) = options.iter().position(|o| {
            o.answer == answer
                && compatible(o.code, code(&r["code"]))
                && o.source_only == (r["source_option"] == true)
        })
    {
        return Some(idx);
    }
    let source = text(if r["source_value"].is_null() {
        &r["source_label"]
    } else {
        &r["source_value"]
    });
    if source.is_empty() {
        return None;
    }
    options
        .iter()
        .position(|o| normalize(&o.source_label) == normalize(source))
}
fn quantitative(p: &Value) -> bool {
    matches!(
        measurement_kind(p),
        "ratio" | "visit" | "door" | "minutes" | "numeric"
    )
}
pub fn should_use_dropdown(p: &Value) -> bool {
    master(p).take(2).count() == 2 && (categorical(p) || !quantitative(p))
}
fn free_event(p: &Value) -> bool {
    p["schema_json"]["input_mode"] == "free_text_event"
}
pub fn show_choices(p: &Value, r: &Value, options: &[Choice]) -> bool {
    !free_event(p)
        && !stored_ratio(p, r)
        && (categorical(p) || should_use_dropdown(p) || (options.len() > 1 && !quantitative(p)))
}
pub fn initial(p: &Value) -> Value {
    if free_event(p) {
        return json!({"free_text":"","answer":"","code":null});
    }
    if categorical(p) {
        return json!({"answer":"","code":null});
    }
    match measurement_kind(p) {
        "ratio" => json!({"numerator":null,"denominator":null}),
        "occurrence" => json!({"occurrence":""}),
        "numeric" => json!({"value":null}),
        "minutes" => json!({"minutes":null}),
        "door" => json!({"start":"","end":"","minutes":null}),
        "visit" => json!({"time":"","answer":""}),
        _ => json!({"answer":""}),
    }
}
pub(super) fn clock(s: &str) -> bool {
    s.len() == 5
        && s.as_bytes()[2] == b':'
        && s.split(':')
            .all(|v| v.len() == 2 && v.bytes().all(|b| b.is_ascii_digit()))
        && &s[..2] < "24"
        && &s[3..] < "60"
}
fn number(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| text(v).parse().ok())
        .filter(|n| n.is_finite())
}
pub fn complete(p: &Value, r: &Value) -> bool {
    if free_event(p) {
        return r["code"] == 1 || (r["code"] == 3 && !text(&r["free_text"]).is_empty());
    }
    let c = code(&r["code"]);
    if r["code_only"] == true && matches!(c, Some(1..=3)) {
        return master(p).any(|o| code(&o["code"]) == c);
    }
    let answer = text(&r["answer"]);
    if !categorical(p) || stored_ratio(p, r) {
        match measurement_kind(p) {
            "ratio" => {
                return matches!((number(&r["numerator"]),number(&r["denominator"])),(Some(n),Some(d)) if d>0.0&&n>=0.0&&n<=d);
            }
            "visit" => return !answer.is_empty() && !text(&r["time"]).is_empty(),
            "door" => return clock(text(&r["start"])) && clock(text(&r["end"])),
            "numeric" => return number(&r["value"]).is_some(),
            "minutes" => return number(&r["minutes"]).is_some_and(|n| n >= 0.0),
            kind if master(p).next().is_none() => {
                return !text(
                    &r[if kind == "occurrence" {
                        "occurrence"
                    } else {
                        "answer"
                    }],
                )
                .is_empty();
            }
            _ => (),
        }
    }
    if answer.is_empty() {
        return false;
    }
    if r["source_option"] == true {
        return true;
    }
    let mut found = master(p).filter(|o| text(&o["label"]) == answer);
    found.next().is_some_and(|o| code(&o["code"]) == c) && found.next().is_none()
}

// JavaScript word boundaries are ASCII, including in an NFKC-normalized diagnosis.
static DX: LazyLock<Vec<(Regex, Regex)>> = LazyLock::new(|| {
    [
        (
            "sectio caesarea|seksio sesarea",
            r"sectio|seksio|caesarea|cesarea|\bsc\b",
        ),
        ("asfiksia neonatorum", "asfiksia|asphyxi"),
        ("tuberkulosis", r"tuberkulosis|\btbc?\b"),
        ("sirosis", "sirosis|cirrho"),
        (
            "ginjal tahap akhir",
            r"gagal ginjal|ginjal tahap akhir|\bpgta\b|\bckd\b|\besrd\b",
        ),
        (r"\bstemi\b", "stemi|infark miokard|myocardial infarction"),
        ("stroke", r"stroke|\bsnh\b|\bcva\b"),
        ("diabetes mellitus", r"diabet|\bdm\b"),
        ("carcinoma mammae", "mammae|payudara|breast cancer"),
        (
            "dbd|dhf|dengue|demam berdarah",
            r"\bdbd\b|\bdhf\b|\bdss\b|dengue|demam berdarah",
        ),
    ]
    .into_iter()
    .map(|(a, b)| {
        let compile = |s: &str| Regex::new(&s.replace(r"\b", r"(?-u:\b)")).unwrap();
        (compile(a), compile(b))
    })
    .collect()
});
pub fn applicable(indicator_type: &str, diagnosis: &str) -> bool {
    let category = indicator_type.to_lowercase();
    if !category.contains("audit medis") {
        return true;
    }
    let dx = diagnosis.nfkc().collect::<String>().to_lowercase();
    DX.iter()
        .find(|(a, _)| a.is_match(&category))
        .is_some_and(|(_, b)| b.is_match(&dx))
}

/// Extract trailing `(Code 1)` / `(Code 2)` / `(Code 3)` from an option label.
/// Options without a `(Code 1..3)` suffix return `None` and are excluded from the denominator.
pub fn extract_label_code(label: &str) -> Option<i64> {
    let trimmed = label.trim_matches(space);
    let caps = SUFFIX.captures(trimmed)?;
    let n = caps[1].parse::<i64>().ok()?;
    (1..=3).contains(&n).then_some(n)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CodedEvaluation {
    pub numerator: u64,
    pub denominator: u64,
    pub rate: Option<f64>,
    pub lower_is_better: bool,
    pub status: Option<&'static str>,
}

/// Evaluate coded answers matching Excel sheets `1..20`:
/// - Positive (`higher_is_better`, target `= 100%` or `>= X%`): numerator counts `Code 1`.
/// - Negative (`lower_is_better`, target `= 0%` or `<= X%`): numerator counts `Code 3`.
/// - Denominator counts only `Code 1` + `Code 2` + `Code 3` (options without Code are excluded).
/// - Status evaluates `"Terpenuhi"` / `"Tidak"` dynamically via `target_operator` (`=`, `>=`, `<=`).
pub fn evaluate_coded_answers(profile: &Value, answers: &[&str]) -> CodedEvaluation {
    let lower_is_better = crate::indicator::is_lower_is_better(profile);
    let target_code = if lower_is_better { 3 } else { 1 };
    let mut numerator = 0u64;
    let mut denominator = 0u64;
    for raw in answers {
        let label = raw.trim_matches(space);
        if label.is_empty() {
            continue;
        }
        let code_val = extract_label_code(label).or_else(|| {
            master(profile)
                .find(|o| normalize(text(&o["label"])) == normalize(label))
                .and_then(|o| code(&o["code"]))
                .filter(|c| (1..=3).contains(c))
        });
        if let Some(c) = code_val {
            denominator += 1;
            if c == target_code {
                numerator += 1;
            }
        }
    }
    let rate = (denominator > 0)
        .then(|| ((numerator as f64 / denominator as f64) * 10000.0).round() / 100.0);
    let status = crate::indicator::target_status(profile, rate);
    CodedEvaluation {
        numerator,
        denominator,
        rate,
        lower_is_better,
        status,
    }
}
