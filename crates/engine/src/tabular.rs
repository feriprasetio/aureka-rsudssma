//! Active Excel paste, reviewed source column matching, bounded retries and CSV projection.
//! Pure functions; no upload, storage, network retry or permission enforcement.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use unicode_normalization::UnicodeNormalization;

const FORMAT: &str = "Format tidak dikenali. Salin rentang sel langsung dari Excel agar kolom dipisahkan tab, lalu tempel di sini.";
const QUOTE: &str =
    "Ada tanda petik yang tidak berpasangan. Periksa isi sel di Excel lalu salin ulang.";
const EMPTY: &str = "Tempelan harus berisi satu baris header dan minimal satu baris data.";
const LIMIT: &str = "Maksimal 500 baris per tempelan. Bagi data menjadi beberapa kelompok.";
const UNKNOWN: &str = "Ada header yang tidak cocok dengan header aktif unit. Ubah kolom sumber atau pilih rentang yang tepat; kolom tidak akan ditebak otomatis.";
const DUPLICATE: &str = "Ada header ganda. Perbaiki nama kolom sebelum menggunakan data.";

fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}
fn collapse(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
pub fn exact_header(s: &str) -> String {
    collapse(
        &s.nfd()
            .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
            .collect::<String>()
            .replace('\u{00a0}', " "),
    )
}
pub fn excel_header(s: &str) -> String {
    collapse(&s.nfkc().collect::<String>())
}

pub fn delimited(text: &str, delimiter: char) -> Result<Vec<Vec<String>>, &'static str> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' && quoted && chars.peek() == Some(&'"') {
            field.push('"');
            chars.next();
        } else if c == '"' {
            quoted = !quoted;
        } else if c == delimiter && !quoted {
            row.push(std::mem::take(&mut field));
        } else if matches!(c, '\r' | '\n') && !quoted {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut field));
            if row.iter().any(|s| !trim(s).is_empty()) {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
        } else {
            field.push(c);
        }
    }
    if quoted {
        return Err(QUOTE);
    }
    row.push(field);
    if row.iter().any(|s| !trim(s).is_empty()) {
        rows.push(row);
    }
    Ok(rows)
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Paste {
    pub headers: Vec<String>,
    pub matched_headers: Vec<String>,
    pub unknown_headers: Vec<String>,
    pub duplicate_headers: Vec<String>,
    pub rows: Vec<PasteRow>,
    pub errors: Vec<String>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PasteRow {
    pub source_row: usize,
    pub values: BTreeMap<String, String>,
    pub cells: Vec<String>,
}

fn dedup(v: &mut Vec<String>) {
    let mut seen = BTreeSet::new();
    v.retain(|s| seen.insert(s.clone()));
}

/// Caller applies byte limit before parsing and rejects any nonempty errors.
pub fn paste(text: &str, allowed: &[String]) -> Paste {
    let mut result = Paste::default();
    let clean = trim(text.strip_prefix('\u{feff}').unwrap_or(text));
    if clean.is_empty() {
        return result;
    }
    if !clean.split('\n').next().unwrap_or_default().contains('\t') {
        result.errors.push(FORMAT.into());
        return result;
    }
    let mut matrix = match delimited(clean, '\t') {
        Ok(v) => v,
        Err(e) => {
            result.errors.push(e.into());
            return result;
        }
    };
    if matrix.is_empty() {
        result.errors.push(EMPTY.into());
        return result;
    }
    result.headers = matrix
        .remove(0)
        .into_iter()
        .map(|h| trim(&h).to_owned())
        .collect();
    if matrix.is_empty() {
        result.errors.push(EMPTY.into());
        return result;
    }
    if matrix.len() > 500 {
        result.errors.push(LIMIT.into());
    }
    let mut map = BTreeMap::new();
    for h in allowed {
        let key = exact_header(h);
        if !key.is_empty() {
            map.entry(key).or_insert(h);
        }
    }
    let mut seen = BTreeSet::new();
    let mut mapped = Vec::new();
    for h in &result.headers {
        let key = exact_header(h);
        if key.is_empty() {
            result.unknown_headers.push("(header kosong)".into());
            mapped.push(None);
            continue;
        }
        if !seen.insert(key.clone()) {
            result.duplicate_headers.push(h.clone());
        }
        if let Some(header) = map.get(&key) {
            result.matched_headers.push((*header).clone());
            mapped.push(Some(*header));
        } else {
            result.unknown_headers.push(h.clone());
            mapped.push(None);
        }
    }
    if result
        .matched_headers
        .iter()
        .map(|h| exact_header(h))
        .collect::<BTreeSet<_>>()
        .len()
        != result.matched_headers.len()
    {
        result
            .duplicate_headers
            .push("Nama kolom yang sama muncul lebih dari sekali".into());
    }
    if !result.unknown_headers.is_empty() {
        result.errors.push(UNKNOWN.into());
    }
    if !result.duplicate_headers.is_empty() {
        result.errors.push(DUPLICATE.into());
    }
    dedup(&mut result.unknown_headers);
    dedup(&mut result.duplicate_headers);
    result.rows = matrix
        .into_iter()
        .take(500)
        .enumerate()
        .map(|(i, cells)| {
            let values = mapped
                .iter()
                .enumerate()
                .filter_map(|(j, h)| {
                    h.map(|h| {
                        (
                            h.clone(),
                            trim(cells.get(j).map(String::as_str).unwrap_or_default()).to_owned(),
                        )
                    })
                })
                .collect();
            PasteRow {
                source_row: i + 2,
                values,
                cells,
            }
        })
        .collect();
    result
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Column {
    pub index: u64,
    pub letter: String,
    pub header: String,
    pub occurrence: u64,
}

fn positive(v: &Value) -> Option<u64> {
    let n = v.as_f64()?;
    (n.fract() == 0.0 && (1.0..=9_007_199_254_740_991.0).contains(&n)).then_some(n as u64)
}

pub fn column_letter(mut index: u64) -> Option<String> {
    if index == 0 || index > 9_007_199_254_740_991 {
        return None;
    }
    let mut letters = Vec::new();
    while index > 0 {
        index -= 1;
        letters.push((b'A' + (index % 26) as u8) as char);
        index /= 26;
    }
    Some(letters.into_iter().rev().collect())
}
pub fn detect_columns(cells: &[Value]) -> Vec<Column> {
    let mut occurrences = BTreeMap::<String, u64>::new();
    cells
        .iter()
        .filter_map(|c| {
            let index = positive(&c["index"])?;
            let header = match &c["value"] {
                Value::String(s) => trim(s).to_owned(),
                Value::Number(n) => n.as_f64()?.to_string(),
                _ => return None,
            };
            let normalized = excel_header(&header);
            if normalized.is_empty() {
                return None;
            }
            let occurrence = occurrences.entry(normalized).or_default();
            *occurrence += 1;
            Some(Column {
                index,
                letter: column_letter(index)?,
                header,
                occurrence: *occurrence,
            })
        })
        .collect()
}
pub fn resolve_column<'a>(
    columns: &'a [Column],
    header: &str,
    occurrence: u64,
) -> Option<&'a Column> {
    let wanted = excel_header(header);
    if wanted.is_empty() {
        return None;
    }
    columns
        .iter()
        .find(|c| c.occurrence == occurrence && excel_header(&c.header) == wanted)
}
pub fn rule_column<'a>(
    columns: &'a [Column],
    sheet: &str,
    header_row: u64,
    rule: &Value,
) -> Option<&'a Column> {
    if !rule.is_object() || rule["mapping_status"] == "needs_review" {
        return None;
    }
    let source = &rule["transform_json"];
    if source["source_sheet"]
        .as_str()
        .is_some_and(|s| !s.is_empty() && excel_header(s) != excel_header(sheet))
    {
        return None;
    }
    if source["header_row"]
        .as_u64()
        .is_some_and(|n| n != 0 && n != header_row)
    {
        return None;
    }
    let header = rule["source_header"].as_str()?;
    if let Some(index) = positive(&source["column_index"])
        && let Some(column) = columns
            .iter()
            .find(|c| c.index == index && excel_header(&c.header) == excel_header(header))
    {
        return Some(column);
    }
    let occurrence = if rule["occurrence"].is_null() {
        1
    } else {
        positive(&rule["occurrence"])?
    };
    resolve_column(columns, header, occurrence)
}

