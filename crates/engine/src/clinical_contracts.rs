//! Validate governed server aggregate shapes. This is not an authorization layer.
use serde_json::Value;
use std::collections::BTreeSet;

const MAX_SAFE: u64 = 9_007_199_254_740_991;

fn count(v: &Value) -> Option<u64> {
    let n = v.as_f64()?;
    (n.fract() == 0.0 && (0.0..=MAX_SAFE as f64).contains(&n)).then_some(n as u64)
}

fn n(v: &Value, key: &str) -> Option<u64> {
    count(v.get(key)?)
}

fn fields(v: &Value, keys: &[&str]) -> bool {
    v.is_object() && keys.iter().all(|key| n(v, key).is_some())
}

fn string_fields(v: &Value, keys: &[&str]) -> bool {
    v.is_object() && keys.iter().all(|key| v[*key].is_string())
}

fn nullable_string(v: &Value, key: &str) -> bool {
    v.get(key).is_some_and(|x| x.is_null() || x.is_string())
}

fn metric(v: &Value, key: &str) -> bool {
    v.get(key)
        .is_some_and(|x| x.is_null() || x.as_f64().is_some_and(f64::is_finite))
}

fn unique(rows: &[Value], key: &str) -> bool {
    let mut seen = BTreeSet::new();
    rows.iter()
        .all(|r| r[key].as_str().is_some_and(|s| seen.insert(s)))
}

fn sum(rows: &[Value], key: &str) -> u128 {
    rows.iter()
        .map(|r| u128::from(n(r, key).unwrap_or(0)))
        .sum()
}

fn matching_scope(v: &Value, year: i32, room: Option<u64>) -> bool {
    v.is_object()
        && v["year"].as_i64() == Some(i64::from(year))
        && v.get("room_id").is_some_and(|r| match room {
            Some(id) => count(r) == Some(id),
            None => r.is_null(),
        })
}

fn group(v: &Value, keys: &[&str]) -> bool {
    n(v, "n").is_some_and(|total| {
        v.is_object() && keys.iter().all(|k| n(v, k).is_some_and(|c| c <= total))
    })
}

pub fn clinical_cost(v: &Value, import_id: &str) -> bool {
    const STATES: [&str; 5] = [
        "identity_or_dates_missing",
        "ambiguous",
        "no_exact_candidate",
        "unique_unvalidated_candidate",
        "unique_validated_candidate",
    ];
    if !v.is_object()
        || v["import_id"].as_str() != Some(import_id)
        || v["method"] != "mrn_normalized_admission_discharge_unique_candidate_v1"
        || n(v, "episodes").is_none()
        || n(v, "minimum_cohort") != Some(5)
        || n(v, "cohort_limit") != Some(100)
    {
        return false;
    }
    let (Some(states), Some(cohorts)) = (v["states"].as_array(), v["cohorts"].as_array()) else {
        return false;
    };
    if !unique(states, "state")
        || !states.iter().all(|s| {
            s["state"].as_str().is_some_and(|k| STATES.contains(&k)) && n(s, "count").is_some()
        })
        || cohorts.len() > 100
        || !cohorts.iter().all(|c| {
            string_fields(c, &["template_code", "inacbg_code", "class_code"])
                && n(c, "n").is_some_and(|n| n >= 5)
                && group(c, &["tarif_n", "ina_n", "los_n"])
                && [
                    "mean_tarif_rs",
                    "mean_tariff_inacbg",
                    "mean_gap",
                    "mean_los",
                ]
                .iter()
                .all(|k| metric(c, k))
        })
    {
        return false;
    }
    let validated = states
        .iter()
        .find(|s| s["state"] == "unique_validated_candidate")
        .and_then(|s| n(s, "count"))
        .unwrap_or(0);
    sum(states, "count") == u128::from(n(v, "episodes").unwrap_or(0))
        && sum(cohorts, "n") <= u128::from(validated)
}

pub fn clinical_event_summary(v: &Value, year: i32, room: Option<u64>) -> bool {
    const KINDS: [&str; 5] = ["visite", "discharge", "laboratory", "radiology", "pharmacy"];
    if !matching_scope(v, year, room)
        || v["basis"] != "reviewed_actual_event_observations_v1"
        || !v["named_allowed"].is_boolean()
    {
        return false;
    }
    let (Some(kinds), Some(doctors)) = (v["kinds"].as_array(), v["doctors"].as_array()) else {
        return false;
    };
    if !unique(kinds, "kind")
        || !unique(doctors, "staff_id")
        || (v["named_allowed"] == false && !doctors.is_empty())
    {
        return false;
    }
    if !kinds.iter().all(|k| {
        let Some(total) = n(k, "n").filter(|n| *n > 0) else {
            return false;
        };
        k["kind"].as_str().is_some_and(|s| KINDS.contains(&s))
            && ["mean_minutes", "median_minutes"].iter().all(|key| {
                if k["kind"] == "visite" || total < 5 {
                    k.get(key).is_some_and(Value::is_null)
                } else {
                    k[*key].as_f64().is_some_and(|n| n.is_finite() && n >= 0.0)
                }
            })
    }) || !doctors.iter().all(|d| {
        string_fields(d, &["staff_id", "name"])
            && n(d, "n").is_some_and(|n| n >= 5)
            && fields(d, &["morning", "after_14", "before_06"])
            && ["morning", "after_14", "before_06"]
                .iter()
                .map(|k| u128::from(n(d, k).unwrap_or(0)))
                .sum::<u128>()
                == u128::from(n(d, "n").unwrap_or(0))
    }) {
        return false;
    }
    let visits = kinds
        .iter()
        .find(|k| k["kind"] == "visite")
        .and_then(|k| n(k, "n"))
        .unwrap_or(0);
    sum(doctors, "n") <= u128::from(visits)
}

