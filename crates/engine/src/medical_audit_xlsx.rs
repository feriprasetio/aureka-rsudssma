#![forbid(unsafe_code)]

use crate::medical_audit::{MedicalAuditSummary, ReportingWindow};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct TopicReviewText {
    pub analysis_text: String,
    pub recommendation_text: String,
    pub kemenkes_feedback_text: String,
    pub review_status: String,
}

pub fn xlsx_filename(year: i32, window: ReportingWindow) -> String {
    match window {
        ReportingWindow::KemenkesJanNov => {
            format!("{year} Rekap Audit Medis Kemenkes (Jan-Nov).xlsx")
        }
        ReportingWindow::InternalJanDes => {
            format!("{year} Rekap Audit Medis Tahunan RS (Jan-Des).xlsx")
        }
    }
}

pub fn build_kemenkes_audit_xlsx(
    summary: &MedicalAuditSummary,
    reviews: &BTreeMap<String, TopicReviewText>,
) -> Vec<u8> {
    let mut sheet_names = Vec::with_capacity(11);
    sheet_names.push("Ringkasan".to_string());
    sheet_names.push("Rekap Lengkap".to_string());
    for t in &summary.topics {
        sheet_names.push(t.sheet_name.clone());
    }

    let mut files: Vec<(String, Vec<u8>)> = vec![
        (
            "[Content_Types].xml".to_string(),
            content_types_xml(sheet_names.len()).into_bytes(),
        ),
        ("_rels/.rels".to_string(), root_rels_xml().into_bytes()),
        (
            "xl/workbook.xml".to_string(),
            workbook_xml(&sheet_names).into_bytes(),
        ),
        (
            "xl/_rels/workbook.xml.rels".to_string(),
            workbook_rels_xml(sheet_names.len()).into_bytes(),
        ),
        ("xl/styles.xml".to_string(), styles_xml().into_bytes()),
        (
            "xl/worksheets/sheet1.xml".to_string(),
            build_ringkasan_sheet(summary, reviews).into_bytes(),
        ),
        (
            "xl/worksheets/sheet2.xml".to_string(),
            build_rekap_lengkap_sheet(summary, reviews).into_bytes(),
        ),
    ];

    for (idx, topic) in summary.topics.iter().enumerate() {
        let rev = reviews.get(&topic.topic_id).cloned().unwrap_or_default();
        let xml = build_topic_sheet(summary, topic, &rev);
        files.push((
            format!("xl/worksheets/sheet{}.xml", idx + 3),
            xml.into_bytes(),
        ));
    }

    build_zip_store(&files)
}

