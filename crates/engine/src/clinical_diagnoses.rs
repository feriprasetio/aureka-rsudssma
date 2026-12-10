//! Clinical pathway candidate matching and diagnosis text splitting.
//! Neither a match nor a split establishes a confirmed diagnosis or eligibility.
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

fn words(s: &str) -> String {
    s.to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
fn phrase(hay: &str, needle: &str) -> bool {
    !needle.is_empty() && format!(" {hay} ").contains(&format!(" {needle} "))
}
static ICD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[A-Z][0-9]{2}(?:\.?[A-Z0-9]{1,4})?\b").unwrap());
pub fn clinical_pathway_candidate_match(
    code: &str,
    name: &str,
    icd10: &str,
    diagnosis: &str,
) -> Option<&'static str> {
    let w = words(diagnosis);
    if w.is_empty()
        || [
            "suspek",
            "suspect",
            "rule out",
            "r o",
            "dd",
            "d d",
            "diagnosis banding",
            "tidak ada",
            "bukan",
            "negatif",
            "riwayat",
        ]
        .iter()
        .any(|p| phrase(&w, p))
    {
        return None;
    }
    let upper = diagnosis.to_uppercase();
    let codes = icd10.to_uppercase();
    let actual: Vec<_> = ICD
        .find_iter(&upper)
        .map(|m| m.as_str().replace('.', ""))
        .collect();
    if ICD
        .find_iter(&codes)
        .map(|m| m.as_str().replace('.', ""))
        .any(|c| {
            actual
                .iter()
                .any(|d| d == &c || (c.len() == 3 && d.starts_with(&c)))
        })
    {
        return Some("possible_code_match");
    }
    if phrase(&w, &words(name)) {
        return Some("possible_name_match");
    }
    let aliases: &[&str] = match code {
        "mastektomi-c50-9" => &[
            "mastektomi",
            "mastectomy",
            "kanker payudara",
            "ca mammae",
            "ca mamae",
            "carcinoma mammae",
            "carcinoma payudara",
            "karsinoma payudara",
            "breast cancer",
        ],
        "histerektomi-z90-710-z90-711" => &["histerektomi", "hysterectomy"],
        "sectio-caesarea-elektif-o82-0" => &[
            "sectio caesarea elektif",
            "seksio sesarea elektif",
            "sectio cesarea elektif",
            "sc elektif",
            "elektif sc",
            "elective caesarean",
            "elective cesarean",
        ],
        "soft-tissue-tumor-d21-9" => &[
            "soft tissue tumor",
            "soft tissue tumour",
            "tumor jaringan lunak",
            "stt",
        ],
        "stroke-haemoragic-i61-9" => &[
            "stroke hemoragik",
            "stroke hemoragic",
            "stroke haemorrhagic",
            "stroke hemorrhagic",
            "stroke hemoragis",
            "stroke haemoragik",
            "stroke haemoragic",
            "perdarahan intraserebral",
            "intracerebral hemorrhage",
            "intracerebral haemorrhage",
        ],
        "stroke-ischemic-i63" => &[
            "stroke iskemik",
            "stroke ischemic",
            "stroke ischaemic",
            "stroke non hemoragik",
            "stroke non hemorrhagic",
            "stroke non haemorrhagic",
            "stroke infark",
            "infark serebral",
            "cerebral infarction",
            "snh",
        ],
        "dbd-warning-sign-a91" => &[
            "dbd",
            "demam berdarah dengue",
            "dengue hemorrhagic fever",
            "dengue haemorrhagic fever",
            "dhf",
        ],
        "asfiksia-bayi-baru-lahir-p21-9" => {
            let matched = ["asfiksia", "asphyxia"].iter().any(|a| {
                [
                    "ringan",
                    "sedang",
                    "neonatal",
                    "neonatus",
                    "bayi",
                    "lahir",
                    "perinatal",
                    "birth",
                ]
                .iter()
                .any(|b| phrase(&w, &format!("{a} {b}")))
            });
            return (matched && !phrase(&w, "berat") && !phrase(&w, "severe"))
                .then_some("possible_name_match");
        }
        _ => &[],
    };
    aliases
        .iter()
        .any(|p| phrase(&w, p))
        .then_some("possible_name_match")
}

static PRIVATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)[0-9]{6,}|(?:NIK|NO[. ]*RM|NOMOR REKAM MEDIS|MRN|TELP|TELEPON|EMAIL|NAMA PASIEN|ATAS NAMA|PASIEN BERNAMA)[\s:#=\-]|(?:^|[^\p{L}])(?:TN|NY|NN|BP|BAPAK|IBU)[.\s]").unwrap()
});
static UNCERTAIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[^\p{L}\p{N}])(?:ddx?|diagnosis banding|diagnosa banding|suspek|suspect(?:ed)?|r/o|rule out|kemungkinan|belum pasti|negatif|disangkal|tidak ada)(?:[^\p{L}\p{N}]|$)").unwrap()
});
static EXPAND_UNCERTAIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[^\p{L}\p{N}])(?:susp|suspek|suspect(?:ed)?|ddx?|rule out|r/o|observasi|obs)(?:[^\p{L}\p{N}]|$)").unwrap()
});
static PREFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:[0-9]{1,2}[.)]\s+|[-*]\s+|diagnos[ai]\s+(?:utama|sekunder|primer|tambahan)\s*:\s*)").unwrap()
});
static CONTINUATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:stage|stadium|grade|derajat|tipe|type|kelas|class|ec\.?|e/c|a/i|due to|akibat|dengan|without|tanpa|post|status post)(?:\s|$)").unwrap()
});
static AND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s+(?:dan|and)\s+").unwrap());

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosisTerm {
    pub term: String,
    pub review_required: bool,
}
fn safe_text(s: &str) -> bool {
    (2..=4000).contains(&s.chars().count())
        && s.trim_matches(' ').chars().count() >= 2
        && !PRIVATE.is_match(s)
}
fn emit(out: &mut Vec<DiagnosisTerm>, s: &str, uncertain: bool) {
    if (2..=120).contains(&s.chars().count()) && s.chars().any(char::is_alphabetic) {
        out.push(DiagnosisTerm {
            term: s.into(),
            review_required: uncertain || UNCERTAIN.is_match(s),
        });
    }
}
pub fn split_clinical_diagnoses(s: &str) -> Vec<DiagnosisTerm> {
    if !safe_text(s) {
        return vec![];
    }
    let uncertain = UNCERTAIN.is_match(s);
    let chars: Vec<_> = s.chars().collect();
    let mut depth = 0usize;
    let mut parts = Vec::new();
    let mut buf = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if matches!(c, '(' | '[') {
            depth += 1;
        }
        if matches!(c, ')' | ']') {
            depth = depth.saturating_sub(1);
        }
        let numeric = i > 0
            && chars[i - 1].is_ascii_digit()
            && chars.get(i + 1).is_some_and(char::is_ascii_digit);
        if depth == 0
            && (matches!(c, ';' | '\n' | '\r' | '•') || (matches!(c, ',' | '+') && !numeric))
        {
            if !buf.trim_matches(' ').is_empty() {
                parts.push(std::mem::take(&mut buf));
            } else {
                buf.clear();
            }
        } else {
            buf.push(c);
        }
    }
    parts.push(buf);
    let mut out = Vec::new();
    let mut hold = String::new();
    for p in parts {
        let clean = PREFIX.replace(&p, "");
        let part = clean.trim_matches(' ');
        if part.is_empty() {
            continue;
        }
        if !hold.is_empty() && CONTINUATION.is_match(part) {
            hold.push(' ');
            hold.push_str(part);
            continue;
        }
        emit(&mut out, &hold, uncertain);
        hold = part.to_owned();
    }
    emit(&mut out, &hold, uncertain);
    out
}

/// Expand conjunctions only if all pieces have explicit dictionary mappings and
/// the unsplit term does not already exist in the dictionary.
pub fn expand_clinical_diagnoses(
    terms: Vec<DiagnosisTerm>,
    exists: impl Fn(&str) -> bool,
    mapped: impl Fn(&str) -> bool,
) -> Vec<DiagnosisTerm> {
    let mut out = Vec::new();
    for mut row in terms {
        if !safe_text(&row.term) {
            continue;
        }
        let uncertain = EXPAND_UNCERTAIN.is_match(&row.term);
        if !row.review_required
            && !uncertain
            && !row.term.contains(['(', ')'])
            && !exists(&row.term)
        {
            let pieces: Vec<_> = AND.split(&row.term).map(|s| s.trim_matches(' ')).collect();
            if pieces.len() > 1 && pieces.iter().all(|p| safe_text(p) && mapped(p)) {
                out.extend(pieces.into_iter().map(|term| DiagnosisTerm {
                    term: term.into(),
                    review_required: false,
                }));
                continue;
            }
        }
        row.review_required |= uncertain;
        out.push(row);
    }
    out
}
