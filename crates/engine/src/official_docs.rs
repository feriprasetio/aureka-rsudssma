use serde_json::{Value, json};

const INDONESIAN_MONTHS: [&str; 13] = [
    "",
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];

const DEFAULT_MENETAPKAN_PREFIX: &str = "KEPUTUSAN PEMIMPIN BADAN LAYANAN UMUM DAERAH UPT RUMAH SAKIT UMUM DAERAH SULTAN SYARIF MOHAMAD ALKADRIE KOTA PONTIANAK TENTANG ";

const FRONT_TITLES: &[&str] = &[
    "brigjen", "mayjen", "kolonel", "letkol", "prof", "drg", "drs", "dra", "apt", "dr", "ir", "ns",
    "hj", "kh", "ra", "h", "r",
];

const DIKTUM_ORDINALS: [&str; 20] = [
    "KESATU",
    "KEDUA",
    "KETIGA",
    "KEEMPAT",
    "KELIMA",
    "KEENAM",
    "KETUJUH",
    "KEDELAPAN",
    "KESEMBILAN",
    "KESEPULUH",
    "KESEBELAS",
    "KEDUA BELAS",
    "KETIGA BELAS",
    "KEEMPAT BELAS",
    "KELIMA BELAS",
    "KEENAM BELAS",
    "KETUJUH BELAS",
    "KEDELAPAN BELAS",
    "KESEMBILAN BELAS",
    "KEDUA PULUH",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkLampiranRow {
    pub peran: String,
    pub nama: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkDocModel {
    pub nomor_body: String,
    pub tentang_upper: String,
    pub tanggal_id: String,
    pub menimbang: Vec<String>,
    pub mengingat: Vec<String>,
    pub menetapkan: String,
    pub diktum: Vec<String>,
    pub director_plain: String,
    pub has_lampiran: bool,
    pub lampiran_judul: String,
    pub lampiran_rows: Vec<SkLampiranRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpoDocModel {
    pub judul: String,
    pub nomor_dokumen: String,
    pub no_revisi: String,
    pub tanggal_terbit_id: String,
    pub pengertian: String,
    pub tujuan: String,
    pub kebijakan: String,
    pub prosedur_steps: Vec<String>,
    pub unit_terkait: String,
    pub director_name: String,
    pub director_nip: String,
}

pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320_u32 & mask);
        }
    }
    !crc
}

