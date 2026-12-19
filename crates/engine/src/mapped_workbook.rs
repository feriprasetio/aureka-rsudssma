//! Standard mapped workbooks. Hints never authorize import or resolve ambiguous columns.
use crate::{logbook_layout::ordinal, tabular::exact_header};
use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use std::sync::LazyLock;

pub fn room_date(room: u32) -> Option<&'static str> {
    Some(match room {
        8 | 32 | 37 => "Tanggal Masuk",
        10 => "Waktu Permintaan",
        21 => "Tanggal Survei",
        27 => "Pelayanan di Ruangan",
        29 => "Tanggal Lapor",
        31 => "Tanggal Berkunjung",
        34 => "Tanggal Kunjungan",
        _ => return None,
    })
}
pub fn header(code: &str) -> Option<&'static str> {
    match code {
        "27.6" => Some("Kekosongan Linen"),
        "27.12" => Some("Validitas Asesmen Keperawatan"),
        _ => None,
    }
}
pub fn exact_column<'a>(columns: &'a [Value], label: &str) -> Option<&'a str> {
    let key = exact_header(label);
    let mut found = columns
        .iter()
        .filter(|v| v["header"].as_str().is_some_and(|h| exact_header(h) == key));
    found.next().filter(|_| found.next().is_none())?["key"].as_str()
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkbookChoice<'a> {
    pub label: &'a str,
    pub source_code: Option<u32>,
    pub conflicting_codes: bool,
}
pub fn read_choice(input: &str) -> WorkbookChoice<'_> {
    static SUFFIX: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\(\s*code\s*([0-9]+)\s*\)?$").unwrap());
    let mut label = input.trim();
    let mut source_code = None;
    let mut conflicting_codes = false;
    while let Some(c) = SUFFIX.captures(label) {
        let next = c[1].parse().ok();
        conflicting_codes |= next.is_none() || source_code.is_some() && source_code != next;
        source_code = next;
        label = label[..c.get(0).unwrap().start()].trim();
    }
    WorkbookChoice {
        label,
        source_code: if conflicting_codes { None } else { source_code },
        conflicting_codes,
    }
}
fn clock(v: &Value) -> Option<f64> {
    if let Some(f) = v.as_f64() {
        return (0.0..1.0).contains(&f).then_some(f * 1440.);
    }
    static CLOCK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^([0-9]{1,2})[:.]([0-9]{2})(?::([0-9]{2}))?$").unwrap());
    let c = CLOCK.captures(v.as_str()?.trim())?;
    let h = c[1].parse::<u32>().ok()?;
    let m = c[2].parse::<u32>().ok()?;
    let s = c
        .get(3)
        .map_or(Some(0), |v| v.as_str().parse::<u32>().ok())?;
    (h < 24 && m < 60 && s < 60).then_some(f64::from(h * 60 + m) + f64::from(s) / 60.)
}
/// ISO service dates and Excel day fractions. Earlier reports are invalid.
pub fn elapsed_minutes(incident: &str, start: &Value, report: &str, end: &Value) -> Option<f64> {
    let days = ordinal(report)? - ordinal(incident)?;
    let elapsed = f64::from(days) * 1440. + clock(end)? - clock(start)?;
    (elapsed >= 0.).then_some(elapsed)
}
