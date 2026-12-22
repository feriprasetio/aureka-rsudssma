//! Governed indicator metadata rules from the pinned source. No clinical record reads.
use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use std::sync::OnceLock;

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default().trim()
}

fn string(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        _ => v.to_string(),
    }
}

fn normalized(v: &Value) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[\s-]+").unwrap())
        .replace_all(string(v).trim().to_lowercase().as_str(), "_")
        .into_owned()
}

fn coalesce<'a>(a: &'a Value, b: &'a Value) -> &'a Value {
    if a.is_null() { b } else { a }
}

fn target_text(p: &Value) -> &str {
    let v = text(&p["target_text"]);
    if v.is_empty() {
        text(&p["schema_json"]["target_text"])
    } else {
        v
    }
}

pub fn measurement_kind(p: &Value) -> &'static str {
    let s = &p["schema_json"];
    for v in [
        &s["measurement_type"],
        &s["input_type"],
        &s["measurement_method"],
        &p["measurement_method"],
        &p["input_type"],
    ] {
        match normalized(v).as_str() {
            "ratio"
            | "proportion"
            | "percentage"
            | "rate"
            | "numerator_denominator"
            | "numerator/denominator" => return "ratio",
            "visit" | "visit_window" | "clock_window" | "time_window" | "visit_time" => {
                return "visit";
            }
            "door"
            | "door_to_decision"
            | "duration_between_times"
            | "time_interval"
            | "duration_between_events" => return "door",
            "duration" | "duration_minutes" | "minutes" | "response_time_minutes" => {
                return "minutes";
            }
            "numeric" | "number" | "numeric_target" | "continuous_numeric" => return "numeric",
            "occurrence" | "event_occurrence" | "binary_event" | "event_count" => {
                return "occurrence";
            }
            "compliance" | "option_response" | "manual_review" | "binary" | "boolean" => {
                return "compliance";
            }
            _ => {}
        }
    }
    if matches!(
        p["measurement_grain"].as_str(),
        Some("daily_metric" | "provider_day")
    ) && !text(&p["numerator_definition"]).is_empty()
        && !text(&p["denominator_definition"]).is_empty()
    {
        return "ratio";
    }
    let title = string(&p["title"]).to_lowercase();
    if title.contains("jam visite dokter spesialis") {
        "visit"
    } else if title.contains("door-to-decision") {
        "door"
    } else if title.contains("response time") || title.contains("waktu tanggap") {
        "minutes"
    } else if title.contains("kt/v") {
        "numeric"
    } else if [
        "kejadian ",
        "angka kematian",
        "overcrowding",
        "unplanned",
        "kekosongan ",
        "dead stock",
        "limfedema",
    ]
    .iter()
    .any(|s| title.contains(s))
    {
        "occurrence"
    } else {
        "compliance"
    }
}

fn numeric_value(v: &Value) -> Option<f64> {
    if v.is_number() {
        return v.as_f64().filter(|n| n.is_finite());
    }
    static RE: OnceLock<Regex> = OnceLock::new();
    let s = string(v).replacen(',', ".", 1);
    RE.get_or_init(|| Regex::new(r"-?[0-9]+(?:\.[0-9]+)?").unwrap())
        .find(s.trim())?
        .as_str()
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
}

fn operator_from_text(s: &str) -> Option<&'static str> {
    let s = s.trim_start();
    [
        ("<=", "<="),
        (">=", ">="),
        ("≤", "<="),
        ("≥", ">="),
        ("<", "<"),
        (">", ">"),
    ]
    .into_iter()
    .find(|(prefix, _)| s.starts_with(prefix))
    .map(|(_, op)| op)
}

#[derive(Debug, Serialize)]
pub struct Target {
    pub value: Option<f64>,
    pub operator: Option<String>,
}

pub fn read_target(p: &Value) -> Target {
    static BARE: OnceLock<Regex> = OnceLock::new();
    let s = &p["schema_json"];
    let target = target_text(p);
    let explicit = operator_from_text(target);
    let bare = BARE
        .get_or_init(|| Regex::new(r"^\s*-?[0-9]+(?:[.,][0-9]+)?\s*%?\s*$").unwrap())
        .is_match(target);
    let value = numeric_value(coalesce(&p["target_value"], &s["target_value"])).or_else(|| {
        (explicit.is_some() || bare)
            .then(|| numeric_value(&Value::String(target.to_owned())))
            .flatten()
    });
    let raw = string(coalesce(&p["target_operator"], &s["target_operator"]));
    let operator = match raw.trim() {
        "" => explicit.map(str::to_owned),
        "≤" => Some("<=".into()),
        "≥" => Some(">=".into()),
        other => Some(other.to_owned()),
    };
    Target { value, operator }
}

fn compare(actual: Option<f64>, value: Option<f64>, op: &str) -> Option<bool> {
    let n = actual.filter(|n| n.is_finite())?;
    let v = value?;
    Some(match op {
        "<=" => n <= v + 1e-9,
        ">=" => n >= v - 1e-9,
        "<" => n < v,
        ">" => n > v,
        _ => (n - v).abs() < 1e-9,
    })
}

pub fn compare_target(p: &Value, actual: Option<f64>, default: &str) -> Option<bool> {
    let t = read_target(p);
    compare(actual, t.value, t.operator.as_deref().unwrap_or(default))
}

