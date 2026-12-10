//! Validate scoped aggregate responses; not an authentication or authorization boundary.
//! Accept only the numeric and scope rules of the pinned source contract.
use serde_json::Value;

const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;
const COUNTS: [&str; 12] = [
    "episodes",
    "unique_patients",
    "inpatient_episodes",
    "discharged_inpatients",
    "active_inpatients",
    "valid_mrn",
    "invalid_mrn",
    "diagnosis_available",
    "diagnosis_missing",
    "icd10_coded",
    "diagnosis_uncoded",
    "los_count",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValidationError {
    Denied,
    InvalidScopeOrShape,
    InconsistentLos,
}

impl ValidationError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Denied => "denied",
            Self::InvalidScopeOrShape => "invalid",
            Self::InconsistentLos => "los",
        }
    }
}

fn valid_count(value: f64) -> bool {
    value.is_finite() && (0.0..=MAX_SAFE_INTEGER).contains(&value) && value.fract() == 0.0
}

fn count(value: &Value) -> bool {
    value.as_f64().is_some_and(valid_count)
}

fn nullable_nonnegative(value: Option<&Value>) -> bool {
    value.is_some_and(|v| {
        v.is_null() || v.as_f64().is_some_and(|n| n.is_finite() && n >= 0.0)
    })
}

fn rows(value: &Value, validate: impl Fn(&Value) -> bool) -> bool {
    value.as_array().is_some_and(|items| {
        items
            .iter()
            .all(|item| item.is_object() && validate(item))
    })
}

pub fn coverage(observed: f64, eligible: f64) -> Option<f64> {
    (valid_count(observed) && valid_count(eligible) && eligible > 0.0 && observed <= eligible)
        .then(|| observed / eligible * 100.0)
}

/// Requires a server-provided allowed flag and exact scope. Never treats this flag
/// as proof that the caller is entitled to query the source.
pub fn validate(
    result: &Value,
    year: i32,
    room_id: Option<i64>,
) -> Result<(), ValidationError> {
    use ValidationError::*;
    if result.get("allowed").and_then(Value::as_bool) == Some(false) {
        return Err(Denied);
    }
    let room_matches = match room_id {
        Some(id) => result.get("scope_room_id").and_then(Value::as_f64) == Some(id as f64),
        None => result.get("scope_room_id").is_some_and(Value::is_null),
    };
    if result.get("allowed").and_then(Value::as_bool) != Some(true)
        || result.get("year").and_then(Value::as_f64) != Some(year as f64)
        || !room_matches
        || !COUNTS.iter().all(|key| count(&result[*key]))
        || !nullable_nonnegative(result.get("average_los"))
        || !rows(&result["top_icd10"], |r| {
            r["code"].is_string() && r["diagnosis"].is_string() && count(&r["count"])
        })
        || !rows(&result["los_bands"], |r| {
            r["label"].is_string() && count(&r["count"])
        })
        || !rows(&result["units"], |r| {
            r["unit"].is_string()
                && ["episodes", "inpatient", "active", "los_count"]
                    .iter()
                    .all(|k| count(&r[*k]))
                && nullable_nonnegative(r.get("average_los"))
        })
    {
        return Err(InvalidScopeOrShape);
    }
    let Some(monthly) = result["monthly"].as_array() else {
        return Err(InvalidScopeOrShape);
    };
    if monthly.len() != 12 {
        return Err(InvalidScopeOrShape);
    }
    let mut seen = [false; 12];
    for row in monthly {
        let month = row["month"].as_f64().filter(|m| valid_count(*m));
        let Some(month) = month.filter(|m| (1.0..=12.0).contains(m)) else {
            return Err(InvalidScopeOrShape);
        };
        let slot = &mut seen[month as usize - 1];
        if *slot || !count(&row["count"]) {
            return Err(InvalidScopeOrShape);
        }
        *slot = true;
    }
    let los_count = result["los_count"].as_f64().ok_or(InvalidScopeOrShape)?;
    let discharged = result["discharged_inpatients"]
        .as_f64()
        .ok_or(InvalidScopeOrShape)?;
    if los_count > discharged || result["average_los"].is_null() != (los_count == 0.0) {
        return Err(InconsistentLos);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_and_denial_are_fail_closed() {
        assert_eq!(coverage(1.0, 4.0), Some(25.0));
        assert_eq!(coverage(0.0, 0.0), None);
        assert_eq!(coverage(5.0, 4.0), None);
        assert_eq!(coverage(0.5, 4.0), None);
        assert_eq!(
            validate(&serde_json::json!({"allowed":false}), 2026, None),
            Err(ValidationError::Denied)
        );
    }
}
