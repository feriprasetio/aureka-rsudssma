//! Deterministic SOAP-to-Clinical-Pathway auto-fill & compliance formula engine.
//! Pure Rust (no network, no external crates) so it runs identically in native
//! tests, Cloudflare Workers, and browser Leptos WASM.

use crate::clinical_pathway::{
    self as cp, Compliance, ComponentObservation, ComponentStatus, Eligibility, EpisodeObservation,
    PathwayInput, PathwayMetrics, ServiceObservation, ServiceStatus,
};
use crate::clinical_pathway_templates::{CP_TEMPLATES, CpItemTemplate, CpTemplate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoItemStatus {
    Compliant,
    NonCompliant,
    Pending,
    Excluded,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DiagnosisMatch {
    pub slug: String,
    pub code: String,
    pub title: String,
    pub icd10: String,
    pub score: u32,
    pub confidence_pct: u8,
    pub matched_cues: Vec<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct SoapTimeline {
    pub detected_dates: Vec<String>,
    pub detected_los_days: u8,
    pub day_texts: BTreeMap<u8, String>,
    pub global_text: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ItemCheckState {
    pub item_id: String,
    pub required: bool,
    pub checked_days: Vec<u8>,
    pub status: AutoItemStatus,
    pub confidence: u8,
    pub matched_terms: Vec<String>,
    pub variance_note: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SoapAutofillResult {
    pub template_slug: String,
    pub detected_los_days: u8,
    pub expected_los_days: u8,
    pub los_variance_days: i16,
    pub detected_dates: Vec<String>,
    pub items: Vec<ItemCheckState>,
    pub metrics: PathwayMetrics,
    pub auto_matched_count: usize,
    pub total_items: usize,
}

const NEGATION_CUES: &[&str] = &[
    "tidak dilakukan",
    "belum dilakukan",
    "ditunda",
    "menolak",
    "kontraindikasi",
    "batal dilakukan",
    "tidak diberikan",
];

const EXCLUSION_CUES: &[&str] = &[
    "tidak sesuai indikasi",
    "eksklusi klinis",
    "kontraindikasi absolut",
    "tidak diindikasikan",
];

/// Detect the most likely Clinical Pathway diagnosis from raw SOAP / CPPT text.
pub fn detect_diagnosis_candidates(soap_text: &str) -> Vec<DiagnosisMatch> {
    let lower = soap_text.to_ascii_lowercase();
    let mut results: Vec<DiagnosisMatch> = CP_TEMPLATES
        .iter()
        .filter_map(|tpl| {
            let mut score: u32 = 0;
            let mut matched = Vec::new();
            // Strong boost for ICD-10 prefix match (e.g. I63, I61, A91, C50, O82, D21, P21, Z90)
            let icd_prefix = tpl
                .icd10
                .split(|c: char| !c.is_ascii_alphanumeric())
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if icd_prefix.len() >= 3 && contains_token(&lower, &icd_prefix) {
                score += 40;
                matched.push(tpl.icd10.to_owned());
            }
            for kw in tpl.diagnosis_keywords {
                let hits = count_occurrences(&lower, kw);
                if hits > 0 {
                    score += 15 + (hits.min(5) as u32 * 3);
                    matched.push((*kw).to_owned());
                }
            }
            if score == 0 {
                return None;
            }
            let confidence_pct = (score.min(100)) as u8;
            Some(DiagnosisMatch {
                slug: tpl.slug.to_owned(),
                code: tpl.code.to_owned(),
                title: tpl.title.to_owned(),
                icd10: tpl.icd10.to_owned(),
                score,
                confidence_pct,
                matched_cues: matched,
            })
        })
        .collect();
    results.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.code.cmp(&b.code)));
    results
}

/// Segment SOAP / CPPT text into chronological hospital stay days (Hari ke-1..N).
/// Automatically filters out birth-date outliers (years far from the admission cluster).
pub fn segment_soap_days(soap_text: &str, max_days: u8) -> SoapTimeline {
    let mut raw_dates: Vec<(i32, u32, u32, String)> = Vec::new();
    for line in soap_text.lines() {
        for d in extract_dates_from_line(line) {
            raw_dates.push(d);
        }
    }

    // Determine admission year cluster (use the most frequent year >= 2015, or max year)
    let mut year_counts: BTreeMap<i32, usize> = BTreeMap::new();
    for (y, _, _, _) in &raw_dates {
        if *y >= 2015 && *y <= 2035 {
            *year_counts.entry(*y).or_insert(0) += 1;
        }
    }
    let anchor_year = year_counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(y, _)| y);

    let mut unique_dates: BTreeSet<(i32, u32, u32)> = BTreeSet::new();
    for (y, m, d, _) in &raw_dates {
        if let Some(anchor) = anchor_year
            && (*y - anchor).abs() <= 1
        {
            unique_dates.insert((*y, *m, *d));
        }
    }

    let ordered_dates: Vec<(i32, u32, u32)> = unique_dates.into_iter().collect();
    let detected_dates: Vec<String> = ordered_dates
        .iter()
        .map(|(y, m, d)| format!("{y:04}-{m:02}-{d:02}"))
        .collect();

    let mut date_to_day: BTreeMap<(i32, u32, u32), u8> = BTreeMap::new();
    for (idx, key) in ordered_dates.iter().enumerate() {
        let day_num = ((idx + 1).min(max_days as usize)) as u8;
        date_to_day.insert(*key, day_num);
    }

    let mut day_texts: BTreeMap<u8, String> = BTreeMap::new();
    let mut current_day: u8 = 1;
    let mut explicit_max_day: u8 = 0;

    for line in soap_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Check explicit "Hari ke-N" / "Hari rawat N" / "Day N" marker
        if let Some(d) = extract_explicit_day(trimmed, max_days) {
            current_day = d;
            explicit_max_day = explicit_max_day.max(d);
        } else {
            // Check date marker on this line
            for (y, m, d, _) in extract_dates_from_line(trimmed) {
                if let Some(&mapped) = date_to_day.get(&(y, m, d)) {
                    current_day = mapped;
                    break;
                }
            }
        }
        let entry = day_texts.entry(current_day).or_default();
        if !entry.is_empty() {
            entry.push('\n');
        }
        entry.push_str(trimmed);
    }

    let detected_los_days = if !detected_dates.is_empty() {
        (detected_dates.len().min(30)) as u8
    } else if explicit_max_day > 0 {
        explicit_max_day
    } else if !soap_text.trim().is_empty() {
        1
    } else {
        0
    };

    SoapTimeline {
        detected_dates,
        detected_los_days,
        day_texts,
        global_text: soap_text.to_owned(),
    }
}

/// Auto-fill a Clinical Pathway checklist from uploaded/pasted SOAP text.
pub fn autofill_from_soap(template: &CpTemplate, soap_text: &str) -> SoapAutofillResult {
    let timeline = segment_soap_days(soap_text, template.expected_los_days);
    let global_lower = soap_text.to_ascii_lowercase();
    let day_lowers: BTreeMap<u8, String> = timeline
        .day_texts
        .iter()
        .map(|(day, text)| (*day, text.to_ascii_lowercase()))
        .collect();

    let mut items = Vec::with_capacity(template.items.len());
    let mut auto_matched_count = 0usize;

    for tpl_item in template.items {
        let state = evaluate_item_against_soap(tpl_item, &day_lowers, &global_lower);
        if state.status == AutoItemStatus::Compliant {
            auto_matched_count += 1;
        }
        items.push(state);
    }

    let metrics = evaluate_checklist(template, &items);
    let los_variance_days = timeline.detected_los_days as i16 - template.expected_los_days as i16;

    SoapAutofillResult {
        template_slug: template.slug.to_owned(),
        detected_los_days: timeline.detected_los_days,
        expected_los_days: template.expected_los_days,
        los_variance_days,
        detected_dates: timeline.detected_dates,
        total_items: items.len(),
        auto_matched_count,
        items,
        metrics,
    }
}

/// Compute official AUREKA PathwayMetrics from the current checklist states.
pub fn evaluate_checklist(template: &CpTemplate, states: &[ItemCheckState]) -> PathwayMetrics {
    let mut ppa_obs = Vec::with_capacity(states.len());
    let mut comp_obs = Vec::with_capacity(states.len());

    let mut required_total = 0usize;
    let mut required_compliant = 0usize;
    let mut required_non_compliant = 0usize;

    for state in states {
        let svc_status = match state.status {
            AutoItemStatus::Compliant => ServiceStatus::Compliant,
            AutoItemStatus::NonCompliant => ServiceStatus::NonCompliant,
            AutoItemStatus::Pending => ServiceStatus::Pending,
            AutoItemStatus::Excluded => ServiceStatus::Excluded,
        };
        ppa_obs.push(ServiceObservation {
            status: svc_status,
            exclusion_validated: state.status == AutoItemStatus::Excluded,
        });

        let (comp_status, validated, excluded) = match state.status {
            AutoItemStatus::Compliant => (ComponentStatus::Complete, true, false),
            AutoItemStatus::NonCompliant => (ComponentStatus::Incomplete, true, false),
            AutoItemStatus::Pending => (ComponentStatus::Pending, false, false),
            AutoItemStatus::Excluded => (ComponentStatus::NotApplicable, true, true),
        };
        comp_obs.push(ComponentObservation {
            required: state.required,
            status: comp_status,
            validated,
            clinically_excluded: excluded,
            exclusion_validated: excluded,
        });

        if state.required && state.status != AutoItemStatus::Excluded {
            required_total += 1;
            match state.status {
                AutoItemStatus::Compliant => required_compliant += 1,
                AutoItemStatus::NonCompliant => required_non_compliant += 1,
                _ => {}
            }
        }
    }

    let episode_compliance = if required_total == 0 {
        Compliance::Pending
    } else if required_compliant * 100 >= required_total * 80 && required_non_compliant == 0 {
        Compliance::Compliant
    } else if required_compliant + required_non_compliant == 0 {
        Compliance::Pending
    } else {
        Compliance::NonCompliant
    };

    let _ = template;
    cp::calculate(&PathwayInput {
        ppa_service_observations: ppa_obs,
        required_components: comp_obs,
        patient_episodes: vec![EpisodeObservation {
            eligibility: Eligibility::Eligible,
            compliance: episode_compliance,
        }],
    })
}

fn evaluate_item_against_soap(
    item: &CpItemTemplate,
    day_lowers: &BTreeMap<u8, String>,
    global_lower: &str,
) -> ItemCheckState {
    if global_lower.trim().is_empty() {
        return ItemCheckState {
            item_id: item.id.to_owned(),
            required: item.required,
            checked_days: Vec::new(),
            status: AutoItemStatus::Pending,
            confidence: 0,
            matched_terms: Vec::new(),
            variance_note: String::new(),
        };
    }

    let mut checked_days = Vec::new();
    let mut matched_terms = Vec::new();
    let mut negated = false;
    let mut excluded = false;

    for (day, text) in day_lowers {
        let mut day_hits = Vec::new();
        for kw in item.keywords {
            if contains_keyword(text, kw) {
                day_hits.push((*kw).to_owned());
                if has_nearby_cue(text, kw, EXCLUSION_CUES) {
                    excluded = true;
                } else if has_nearby_cue(text, kw, NEGATION_CUES) {
                    negated = true;
                }
            }
        }
        if !day_hits.is_empty() {
            checked_days.push(*day);
            for h in day_hits {
                if !matched_terms.contains(&h) {
                    matched_terms.push(h);
                }
            }
        }
    }

    let (status, confidence, variance_note) = if excluded {
        (
            AutoItemStatus::Excluded,
            85,
            "Terdeteksi indikasi eksklusi klinis di SOAP".to_owned(),
        )
    } else if negated && checked_days.len() <= 1 {
        (
            AutoItemStatus::NonCompliant,
            75,
            "Terdeteksi catatan belum/tidak dilakukan di SOAP".to_owned(),
        )
    } else if !checked_days.is_empty() {
        let conf = (55 + (matched_terms.len().min(4) * 10) + (checked_days.len().min(3) * 5))
            .min(98) as u8;
        (AutoItemStatus::Compliant, conf, String::new())
    } else {
        (AutoItemStatus::Pending, 0, String::new())
    };

    ItemCheckState {
        item_id: item.id.to_owned(),
        required: item.required,
        checked_days,
        status,
        confidence,
        matched_terms: matched_terms.into_iter().take(4).collect(),
        variance_note,
    }
}

fn contains_token(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    haystack.contains(needle)
}

fn contains_keyword(haystack: &str, kw: &str) -> bool {
    if kw.len() <= 3 {
        // Short medical abbreviations (e.g. "hb", "td", "rr", "pt", "dl", "sc") require word boundaries
        for (idx, _) in haystack.match_indices(kw) {
            let before_ok = idx == 0
                || !haystack[..idx]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_alphanumeric());
            let after_idx = idx + kw.len();
            let after_ok = after_idx >= haystack.len()
                || !haystack[after_idx..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphanumeric());
            if before_ok && after_ok {
                return true;
            }
        }
        false
    } else {
        haystack.contains(kw)
    }
}