/// True when lower values are better (e.g., `indicator_direction == "negative"`,
/// `target_operator` in `<=`/`<`, or exact target `= 0%`).
pub fn is_lower_is_better(p: &Value) -> bool {
    let dir = text(&p["schema_json"]["indicator_direction"]).to_lowercase();
    if dir == "negative" || dir == "lower_is_better" {
        return true;
    }
    if dir == "positive" || dir == "higher_is_better" {
        return false;
    }
    let t = read_target(p);
    match (t.operator.as_deref(), t.value) {
        (Some("<=" | "<"), _) => true,
        (Some("="), Some(v)) if v.abs() < 1e-9 => true,
        _ => false,
    }
}

/// Evaluate `"Terpenuhi"` / `"Tidak"` matching Excel `IF(op="=", val=tgt, IF(op=">=", val>=tgt, val<=tgt))`.
pub fn target_status(p: &Value, actual: Option<f64>) -> Option<&'static str> {
    let default = if is_lower_is_better(p) { "<=" } else { ">=" };
    compare_target(p, actual, default).map(|met| if met { "Terpenuhi" } else { "Tidak" })
}

pub fn attainment_target(p: &Value) -> bool {
    let s = &p["schema_json"];
    matches!(measurement_kind(p), "door" | "minutes" | "numeric")
        && (normalized(coalesce(&s["result_aggregation"], &s["aggregation_mode"]))
            == "attainment_percentage"
            || target_text(p).contains('%'))
}

pub fn compare_observation(p: &Value, actual: Option<f64>) -> Option<bool> {
    if !attainment_target(p) {
        return compare_target(p, actual, "<=");
    }
    let s = &p["schema_json"];
    let raw = string(&s["observation_target_value"]);
    if raw.trim().is_empty() {
        return None;
    }
    let v = raw
        .trim()
        .replacen(',', ".", 1)
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite());
    let op = string(&s["observation_target_operator"]);
    let op = match op.trim() {
        "≤" => "<=",
        "≥" => ">=",
        a @ ("=" | "<" | "<=" | ">" | ">=") => a,
        _ => return None,
    };
    compare(actual, v, op)
}

fn clock(v: &str) -> Option<u16> {
    let v = v.trim().replacen('.', ":", 1);
    let (h, m) = v.split_once(':')?;
    if !(1..=2).contains(&h.len())
        || m.len() != 2
        || !h.bytes().chain(m.bytes()).all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let h = h.parse::<u16>().ok()?;
    let m = m.parse::<u16>().ok()?;
    (h < 24 && m < 60).then_some(h * 60 + m)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub start_minute: u16,
    pub end_minute: u16,
}

pub fn visit_window(p: &Value) -> Option<Window> {
    let s = &p["schema_json"];
    if let (Some(start_minute), Some(end_minute)) = (
        clock(&string(coalesce(
            &s["target_start_time"],
            &s["window_start"],
        ))),
        clock(&string(coalesce(&s["target_end_time"], &s["window_end"]))),
    ) {
        return Some(Window {
            start_minute,
            end_minute,
        });
    }
    static RE: OnceLock<Regex> = OnceLock::new();
    let m=RE.get_or_init(||Regex::new(r"(?i)([0-9]{1,2}[.:][0-9]{2})\s*(?:-|–|—|sampai|hingga|to)\s*([0-9]{1,2}[.:][0-9]{2})").unwrap()).captures(target_text(p))?;
    Some(Window {
        start_minute: clock(&m[1])?,
        end_minute: clock(&m[2])?,
    })
}

pub fn within_visit_window(p: &Value, time: &str) -> Option<bool> {
    let w = visit_window(p)?;
    let t = clock(time)?;
    Some(if w.start_minute <= w.end_minute {
        (w.start_minute..=w.end_minute).contains(&t)
    } else {
        t >= w.start_minute || t <= w.end_minute
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    pub active: usize,
    pub observed: usize,
    pub measurable: usize,
    pub without_observation: usize,
    pub without_measure: usize,
    pub validated_profile_records: u64,
}

/// Counts profiles, not patient counts. Missing measurements are not zero.
pub fn monthly_coverage(results: &[Value], month: u8) -> Option<Coverage> {
    if !(1..=12).contains(&month) {
        return None;
    }
    let mut c = Coverage {
        active: results.len(),
        observed: 0,
        measurable: 0,
        without_observation: 0,
        without_measure: 0,
        validated_profile_records: 0,
    };
    for r in results {
        let b = r["monthly"].as_array().and_then(|a| {
            a.iter()
                .find(|v| v["month"].as_u64() == Some(u64::from(month)))
        });
        if let Some(b) = b {
            if let Some(n) = b["validatedRecords"]
                .as_u64()
                .filter(|n| *n <= 9_007_199_254_740_991)
            {
                c.validated_profile_records = c.validated_profile_records.checked_add(n)?;
            }
            if b["observations"]
                .as_f64()
                .is_some_and(|n| n.is_finite() && n > 0.0)
            {
                c.observed += 1;
                let measured = if r["continuous"] == true {
                    &b["mean"]
                } else {
                    &b["rate"]
                };
                if measured.as_f64().is_some_and(f64::is_finite) {
                    c.measurable += 1;
                } else {
                    c.without_measure += 1;
                }
                continue;
            }
        }
        c.without_observation += 1;
    }
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn descriptive_target_is_not_a_number_and_attainment_needs_threshold() {
        assert_eq!(
            read_target(&json!({"target_text":"target belum ditetapkan pada sumber 2026"})).value,
            None
        );
        assert_eq!(
            compare_observation(
                &json!({"measurement_method":"minutes","target_text":"100%"}),
                Some(42.0)
            ),
            None
        );
        assert_eq!(
            within_visit_window(&json!({"target_text":"22:00 sampai 06:00"}), "02:00"),
            Some(true)
        );
    }
}
