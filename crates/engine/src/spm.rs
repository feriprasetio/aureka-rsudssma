//! Source-compatible SPM calculation for already-scoped, governed indicator inputs.
//! No data acquisition, permission decision or record persistence occurs here.
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    NoData,
    Invalid,
    Unassessed,
    Met,
    NotMet,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Manual,
    Quality,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Totals {
    pub numerator: Option<f64>,
    pub denominator: Option<f64>,
    pub value: Option<f64>,
    pub target_met: Option<bool>,
    pub status: Status,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Monthly {
    pub month: u8,
    #[serde(flatten)]
    pub totals: Totals,
    pub source: Source,
    pub input: Value,
}

fn trimmed(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

fn numeric_string(s: &str) -> Option<f64> {
    let s = trimmed(s);
    if s.is_empty() {
        return None;
    }
    let radix = match s.get(..2) {
        Some("0x" | "0X") => Some(16),
        Some("0b" | "0B") => Some(2),
        Some("0o" | "0O") => Some(8),
        _ => None,
    };
    let value = if let Some(radix) = radix {
        let digits = &s[2..];
        if digits.is_empty() {
            return None;
        }
        digits.chars().try_fold(0.0, |acc, digit| {
            digit
                .to_digit(radix)
                .map(|n| acc * f64::from(radix) + f64::from(n))
        })?
    } else {
        s.parse::<f64>().ok()?
    };
    value.is_finite().then_some(value)
}

fn finite(v: &Value) -> Option<f64> {
    if let Some(s) = v.as_str() {
        numeric_string(&s.replacen(',', ".", 1))
    } else {
        v.as_f64().filter(|n| n.is_finite())
    }
}

pub fn compare_target(value: Option<f64>, operator: &Value, target: &Value) -> Option<bool> {
    let (value, target) = (value.filter(|n| n.is_finite())?, finite(target)?);
    Some(match operator.as_str().unwrap_or("=") {
        "≥" | ">=" => value >= target,
        ">" => value > target,
        "≤" | "<=" => value <= target,
        "<" => value < target,
        _ => (value - target).abs() < 1e-9,
    })
}

fn totals(
    indicator: &Value,
    numerator: Option<f64>,
    denominator: Option<f64>,
    value: Option<f64>,
    invalid: bool,
) -> Totals {
    // Finite inputs can still overflow during multiplication or pooling.
    // Reject the result before comparing it to a target or emitting JSON.
    let invalid = invalid
        || [numerator, denominator, value]
            .into_iter()
            .flatten()
            .any(|n| !n.is_finite());
    let numerator = numerator.filter(|n| n.is_finite());
    let denominator = denominator.filter(|n| n.is_finite());
    let value = if invalid { None } else { value };
    let target_met = if invalid {
        None
    } else {
        compare_target(
            value,
            &indicator["target_operator"],
            &indicator["target_value"],
        )
    };
    let status = match (invalid, value, target_met) {
        (true, _, _) => Status::Invalid,
        (_, None, _) => Status::NoData,
        (_, _, None) => Status::Unassessed,
        (_, _, Some(true)) => Status::Met,
        (_, _, Some(false)) => Status::NotMet,
    };
    Totals {
        numerator,
        denominator,
        value,
        target_met,
        status,
    }
}

fn find_month<'a>(summary: &'a Value, key: &str, month: u8) -> Option<&'a Value> {
    summary[key].as_array()?.iter().find(|row| {
        let source_month = &row["month"];
        let n = source_month
            .as_f64()
            .or_else(|| numeric_string(source_month.as_str()?));
        n == Some(f64::from(month))
    })
}

fn negative(value: Option<f64>) -> bool {
    value.is_some_and(|v| v < 0.0)
}

fn exceeds(numerator: Option<f64>, denominator: Option<f64>) -> bool {
    numerator.zip(denominator).is_some_and(|(n, d)| n > d)
}

fn ratio(n: Option<f64>, d: Option<f64>, multiplier: f64, invalid: bool) -> Option<f64> {
    if invalid {
        return None;
    }
    n.zip(d)
        .filter(|(_, d)| *d > 0.0)
        .map(|(n, d)| n / d * multiplier)
}

