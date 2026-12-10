//! Row materiality, not an XLSX parser or import permission check.
use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;

pub fn excel_error(value: &Value) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    value.as_str().is_some_and(|s| {
        RE.get_or_init(|| {
            Regex::new(r"(?i)^#(?:REF!|VALUE!|NUM!|NAME\?|DIV/0!|N/A|NULL!|SPILL!|CALC!)(?:\s|$)")
                .unwrap()
        })
        .is_match(s.trim())
    })
}

pub fn material_row(values: &Value, fields: &[String], observations: &[String]) -> bool {
    fields
        .iter()
        .chain(observations)
        .filter(|k| !k.is_empty())
        .any(|k| {
            let v = &values[k];
            !excel_error(v)
                && match v {
                    Value::Number(n) => n.as_f64().is_some_and(f64::is_finite),
                    Value::Bool(_) => true,
                    Value::String(s) => !s.trim().is_empty(),
                    _ => false,
                }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_configured_fields_establish_material_row() {
        let fields = ["value".to_owned()];
        assert!(!material_row(
            &json!({"number": 1, "value": "#REF!"}),
            &fields,
            &[]
        ));
        assert!(material_row(&json!({"value": 0}), &fields, &[]));
        assert!(material_row(&json!({"value": false}), &fields, &[]));
    }
}

/// Source SQL: aureka_quality.spm_project_response(jsonb).
/// Only the documented response fields are projected; non-objects map to SQL NULL.
pub fn spm_project_response(value: &Value) -> Option<Value> {
    const KEYS: &[&str] = &[
        "answer",
        "code",
        "code_only",
        "mapping_status",
        "source_code",
        "review_required",
        "review_status",
        "source_value",
        "source_label",
        "numerator",
        "denominator",
        "time",
        "start",
        "end",
        "minutes",
        "value",
        "occurrence",
    ];
    let object = value.as_object()?;
    Some(Value::Object(
        object
            .iter()
            .filter(|(key, _)| KEYS.contains(&key.as_str()))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    ))
}

/// Error classes from assert_active_workbook_indicator_response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkbookResponseError {
    InconsistentCode,
    UnmappedRequiresReview,
    InconsistentMapping,
    MasterOptionNotUnique,
}

fn sql_json_text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

/// Candidate port of aureka_quality.assert_active_workbook_indicator_response.
/// The caller must supply profiles for the already-authorized indicator and
/// enforce transactional consistency with writes. This function grants no access.
/// JSON numeric canonicalization and PostgreSQL collation remain parity gates.
pub fn assert_active_workbook_indicator_response(
    indicator_id: &str,
    response: &Value,
    profiles: &[Value],
) -> Result<(), WorkbookResponseError> {
    use WorkbookResponseError::*;
    let status = sql_json_text(response.get("review_status")).unwrap_or_default();
    let raw = response.get("raw_value").unwrap_or(&Value::Null);
    let mapping = sql_json_text(raw.get("mapping_status")).unwrap_or_default();
    let code = sql_json_text(response.get("response_code"));
    let source_code = sql_json_text(raw.get("source_code"));
    if raw.get("code") != response.get("response_code")
        || code
            .as_deref()
            .is_some_and(|c| !matches!(c, "1" | "2" | "3"))
    {
        return Err(InconsistentCode);
    }
    let review = sql_json_text(raw.get("review_required"));
    if matches!(
        mapping.as_str(),
        "not_in_master" | "ambiguous_master" | "source_code_conflict"
    ) {
        if code.is_some()
            || status != "pending"
            || raw.get("numerator") != Some(&Value::Null)
            || review.as_deref() != Some("true")
            || !sql_json_text(raw.get("source_value"))
                .is_some_and(|s| !s.trim_matches(' ').is_empty())
        {
            return Err(UnmappedRequiresReview);
        }
        return Ok(());
    }
    if (source_code.is_some() && source_code != code)
        || !((mapping == "mapped_existing_master"
            && status == "not_required"
            && review.as_deref() == Some("false"))
            || (mapping == "mapped_pending_classification"
                && status == "pending"
                && review.as_deref() == Some("true")))
    {
        return Err(InconsistentMapping);
    }
    let label = sql_json_text(response.get("response_label"));
    let mut matches_count = 0usize;
    for profile in profiles.iter().filter(|p| {
        p.get("id").and_then(Value::as_str) == Some(indicator_id)
            && p.get("is_active").and_then(Value::as_bool) == Some(true)
            && p.get("status").and_then(Value::as_str) == Some("published")
    }) {
        let Some(options) = profile.get("options_json").and_then(Value::as_array) else {
            return Err(MasterOptionNotUnique);
        };
        for option in options {
            if label.is_some()
                && sql_json_text(option.get("label")) == label
                && sql_json_text(option.get("code")) == code
                && (status == "pending"
                    || (option.get("numerator").is_some_and(Value::is_boolean)
                        && sql_json_text(option.get("review_required"))
                            .as_deref()
                            .unwrap_or("false")
                            == "false"
                        && option.get("numerator") == raw.get("numerator")
                        && option.get("denominator") == raw.get("denominator")))
            {
                matches_count += 1;
            }
        }
    }
    if matches_count == 1 {
        Ok(())
    } else {
        Err(MasterOptionNotUnique)
    }
}
