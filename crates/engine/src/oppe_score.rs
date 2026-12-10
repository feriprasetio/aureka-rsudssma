//! Source-compatible final OPPE domain scoring only, not attribution or privileges.
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct ManualItem {
    pub id: String,
    pub status: String,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClinicalItem {
    pub profile_id: String,
    pub code: String,
    pub title: String,
    pub reason: String,
    pub status: String,
    pub target_met: Option<bool>,
    pub criticality: String,
}
#[derive(Debug, Serialize)]
pub struct Domain {
    pub score: Option<f64>,
    pub assessed: usize,
    pub applicable: usize,
    pub complete: bool,
    pub label: &'static str,
    pub reason: String,
}
fn percentage(good: usize, total: usize) -> Option<f64> {
    (total > 0).then(|| good as f64 / total as f64 * 100.0)
}
pub fn manual(items: &[ManualItem], quarter: i32) -> Domain {
    let applicable: Vec<_> = items
        .iter()
        .filter(|i| !(i.id == "meetings_annual" && quarter < 4))
        .collect();
    let assessed: Vec<_> = applicable
        .iter()
        .filter(|i| i.status != "pending")
        .collect();
    let scored: Vec<_> = assessed
        .iter()
        .filter(|i| matches!(i.status.as_str(), "good" | "needs_review"))
        .collect();
    let score = percentage(
        scored.iter().filter(|i| i.status == "good").count(),
        scored.len(),
    );
    let complete = !applicable.is_empty()
        && assessed.len() == applicable.len()
        && !assessed.iter().any(|i| i.status == "insufficient_data");
    Domain {
        score,
        assessed: assessed.len(),
        applicable: applicable.len(),
        complete,
        label: if score.is_none() {
            "Belum dinilai"
        } else if complete {
            "Dinilai lengkap"
        } else {
            "Penilaian parsial"
        },
        reason: if applicable.is_empty() {
            "Tidak ada indikator yang berlaku untuk periode ini.".into()
        } else if complete {
            "Semua butir yang berlaku telah dinilai.".into()
        } else {
            format!(
                "{} dari {} butir yang berlaku telah dinilai.",
                assessed.len(),
                applicable.len()
            )
        },
    }
}
pub fn clinical(items: &[ClinicalItem]) -> Domain {
    let applicable: Vec<_> = items
        .iter()
        .filter(|i| !matches!(i.status.as_str(), "not_applicable" | "manual_review"))
        .collect();
    let scored: Vec<_> = applicable
        .iter()
        .filter(|i| i.target_met.is_some())
        .collect();
    let score = percentage(
        scored.iter().filter(|i| i.target_met == Some(true)).count(),
        scored.len(),
    );
    let complete = !applicable.is_empty() && scored.len() == applicable.len();
    Domain {
        score,
        assessed: scored.len(),
        applicable: applicable.len(),
        complete,
        label: if score.is_none() {
            "Belum dapat dihitung"
        } else if complete {
            "Dinilai lengkap"
        } else {
            "Data parsial"
        },
        reason: if applicable.is_empty() {
            "Belum ada indikator klinis individual yang aktif dan dapat dihitung.".into()
        } else if complete {
            "Seluruh indikator klinis yang terpetakan memiliki data memadai.".into()
        } else {
            format!(
                "{} dari {} indikator klinis memiliki data yang memadai.",
                scored.len(),
                applicable.len()
            )
        },
    }
}
pub fn category(score: Option<f64>) -> &'static str {
    match score.filter(|n| n.is_finite()) {
        None => "Belum dapat dinilai",
        Some(n) if n >= 90.0 => "Sangat Baik",
        Some(n) if n >= 70.0 => "Baik",
        Some(n) if n >= 60.0 => "Cukup",
        _ => "Kurang",
    }
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CriticalIssue<'a> {
    pub profile_id: &'a str,
    pub code: &'a str,
    pub title: &'a str,
    pub reason: &'a str,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Score<'a> {
    pub method: &'static str,
    pub behavior: Domain,
    pub professionalism: Domain,
    pub clinical: Domain,
    pub overall: Option<f64>,
    pub category: &'static str,
    pub complete: bool,
    pub needs_review: bool,
    pub critical_issues: Vec<CriticalIssue<'a>>,
    pub decision: &'static str,
}
pub fn build<'a>(
    behavior: &[ManualItem],
    professionalism: &[ManualItem],
    items: &'a [ClinicalItem],
    quarter: i32,
) -> Score<'a> {
    let behavior = manual(behavior, quarter);
    let professionalism = manual(professionalism, quarter);
    let clinical = clinical(items);
    let domains = [&behavior, &professionalism, &clinical];
    let complete = domains.iter().all(|d| d.complete && d.score.is_some());
    let overall =
        complete.then(|| domains.iter().map(|d| d.score.unwrap_or(0.0)).sum::<f64>() / 3.0);
    let critical_issues = items
        .iter()
        .filter(|i| i.criticality == "critical" && i.target_met == Some(false))
        .map(|i| CriticalIssue {
            profile_id: &i.profile_id,
            code: &i.code,
            title: &i.title,
            reason: &i.reason,
        })
        .collect::<Vec<_>>();
    let needs_review = !critical_issues.is_empty()
        || items
            .iter()
            .any(|i| i.criticality == "high" && i.target_met == Some(false));
    Score {
        method: "Rerata sederhana tiga ranah; butir dalam tiap ranah berbobot sama. Nilai ini adalah ringkasan OPPE internal dan bukan keputusan otomatis tentang kewenangan klinis.",
        behavior,
        professionalism,
        clinical,
        overall,
        category: category(overall),
        complete,
        needs_review,
        critical_issues,
        decision: if overall.is_none() {
            "insufficient_data"
        } else if needs_review {
            "requires_review"
        } else {
            "ready_for_review"
        },
    }
}
