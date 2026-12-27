//! Deterministic HIPAA Safe Harbor (18 identifiers) & UU PDP Indonesia PHI Redaction Proxy.
//! Zero-regex pure byte/char scanner: zero ReDoS risk, zero `unwrap()`, and keeps
//! Cloudflare Worker WASM strictly below the 3,000,000-byte uncompressed limit.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedactionEntry {
    pub token: String,
    pub category: String,
    pub original_len: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhiRedactionResult {
    pub redacted_text: String,
    pub token_map: Vec<RedactionEntry>,
    pub redacted_count: usize,
    pub categories: Vec<String>,
}

fn is_word_boundary_before(s: &str, pos: usize) -> bool {
    if pos == 0 {
        return true;
    }
    s[..pos]
        .chars()
        .next_back()
        .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_')
}

fn is_word_boundary_after(s: &str, pos: usize) -> bool {
    if pos >= s.len() {
        return true;
    }
    s[pos..]
        .chars()
        .next()
        .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_')
}

fn match_ascii_ci<'a>(s: &'a str, start: usize, kw: &str) -> Option<&'a str> {
    let end = start.checked_add(kw.len())?;
    let slice = s.get(start..end)?;
    slice.eq_ignore_ascii_case(kw).then_some(slice)
}

fn skip_ws(s: &str, mut pos: usize) -> usize {
    while let Some(c) = s[pos..].chars().next() {
        if c == ' ' || c == '\t' {
            pos += c.len_utf8();
        } else {
            break;
        }
    }
    pos
}

fn match_labeled_name(s: &str, start: usize) -> Option<(usize, &str, usize)> {
    if !is_word_boundary_before(s, start) {
        return None;
    }
    const LABELS: &[&str] = &["identitas pasien", "nama pasien", "atas nama", "pasien"];
    let mut matched_label = None;
    for kw in LABELS {
        if let Some(lbl) = match_ascii_ci(s, start, kw) {
            matched_label = Some(lbl);
            break;
        }
    }
    let label = matched_label?;
    let mut pos = skip_ws(s, start + label.len());
    let sep = s[pos..].chars().next()?;
    if !matches!(sep, ':' | '=' | '-') {
        return None;
    }
    pos = skip_ws(s, pos + 1);
    let val_start = pos;
    let first = s[pos..].chars().next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let mut count = 0usize;
    while let Some(c) = s[pos..].chars().next() {
        if (c.is_ascii_alphabetic() || matches!(c, ' ' | '.' | '\'')) && count < 56 {
            pos += c.len_utf8();
            count += 1;
        } else {
            break;
        }
    }
    let raw_val = s[val_start..pos].trim();
    if raw_val.len() < 2
        || raw_val.eq_ignore_ascii_case("anonim")
        || raw_val.starts_with("[PASIEN_")
    {
        return None;
    }
    // Trim trailing spaces/dots from the match end
    let end = val_start + raw_val.len();
    Some((end, label, raw_val.chars().count()))
}

fn match_honorific_name(s: &str, start: usize) -> Option<usize> {
    if !is_word_boundary_before(s, start) {
        return None;
    }
    const PREFIXES: &[&str] = &["Sdri.", "Sdr.", "Tn.", "Ny.", "Nn.", "An.", "By."];
    let mut pref_len = None;
    for p in PREFIXES {
        if s[start..].starts_with(p) {
            pref_len = Some(p.len());
            break;
        }
    }
    let mut pos = skip_ws(s, start + pref_len?);
    let mut words = 0usize;
    let mut last_word_end = pos;
    while words < 4 {
        let w_start = pos;
        let Some(first) = s[pos..].chars().next() else {
            break;
        };
        if !first.is_ascii_uppercase() {
            break;
        }
        pos += first.len_utf8();
        while let Some(c) = s[pos..].chars().next() {
            if c.is_ascii_alphabetic() || matches!(c, '.' | '\'' | '-') {
                pos += c.len_utf8();
            } else {
                break;
            }
        }
        if pos == w_start {
            break;
        }
        words += 1;
        last_word_end = pos;
        let next_pos = skip_ws(s, pos);
        if next_pos == pos {
            break;
        }
        pos = next_pos;
    }
    (words >= 1).then_some(last_word_end)
}

