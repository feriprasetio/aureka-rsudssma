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
            | "waktu tunggu menit"
            | "selisih waktu igd"
            | "skor edukasi pkrs"
            | "kelayakan mmd"
    ) || (name == "kategori pasien"
        && layout["fields"].as_array().is_some_and(|a| {
            a.iter()
                .any(|f| norm(f.as_str().unwrap_or_default()) == "diagnosa tegak")
        }))
        || (matches!(name, "umur" | "usia")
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

#[derive(serde::Deserialize)]
struct DiagnosisLookupEntry {
    keyword: String,
    category: String,
}

static DIAGNOSIS_LOOKUP: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
    let raw = include_str!("diagnosa_kategori_lookup_2027.json");
    let entries: Vec<DiagnosisLookupEntry> =
        serde_json::from_str(raw).expect("valid diagnosa_kategori_lookup_2027.json");
    entries
        .into_iter()
        .map(|e| (e.keyword.to_lowercase(), e.category))
        .collect()
});

/// Lookup `Diagnosa Tegak -> Kategori Pasien` matching Excel
/// `IF(COUNTBLANK(F3)=0, IFERROR(LOOKUP(2^15, SEARCH(Profil!$AV$2:$AV$49, F3), Profil!$AW$2:$AW$49), "Lainnya"), "")`.
/// Excel `LOOKUP(2^15, SEARCH(...))` returns the LAST matching keyword in the table.
pub fn lookup_kategori_pasien(diagnosa: &str) -> String {
    let trimmed = diagnosa.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let haystack = trimmed.to_lowercase();
    DIAGNOSIS_LOOKUP
        .iter()
        .rev()
        .find(|(kw, _)| !kw.is_empty() && haystack.contains(kw.as_str()))
        .map(|(_, cat)| cat.clone())
        .unwrap_or_else(|| "Lainnya".to_string())
}

fn day(s: &str) -> Option<(i32, u32, u32)> {
    let s = s.trim();
    let date_part = s.get(..10)?;
    if date_part.as_bytes()[4] != b'-' || date_part.as_bytes()[7] != b'-' {
        return None;
    }
    crate::quality_results::date_parts(date_part)
}
pub(super) fn ordinal(s: &str) -> Option<i32> {
    let (y, m, d) = day(s)?;
    let y = y - i32::from(m <= 2);
    let m = if m <= 2 { m + 9 } else { m - 3 } as i32;
    Some(y * 365 + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d as i32)
}
fn minutes(t: &str) -> Option<i32> {
    let t = t.trim();
    if !super::logbook_form::clock(t) {
        return None;
    }
    Some(t[..2].parse::<i32>().ok()? * 60 + t[3..].parse::<i32>().ok()?)
}

/// Parse either `YYYY-MM-DDTHH:MM` (or `YYYY-MM-DD HH:MM`) or `HH:MM` into absolute minutes.
fn timestamp_minutes(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.len() >= 16 && matches!(s.as_bytes()[10], b'T' | b' ') {
        let ord = i64::from(ordinal(&s[..10])?);
        let mins = i64::from(minutes(&s[11..16])?);
        return Some(ord * 1440 + mins);
    }
    minutes(s).map(i64::from)
}

/// Room 22 (Rawat Inap Anak) exact Excel formula:
/// `INT(ROUND((D3-J3)/365,2)) & " tahun " & ROUND((ROUND((D3-J3)/365,2)-INT(ROUND((D3-J3)/365,2)))*12,0) & " bulan"`
pub fn pediatric_age_ym(birth_date: &str, admit_date: &str) -> Option<String> {
    let birth = ordinal(birth_date)?;
    let admit = ordinal(admit_date)?;
    if admit < birth {
        return None;
    }
    let raw_years = (admit - birth) as f64 / 365.0;
    let rounded_years = (raw_years * 100.0).round() / 100.0;
    let whole_years = rounded_years.floor() as i32;
    let months = ((rounded_years - whole_years as f64) * 12.0).round() as i32;
    Some(format!("{whole_years} tahun {months} bulan"))
}

/// Room 6 (IGD) exact Excel formula:
/// `IFERROR(HOUR(Waktu Transfer - Waktu Masuk) & " jam " & MINUTE(Waktu Transfer - Waktu Masuk) & " menit", "")`
pub fn igd_time_diff(waktu_masuk: &str, waktu_transfer: &str) -> Option<String> {
    let start = timestamp_minutes(waktu_masuk)?;
    let end = timestamp_minutes(waktu_transfer)?;
    if end < start {
        return None;
    }
    let delta = end - start;
    let hours = delta / 60;
    let mins = delta % 60;
    Some(format!("{hours} jam {mins} menit"))
}

