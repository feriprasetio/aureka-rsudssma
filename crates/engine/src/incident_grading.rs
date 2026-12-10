//! Advisory grading from the pinned source matrix, not a substitute for team review.
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Deserialize)]
pub struct IncidentInput {
    #[serde(default, rename = "A7")]
    pub incident_type: String,
    #[serde(default, rename = "D4")]
    pub likelihood: String,
    #[serde(default, rename = "D7")]
    pub impact: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Color {
    Biru,
    Hijau,
    Kuning,
    Merah,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Grade {
    pub color: Color,
    pub label: &'static str,
    pub level: &'static str,
    pub action: &'static str,
    pub deadline: &'static str,
    pub likelihood: usize,
    pub impact: usize,
    pub sentinel: bool,
}

const SIMPLE: &str = "Investigasi sederhana oleh atasan langsung";
const RCA: &str = "Investigasi komprehensif / analisis akar masalah (RCA) oleh Tim KP";

fn score(value: &str, keys: &[&str]) -> usize {
    let normalized = value.trim().to_lowercase();
    keys.iter()
        .enumerate()
        .filter(|(_, key)| normalized.starts_with(**key))
        .max_by_key(|(_, key)| key.len())
        .map_or(0, |(i, _)| i + 1)
}

pub fn grade(input: &IncidentInput) -> Option<Grade> {
    use Color::*;
    let likelihood = score(
        &input.likelihood,
        &[
            "sangat jarang",
            "jarang",
            "mungkin",
            "sering",
            "sangat sering",
        ],
    );
    let impact = score(
        &input.impact,
        &[
            "tidak signifikan",
            "minor",
            "moderat",
            "mayor",
            "katastropik",
        ],
    );
    let sentinel = input.incident_type.to_lowercase().contains("sentinel");
    let matrix = [
        [Biru, Biru, Hijau, Kuning, Merah],
        [Biru, Biru, Hijau, Kuning, Merah],
        [Biru, Hijau, Kuning, Merah, Merah],
        [Hijau, Hijau, Kuning, Merah, Merah],
        [Hijau, Hijau, Kuning, Merah, Merah],
    ];
    let color = if sentinel {
        Merah
    } else if likelihood == 0 || impact == 0 {
        return None;
    } else {
        matrix[likelihood - 1][impact - 1]
    };
    let (label, level, action, deadline) = match color {
        Biru => ("Biru", "Rendah", SIMPLE, "paling lambat 1 minggu"),
        Hijau => ("Hijau", "Sedang", SIMPLE, "paling lambat 2 minggu"),
        Kuning => ("Kuning", "Tinggi", RCA, "paling lambat 45 hari"),
        Merah => ("Merah", "Ekstrem", RCA, "paling lambat 45 hari"),
    };
    Some(Grade {
        color,
        label,
        level,
        action,
        deadline,
        likelihood,
        impact,
        sentinel,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentinel_overrides_missing_scores() {
        let input = IncidentInput {
            incident_type: "SENTINEL".to_owned(),
            ..IncidentInput::default()
        };
        assert_eq!(grade(&input).unwrap().color, Color::Merah);
        assert!(grade(&IncidentInput::default()).is_none());
    }
}
