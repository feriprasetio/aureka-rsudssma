//! Unit layout rules for the summary table and record editor. The layout is not
//! a substitute for an individual profile's measurement grain.
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

fn norm(s: &str) -> String {
    let mut out = String::new();
    for c in s.nfd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)) {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase())
        } else if !out.ends_with(' ') {
            out.push(' ')
        }
    }
    out.trim().to_owned()
}
static TEXTAREA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("kronologi|kronologis|rencana|uraian|rekomendasi|kendala|catatan|keterangan|tindakan yang segera|evaluasi tindak lanjut|penyelesaian aduan|instruksi|masalah").unwrap()
});
pub fn field_kind<'a>(field: &str, layout: &'a Value) -> &'a str {
    let label = norm(field);
    let name = label.as_str();
    if matches!(
        name,
        "length of stay"
            | "lenght of stay"
            | "los"
            | "lamanya tindak lanjut"
            | "kecepatan respon menit"
    ) || (matches!(name, "umur" | "usia")
        && layout["fields"].as_array().is_some_and(|a| {
            a.iter()
                .any(|f| norm(f.as_str().unwrap_or_default()) == "tanggal lahir")
        }))
    {
        return "computed";
    }
    if let Some(kind) = layout["fieldTypes"][field]
        .as_str()
        .filter(|s| !s.is_empty())
    {
        return kind;
    }
    if layout["fieldOptions"][field]
        .as_array()
        .is_some_and(|a| !a.is_empty())
        || (layout["providerGroups"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
            && matches!(name, "klinik" | "dokter"))
    {
        return "select";
    }
    if name.starts_with("tanggal ") || name.contains("jatuh tempo") || name.contains("deadline") {
        return "date";
    }
    if name.starts_with("jam ") || name.starts_with("waktu ") {
        return "time";
    }
    if TEXTAREA.is_match(name) {
        return "textarea";
    }
    if matches!(
        name,
        "umur" | "usia" | "berat badan" | "tinggi badan" | "biaya akhir" | "estimasi ina cbgs"
    ) {
        return "number";
    }
    "text"
}
static PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
"nama pasien|nama mahasiswa|nama mpp|nama pelapor|nama tenaga|uraian temuan|insiden yang terjadi",
r"no\.? rekam medis|no\.? rm|kode laporan|kode insiden",
"tanggal masuk|tanggal audit|tanggal aduan|tanggal kunjungan|tanggal permintaan|tanggal kejadian|tanggal laporan",
"tanggal keluar|tanggal selesai","diagnosa|diagnosis|jenis kejadian|jenis layanan|klinik|unit kerja|ruangan",
"dpjp|dokter|petugas|penanggung jawab"
].iter().map(|s|Regex::new(&format!("(?i){s}")).unwrap()).collect()
});
pub fn headers(room: u32, fields: &[String]) -> Vec<&str> {
    let mut out = vec!["No."];
    if room == 5 {
        out.extend(["Tanggal pengamatan","Alur layanan",
          "Jumlah Copy Resep yang Ditulis Oleh Farmasi / Jumlah Resep yang Dilayani Farmasi",
          "Jumlah Obat yang Tidak Dilabeli High Alert / Jumlah Obat yang Harusnya Dilabeli",
          "Jumlah Resep yang Patuh Dengan Formularium Nasional / Jumlah Resep yang Dilayani Farmasi",
          "Jumlah Resep yang Patuh Dengan Formularium Rumah Sakit / Jumlah Resep yang Dilayani Farmasi"]);
    } else {
        for re in PATTERNS.iter() {
            if out.len() == 6 {
                break;
            }
            if let Some(s) = fields
                .iter()
                .find(|s| re.is_match(s) && !out.contains(&s.as_str()))
            {
                out.push(s)
            }
        }
        for s in fields {
            if out.len() == 6 {
                break;
            }
            if !out.contains(&s.as_str()) {
                out.push(s)
            }
        }
    }
    out.extend([
        if room == 11 {
            "Pengukuran terisi"
        } else {
            "Indikator terisi"
        },
        "Status",
        "Tindakan",
    ]);
    out
}
fn day(s: &str) -> Option<(i32, u32, u32)> {
    if s.len() != 10 || s.as_bytes()[4] != b'-' || s.as_bytes()[7] != b'-' {
        return None;
    }
    crate::quality_results::date_parts(s)
}
pub(super) fn ordinal(s: &str) -> Option<i32> {
    let (y, m, d) = day(s)?;
    let y = y - i32::from(m <= 2);
    let m = if m <= 2 { m + 9 } else { m - 3 } as i32;
    Some(y * 365 + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d as i32)
}
fn minutes(t: &str) -> Option<i32> {
    if !super::logbook_form::clock(t) {
        return None;
    }
    Some(t[..2].parse::<i32>().ok()? * 60 + t[3..].parse::<i32>().ok()?)
}
/// Date-only form values. The caller provides the service date for open stays.
pub fn computed(field: &str, data: &Value, today: &str) -> Option<i32> {
    let get = |k: &str| data[k].as_str();
    match norm(field).as_str() {
        "length of stay" | "lenght of stay" | "los" => {
            let start =
                ordinal(get("Tanggal Masuk").or_else(|| get("Tanggal Masuk Rumah Sakit"))?)?;
            let end = ordinal(
                get("Tanggal Keluar")
                    .filter(|s| !s.is_empty())
                    .unwrap_or(today),
            )?;
            Some((end - start).max(1))
        }
        "lamanya tindak lanjut" => {
            Some(ordinal(get("Tanggal Tindak Lanjut")?)? - ordinal(get("Tanggal Aduan")?)? + 1)
        }
        "kecepatan respon menit" => {
            let delta = minutes(get("Waktu Diantar")?)? - minutes(get("Waktu Permintaan")?)?;
            if delta >= 0 {
                Some(delta)
            } else if data["__kecepatan_respon_overnight"] == true
                || data["__kecepatan_respon_overnight"] == "true"
            {
                Some(delta + 1440)
            } else {
                None
            }
        }
        "umur" | "usia" => {
            let (y, m, d) = day(get("Tanggal Lahir")?)?;
            let (ey, em, ed) = day(get("Tanggal Masuk")
                .or_else(|| get("Tanggal Lapor"))
                .filter(|s| !s.is_empty())
                .unwrap_or(today))?;
            Some((ey - y - i32::from((em, ed) < (m, d))).max(0))
        }
        _ => None,
    }
}