/// Room 9 (Lab) & Room 10 (Radiologi) waiting time in minutes: `(Waktu Selesai - Waktu Permintaan)`.
pub fn waiting_minutes(
    waktu_permintaan: &str,
    waktu_selesai: &str,
    overnight: bool,
) -> Option<i64> {
    let start = timestamp_minutes(waktu_permintaan)?;
    let end = timestamp_minutes(waktu_selesai)?;
    let delta = end - start;
    if delta >= 0 {
        Some(delta)
    } else if overnight && waktu_permintaan.trim().len() == 5 && waktu_selesai.trim().len() == 5 {
        Some(delta + 1440)
    } else {
        None
    }
}

/// Room 21 (PKRS) automatic completeness evaluation across multidisciplinary education items.
/// Matches Excel: `IF(COUNTIF(items,"Sudah")/COUNTA(items)=1, "Lengkap (Code 1)", "Tidak Lengkap (Code 3)")`
/// while preserving explicit Code 2 classifications if provided.
pub fn pkrs_education_score(data: &Value) -> Option<&'static str> {
    let obj = data.as_object()?;
    let mut filled = 0usize;
    let mut sudah = 0usize;
    let mut has_code2 = false;
    for (k, v) in obj {
        let kn = norm(k);
        if matches!(
            kn.as_str(),
            "no" | "nama pasien"
                | "no rekam medis"
                | "tanggal masuk"
                | "ruang perawatan pasien"
                | "hambatan edukasi"
                | "skor edukasi pkrs"
                | "pelaksanaan edukasi"
        ) || k.starts_with("__")
        {
            continue;
        }
        let val = v.as_str().unwrap_or_default().trim();
        if val.is_empty() {
            continue;
        }
        filled += 1;
        let low = val.to_lowercase();
        if low == "sudah" || low.contains("(code 1)") || low == "lengkap" {
            sudah += 1;
        } else if low.contains("(code 2)") || low.contains("sebagian") || low.contains("hambatan") {
            has_code2 = true;
        }
    }
    if filled == 0 {
        return None;
    }
    if sudah == filled {
        Some("Lengkap (Code 1)")
    } else if has_code2 {
        Some("Sebagian (Code 2)")
    } else {
        Some("Tidak Lengkap (Code 3)")
    }
}

/// Room 31 (Tim Pelayanan HIV) automatic 5-criteria MMD eligibility evaluation.
/// Exact match to Excel `Dashboard!Q34, Q37, Q41, Q45/Q47, Q50 -> Q54/Q55`.
pub fn hiv_mmd_eligibility(data: &Value) -> Option<&'static str> {
    let get = |k: &str| data[k].as_str().map(str::trim).filter(|s| !s.is_empty());
    let durasi = get("Durasi Pengobatan")?;
    let respons = get("Respons Klinis")?;
    let kepatuhan = get("Kepatuhan Kontrol")?;
    let viral = get("Supresi Viral Load")?;
    let sosial = get("Faktor Sosial")?;

    let ok_durasi = durasi.eq_ignore_ascii_case("Lebih Dari Sama Dengan 6 Bulan");
    let ok_respons = respons.eq_ignore_ascii_case("Stabil (Tanpa IO Aktif)");
    let ok_kepatuhan = kepatuhan.eq_ignore_ascii_case("Patuh (Tepat Waktu)");
    let ok_viral = viral.eq_ignore_ascii_case("Tersupresi (< 50 copies/mL)")
        || viral.eq_ignore_ascii_case("Belum Periksa / Hasil Belum Ada");
    let ok_sosial = sosial.eq_ignore_ascii_case("Memenuhi Syarat (Dewasa/Tidak Hamil)");

    if ok_durasi && ok_respons && ok_kepatuhan && ok_viral && ok_sosial {
        Some("Layak MMD")
    } else {
        Some("Tidak Layak MMD")
    }
}