pub fn calculate_month(indicator: &Value, input: &Value, summary: &Value, month: u8) -> Monthly {
    let empty = serde_json::json!({});
    let input = if input.is_object() || input.is_array() {
        input
    } else {
        &empty
    };
    let config = &indicator["calculation_config"];
    let method = config["method"].as_str().unwrap_or("ratio");
    let multiplier = finite(&config["multiplier"]).unwrap_or(1.0);
    let n = finite(&input["numerator"]);
    let d = finite(&input["denominator"]);
    let finish = |n, d, value, source, invalid| Monthly {
        month,
        totals: totals(indicator, n, d, value, invalid),
        source,
        input: input.clone(),
    };
    match indicator["source_mode"].as_str() {
        Some("quality_linked") => {
            let row = find_month(summary, "visite", month);
            let n = row.and_then(|r| finite(&r["numerator"]));
            let d = row.and_then(|r| finite(&r["denominator"]));
            let invalid =
                n.is_some() && d.is_some() && (negative(n) || negative(d) || exceeds(n, d));
            return finish(
                n,
                d,
                ratio(n, d, multiplier, invalid),
                Source::Quality,
                invalid,
            );
        }
        Some("quality_denominator_linked") => {
            let d = find_month(summary, "falls", month).and_then(|r| finite(&r["denominator"]));
            if n.is_none() || d.is_none_or(|v| v <= 0.0) {
                return finish(None, d, None, Source::Quality, false);
            }
            let invalid = negative(n) || exceeds(n, d);
            return finish(
                if invalid { None } else { n },
                d,
                ratio(n, d, multiplier, invalid),
                Source::Quality,
                invalid,
            );
        }
        _ => {}
    }
    match method {
        "score_to_percent" => {
            let score = finite(&input["score_mean"]);
            let respondents = finite(&input["respondents"]);
            let scale = finite(&config["scale_max"]).unwrap_or(4.0);
            let invalid = score.is_some_and(|s| s < 0.0 || s > scale)
                || negative(respondents)
                || scale <= 0.0;
            if invalid || score.is_none() || respondents.is_none_or(|r| r <= 0.0) {
                finish(None, respondents, None, Source::Manual, invalid)
            } else {
                let n = score.zip(respondents).map(|(s, r)| s * r);
                let d = respondents.map(|r| scale * r);
                finish(
                    n,
                    d,
                    n.zip(d).map(|(n, d)| n / d * 100.0),
                    Source::Manual,
                    false,
                )
            }
        }
        "manual_value" => {
            let value = finite(&input["value"]);
            let invalid = negative(value);
            finish(
                value,
                value.map(|_| 1.0),
                if invalid { None } else { value },
                Source::Manual,
                invalid,
            )
        }
        _ => {
            let unit = config["result_unit"]
                .as_str()
                .or_else(|| indicator["unit_of_measure"].as_str())
                .unwrap_or("")
                .to_lowercase();
            let bounded = method == "no_event_rate"
                || (method == "ratio"
                    && matches!(
                        unit.as_str(),
                        "proporsi" | "proportion" | "persen" | "percentage" | "%"
                    ));
            let invalid = negative(n) || negative(d) || (bounded && exceeds(n, d));
            finish(
                n,
                d,
                ratio(n, d, multiplier, invalid),
                Source::Manual,
                invalid,
            )
        }
    }
}

