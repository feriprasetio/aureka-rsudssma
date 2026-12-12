//! Source filename hints only, never ownership or import authorization.
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hint {
    pub room_id: Option<u32>,
    pub kind: &'static str,
    pub unit: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_row: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duplicate_family: Option<&'static str>,
}
type Rule = (
    &'static str,
    u32,
    &'static str,
    &'static str,
    u32,
    &'static str,
);
const RULES: &[Rule] = &[
    (
        "informasi dan pengaduan",
        1,
        "Informasi dan Pengaduan",
        "unit",
        0,
        "",
    ),
    (
        "informatika dan teknologi",
        2,
        "Informatika dan Teknologi",
        "unit",
        0,
        "",
    ),
    ("ambulance", 3, "Instalasi Ambulance", "unit", 0, ""),
    (
        "instalasi bedah sentral",
        4,
        "Instalasi Bedah Sentral",
        "unit",
        0,
        "",
    ),
    (
        "instalasi farmasi",
        5,
        "Instalasi Farmasi",
        "pharmacy_multisheet",
        0,
        "",
    ),
    (
        "instalasi gawat darurat",
        6,
        "Instalasi Gawat Darurat",
        "unit",
        3,
        "",
    ),
    ("instalasi gizi", 7, "Instalasi Gizi", "unit", 0, ""),
    ("hemodial", 8, "Instalasi Hemodialisis", "unit", 0, ""),
    (
        "instalasi laboratorium",
        9,
        "Instalasi Laboratorium",
        "unit",
        0,
        "",
    ),
    (
        "instalasi radiologi",
        10,
        "Instalasi Radiologi",
        "unit",
        0,
        "",
    ),
    (
        "instalasi rawat jalan",
        11,
        "Instalasi Rawat Jalan",
        "outpatient_matrix",
        0,
        "",
    ),
    (
        "instalasi rehab medik",
        12,
        "Instalasi Rehab Medik",
        "unit",
        0,
        "",
    ),
    (
        "instalasi rekam medis",
        13,
        "Instalasi Rekam Medis",
        "unit",
        0,
        "",
    ),
    ("timkordik", 30, "Tim Koordinasi Pendidikan", "unit", 0, ""),
    (
        "neonatal intensive care unit",
        18,
        "Neonatal Intensive Care Unit",
        "unit",
        0,
        "",
    ),
    (
        "intensive care unit",
        14,
        "Intensive Care Unit",
        "unit",
        0,
        "",
    ),
    ("nifas", 19, "Nifas Obstetrics & Gynecology", "unit", 0, ""),
    (
        "perinatologi",
        20,
        "Perinatology & Neonatology",
        "unit",
        0,
        "",
    ),
    (
        "promosi kesehatan rumah sakit",
        21,
        "Promosi Kesehatan Rumah Sakit",
        "unit",
        0,
        "",
    ),
    ("rawat inap anak", 22, "Rawat Inap Anak", "unit", 0, ""),
    ("rawat inap bedah", 23, "Rawat Inap Bedah", "unit", 0, ""),
    ("isolasi", 24, "Rawat Inap Isolasi", "unit", 0, ""),
    (
        "rawat inap penyakit dalam",
        25,
        "Rawat Inap Penyakit Dalam",
        "unit",
        0,
        "",
    ),
    ("rawat inap saraf", 26, "Rawat Inap Saraf", "unit", 0, ""),
    ("rawat inap vip", 27, "Rawat Inap VIP", "unit", 0, ""),
    ("tim investigasi", 29, "Tim Investigasi", "unit", 0, ""),
    (
        "tim pelayanan hiv",
        31,
        "Tim Pelayanan Human Immunodeficiency Virus",
        "unit",
        0,
        "",
    ),
    (
        "pelayanan keluarga berencana rumah sakit",
        32,
        "Tim Pelayanan Keluarga Berencana Rumah Sakit",
        "unit",
        0,
        "kb-2026",
    ),
    (
        "pelayanan obstetri neonatal emergensi",
        33,
        "Tim Pelayanan Obstetri Neonatal Emergensi Komprehensif",
        "unit",
        0,
        "",
    ),
    (
        "tim pelayanan onkologi",
        34,
        "Tim Pelayanan Onkologi",
        "unit",
        0,
        "",
    ),
    ("verlos kamer", 37, "Verlos Kamer", "unit", 0, ""),
];

