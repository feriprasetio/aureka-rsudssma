//! Deterministic SOAP-to-Clinical-Pathway Mapper for eMesys RSUD SSMA.
//!
//! Pure Rust (`#![forbid(unsafe_code)]`, zero external crates beyond `serde`),
//! running identically in native unit tests, Cloudflare Workers, and Leptos WASM.
//!
//! Capabilities:
//! 1. Mandatory PII Redaction (Nama Pasien -> "Pasien Anonim", No. RM, Tgl Lahir, NIK, Alamat, No. HP).
//! 2. Chronological Segmentation of eMesys headers (`DD MMM YYYY, HH:MM`, optional `SBAR` & `Terverifikasi Oleh : ...`)
//!    with inpatient stay day indexing `H1..HN`.
//! 3. 4-Archetype Clinical Classification (Perawat/Bidan SOAP, Dokter Umum/Spesialis, SBAR, ADIME Gizi).
//! 4. BAGIAN A–D Mapping (Dokter, Profesi Visitasi, Perawat/Bidan & Penunjang, Ringkasan Inklusi + >=85% Terisi + 100% Patuh + Variasi).
//! 5. Smart Negation Filter (`STOP`/`(-)` -> Tidak Terlaksana, `TUNDA` -> Tertunda/Variasi,
//!    clinical exception `tunda antihipertensi` -> Instruksi Klinis Terlaksana / Justifikasi Variasi,
//!    and `PLAN`-only items are never marked Terlaksana without `TERAPI`/`O`/penunjang evidence).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoapArchetype {
    PerawatBidanSoap,
    Dokter,
    Sbar,
    AdimeGizi,
}