pub fn clinical_journey(v: &Value, year: i32, room: Option<u64>) -> bool {
    let stages = [
        "igd",
        "ekg",
        "lab",
        "radiology",
        "intervention",
        "pharmacy",
        "transfer",
        "visite",
        "outcome",
    ];
    if !matching_scope(v, year, room)
        || v["basis"] != "source_coverage_not_patient_sequence_v1"
        || !fields(v, &["local_closed_episodes", "record_count"])
        || !group(
            &v["pathway"],
            &["validated", "source_linked", "episode_linked"],
        )
        || !group(&v["clinical_review"], &["validated", "source_linked"])
        || !group(&v["stemi_candidates"], &["validated", "local_episodes"])
        || !v
            .get("consultation")
            .is_some_and(|c| c.is_null() || group(c, &["linked", "timed"]))
    {
        return false;
    }
    let Some(rows) = v["stages"].as_array().filter(|a| a.len() == stages.len()) else {
        return false;
    };
    let record = n(v, "record_count").unwrap_or(0);
    let closed = n(v, "local_closed_episodes").unwrap_or(0);
    let p = &v["pathway"];
    let s = &v["stemi_candidates"];
    let c = &v["consultation"];
    if closed > record
        || n(p, "episode_linked") > n(p, "source_linked")
        || n(s, "n").unwrap_or(0) > record
        || n(s, "local_episodes").unwrap_or(0) > closed
        || (!c.is_null() && (n(c, "timed") > n(c, "linked") || room.is_some_and(|r| r != 6)))
    {
        return false;
    }
    rows.iter().zip(stages).enumerate().all(|(i, (r, stage))| {
        if r["stage"] != stage
            || n(r, "ord") != Some((i + 1) as u64)
            || !r["label"].is_string()
            || !fields(
                r,
                &[
                    "profiles",
                    "observations",
                    "source_records",
                    "approved_observations",
                    "linked_local_episodes",
                    "non_episode_observations",
                ],
            )
        {
            return false;
        }
        let observations = n(r, "observations").unwrap_or(0);
        let sources = n(r, "source_records").unwrap_or(0);
        sources <= observations
            && sources <= record
            && n(r, "approved_observations").unwrap_or(0) <= observations
            && n(r, "non_episode_observations").unwrap_or(0) <= observations
            && n(r, "linked_local_episodes").unwrap_or(0) <= sources.min(closed)
            && (n(r, "profiles") != Some(0) || observations == 0)
    })
}

pub fn risk_effectiveness(v: &Value, id: &str) -> bool {
    let score = |v: &Value| count(v).is_some_and(|n| (1..=25).contains(&n));
    let factor = |v: &Value| v.is_null() || count(v).is_some_and(|n| (1..=5).contains(&n));
    if !v.is_object()
        || v["risk_id"].as_str() != Some(id)
        || v["basis"] != "linked_evaluation_evidence_v1"
        || !score(&v["baseline"])
        || !v.get("residual").is_some_and(|r| r.is_null() || score(r))
        || !fields(
            v,
            &[
                "fmea_count",
                "action_count",
                "evaluated_count",
                "effective_count",
            ],
        )
    {
        return false;
    }
    let (Some(plans), Some(actions)) = (v["plans"].as_array(), v["actions"].as_array()) else {
        return false;
    };
    if !unique(plans, "id")
        || !unique(actions, "id")
        || actions.len() as u64 != n(v, "action_count").unwrap_or(0).min(100)
        || n(v, "evaluated_count") > n(v, "action_count")
        || n(v, "effective_count") > n(v, "evaluated_count")
    {
        return false;
    }
    plans.iter().all(|p| {
        string_fields(p, &["id", "plan_code", "status"])
            && p.get("target_likelihood").is_some_and(factor)
            && p.get("target_impact").is_some_and(factor)
            && p["target_likelihood"].is_null() == p["target_impact"].is_null()
    }) && actions.iter().all(|a| {
        string_fields(a, &["id", "title", "status", "improvement_method"])
            && ["due_date", "result", "decision", "evaluated_at"]
                .iter()
                .all(|key| nullable_string(a, key))
            && a["sources"].as_array().is_some_and(|s| {
                !s.is_empty()
                    && s.iter().all(|r| {
                        r.is_object()
                            && matches!(r["kind"].as_str(), Some("risk" | "mitigation" | "fmea"))
                            && r["id"].is_string()
                    })
            })
            && if a["evaluated_at"].is_null() {
                a["result"].is_null() && a["decision"].is_null()
            } else {
                matches!(
                    a["result"].as_str(),
                    Some("efektif" | "sebagian" | "tidak_efektif")
                ) && matches!(a["decision"].as_str(), Some("ditutup" | "dilanjutkan"))
            }
    })
}