fn match_mrn(s: &str, start: usize) -> Option<(usize, &str, usize)> {
    if !is_word_boundary_before(s, start) {
        return None;
    }
    const EXPLICIT: &[&str] = &[
        "nomor rekam medis",
        "rekam medis",
        "no. rm",
        "no rm",
        "no.rm",
        "norm",
        "mrn",
    ];
    let mut label: Option<&str> = None;
    let mut require_punct = false;
    for kw in EXPLICIT {
        if let Some(m) = match_ascii_ci(s, start, kw) {
            label = Some(m);
            break;
        }
    }
    if label.is_none()
        && let Some(m) = match_ascii_ci(s, start, "rm")
    {
        label = Some(m);
        require_punct = true;
    }
    let label = label?;
    let mut pos = skip_ws(s, start + label.len());
    let has_punct = s[pos..]
        .chars()
        .next()
        .is_some_and(|c| matches!(c, ':' | '=' | '#' | '-'));
    if require_punct && !has_punct {
        return None;
    }
    if has_punct {
        pos = skip_ws(s, pos + 1);
    } else if pos == start + label.len() {
        return None;
    }
    let val_start = pos;
    let mut digits = 0usize;
    let mut len = 0usize;
    while let Some(c) = s[pos..].chars().next() {
        if (c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '/')) && len < 20 {
            if c.is_ascii_digit() {
                digits += 1;
            }
            pos += c.len_utf8();
            len += 1;
        } else {
            break;
        }
    }
    let raw = s[val_start..pos].trim_end_matches(['.', '-', '/']);
    if raw.len() < 4 || digits < 3 {
        return None;
    }
    Some((val_start + raw.len(), label, raw.chars().count()))
}

fn match_nik(s: &str, start: usize) -> Option<usize> {
    if !is_word_boundary_before(s, start) {
        return None;
    }
    let mut pos = start;
    if let Some(m) = match_ascii_ci(s, start, "nik") {
        pos = skip_ws(s, start + m.len());
        if s[pos..]
            .chars()
            .next()
            .is_some_and(|c| matches!(c, ':' | '=' | '#' | '-'))
        {
            pos = skip_ws(s, pos + 1);
        }
    }
    let d_start = pos;
    while s.as_bytes().get(pos).is_some_and(u8::is_ascii_digit) {
        pos += 1;
    }
    let d_len = pos - d_start;
    if d_len == 16 && is_word_boundary_after(s, pos) {
        Some(pos)
    } else {
        None
    }
}

fn match_bpjs(s: &str, start: usize) -> Option<usize> {
    if !is_word_boundary_before(s, start) {
        return None;
    }
    const LABELS: &[&str] = &["no. jkn", "no jkn", "bpjs", "jkn"];
    let mut pos = None;
    for kw in LABELS {
        if let Some(m) = match_ascii_ci(s, start, kw) {
            pos = Some(start + m.len());
            break;
        }
    }
    let mut pos = skip_ws(s, pos?);
    if s[pos..]
        .chars()
        .next()
        .is_some_and(|c| matches!(c, ':' | '=' | '#' | '-'))
    {
        pos = skip_ws(s, pos + 1);
    }
    let d_start = pos;
    while s.as_bytes().get(pos).is_some_and(u8::is_ascii_digit) {
        pos += 1;
    }
    if pos - d_start == 13 && is_word_boundary_after(s, pos) {
        Some(pos)
    } else {
        None
    }
}

fn match_phone(s: &str, start: usize) -> Option<usize> {
    if !is_word_boundary_before(s, start) {
        return None;
    }
    let bytes = s.as_bytes();
    let rest = &s[start..];
    let prefix_len = if rest.starts_with("+628") {
        4
    } else if rest.starts_with("628") {
        3
    } else if rest.starts_with("08") {
        2
    } else {
        return None;
    };
    let next_digit = *bytes.get(start + prefix_len)?;
    if !(b'1'..=b'9').contains(&next_digit) {
        return None;
    }
    let mut pos = start + prefix_len;
    let mut digits = if rest.starts_with("+628") {
        3
    } else {
        prefix_len
    };
    let mut last_digit_end = pos;
    while let Some(&b) = bytes.get(pos) {
        if b.is_ascii_digit() {
            digits += 1;
            pos += 1;
            last_digit_end = pos;
            if digits > 15 {
                return None;
            }
        } else if matches!(b, b'-' | b' ') && pos - start < 18 {
            pos += 1;
        } else {
            break;
        }
    }
    if (10..=15).contains(&digits) && is_word_boundary_after(s, last_digit_end) {
        Some(last_digit_end)
    } else {
        None
    }
}

