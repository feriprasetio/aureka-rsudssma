//! Bounded, numeric-only worksheets. Only validated numeric rows are saved, never formulas or raw files.
use crate::clinical_pathway_advisory::{Measure, calculate};
use crate::spm_advisory::{annual_text, month_text, monthly};
use aureka_engine::{
    incident_grading as ikp, oppe_score, patient_analytics, realcost, risk_workflow, tabular,
};
use serde_json::json;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Coverage,
    Risk,
    Fmea,
    Incident,
    Spm,
    Pathway,
    Oppe,
    Cost,
}

impl Tool {
    pub(crate) fn spec(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Coverage => (
                "Cakupan pelayanan",
                "teramati;memenuhi_syarat",
                "Jumlah teramati tidak boleh melebihi jumlah yang memenuhi syarat.",
            ),
            Self::Risk => (
                "Skor risiko inheren",
                "kemungkinan;dampak",
                "Masukkan kedua faktor dengan skala 1–5. Status risiko tidak berubah.",
            ),
            Self::Fmea => (
                "Prioritas FMEA",
                "keparahan;kejadian;deteksi",
                "Masukkan ketiga faktor dengan skala 1–5.",
            ),
            Self::Incident => (
                "Grading insiden",
                "sentinel;kemungkinan;dampak",
                "Sentinel 1 untuk ya dan 0 untuk tidak. Kemungkinan 1–5 dari sangat jarang hingga sangat sering. Dampak 1–5 dari tidak signifikan hingga katastropik. Hasil perlu telaah tim keselamatan.",
            ),
            Self::Spm => (
                "Proporsi SPM",
                "bulan;pembilang;penyebut",
                "Satu baris per bulan (1–12). Bulan tanpa pengukuran dapat dilewati. Ringkasan menggunakan penyebut gabungan.",
            ),
            Self::Pathway => (
                "Kepatuhan layanan PPA",
                "patuh;tidak_patuh;tertunda;eksklusi_tervalidasi",
                "Masukkan empat jumlah 0–1.000 per kelompok layanan PPA. Hanya gunakan eksklusi tervalidasi.",
            ),
            Self::Oppe => (
                "Domain manual OPPE",
                "triwulan;baik;perlu_telaah;data_kurang;tertunda",
                "Jumlah butir yang berlaku per triwulan (1–4), maksimal 1.000 per kolom. Keluarkan rapat tahunan sebelum triwulan keempat. Hasil ini hanya untuk domain manual.",
            ),
            Self::Cost => (
                "Rekonsiliasi Real Cost",
                "tarif_rs;tarif_inacbg;total_tarif;poli_eks;total_billing;biaya_1;biaya_2;biaya_3;biaya_4;biaya_5;biaya_6;biaya_7;biaya_8;biaya_9;biaya_10;biaya_11;biaya_12;biaya_13;biaya_14;biaya_15;biaya_16;biaya_17;biaya_18;billing_1;billing_2;billing_3;billing_4;billing_5;billing_6;billing_7;billing_8;billing_9;billing_10;billing_11;billing_12;billing_13;billing_14;billing_15;billing_16;billing_17;billing_18",
                "Gunakan rupiah bulat untuk seluruh 18 pasang komponen biaya dan billing sesuai urutan sumber. Hanya untuk baris dengan rincian billing lengkap.",
            ),
        }
    }
}