/// Preserve pooled denominators and source-order sums. Never average monthly
/// percentages except when the source explicitly selects monthly_average.
pub fn aggregate_months(indicator: &Value, monthly: &[Monthly]) -> Totals {
    let valid: Vec<_> = monthly
        .iter()
        .filter(|m| m.totals.value.is_some() && m.totals.status != Status::Invalid)
        .collect();
    if valid.is_empty() {
        return totals(
            indicator,
            None,
            None,
            None,
            monthly.iter().any(|m| m.totals.status == Status::Invalid),
        );
    }
    let config = &indicator["calculation_config"];
    let method = if indicator["source_mode"].as_str() == Some("quality_denominator_linked") {
        "no_event_rate"
    } else {
        config["method"].as_str().unwrap_or("ratio")
    };
    if method == "manual_value" || config["aggregation"].as_str() == Some("monthly_average") {
        let count = valid.len() as f64;
        let value = valid
            .iter()
            .fold(0.0, |sum, m| sum + m.totals.value.unwrap_or(0.0))
            / count;
        return totals(indicator, Some(value), Some(count), Some(value), false);
    }
    let n = valid
        .iter()
        .fold(0.0, |sum, m| sum + m.totals.numerator.unwrap_or(0.0));
    let d = valid
        .iter()
        .fold(0.0, |sum, m| sum + m.totals.denominator.unwrap_or(0.0));
    let multiplier = if method == "score_to_percent" {
        100.0
    } else {
        finite(&config["multiplier"]).unwrap_or(1.0)
    };
    totals(
        indicator,
        Some(n),
        Some(d),
        (d > 0.0).then(|| n / d * multiplier),
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn annual_ratio_pools_denominators() {
        let indicator =
            json!({"calculation_config":{"method":"ratio","multiplier":100,"result_unit":"%"}});
        let months = [
            calculate_month(
                &indicator,
                &json!({"numerator":1,"denominator":1}),
                &Value::Null,
                1,
            ),
            calculate_month(
                &indicator,
                &json!({"numerator":0,"denominator":9}),
                &Value::Null,
                2,
            ),
        ];
        assert_eq!(aggregate_months(&indicator, &months).value, Some(10.0));
    }

    #[test]
    fn missing_and_invalid_are_not_zero() {
        let indicator = json!({"calculation_config":{"method":"ratio","result_unit":"%"}});
        let missing = calculate_month(&indicator, &Value::Null, &Value::Null, 1);
        let invalid = calculate_month(
            &indicator,
            &json!({"numerator":2,"denominator":1}),
            &Value::Null,
            2,
        );
        assert_eq!(missing.totals.status, Status::NoData);
        assert_eq!(invalid.totals.status, Status::Invalid);
        assert_eq!(
            aggregate_months(&indicator, &[missing, invalid]).status,
            Status::Invalid
        );
    }

    #[test]
    fn arithmetic_overflow_never_assesses_a_target() {
        let ratio = json!({
            "target_operator": ">=",
            "target_value": 1,
            "calculation_config": {"method": "ratio", "multiplier": 100, "result_unit": "minutes"}
        });
        let month = calculate_month(
            &ratio,
            &json!({"numerator": 1e308, "denominator": 1}),
            &Value::Null,
            1,
        );
        assert_eq!(month.totals.status, Status::Invalid);
        assert_eq!(month.totals.value, None);
        assert_eq!(month.totals.target_met, None);
        assert_eq!(month.totals.numerator, Some(1e308));
        assert_eq!(
            compare_target(Some(f64::INFINITY), &json!(">="), &json!(1)),
            None
        );

        let score = json!({"calculation_config": {"method":"score_to_percent"}});
        let month = calculate_month(
            &score,
            &json!({"score_mean": 4, "respondents": 1e308}),
            &Value::Null,
            1,
        );
        assert_eq!(month.totals.status, Status::Invalid);
        assert_eq!(month.totals.numerator, None);
        assert_eq!(month.totals.denominator, None);
        assert_eq!(month.totals.value, None);
    }

    #[test]
    fn pooled_and_manual_average_overflow_are_invalid() {
        for (indicator, input) in [
            (
                json!({"calculation_config":{"method":"ratio","result_unit":"%"}}),
                json!({"numerator":1e308,"denominator":1e308}),
            ),
            (
                json!({"calculation_config":{"method":"manual_value"}}),
                json!({"value":1e308}),
            ),
        ] {
            let months = [1, 2].map(|m| calculate_month(&indicator, &input, &Value::Null, m));
            assert!(months.iter().all(|m| m.totals.status == Status::Unassessed));
            let annual = aggregate_months(&indicator, &months);
            assert_eq!(annual.status, Status::Invalid);
            assert_eq!(annual.value, None);
            assert_eq!(annual.target_met, None);
        }
    }
}