fn match_dob(s: &str, start: usize) -> Option<(usize, &str)> {
    if !is_word_boundary_before(s, start) {
        return None;
    }
    const LABELS: &[&str] = &["tanggal lahir", "tgl. lahir", "tgl lahir", "ttl", "dob"];
    let mut label = None;
    for kw in LABELS {
        if let Some(m) = match_ascii_ci(s, start, kw) {
            label = Some(m);
            break;
        }
    }
    let label = label?;
    let mut pos = skip_ws(s, start + label.len());
    if s[pos..]
        .chars()
        .next()
        .is_some_and(|c| matches!(c, ':' | '=' | '-'))
    {
        pos = skip_ws(s, pos + 1);
    }
    // Optional city name before comma (e.g. "Pontianak, 23/04/1988")
    let city_probe = pos;
    let mut city_len = 0usize;
    while let Some(c) = s[pos..].chars().next() {
        if (c.is_ascii_alphabetic() || c == ' ') && city_len < 22 {
            pos += c.len_utf8();
            city_len += 1;
        } else {
            break;
        }
    }
    if s[pos..].starts_with(',') {
        pos = skip_ws(s, pos + 1);
    } else {
        pos = city_probe;
    }
    let bytes = s.as_bytes();
    let mut p = pos;
    let d1 = p;
    while bytes.get(p).is_some_and(u8::is_ascii_digit) {
        p += 1;
    }
    if !(1..=4).contains(&(p - d1)) {
        return None;
    }
    let sep = *bytes.get(p)?;
    if !matches!(sep, b'/' | b'-' | b'.') {
        return None;
    }
    p += 1;
    let d2 = p;
    while bytes.get(p).is_some_and(u8::is_ascii_digit) {
        p += 1;
    }
    if !(1..=2).contains(&(p - d2)) || bytes.get(p) != Some(&sep) {
        return None;
    }
    p += 1;
    let d3 = p;
    while bytes.get(p).is_some_and(u8::is_ascii_digit) {
        p += 1;
    }
    if !(2..=4).contains(&(p - d3)) {
        return None;
    }
    Some((p, label))
}

fn match_email(s: &str, start: usize) -> Option<usize> {
    if !is_word_boundary_before(s, start) {
        return None;
    }
    let bytes = s.as_bytes();
    let mut pos = start;
    while let Some(&b) = bytes.get(pos) {
        if b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-') {
            pos += 1;
        } else {
            break;
        }
    }
    if pos == start || bytes.get(pos) != Some(&b'@') {
        return None;
    }
    pos += 1;
    let dom_start = pos;
    let mut last_dot = None;
    while let Some(&b) = bytes.get(pos) {
        if b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-') {
            if b == b'.' {
                last_dot = Some(pos);
            }
            pos += 1;
        } else {
            break;
        }
    }
    let dot = last_dot?;
    let tld_len = pos.saturating_sub(dot + 1);
    if dot > dom_start && tld_len >= 2 && bytes[dot + 1..pos].iter().all(u8::is_ascii_alphabetic) {
        Some(pos)
    } else {
        None
    }
}

fn match_address(s: &str, start: usize) -> Option<(usize, &str)> {
    if !is_word_boundary_before(s, start) {
        return None;
    }
    const LABELS: &[&str] = &["alamat pasien", "alamat"];
    let mut label = None;
    for kw in LABELS {
        if let Some(m) = match_ascii_ci(s, start, kw) {
            label = Some(m);
            break;
        }
    }
    let label = label?;
    let mut pos = skip_ws(s, start + label.len());
    let sep = s[pos..].chars().next()?;
    if !matches!(sep, ':' | '=' | '-') {
        return None;
    }
    pos = skip_ws(s, pos + 1);
    let val_start = pos;
    const ABBREVS: &[&str] = &[
        "jl.", "jln.", "no.", "rt.", "rw.", "gg.", "kec.", "kel.", "kab.",
    ];
    while pos < s.len() && pos - val_start < 120 {
        let mut matched_abbr = None;
        for ab in ABBREVS {
            if match_ascii_ci(s, pos, ab).is_some() {
                matched_abbr = Some(ab.len());
                break;
            }
        }
        if let Some(alen) = matched_abbr {
            pos += alen;
            continue;
        }
        let Some(c) = s[pos..].chars().next() else {
            break;
        };
        if matches!(c, '\n' | ';' | '.') {
            break;
        }
        pos += c.len_utf8();
    }
    let val = s[val_start..pos].trim();
    if val.len() < 4 {
        return None;
    }
    Some((val_start + val.len(), label))
}

