//! Scoped internal safety-culture summaries. Not a public publication function.
//! Only aggregate output; callers must enforce permission and scope upstream.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Deserialize)]
pub struct Response {
    pub survey_period: String,
    pub unit_name: String,
    pub answers: Option<Value>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Aggregate {
    pub period: String,
    pub unit: String,
    pub respondent_count: Option<usize>,
    pub mean_safety_rating: Option<f64>,
    pub suppressed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidMinimum;

// Governed input supports numeric and numeric-string answers, including
// source Number coercion of true; other unsupported shapes are ignored.
fn rating(value: &Value) -> Option<f64> {
    let n = match value {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s.trim().parse::<f64>().ok()?,
        Value::Bool(b) => f64::from(u8::from(*b)),
        _ => return None,
    };
    (1.0..=5.0).contains(&n).then_some(n)
}

#[derive(Default)]
struct Group {
    count: usize,
    rated: usize,
    sum: f64,
}

/// Source suppression requires both respondent and valid-rating counts.
/// Output order is deterministic lexical period/unit order, not locale sorting.
pub fn aggregate(rows: &[Response], minimum: usize) -> Result<Vec<Aggregate>, InvalidMinimum> {
    if minimum < 2 {
        return Err(InvalidMinimum);
    }
    let mut groups = BTreeMap::<(&str, &str), Group>::new();
    for row in rows {
        let period = row.survey_period.trim();
        let unit = row.unit_name.trim();
        if period.is_empty() || unit.is_empty() {
            continue;
        }
        let group = groups.entry((period, unit)).or_default();
        group.count += 1;
        if let Some(n) = row.answers.as_ref().and_then(|v| rating(&v["E1"])) {
            group.rated += 1;
            group.sum += n;
        }
    }
    Ok(groups
        .into_iter()
        .map(|((period, unit), g)| {
            let suppressed = g.count < minimum || g.rated < minimum;
            Aggregate {
                period: period.to_owned(),
                unit: unit.to_owned(),
                respondent_count: (!suppressed).then_some(g.count),
                mean_safety_rating: (!suppressed)
                    .then(|| (g.sum / g.rated as f64 * 100.0).round() / 100.0),
                suppressed,
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn suppress_count_and_mean_when_ratings_insufficient() {
        let rows: Vec<Response> = serde_json::from_value(json!([
            {"survey_period":"2026","unit_name":"A","answers":{"E1":5}},
            {"survey_period":"2026","unit_name":"A","answers":{"E1":4}},
            {"survey_period":"2026","unit_name":"A","answers":null}
        ]))
        .unwrap();
        let result = aggregate(&rows, 3).unwrap();
        assert!(result[0].suppressed);
        assert_eq!(result[0].respondent_count, None);
        assert_eq!(result[0].mean_safety_rating, None);
        assert!(aggregate(&rows, 1).is_err());
        assert_eq!(
            aggregate(&rows, 2).unwrap()[0].mean_safety_rating,
            Some(4.5)
        );
    }
}