impl SoapArchetype {
    pub fn label(self) -> &'static str {
        match self {
            Self::PerawatBidanSoap => "Perawat/Bidan SOAP",
            Self::Dokter => "Dokter Umum/Spesialis",
            Self::Sbar => "SBAR",
            Self::AdimeGizi => "ADIME Gizi",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MappingStatus {
    Terlaksana,
    InstruksiKlinisTerlaksana,
    TertundaVariasi,
    TidakTerlaksana,
    RencanaBelumBukti,
}

impl MappingStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Terlaksana => "Terlaksana",
            Self::InstruksiKlinisTerlaksana => "Instruksi Klinis Terlaksana (Justifikasi Variasi)",
            Self::TertundaVariasi => "Tertunda / Variasi",
            Self::TidakTerlaksana => "Tidak Terlaksana",
            Self::RencanaBelumBukti => "Rencana (Belum Ada Bukti Pelaksanaan)",
        }
    }

    pub fn is_filled(self) -> bool {
        !matches!(self, Self::RencanaBelumBukti)
    }

    pub fn is_compliant(self) -> bool {
        matches!(self, Self::Terlaksana | Self::InstruksiKlinisTerlaksana)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct RedactionSummary {
    pub nama_pasien_redacted: usize,
    pub mrn_redacted: usize,
    pub dob_redacted: usize,
    pub nik_redacted: usize,
    pub alamat_redacted: usize,
    pub phone_redacted: usize,
    pub anonymized_patient_label: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SoapSegment {
    pub day_index: u16,
    pub day_code: String,
    pub date_iso: String,
    pub time_hhmm: String,
    pub is_sbar_tagged: bool,
    pub verified_by: Option<String>,
    pub archetype: SoapArchetype,
    pub structured_nursing_axes: Vec<String>,
    pub has_terapi_or_objective_evidence: bool,
    pub body: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CpMappedItem {
    pub bagian: String,
    pub category: String,
    pub day_code: String,
    pub day_index: u16,
    pub item_label: String,
    pub status: MappingStatus,
    pub evidence: String,
    pub negation_trigger: Option<String>,
    pub variation_note: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CpVariation {
    pub day_code: String,
    pub bagian: String,
    pub item_label: String,
    pub status: MappingStatus,
    pub reason: String,
    pub justified_clinical_exception: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BagianDSummary {
    pub included: bool,
    pub detected_diagnosis: String,
    pub day_count: u16,
    pub total_items: usize,
    pub filled_items: usize,
    pub compliant_items: usize,
    pub cp_fill_pct: f64,
    pub meets_fill_standard_85: bool,
    pub compliance_pct: f64,
    pub meets_compliance_standard_100: bool,
    pub variations: Vec<CpVariation>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SoapCpMapResult {
    pub redacted_soap: String,
    pub redaction: RedactionSummary,
    pub segments: Vec<SoapSegment>,
    pub archetype_counts: BTreeMap<String, usize>,
    pub bagian_a: Vec<CpMappedItem>,
    pub bagian_b: Vec<CpMappedItem>,
    pub bagian_c: Vec<CpMappedItem>,
    pub bagian_d: BagianDSummary,
}

/// Mandatory PII Redaction before any clinical pathway mapping or persistence.
pub fn redact_pii(raw: &str) -> (String, RedactionSummary) {
    let mut summary = RedactionSummary {
        anonymized_patient_label: "Pasien Anonim".to_string(),
        ..RedactionSummary::default()
    };
    let mut out_lines: Vec<String> = Vec::new();

    for line in raw.lines() {
        let mut current = line.to_string();
        let lower = current.to_ascii_lowercase();

        if let Some(prefix_len) = match_labeled_prefix(
            &lower,
            &[
                "nama pasien",
                "nama lengkap pasien",
                "pasien :",
                "pasien:",
                "nama :",
                "nama:",
            ],
        ) {
            let prefix = &current[..prefix_len];
            current = format!("{prefix} Pasien Anonim");
            summary.nama_pasien_redacted += 1;
        } else if let Some(prefix_len) = match_labeled_prefix(
            &lower,
            &[
                "no. rm",
                "no rm",
                "no. rekam medis",
                "nomor rekam medis",
                "no.rekam medis",
                "mrn",
                "rm :",
                "rm:",
            ],
        ) {
            let prefix = &current[..prefix_len];
            current = format!("{prefix} [REDACTED-RM]");
            summary.mrn_redacted += 1;
        } else if let Some(prefix_len) = match_labeled_prefix(
            &lower,
            &[
                "tgl lahir",
                "tgl. lahir",
                "tanggal lahir",
                "ttl",
                "tempat/tgl lahir",
                "dob",
            ],
        ) {
            let prefix = &current[..prefix_len];
            current = format!("{prefix} [REDACTED-DOB]");
            summary.dob_redacted += 1;
        } else if let Some(prefix_len) = match_labeled_prefix(&lower, &["nik", "no. ktp", "no ktp"])
        {
            let prefix = &current[..prefix_len];
            current = format!("{prefix} [REDACTED-NIK]");
            summary.nik_redacted += 1;
        } else if let Some(prefix_len) =
            match_labeled_prefix(&lower, &["alamat pasien", "alamat :", "alamat:"])
        {
            let prefix = &current[..prefix_len];
            current = format!("{prefix} [REDACTED-ALAMAT]");
            summary.alamat_redacted += 1;
        } else if let Some(prefix_len) = match_labeled_prefix(
            &lower,
            &[
                "no. hp", "no hp", "no. telp", "no telp", "telepon", "whatsapp", "hp :", "hp:",
            ],
        ) {
            let prefix = &current[..prefix_len];
            current = format!("{prefix} [REDACTED-HP]");
            summary.phone_redacted += 1;
        } else {
            // Inline redaction for standalone 16-digit NIK and Indonesian mobile phone numbers (08xx / +628xx)
            let (after_nik, nik_hits) = redact_inline_digit_runs(&current, 16, "[REDACTED-NIK]");
            summary.nik_redacted += nik_hits;
            let (after_phone, phone_hits) = redact_inline_phones(&after_nik);
            summary.phone_redacted += phone_hits;
            current = after_phone;

            // Inline patient honorific pattern ("Tn. Budi", "Ny. Siti", "An. Dani", "By. Ny. X")
            let (after_hon, hon_hits) = redact_inline_patient_honorifics(&current);
            summary.nama_pasien_redacted += hon_hits;
            current = after_hon;
        }

        out_lines.push(current);
    }

    (out_lines.join("\n"), summary)
}

fn match_labeled_prefix(lower_line: &str, labels: &[&str]) -> Option<usize> {
    let trimmed_start = lower_line.len() - lower_line.trim_start().len();
    let rest = &lower_line[trimmed_start..];
    for label in labels {
        if let Some(after) = rest.strip_prefix(label) {
            // Require colon separator (or label itself ends with ':')
            if label.ends_with(':') {
                return Some(trimmed_start + label.len());
            }
            let ws_len = after.len() - after.trim_start().len();
            if after[ws_len..].starts_with(':') {
                return Some(trimmed_start + label.len() + ws_len + 1);
            }
        }
    }
    None
}

fn redact_inline_digit_runs(line: &str, exact_digits: usize, token: &str) -> (String, usize) {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    let mut hits = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            let len = i - start;
            if len == exact_digits {
                out.push_str(token);
                hits += 1;
            } else {
                for ch in &chars[start..i] {
                    out.push(*ch);
                }
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    (out, hits)
}

fn redact_inline_phones(line: &str) -> (String, usize) {
    let mut out = String::with_capacity(line.len());
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut hits = 0;
    while i < bytes.len() {
        let starts_id_mobile = (bytes[i..].starts_with(b"+628")
            || bytes[i..].starts_with(b"628")
            || bytes[i..].starts_with(b"08"))
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric());
        if starts_id_mobile {
            let mut j = i;
            let mut digits = 0usize;
            while j < bytes.len()
                && (bytes[j].is_ascii_digit() || matches!(bytes[j], b'+' | b'-' | b' '))
            {
                if bytes[j].is_ascii_digit() {
                    digits += 1;
                }
                j += 1;
            }
            if (10..=15).contains(&digits) {
                while j > i && bytes[j - 1] == b' ' {
                    j -= 1;
                }
                out.push_str("[REDACTED-HP]");
                hits += 1;
                i = j;
                continue;
            }
        }
        let ch = line[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    (out, hits)
}

fn redact_inline_patient_honorifics(line: &str) -> (String, usize) {
    let mut current = line.to_string();
    let mut hits = 0;
    for prefix in ["Tn. ", "Ny. ", "Nn. ", "An. ", "By. ", "Sdr. ", "Sdri. "] {
        let mut search_from = 0usize;
        while let Some(rel) = current[search_from..].find(prefix) {
            let abs = search_from + rel;
            let name_start = abs + prefix.len();
            let mut name_end = name_start;
            let mut words = 0usize;
            for part in current[name_start..].split_inclusive(' ') {
                let clean = part.trim_end_matches(|c: char| !c.is_alphabetic());
                let starts_upper = clean.chars().next().is_some_and(|c| c.is_uppercase());
                if !clean.is_empty() && starts_upper && words < 3 {
                    name_end += part.len();
                    words += 1;
                    if part.contains([',', ';', '.', '(', ')', ':']) {
                        break;
                    }
                } else {
                    break;
                }
            }
            if words > 0 {
                let trailing_space = current[name_start..name_end].ends_with(' ');
                let replacement = if trailing_space {
                    "Pasien Anonim "
                } else {
                    "Pasien Anonim"
                };
                current.replace_range(abs..name_end, replacement);
                hits += 1;
                search_from = abs + replacement.len();
            } else {
                search_from = name_start;
            }
        }
    }
    (current, hits)
}

/// Parse Indonesian or English 3-letter month names to 1..=12.
fn parse_month_abbrev(raw: &str) -> Option<u32> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "jan" | "januari" | "january" => Some(1),
        "feb" | "februari" | "february" => Some(2),
        "mar" | "maret" | "march" => Some(3),
        "apr" | "april" => Some(4),
        "mei" | "may" => Some(5),
        "jun" | "juni" | "june" => Some(6),
        "jul" | "juli" | "july" => Some(7),
        "agt" | "agu" | "aug" | "agustus" | "august" => Some(8),
        "sep" | "sept" | "september" => Some(9),
        "okt" | "oct" | "oktober" | "october" => Some(10),
        "nov" | "november" => Some(11),
        "des" | "dec" | "desember" | "december" => Some(12),
        _ => None,
    }
}

/// Convert Gregorian date (y, m, d) to Julian Day Number for exact inpatient stay day math.
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + u64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

#[derive(Clone, Debug)]
struct ParsedHeader {
    year: i32,
    month: u32,
    day: u32,
    time_hhmm: String,
    is_sbar: bool,
    verified_by: Option<String>,
}

/// Detect eMesys SOAP timestamp header `DD MMM YYYY, HH:MM` (with optional `SBAR` & `Terverifikasi Oleh : ...`).
fn parse_emesys_header(line: &str) -> Option<ParsedHeader> {
    let trimmed = line.trim();
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.len() < 4 {
        return None;
    }

    // Look for `DD MMM YYYY,` or `DD MMM YYYY` followed by `HH:MM` anywhere near start of line
    for idx in 0..tokens.len().saturating_sub(3).min(4) {
        let day_ok = tokens[idx]
            .parse::<u32>()
            .ok()
            .filter(|d| (1..=31).contains(d));
        let month_ok = parse_month_abbrev(tokens[idx + 1]);
        let year_str = tokens[idx + 2].trim_end_matches([',', ';']);
        let year_ok = year_str
            .parse::<i32>()
            .ok()
            .filter(|y| (2015..=2040).contains(y));
        let time_raw = tokens[idx + 3].trim_end_matches([',', ';', '|', '-']);
        let time_ok = parse_hhmm(time_raw);

        if let (Some(day), Some(month), Some(year), Some(time_hhmm)) =
            (day_ok, month_ok, year_ok, time_ok)
        {
            let lower = trimmed.to_ascii_lowercase();
            let is_sbar = lower.contains("sbar");
            let verified_by = extract_verified_by(trimmed);
            return Some(ParsedHeader {
                year,
                month,
                day,
                time_hhmm,
                is_sbar,
                verified_by,
            });
        }
    }
    None
}

fn parse_hhmm(raw: &str) -> Option<String> {
    let (hh_s, mm_s) = raw.split_once(':')?;
    let mm_clean = mm_s.get(..2)?;
    let hh = hh_s.parse::<u32>().ok()?;
    let mm = mm_clean.parse::<u32>().ok()?;
    if hh <= 23 && mm <= 59 {
        Some(format!("{hh:02}:{mm:02}"))
    } else {
        None
    }
}

fn extract_verified_by(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    for needle in [
        "terverifikasi oleh :",
        "terverifikasi oleh:",
        "diverifikasi oleh :",
        "diverifikasi oleh:",
    ] {
        if let Some(pos) = lower.find(needle) {
            let after = text[pos + needle.len()..].trim();
            let first_line = after.lines().next().unwrap_or("").trim();
            if !first_line.is_empty() {
                return Some(first_line.to_string());
            }
        }
    }
    None
}

/// Classify a segmented SOAP block into one of the 4 clinical archetypes.
pub fn classify_archetype(
    body: &str,
    verified_by: Option<&str>,
    header_sbar: bool,
) -> (SoapArchetype, Vec<String>) {
    let combined = match verified_by {
        Some(v) => format!("{body}\n{v}"),
        None => body.to_string(),
    };
    let lower = combined.to_ascii_lowercase();

    // Detect structured nursing O axes A..I
    let nursing_axes = detect_nursing_axes(body);

    // 1. SBAR explicit tag or structured S/B/A/R
    let has_sbar_fields = lower.contains("situation")
        && lower.contains("background")
        && (lower.contains("recommendation") || lower.contains("rekomendasi"));
    if header_sbar
        || lower.contains("[sbar]")
        || lower.starts_with("sbar")
        || has_sbar_fields
        || (contains_word(&lower, "sbar") && !lower.contains("adime"))
    {
        return (SoapArchetype::Sbar, nursing_axes);
    }

    // 2. ADIME Gizi (Nutrisionis / Dietisien)
    let is_gizi = [
        "s.tr.gz",
        "s.gz",
        "a.md.gz",
        "nutrisionis",
        "dietisien",
        "adime",
        "ni-",
        "nc-",
        "nb-",
        "idnt",
        "asuhan gizi",
        "intervensi gizi",
    ]
    .iter()
    .any(|kw| lower.contains(kw));
    if is_gizi {
        return (SoapArchetype::AdimeGizi, nursing_axes);
    }

    // 3. Perawat / Bidan SOAP (structured O A-I, INPUT/OUTPUT/BC, EWS, Resiko Jatuh, SDKI/SLKI/SIKI)
    let mut nurse_score = 0u32;
    if nursing_axes.len() >= 3 {
        nurse_score += 3;
    }
    for kw in [
        "input/output",
        "input / output",
        "balance cairan",
        "bc :",
        "bc:",
        "ews",
        "resiko jatuh",
        "risiko jatuh",
        "sdki",
        "slki",
        "siki",
        "ns.",
        "s.kep",
        "a.md.kep",
        "a.md.keb",
        "bidan",
        "perawat",
    ] {
        if lower.contains(kw) {
            nurse_score += 2;
        }
    }
    if has_nursing_taxonomy_code(&combined) {
        nurse_score += 3;
    }

    // 4. Dokter Umum / Spesialis
    let mut doctor_score = 0u32;
    for kw in [
        "sp.n", "sp.pd", "sp.jp(k)", "sp.jp", "sp.an", "sp.p", "sp.b", "sp.og", "sp.a", "sp.s",
        "sp.kfr", "sp.rad", "sp.pk", "raber", "blpl", "dpjp", "dr.", "dokter",
    ] {
        if lower.contains(kw) {
            doctor_score += 2;
        }
    }

    if nurse_score >= doctor_score && nurse_score > 0 {
        (SoapArchetype::PerawatBidanSoap, nursing_axes)
    } else if doctor_score > 0 {
        (SoapArchetype::Dokter, nursing_axes)
    } else if !nursing_axes.is_empty() {
        (SoapArchetype::PerawatBidanSoap, nursing_axes)
    } else {
        (SoapArchetype::Dokter, nursing_axes)
    }
}

fn detect_nursing_axes(body: &str) -> Vec<String> {
    let mut found = BTreeSet::new();
    for line in body.lines() {
        let trimmed = line.trim();
        let bytes = trimmed.as_bytes();
        let is_axis = (bytes.len() >= 2
            && (b'A'..=b'I').contains(&bytes[0])
            && matches!(bytes[1], b':' | b'.' | b')'))
            || (bytes.len() >= 3
                && (b'A'..=b'I').contains(&bytes[0])
                && bytes[1] == b' '
                && bytes[2] == b':');
        if is_axis {
            found.insert((bytes[0] as char).to_string());
        }
    }
    found.into_iter().collect()
}

fn has_nursing_taxonomy_code(text: &str) -> bool {
    // SDKI D.xxxx, SLKI L.xxxxx, SIKI I.xxxx
    let bytes = text.as_bytes();
    for i in 0..bytes.len().saturating_sub(5) {
        if matches!(bytes[i], b'D' | b'L' | b'I')
            && bytes[i + 1] == b'.'
            && bytes[i + 2].is_ascii_digit()
            && bytes[i + 3].is_ascii_digit()
            && bytes[i + 4].is_ascii_digit()
            && bytes[i + 5].is_ascii_digit()
        {
            return true;
        }
    }
    false
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    if nb.is_empty() || nb.len() > hb.len() {
        return false;
    }
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let left_ok = abs == 0 || !hb[abs - 1].is_ascii_alphanumeric();
        let right = abs + nb.len();
        let right_ok = right == hb.len() || !hb[right].is_ascii_alphanumeric();
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn is_antihypertensive_context(lower_line: &str) -> bool {
    [
        "antihipertensi",
        "anti hipertensi",
        "amlodipin",
        "candesartan",
        "captopril",
        "valsartan",
        "nicardipin",
        "nifedipin",
        "ramipril",
        "lisinopril",
        "bisoprolol",
        "clonidin",
        "diltiazem",
        "irbesartan",
        "losartan",
        "obat darah tinggi",
        "obat td",
    ]
    .iter()
    .any(|kw| lower_line.contains(kw))
}

/// Evaluate negation / execution status of a clinical statement line.
pub fn evaluate_clinical_line_status(
    line: &str,
    in_plan_section: bool,
    segment_has_terapi_or_o: bool,
) -> (MappingStatus, Option<String>, Option<String>) {
    let lower = line.to_ascii_lowercase();

    // 1. STOP or (-) -> Tidak Terlaksana
    if contains_word(&lower, "stop")
        || lower.contains("(-)")
        || lower.contains("dihentikan")
        || lower.contains("tidak diberikan")
        || lower.contains("tidak dilakukan")
    {
        let trig = if contains_word(&lower, "stop") {
            "STOP"
        } else if lower.contains("(-)") {
            "(-)"
        } else {
            "NEGASI"
        };
        return (
            MappingStatus::TidakTerlaksana,
            Some(trig.to_string()),
            Some(format!(
                "Deteksi negasi `{trig}` pada catatan klinis — ditandai Tidak Terlaksana."
            )),
        );
    }

    // 2. TUNDA -> Tertunda/Variasi, EXCEPT acute stroke antihypertensive hold
    if contains_word(&lower, "tunda") || contains_word(&lower, "ditunda") {
        if is_antihypertensive_context(&lower) {
            return (
                MappingStatus::InstruksiKlinisTerlaksana,
                Some("TUNDA-ANTIHIPERTENSI".to_string()),
                Some(
                    "Justifikasi variasi klinis: tunda antihipertensi sesuai target tekanan darah stroke akut."
                        .to_string(),
                ),
            );
        }
        return (
            MappingStatus::TertundaVariasi,
            Some("TUNDA".to_string()),
            Some("Tindakan/terapi tertunda (variasi klinis perlu tindak lanjut).".to_string()),
        );
    }

    // 3. Anti-false-positive PLAN guard: PLAN lines without TERAPI / O / penunjang evidence
    //    must NOT be marked Terlaksana.
    if in_plan_section && !segment_has_terapi_or_o {
        return (
            MappingStatus::RencanaBelumBukti,
            Some("PLAN-ONLY".to_string()),
            Some("Tercatat pada PLAN tanpa bukti pelaksanaan di TERAPI/O/Penunjang.".to_string()),
        );
    }

    (MappingStatus::Terlaksana, None, None)
}

fn segment_has_execution_evidence(body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    for marker in [
        "terapi",
        "o :",
        "o:",
        "objektif",
        "implementasi",
        "diberikan",
        "terpasang",
        "hasil lab",
        "ct scan",
        "ekg",
        "rontgen",
        "thorax",
        "input/output",
        "ews",
        "ivfd",
        "inj.",
        "inj ",
    ] {
        if lower.contains(marker) {
            return true;
        }
    }
    false
}

fn detect_primary_diagnosis(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let candidates = [
        (
            "Stroke Iskemik (I63)",
            &["stroke iskemik", "nha", "infark serebri", "i63", "snh"][..],
        ),
        (
            "Stroke Hemoragik (I61)",
            &["stroke hemoragik", "ich", "perdarahan intraserebral", "i61"][..],
        ),
        (
            "Demam Berdarah Dengue (A91)",
            &["dbd", "dhf", "dengue", "a91"][..],
        ),
        (
            "Pneumonia (J18)",
            &["pneumonia", "bronkopneumonia", "j18"][..],
        ),
        (
            "Gagal Jantung Kongestif (I50)",
            &["chf", "gagal jantung", "adhf", "i50"][..],
        ),
        (
            "Diabetes Melitus Tipe 2 (E11)",
            &["diabetes melitus", "dm tipe 2", "hiperglikemia", "e11"][..],
        ),
        (
            "Sectio Caesarea (O82)",
            &["sectio caesarea", "post sc", "o82"][..],
        ),
        (
            "Appendisitis Akut (K35)",
            &["appendisitis", "apendisitis", "k35"][..],
        ),
        (
            "Carcinoma Mammae (C50)",
            &["ca mammae", "carcinoma mammae", "c50"][..],
        ),
    ];
    for (title, kws) in candidates {
        if kws.iter().any(|k| lower.contains(k)) {
            return title.to_string();
        }
    }
    "Clinical Pathway Umum (eMesys)".to_string()
}

/// Main deterministic entry point: redact PII, segment chronologically H1..HN, classify 4 archetypes,
/// and map into BAGIAN A–D with smart negation handling.
pub fn map_emesys_soap_to_cp(raw_soap: &str) -> SoapCpMapResult {
    let (redacted_soap, redaction) = redact_pii(raw_soap);

    // 1. Chronological segmentation on `DD MMM YYYY, HH:MM` headers
    struct RawBlock {
        hdr: Option<ParsedHeader>,
        lines: Vec<String>,
    }
    let mut blocks: Vec<RawBlock> = Vec::new();
    for line in redacted_soap.lines() {
        if let Some(hdr) = parse_emesys_header(line) {
            blocks.push(RawBlock {
                hdr: Some(hdr),
                lines: vec![line.to_string()],
            });
        } else if let Some(last) = blocks.last_mut() {
            last.lines.push(line.to_string());
        } else if !line.trim().is_empty() {
            blocks.push(RawBlock {
                hdr: None,
                lines: vec![line.to_string()],
            });
        }
    }

    // Collect valid chronological entries to establish admission day (H1)
    let mut dated: Vec<(i64, String, ParsedHeader, String)> = Vec::new();
    let mut undated_lines: Vec<String> = Vec::new();
    for b in blocks {
        let text = b.lines.join("\n");
        if let Some(mut hdr) = b.hdr {
            if hdr.verified_by.is_none() {
                hdr.verified_by = extract_verified_by(&text);
            }
            let jdn = days_from_civil(hdr.year, hdr.month, hdr.day);
            let sort_key = format!(
                "{:04}-{:02}-{:02} {}",
                hdr.year, hdr.month, hdr.day, hdr.time_hhmm
            );
            dated.push((jdn, sort_key, hdr, text));
        } else {
            undated_lines.push(text);
        }
    }

    dated.sort_by(|a, b| a.1.cmp(&b.1));

    let min_jdn = dated.first().map(|x| x.0).unwrap_or(0);
    let mut segments: Vec<SoapSegment> = Vec::new();
    for (jdn, _sk, hdr, body) in dated {
        let day_offset = (jdn - min_jdn).clamp(0, 364) as u16;
        let day_index = day_offset + 1;
        let (archetype, axes) = classify_archetype(&body, hdr.verified_by.as_deref(), hdr.is_sbar);
        let has_ev = segment_has_execution_evidence(&body);
        segments.push(SoapSegment {
            day_index,
            day_code: format!("H{day_index}"),
            date_iso: format!("{:04}-{:02}-{:02}", hdr.year, hdr.month, hdr.day),
            time_hhmm: hdr.time_hhmm,
            is_sbar_tagged: hdr.is_sbar,
            verified_by: hdr.verified_by,
            archetype,
            structured_nursing_axes: axes,
            has_terapi_or_objective_evidence: has_ev,
            body,
        });
    }

    if segments.is_empty() && !undated_lines.is_empty() {
        let body = undated_lines.join("\n");
        let verified_by = extract_verified_by(&body);
        let (archetype, axes) = classify_archetype(&body, verified_by.as_deref(), false);
        let has_ev = segment_has_execution_evidence(&body);
        segments.push(SoapSegment {
            day_index: 1,
            day_code: "H1".to_string(),
            date_iso: String::new(),
            time_hhmm: String::new(),
            is_sbar_tagged: false,
            verified_by,
            archetype,
            structured_nursing_axes: axes,
            has_terapi_or_objective_evidence: has_ev,
            body,
        });
    }

    // 2. Archetype counts
    let mut archetype_counts: BTreeMap<String, usize> = BTreeMap::new();
    for seg in &segments {
        *archetype_counts
            .entry(seg.archetype.label().to_string())
            .or_insert(0) += 1;
    }

    // 3. Map into BAGIAN A (Dokter), BAGIAN B (Visitasi Gizi/Apoteker/Fisioterapi), BAGIAN C (Perawat/Bidan & Penunjang)
    let mut bagian_a: Vec<CpMappedItem> = Vec::new();
    let mut bagian_b: Vec<CpMappedItem> = Vec::new();
    let mut bagian_c: Vec<CpMappedItem> = Vec::new();

    for seg in &segments {
        let mut in_plan = false;
        let mut in_terapi_or_o = false;
        let seg_has_evidence = seg.has_terapi_or_objective_evidence;

        for raw_line in seg.body.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty() || parse_emesys_header(trimmed).is_some() {
                continue;
            }
            let lower = trimmed.to_ascii_lowercase();
            if lower.starts_with("terverifikasi oleh") || lower.starts_with("diverifikasi oleh") {
                continue;
            }
            if lower.starts_with("p:")
                || lower.starts_with("p :")
                || lower.starts_with("plan")
                || lower.starts_with("rencana")
            {
                in_plan = true;
                in_terapi_or_o = false;
            } else if lower.starts_with("o:")
                || lower.starts_with("o :")
                || lower.starts_with("terapi")
                || lower.starts_with("implementasi")
                || lower.starts_with("hasil")
            {
                in_plan = false;
                in_terapi_or_o = true;
            } else if lower.starts_with("s:")
                || lower.starts_with("s :")
                || lower.starts_with("a:")
                || lower.starts_with("a :")
            {
                in_plan = false;
            }

            // Detect actionable clinical items per BAGIAN
            let (target_bagian, category, label) =
                match classify_line_bagian(trimmed, &lower, seg.archetype) {
                    Some(v) => v,
                    None => continue,
                };

            let (status, neg_trigger, var_note) =
                evaluate_clinical_line_status(trimmed, in_plan, seg_has_evidence || in_terapi_or_o);

            let item = CpMappedItem {
                bagian: target_bagian.to_string(),
                category: category.to_string(),
                day_code: seg.day_code.clone(),
                day_index: seg.day_index,
                item_label: label,
                status,
                evidence: trimmed.chars().take(180).collect(),
                negation_trigger: neg_trigger,
                variation_note: var_note,
            };

            match target_bagian {
                "BAGIAN A" => bagian_a.push(item),
                "BAGIAN B" => bagian_b.push(item),
                _ => bagian_c.push(item),
            }
        }
    }

    // 4. BAGIAN D calculation (Inklusi, % CP Terisi >= 85%, % Kepatuhan = 100%, daftar variasi)
    let all_items: Vec<&CpMappedItem> = bagian_a
        .iter()
        .chain(bagian_b.iter())
        .chain(bagian_c.iter())
        .collect();
    let total_items = all_items.len();
    let filled_items = all_items.iter().filter(|i| i.status.is_filled()).count();
    let compliant_items = all_items.iter().filter(|i| i.status.is_compliant()).count();

    let cp_fill_pct = if total_items == 0 {
        0.0
    } else {
        ((filled_items as f64 / total_items as f64) * 1000.0).round() / 10.0
    };
    let compliance_pct = if filled_items == 0 {
        0.0
    } else {
        ((compliant_items as f64 / filled_items as f64) * 1000.0).round() / 10.0
    };

    let mut variations: Vec<CpVariation> = Vec::new();
    for item in &all_items {
        if matches!(
            item.status,
            MappingStatus::TidakTerlaksana
                | MappingStatus::TertundaVariasi
                | MappingStatus::RencanaBelumBukti
                | MappingStatus::InstruksiKlinisTerlaksana
        ) && let Some(note) = &item.variation_note
        {
            variations.push(CpVariation {
                day_code: item.day_code.clone(),
                bagian: item.bagian.clone(),
                item_label: item.item_label.clone(),
                status: item.status,
                reason: note.clone(),
                justified_clinical_exception: item.status
                    == MappingStatus::InstruksiKlinisTerlaksana,
            });
        }
    }

    let day_count = segments.iter().map(|s| s.day_index).max().unwrap_or(0);
    let detected_diagnosis = detect_primary_diagnosis(&redacted_soap);

    let bagian_d = BagianDSummary {
        included: !segments.is_empty() && total_items > 0,
        detected_diagnosis,
        day_count,
        total_items,
        filled_items,
        compliant_items,
        cp_fill_pct,
        meets_fill_standard_85: total_items > 0 && cp_fill_pct >= 85.0,
        compliance_pct,
        meets_compliance_standard_100: filled_items > 0 && (compliance_pct - 100.0).abs() < 1e-6,
        variations,
    };

    SoapCpMapResult {
        redacted_soap,
        redaction,
        segments,
        archetype_counts,
        bagian_a,
        bagian_b,
        bagian_c,
        bagian_d,
    }
}

fn classify_line_bagian(
    trimmed: &str,
    lower: &str,
    archetype: SoapArchetype,
) -> Option<(&'static str, &'static str, String)> {
    // BAGIAN B: Profesi Visitasi (Gizi / Apoteker / Fisioterapi)
    if archetype == SoapArchetype::AdimeGizi
        || [
            "idnt",
            "ni-",
            "nc-",
            "nb-",
            "diet ",
            "gizi",
            "nutrisionis",
            "apoteker",
            "rekonsiliasi obat",
            "farmasi klinis",
            "fisioterapi",
            "mobilisasi",
        ]
        .iter()
        .any(|k| lower.contains(k))
    {
        let cat = if lower.contains("apotek") || lower.contains("farmasi") {
            "Apoteker / Farmasi Klinis"
        } else if lower.contains("fisioterapi") || lower.contains("mobilisasi") {
            "Fisioterapi / Rehabilitasi"
        } else {
            "Gizi / ADIME"
        };
        return Some(("BAGIAN B", cat, shorten_label(trimmed)));
    }

    // BAGIAN C: Perawat/Bidan & Penunjang
    if archetype == SoapArchetype::PerawatBidanSoap
        || [
            "ews",
            "resiko jatuh",
            "risiko jatuh",
            "input/output",
            "balance cairan",
            "bc:",
            "sdki",
            "slki",
            "siki",
            "ct scan",
            "laboratorium",
            "hasil lab",
            "ekg",
            "rontgen",
            "thorax",
        ]
        .iter()
        .any(|k| lower.contains(k))
        || has_nursing_taxonomy_code(trimmed)
    {
        let cat = if [
            "ct scan",
            "laboratorium",
            "hasil lab",
            "ekg",
            "rontgen",
            "thorax",
        ]
        .iter()
        .any(|k| lower.contains(k))
        {
            "Penunjang Diagnostik"
        } else {
            "Asuhan Keperawatan / Kebidanan"
        };
        return Some(("BAGIAN C", cat, shorten_label(trimmed)));
    }

    // BAGIAN A: Dokter (DPJP, Raber, Instruksi Terapi, BLPL, SBAR konsul dokter)
    if matches!(archetype, SoapArchetype::Dokter | SoapArchetype::Sbar)
        && ([
            "raber",
            "konsul",
            "blpl",
            "inj",
            "ivfd",
            "infus",
            "aspirin",
            "aspilet",
            "clopidogrel",
            "citicolin",
            "atorvastatin",
            "antihipertensi",
            "amlodipin",
            "candesartan",
            "captopril",
            "stop",
            "tunda",
            "(-)",
            "plan",
            "p:",
            "p :",
            "terapi",
            "asesmen",
            "visite",
            "a:",
            "a :",
        ]
        .iter()
        .any(|k| lower.contains(k)))
    {
        let cat = if archetype == SoapArchetype::Sbar {
            "Komunikasi SBAR Dokter"
        } else if lower.contains("blpl") {
            "Rencana Pulang (BLPL)"
        } else if lower.contains("raber") || lower.contains("konsul") {
            "Konsultasi / Raber Spesialis"
        } else {
            "Visite & Terapi Dokter"
        };
        return Some(("BAGIAN A", cat, shorten_label(trimmed)));
    }

    None
}

fn shorten_label(s: &str) -> String {
    let clean = s.trim_start_matches(['-', '*', '•', ' ']).trim();
    if clean.chars().count() > 78 {
        let mut t: String = clean.chars().take(75).collect();
        t.push_str("...");
        t
    } else {
        clean.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_all_pii_fields_to_pasien_anonim() {
        let raw = "\
Nama Pasien : Budi Santoso
No. RM : 00123456
Tgl Lahir : 12 Mei 1965
NIK : 6171011205650001
Alamat : Jl. Kom Yos Sudarso No. 10 Pontianak
No. HP : 081234567890
Catatan: Tn. Budi Santoso mengeluh lemas, kontak keluarga +6281398765432, NIK 6171022001700002.";

        let (redacted, summary) = redact_pii(raw);
        assert!(!redacted.contains("Budi Santoso"));
        assert!(!redacted.contains("00123456"));
        assert!(!redacted.contains("12 Mei 1965"));
        assert!(!redacted.contains("6171011205650001"));
        assert!(!redacted.contains("6171022001700002"));
        assert!(!redacted.contains("Jl. Kom Yos Sudarso"));
        assert!(!redacted.contains("081234567890"));
        assert!(!redacted.contains("+6281398765432"));
        assert!(redacted.contains("Pasien Anonim"));
        assert_eq!(summary.anonymized_patient_label, "Pasien Anonim");
        assert!(summary.nama_pasien_redacted >= 2);
        assert_eq!(summary.mrn_redacted, 1);
        assert_eq!(summary.dob_redacted, 1);
        assert_eq!(summary.nik_redacted, 2);
        assert_eq!(summary.alamat_redacted, 1);
        assert_eq!(summary.phone_redacted, 2);
    }

    #[test]
    fn segments_chronological_emesys_headers_into_h1_to_hn() {
        let soap = "\
14 Jan 2026, 09:00 Terverifikasi Oleh : dr. Andi, Sp.N
A: Stroke Iskemik (I63) perbaikan
Terapi: Aspilet 1x80mg, BLPL hari ini

12 Jan 2026, 07:15 Terverifikasi Oleh : dr. Andi, Sp.N
A: Stroke Iskemik akut (I63)
Terapi: IVFD NaCl 0.9%, Citicolin 2x500mg

13 Jan 2026, 08:30 SBAR Terverifikasi Oleh : Ns. Rina, S.Kep
SBAR konsul Sp.PD untuk evaluasi gula darah";

        let res = map_emesys_soap_to_cp(soap);
        assert_eq!(res.segments.len(), 3);
        assert_eq!(res.segments[0].day_code, "H1");
        assert_eq!(res.segments[0].date_iso, "2026-01-12");
        assert_eq!(res.segments[1].day_code, "H2");
        assert_eq!(res.segments[1].date_iso, "2026-01-13");
        assert!(res.segments[1].is_sbar_tagged);
        assert_eq!(res.segments[2].day_code, "H3");
        assert_eq!(res.segments[2].date_iso, "2026-01-14");
        assert_eq!(res.bagian_d.day_count, 3);
    }

    #[test]
    fn classifies_all_four_clinical_archetypes() {
        let soap = "\
10 Feb 2026, 08:00 Terverifikasi Oleh : Ns. Dewi, S.Kep
O:
A: Jalan napas bebas
B: RR 20x/mnt
C: TD 150/90 mmHg
D: GCS 15
INPUT/OUTPUT/BC: +120 ml
EWS: 2, Resiko Jatuh: sedang
SDKI D.0017, SLKI L.02014, SIKI I.06194
TERAPI: Injeksi Citicolin masuk

10 Feb 2026, 09:00 Terverifikasi Oleh : dr. Hendra, Sp.N
A: Stroke Iskemik (I63), Raber Sp.JP(K)
Terapi: Aspilet 1x80 mg diberikan

10 Feb 2026, 10:00 SBAR Terverifikasi Oleh : Ns. Dewi, S.Kep
Situation: TD naik 185/100
Background: Stroke iskemik H1
Recommendation: Lapor DPJP Sp.N

10 Feb 2026, 11:00 Terverifikasi Oleh : Sari, S.Tr.Gz
ADIME Asuhan Gizi: IDNT NI-2.1 asupan oral inadekuat, diet lunak rendah garam diberikan";

        let res = map_emesys_soap_to_cp(soap);
        assert_eq!(res.segments.len(), 4);
        assert_eq!(res.segments[0].archetype, SoapArchetype::PerawatBidanSoap);
        assert!(res.segments[0].structured_nursing_axes.len() >= 4);
        assert_eq!(res.segments[1].archetype, SoapArchetype::Dokter);
        assert_eq!(res.segments[2].archetype, SoapArchetype::Sbar);
        assert_eq!(res.segments[3].archetype, SoapArchetype::AdimeGizi);
        assert_eq!(res.archetype_counts.len(), 4);
    }

    #[test]
    fn negation_stop_and_minus_marks_tidak_terlaksana() {
        let soap = "\
10 Mar 2026, 08:00 Terverifikasi Oleh : dr. Budi, Sp.PD
Terapi: STOP antibiotik ceftriaxone
Hasil Lab: Pemeriksaan kultur darah (-)";

        let res = map_emesys_soap_to_cp(soap);
        let all: Vec<&CpMappedItem> = res.bagian_a.iter().chain(res.bagian_c.iter()).collect();
        assert!(
            all.iter()
                .any(|i| i.status == MappingStatus::TidakTerlaksana
                    && i.negation_trigger.as_deref() == Some("STOP"))
        );
        assert!(
            all.iter()
                .any(|i| i.status == MappingStatus::TidakTerlaksana
                    && i.negation_trigger.as_deref() == Some("(-)"))
        );
        assert!(!res.bagian_d.meets_compliance_standard_100);
    }

    #[test]
    fn tunda_marks_variation_except_acute_stroke_antihypertensive_hold() {
        let soap = "\
10 Mar 2026, 08:00 Terverifikasi Oleh : dr. Andi, Sp.N
A: Stroke Iskemik akut (I63)
Terapi: Tunda antihipertensi amlodipin sesuai target TD stroke akut
Terapi: Tunda fisioterapi karena pasien masih bedrest";

        let res = map_emesys_soap_to_cp(soap);
        let all: Vec<&CpMappedItem> = res.bagian_a.iter().chain(res.bagian_b.iter()).collect();

        let anti_ht = all
            .iter()
            .find(|i| i.evidence.to_ascii_lowercase().contains("amlodipin"))
            .expect("antihypertensive line mapped");
        assert_eq!(anti_ht.status, MappingStatus::InstruksiKlinisTerlaksana);
        assert!(anti_ht.status.is_compliant());

        let fisio = all
            .iter()
            .find(|i| i.evidence.to_ascii_lowercase().contains("fisioterapi"))
            .expect("fisioterapi line mapped");
        assert_eq!(fisio.status, MappingStatus::TertundaVariasi);
        assert!(!fisio.status.is_compliant());
        assert!(
            res.bagian_d
                .variations
                .iter()
                .any(|v| v.justified_clinical_exception)
        );
    }

    #[test]
    fn plan_without_terapi_or_objective_evidence_is_not_terlaksana() {
        let soap = "\
10 Mar 2026, 08:00 Terverifikasi Oleh : dr. Rina, Sp.P
S: Sesak berkurang
P: Rencana aspirasi efusi dan konsul Sp.An besok";

        let res = map_emesys_soap_to_cp(soap);
        assert!(!res.bagian_a.is_empty());
        assert!(
            res.bagian_a
                .iter()
                .all(|i| i.status == MappingStatus::RencanaBelumBukti)
        );
        assert_eq!(res.bagian_d.filled_items, 0);
        assert_eq!(res.bagian_d.cp_fill_pct, 0.0);
    }

    #[test]
    fn computes_bagian_a_to_d_fill_85_and_compliance_100_standards() {
        let soap = "\
01 Apr 2026, 08:00 Terverifikasi Oleh : dr. Andi, Sp.N
A: Stroke Iskemik (I63)
Terapi: IVFD NaCl 0.9%, Aspilet 1x80mg diberikan, Tunda antihipertensi candesartan target TD stroke

01 Apr 2026, 09:00 Terverifikasi Oleh : Maya, S.Tr.Gz
ADIME Gizi: Diet lunak rendah garam diberikan sesuai kebutuhan

01 Apr 2026, 10:00 Terverifikasi Oleh : Ns. Putri, S.Kep
O: EWS 1, Resiko Jatuh rendah, CT Scan kepala selesai dilakukan
SDKI D.0017, SIKI I.06194 terlaksana";

        let res = map_emesys_soap_to_cp(soap);
        assert!(!res.bagian_a.is_empty());
        assert!(!res.bagian_b.is_empty());
        assert!(!res.bagian_c.is_empty());
        assert!(res.bagian_d.included);
        assert_eq!(res.bagian_d.detected_diagnosis, "Stroke Iskemik (I63)");
        assert!(res.bagian_d.meets_fill_standard_85);
        assert!(res.bagian_d.meets_compliance_standard_100);
        assert_eq!(res.bagian_d.cp_fill_pct, 100.0);
        assert_eq!(res.bagian_d.compliance_pct, 100.0);
    }

    #[test]
    fn handles_empty_and_malformed_input_without_panicking() {
        let empty = map_emesys_soap_to_cp("");
        assert!(!empty.bagian_d.included);
        assert_eq!(empty.bagian_d.total_items, 0);

        let weird = map_emesys_soap_to_cp("99 Foo 9999, 99:99\n::::::\nNama Pasien:");
        assert_eq!(weird.redaction.nama_pasien_redacted, 1);
    }
}
