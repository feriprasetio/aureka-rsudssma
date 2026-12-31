use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ParsedSpmEntry {
    pub code: String,
    pub period_month: u8,
    pub room_code: Option<String>,
    pub input_json: Value,
    pub is_right_block: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SpmImportPreview {
    pub items: Vec<ParsedSpmEntry>,
    pub ready_count: usize,
    pub skipped_autosync_count: usize,
    pub right_block_count: usize,
    pub subunit_count: usize,
    pub na_count: usize,
    pub warnings: Vec<String>,
}

const RAWAT_INAP_SUBUNITS: [&str; 6] = [
    "RANAK",
    "RBEDAH",
    "RISOLASI",
    "RPENYDALAM",
    "RSARAF",
    "RVIP",
];

fn parse_cell_num(raw: &str) -> Option<f64> {
    let s = raw.trim();
    if s.is_empty()
        || s == "-"
        || s.eq_ignore_ascii_case("n/a")
        || s.eq_ignore_ascii_case("#div/0!")
    {
        return None;
    }
    let clean = s.trim_end_matches('%').trim().replace(',', ".");
    clean.parse::<f64>().ok().filter(|n| n.is_finite())
}

fn parse_fraction(raw: &str) -> Option<(f64, f64)> {
    let (left, right) = raw.trim().split_once('/')?;
    if left.contains('#') || right.contains('#') {
        return None;
    }
    let n = parse_cell_num(left)?;
    let d = parse_cell_num(right)?;
    Some((n, d))
}

fn is_div_zero(raw: &str) -> bool {
    let s = raw.trim();
    s.eq_ignore_ascii_case("#div/0!") || s.eq_ignore_ascii_case("n/a") || s == "0/0"
}

fn detect_subunit_code(header_text: &str) -> Option<&'static str> {
    let upper = header_text.to_uppercase();
    if upper.contains("IPAL") || upper.contains("LIMBAH") || upper.contains("SURVEILAN") {
        return None;
    }
    for code in RAWAT_INAP_SUBUNITS {
        if upper.contains(code) {
            return Some(code);
        }
    }
    if upper.contains("ANAK") {
        return Some("RANAK");
    }
    if upper.contains("BEDAH") && !upper.contains("SENTRAL") {
        return Some("RBEDAH");
    }
    if upper.contains("ISOLASI") {
        return Some("RISOLASI");
    }
    if upper.contains("PENYAKIT DALAM") || upper.contains("PENY. DALAM") {
        return Some("RPENYDALAM");
    }
    if upper.contains("SARAF") {
        return Some("RSARAF");
    }
    if upper.contains("VIP") {
        return Some("RVIP");
    }
    None
}

fn is_skm_row(grid: &[Vec<String>], r: usize, c: usize) -> bool {
    let label = format!("{} {}", cell_at(grid, r, c + 1), cell_at(grid, r, c + 2)).to_uppercase();
    label.contains("KEPUASAN") || label.contains("SKM") || label.contains("IKM")
}

fn cell_at(grid: &[Vec<String>], r: usize, c: usize) -> &str {
    grid.get(r)
        .and_then(|row| row.get(c))
        .map(|s| s.as_str())
        .unwrap_or("")
}

fn parse_skm_cell(raw: &str) -> Option<(f64, Option<f64>)> {
    let s = raw.trim();
    if s.is_empty() || s == "-" || is_div_zero(s) {
        return None;
    }
    let lower = s.to_lowercase();
    if let Some(pos) = lower.find("n=").or_else(|| lower.find("n =")) {
        let score_part = s[..pos].trim().trim_end_matches(&[',', ';', '('][..]);
        let resp_part = s[pos..]
            .chars()
            .filter(|ch| ch.is_ascii_digit() || *ch == '.')
            .collect::<String>();
        let score = parse_cell_num(score_part)?;
        let resp = resp_part.parse::<f64>().ok().filter(|n| n.is_finite());
        return Some((score, resp));
    }
    None
}

