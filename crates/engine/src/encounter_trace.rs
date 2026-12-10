//! Aggregate consistency checks, never record matching or diagnosis.
use serde_json::Value;

fn count(v: &Value) -> Option<u64> {
    let n = v.as_f64()?;
    (n.fract() == 0.0 && (0.0..=9_007_199_254_740_991.0).contains(&n)).then_some(n as u64)
}
fn n(v: &Value, k: &str) -> u128 {
    u128::from(count(&v[k]).unwrap_or(0))
}
fn counts(v: &Value, keys: &[&str]) -> bool {
    keys.iter().all(|k| count(&v[*k]).is_some())
}
fn date(v: &Value) -> bool {
    let Some(s) = v.as_str().filter(|s| {
        s.len() == 10
            && s.bytes().enumerate().all(|(i, b)| {
                if i == 4 || i == 7 {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
    }) else {
        return false;
    };
    let y = s[..4].parse::<u32>().unwrap_or(0);
    let m = s[5..7].parse::<u32>().unwrap_or(0);
    let d = s[8..].parse::<u32>().unwrap_or(0);
    let max = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400)) {
                29
            } else {
                28
            }
        }
        _ => 0,
    };
    d > 0 && d <= max
}
pub fn approved_encounters(v: &Value, year: i32, room: Option<u64>) -> bool {
    if !v.is_object()
        || v["year"].as_i64() != Some(i64::from(year))
        || !v.get("room_id").is_some_and(|r| match room {
            Some(id) => count(r) == Some(id),
            None => r.is_null(),
        })
        || v["basis"] != "approved_encounter_discharge_year_v1"
        || !date(&v["as_of"])
        || !counts(
            v,
            &[
                "encounters",
                "source_records",
                "same_day",
                "one_to_three",
                "four_to_seven",
                "eight_plus",
                "mature_30d",
                "overlap_or_same_day",
                "eligible_observed_30d",
                "repeat_observed_30d",
            ],
        )
    {
        return false;
    }
    let encounters = n(v, "encounters");
    let sources = n(v, "source_records");
    let mature = n(v, "mature_30d");
    let overlap = n(v, "overlap_or_same_day");
    let eligible = n(v, "eligible_observed_30d");
    if encounters > sources
        || ["same_day", "one_to_three", "four_to_seven", "eight_plus"]
            .iter()
            .map(|k| n(v, k))
            .sum::<u128>()
            != encounters
        || mature > encounters
        || overlap > encounters
        || eligible > mature
        || eligible + overlap > encounters
        || eligible < mature.saturating_sub(overlap)
        || n(v, "repeat_observed_30d") > eligible
    {
        return false;
    }
    if encounters == 0 {
        sources == 0
            && ["los_mean_days", "los_median_days"]
                .iter()
                .all(|k| v.get(*k).is_some_and(Value::is_null))
    } else {
        ["los_mean_days", "los_median_days"]
            .iter()
            .all(|k| v[*k].as_f64().is_some_and(|n| n.is_finite() && n >= 0.0))
    }
}
pub fn incident_trace(v: &Value, id: &str) -> bool {
    if !v.is_object()
        || v["incident_id"].as_str() != Some(id)
        || v["basis"] != "explicit_incident_improvement_trace_v1"
        || !matches!(
            v["status"].as_str(),
            Some("draft" | "submitted" | "under_review" | "investigation" | "closed")
        )
        || !counts(
            v,
            &[
                "investigations",
                "investigations_closed",
                "reactive_fmea",
                "risks",
                "mitigation_plans",
                "actions",
                "actions_evaluated",
                "actions_verified_effective",
            ],
        )
    {
        return false;
    }
    if n(v, "investigations_closed") > n(v, "investigations")
        || n(v, "risks") > n(v, "reactive_fmea")
        || n(v, "actions_evaluated") > n(v, "actions")
        || n(v, "actions_verified_effective") > n(v, "actions_evaluated")
        || (n(v, "risks") == 0 && n(v, "mitigation_plans") != 0)
    {
        return false;
    }
    v.get("similar_reports").is_some_and(|a| {
        a.is_null()
            || (a.is_object()
                && v["status"] != "draft"
                && count(&a["window_days"]) == Some(90)
                && counts(a, &["observed_days", "similar_reports"])
                && n(a, "observed_days") <= 90
                && a["window_complete"].as_bool() == Some(n(a, "observed_days") == 90)
                && (n(a, "observed_days") != 0 || n(a, "similar_reports") == 0))
    })
}

/// Candidate port of aureka_quality.history_iso_day(text).
/// Accept only an ISO date followed by end of input, 'T', or an ASCII space.
/// This extracts a calendar date; it does not parse a timestamp or infer a time zone.
pub fn history_iso_day(value: &str) -> Option<&str> {
    let bytes = value.as_bytes();
    if bytes.len() < 10
        || (bytes.len() > 10 && !matches!(bytes[10], b'T' | b' '))
        || !bytes[..10].iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
    {
        return None;
    }
    let prefix = value.get(..10)?;
    if prefix.starts_with("0000") || !date(&Value::String(prefix.to_owned())) {
        return None;
    }
    Some(prefix)
}

/// Candidate port of aureka_quality.history_staff_key(text).
/// Unicode classification/case folding still needs source PostgreSQL locale parity.
/// The key alone is not evidence of staff identity or authority.
pub fn history_staff_key(value: &str) -> Option<String> {
    let key: String = value
        .trim_matches(' ')
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .collect();
    (!key.is_empty()).then_some(key)
}
