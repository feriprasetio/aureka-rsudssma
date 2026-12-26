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
    let mut applicable = 0;
    let mut assessed = 0;
    let mut scored = 0;
    let mut good = 0;
    let mut insufficient = false;
    for item in items {
        if item.id == "meetings_annual" && quarter < 4 {
            continue;
        }
        applicable += 1;
        if item.status == "pending" {
            continue;
        }
        assessed += 1;
        match item.status.as_str() {
            "good" => {
                good += 1;
                scored += 1;
            }
            "needs_review" => scored += 1,
            "insufficient_data" => insufficient = true,
            _ => {}
        }
    }
    manual_result(good, scored, assessed, applicable, insufficient)
}

/// The worksheet already excludes inapplicable annual meetings. Avoid expanding
/// counts into up to a million temporary ManualItem values per worksheet.
pub fn manual_counts(good: u32, review: u32, insufficient: u32, pending: u32) -> Option<Domain> {
    let scored = good.checked_add(review)?;
    let assessed = scored.checked_add(insufficient)?;
    let applicable = assessed.checked_add(pending)?;
    Some(manual_result(
        good as usize,
        scored as usize,
        assessed as usize,
        applicable as usize,
        insufficient > 0,
    ))
}

fn manual_result(
    good: usize,
    scored: usize,
    assessed: usize,
    applicable: usize,
    insufficient: bool,
) -> Domain {
    let score = percentage(good, scored);
    let complete = applicable > 0 && assessed == applicable && !insufficient;
    Domain {
        score,
        assessed,
        applicable,
        complete,
        label: if score.is_none() {
            "Belum dinilai"
        } else if complete {
            "Dinilai lengkap"
        } else {
            "Penilaian parsial"
        },
        reason: if applicable == 0 {
            "Tidak ada indikator yang berlaku untuk periode ini.".into()
        } else if complete {
            "Semua butir yang berlaku telah dinilai.".into()
        } else {
            format!(
                "{} dari {} butir yang berlaku telah dinilai.",
                assessed, applicable
            )
        },
    }
}
pub fn clinical(items: &[ClinicalItem]) -> Domain {
    let mut applicable = 0;
    let mut scored = 0;
    let mut good = 0;
    for item in items {
        if matches!(item.status.as_str(), "not_applicable" | "manual_review") {
            continue;
        }
        applicable += 1;
        if let Some(met) = item.target_met {
            scored += 1;
            good += usize::from(met);
        }
    }
    let score = percentage(good, scored);
    let complete = applicable > 0 && scored == applicable;
    Domain {
        score,
        assessed: scored,
        applicable,
        complete,
        label: if score.is_none() {
            "Belum dapat dihitung"
        } else if complete {
            "Dinilai lengkap"
        } else {
            "Data parsial"
        },
        reason: if applicable == 0 {
            "Belum ada indikator klinis individual yang aktif dan dapat dihitung.".into()
        } else if complete {
            "Seluruh indikator klinis yang terpetakan memiliki data memadai.".into()
        } else {
            format!(
                "{} dari {} indikator klinis memiliki data yang memadai.",
                scored, applicable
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

#[cfg(test)]
mod count_tests {
    use super::*;
    #[test]
    fn aggregate_matches_individual_items() {
        for mask in 0..16 {
            let [g, r, i, p] = std::array::from_fn(|n| (mask >> n) & 1u32);
            let items = ["good", "needs_review", "insufficient_data", "pending"]
                .into_iter()
                .zip([g, r, i, p])
                .filter(|(_, count)| *count > 0)
                .map(|(status, _)| ManualItem {
                    id: "regular".into(),
                    status: status.into(),
                })
                .collect::<Vec<_>>();
            let from_items = manual(&items, 4);
            let aggregate = manual_counts(g, r, i, p).unwrap();
            assert_eq!(
                serde_json::to_value(from_items).unwrap(),
                serde_json::to_value(aggregate).unwrap()
            );
        }
        assert!(manual_counts(u32::MAX, 1, 0, 0).is_none());
    }
}