fn parse_single_grid(
    grid: &[Vec<String>],
    autosync_codes: &HashSet<String>,
    out: &mut SpmImportPreview,
) {
    let mut skipped_seen: HashSet<String> = HashSet::new();

    for (r, row) in grid.iter().enumerate() {
        for (c, raw_cell) in row.iter().enumerate() {
            let cell = raw_cell.trim();
            let upper_cell = cell.to_uppercase();
            if !upper_cell.starts_with("SPM-") || upper_cell.len() > 10 {
                continue;
            }
            let code = upper_cell;
            if autosync_codes.contains(&code) {
                if skipped_seen.insert(code.clone()) {
                    out.skipped_autosync_count += 1;
                }
                continue;
            }

            let is_right = c >= 15;
            let room_code = if is_right {
                let mut found_sub = None;
                for hr in (r.saturating_sub(20)..=r).rev() {
                    let start_hc = c.saturating_sub(2);
                    let end_hc = (c + 14).min(grid.get(hr).map(|x| x.len()).unwrap_or(0));
                    for hc in start_hc..end_hc {
                        if let Some(sub) = detect_subunit_code(cell_at(grid, hr, hc)) {
                            found_sub = Some(sub.to_string());
                            break;
                        }
                    }
                    if found_sub.is_some() {
                        break;
                    }
                }
                found_sub
            } else {
                None
            };

            let skm_row = is_skm_row(grid, r, c);
            let data_start_col = c + 3;
            let mut last_skm_quarter: Option<(f64, Option<f64>)> = None;

            for m in 1u8..=12u8 {
                let mc = data_start_col + (m as usize - 1);
                let raw = cell_at(grid, r, mc);
                let trimmed = raw.trim();

                if trimmed.is_empty() || trimmed == "-" {
                    // Carry forward merged quarterly SKM cell across the 3 months of the quarter
                    if skm_row
                        && m % 3 != 1
                        && let Some((score, resp)) = last_skm_quarter
                    {
                        let mut input_json = json!({
                            "score_mean": score,
                            "respondents": resp.unwrap_or(1.0)
                        });
                        if let Some(obj) = input_json.as_object_mut()
                            && let Some(rc) = &room_code
                        {
                            obj.insert("room_code".to_string(), json!(rc));
                        }
                        if is_right && room_code.is_none() {
                            out.right_block_count += 1;
                        }
                        if room_code.is_some() {
                            out.subunit_count += 1;
                        }
                        out.items.push(ParsedSpmEntry {
                            code: code.clone(),
                            period_month: m,
                            room_code: room_code.clone(),
                            input_json,
                            is_right_block: is_right,
                        });
                    } else if m % 3 == 1 {
                        last_skm_quarter = None;
                    }
                    continue;
                }

                if is_div_zero(trimmed) {
                    out.na_count += 1;
                    out.warnings.push(format!(
                        "{code} bulan {m}: #DIV/0! / denominator 0 dikonversi menjadi N/A."
                    ));
                    out.items.push(ParsedSpmEntry {
                        code: code.clone(),
                        period_month: m,
                        room_code: room_code.clone(),
                        input_json: json!({"not_applicable": true, "denominator": 0}),
                        is_right_block: is_right,
                    });
                    continue;
                }

                if skm_row && let Some((score, resp)) = parse_skm_cell(trimmed) {
                    last_skm_quarter = Some((score, resp));
                    let mut input_json = json!({
                        "score_mean": score,
                        "respondents": resp.unwrap_or(1.0)
                    });
                    if let Some(obj) = input_json.as_object_mut()
                        && let Some(rc) = &room_code
                    {
                        obj.insert("room_code".to_string(), json!(rc));
                    }
                    if is_right && room_code.is_none() {
                        out.right_block_count += 1;
                    }
                    if room_code.is_some() {
                        out.subunit_count += 1;
                    }
                    out.items.push(ParsedSpmEntry {
                        code: code.clone(),
                        period_month: m,
                        room_code: room_code.clone(),
                        input_json,
                        is_right_block: is_right,
                    });
                    continue;
                }

                if let Some((num, den)) = parse_fraction(trimmed) {
                    if den == 0.0 {
                        out.na_count += 1;
                        out.items.push(ParsedSpmEntry {
                            code: code.clone(),
                            period_month: m,
                            room_code: room_code.clone(),
                            input_json: json!({"not_applicable": true, "denominator": 0}),
                            is_right_block: is_right,
                        });
                        continue;
                    }
                    if num > den {
                        out.warnings.push(format!(
                            "{code} bulan {m}: numerator ({num:.0}) > denominator ({den:.0})."
                        ));
                    }
                    let mut input_json = json!({ "numerator": num, "denominator": den });
                    if let Some(obj) = input_json.as_object_mut()
                        && let Some(rc) = &room_code
                    {
                        obj.insert("room_code".to_string(), json!(rc));
                    }
                    if is_right && room_code.is_none() {
                        out.right_block_count += 1;
                    }
                    if room_code.is_some() {
                        out.subunit_count += 1;
                    }
                    out.items.push(ParsedSpmEntry {
                        code: code.clone(),
                        period_month: m,
                        room_code: room_code.clone(),
                        input_json,
                        is_right_block: is_right,
                    });
                    continue;
                }

                if let Some(val) = parse_cell_num(trimmed) {
                    if skm_row && m % 3 == 1 {
                        last_skm_quarter = Some((val, None));
                    }
                    let mut input_json = if code == "SPM-073" && is_right {
                        let bod = parse_cell_num(cell_at(grid, r, 3 + (m as usize - 1)));
                        let cod = parse_cell_num(cell_at(grid, r + 1, 3 + (m as usize - 1)));
                        let tss = parse_cell_num(cell_at(grid, r + 2, 3 + (m as usize - 1)));
                        let ph = parse_cell_num(cell_at(grid, r + 3, 3 + (m as usize - 1)));
                        json!({
                            "value": val,
                            "lab_params": { "bod": bod, "cod": cod, "tss": tss, "ph": ph }
                        })
                    } else if skm_row {
                        json!({ "score_mean": val, "respondents": 1 })
                    } else {
                        json!({ "value": val })
                    };

                    if val > 100.0 && code != "SPM-087" && code != "SPM-005" && code != "SPM-013" {
                        out.warnings
                            .push(format!("{code} bulan {m}: nilai {val} melebihi 100."));
                    }
                    if let Some(obj) = input_json.as_object_mut()
                        && let Some(rc) = &room_code
                    {
                        obj.insert("room_code".to_string(), json!(rc));
                    }
                    if is_right && room_code.is_none() {
                        out.right_block_count += 1;
                    }
                    if room_code.is_some() {
                        out.subunit_count += 1;
                    }
                    out.items.push(ParsedSpmEntry {
                        code: code.clone(),
                        period_month: m,
                        room_code: room_code.clone(),
                        input_json,
                        is_right_block: is_right,
                    });
                }
            }
        }
    }
}