fn count_occurrences(haystack: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    haystack.matches(needle).count()
}

fn has_nearby_cue(text: &str, kw: &str, cues: &[&str]) -> bool {
    for (idx, _) in text.match_indices(kw) {
        let start = idx.saturating_sub(40);
        let end = (idx + kw.len() + 40).min(text.len());
        // Ensure valid UTF-8 char boundaries
        let start = floor_char_boundary(text, start);
        let end = ceil_char_boundary(text, end);
        let window = &text[start..end];
        if cues.iter().any(|cue| window.contains(cue)) {
            return true;
        }
    }
    false
}

fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn ceil_char_boundary(s: &str, mut idx: usize) -> usize {
    while idx < s.len() && !s.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

fn extract_explicit_day(line: &str, max_days: u8) -> Option<u8> {
    let lower = line.to_ascii_lowercase();
    for prefix in ["hari ke-", "hari ke ", "hari rawat ", "day ", "h-"] {
        if let Some(pos) = lower.find(prefix) {
            let rest = &lower[pos + prefix.len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<u8>()
                && n >= 1
            {
                return Some(n.min(max_days));
            }
        }
    }
    None
}

fn extract_dates_from_line(line: &str) -> Vec<(i32, u32, u32, String)> {
    let bytes = line.as_bytes();
    let mut found = Vec::new();
    let len = bytes.len();
    let mut i = 0;
    while i + 9 < len {
        // YYYY-MM-DD or YYYY/MM/DD
        if bytes[i].is_ascii_digit()
            && bytes[i + 1].is_ascii_digit()
            && bytes[i + 2].is_ascii_digit()
            && bytes[i + 3].is_ascii_digit()
            && (bytes[i + 4] == b'-' || bytes[i + 4] == b'/')
            && bytes[i + 5].is_ascii_digit()
            && bytes[i + 6].is_ascii_digit()
            && (bytes[i + 7] == b'-' || bytes[i + 7] == b'/')
            && bytes[i + 8].is_ascii_digit()
            && bytes[i + 9].is_ascii_digit()
        {
            let slice = &line[i..i + 10];
            if let (Ok(y), Ok(m), Ok(d)) = (
                slice[0..4].parse::<i32>(),
                slice[5..7].parse::<u32>(),
                slice[8..10].parse::<u32>(),
            ) && (1..=12).contains(&m)
                && (1..=31).contains(&d)
            {
                found.push((y, m, d, slice.to_owned()));
                i += 10;
                continue;
            }
        }
        // DD-MM-YYYY or DD/MM/YYYY
        if bytes[i].is_ascii_digit()
            && bytes[i + 1].is_ascii_digit()
            && (bytes[i + 2] == b'-' || bytes[i + 2] == b'/')
            && bytes[i + 3].is_ascii_digit()
            && bytes[i + 4].is_ascii_digit()
            && (bytes[i + 5] == b'-' || bytes[i + 5] == b'/')
            && bytes[i + 6].is_ascii_digit()
            && bytes[i + 7].is_ascii_digit()
            && bytes[i + 8].is_ascii_digit()
            && bytes[i + 9].is_ascii_digit()
        {
            let slice = &line[i..i + 10];
            if let (Ok(d), Ok(m), Ok(y)) = (
                slice[0..2].parse::<u32>(),
                slice[3..5].parse::<u32>(),
                slice[6..10].parse::<i32>(),
            ) && (1..=12).contains(&m)
                && (1..=31).contains(&d)
            {
                found.push((y, m, d, slice.to_owned()));
                i += 10;
                continue;
            }
        }
        i += 1;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clinical_pathway_templates::find_template;

    #[test]
    fn detects_stroke_ischemic_and_autofills_days_from_synthetic_soap() {
        let synthetic_soap = "\
Tanggal Lahir: 01-07-1955
2026-08-22 Dokter IGD: Asesmen awal medis. S: Lemah anggota gerak kanan. O: GCS 15, TD: 160/90, Nadi 84, SpO2 98%. A: Stroke Iskemik (I63). P: Head CT Scan tanpa kontras, Darah Rutin, GDS, Elektrolit, EKG, IVFD NaCl 0.9%, Aspilet 160mg, Citicolin 2x500mg, Atorvastatin 20mg.
2026-08-23 Dokter Spesialis Neurologi (Sp.N): Visite perkembangan harian. NIHSS 6. Lanjut Aspilet, Citicolin, Atorvastatin, Amlodipin 10mg. Konsul Gizi diet rendah garam.
2026-08-24 Fisioterapis: Latihan mobilisasi bertahap dan ROM pasif. Perawat: Monitoring TTV dan risiko jatuh Morse. Edukasi keluarga persiapan discharge.";

        let candidates = detect_diagnosis_candidates(synthetic_soap);
        assert!(!candidates.is_empty());
        assert_eq!(candidates[0].slug, "stroke-ischemic");

        let tpl = find_template("stroke-ischemic").expect("stroke-ischemic template exists");
        let res = autofill_from_soap(tpl, synthetic_soap);
        // Birth date 1955 must be filtered out; only 3 admission dates counted
        assert_eq!(res.detected_los_days, 3);
        assert_eq!(res.detected_dates.len(), 3);
        assert!(res.auto_matched_count >= 15);
        assert!(res.metrics.official_inm_ppa.rate.numerator >= 15);
    }

    #[test]
    fn detects_dbd_warning_sign_from_synthetic_soap() {
        let synthetic_soap = "\
Hari ke-1: S: Demam 4 hari, nyeri ulu hati. O: Trombosit 65.000, Hematokrit 48%, NS1 positif. A: DBD dengan Warning Sign (A91). P: Infus RL, cek darah rutin serial, Paracetamol.";
        let candidates = detect_diagnosis_candidates(synthetic_soap);
        assert_eq!(candidates[0].slug, "dbd");
        let tpl = find_template("dbd").expect("dbd template exists");
        let res = autofill_from_soap(tpl, synthetic_soap);
        assert_eq!(res.detected_los_days, 1);
        assert!(res.auto_matched_count >= 5);
    }

    #[test]
    fn respects_negation_and_exclusion_cues() {
        let synthetic_soap = "\
Hari ke-1: Head CT Scan tidak dilakukan karena alat dalam perbaikan. Fisioterapi: kontraindikasi absolut karena hemodinamik tidak stabil.";
        let tpl = find_template("stroke-ischemic").expect("stroke-ischemic template exists");
        let res = autofill_from_soap(tpl, synthetic_soap);
        let has_non_compliant = res
            .items
            .iter()
            .any(|i| i.status == AutoItemStatus::NonCompliant);
        let has_excluded = res
            .items
            .iter()
            .any(|i| i.status == AutoItemStatus::Excluded);
        assert!(has_non_compliant);
        assert!(has_excluded);
    }

    #[test]
    fn supports_legacy_stroke_slug_alias() {
        assert_eq!(
            find_template("stroke").map(|t| t.slug),
            Some("stroke-ischemic")
        );
    }
}
