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

fn is_div_zero(raw: &str) -> bool {
    let s = raw.trim();
    s.eq_ignore_ascii_case("#div/0!") || s.eq_ignore_ascii_case("n/a")
}

fn detect_subunit_code(header_text: &str) -> Option<&'static str> {
    let upper = header_text.to_uppercase();
    for code in RAWAT_INAP_SUBUNITS {
        if upper.contains(code) {
            return Some(code);
        }
    }
    if upper.contains("ANAK") {
        return Some("RANAK");
    }
    if upper.contains("BEDAH") {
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

fn cell_at(grid: &[Vec<String>], r: usize, c: usize) -> &str {
    grid.get(r)
        .and_then(|row| row.get(c))
        .map(|s| s.as_str())
        .unwrap_or("")
}

pub fn parse_spm_multiblock_grid(
    grid: &[Vec<String>],
    autosync_codes: &HashSet<String>,
) -> SpmImportPreview {
    let mut items = Vec::new();
    let mut warnings = Vec::new();
    let mut skipped_autosync_count = 0usize;
    let mut right_block_count = 0usize;
    let mut subunit_count = 0usize;
    let mut na_count = 0usize;

    // Detect horizontal block headers (e.g. col 0 = primary A:O, col >= 19 = right blocks T:AE or sub-units T:DG)
    let mut block_starts: Vec<(usize, Option<String>, bool)> = vec![(3, None, false)];
    for row in grid.iter().take(300) {
        for (c, cell) in row.iter().enumerate().skip(15) {
            let txt = cell.trim();
            if txt.is_empty() {
                continue;
            }
            let upper = txt.to_uppercase();
            if let Some(sub) = detect_subunit_code(&upper) {
                if !block_starts.iter().any(|(col, _, _)| *col == c) {
                    block_starts.push((c, Some(sub.to_string()), true));
                }
            } else if (upper.contains("IPAL")
                || upper.contains("SURVEILAN")
                || upper.contains("SPM-073")
                || upper.contains("SPM-096"))
                && !block_starts.iter().any(|(col, _, _)| *col == c)
            {
                block_starts.push((c, None, true));
            }
        }
    }

    // Scan rows for SPM codes in both primary (col 0..3) and right-side blocks (col >= 15)
    for (r, row) in grid.iter().enumerate() {
        for (c, raw_cell) in row.iter().enumerate() {
            let cell = raw_cell.trim();
            if !cell.to_uppercase().starts_with("SPM-") || cell.len() > 10 {
                continue;
            }
            let code = cell.to_uppercase();
            if autosync_codes.contains(&code) {
                skipped_autosync_count += 1;
                continue;
            }

            let is_right = c >= 15;
            let room_code = if is_right {
                // Look up nearest header above for Rawat Inap sub-unit vs primary right-side group (IPAL / Surveilance)
                let mut found_sub = None;
                for hr in (r.saturating_sub(15)..r).rev() {
                    if let Some(sub) = detect_subunit_code(cell_at(grid, hr, c)) {
                        found_sub = Some(sub.to_string());
                        break;
                    }
                }
                found_sub
            } else {
                None
            };

            let data_start_col = c + 3;
            for m in 1u8..=12u8 {
                let mc = data_start_col + (m as usize - 1);
                let raw = cell_at(grid, r, mc);
                if raw.trim().is_empty() || raw.trim() == "-" {
                    continue;
                }
                if is_div_zero(raw) {
                    na_count += 1;
                    items.push(ParsedSpmEntry {
                        code: code.clone(),
                        period_month: m,
                        room_code: room_code.clone(),
                        input_json: json!({"not_applicable": true, "denominator": 0}),
                        is_right_block: is_right,
                    });
                    continue;
                }
                if let Some(val) = parse_cell_num(raw) {
                    let mut input_json = if code == "SPM-073" && is_right {
                        // Also extract 4 lab params (BOD, COD, TSS, pH) from left block D:O (cols 3..15) if present
                        let bod = parse_cell_num(cell_at(grid, r, 3 + (m as usize - 1)));
                        let cod = parse_cell_num(cell_at(grid, r + 1, 3 + (m as usize - 1)));
                        let tss = parse_cell_num(cell_at(grid, r + 2, 3 + (m as usize - 1)));
                        let ph = parse_cell_num(cell_at(grid, r + 3, 3 + (m as usize - 1)));
                        json!({
                            "value": val,
                            "lab_params": { "bod": bod, "cod": cod, "tss": tss, "ph": ph }
                        })
                    } else {
                        json!({ "value": val })
                    };

                    if val > 100.0 && code != "SPM-087" && code != "SPM-005" && code != "SPM-013" {
                        warnings.push(format!("{code} bulan {m}: nilai {val} melebihi 100."));
                    }
                    if let Some(obj) = input_json.as_object_mut()
                        && let Some(rc) = &room_code
                    {
                        obj.insert("room_code".to_string(), json!(rc));
                    }
                    if is_right && room_code.is_none() {
                        right_block_count += 1;
                    }
                    if room_code.is_some() {
                        subunit_count += 1;
                    }
                    items.push(ParsedSpmEntry {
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

    let ready_count = items.len();
    SpmImportPreview {
        items,
        ready_count,
        skipped_autosync_count,
        right_block_count,
        subunit_count,
        na_count,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_right_block_ipal_and_surveilance_and_subunits() {
        let mut grid = vec![vec![String::new(); 35]; 10];
        // Row 0: IPAL lab params in D (col 3) and SPM-073 in right block col 16
        grid[0][3] = "18.5".into(); // BOD
        grid[1][3] = "42.0".into(); // COD
        grid[2][3] = "15.0".into(); // TSS
        grid[3][3] = "7.2".into(); // pH
        grid[0][16] = "SPM-073".into();
        grid[0][19] = "100".into(); // Month 1

        // Row 5: Surveilance SPM-096 in right block col 16
        grid[5][16] = "SPM-096".into();
        grid[5][19] = "#DIV/0!".into(); // Month 1 N/A
        grid[5][20] = "95".into(); // Month 2

        // Row 7: Rawat Inap sub-unit RANAK header in col 16, SPM-016 in row 8 col 16
        grid[7][16] = "RANAK".into();
        grid[8][16] = "SPM-016".into();
        grid[8][19] = "100".into();

        // Row 9: Auto-Sync protected SPM-019 in col 0
        grid[9][0] = "SPM-019".into();
        grid[9][3] = "88".into();

        let mut autosync = HashSet::new();
        autosync.insert("SPM-019".to_string());

        let preview = parse_spm_multiblock_grid(&grid, &autosync);
        assert_eq!(preview.skipped_autosync_count, 1);
        assert_eq!(preview.na_count, 1);
        assert_eq!(preview.right_block_count, 2); // SPM-073 m1 + SPM-096 m2
        assert_eq!(preview.subunit_count, 1); // RANAK SPM-016 m1

        let ipal = preview.items.iter().find(|i| i.code == "SPM-073").unwrap();
        assert_eq!(ipal.input_json["lab_params"]["bod"], json!(18.5));
        assert_eq!(ipal.input_json["lab_params"]["ph"], json!(7.2));

        let ranak = preview.items.iter().find(|i| i.code == "SPM-016").unwrap();
        assert_eq!(ranak.room_code.as_deref(), Some("RANAK"));
    }
}