pub fn parse_spm_multiblock_grid(
    grid: &[Vec<String>],
    autosync_codes: &HashSet<String>,
) -> SpmImportPreview {
    let mut out = SpmImportPreview {
        items: Vec::new(),
        ready_count: 0,
        skipped_autosync_count: 0,
        right_block_count: 0,
        subunit_count: 0,
        na_count: 0,
        warnings: Vec::new(),
    };
    parse_single_grid(grid, autosync_codes, &mut out);
    out.ready_count = out.items.len();
    out
}

pub fn parse_spm_multiblock_sheets(
    sheets: &[(String, Vec<Vec<String>>)],
    autosync_codes: &HashSet<String>,
) -> SpmImportPreview {
    let mut out = SpmImportPreview {
        items: Vec::new(),
        ready_count: 0,
        skipped_autosync_count: 0,
        right_block_count: 0,
        subunit_count: 0,
        na_count: 0,
        warnings: Vec::new(),
    };
    let has_non_report = sheets.iter().any(|(name, grid)| {
        let lower = name.to_lowercase();
        !lower.contains("report")
            && !lower.contains("rekap")
            && !lower.contains("ringkasan")
            && grid.iter().any(|row| {
                row.iter()
                    .any(|c| c.trim().to_uppercase().starts_with("SPM-"))
            })
    });
    for (name, grid) in sheets {
        let lower = name.to_lowercase();
        if has_non_report
            && (lower.contains("report") || lower.contains("rekap") || lower.contains("ringkasan"))
        {
            continue;
        }
        parse_single_grid(grid, autosync_codes, &mut out);
    }
    out.ready_count = out.items.len();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_right_block_ipal_and_surveilance_and_subunits() {
        let mut grid = vec![vec![String::new(); 35]; 14];
        grid[0][3] = "18.5".into();
        grid[1][3] = "42.0".into();
        grid[2][3] = "15.0".into();
        grid[3][3] = "7.2".into();
        grid[0][16] = "SPM-073".into();
        grid[0][19] = "100".into();

        grid[5][16] = "SPM-096".into();
        grid[5][19] = "#DIV/0!".into();
        grid[5][20] = "95".into();

        grid[7][16] = "RANAK".into();
        grid[8][16] = "SPM-016".into();
        grid[8][19] = "166/164".into();

        grid[9][0] = "SPM-019".into();
        grid[9][3] = "88".into();

        // SKM quarterly merged cell
        grid[11][0] = "SPM-006".into();
        grid[11][1] = "Kepuasan Pelanggan SKM".into();
        grid[11][3] = "82.5 (n=120)".into();

        let mut autosync = HashSet::new();
        autosync.insert("SPM-019".to_string());

        let preview = parse_spm_multiblock_grid(&grid, &autosync);
        assert_eq!(preview.skipped_autosync_count, 1);
        assert_eq!(preview.na_count, 1);
        assert_eq!(preview.right_block_count, 2);
        assert_eq!(preview.subunit_count, 1);
        assert!(preview.warnings.iter().any(|w| w.contains("numerator")));

        let ipal = preview.items.iter().find(|i| i.code == "SPM-073").unwrap();
        assert_eq!(ipal.input_json["lab_params"]["bod"], json!(18.5));
        assert_eq!(ipal.input_json["lab_params"]["ph"], json!(7.2));

        let ranak = preview.items.iter().find(|i| i.code == "SPM-016").unwrap();
        assert_eq!(ranak.room_code.as_deref(), Some("RANAK"));
        assert_eq!(ranak.input_json["numerator"], json!(166.0));
        assert_eq!(ranak.input_json["denominator"], json!(164.0));

        let skm_m1 = preview
            .items
            .iter()
            .find(|i| i.code == "SPM-006" && i.period_month == 1)
            .unwrap();
        let skm_m2 = preview
            .items
            .iter()
            .find(|i| i.code == "SPM-006" && i.period_month == 2)
            .unwrap();
        assert_eq!(skm_m1.input_json["score_mean"], json!(82.5));
        assert_eq!(skm_m1.input_json["respondents"], json!(120.0));
        assert_eq!(skm_m2.input_json["score_mean"], json!(82.5));
    }

    #[test]
    fn skips_report_sheet_when_data_sheet_exists() {
        let mut data_sheet = vec![vec![String::new(); 20]; 2];
        data_sheet[0][0] = "SPM-001".into();
        data_sheet[0][3] = "100".into();

        let mut report_sheet = vec![vec![String::new(); 20]; 2];
        report_sheet[0][0] = "SPM-001".into();
        report_sheet[0][3] = "78.2".into();

        let preview = parse_spm_multiblock_sheets(
            &[
                ("Report".into(), report_sheet),
                ("SPM 2026".into(), data_sheet),
            ],
            &HashSet::new(),
        );
        assert_eq!(preview.items.len(), 1);
        assert_eq!(preview.items[0].input_json["value"], json!(100.0));
    }
}