#[derive(Debug)]
struct Sheet {
    cells: serde_json::Value,
    data: String,
    results: String,
    lines: Vec<String>,
    summary: String,
}
fn run(tool: Tool, input: &str) -> Result<Sheet, String> {
    if input.len() > 65536 {
        return Err("Ukuran maksimal 64 KiB.".into());
    }
    let header = tool.spec().1;
    let mut rows = input.trim_start_matches('\u{feff}').lines();
    if rows.next() != Some(header) {
        return Err("Nama atau urutan kolom tidak sesuai templat.".into());
    }
    let width = header.split(';').count();
    let mut data = Vec::new();
    let mut results = Vec::new();
    let mut lines = Vec::new();
    let mut months = Vec::new();
    let mut seen = [false; 12];
    for (i, row) in rows.enumerate() {
        if row.trim().is_empty() {
            continue;
        }
        if lines.len() >= 250 {
            return Err("Maksimal 250 baris data.".into());
        }
        let err = |why: &str| format!("Baris {} — {why}", i + 2);
        let nums = row
            .split(';')
            .map(|raw| {
                let v = raw.trim();
                v.parse::<u64>()
                    .ok()
                    .filter(|n| *n <= 1_000_000_000_000 && v.bytes().all(|b| b.is_ascii_digit()))
                    .ok_or_else(|| {
                        err("Gunakan bilangan bulat 0–1.000.000.000.000 tanpa pemisah ribuan.")
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if nums.len() != width {
            return Err(err("Jumlah kolom tidak sesuai templat."));
        }
        let factor = |n: u64| {
            if (1..=5).contains(&n) {
                Ok(n as i32)
            } else {
                Err(err("Skala harus 1–5."))
            }
        };
        let text = match tool {
            Tool::Coverage => {
                if nums[0] > nums[1] {
                    return Err(err("Jumlah teramati terlalu besar."));
                }
                patient_analytics::coverage(nums[0] as f64, nums[1] as f64)
                    .map_or_else(|| "Belum dapat dihitung".into(), |n| format!("{n:.2}%"))
            }
            Tool::Risk => {
                let r = risk_workflow::recalculate_risk_register(
                    factor(nums[0])?,
                    factor(nums[1])?,
                    None,
                    None,
                    "Open",
                )
                .map_err(|_| err("Risiko tidak valid."))?;
                format!("{} · {}", r.risk_score, r.risk_level)
            }
            Tool::Fmea => {
                let r = risk_workflow::recalculate_fmea(
                    factor(nums[0])?,
                    factor(nums[1])?,
                    factor(nums[2])?,
                )
                .map_err(|_| err("FMEA tidak valid."))?;
                format!("RPN {} · Prioritas {}", r.rpn, r.priority)
            }
            Tool::Incident => {
                if nums[0] > 1 {
                    return Err(err("Sentinel harus 0 atau 1."));
                }
                let input = ikp::IncidentInput {
                    incident_type: if nums[0] == 1 { "Sentinel" } else { "" }.into(),
                    likelihood: [
                        "Sangat jarang",
                        "Jarang",
                        "Mungkin",
                        "Sering",
                        "Sangat sering",
                    ][factor(nums[1])? as usize - 1]
                        .into(),
                    impact: [
                        "Tidak signifikan",
                        "Minor",
                        "Moderat",
                        "Mayor",
                        "Katastropik",
                    ][factor(nums[2])? as usize - 1]
                        .into(),
                };
                let r = ikp::grade(&input).ok_or_else(|| err("Grading tidak tersedia."))?;
                format!("{} · {} · {} · {}", r.label, r.level, r.action, r.deadline)
            }
            Tool::Spm => {
                if !(1..=12).contains(&nums[0])
                    || std::mem::replace(&mut seen[nums[0] as usize - 1], true)
                {
                    return Err(err("Bulan harus unik dari 1 hingga 12."));
                }
                if nums[1] > nums[2] {
                    return Err(err("Pembilang melebihi penyebut."));
                }
                let value = monthly(nums[0] as u8, &nums[1].to_string(), &nums[2].to_string());
                let text = month_text(&value);
                months.push(value);
                format!("Bulan {} · {text}", nums[0])
            }
            Tool::Pathway => {
                if nums.iter().any(|n| *n > 1000) {
                    return Err(err("Maksimal 1.000 per kolom."));
                }
                let rate = calculate(Measure::Ppa, std::array::from_fn(|i| nums[i] as usize));
                rate.percentage.map_or_else(
                    || "Belum dapat dihitung".into(),
                    |n| format!("{}/{} · {n:.2}%", rate.numerator, rate.denominator),
                )
            }
            Tool::Oppe => {
                if !(1..=4).contains(&nums[0]) || nums[1..].iter().any(|n| *n > 1000) {
                    return Err(err("Periksa triwulan dan jumlah butir."));
                }
                let r = oppe_score::manual_counts(
                    nums[1] as u32,
                    nums[2] as u32,
                    nums[3] as u32,
                    nums[4] as u32,
                )
                .ok_or_else(|| err("Jumlah butir terlalu besar."))?;
                format!(
                    "TW {} · {} · {}",
                    nums[0],
                    r.label,
                    r.score.map_or_else(|| "—".into(), |v| format!("{v:.2}%"))
                )
            }
            Tool::Cost => {
                let r = realcost::reconcile_episodes(&[realcost::EpisodeFacts {
                    tarif_rs: nums[0] as f64,
                    tariff_inacbg: nums[1] as f64,
                    total_tarif: nums[2] as f64,
                    tarif_poli_eks: nums[3] as f64,
                    billing_group_total_tarif_rs: Some(nums[4] as f64),
                    has_billing_group: true,
                    costs: std::array::from_fn(|j| nums[5 + j] as f64),
                    billing: std::array::from_fn(|j| Some(nums[23 + j] as f64)),
                }]);
                let failed = [
                    ("total komponen", r.component_total_mismatch_count),
                    ("komponen billing", r.c2_billing_group_mismatch_count),
                    ("total billing", r.c2_total_tarif_mismatch_count),
                    ("paket", r.total_tarif_vs_package_mismatch_count),
                ]
                .into_iter()
                .filter_map(|(label, n)| (n > 0).then_some(label))
                .collect::<Vec<_>>();
                if failed.is_empty() {
                    "Sesuai toleransi".into()
                } else {
                    format!("Periksa {}", failed.join(", "))
                }
            }
        };
        let values = nums.iter().map(|n| json!(n)).collect::<Vec<_>>();
        let mut result = values.clone();
        result.push(json!(text));
        results.push(result);
        data.push(values);
        lines.push(text);
    }
    if lines.is_empty() {
        return Err("Tambahkan setidaknya satu baris data.".into());
    }
    let mut headers = header.split(';').map(|s| json!(s)).collect::<Vec<_>>();
    let csv = tabular::csv_table(&headers, &data);
    let cells = serde_json::Value::Array(data.into_iter().map(serde_json::Value::Array).collect());
    headers.push(json!("hasil_lokal"));
    let results = tabular::csv_table(&headers, &results);
    let summary = if tool == Tool::Spm {
        annual_text(&months)
    } else {
        format!("{} baris dihitung", lines.len())
    };
    Ok(Sheet {
        cells,
        data: csv,
        results,
        lines,
        summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_tools_round_trip() {
        for (tool, row, expected) in [
            (Tool::Coverage, "0;9", "0.00%"),
            (Tool::Incident, "1;1;1", "Merah"),
            (Tool::Risk, "1;1", "1"),
            (Tool::Fmea, "4;1;1", "Prioritas Tinggi"),
            (Tool::Spm, "1;1;1\n2;0;9", "100.00%"),
            (Tool::Pathway, "4;1;3;2", "80.00%"),
            (Tool::Oppe, "2;3;1;0;0", "75.00%"),
            (Tool::Cost, &["0"; 41].join(";"), "Sesuai toleransi"),
        ] {
            let sheet = run(tool, &format!("{}\n{row}", tool.spec().1)).unwrap();
            assert!(sheet.lines[0].contains(expected), "{tool:?}");
            assert!(sheet.cells.is_array());
            assert_eq!(run(tool, &sheet.data).unwrap().results, sheet.results);
            if tool == Tool::Spm {
                assert!(sheet.summary.contains("10.00%"))
            }
        }
    }
    #[test]
    fn invalid_batches_are_atomic() {
        for (t, row) in [
            (Tool::Spm, "1;0;1\n1;1;2"),
            (Tool::Risk, "4294967297;1"),
            (Tool::Coverage, "1;1\n=2;2"),
            (Tool::Fmea, "1;2;6"),
            (Tool::Pathway, "0;0;0;1001"),
            (Tool::Cost, "1;2"),
        ] {
            assert!(run(t, &format!("{}\n{row}", t.spec().1)).is_err());
        }
        assert!(
            run(Tool::Coverage, "teramati;memenuhi_syarat\n0;0")
                .unwrap()
                .lines[0]
                .contains("Belum")
        );
        assert!(
            run(
                Tool::Coverage,
                &format!("teramati;memenuhi_syarat\n{}", "1;1\n".repeat(251))
            )
            .is_err()
        );
    }
}