/// Date-only numeric form values (preserved for 2026 parity). The caller provides the service date for open stays.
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
        "waktu tunggu menit" => {
            let overnight = data["__waktu_tunggu_overnight"] == true
                || data["__waktu_tunggu_overnight"] == "true";
            waiting_minutes(get("Waktu Permintaan")?, get("Waktu Selesai")?, overnight)
                .and_then(|v| i32::try_from(v).ok())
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

/// Full 2027 Excel-equivalent auto-computed value formatted for display and persistence across all 38 rooms.
pub fn computed_display(room: u32, field: &str, data: &Value, today: &str) -> Option<String> {
    let get = |k: &str| data[k].as_str().map(str::trim).filter(|s| !s.is_empty());
    match norm(field).as_str() {
        "kategori pasien" => {
            let dx = get("Diagnosa Tegak")?;
            let cat = lookup_kategori_pasien(dx);
            (!cat.is_empty()).then_some(cat)
        }
        "length of stay" | "lenght of stay" | "los" => {
            let start =
                ordinal(get("Tanggal Masuk").or_else(|| get("Tanggal Masuk Rumah Sakit"))?)?;
            let end = ordinal(get("Tanggal Keluar")?)?;
            Some((end - start).max(0).to_string())
        }
        "umur" | "usia" if room == 22 => {
            let birth = get("Tanggal Lahir")?;
            let admit = get("Tanggal Masuk").unwrap_or(today);
            pediatric_age_ym(birth, admit)
        }
        "umur" | "usia" => computed(field, data, today).map(|n| n.to_string()),
        "kecepatan respon menit" => computed(field, data, today).map(|n| n.to_string()),
        "waktu tunggu menit" => {
            let overnight = data["__waktu_tunggu_overnight"] == true
                || data["__waktu_tunggu_overnight"] == "true";
            waiting_minutes(get("Waktu Permintaan")?, get("Waktu Selesai")?, overnight)
                .map(|n| n.to_string())
        }
        "selisih waktu igd" => igd_time_diff(get("Waktu Masuk")?, get("Waktu Transfer")?),
        "lamanya tindak lanjut" => computed(field, data, today).map(|n| n.to_string()),
        "skor edukasi pkrs" => pkrs_education_score(data).map(str::to_owned),
        "kelayakan mmd" => hiv_mmd_eligibility(data).map(str::to_owned),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn diagnosa_lookup_matches_48_keywords_and_fallback() {
        assert_eq!(DIAGNOSIS_LOOKUP.len(), 48);
        assert_eq!(lookup_kategori_pasien(""), "");
        assert_eq!(
            lookup_kategori_pasien("DMT2 dengan ulkus pedis"),
            "Diabetes Mellitus"
        );
        assert_eq!(
            lookup_kategori_pasien("TB Paru BTA Positif"),
            "Tuberkulosis"
        );
        assert_eq!(
            lookup_kategori_pasien("Post SC elektif"),
            "Sectio Caesarea Elektif"
        );
        assert_eq!(
            lookup_kategori_pasien("CKD Stage V on HD"),
            "Gagal Ginjal Kronis"
        );
        assert_eq!(
            lookup_kategori_pasien("Stroke SNH hemiparese"),
            "Stroke Ischemic"
        );
        // Last match wins like Excel LOOKUP(2^15, SEARCH(...)): "infark miokard" -> STEMI
        assert_eq!(lookup_kategori_pasien("Infark Miokard Akut"), "STEMI");
        assert_eq!(
            lookup_kategori_pasien("Asfiksia sedang"),
            "Asfiksia Neonatorum"
        );
        assert_eq!(lookup_kategori_pasien("Demam Tifoid"), "Lainnya");
    }

    #[test]
    fn pediatric_age_and_ambulance_and_waiting_and_igd_formulas() {
        // Room 22: 3 years 6 months (~1277 days)
        assert_eq!(
            pediatric_age_ym("2023-07-01", "2027-01-01").as_deref(),
            Some("3 tahun 6 bulan")
        );
        assert_eq!(
            computed_display(
                22,
                "Umur",
                &json!({"Tanggal Lahir": "2025-01-01", "Tanggal Masuk": "2027-04-02"}),
                "2027-04-02"
            )
            .as_deref(),
            Some("2 tahun 3 bulan")
        );
        // Room 3: Ambulance response minutes (HOUR*60 + MINUTE)
        assert_eq!(
            computed_display(
                3,
                "Kecepatan Respon (Menit)",
                &json!({"Waktu Permintaan": "08:15", "Waktu Diantar": "09:05"}),
                "2027-01-10"
            )
            .as_deref(),
            Some("50")
        );
        // Room 9 (HH:MM) & Room 10 (datetime-local) waiting minutes
        assert_eq!(
            computed_display(
                9,
                "Waktu Tunggu (Menit)",
                &json!({"Waktu Permintaan": "10:10", "Waktu Selesai": "10:55"}),
                "2027-01-10"
            )
            .as_deref(),
            Some("45")
        );
        assert_eq!(
            computed_display(
                10,
                "Waktu Tunggu (Menit)",
                &json!({"Waktu Permintaan": "2027-01-10T09:30", "Waktu Selesai": "2027-01-10T11:15"}),
                "2027-01-10"
            )
            .as_deref(),
            Some("105")
        );
        // Room 6: Selisih Waktu IGD
        assert_eq!(
            computed_display(
                6,
                "Selisih Waktu IGD",
                &json!({"Waktu Masuk": "2027-01-10T08:10", "Waktu Transfer": "2027-01-10T10:35"}),
                "2027-01-10"
            )
            .as_deref(),
            Some("2 jam 25 menit")
        );
        // Room 1: Lamanya Tindak Lanjut
        assert_eq!(
            computed_display(
                1,
                "Lamanya Tindak Lanjut",
                &json!({"Tanggal Aduan": "2027-01-10T08:00", "Tanggal Tindak Lanjut": "2027-01-12T09:00"}),
                "2027-01-12"
            )
            .as_deref(),
            Some("3")
        );
        // LOS: Tanggal Keluar - Tanggal Masuk
        assert_eq!(
            computed_display(
                27,
                "Lenght of Stay",
                &json!({"Tanggal Masuk": "2027-02-01", "Tanggal Keluar": "2027-02-06"}),
                "2027-02-06"
            )
            .as_deref(),
            Some("5")
        );
    }

    #[test]
    fn pkrs_and_hiv_mmd_formulas() {
        // Room 21 PKRS
        let complete_pkrs = json!({
            "Nama Pasien": "A",
            "Petugas Admisi (Hambatan Edukasi; Hak dan kewajiban pasien; Peraturan/tata tertib RS)": "Sudah",
            "Farmasi (Penggunaan obat yg efektif dan aman termasuk efek samping obat; Interaksi antar obat termasuk dengan obat bebas dan makanan)": "Sudah"
        });
        assert_eq!(
            computed_display(21, "Skor Edukasi PKRS", &complete_pkrs, "2027-01-01").as_deref(),
            Some("Lengkap (Code 1)")
        );
        let incomplete_pkrs = json!({
            "Nama Pasien": "A",
            "Petugas Admisi (Hambatan Edukasi; Hak dan kewajiban pasien; Peraturan/tata tertib RS)": "Sudah",
            "Farmasi (Penggunaan obat yg efektif dan aman termasuk efek samping obat; Interaksi antar obat termasuk dengan obat bebas dan makanan)": "Tidak Dilakukan"
        });
        assert_eq!(
            computed_display(21, "Skor Edukasi PKRS", &incomplete_pkrs, "2027-01-01").as_deref(),
            Some("Tidak Lengkap (Code 3)")
        );

        // Room 31 HIV 5-criteria MMD
        let eligible_hiv = json!({
            "Durasi Pengobatan": "Lebih Dari Sama Dengan 6 Bulan",
            "Respons Klinis": "Stabil (Tanpa IO Aktif)",
            "Kepatuhan Kontrol": "Patuh (Tepat Waktu)",
            "Supresi Viral Load": "Tersupresi (< 50 copies/mL)",
            "Faktor Sosial": "Memenuhi Syarat (Dewasa/Tidak Hamil)"
        });
        assert_eq!(
            computed_display(31, "Kelayakan MMD", &eligible_hiv, "2027-01-01").as_deref(),
            Some("Layak MMD")
        );
        let eligible_untested = json!({
            "Durasi Pengobatan": "Lebih Dari Sama Dengan 6 Bulan",
            "Respons Klinis": "Stabil (Tanpa IO Aktif)",
            "Kepatuhan Kontrol": "Patuh (Tepat Waktu)",
            "Supresi Viral Load": "Belum Periksa / Hasil Belum Ada",
            "Faktor Sosial": "Memenuhi Syarat (Dewasa/Tidak Hamil)"
        });
        assert_eq!(
            computed_display(31, "Kelayakan MMD", &eligible_untested, "2027-01-01").as_deref(),
            Some("Layak MMD")
        );
        let ineligible_hiv = json!({
            "Durasi Pengobatan": "Kurang Dari 6 Bulan",
            "Respons Klinis": "Stabil (Tanpa IO Aktif)",
            "Kepatuhan Kontrol": "Patuh (Tepat Waktu)",
            "Supresi Viral Load": "Tersupresi (< 50 copies/mL)",
            "Faktor Sosial": "Memenuhi Syarat (Dewasa/Tidak Hamil)"
        });
        assert_eq!(
            computed_display(31, "Kelayakan MMD", &ineligible_hiv, "2027-01-01").as_deref(),
            Some("Tidak Layak MMD")
        );
    }
}
