//! Read-only governance review of caller-authorized records.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Debug, Deserialize)]
pub struct Action {
    pub recommendation_id: Option<String>,
    pub status: String,
    pub due_date: Option<String>,
    pub improvement_method: String,
    pub cycle_plan: String,
    pub cycle_do: String,
    pub cycle_study_check: String,
    pub cycle_act: String,
}

#[derive(Debug, Serialize)]
pub struct StateCount {
    pub status: &'static str,
    pub count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub total: usize,
    pub status: Vec<StateCount>,
    pub other: usize,
    pub overdue: usize,
    pub without_due: usize,
    pub unlinked: usize,
    pub incomplete_cycle: usize,
}

fn terminal(s: &str) -> bool {
    matches!(s, "terverifikasi" | "dibatalkan" | "selesai")
}

fn date_shape(s: &str) -> bool {
    s.len() == 10
        && s.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

pub fn review(rows: &[Action], today: &str) -> Review {
    let states = [
        "terbuka",
        "berjalan",
        "selesai",
        "terverifikasi",
        "dibatalkan",
    ];
    Review {
        total: rows.len(),
        status: states
            .iter()
            .map(|s| StateCount {
                status: s,
                count: rows.iter().filter(|r| r.status == *s).count(),
            })
            .collect(),
        other: rows
            .iter()
            .filter(|r| !states.contains(&r.status.as_str()))
            .count(),
        overdue: rows
            .iter()
            .filter(|r| {
                !terminal(&r.status)
                    && r.due_date
                        .as_deref()
                        .is_some_and(|d| date_shape(d) && d < today)
            })
            .count(),
        without_due: rows
            .iter()
            .filter(|r| !terminal(&r.status) && r.due_date.as_ref().is_none_or(|s| s.is_empty()))
            .count(),
        unlinked: rows
            .iter()
            .filter(|r| r.recommendation_id.as_ref().is_none_or(|s| s.is_empty()))
            .count(),
        incomplete_cycle: rows
            .iter()
            .filter(|r| {
                !matches!(r.improvement_method.as_str(), "PDSA" | "PDCA")
                    || [
                        &r.cycle_plan,
                        &r.cycle_do,
                        &r.cycle_study_check,
                        &r.cycle_act,
                    ]
                    .iter()
                    .any(|s| s.trim().is_empty())
            })
            .count(),
    }
}

pub fn scoped_actions<'a>(rows: &'a [Value], visible: &[String]) -> Vec<&'a Value> {
    let visible: BTreeSet<_> = visible.iter().map(String::as_str).collect();
    rows.iter()
        .filter(|r| match r.get("recommendation_id") {
            None | Some(Value::Null) => true,
            Some(Value::String(s)) => s.is_empty() || visible.contains(s.as_str()),
            _ => false,
        })
        .collect()
}

/// Resolve only explicit edges whose two endpoints are already visible.
pub fn visible_risk_relations(rows: &[Value], edges: &[Value], id: &str) -> Vec<Value> {
    use std::collections::BTreeMap;
    let by_id: BTreeMap<_, _> = rows
        .iter()
        .filter_map(|r| Some((r["id"].as_str()?, r)))
        .collect();
    if !by_id.contains_key(id) {
        return Vec::new();
    }
    edges
        .iter()
        .filter_map(|edge| {
            let a = edge["source_risk_id"].as_str()?;
            let b = edge["target_risk_id"].as_str()?;
            if a == b {
                return None;
            }
            let (other, direction) = if a == id {
                (b, "outgoing")
            } else if b == id {
                (a, "incoming")
            } else {
                return None;
            };
            Some(json!({"edge":edge,"other":by_id.get(other)?,"direction":direction}))
        })
        .collect()
}