fn xml_escape(s: &str) -> String {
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

fn cell_str(cell_ref: &str, style: u32, val: &str) -> String {
    format!(
        "<c r=\"{cell_ref}\" s=\"{style}\" t=\"inlineStr\"><is><t>{}</t></is></c>",
        xml_escape(val)
    )
}

fn cell_num(cell_ref: &str, style: u32, val: u64) -> String {
    format!("<c r=\"{cell_ref}\" s=\"{style}\"><v>{val}</v></c>")
}

fn cell_formula(cell_ref: &str, style: u32, formula: &str) -> String {
    format!(
        "<c r=\"{cell_ref}\" s=\"{style}\"><f>{}</f></c>",
        xml_escape(formula)
    )
}

fn build_ringkasan_sheet(
    summary: &MedicalAuditSummary,
    reviews: &BTreeMap<String, TopicReviewText>,
) -> String {
    let mut rows = String::new();
    rows.push_str(&format!(
        "<row r=\"1\">{}</row>",
        cell_str(
            "A1",
            1,
            &format!(
                "REKAPITULASI AUDIT MEDIS RSUD SULTAN SYARIF MOHAMAD ALKADRIE — TAHUN {}",
                summary.year
            )
        )
    ));
    rows.push_str(&format!(
        "<row r=\"2\">{}</row>",
        cell_str(
            "A2",
            0,
            &format!(
                "Periode: {} ({} s.d. {})",
                summary.reporting_window.label(),
                summary.cutoff_start,
                summary.cutoff_end
            )
        )
    ));
    rows.push_str(&format!(
        "<row r=\"4\">{}{}{}{}{}{}{}{}</row>",
        cell_str("A4", 2, "No"),
        cell_str("B4", 2, "Topik Audit Medis"),
        cell_str("C4", 2, "Unit / SMF"),
        cell_str("D4", 2, "Jml Kriteria"),
        cell_str("E4", 2, "Maks N"),
        cell_str("F4", 2, "Rata Kesesuaian (%)"),
        cell_str("G4", 2, "Rata Ketidaksesuaian (%)"),
        cell_str("H4", 2, "Status Validasi / Telaah"),
    ));

    let start_row = 5usize;
    for (idx, topic) in summary.topics.iter().enumerate() {
        let r = start_row + idx;
        let last_crit_row = 6 + topic.criteria.len();
        let sheet_ref = format!("'{}'", topic.sheet_name.replace('\'', "''"));
        let rev_status = reviews
            .get(&topic.topic_id)
            .map(|x| x.review_status.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("belum_diisi");

        rows.push_str(&format!(
            "<row r=\"{r}\">{}{}{}{}{}{}{}{}</row>",
            cell_num(&format!("A{r}"), 0, (idx + 1) as u64),
            cell_str(&format!("B{r}"), 0, &topic.topic_name),
            cell_str(&format!("C{r}"), 0, &topic.unit_name),
            cell_num(&format!("D{r}"), 0, topic.criteria_count as u64),
            cell_formula(
                &format!("E{r}"),
                0,
                &format!("MAX({sheet_ref}!B7:B{last_crit_row})")
            ),
            cell_formula(
                &format!("F{r}"),
                3,
                &format!("AVERAGE({sheet_ref}!G7:G{last_crit_row})")
            ),
            cell_formula(
                &format!("G{r}"),
                4,
                &format!("AVERAGE({sheet_ref}!H7:H{last_crit_row})")
            ),
            cell_str(
                &format!("H{r}"),
                0,
                &format!("{} / {}", topic.validation_status, rev_status)
            ),
        ));
    }

    let end_row = start_row + summary.topics.len().saturating_sub(1);
    let total_row = end_row + 1;
    rows.push_str(&format!(
        "<row r=\"{total_row}\">{}{}{}{}{}{}{}{}</row>",
        cell_str(&format!("A{total_row}"), 2, ""),
        cell_str(&format!("B{total_row}"), 2, "TOTAL / RATA-RATA KESELURUHAN"),
        cell_str(&format!("C{total_row}"), 2, "9 Topik Resmi"),
        cell_formula(
            &format!("D{total_row}"),
            2,
            &format!("SUM(D{start_row}:D{end_row})")
        ),
        cell_formula(
            &format!("E{total_row}"),
            2,
            &format!("SUM(E{start_row}:E{end_row})")
        ),
        cell_formula(
            &format!("F{total_row}"),
            3,
            &format!("AVERAGE(F{start_row}:F{end_row})")
        ),
        cell_formula(
            &format!("G{total_row}"),
            4,
            &format!("AVERAGE(G{start_row}:G{end_row})")
        ),
        cell_str(
            &format!("H{total_row}"),
            2,
            &format!(
                "Perlu Cek: {} | Tertinggal: {} | Lengkap: {}",
                summary.count_perlu_cek, summary.count_tertinggal, summary.count_lengkap
            )
        ),
    ));

    let mut note_row = total_row + 2;
    rows.push_str(&format!(
        "<row r=\"{note_row}\">{}</row>",
        cell_str(
            &format!("A{note_row}"),
            1,
            "CATATAN VALIDASI OTOMATIS (5 GUARDRAILS PRE-SUBMIT)"
        )
    ));
    note_row += 1;
    for topic in &summary.topics {
        for g in &topic.guardrails {
            rows.push_str(&format!(
                "<row r=\"{note_row}\">{}{}{}</row>",
                cell_str(&format!("A{note_row}"), 0, &topic.sheet_name),
                cell_str(&format!("B{note_row}"), 0, &g.title),
                cell_str(&format!("C{note_row}"), 0, &g.detail),
            ));
            note_row += 1;
        }
    }

    wrap_worksheet(&rows)
}

fn build_rekap_lengkap_sheet(
    summary: &MedicalAuditSummary,
    reviews: &BTreeMap<String, TopicReviewText>,
) -> String {
    let mut rows = String::new();
    let mut r = 1usize;
    rows.push_str(&format!(
        "<row r=\"{r}\">{}</row>",
        cell_str(
            &format!("A{r}"),
            1,
            &format!(
                "REKAP LENGKAP AUDIT MEDIS 9 TOPIK (50 KRITERIA) — {}",
                summary.year
            )
        )
    ));
    r += 2;

    for topic in &summary.topics {
        rows.push_str(&format!(
            "<row r=\"{r}\">{}{}</row>",
            cell_str(&format!("A{r}"), 1, &topic.topic_name),
            cell_str(&format!("B{r}"), 0, &topic.unit_name),
        ));
        r += 1;
        rows.push_str(&format!(
            "<row r=\"{r}\">{}{}{}{}{}{}{}{}</row>",
            cell_str(&format!("A{r}"), 2, "Kriteria Audit"),
            cell_str(&format!("B{r}"), 2, "Sample (N)"),
            cell_str(&format!("C{r}"), 2, "Code 1"),
            cell_str(&format!("D{r}"), 2, "Code 2"),
            cell_str(&format!("E{r}"), 2, "Code 3"),
            cell_str(&format!("F{r}"), 2, "Tanpa Code"),
            cell_str(&format!("G{r}"), 2, "Kesesuaian (%)"),
            cell_str(&format!("H{r}"), 2, "Ketidaksesuaian (%)"),
        ));
        r += 1;
        for c in &topic.criteria {
            rows.push_str(&format!(
                "<row r=\"{r}\">{}{}{}{}{}{}{}{}</row>",
                cell_str(&format!("A{r}"), 0, &format!("[{}] {}", c.code, c.title)),
                cell_num(&format!("B{r}"), 0, c.sample_count),
                cell_num(&format!("C{r}"), 0, c.code1),
                cell_num(&format!("D{r}"), 0, c.code2),
                cell_num(&format!("E{r}"), 0, c.code3),
                cell_num(&format!("F{r}"), 0, c.tanpa_code),
                cell_formula(
                    &format!("G{r}"),
                    3,
                    &format!("IF(B{r}=0,0,(C{r}+D{r})/B{r}*100)")
                ),
                cell_formula(&format!("H{r}"), 4, &format!("IF(B{r}=0,0,E{r}/B{r}*100)")),
            ));
            r += 1;
        }
        let rev = reviews.get(&topic.topic_id).cloned().unwrap_or_default();
        rows.push_str(&format!(
            "<row r=\"{r}\">{}{}</row>",
            cell_str(&format!("A{r}"), 2, "Analisis"),
            cell_str(&format!("B{r}"), 0, &rev.analysis_text),
        ));
        r += 1;
        rows.push_str(&format!(
            "<row r=\"{r}\">{}{}</row>",
            cell_str(&format!("A{r}"), 2, "Rekomendasi"),
            cell_str(&format!("B{r}"), 0, &rev.recommendation_text),
        ));
        r += 1;
        rows.push_str(&format!(
            "<row r=\"{r}\">{}{}</row>",
            cell_str(&format!("A{r}"), 2, "Tanggapan Tim Audit Klinis Kemenkes"),
            cell_str(&format!("B{r}"), 0, &rev.kemenkes_feedback_text),
        ));
        r += 2;
    }

    wrap_worksheet(&rows)
}

fn build_topic_sheet(
    summary: &MedicalAuditSummary,
    topic: &crate::medical_audit::TopicAggregate,
    rev: &TopicReviewText,
) -> String {
    let mut rows = String::new();
    rows.push_str(&format!(
        "<row r=\"1\">{}</row>",
        cell_str("A1", 1, &topic.topic_name)
    ));
    rows.push_str(&format!(
        "<row r=\"2\">{}</row>",
        cell_str("A2", 0, &format!("Unit / SMF: {}", topic.unit_name))
    ));
    rows.push_str(&format!(
        "<row r=\"3\">{}</row>",
        cell_str(
            "A3",
            0,
            &format!(
                "Periode: {} ({} s.d. {})",
                summary.reporting_window.label(),
                summary.cutoff_start,
                summary.cutoff_end
            )
        )
    ));
    rows.push_str(&format!(
        "<row r=\"6\">{}{}{}{}{}{}{}{}</row>",
        cell_str("A6", 2, "Kriteria Audit"),
        cell_str("B6", 2, "Sample (N)"),
        cell_str("C6", 2, "Code 1"),
        cell_str("D6", 2, "Code 2"),
        cell_str("E6", 2, "Code 3"),
        cell_str("F6", 2, "Tanpa Code"),
        cell_str("G6", 2, "Kesesuaian (%)"),
        cell_str("H6", 2, "Ketidaksesuaian (%)"),
    ));

    let mut r = 7usize;
    for c in &topic.criteria {
        rows.push_str(&format!(
            "<row r=\"{r}\">{}{}{}{}{}{}{}{}</row>",
            cell_str(&format!("A{r}"), 0, &format!("[{}] {}", c.code, c.title)),
            cell_num(&format!("B{r}"), 0, c.sample_count),
            cell_num(&format!("C{r}"), 0, c.code1),
            cell_num(&format!("D{r}"), 0, c.code2),
            cell_num(&format!("E{r}"), 0, c.code3),
            cell_num(&format!("F{r}"), 0, c.tanpa_code),
            cell_formula(
                &format!("G{r}"),
                3,
                &format!("IF(B{r}=0,0,(C{r}+D{r})/B{r}*100)")
            ),
            cell_formula(&format!("H{r}"), 4, &format!("IF(B{r}=0,0,E{r}/B{r}*100)")),
        ));
        r += 1;
    }

    let last_r = r.saturating_sub(1);
    rows.push_str(&format!(
        "<row r=\"{r}\">{}{}{}{}{}{}{}{}</row>",
        cell_str(&format!("A{r}"), 2, "RATA-RATA / MAKS N"),
        cell_formula(&format!("B{r}"), 2, &format!("MAX(B7:B{last_r})")),
        cell_formula(&format!("C{r}"), 2, &format!("SUM(C7:C{last_r})")),
        cell_formula(&format!("D{r}"), 2, &format!("SUM(D7:D{last_r})")),
        cell_formula(&format!("E{r}"), 2, &format!("SUM(E7:E{last_r})")),
        cell_formula(&format!("F{r}"), 2, &format!("SUM(F7:F{last_r})")),
        cell_formula(&format!("G{r}"), 3, &format!("AVERAGE(G7:G{last_r})")),
        cell_formula(&format!("H{r}"), 4, &format!("AVERAGE(H7:H{last_r})")),
    ));

    r += 2;
    rows.push_str(&format!(
        "<row r=\"{r}\">{}{}</row>",
        cell_str(&format!("A{r}"), 2, "Analisis"),
        cell_str(&format!("B{r}"), 0, &rev.analysis_text),
    ));
    r += 1;
    rows.push_str(&format!(
        "<row r=\"{r}\">{}{}</row>",
        cell_str(&format!("A{r}"), 2, "Rekomendasi"),
        cell_str(&format!("B{r}"), 0, &rev.recommendation_text),
    ));
    r += 1;
    rows.push_str(&format!(
        "<row r=\"{r}\">{}{}</row>",
        cell_str(&format!("A{r}"), 2, "Tanggapan Tim Audit Klinis Kemenkes"),
        cell_str(&format!("B{r}"), 0, &rev.kemenkes_feedback_text),
    ));

    wrap_worksheet(&rows)
}

fn wrap_worksheet(sheet_data: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
         <cols>\
         <col min=\"1\" max=\"1\" width=\"44\" customWidth=\"1\"/>\
         <col min=\"2\" max=\"6\" width=\"14\" customWidth=\"1\"/>\
         <col min=\"7\" max=\"8\" width=\"18\" customWidth=\"1\"/>\
         </cols>\
         <sheetData>{sheet_data}</sheetData>\
         </worksheet>"
    )
}

fn content_types_xml(sheet_count: usize) -> String {
    let mut overrides = String::new();
    for i in 1..=sheet_count {
        overrides.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>\
         <Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>\
         {overrides}\
         </Types>"
    )
}

fn root_rels_xml() -> String {
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
     <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
     <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>\
     </Relationships>"
        .to_string()
}

fn workbook_xml(sheet_names: &[String]) -> String {
    let mut sheets = String::new();
    for (idx, name) in sheet_names.iter().enumerate() {
        let id = idx + 1;
        sheets.push_str(&format!(
            "<sheet name=\"{}\" sheetId=\"{id}\" r:id=\"rId{id}\"/>",
            xml_escape(name)
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
         xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
         <sheets>{sheets}</sheets>\
         </workbook>"
    )
}

fn workbook_rels_xml(sheet_count: usize) -> String {
    let mut rels = String::new();
    for i in 1..=sheet_count {
        rels.push_str(&format!(
            "<Relationship Id=\"rId{i}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>"
        ));
    }
    let style_id = sheet_count + 1;
    rels.push_str(&format!(
        "<Relationship Id=\"rId{style_id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>"
    ));
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         {rels}\
         </Relationships>"
    )
}

fn styles_xml() -> String {
    // Style indices:
    // 0 = normal, 1 = title bold, 2 = header bold + light green fill,
    // 3 = Kesesuaian % (0.00 + light blue fill #DBEAFE),
    // 4 = Ketidaksesuaian % (0.00 + light yellow fill #FEF9C3)
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
     <styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
     <fonts count=\"2\">\
       <font><sz val=\"10\"/><name val=\"Calibri\"/></font>\
       <font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font>\
     </fonts>\
     <fills count=\"5\">\
       <fill><patternFill patternType=\"none\"/></fill>\
       <fill><patternFill patternType=\"gray125\"/></fill>\
       <fill><patternFill patternType=\"solid\"><fgColor rgb=\"FFEAF5EE\"/></patternFill></fill>\
       <fill><patternFill patternType=\"solid\"><fgColor rgb=\"FFDBEAFE\"/></patternFill></fill>\
       <fill><patternFill patternType=\"solid\"><fgColor rgb=\"FFFEF9C3\"/></patternFill></fill>\
     </fills>\
     <borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>\
     <cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>\
     <cellXfs count=\"5\">\
       <xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>\
       <xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>\
       <xf numFmtId=\"0\" fontId=\"1\" fillId=\"2\" borderId=\"0\" xfId=\"0\" applyFont=\"1\" applyFill=\"1\"/>\
       <xf numFmtId=\"2\" fontId=\"0\" fillId=\"3\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\" applyFill=\"1\"/>\
       <xf numFmtId=\"2\" fontId=\"0\" fillId=\"4\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\" applyFill=\"1\"/>\
     </cellXfs>\
     </styleSheet>"
        .to_string()
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn build_zip_store(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();

    for (name, data) in entries {
        let offset = out.len() as u32;
        let name_bytes = name.as_bytes();
        let crc = crc32(data);
        let size = data.len() as u32;

        // Local file header
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method: store
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central directory header
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // method: store
        central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central.extend_from_slice(&0u16.to_le_bytes()); // mod date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra len
        central.extend_from_slice(&0u16.to_le_bytes()); // comment len
        central.extend_from_slice(&0u16.to_le_bytes()); // disk start
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attr
        central.extend_from_slice(&0u32.to_le_bytes()); // external attr
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);

    // End of central directory record
    let count = entries.len() as u16;
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // disk num
    out.extend_from_slice(&0u16.to_le_bytes()); // cd start disk
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::medical_audit::{CriterionInput, OFFICIAL_TOPICS, aggregate_medical_audit};

    #[test]
    fn generates_valid_11_sheet_xlsx_with_active_formulas() {
        let mut inputs = Vec::new();
        for def in OFFICIAL_TOPICS {
            for &code in def.criteria_codes {
                inputs.push(CriterionInput {
                    indicator_id: format!("id-{code}"),
                    code: code.to_string(),
                    title: format!("Kriteria {code}"),
                    indicator_type: "IMP-Unit Audit Medis".to_string(),
                    unit_name: def.unit_hint.to_string(),
                    code1: 8,
                    code2: 1,
                    code3: 1,
                    uncoded: 0,
                    pending: 0,
                    last_data_date: Some("2026-11-25".to_string()),
                    code2_reasons: Vec::new(),
                    code3_reasons: Vec::new(),
                });
            }
        }
        let summary = aggregate_medical_audit(2026, ReportingWindow::KemenkesJanNov, &inputs);
        let mut reviews = BTreeMap::new();
        reviews.insert(
            "audit-stemi".to_string(),
            TopicReviewText {
                analysis_text: "Kesesuaian STEMI mencapai 90%.".to_string(),
                recommendation_text: "Pertahankan kepatuhan door-to-ECG.".to_string(),
                kemenkes_feedback_text: "Diterima Tim Audit Klinis Kemenkes.".to_string(),
                review_status: "final_ready".to_string(),
            },
        );

        let bytes = build_kemenkes_audit_xlsx(&summary, &reviews);
        assert!(bytes.starts_with(b"PK\x03\x04"));
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("xl/worksheets/sheet11.xml"));
        assert!(text.contains("name=\"Ringkasan\""));
        assert!(text.contains("name=\"Rekap Lengkap\""));
        assert!(text.contains("name=\"STEMI\""));
        assert!(text.contains("name=\"Ca Mammae\""));
        assert!(text.contains("IF(B7=0,0,(C7+D7)/B7*100)"));
        assert!(text.contains("IF(B7=0,0,E7/B7*100)"));
        assert!(text.contains("MAX(&apos;STEMI&apos;!B7:B12)"));
        assert!(text.contains("Kesesuaian STEMI mencapai 90%."));
    }
}