pub fn write_stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    let mod_time: u16 = 0x0000;
    let mod_date: u16 = 0x5421;
    let utf8_flag: u16 = 0x0800;

    for &(name, data) in entries {
        let name_bytes = name.as_bytes();
        let crc = crc32_ieee(data);
        let size = data.len() as u32;
        let offset = out.len() as u32;

        out.extend_from_slice(&0x0403_4B50_u32.to_le_bytes());
        out.extend_from_slice(&20_u16.to_le_bytes());
        out.extend_from_slice(&utf8_flag.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&mod_time.to_le_bytes());
        out.extend_from_slice(&mod_date.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4B50_u32.to_le_bytes());
        central.extend_from_slice(&20_u16.to_le_bytes());
        central.extend_from_slice(&20_u16.to_le_bytes());
        central.extend_from_slice(&utf8_flag.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&mod_time.to_le_bytes());
        central.extend_from_slice(&mod_date.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&central);

    out.extend_from_slice(&0x0605_4B50_u32.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    out
}

pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(chunk.get(1).copied().unwrap_or(0));
        let b2 = u32::from(chunk.get(2).copied().unwrap_or(0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn escape_html(s: &str) -> String {
    escape_xml(s)
}

pub fn format_tanggal_id(raw: &str) -> String {
    let trimmed = raw.trim();
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() == 3
        && parts[0].len() == 4
        && parts[0].chars().all(|c| c.is_ascii_digit())
        && let (Ok(month_idx), Ok(day)) = (parts[1].parse::<usize>(), parts[2].parse::<u32>())
        && (1..=12).contains(&month_idx)
        && (1..=31).contains(&day)
    {
        return format!("{day} {} {}", INDONESIAN_MONTHS[month_idx], parts[0]);
    }
    if trimmed.is_empty() {
        "—".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn extract_year_from_date(raw: &str, fallback_year: i32) -> i32 {
    let trimmed = raw.trim();
    if let Some((y, rest)) = trimmed.split_once('-')
        && y.len() == 4
        && rest.contains('-')
        && let Ok(parsed) = y.parse::<i32>()
        && (2000..=2100).contains(&parsed)
    {
        return parsed;
    }
    fallback_year
}

pub fn normalize_plain_signatory_name(raw: &str) -> String {
    let before_comma = raw.split(',').next().unwrap_or(raw).trim();
    let mut s = before_comma;
    loop {
        let trimmed = s.trim_start();
        let mut matched = false;
        for &title in FRONT_TITLES {
            if trimmed.len() <= title.len() {
                continue;
            }
            let prefix = &trimmed[..trimmed.floor_char_boundary(title.len())];
            if !prefix.eq_ignore_ascii_case(title) {
                continue;
            }
            let after = &trimmed[prefix.len()..];
            if let Some(rest) = after.strip_prefix('.') {
                let rest = rest.trim_start();
                if !rest.is_empty() {
                    s = rest;
                    matched = true;
                    break;
                }
            } else if after.starts_with(char::is_whitespace) {
                let rest = after.trim_start();
                if !rest.is_empty() {
                    s = rest;
                    matched = true;
                    break;
                }
            }
        }
        if !matched {
            s = trimmed;
            break;
        }
    }
    let collapsed = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let upper = collapsed.to_uppercase();
    if upper.is_empty() {
        "EVA NURFARIHAH".to_string()
    } else {
        upper
    }
}

pub fn format_sk_seq(seq: i32) -> String {
    format!("{seq:02}")
}

fn replace_ascii_case_insensitive(input: &str, needle: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    let needle_lower = needle.to_ascii_lowercase();
    let nlen = needle.len();
    while rest.len() >= nlen {
        let mut found = None;
        for (idx, _) in rest.char_indices() {
            if idx + nlen > rest.len() {
                break;
            }
            if rest.is_char_boundary(idx + nlen)
                && rest[idx..idx + nlen].to_ascii_lowercase() == needle_lower
            {
                found = Some(idx);
                break;
            }
        }
        match found {
            Some(pos) => {
                out.push_str(&rest[..pos]);
                out.push_str(replacement);
                rest = &rest[pos + nlen..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

pub fn strip_nomor_prefix(raw: &str) -> String {
    let mut s = raw.trim();
    loop {
        let trimmed = s.trim_start_matches(|c: char| c.is_whitespace() || c == ':' || c == '.');
        let mut stripped = false;
        for kw in ["NOMOR", "NO"] {
            if trimmed.len() >= kw.len()
                && trimmed.is_char_boundary(kw.len())
                && trimmed[..kw.len()].eq_ignore_ascii_case(kw)
            {
                let after = &trimmed[kw.len()..];
                if after.is_empty()
                    || after.starts_with(char::is_whitespace)
                    || after.starts_with(':')
                    || after.starts_with('.')
                {
                    s = after
                        .trim_start_matches(|c: char| c.is_whitespace() || c == ':' || c == '.');
                    stripped = true;
                    break;
                }
            }
        }
        if !stripped {
            return trimmed.to_string();
        }
    }
}

fn parse_standard_sk_number(body: &str) -> Option<(i32, i32)> {
    let normalized = replace_ascii_case_insensitive(body, "UPT RSUD-PTK", "UPT RSUD-SSMA");
    let parts: Vec<&str> = normalized.split('/').map(str::trim).collect();
    if parts.len() != 3 {
        return None;
    }
    let seq_str = parts[0];
    if seq_str.is_empty() || !seq_str.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let seq = seq_str.parse::<i32>().ok()?;
    let mid = parts[1].split_whitespace().collect::<Vec<_>>().join(" ");
    if !mid.eq_ignore_ascii_case("UPT RSUD-SSMA") {
        return None;
    }
    let tail_tokens: Vec<&str> = parts[2].split_whitespace().collect();
    if tail_tokens.len() != 2 || !tail_tokens[0].eq_ignore_ascii_case("TAHUN") {
        return None;
    }
    let year_str = tail_tokens[1];
    if year_str.len() != 4 || !year_str.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let year = year_str.parse::<i32>().ok()?;
    Some((seq, year))
}

pub fn normalize_sk_number_body(
    source: &str,
    raw_manual: &str,
    locked_nomor_sk: Option<&str>,
    year: i32,
) -> (Option<i32>, String) {
    if !source.eq_ignore_ascii_case("MANUAL") {
        if let Some(locked) = locked_nomor_sk {
            let cleaned = replace_ascii_case_insensitive(
                &strip_nomor_prefix(locked),
                "UPT RSUD-PTK",
                "UPT RSUD-SSMA",
            );
            let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
            if !collapsed.is_empty() && !collapsed.to_ascii_uppercase().starts_with("XX") {
                if let Some((seq, y)) = parse_standard_sk_number(&collapsed) {
                    return (
                        Some(seq),
                        format!("{} / UPT RSUD-SSMA / TAHUN {y}", format_sk_seq(seq)),
                    );
                }
                return (None, collapsed);
            }
        }
        return (None, format!("XX / UPT RSUD-SSMA / TAHUN {year}"));
    }

    let cleaned = replace_ascii_case_insensitive(
        &strip_nomor_prefix(raw_manual),
        "UPT RSUD-PTK",
        "UPT RSUD-SSMA",
    );
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return (None, format!("XX / UPT RSUD-SSMA / TAHUN {year}"));
    }
    if collapsed.chars().all(|c| c.is_ascii_digit())
        && let Ok(seq) = collapsed.parse::<i32>()
        && seq > 0
    {
        return (
            Some(seq),
            format!("{} / UPT RSUD-SSMA / TAHUN {year}", format_sk_seq(seq)),
        );
    }
    if let Some((seq, y)) = parse_standard_sk_number(&collapsed) {
        return (
            Some(seq),
            format!("{} / UPT RSUD-SSMA / TAHUN {y}", format_sk_seq(seq)),
        );
    }
    (None, collapsed)
}

pub fn sk_number_dedup_key(raw: &str) -> String {
    let cleaned =
        replace_ascii_case_insensitive(&strip_nomor_prefix(raw), "UPT RSUD-PTK", "UPT RSUD-SSMA");
    if let Some((seq, y)) = parse_standard_sk_number(&cleaned) {
        return format!("{seq}/uptrsud-ssma/tahun{y}");
    }
    cleaned
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase()
}

pub fn strip_alpha_prefix(s: &str) -> String {
    let t = s.trim();
    let bytes = t.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && (bytes[1] == b'.' || bytes[1] == b')')
    {
        let rest = &t[2..];
        if rest.is_empty() || rest.starts_with(char::is_whitespace) {
            return rest.trim().to_string();
        }
    }
    t.to_string()
}

pub fn strip_numeric_prefix(s: &str) -> String {
    let t = s.trim();
    let digit_end = t.bytes().take_while(u8::is_ascii_digit).count();
    if digit_end > 0 && digit_end < t.len() {
        let next = t.as_bytes()[digit_end];
        if next == b'.' || next == b')' {
            let rest = &t[digit_end + 1..];
            if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                return rest.trim().to_string();
            }
        }
    }
    t.to_string()
}

pub fn diktum_ordinal_label(index: usize) -> String {
    DIKTUM_ORDINALS
        .get(index)
        .map(|s| (*s).to_string())
        .unwrap_or_else(|| format!("KE-{}", index + 1))
}

pub fn strip_diktum_prefix(s: &str) -> String {
    let t = s.trim();
    let up = t.to_ascii_uppercase();
    for &ord in DIKTUM_ORDINALS.iter().rev() {
        if up.starts_with(ord) {
            let after = &t[ord.len()..];
            if after.is_empty()
                || after.starts_with(':')
                || after.starts_with('.')
                || after.starts_with('-')
                || after.starts_with(char::is_whitespace)
            {
                return after
                    .trim_start_matches(|c: char| {
                        c.is_whitespace() || c == ':' || c == '.' || c == '-'
                    })
                    .to_string();
            }
        }
    }
    if up.starts_with("KE-") {
        let after_ke = &t[3..];
        let digits = after_ke.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            let after = &after_ke[digits..];
            if after.is_empty()
                || after.starts_with(':')
                || after.starts_with('.')
                || after.starts_with('-')
                || after.starts_with(char::is_whitespace)
            {
                return after
                    .trim_start_matches(|c: char| {
                        c.is_whitespace() || c == ':' || c == '.' || c == '-'
                    })
                    .to_string();
            }
        }
    }
    strip_numeric_prefix(t)
}

fn clean_heading_line(line: &str) -> String {
    line.trim()
        .trim_start_matches('#')
        .replace("**", "")
        .replace("__", "")
        .trim()
        .to_string()
}

pub fn parse_nara_sk_draft(topic: &str, reply: &str) -> Value {
    let mut tentang = topic.trim().to_uppercase();
    let mut menimbang: Vec<String> = Vec::new();
    let mut mengingat: Vec<String> = Vec::new();
    let mut diktum: Vec<String> = Vec::new();
    let mut section = "";
    let mut saw_section = false;

    for raw_line in reply.lines() {
        let cleaned = clean_heading_line(raw_line);
        if cleaned.is_empty() {
            continue;
        }
        let up = cleaned.to_ascii_uppercase();
        if let Some(rest) = up.strip_prefix("TENTANG")
            && (rest.is_empty() || rest.starts_with(':') || rest.starts_with(char::is_whitespace))
        {
            section = "tentang";
            saw_section = true;
            let val = cleaned["TENTANG".len()..]
                .trim_start_matches(|c: char| c.is_whitespace() || c == ':')
                .trim();
            if !val.is_empty() {
                tentang = val.to_uppercase();
            }
            continue;
        }
        if up.starts_with("MENIMBANG") {
            section = "menimbang";
            saw_section = true;
            let val = cleaned["MENIMBANG".len()..]
                .trim_start_matches(|c: char| c.is_whitespace() || c == ':')
                .trim();
            if !val.is_empty() {
                menimbang.push(strip_alpha_prefix(val));
            }
            continue;
        }
        if up.starts_with("MENGINGAT") {
            section = "mengingat";
            saw_section = true;
            let val = cleaned["MENGINGAT".len()..]
                .trim_start_matches(|c: char| c.is_whitespace() || c == ':')
                .trim();
            if !val.is_empty() {
                mengingat.push(strip_numeric_prefix(val));
            }
            continue;
        }
        if up.starts_with("MEMUTUSKAN") || up.starts_with("DIKTUM") {
            section = "diktum";
            saw_section = true;
            continue;
        }
        if up.starts_with("MENETAPKAN") {
            section = "diktum";
            saw_section = true;
            continue;
        }
        if up.starts_with("KESATU") || up.starts_with("PERTAMA") {
            section = "diktum";
            saw_section = true;
            let val = strip_diktum_prefix(&cleaned);
            if !val.is_empty() {
                diktum.push(val);
            }
            continue;
        }
        if up.starts_with("DITETAPKAN DI") || up.starts_with("PADA TANGGAL") {
            break;
        }

        match section {
            "tentang" => {
                if tentang.is_empty() || tentang == topic.trim().to_uppercase() {
                    tentang = cleaned.to_uppercase();
                }
            }
            "menimbang" => {
                let item = strip_alpha_prefix(cleaned.trim_start_matches('-').trim());
                if !item.is_empty() {
                    menimbang.push(item);
                }
            }
            "mengingat" => {
                let item = strip_numeric_prefix(cleaned.trim_start_matches('-').trim());
                if !item.is_empty() {
                    mengingat.push(item);
                }
            }
            "diktum" => {
                let item = strip_diktum_prefix(cleaned.trim_start_matches('-').trim());
                if !item.is_empty() {
                    diktum.push(item);
                }
            }
            _ => {}
        }
    }

    if !saw_section || (menimbang.is_empty() && mengingat.is_empty() && diktum.is_empty()) {
        diktum = reply
            .lines()
            .map(clean_heading_line)
            .filter(|l| !l.is_empty())
            .map(|l| strip_diktum_prefix(&l))
            .collect();
    }

    json!({
        "tentang": tentang,
        "menimbang": menimbang,
        "mengingat": mengingat,
        "diktum": diktum,
    })
}

fn json_string_list(val: &Value, key: &str) -> Vec<String> {
    match val.get(key) {
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect(),
        Some(Value::String(s)) => s
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect(),
        _ => Vec::new(),
    }
}

impl SkDocModel {
    pub fn from_value(doc: &Value, director_raw: &str) -> Self {
        let source = doc["source"].as_str().unwrap_or("AUREKA");
        let tanggal_raw = doc["tanggal_penetapan"].as_str().unwrap_or("");
        let fallback_year = doc["tahun"].as_i64().map(|y| y as i32).unwrap_or(2026);
        let year = extract_year_from_date(tanggal_raw, fallback_year);
        let nomor_raw = doc["nomor_sk"].as_str().unwrap_or("");
        let nomor_manual = doc["nomor_manual"].as_str().unwrap_or(nomor_raw);
        let (_, nomor_body) = if nomor_raw.trim().is_empty() {
            normalize_sk_number_body(source, nomor_manual, None, year)
        } else {
            normalize_sk_number_body("AUREKA", "", Some(nomor_raw), year)
        };
        let tentang_upper = doc["tentang"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("JUDUL SURAT KEPUTUSAN")
            .to_uppercase();
        let menimbang: Vec<String> = json_string_list(doc, "menimbang")
            .into_iter()
            .map(|s| strip_alpha_prefix(&s))
            .filter(|s| !s.is_empty())
            .collect();
        let mengingat: Vec<String> = json_string_list(doc, "mengingat")
            .into_iter()
            .map(|s| strip_numeric_prefix(&s))
            .filter(|s| !s.is_empty())
            .collect();
        let diktum: Vec<String> = json_string_list(doc, "diktum")
            .into_iter()
            .map(|s| strip_diktum_prefix(&s))
            .filter(|s| !s.is_empty())
            .collect();
        let custom_menetapkan = doc["menetapkan"]
            .as_str()
            .map(str::trim)
            .unwrap_or_default();
        let menetapkan = if custom_menetapkan.is_empty() {
            format!(
                "{DEFAULT_MENETAPKAN_PREFIX}{}.",
                tentang_upper.trim_end_matches('.')
            )
        } else {
            custom_menetapkan.to_string()
        };
        let has_lampiran = doc["has_lampiran"].as_bool().unwrap_or(false);
        let lampiran_judul = doc["lampiran_judul"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("SUSUNAN TIM")
            .to_uppercase();
        let lampiran_rows = doc["lampiran_rows"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .map(|r| SkLampiranRow {
                        peran: r["peran"].as_str().unwrap_or("—").trim().to_string(),
                        nama: r["nama"].as_str().unwrap_or("—").trim().to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let director_plain = normalize_plain_signatory_name(director_raw);

        Self {
            nomor_body,
            tentang_upper,
            tanggal_id: format_tanggal_id(tanggal_raw),
            menimbang,
            mengingat,
            menetapkan,
            diktum,
            director_plain,
            has_lampiran,
            lampiran_judul,
            lampiran_rows,
        }
    }
}

impl SpoDocModel {
    pub fn from_value(doc: &Value, director_name: &str, director_nip: &str) -> Self {
        let judul = doc["judul"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("JUDUL STANDAR PROSEDUR OPERASIONAL")
            .to_string();
        let nomor_dokumen = doc["nomor_dokumen"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("XX / UPT RSUD-SSMA / SPO / 2026")
            .to_string();
        let no_revisi = doc["no_revisi"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("00")
            .to_string();
        let tanggal_terbit_id = format_tanggal_id(doc["tanggal_terbit"].as_str().unwrap_or(""));
        let pengertian = doc["pengertian"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("—")
            .to_string();
        let tujuan = doc["tujuan"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("—")
            .to_string();
        let kebijakan = doc["kebijakan"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("—")
            .to_string();
        let prosedur_steps: Vec<String> = json_string_list(doc, "prosedur_steps")
            .into_iter()
            .map(|s| strip_numeric_prefix(&s))
            .filter(|s| !s.is_empty())
            .collect();
        let units = match doc.get("unit_terkait") {
            Some(Value::Array(arr)) => arr
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
            Some(Value::String(s)) => s.trim().to_string(),
            _ => String::new(),
        };
        let unit_terkait = if units.is_empty() {
            "Seluruh Unit Terkait".to_string()
        } else {
            units
        };
        let dn = if director_name.trim().is_empty() {
            "dr. Eva Nurfarihah, Sp.THT-KL, M.Kes"
        } else {
            director_name.trim()
        };
        let nip = if director_nip.trim().is_empty() {
            "197405272002122001"
        } else {
            director_nip.trim()
        };

        Self {
            judul,
            nomor_dokumen,
            no_revisi,
            tanggal_terbit_id,
            pengertian,
            tujuan,
            kebijakan,
            prosedur_steps,
            unit_terkait,
            director_name: dn.to_string(),
            director_nip: nip.to_string(),
        }
    }
}

pub fn render_sk_body_html(doc: &SkDocModel, logo_data_uri: &str) -> String {
    let nomor = escape_html(&doc.nomor_body);
    let tentang = escape_html(&doc.tentang_upper);
    let menetapkan = escape_html(&doc.menetapkan);
    let tanggal = escape_html(&doc.tanggal_id);
    let dir_plain = escape_html(&doc.director_plain);

    let mut konsiderans_rows = String::new();
    if doc.menimbang.is_empty() {
        konsiderans_rows.push_str(
            "<tr><td class=\"sk-k-lbl\">Menimbang</td><td class=\"sk-k-col\">:</td><td class=\"sk-k-idx\">a.</td><td class=\"sk-k-val\">—</td></tr>",
        );
    } else {
        for (i, item) in doc.menimbang.iter().enumerate() {
            let lbl = if i == 0 { "Menimbang" } else { "" };
            let col = if i == 0 { ":" } else { "" };
            let letter = (b'a' + (i as u8 % 26)) as char;
            konsiderans_rows.push_str(&format!(
                "<tr><td class=\"sk-k-lbl\">{lbl}</td><td class=\"sk-k-col\">{col}</td><td class=\"sk-k-idx\">{letter}.</td><td class=\"sk-k-val\">{}</td></tr>",
                escape_html(item)
            ));
        }
    }
    if doc.mengingat.is_empty() {
        konsiderans_rows.push_str(
            "<tr><td class=\"sk-k-lbl sk-k-gap\">Mengingat</td><td class=\"sk-k-col sk-k-gap\">:</td><td class=\"sk-k-idx sk-k-gap\">1.</td><td class=\"sk-k-val sk-k-gap\">—</td></tr>",
        );
    } else {
        for (i, item) in doc.mengingat.iter().enumerate() {
            let gap = if i == 0 { " sk-k-gap" } else { "" };
            let lbl = if i == 0 { "Mengingat" } else { "" };
            let col = if i == 0 { ":" } else { "" };
            konsiderans_rows.push_str(&format!(
                "<tr><td class=\"sk-k-lbl{gap}\">{lbl}</td><td class=\"sk-k-col{gap}\">{col}</td><td class=\"sk-k-idx{gap}\">{}.</td><td class=\"sk-k-val{gap}\">{}</td></tr>",
                i + 1,
                escape_html(item)
            ));
        }
    }

    let mut diktum_rows = format!(
        "<tr><td class=\"sk-d-lbl\">Menetapkan</td><td class=\"sk-d-col\">:</td><td class=\"sk-d-val\">{menetapkan}</td></tr>"
    );
    for (i, item) in doc.diktum.iter().enumerate() {
        let lbl = diktum_ordinal_label(i);
        diktum_rows.push_str(&format!(
            "<tr><td class=\"sk-d-lbl sk-d-gap\">{lbl}</td><td class=\"sk-d-col sk-d-gap\">:</td><td class=\"sk-d-val sk-d-gap\">{}</td></tr>",
            escape_html(item)
        ));
    }

    let lampiran_html = if doc.has_lampiran {
        let ljudul = escape_html(&doc.lampiran_judul);
        let tbody = if doc.lampiran_rows.is_empty() {
            "<tr><td class=\"sk-lg-no\">1</td><td>—</td><td>—</td></tr>".to_string()
        } else {
            doc.lampiran_rows
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    format!(
                        "<tr><td class=\"sk-lg-no\">{}</td><td>{}</td><td>{}</td></tr>",
                        i + 1,
                        escape_html(&r.peran),
                        escape_html(&r.nama)
                    )
                })
                .collect::<Vec<_>>()
                .join("")
        };
        format!(
            r#"<div class="sk-lampiran">
  <table class="sk-tbl sk-lampiran-hdr">
    <tbody>
      <tr>
        <td class="sk-lh-spacer"></td>
        <td class="sk-lh-content">
          <div>LAMPIRAN</div>
          <div>KEPUTUSAN PEMIMPIN</div>
          <div>BADAN LAYANAN UMUM DAERAH</div>
          <div>UPT RUMAH SAKIT UMUM DAERAH</div>
          <div>SULTAN SYARIF MOHAMAD ALKADRIE</div>
          <div>KOTA PONTIANAK</div>
          <div>NOMOR {nomor}</div>
          <div>TENTANG</div>
          <div>{tentang}</div>
        </td>
      </tr>
    </tbody>
  </table>
  <div class="sk-lampiran-title">{ljudul}</div>
  <table class="sk-tbl sk-lampiran-grid">
    <thead>
      <tr>
        <th class="sk-lg-no">No</th>
        <th>Jabatan / Peran</th>
        <th>Nama</th>
      </tr>
    </thead>
    <tbody>{tbody}</tbody>
  </table>
  <table class="sk-tbl sk-ttd-tbl">
    <tbody>
      <tr>
        <td class="sk-ttd-spacer"></td>
        <td class="sk-ttd-col">
          <div>PEMIMPIN BADAN LAYANAN UMUM DAERAH</div>
          <div>UPT RUMAH SAKIT UMUM DAERAH SULTAN SYARIF MOHAMAD ALKADRIE KOTA PONTIANAK,</div>
          <div class="sk-ttd-space"></div>
          <div>{dir_plain}</div>
        </td>
      </tr>
    </tbody>
  </table>
</div>"#
        )
    } else {
        String::new()
    };

    format!(
        r#"<div class="sk-kop">
  <div class="sk-kop-logo-cell">
    <img class="sk-kop-logo" src="{logo}" alt="Logo Pemerintah Kota Pontianak">
  </div>
  <div class="sk-kop-text">
    <div class="sk-kop-l1">PEMERINTAH KOTA PONTIANAK</div>
    <div class="sk-kop-l2">DINAS KESEHATAN</div>
    <div class="sk-kop-l3">UPT RSUD SULTAN SYARIF MOHAMAD ALKADRIE</div>
    <div class="sk-kop-l4">Jalan Komodor Yos Sudarso, Kode Pos 78113 Telp. (0561) 8128963</div>
    <div class="sk-kop-l5">E-mail : rsudssma@pontianakkota.go.id Website : <u>https://rsud.pontianakkota.go.id/</u></div>
  </div>
  <div class="sk-kop-spacer"></div>
</div>
<div class="sk-header-block">
  <div>KEPUTUSAN PEMIMPIN BADAN LAYANAN UMUM DAERAH</div>
  <div>UPT RUMAH SAKIT UMUM DAERAH SULTAN SYARIF MOHAMAD ALKADRIE</div>
  <div>KOTA PONTIANAK</div>
  <div class="sk-hdr-gap">NOMOR {nomor}</div>
  <div class="sk-hdr-gap">TENTANG</div>
  <div class="sk-hdr-sm">{tentang}</div>
  <div class="sk-hdr-gap">PEMIMPIN BADAN LAYANAN UMUM DAERAH</div>
  <div>UPT RUMAH SAKIT UMUM DAERAH SULTAN SYARIF MOHAMAD ALKADRIE</div>
  <div>KOTA PONTIANAK,</div>
</div>
<table class="sk-tbl sk-konsiderans-tbl">
  <tbody>{konsiderans_rows}</tbody>
</table>
<div class="sk-memutuskan">MEMUTUSKAN:</div>
<table class="sk-tbl sk-diktum-tbl">
  <tbody>{diktum_rows}</tbody>
</table>
<table class="sk-tbl sk-ttd-tbl">
  <tbody>
    <tr>
      <td class="sk-ttd-spacer"></td>
      <td class="sk-ttd-col">
        <div>Ditetapkan di Pontianak</div>
        <div>pada tanggal {tanggal}</div>
        <div class="sk-ttd-jab">PEMIMPIN BADAN LAYANAN UMUM DAERAH</div>
        <div>UPT RUMAH SAKIT UMUM DAERAH SULTAN SYARIF MOHAMAD ALKADRIE KOTA PONTIANAK,</div>
        <div class="sk-ttd-space"></div>
        <div>{dir_plain}</div>
      </td>
    </tr>
  </tbody>
</table>
{lampiran_html}"#,
        logo = escape_html(logo_data_uri),
    )
}

pub fn render_sk_print_html(
    doc: &SkDocModel,
    logo_data_uri: &str,
    stylesheet_href: &str,
) -> String {
    let title = escape_html(&doc.tentang_upper);
    let body = render_sk_body_html(doc, logo_data_uri);
    let css = escape_html(stylesheet_href);
    format!(
        r#"<!doctype html><html lang="id"><head><meta charset="utf-8"><title>SK - {title}</title><link rel="stylesheet" href="{css}"></head><body class="sk-print-body"><div class="sk-paper">{body}</div></body></html>"#
    )
}

pub fn render_spo_body_html(doc: &SpoDocModel, rsud_logo_data_uri: &str) -> String {
    let logo = escape_html(rsud_logo_data_uri);
    let judul = escape_html(&doc.judul);
    let nomor = escape_html(&doc.nomor_dokumen);
    let revisi = escape_html(&doc.no_revisi);
    let terbit = escape_html(&doc.tanggal_terbit_id);
    let pengertian = escape_html(&doc.pengertian);
    let tujuan = escape_html(&doc.tujuan);
    let kebijakan = escape_html(&doc.kebijakan);
    let units = escape_html(&doc.unit_terkait);
    let dir_name = escape_html(&doc.director_name);
    let dir_nip = escape_html(&doc.director_nip);

    let steps_html = if doc.prosedur_steps.is_empty() {
        "—".to_string()
    } else {
        let rows = doc
            .prosedur_steps
            .iter()
            .enumerate()
            .map(|(i, s)| {
                format!(
                    "<tr><td class=\"spo-step-no\">{}.</td><td class=\"spo-step-txt\">{}</td></tr>",
                    i + 1,
                    escape_html(s)
                )
            })
            .collect::<Vec<_>>()
            .join("");
        format!("<table class=\"spo-step-tbl\"><tbody>{rows}</tbody></table>")
    };

    format!(
        r#"<table class="spo-table">
  <thead>
    <tr>
      <th rowspan="2" class="spo-kop-cell">
        <div class="spo-kop-title">UPT RSUD Sultan Syarif Mohamad Alkadrie</div>
        <img class="spo-kop-logo" src="{logo}" alt="Logo RSUD Sultan Syarif Mohamad Alkadrie">
        <div class="spo-kop-motto">Kepuasan anda Prioritas kami</div>
      </th>
      <th colspan="3" class="spo-title-cell">{judul}</th>
    </tr>
    <tr>
      <th class="spo-meta-cell spo-meta-no">No. Dokumentasi :<br><span>{nomor}</span></th>
      <th class="spo-meta-cell spo-meta-rev">No. Revisi :<br><span>{revisi}</span></th>
      <th class="spo-meta-cell spo-meta-page">Halaman :<br><span>1 / 1</span></th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td class="spo-label-cell spo-r2-label">STANDAR PROSEDUR<br>OPERASIONAL</td>
      <td class="spo-date-cell">Tanggal terbit :<br><span>{terbit}</span></td>
      <td colspan="2" class="spo-sign-cell">
        <div>Direktur,</div>
        <div class="spo-sign-space"></div>
        <div class="spo-sign-name">{dir_name}</div>
        <div>NIP. {dir_nip}</div>
      </td>
    </tr>
    <tr>
      <td class="spo-label-cell">PENGERTIAN</td>
      <td colspan="3" class="spo-body-cell">{pengertian}</td>
    </tr>
    <tr>
      <td class="spo-label-cell">TUJUAN</td>
      <td colspan="3" class="spo-body-cell">{tujuan}</td>
    </tr>
    <tr>
      <td class="spo-label-cell">KEBIJAKAN</td>
      <td colspan="3" class="spo-body-cell">{kebijakan}</td>
    </tr>
    <tr>
      <td class="spo-label-cell">PROSEDUR</td>
      <td colspan="3" class="spo-body-cell">{steps_html}</td>
    </tr>
    <tr>
      <td class="spo-label-cell">UNIT TERKAIT</td>
      <td colspan="3" class="spo-body-cell">{units}</td>
    </tr>
  </tbody>
</table>"#
    )
}

pub fn render_spo_print_html(
    doc: &SpoDocModel,
    rsud_logo_data_uri: &str,
    stylesheet_href: &str,
) -> String {
    let title = escape_html(&doc.judul);
    let body = render_spo_body_html(doc, rsud_logo_data_uri);
    let css = escape_html(stylesheet_href);
    format!(
        r#"<!doctype html><html lang="id"><head><meta charset="utf-8"><title>SPO - {title}</title><link rel="stylesheet" href="{css}"></head><body class="spo-print-body"><div class="spo-paper">{body}</div></body></html>"#
    )
}

fn w_rpr(font: &str, sz_half_pt: u32, bold: bool, italic: bool, underline: bool) -> String {
    let b = if bold { "<w:b/>" } else { "<w:b w:val=\"0\"/>" };
    let i = if italic { "<w:i/>" } else { "" };
    let u = if underline {
        "<w:u w:val=\"single\"/>"
    } else {
        ""
    };
    format!(
        "<w:rPr><w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\" w:cs=\"{font}\"/>{b}{i}{u}<w:color w:val=\"000000\"/><w:sz w:val=\"{sz_half_pt}\"/><w:szCs w:val=\"{sz_half_pt}\"/></w:rPr>"
    )
}

fn w_run(
    text: &str,
    font: &str,
    sz_half_pt: u32,
    bold: bool,
    italic: bool,
    underline: bool,
) -> String {
    format!(
        "<w:r>{}<w:t xml:space=\"preserve\">{}</w:t></w:r>",
        w_rpr(font, sz_half_pt, bold, italic, underline),
        escape_xml(text)
    )
}

fn w_p(text: &str, font: &str, sz: u32, bold: bool, jc: &str, spacing: (u32, u32, u32)) -> String {
    let (before, after, line) = spacing;
    format!(
        "<w:p><w:pPr><w:spacing w:before=\"{before}\" w:after=\"{after}\" w:line=\"{line}\" w:lineRule=\"auto\"/><w:jc w:val=\"{jc}\"/></w:pPr>{}</w:p>",
        w_run(text, font, sz, bold, false, false)
    )
}

fn w_drawing_inline(rid: &str, doc_pr_id: u32, name: &str, cx: u32, cy: u32) -> String {
    format!(
        r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{cx}" cy="{cy}"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:docPr id="{doc_pr_id}" name="{name}"/><wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect="1"/></wp:cNvGraphicFramePr><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="{doc_pr_id}" name="{name}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
    )
}

fn w_field_instr(font: &str, sz: u32, instr: &str) -> String {
    let rpr = w_rpr(font, sz, false, false, false);
    format!(
        "<w:r>{rpr}<w:fldChar w:fldCharType=\"begin\"/></w:r><w:r>{rpr}<w:instrText xml:space=\"preserve\"> {instr} </w:instrText></w:r><w:r>{rpr}<w:fldChar w:fldCharType=\"separate\"/></w:r><w:r>{rpr}<w:t>1</w:t></w:r><w:r>{rpr}<w:fldChar w:fldCharType=\"end\"/></w:r>"
    )
}

fn build_styles_xml(default_font: &str, default_sz: u32) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:docDefaults>
    <w:rPrDefault>
      <w:rPr>
        <w:rFonts w:ascii="{default_font}" w:hAnsi="{default_font}" w:cs="{default_font}"/>
        <w:color w:val="000000"/>
        <w:sz w:val="{default_sz}"/>
        <w:szCs w:val="{default_sz}"/>
      </w:rPr>
    </w:rPrDefault>
    <w:pPrDefault>
      <w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>
    </w:pPrDefault>
  </w:docDefaults>
  <w:style w:type="paragraph" w:default="1" w:styleId="Normal">
    <w:name w:val="Normal"/>
    <w:qFormat/>
  </w:style>
</w:styles>"#
    )
}

fn borderless_tbl_pr(width_dxa: u32) -> String {
    format!(
        "<w:tblPr><w:tblW w:w=\"{width_dxa}\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/><w:tblBorders><w:top w:val=\"none\"/><w:left w:val=\"none\"/><w:bottom w:val=\"none\"/><w:right w:val=\"none\"/><w:insideH w:val=\"none\"/><w:insideV w:val=\"none\"/></w:tblBorders><w:tblCellMar><w:top w:w=\"0\" w:type=\"dxa\"/><w:left w:w=\"0\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"0\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr>"
    )
}

fn sk_ttd_table(doc: &SkDocModel, include_place_date: bool) -> String {
    let font = "Bookman Old Style";
    let mut right_col = String::new();
    if include_place_date {
        right_col.push_str(&w_p(
            "Ditetapkan di Pontianak",
            font,
            24,
            false,
            "left",
            (0, 0, 260),
        ));
        right_col.push_str(&w_p(
            &format!("pada tanggal {}", doc.tanggal_id),
            font,
            24,
            false,
            "left",
            (0, 120, 260),
        ));
    }
    right_col.push_str(&w_p(
        "PEMIMPIN BADAN LAYANAN UMUM DAERAH",
        font,
        24,
        false,
        "left",
        (0, 0, 260),
    ));
    right_col.push_str(&w_p(
        "UPT RUMAH SAKIT UMUM DAERAH SULTAN SYARIF MOHAMAD ALKADRIE KOTA PONTIANAK,",
        font,
        24,
        false,
        "left",
        (0, 0, 260),
    ));
    right_col.push_str(
        "<w:p><w:pPr><w:spacing w:before=\"1247\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/></w:pPr></w:p>",
    );
    right_col.push_str(&w_p(
        &doc.director_plain,
        font,
        24,
        false,
        "left",
        (0, 0, 260),
    ));

    format!(
        "<w:tbl>{}<w:tblGrid><w:gridCol w:w=\"3539\"/><w:gridCol w:w=\"5805\"/></w:tblGrid><w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr><w:tcW w:w=\"3539\" w:type=\"dxa\"/></w:tcPr><w:p/></w:tc><w:tc><w:tcPr><w:tcW w:w=\"5805\" w:type=\"dxa\"/></w:tcPr>{right_col}</w:tc></w:tr></w:tbl>",
        borderless_tbl_pr(9344)
    )
}

pub fn build_sk_docx(doc: &SkDocModel, pemkot_bw_png: &[u8]) -> Vec<u8> {
    let font = "Bookman Old Style";

    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="png" ContentType="image/png"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
  <Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/>
  <Override PartName="/word/header2.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/>
</Types>"#;

    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

    let doc_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/>
  <Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header2.xml"/>
  <Relationship Id="rId4" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/>
</Relationships>"#;

    let styles_xml = build_styles_xml(font, 24);

    let header1_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:p>
    <w:pPr><w:jc w:val="center"/><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>
    {}{}{}
  </w:p>
</w:hdr>"#,
        w_run("- ", font, 22, false, false, false),
        w_field_instr(font, 22, "PAGE"),
        w_run(" -", font, 22, false, false, false),
    );

    let header2_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:p/>
</w:hdr>"#;

    let kop_table = format!(
        r#"<w:tbl>
  <w:tblPr>
    <w:tblpPr w:leftFromText="180" w:rightFromText="180" w:topFromText="0" w:bottomFromText="120" w:vertAnchor="page" w:horzAnchor="page" w:tblpX="601" w:tblpY="397"/>
    <w:tblW w:w="11338" w:type="dxa"/>
    <w:tblLayout w:type="fixed"/>
    <w:tblBorders>
      <w:top w:val="none"/>
      <w:left w:val="none"/>
      <w:bottom w:val="double" w:sz="4" w:space="0" w:color="000000"/>
      <w:right w:val="none"/>
      <w:insideH w:val="none"/>
      <w:insideV w:val="none"/>
    </w:tblBorders>
    <w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tblCellMar>
  </w:tblPr>
  <w:tblGrid><w:gridCol w:w="1757"/><w:gridCol w:w="7824"/><w:gridCol w:w="1757"/></w:tblGrid>
  <w:tr>
    <w:trPr><w:trHeight w:val="2030" w:hRule="atLeast"/><w:cantSplit/></w:trPr>
    <w:tc>
      <w:tcPr><w:tcW w:w="1757" w:type="dxa"/><w:vAlign w:val="center"/><w:tcBorders><w:bottom w:val="double" w:sz="4" w:space="0" w:color="000000"/></w:tcBorders><w:tcMar><w:top w:w="0" w:type="dxa"/><w:left w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tcMar></w:tcPr>
      <w:p><w:pPr><w:jc w:val="center"/><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>{logo}</w:p>
    </w:tc>
    <w:tc>
      <w:tcPr><w:tcW w:w="7824" w:type="dxa"/><w:vAlign w:val="center"/><w:tcBorders><w:bottom w:val="double" w:sz="4" w:space="0" w:color="000000"/></w:tcBorders><w:tcMar><w:top w:w="0" w:type="dxa"/><w:left w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tcMar></w:tcPr>
      {l1}{l2}{l3}{l4}
      <w:p><w:pPr><w:jc w:val="center"/><w:spacing w:before="0" w:after="60" w:line="240" w:lineRule="auto"/></w:pPr>{l5a}{l5b}</w:p>
    </w:tc>
    <w:tc>
      <w:tcPr><w:tcW w:w="1757" w:type="dxa"/><w:vAlign w:val="center"/><w:tcBorders><w:bottom w:val="double" w:sz="4" w:space="0" w:color="000000"/></w:tcBorders><w:tcMar><w:top w:w="0" w:type="dxa"/><w:left w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tcMar></w:tcPr>
      <w:p/>
    </w:tc>
  </w:tr>
</w:tbl>"#,
        logo = w_drawing_inline("rId4", 1, "logo-pemkot-pontianak-bw.png", 971550, 847725),
        l1 = w_p(
            "PEMERINTAH KOTA PONTIANAK",
            font,
            36,
            true,
            "center",
            (0, 0, 240)
        ),
        l2 = w_p("DINAS KESEHATAN", font, 44, true, "center", (0, 0, 240)),
        l3 = w_p(
            "UPT RSUD SULTAN SYARIF MOHAMAD ALKADRIE",
            font,
            29,
            true,
            "center",
            (0, 20, 240)
        ),
        l4 = w_p(
            "Jalan Komodor Yos Sudarso, Kode Pos 78113 Telp. (0561) 8128963",
            font,
            18,
            false,
            "center",
            (0, 0, 220)
        ),
        l5a = w_run(
            "E-mail : rsudssma@pontianakkota.go.id Website : ",
            font,
            18,
            false,
            false,
            false,
        ),
        l5b = w_run(
            "https://rsud.pontianakkota.go.id/",
            font,
            18,
            false,
            false,
            true,
        ),
    );

    let title_block = [
        w_p(
            "KEPUTUSAN PEMIMPIN BADAN LAYANAN UMUM DAERAH",
            font,
            24,
            false,
            "center",
            (120, 0, 276),
        ),
        w_p(
            "UPT RUMAH SAKIT UMUM DAERAH SULTAN SYARIF MOHAMAD ALKADRIE",
            font,
            24,
            false,
            "center",
            (0, 0, 276),
        ),
        w_p("KOTA PONTIANAK", font, 24, false, "center", (0, 0, 276)),
        w_p(
            &format!("NOMOR {}", doc.nomor_body),
            font,
            24,
            false,
            "center",
            (160, 0, 276),
        ),
        w_p("TENTANG", font, 24, false, "center", (160, 0, 276)),
        w_p(&doc.tentang_upper, font, 24, false, "center", (60, 0, 276)),
        w_p(
            "PEMIMPIN BADAN LAYANAN UMUM DAERAH",
            font,
            24,
            false,
            "center",
            (180, 0, 276),
        ),
        w_p(
            "UPT RUMAH SAKIT UMUM DAERAH SULTAN SYARIF MOHAMAD ALKADRIE",
            font,
            24,
            false,
            "center",
            (0, 0, 276),
        ),
        w_p("KOTA PONTIANAK,", font, 24, false, "center", (0, 140, 276)),
    ]
    .join("");

    let mut konsiderans_rows = String::new();
    let menimbang_items: Vec<&str> = if doc.menimbang.is_empty() {
        vec!["—"]
    } else {
        doc.menimbang.iter().map(String::as_str).collect()
    };
    for (i, item) in menimbang_items.iter().enumerate() {
        let lbl = if i == 0 { "Menimbang" } else { "" };
        let col = if i == 0 { ":" } else { "" };
        let idx = format!("{}.", (b'a' + (i as u8 % 26)) as char);
        konsiderans_rows.push_str(&format!(
            "<w:tr><w:tc><w:tcPr><w:tcW w:w=\"1871\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"255\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"568\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"6661\" w:type=\"dxa\"/></w:tcPr>{}</w:tc></w:tr>",
            w_p(lbl, font, 24, false, "left", (0, 60, 276)),
            w_p(col, font, 24, false, "left", (0, 60, 276)),
            w_p(&idx, font, 24, false, "left", (0, 60, 276)),
            w_p(item, font, 24, false, "both", (0, 60, 276)),
        ));
    }
    let mengingat_items: Vec<&str> = if doc.mengingat.is_empty() {
        vec!["—"]
    } else {
        doc.mengingat.iter().map(String::as_str).collect()
    };
    for (i, item) in mengingat_items.iter().enumerate() {
        let lbl = if i == 0 { "Mengingat" } else { "" };
        let col = if i == 0 { ":" } else { "" };
        let idx = format!("{}.", i + 1);
        let top = if i == 0 { 100 } else { 0 };
        konsiderans_rows.push_str(&format!(
            "<w:tr><w:tc><w:tcPr><w:tcW w:w=\"1871\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"255\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"568\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"6661\" w:type=\"dxa\"/></w:tcPr>{}</w:tc></w:tr>",
            w_p(lbl, font, 24, false, "left", (top, 60, 276)),
            w_p(col, font, 24, false, "left", (top, 60, 276)),
            w_p(&idx, font, 24, false, "left", (top, 60, 276)),
            w_p(item, font, 24, false, "both", (top, 60, 276)),
        ));
    }
    let konsiderans_table = format!(
        "<w:tbl>{}<w:tblGrid><w:gridCol w:w=\"1871\"/><w:gridCol w:w=\"255\"/><w:gridCol w:w=\"568\"/><w:gridCol w:w=\"6661\"/></w:tblGrid>{konsiderans_rows}</w:tbl>",
        borderless_tbl_pr(9355)
    );

    let memutuskan_p = w_p("MEMUTUSKAN:", font, 24, false, "center", (160, 140, 276));

    let mut diktum_rows = format!(
        "<w:tr><w:tc><w:tcPr><w:tcW w:w=\"1871\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"255\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"7228\" w:type=\"dxa\"/></w:tcPr>{}</w:tc></w:tr>",
        w_p("Menetapkan", font, 22, false, "left", (0, 80, 260)),
        w_p(":", font, 22, false, "left", (0, 80, 260)),
        w_p(&doc.menetapkan, font, 22, false, "both", (0, 80, 260)),
    );
    for (i, item) in doc.diktum.iter().enumerate() {
        let lbl = diktum_ordinal_label(i);
        diktum_rows.push_str(&format!(
            "<w:tr><w:tc><w:tcPr><w:tcW w:w=\"1871\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"255\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"7228\" w:type=\"dxa\"/></w:tcPr>{}</w:tc></w:tr>",
            w_p(&lbl, font, 22, false, "left", (80, 60, 260)),
            w_p(":", font, 22, false, "left", (80, 60, 260)),
            w_p(item, font, 22, false, "both", (80, 60, 260)),
        ));
    }
    let diktum_table = format!(
        "<w:tbl>{}<w:tblGrid><w:gridCol w:w=\"1871\"/><w:gridCol w:w=\"255\"/><w:gridCol w:w=\"7228\"/></w:tblGrid>{diktum_rows}</w:tbl>",
        borderless_tbl_pr(9354)
    );

    let spacer_before_ttd = "<w:p><w:pPr><w:spacing w:before=\"280\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/></w:pPr></w:p>";
    let main_ttd = sk_ttd_table(doc, true);

    let lampiran_xml = if doc.has_lampiran {
        let hdr_lines = [
            "LAMPIRAN",
            "KEPUTUSAN PEMIMPIN",
            "BADAN LAYANAN UMUM DAERAH",
            "UPT RUMAH SAKIT UMUM DAERAH",
            "SULTAN SYARIF MOHAMAD ALKADRIE",
            "KOTA PONTIANAK",
        ]
        .into_iter()
        .map(|l| w_p(l, font, 20, false, "left", (0, 0, 230)))
        .chain([
            w_p(
                &format!("NOMOR {}", doc.nomor_body),
                font,
                20,
                false,
                "left",
                (0, 0, 230),
            ),
            w_p("TENTANG", font, 20, false, "left", (0, 0, 230)),
            w_p(&doc.tentang_upper, font, 20, false, "left", (0, 0, 230)),
        ])
        .collect::<Vec<_>>()
        .join("");

        let hdr_tbl = format!(
            "<w:tbl>{}<w:tblGrid><w:gridCol w:w=\"4106\"/><w:gridCol w:w=\"5238\"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w=\"4106\" w:type=\"dxa\"/></w:tcPr><w:p/></w:tc><w:tc><w:tcPr><w:tcW w:w=\"5238\" w:type=\"dxa\"/></w:tcPr>{hdr_lines}</w:tc></w:tr></w:tbl>",
            borderless_tbl_pr(9344)
        );

        let grid_borders = "<w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/><w:left w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/><w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/><w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/><w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>";
        let grid_header = format!(
            "<w:tr><w:trPr><w:tblHeader/><w:cantSplit/></w:trPr><w:tc><w:tcPr><w:tcW w:w=\"720\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"4312\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"4312\" w:type=\"dxa\"/></w:tcPr>{}</w:tc></w:tr>",
            w_p("No", font, 22, false, "center", (40, 40, 240)),
            w_p("Jabatan / Peran", font, 22, false, "center", (40, 40, 240)),
            w_p("Nama", font, 22, false, "center", (40, 40, 240)),
        );
        let grid_rows = if doc.lampiran_rows.is_empty() {
            format!(
                "<w:tr><w:tc><w:tcPr><w:tcW w:w=\"720\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"4312\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"4312\" w:type=\"dxa\"/></w:tcPr>{}</w:tc></w:tr>",
                w_p("1", font, 22, false, "center", (40, 40, 240)),
                w_p("—", font, 22, false, "left", (40, 40, 240)),
                w_p("—", font, 22, false, "left", (40, 40, 240)),
            )
        } else {
            doc.lampiran_rows
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    format!(
                        "<w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr><w:tcW w:w=\"720\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"4312\" w:type=\"dxa\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"4312\" w:type=\"dxa\"/></w:tcPr>{}</w:tc></w:tr>",
                        w_p(&(i + 1).to_string(), font, 22, false, "center", (40, 40, 240)),
                        w_p(&r.peran, font, 22, false, "left", (40, 40, 240)),
                        w_p(&r.nama, font, 22, false, "left", (40, 40, 240)),
                    )
                })
                .collect::<Vec<_>>()
                .join("")
        };
        let grid_tbl = format!(
            "<w:tbl><w:tblPr><w:tblW w:w=\"9344\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/><w:tblBorders>{grid_borders}</w:tblBorders><w:tblCellMar><w:top w:w=\"60\" w:type=\"dxa\"/><w:left w:w=\"100\" w:type=\"dxa\"/><w:bottom w:w=\"60\" w:type=\"dxa\"/><w:right w:w=\"100\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w=\"720\"/><w:gridCol w:w=\"4312\"/><w:gridCol w:w=\"4312\"/></w:tblGrid>{grid_header}{grid_rows}</w:tbl>"
        );
        let ljudul = w_p(
            &doc.lampiran_judul,
            font,
            24,
            false,
            "center",
            (240, 140, 276),
        );
        let lamp_ttd = sk_ttd_table(doc, false);
        format!(
            "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>{hdr_tbl}{ljudul}{grid_tbl}{spacer_before_ttd}{lamp_ttd}"
        )
    } else {
        String::new()
    };

    let document_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
  <w:body>
    {kop_table}
    {title_block}
    {konsiderans_table}
    {memutuskan_p}
    {diktum_table}
    {spacer_before_ttd}
    {main_ttd}
    {lampiran_xml}
    <w:sectPr>
      <w:headerReference w:type="default" r:id="rId2"/>
      <w:headerReference w:type="first" r:id="rId3"/>
      <w:pgSz w:w="12189" w:h="18709" w:orient="portrait"/>
      <w:pgMar w:top="1417" w:right="1418" w:bottom="1417" w:left="1417" w:header="102" w:footer="624" w:gutter="0"/>
      <w:titlePg/>
    </w:sectPr>
  </w:body>
</w:document>"#
    );

    write_stored_zip(&[
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", root_rels.as_bytes()),
        ("word/_rels/document.xml.rels", doc_rels.as_bytes()),
        ("word/styles.xml", styles_xml.as_bytes()),
        ("word/header1.xml", header1_xml.as_bytes()),
        ("word/header2.xml", header2_xml.as_bytes()),
        ("word/media/image1.png", pemkot_bw_png),
        ("word/document.xml", document_xml.as_bytes()),
    ])
}

pub fn build_spo_docx(doc: &SpoDocModel, rsud_logo_png: &[u8]) -> Vec<u8> {
    let font = "Aptos";

    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="png" ContentType="image/png"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
</Types>"#;

    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

    let doc_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/>
</Relationships>"#;

    let styles_xml = build_styles_xml(font, 24);
    let borders = "<w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/><w:left w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/><w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/><w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/><w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>";

    let r0 = format!(
        r#"<w:tr>
  <w:trPr><w:tblHeader/><w:cantSplit/></w:trPr>
  <w:tc>
    <w:tcPr><w:tcW w:w="2650" w:type="dxa"/><w:vMerge w:val="restart"/><w:vAlign w:val="center"/></w:tcPr>
    {rsud_hdr}
    <w:p><w:pPr><w:jc w:val="center"/><w:spacing w:before="60" w:after="60" w:line="240" w:lineRule="auto"/></w:pPr>{logo}</w:p>
    <w:p><w:pPr><w:jc w:val="center"/><w:spacing w:before="20" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>{motto}</w:p>
  </w:tc>
  <w:tc>
    <w:tcPr><w:tcW w:w="7556" w:type="dxa"/><w:gridSpan w:val="3"/><w:vAlign w:val="center"/></w:tcPr>
    {judul_p}
  </w:tc>
</w:tr>"#,
        rsud_hdr = w_p(
            "UPT RSUD Sultan Syarif Mohamad Alkadrie",
            font,
            24,
            false,
            "center",
            (0, 20, 240)
        ),
        logo = w_drawing_inline("rId2", 1, "logo-rsud-ssma-clean.png", 756000, 756000),
        motto = w_run("Kepuasan anda Prioritas kami", font, 20, false, true, false),
        judul_p = w_p(&doc.judul, font, 24, false, "center", (40, 40, 260)),
    );

    let r1 = format!(
        r#"<w:tr>
  <w:trPr><w:tblHeader/><w:cantSplit/></w:trPr>
  <w:tc><w:tcPr><w:tcW w:w="2650" w:type="dxa"/><w:vMerge/></w:tcPr><w:p/></w:tc>
  <w:tc><w:tcPr><w:tcW w:w="3260" w:type="dxa"/><w:vAlign w:val="top"/></w:tcPr>{nodok_lbl}{nodok_val}</w:tc>
  <w:tc><w:tcPr><w:tcW w:w="2040" w:type="dxa"/><w:vAlign w:val="top"/></w:tcPr>{rev_lbl}{rev_val}</w:tc>
  <w:tc><w:tcPr><w:tcW w:w="2256" w:type="dxa"/><w:vAlign w:val="top"/></w:tcPr>{hal_lbl}<w:p><w:pPr><w:spacing w:before="20" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>{hal_p1}{hal_sep}{hal_p2}</w:p></w:tc>
</w:tr>"#,
        nodok_lbl = w_p("No. Dokumentasi :", font, 24, false, "left", (0, 0, 240)),
        nodok_val = w_p(&doc.nomor_dokumen, font, 24, false, "left", (20, 0, 240)),
        rev_lbl = w_p("No. Revisi :", font, 24, false, "left", (0, 0, 240)),
        rev_val = w_p(&doc.no_revisi, font, 24, false, "left", (20, 0, 240)),
        hal_lbl = w_p("Halaman :", font, 24, false, "left", (0, 0, 240)),
        hal_p1 = w_field_instr(font, 24, "PAGE"),
        hal_sep = w_run(" / ", font, 24, false, false, false),
        hal_p2 = w_field_instr(font, 24, "NUMPAGES"),
    );

    let r2 = format!(
        r#"<w:tr>
  <w:trPr><w:cantSplit/></w:trPr>
  <w:tc><w:tcPr><w:tcW w:w="2650" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr>{spo_l1}{spo_l2}</w:tc>
  <w:tc><w:tcPr><w:tcW w:w="3260" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr>{tgl_lbl}{tgl_val}</w:tc>
  <w:tc><w:tcPr><w:tcW w:w="4296" w:type="dxa"/><w:gridSpan w:val="2"/><w:vAlign w:val="top"/></w:tcPr>
    {dir_lbl}
    <w:p><w:pPr><w:spacing w:before="1134" w:after="0" w:line="20" w:lineRule="exact"/></w:pPr></w:p>
    <w:p><w:pPr><w:jc w:val="center"/><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>{dir_name_r}</w:p>
    {dir_nip_p}
  </w:tc>
</w:tr>"#,
        spo_l1 = w_p("STANDAR PROSEDUR", font, 24, false, "center", (0, 0, 240)),
        spo_l2 = w_p("OPERASIONAL", font, 24, false, "center", (0, 0, 240)),
        tgl_lbl = w_p("Tanggal terbit :", font, 24, false, "center", (0, 0, 240)),
        tgl_val = w_p(
            &doc.tanggal_terbit_id,
            font,
            24,
            false,
            "center",
            (20, 0, 240)
        ),
        dir_lbl = w_p("Direktur,", font, 24, false, "center", (0, 0, 240)),
        dir_name_r = w_run(&doc.director_name, font, 24, false, false, true),
        dir_nip_p = w_p(
            &format!("NIP. {}", doc.director_nip),
            font,
            24,
            false,
            "center",
            (0, 0, 240)
        ),
    );

    let section_row = |label: &str, content_xml: String| {
        format!(
            "<w:tr><w:tc><w:tcPr><w:tcW w:w=\"2650\" w:type=\"dxa\"/><w:vAlign w:val=\"top\"/></w:tcPr>{}</w:tc><w:tc><w:tcPr><w:tcW w:w=\"7556\" w:type=\"dxa\"/><w:gridSpan w:val=\"3\"/><w:vAlign w:val=\"top\"/></w:tcPr>{content_xml}</w:tc></w:tr>",
            w_p(label, font, 24, false, "center", (40, 40, 260)),
        )
    };

    let prosedur_xml = if doc.prosedur_steps.is_empty() {
        w_p("—", font, 24, false, "left", (40, 40, 260))
    } else {
        doc.prosedur_steps
            .iter()
            .enumerate()
            .map(|(i, s)| {
                w_p(
                    &format!("{}. {s}", i + 1),
                    font,
                    24,
                    false,
                    "both",
                    (20, 40, 260),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let body_rows = [
        section_row(
            "PENGERTIAN",
            w_p(&doc.pengertian, font, 24, false, "both", (40, 40, 260)),
        ),
        section_row(
            "TUJUAN",
            w_p(&doc.tujuan, font, 24, false, "both", (40, 40, 260)),
        ),
        section_row(
            "KEBIJAKAN",
            w_p(&doc.kebijakan, font, 24, false, "both", (40, 40, 260)),
        ),
        section_row("PROSEDUR", prosedur_xml),
        section_row(
            "UNIT TERKAIT",
            w_p(&doc.unit_terkait, font, 24, false, "left", (40, 40, 260)),
        ),
    ]
    .join("");

    let document_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
  <w:body>
    <w:tbl>
      <w:tblPr>
        <w:tblW w:w="10206" w:type="dxa"/>
        <w:tblLayout w:type="fixed"/>
        <w:tblBorders>{borders}</w:tblBorders>
        <w:tblCellMar><w:top w:w="80" w:type="dxa"/><w:left w:w="110" w:type="dxa"/><w:bottom w:w="80" w:type="dxa"/><w:right w:w="110" w:type="dxa"/></w:tblCellMar>
      </w:tblPr>
      <w:tblGrid><w:gridCol w:w="2650"/><w:gridCol w:w="3260"/><w:gridCol w:w="2040"/><w:gridCol w:w="2256"/></w:tblGrid>
      {r0}{r1}{r2}{body_rows}
    </w:tbl>
    <w:sectPr>
      <w:pgSz w:w="11906" w:h="16838" w:orient="portrait"/>
      <w:pgMar w:top="850" w:right="850" w:bottom="850" w:left="850" w:header="400" w:footer="400" w:gutter="0"/>
    </w:sectPr>
  </w:body>
</w:document>"#
    );

    write_stored_zip(&[
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", root_rels.as_bytes()),
        ("word/_rels/document.xml.rels", doc_rels.as_bytes()),
        ("word/styles.xml", styles_xml.as_bytes()),
        ("word/media/image1.png", rsud_logo_png),
        ("word/document.xml", document_xml.as_bytes()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extract_zip_entry(zip: &[u8], target: &str) -> Option<Vec<u8>> {
        let mut pos = 0;
        while pos + 30 <= zip.len() {
            let sig = u32::from_le_bytes([zip[pos], zip[pos + 1], zip[pos + 2], zip[pos + 3]]);
            if sig != 0x0403_4B50 {
                break;
            }
            let comp_size =
                u32::from_le_bytes([zip[pos + 18], zip[pos + 19], zip[pos + 20], zip[pos + 21]])
                    as usize;
            let name_len = u16::from_le_bytes([zip[pos + 26], zip[pos + 27]]) as usize;
            let extra_len = u16::from_le_bytes([zip[pos + 28], zip[pos + 29]]) as usize;
            let name_start = pos + 30;
            let name_end = name_start + name_len;
            let data_start = name_end + extra_len;
            let data_end = data_start + comp_size;
            if data_end > zip.len() {
                break;
            }
            if &zip[name_start..name_end] == target.as_bytes() {
                return Some(zip[data_start..data_end].to_vec());
            }
            pos = data_end;
        }
        None
    }

    #[test]
    fn normalizes_signatory_and_strips_titles() {
        assert_eq!(
            normalize_plain_signatory_name("dr. Eva Nurfarihah, Sp.THT-KL, M.Kes"),
            "EVA NURFARIHAH"
        );
        assert_eq!(
            normalize_plain_signatory_name("Prof. Dr. H. Ahmad Yani, MARS"),
            "AHMAD YANI"
        );
        assert_eq!(
            normalize_plain_signatory_name("drg. R. Siti Rahma, S.KG"),
            "SITI RAHMA"
        );
        assert_eq!(normalize_plain_signatory_name("Ratna Dewi"), "RATNA DEWI");
        assert_eq!(normalize_plain_signatory_name(""), "EVA NURFARIHAH");
    }

    #[test]
    fn normalizes_sk_numbers_and_dedup_keys() {
        assert_eq!(
            normalize_sk_number_body("AUREKA", "", None, 2026),
            (None, "XX / UPT RSUD-SSMA / TAHUN 2026".to_string())
        );
        assert_eq!(
            normalize_sk_number_body(
                "AUREKA",
                "",
                Some("NOMOR: 05 / UPT RSUD-PTK / TAHUN 2026"),
                2026
            ),
            (Some(5), "05 / UPT RSUD-SSMA / TAHUN 2026".to_string())
        );
        assert_eq!(
            normalize_sk_number_body("MANUAL", "5", None, 2026),
            (Some(5), "05 / UPT RSUD-SSMA / TAHUN 2026".to_string())
        );
        assert_eq!(
            normalize_sk_number_body("MANUAL", "100", None, 2026),
            (Some(100), "100 / UPT RSUD-SSMA / TAHUN 2026".to_string())
        );
        assert_eq!(
            normalize_sk_number_body(
                "MANUAL",
                "NOMOR NOMOR: 15 / UPT RSUD-SSMA / TAHUN 2026",
                None,
                2026
            ),
            (Some(15), "15 / UPT RSUD-SSMA / TAHUN 2026".to_string())
        );
        assert_eq!(
            normalize_sk_number_body("MANUAL", "NOMOR: 15/UPT RSUD-PTK/TAHUN 2027", None, 2026),
            (Some(15), "15 / UPT RSUD-SSMA / TAHUN 2027".to_string())
        );
        assert_eq!(
            sk_number_dedup_key("05 / UPT RSUD-SSMA / TAHUN 2026"),
            sk_number_dedup_key("NOMOR 5/UPT RSUD-PTK/TAHUN 2026")
        );
    }

    #[test]
    fn strips_duplicate_list_and_diktum_prefixes() {
        assert_eq!(strip_alpha_prefix("a. bahwa pelayanan"), "bahwa pelayanan");
        assert_eq!(strip_alpha_prefix("b) bahwa mutu"), "bahwa mutu");
        assert_eq!(strip_alpha_prefix("bahwa tetap"), "bahwa tetap");
        assert_eq!(strip_numeric_prefix("1. UU 17/2023"), "UU 17/2023");
        assert_eq!(strip_numeric_prefix("12) Perwali"), "Perwali");
        assert_eq!(
            strip_diktum_prefix("KESATU : Membentuk tim"),
            "Membentuk tim"
        );
        assert_eq!(strip_diktum_prefix("KEENAM - Melaporkan"), "Melaporkan");
        assert_eq!(diktum_ordinal_label(0), "KESATU");
        assert_eq!(diktum_ordinal_label(11), "KEDUA BELAS");
    }

    #[test]
    fn parses_nara_sk_reply_into_sections() {
        let reply = r#"**Menimbang:**
a. bahwa rumah sakit perlu tim manajemen risiko;
b. bahwa perlu penetapan Direktur;
**Mengingat:**
1. Undang-Undang Nomor 17 Tahun 2023 tentang Kesehatan;
MEMUTUSKAN:
Menetapkan: SK Tim
KESATU: Membentuk Tim Manajemen Risiko.
KEDUA: Keputusan ini berlaku sejak ditetapkan."#;
        let parsed = parse_nara_sk_draft("Pembentukan Tim Manajemen Risiko", reply);
        assert_eq!(parsed["tentang"], "PEMBENTUKAN TIM MANAJEMEN RISIKO");
        assert_eq!(parsed["menimbang"].as_array().map(Vec::len), Some(2));
        assert_eq!(parsed["mengingat"].as_array().map(Vec::len), Some(1));
        assert_eq!(parsed["diktum"].as_array().map(Vec::len), Some(2));
        assert_eq!(parsed["diktum"][0], "Membentuk Tim Manajemen Risiko.");
    }

    #[test]
    fn sk_docx_and_html_match_official_tata_naskah() {
        let fake_png = b"\x89PNG\r\n\x1a\nFAKEPEMKOTBW";
        let input = json!({
            "source": "MANUAL",
            "nomor_manual": "NOMOR: 1 / UPT RSUD-SSMA / TAHUN 2026",
            "tentang": "Pembentukan Tim Mutu",
            "tanggal_penetapan": "2026-01-05",
            "menimbang": ["a. bahwa pelayanan bermutu wajib dijaga;"],
            "mengingat": ["1. Undang-Undang Nomor 17 Tahun 2023 tentang Kesehatan;"],
            "diktum": ["KESATU: Menetapkan Tim Mutu RS."],
            "has_lampiran": true,
            "lampiran_judul": "SUSUNAN TIM MUTU",
            "lampiran_rows": [{"peran": "Ketua", "nama": "dr. Contoh"}]
        });
        let model = SkDocModel::from_value(&input, "dr. Eva Nurfarihah, Sp.THT-KL, M.Kes");
        assert_eq!(model.nomor_body, "01 / UPT RSUD-SSMA / TAHUN 2026");
        assert_eq!(model.director_plain, "EVA NURFARIHAH");
        assert_eq!(model.tanggal_id, "5 Januari 2026");
        assert!(model.menetapkan.contains("TENTANG PEMBENTUKAN TIM MUTU."));

        let zip = build_sk_docx(&model, fake_png);
        assert_eq!(&zip[..4], b"PK\x03\x04");
        assert_eq!(
            extract_zip_entry(&zip, "word/media/image1.png").as_deref(),
            Some(fake_png.as_slice())
        );

        let doc_xml =
            String::from_utf8(extract_zip_entry(&zip, "word/document.xml").unwrap_or_default())
                .unwrap_or_default();
        assert!(doc_xml.contains("w:w=\"12189\" w:h=\"18709\" w:orient=\"portrait\""));
        assert!(doc_xml.contains("w:top=\"1417\" w:right=\"1418\" w:bottom=\"1417\" w:left=\"1417\" w:header=\"102\" w:footer=\"624\""));
        assert!(doc_xml.contains("<w:titlePg/>"));
        assert!(doc_xml.contains("w:w=\"11338\""));
        assert!(doc_xml.contains("w:tblpX=\"601\" w:tblpY=\"397\""));
        assert!(doc_xml.contains("w:w=\"1757\"/><w:gridCol w:w=\"7824\"/><w:gridCol w:w=\"1757\""));
        assert!(doc_xml.contains("w:trHeight w:val=\"2030\""));
        assert!(doc_xml.contains("cx=\"971550\" cy=\"847725\""));
        assert!(doc_xml.contains("Bookman Old Style"));
        assert!(doc_xml.contains("rsudssma@pontianakkota.go.id"));
        assert!(doc_xml.contains("https://rsud.pontianakkota.go.id/"));
        assert!(!doc_xml.contains("Kalimantan Barat"));
        assert!(!doc_xml.contains("rsudssma.pontianak.go.id"));
        assert!(!doc_xml.contains("UNIT PELAKSANA TEKNIS"));
        assert!(!doc_xml.contains("UPT RSUD-PTK"));
        assert!(doc_xml.contains("NOMOR 01 / UPT RSUD-SSMA / TAHUN 2026"));
        assert!(doc_xml.contains("MEMUTUSKAN:"));
        assert!(doc_xml.contains("pada tanggal 5 Januari 2026"));
        assert!(!doc_xml.contains("Pada tanggal"));
        assert!(doc_xml.contains("EVA NURFARIHAH"));
        assert!(!doc_xml.contains("Sp.THT-KL"));
        assert!(doc_xml.contains("w:br w:type=\"page\""));
        assert!(doc_xml.contains("w:sz w:val=\"20\""));

        let hdr1 =
            String::from_utf8(extract_zip_entry(&zip, "word/header1.xml").unwrap_or_default())
                .unwrap_or_default();
        assert!(hdr1.contains("PAGE"));
        assert!(hdr1.contains("- "));

        let html = render_sk_body_html(&model, "data:image/png;base64,AA==");
        assert!(html.contains("UPT RUMAH SAKIT UMUM DAERAH SULTAN SYARIF MOHAMAD ALKADRIE"));
        assert!(html.contains("NOMOR 01 / UPT RSUD-SSMA / TAHUN 2026"));
        assert!(html.contains("MEMUTUSKAN:"));
        assert!(html.contains("pada tanggal 5 Januari 2026"));
        assert!(html.contains("EVA NURFARIHAH"));
        assert!(!html.contains("Kalimantan Barat"));
        assert!(!html.contains("UNIT PELAKSANA TEKNIS"));
        assert!(!html.contains("UPT RSUD-PTK"));
    }

    #[test]
    fn spo_docx_and_html_repeat_only_first_two_header_rows() {
        let fake_png = b"\x89PNG\r\n\x1a\nFAKERSUDLOGO";
        let input = json!({
            "judul": "Validasi Data Mutu",
            "nomor_dokumen": "001 / UPT RSUD-SSMA / SPO / 2026",
            "no_revisi": "00",
            "tanggal_terbit": "2026-01-05",
            "pengertian": "Pengertian uji",
            "tujuan": "Tujuan uji",
            "kebijakan": "Kebijakan uji",
            "prosedur_steps": ["1. Siapkan data", "2. Validasi data"],
            "unit_terkait": ["IGD", "Komite Mutu"]
        });
        let model = SpoDocModel::from_value(
            &input,
            "dr. Eva Nurfarihah, Sp.THT-KL, M.Kes",
            "197405272002122001",
        );
        let zip = build_spo_docx(&model, fake_png);
        assert_eq!(
            extract_zip_entry(&zip, "word/media/image1.png").as_deref(),
            Some(fake_png.as_slice())
        );
        let doc_xml =
            String::from_utf8(extract_zip_entry(&zip, "word/document.xml").unwrap_or_default())
                .unwrap_or_default();
        assert!(doc_xml.contains("w:w=\"11906\" w:h=\"16838\" w:orient=\"portrait\""));
        assert!(doc_xml.contains("Aptos"));
        assert_eq!(doc_xml.matches("<w:tblHeader/>").count(), 2);
        let r2_pos = doc_xml.find("STANDAR PROSEDUR").unwrap_or(0);
        let last_hdr = doc_xml.rfind("<w:tblHeader/>").unwrap_or(usize::MAX);
        assert!(last_hdr < r2_pos);

        let html = render_spo_body_html(&model, "data:image/png;base64,BB==");
        let thead_end = html.find("</thead>").unwrap_or(0);
        let tbody_start = html.find("<tbody>").unwrap_or(0);
        assert!(thead_end > 0 && thead_end < tbody_start);
        assert_eq!(html[..thead_end].matches("<tr").count(), 2);
        assert!(!html[..thead_end].contains("STANDAR PROSEDUR"));
        assert!(html[tbody_start..].contains("STANDAR PROSEDUR"));
    }

    #[test]
    fn crc32_matches_standard_vector() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn extract_year_from_date_handles_valid_and_invalid() {
        assert_eq!(extract_year_from_date("2027-03-14", 2026), 2027);
        assert_eq!(extract_year_from_date("", 2026), 2026);
        assert_eq!(extract_year_from_date("invalid", 2025), 2025);
    }
}
