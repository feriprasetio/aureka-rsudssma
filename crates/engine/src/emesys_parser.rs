//! Deterministic eMesys Copy-Paste / TSV / CSV Parser for RSUD SSMA.
//! Normalizes discharged patient rosters, INA-CBG vs Realcost claims, and IGD/Ranap visits
//! locally inside Rust/WASM with zero runtime panics.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EmesysRecord {
    pub row_number: usize,
    pub mrn: String,
    pub patient_name: String,
    pub unit_name: String,
    pub admission_date: String,
    pub discharge_date: String,
    pub los_days: Option<i64>,
    pub icd10: String,
    pub diagnosis: String,
    pub dpjp: String,
    pub discharge_status: String,
    pub hospital_tariff: Option<f64>,
    pub inacbg_tariff: Option<f64>,
    pub variance_amount: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EmesysParseSummary {
    pub delimiter: String,
    pub total_rows: usize,
    pub valid_rows: usize,
    pub skipped_rows: usize,
    pub total_hospital_tariff: f64,
    pub total_inacbg_tariff: f64,
    pub total_variance: f64,
    pub avg_los_days: Option<f64>,
    pub detected_columns: Vec<String>,
    pub warnings: Vec<String>,
    pub records: Vec<EmesysRecord>,
}

fn detect_delimiter(header_line: &str) -> char {
    let tabs = header_line.matches('\t').count();
    let semis = header_line.matches(';').count();
    let commas = header_line.matches(',').count();
    if tabs >= semis && tabs >= commas && tabs > 0 {
        '\t'
    } else if semis >= commas && semis > 0 {
        ';'
    } else {
        ','
    }
}

fn split_row(line: &str, delim: char) -> Vec<String> {
    let mut cols = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                let _ = chars.next();
                cur.push('"');
            } else {
                in_quotes = !in_quotes;
            }
        } else if c == delim && !in_quotes {
            cols.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    cols.push(cur.trim().to_string());
    cols
}

fn normalize_header(raw: &str) -> String {
    raw.trim()
        .trim_start_matches('\u{feff}')
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Default)]
struct ColumnMap {
    mrn: Option<usize>,
    patient_name: Option<usize>,
    unit_name: Option<usize>,
    admission_date: Option<usize>,
    discharge_date: Option<usize>,
    icd10: Option<usize>,
    diagnosis: Option<usize>,
    dpjp: Option<usize>,
    discharge_status: Option<usize>,
    hospital_tariff: Option<usize>,
    inacbg_tariff: Option<usize>,
}

fn map_columns(headers: &[String]) -> ColumnMap {
    let mut map = ColumnMap::default();
    for (idx, h) in headers.iter().enumerate() {
        let norm = normalize_header(h);
        if map.mrn.is_none()
            && (norm == "rm"
                || norm == "no rm"
                || norm == "norm"
                || norm == "mrn"
                || norm.contains("rekam medis"))
        {
            map.mrn = Some(idx);
        } else if map.patient_name.is_none()
            && (norm == "nama" || norm == "nama pasien" || norm == "pasien")
        {
            map.patient_name = Some(idx);
        } else if map.unit_name.is_none()
            && (norm == "unit"
                || norm == "ruang"
                || norm == "ruangan"
                || norm == "bangsal"
                || norm == "poli"
                || norm == "poliklinik"
                || norm == "instalasi")
        {
            map.unit_name = Some(idx);
        } else if map.admission_date.is_none()
            && (norm.contains("tgl masuk")
                || norm.contains("tanggal masuk")
                || norm == "masuk"
                || norm == "tgl registrasi"
                || norm == "tgl kunjung"
                || norm == "admission")
        {
            map.admission_date = Some(idx);
        } else if map.discharge_date.is_none()
            && (norm.contains("tgl keluar")
                || norm.contains("tanggal keluar")
                || norm.contains("tgl pulang")
                || norm.contains("tanggal pulang")
                || norm == "keluar"
                || norm == "pulang"
                || norm == "discharge")
        {
            map.discharge_date = Some(idx);
        } else if map.icd10.is_none()
            && (norm.contains("icd 10")
                || norm.contains("icd10")
                || norm == "icd"
                || norm == "kode icd"
                || norm == "kode diagnosa")
        {
            map.icd10 = Some(idx);
        } else if map.diagnosis.is_none()
            && (norm.contains("diagnosa") || norm.contains("diagnosis"))
        {
            map.diagnosis = Some(idx);
        } else if map.dpjp.is_none() && (norm.contains("dpjp") || norm.contains("dokter")) {
            map.dpjp = Some(idx);
        } else if map.discharge_status.is_none()
            && (norm.contains("status pulang")
                || norm.contains("cara pulang")
                || norm.contains("keadaan pulang")
                || norm == "status keluar")
        {
            map.discharge_status = Some(idx);
        } else if map.hospital_tariff.is_none()
            && (norm.contains("tarif rs")
                || norm.contains("realcost")
                || norm.contains("real cost")
                || norm.contains("biaya rs")
                || norm.contains("billing"))
        {
            map.hospital_tariff = Some(idx);
        } else if map.inacbg_tariff.is_none()
            && (norm.contains("ina cbg")
                || norm.contains("inacbg")
                || norm.contains("tarif cbg")
                || norm.contains("klaim"))
        {
            map.inacbg_tariff = Some(idx);
        }
    }
    map
}