pub fn timeout(error: &Value) -> bool {
    if !error.is_object() {
        return false;
    }
    if error["code"].as_str() == Some("57014") || error["code"].as_u64() == Some(57014) {
        return true;
    }
    let message = format!(
        "{} {}",
        error["message"].as_str().unwrap_or_default(),
        error["details"].as_str().unwrap_or_default()
    )
    .to_lowercase();
    [
        "statement timeout",
        "canceling statement",
        "query timeout",
        "timed out",
    ]
    .iter()
    .any(|s| message.contains(s))
}
pub fn retry_size(error: &Value, current: u64, minimum: u64) -> Option<u64> {
    (timeout(error) && minimum >= 1 && current > minimum).then(|| minimum.max(current / 2))
}

pub fn csv_cell(v: &Value) -> String {
    let mut text = match v {
        Value::Null => String::new(),
        Value::Number(n) => n
            .as_f64()
            .map(|n| n.to_string().replacen('.', ",", 1))
            .unwrap_or_default(),
        Value::String(s) => s.clone(),
        _ => v.to_string(),
    };
    if !v.is_number() && trim(&text).starts_with(['=', '+', '-', '@']) {
        text.insert(0, '\'');
    }
    if text.contains(['"', ';', ',', '\r', '\n']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}
pub fn csv_table(headers: &[Value], rows: &[Vec<Value>]) -> String {
    let mut out = String::from("\u{feff}");
    for (row_index, row) in std::iter::once(headers)
        .chain(rows.iter().map(Vec::as_slice))
        .enumerate()
    {
        if row_index != 0 {
            out.push_str("\r\n");
        }
        for (column_index, cell) in row.iter().enumerate() {
            if column_index != 0 {
                out.push(';');
            }
            out.push_str(&csv_cell(cell));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn import_and_export_keep_zero_and_reject_unknown_headers() {
        let headers = ["Nilai".into(), "Jumlah".into()];
        let p = paste("Nilai\tJumlah\n0\t5", &headers);
        assert!(p.errors.is_empty());
        assert_eq!(p.rows[0].values["Nilai"], "0");
        assert!(!paste("Nilai\tIdentitas\n0\t5", &headers).errors.is_empty());
        assert_eq!(csv_cell(&json!(" =1+2")), "' =1+2");
        assert_eq!(csv_cell(&json!(-1.5)), "\"-1,5\"");
    }
}