fn normalize(s: &str) -> String {
    let s: String = s.nfkc().flat_map(char::to_lowercase).collect();
    s.strip_suffix(".xlsx")
        .unwrap_or(&s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn classify(filename: &str) -> Option<Hint> {
    if !filename.to_ascii_lowercase().ends_with(".xlsx") {
        return None;
    }
    let name = normalize(filename);
    if name.starts_with("indikator mutu tahunan") {
        return Some(Hint {
            room_id: None,
            kind: "annual_master",
            unit: "Master Tahunan",
            header_row: None,
            duplicate_family: None,
        });
    }
    let mut matching: Vec<_> = RULES.iter().filter(|r| name.contains(r.0)).collect();
    matching.sort_by_key(|r| std::cmp::Reverse(r.0.len()));
    let r = matching.first()?;
    if matching
        .get(1)
        .is_some_and(|second| second.0.len() == r.0.len())
    {
        return None;
    }
    Some(Hint {
        room_id: Some(r.1),
        kind: r.3,
        unit: r.2,
        header_row: (r.4 != 0).then_some(r.4),
        duplicate_family: (!r.5.is_empty()).then_some(r.5),
    })
}

/// Filename conflicts in the legacy generic logbook workflow, not an import permission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogbookRoutingBlocker {
    YearMismatch(u32),
    AnnualMaster,
    OtherRoom { id: u32, label: &'static str },
}

fn declared_year(filename: &str) -> Option<u32> {
    let bytes = filename.as_bytes();
    bytes.windows(4).enumerate().find_map(|(offset, window)| {
        let has_boundaries = (offset == 0 || !bytes[offset - 1].is_ascii_digit())
            && !bytes.get(offset + 4).is_some_and(u8::is_ascii_digit);
        if has_boundaries
            && window.starts_with(b"20")
            && window[2].is_ascii_digit()
            && window[3].is_ascii_digit()
        {
            Some(2000 + 10 * u32::from(window[2] - b'0') + u32::from(window[3] - b'0'))
        } else {
            None
        }
    })
}

pub fn logbook_routing_blockers(
    filename: &str,
    selected_room: u32,
    selected_year: u32,
) -> Vec<LogbookRoutingBlocker> {
    let mut blockers = Vec::new();
    if let Some(year) = declared_year(filename).filter(|year| *year != selected_year) {
        blockers.push(LogbookRoutingBlocker::YearMismatch(year));
    }
    if let Some(hint) = classify(filename) {
        if hint.kind == "annual_master" {
            blockers.push(LogbookRoutingBlocker::AnnualMaster);
        } else if let Some(id) = hint.room_id.filter(|id| *id != selected_room) {
            blockers.push(LogbookRoutingBlocker::OtherRoom {
                id,
                label: hint.unit,
            });
        }
    }
    blockers
}

pub fn standard(hint: Option<&Hint>, room: u32, sheets: &[String]) -> bool {
    let Some(hint) = hint.filter(|h| h.room_id == Some(room)) else {
        return false;
    };
    let sheets: std::collections::BTreeSet<_> = sheets.iter().map(|s| normalize(s)).collect();
    if hint.kind == "pharmacy_multisheet" {
        sheets.contains("copy resep rajal") && sheets.contains("copy resep ranap")
    } else {
        sheets.contains("logbook") && sheets.contains("profil")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logbook_filename_conflicts_preserve_legacy_order_and_ascii_boundaries() {
        use LogbookRoutingBlocker::*;
        assert_eq!(
            logbook_routing_blockers("Instalasi Gawat Darurat 2025.xlsx", 9, 2026),
            [
                YearMismatch(2025),
                OtherRoom {
                    id: 6,
                    label: "Instalasi Gawat Darurat",
                }
            ]
        );
        assert_eq!(
            logbook_routing_blockers("Indikator Mutu Tahunan 2025.xlsx", 6, 2026),
            [YearMismatch(2025), AnnualMaster]
        );
        assert_eq!(
            logbook_routing_blockers("Contoh 12025 2027–2026.xlsx", 6, 2026),
            [YearMismatch(2027)]
        );
        assert!(logbook_routing_blockers("Contoh 12025 20260.xlsx", 6, 2026).is_empty());
        let matching = "Instalasi Gawat Darurat 2026.xlsx";
        assert!(logbook_routing_blockers(matching, 6, 2026).is_empty());
        assert!(logbook_routing_blockers("Tidak dikenal.xlsx", 6, 2026).is_empty());
    }

    #[test]
    fn neonatal_is_not_icu() {
        assert_eq!(
            classify("Neonatal Intensive Care Unit 2026.xlsx")
                .unwrap()
                .room_id,
            Some(18)
        );
        assert!(classify("Intensive Care Unit.csv").is_none());
        assert!(!standard(
            classify("Instalasi Farmasi.xlsx").as_ref(),
            5,
            &["Logbook".into(), "Profil".into()]
        ));
    }
}