/// Deterministically redact HIPAA 18 identifiers and Indonesian UU PDP patient identifiers
/// from free-text clinical notes, chat messages, or prompts before LLM/log egress.
pub fn redact_phi(input: &str) -> PhiRedactionResult {
    let mut out = String::with_capacity(input.len());
    let mut token_map = Vec::new();
    let mut cats = BTreeSet::new();
    let mut patient_counter: usize = 0;
    let mut pos = 0usize;

    while pos < input.len() {
        if let Some((end, label, orig_len)) = match_labeled_name(input, pos) {
            patient_counter += 1;
            let tok = format!("[PASIEN_{patient_counter}]");
            out.push_str(label);
            out.push_str(": ");
            out.push_str(&tok);
            token_map.push(RedactionEntry {
                token: tok,
                category: "patient_name".to_string(),
                original_len: orig_len,
            });
            cats.insert("patient_name".to_string());
            pos = end;
            continue;
        }
        if let Some(end) = match_honorific_name(input, pos) {
            patient_counter += 1;
            let tok = format!("[PASIEN_{patient_counter}]");
            out.push_str(&tok);
            token_map.push(RedactionEntry {
                token: tok,
                category: "patient_name".to_string(),
                original_len: input[pos..end].chars().count(),
            });
            cats.insert("patient_name".to_string());
            pos = end;
            continue;
        }
        if let Some((end, label, orig_len)) = match_mrn(input, pos) {
            out.push_str(label);
            out.push_str(": [RM_REDACTED]");
            token_map.push(RedactionEntry {
                token: "[RM_REDACTED]".to_string(),
                category: "mrn".to_string(),
                original_len: orig_len,
            });
            cats.insert("mrn".to_string());
            pos = end;
            continue;
        }
        if let Some(end) = match_nik(input, pos) {
            out.push_str("[NIK_REDACTED]");
            token_map.push(RedactionEntry {
                token: "[NIK_REDACTED]".to_string(),
                category: "nik".to_string(),
                original_len: end - pos,
            });
            cats.insert("nik".to_string());
            pos = end;
            continue;
        }
        if let Some(end) = match_bpjs(input, pos) {
            out.push_str("[BPJS_REDACTED]");
            token_map.push(RedactionEntry {
                token: "[BPJS_REDACTED]".to_string(),
                category: "bpjs".to_string(),
                original_len: end - pos,
            });
            cats.insert("bpjs".to_string());
            pos = end;
            continue;
        }
        if let Some(end) = match_phone(input, pos) {
            out.push_str("[PHONE_REDACTED]");
            token_map.push(RedactionEntry {
                token: "[PHONE_REDACTED]".to_string(),
                category: "phone".to_string(),
                original_len: end - pos,
            });
            cats.insert("phone".to_string());
            pos = end;
            continue;
        }
        if let Some((end, label)) = match_dob(input, pos) {
            out.push_str(label);
            out.push_str(": [DOB_REDACTED]");
            token_map.push(RedactionEntry {
                token: "[DOB_REDACTED]".to_string(),
                category: "dob".to_string(),
                original_len: end - pos,
            });
            cats.insert("dob".to_string());
            pos = end;
            continue;
        }
        if let Some(end) = match_email(input, pos) {
            out.push_str("[EMAIL_REDACTED]");
            token_map.push(RedactionEntry {
                token: "[EMAIL_REDACTED]".to_string(),
                category: "email".to_string(),
                original_len: end - pos,
            });
            cats.insert("email".to_string());
            pos = end;
            continue;
        }
        if let Some((end, label)) = match_address(input, pos) {
            out.push_str(label);
            out.push_str(": [ALAMAT_REDACTED]");
            token_map.push(RedactionEntry {
                token: "[ALAMAT_REDACTED]".to_string(),
                category: "address".to_string(),
                original_len: end - pos,
            });
            cats.insert("address".to_string());
            pos = end;
            continue;
        }
        if let Some(c) = input[pos..].chars().next() {
            out.push(c);
            pos += c.len_utf8();
        } else {
            break;
        }
    }

    let redacted_count = token_map.len();
    PhiRedactionResult {
        redacted_text: out,
        token_map,
        redacted_count,
        categories: cats.into_iter().collect(),
    }
}