/// Normalize IDR currency strings like "Rp 1.250.000,50", "1,250,000", or "1250000" to f64.
pub fn parse_idr_amount(raw: &str) -> Option<f64> {
    let cleaned = raw
        .trim()
        .trim_start_matches("Rp")
        .trim_start_matches("rp")
        .trim_start_matches("IDR")
        .trim_start_matches('.')
        .trim();
    if cleaned.is_empty() || cleaned == "-" {
        return None;
    }
    let filtered: String = cleaned
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-'))
        .collect();
    if filtered.is_empty() {
        return None;
    }
    let dot_count = filtered.matches('.').count();
    let comma_count = filtered.matches(',').count();
    let normalized = if dot_count > 0 && comma_count == 1 {
        // Indonesian format: 1.250.000,50
        filtered.replace('.', "").replace(',', ".")
    } else if comma_count > 0 && dot_count == 1 {
        // US format: 1,250,000.50
        filtered.replace(',', "")
    } else if dot_count >= 1 && comma_count == 0 {
        // Check if dot is thousands separator (e.g. 1.250.000 or 450.000)
        let last_seg_len = filtered.rsplit('.').next().map_or(0, str::len);
        if dot_count > 1 || last_seg_len == 3 {
            filtered.replace('.', "")
        } else {
            filtered
        }
    } else if comma_count >= 1 && dot_count == 0 {
        let last_seg_len = filtered.rsplit(',').next().map_or(0, str::len);
        if comma_count > 1 || last_seg_len == 3 {
            filtered.replace(',', "")
        } else {
            filtered.replace(',', ".")
        }
    } else {
        filtered
    };
    normalized.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn parse_ymd(raw: &str) -> Option<(i32, u32, u32)> {
    let date_part = raw.trim().split([' ', 'T']).next().unwrap_or("").trim();
    if date_part.is_empty() {
        return None;
    }
    let sep = if date_part.contains('-') {
        '-'
    } else if date_part.contains('/') {
        '/'
    } else {
        return None;
    };
    let parts: Vec<&str> = date_part.split(sep).collect();
    if parts.len() != 3 {
        return None;
    }
    let a = parts[0].parse::<i32>().ok()?;
    let b = parts[1].parse::<u32>().ok()?;
    let c = parts[2].parse::<i32>().ok()?;
    if parts[0].len() == 4 && (1..=12).contains(&b) && (1..=31).contains(&c) {
        Some((a, b, c as u32))
    } else if parts[2].len() == 4 && (1..=12).contains(&b) && (1..=31).contains(&a) {
        Some((c, b, a as u32))
    } else {
        None
    }
}

fn format_iso_date(raw: &str) -> String {
    match parse_ymd(raw) {
        Some((y, m, d)) => format!("{y:04}-{m:02}-{d:02}"),
        None => raw.trim().to_string(),
    }
}

/// Howard Hinnant civil-from-days algorithm (pure integer, no external crate).
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 {
        i64::from(m) - 3
    } else {
        i64::from(m) + 9
    };
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn compute_los(adm: &str, dis: &str) -> Option<i64> {
    let (y1, m1, d1) = parse_ymd(adm)?;
    let (y2, m2, d2) = parse_ymd(dis)?;
    let diff = days_from_civil(y2, m2, d2) - days_from_civil(y1, m1, d1);
    (0..=3650).contains(&diff).then_some(diff)
}

fn normalize_icd10(raw: &str) -> String {
    let trimmed = raw.trim().to_uppercase();
    trimmed
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.')
        .to_string()
}

fn cell(cols: &[String], idx: Option<usize>) -> String {
    idx.and_then(|i| cols.get(i))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// Parse tabular copy-paste (TSV/CSV/semicolon) exported from eMesys RSUD SSMA.
pub fn parse_emesys_paste(raw: &str) -> EmesysParseSummary {
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() {
        return EmesysParseSummary {
            delimiter: "tab".to_string(),
            total_rows: 0,
            valid_rows: 0,
            skipped_rows: 0,
            total_hospital_tariff: 0.0,
            total_inacbg_tariff: 0.0,
            total_variance: 0.0,
            avg_los_days: None,
            detected_columns: Vec::new(),
            warnings: vec!["Tempelkan baris data tabel (header + isi) dari eMesys.".to_string()],
            records: Vec::new(),
        };
    }

    let delim = detect_delimiter(lines[0]);
    let delim_label = match delim {
        '\t' => "TSV (Tab)",
        ';' => "CSV (;)",
        _ => "CSV (,)",
    }
    .to_string();

    let headers = split_row(lines[0], delim);
    let col_map = map_columns(&headers);
    let mut warnings = Vec::new();
    if col_map.mrn.is_none() && col_map.icd10.is_none() && col_map.hospital_tariff.is_none() {
        warnings.push(
            "Header kolom eMesys (No. RM / ICD-10 / Tarif RS) tidak terdeteksi otomatis; pastikan baris pertama berisi nama kolom."
                .to_string(),
        );
    }

    let mut records = Vec::new();
    let mut skipped_rows = 0usize;
    let mut sum_rs = 0.0f64;
    let mut sum_cbg = 0.0f64;
    let mut sum_los = 0i64;
    let mut count_los = 0i64;

    for (i, line) in lines.iter().skip(1).enumerate() {
        let cols = split_row(line, delim);
        if cols.iter().all(|c| c.is_empty()) {
            skipped_rows += 1;
            continue;
        }
        let mrn = cell(&cols, col_map.mrn);
        let patient_name = cell(&cols, col_map.patient_name);
        let unit_name = cell(&cols, col_map.unit_name);
        let adm_raw = cell(&cols, col_map.admission_date);
        let dis_raw = cell(&cols, col_map.discharge_date);
        let admission_date = format_iso_date(&adm_raw);
        let discharge_date = format_iso_date(&dis_raw);
        let los_days = compute_los(&admission_date, &discharge_date);
        let icd10 = normalize_icd10(&cell(&cols, col_map.icd10));
        let diagnosis = cell(&cols, col_map.diagnosis);
        let dpjp = cell(&cols, col_map.dpjp);
        let discharge_status = cell(&cols, col_map.discharge_status);
        let hospital_tariff = parse_idr_amount(&cell(&cols, col_map.hospital_tariff));
        let inacbg_tariff = parse_idr_amount(&cell(&cols, col_map.inacbg_tariff));
        let variance_amount = match (inacbg_tariff, hospital_tariff) {
            (Some(cbg), Some(rs)) => Some(cbg - rs),
            _ => None,
        };

        if mrn.is_empty()
            && patient_name.is_empty()
            && icd10.is_empty()
            && hospital_tariff.is_none()
        {
            skipped_rows += 1;
            continue;
        }

        if let Some(rs) = hospital_tariff {
            sum_rs += rs;
        }
        if let Some(cbg) = inacbg_tariff {
            sum_cbg += cbg;
        }
        if let Some(los) = los_days {
            sum_los += los;
            count_los += 1;
        }

        records.push(EmesysRecord {
            row_number: i + 2,
            mrn,
            patient_name,
            unit_name,
            admission_date,
            discharge_date,
            los_days,
            icd10,
            diagnosis,
            dpjp,
            discharge_status,
            hospital_tariff,
            inacbg_tariff,
            variance_amount,
        });
    }

    let valid_rows = records.len();
    let total_rows = lines.len().saturating_sub(1);
    let avg_los_days = if count_los > 0 {
        Some((sum_los as f64 / count_los as f64 * 10.0).round() / 10.0)
    } else {
        None
    };

    EmesysParseSummary {
        delimiter: delim_label,
        total_rows,
        valid_rows,
        skipped_rows,
        total_hospital_tariff: sum_rs,
        total_inacbg_tariff: sum_cbg,
        total_variance: sum_cbg - sum_rs,
        avg_los_days,
        detected_columns: headers,
        warnings,
        records,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_emesys_tsv_discharge_and_inacbg_claims() {
        let tsv = "No. RM\tNama Pasien\tRuangan\tTgl Masuk\tTgl Keluar\tICD-10\tDPJP\tStatus Pulang\tTarif RS\tINA-CBG\n\
                   00-12-34-56\tTn. Budi\tRawat Inap Penyakit Dalam\t01/03/2026\t05/03/2026\tI63.9\tdr. Andi, Sp.N\tPulang Sehat\tRp 4.500.000\tRp 5.200.000\n\
                   00-98-76-54\tNy. Sari\tICU\t2026-03-02\t2026-03-08\tJ18.9\tdr. Rina, Sp.P\tDirujuk\tRp 8.000.000,00\tRp 6.500.000,00\n";
        let summary = parse_emesys_paste(tsv);
        assert_eq!(summary.delimiter, "TSV (Tab)");
        assert_eq!(summary.valid_rows, 2);
        assert_eq!(summary.skipped_rows, 0);
        assert_eq!(summary.records[0].mrn, "00-12-34-56");
        assert_eq!(summary.records[0].admission_date, "2026-03-01");
        assert_eq!(summary.records[0].discharge_date, "2026-03-05");
        assert_eq!(summary.records[0].los_days, Some(4));
        assert_eq!(summary.records[0].icd10, "I63.9");
        assert_eq!(summary.records[0].hospital_tariff, Some(4_500_000.0));
        assert_eq!(summary.records[0].inacbg_tariff, Some(5_200_000.0));
        assert_eq!(summary.records[0].variance_amount, Some(700_000.0));
        assert_eq!(summary.records[1].los_days, Some(6));
        assert_eq!(summary.avg_los_days, Some(5.0));
        assert_eq!(summary.total_hospital_tariff, 12_500_000.0);
        assert_eq!(summary.total_inacbg_tariff, 11_700_000.0);
        assert_eq!(summary.total_variance, -800_000.0);
    }

    #[test]
    fn parses_semicolon_csv_and_idr_variants() {
        assert_eq!(parse_idr_amount("Rp 1.250.000,50"), Some(1_250_000.5));
        assert_eq!(parse_idr_amount("1,250,000.25"), Some(1_250_000.25));
        assert_eq!(parse_idr_amount("450.000"), Some(450_000.0));
        assert_eq!(parse_idr_amount("-"), None);

        let csv = "No RM;Tgl Masuk;Tgl Pulang;Kode ICD;Dokter;Biaya RS;Klaim\n\
                   112233;10-04-2026;12-04-2026;A91;dr. Maya;2500000;2800000\n";
        let summary = parse_emesys_paste(csv);
        assert_eq!(summary.delimiter, "CSV (;)");
        assert_eq!(summary.valid_rows, 1);
        assert_eq!(summary.records[0].los_days, Some(2));
        assert_eq!(summary.records[0].icd10, "A91");
        assert_eq!(summary.records[0].variance_amount, Some(300_000.0));
    }

    #[test]
    fn handles_empty_input_gracefully() {
        let summary = parse_emesys_paste("   \n\n  ");
        assert_eq!(summary.valid_rows, 0);
        assert!(!summary.warnings.is_empty());
    }
}