/// Fast client-side PHI warning list for real-time Chat/Form guardrails.
pub fn detect_phi_warnings(input: &str) -> Vec<&'static str> {
    let res = redact_phi(input);
    let mut warnings = Vec::new();
    for cat in &res.categories {
        match cat.as_str() {
            "nik" => warnings.push("NIK 16 digit"),
            "mrn" => warnings.push("No. Rekam Medis (RM)"),
            "bpjs" => warnings.push("Nomor BPJS/JKN"),
            "phone" => warnings.push("Nomor HP"),
            "email" => warnings.push("Alamat Email"),
            "patient_name" => warnings.push("Nama Pasien"),
            "dob" => warnings.push("Tanggal Lahir"),
            "address" => warnings.push("Alamat Tempat Tinggal"),
            _ => {}
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_full_indonesian_clinical_phi_note() {
        let raw = "Nama Pasien: Ahmad Fauzi, No. RM: 00-45-98-12, NIK 6171012304880001, \
                   BPJS: 0001234567890, Tgl Lahir: 23/04/1988, HP +62812-3456-7890, \
                   Email: ahmad.fauzi@example.id, Alamat: Jl. Ahmad Yani No. 14 Pontianak. \
                   Diagnosis: I63.9 Stroke Iskemik Akut, TD 150/90 mmHg.";
        let res = redact_phi(raw);
        assert!(!res.redacted_text.contains("Ahmad Fauzi"));
        assert!(!res.redacted_text.contains("00-45-98-12"));
        assert!(!res.redacted_text.contains("6171012304880001"));
        assert!(!res.redacted_text.contains("0001234567890"));
        assert!(!res.redacted_text.contains("23/04/1988"));
        assert!(!res.redacted_text.contains("812-3456-7890"));
        assert!(!res.redacted_text.contains("ahmad.fauzi@example.id"));
        assert!(!res.redacted_text.contains("Jl. Ahmad Yani"));
        assert!(res.redacted_text.contains("I63.9 Stroke Iskemik Akut"));
        assert!(res.redacted_text.contains("TD 150/90 mmHg"));
        assert!(res.redacted_text.contains("[PASIEN_1]"));
        assert!(res.redacted_text.contains("[RM_REDACTED]"));
        assert!(res.redacted_text.contains("[NIK_REDACTED]"));
        assert!(res.redacted_text.contains("[BPJS_REDACTED]"));
        assert!(res.redacted_text.contains("[PHONE_REDACTED]"));
        assert!(res.redacted_text.contains("[EMAIL_REDACTED]"));
        assert!(res.redacted_text.contains("[DOB_REDACTED]"));
        assert!(res.redacted_text.contains("[ALAMAT_REDACTED]"));
        assert_eq!(res.redacted_count, 8);
    }

    #[test]
    fn redacts_multiple_honorific_patient_names_deterministically() {
        let raw = "Konsul Tn. Budi Hartono dan Ny. Siti Aminah terkait observasi demam.";
        let res = redact_phi(raw);
        assert_eq!(
            res.redacted_text,
            "Konsul [PASIEN_1] dan [PASIEN_2] terkait observasi demam."
        );
        assert_eq!(res.redacted_count, 2);
    }

    #[test]
    fn preserves_clean_aggregate_quality_question() {
        let raw =
            "Bagaimana tren capaian kepatuhan kebersihan tangan INM triwulan 1 tahun 2026 di IGD?";
        let res = redact_phi(raw);
        assert_eq!(res.redacted_text, raw);
        assert_eq!(res.redacted_count, 0);
        assert!(detect_phi_warnings(raw).is_empty());
    }

    #[test]
    fn detects_live_chat_phi_warnings() {
        let warnings = detect_phi_warnings("Tolong cek RM: 123456 dan NIK 6171010101900002");
        assert!(warnings.contains(&"No. Rekam Medis (RM)"));
        assert!(warnings.contains(&"NIK 16 digit"));
    }
}
