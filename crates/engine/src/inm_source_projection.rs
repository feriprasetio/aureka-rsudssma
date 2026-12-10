//! Internal calculator-only projection of the two observed INM source contracts.
//! Does not select a cohort, query a database, authenticate, or publish a response.
//! The effective source and candidate source are deliberately distinct.
use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourceProjection {
    EffectiveFull,
    CandidateMinimal,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectionError {
    InvalidProfiles,
    InvalidRows,
}

const ROW_FIELDS: &[&str] = &[
    "id",
    "room_id",
    "profile_year",
    "record_date",
    "status",
    "created_at",
    "updated_at",
    "measurement_grain",
    "indicator_values",
    "source_import",
    "core_record_date",
    "admission_at",
    "admit",
    "form_fields",
    "form_data",
    "review_rows",
];

const REVIEW_FIELDS: &[&str] = &[
    "record_id",
    "indicator_id",
    "review_status",
    "response_code",
    "response_label",
    "raw_value",
];

fn copy_fields(value: &Value, keys: &[&str]) -> Map<String, Value> {
    keys.iter()
        .map(|&key| (key.to_owned(), value[key].clone()))
        .collect()
}

// The input is a typed PostgreSQL date serialized in ISO format. Preserve
// missing, noncanonical or out-of-range dates rather than discard fallbacks.
fn ordinary_date(value: &Value) -> bool {
    let Some(s) = value.as_str() else {
        return false;
    };
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    if !b
        .iter()
        .enumerate()
        .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let year = s[..4].parse::<u32>().unwrap_or_default();
    let month = s[5..7].parse::<u32>().unwrap_or_default();
    let day = s[8..].parse::<u32>().unwrap_or_default();
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        _ => 0,
    };
    (1900..=2100).contains(&year) && (1..=days).contains(&day)
}

/// Project an already selected, ordered and validated page using the active
/// profile IDs/codes from that same snapshot. Never use this as a public DTO.
/// JSON null is present in PostgreSQL JSONB; only absent keys fall back to ID.
pub fn project_internal_page(
    rows: &Value,
    profiles: &Value,
    version: SourceProjection,
) -> Result<Value, ProjectionError> {
    let mut codes = BTreeMap::new();
    for p in profiles
        .as_array()
        .ok_or(ProjectionError::InvalidProfiles)?
    {
        let id = p["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(ProjectionError::InvalidProfiles)?;
        let code = p["code"].as_str().ok_or(ProjectionError::InvalidProfiles)?;
        if codes.insert(id, code).is_some() {
            return Err(ProjectionError::InvalidProfiles);
        }
    }
    let input = rows.as_array().ok_or(ProjectionError::InvalidRows)?;
    if input.len() > crate::source_snapshot::PAGE_LIMIT {
        return Err(ProjectionError::InvalidRows);
    }
    let mut output = Vec::with_capacity(input.len());
    for row in input {
        let id = row["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(ProjectionError::InvalidRows)?;
        if row["status"] != "validated" || row["room_id"].as_i64().is_none() {
            return Err(ProjectionError::InvalidRows);
        }
        let reviews = row["review_rows"]
            .as_array()
            .ok_or(ProjectionError::InvalidRows)?;
        let mut projected = copy_fields(row, ROW_FIELDS);
        if version == SourceProjection::CandidateMinimal {
            projected.insert(
                "source_import".into(),
                if row["source_import"]["exclude_from_profile_year_metrics"] == true {
                    json!({"exclude_from_profile_year_metrics": true})
                } else {
                    Value::Null
                },
            );
            if row["room_id"] != 11 && ordinary_date(&row["record_date"]) {
                projected.insert("form_fields".into(), Value::Null);
                projected.insert("form_data".into(), Value::Null);
            }
        }
        let mut projected_reviews = Vec::with_capacity(reviews.len());
        for review in reviews {
            if review["record_id"].as_str() != Some(id) {
                return Err(ProjectionError::InvalidRows);
            }
            let profile_id = review["indicator_id"]
                .as_str()
                .ok_or(ProjectionError::InvalidRows)?;
            let code = codes
                .get(profile_id)
                .ok_or(ProjectionError::InvalidProfiles)?;
            let mut r = copy_fields(review, REVIEW_FIELDS);
            let stored = row["indicator_values"]
                .get(*code)
                .or_else(|| row["indicator_values"].get(profile_id));
            if version == SourceProjection::CandidateMinimal
                && stored.is_some_and(|v| v.is_object() || v.is_array())
            {
                for key in ["response_code", "response_label", "raw_value"] {
                    r.insert(key.into(), Value::Null);
                }
            }
            projected_reviews.push(Value::Object(r));
        }
        projected.insert("review_rows".into(), Value::Array(projected_reviews));
        output.push(Value::Object(projected));
    }
    Ok(Value::Array(output))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_json_null_does_not_fall_back_to_id() {
        let profiles = json!([{"id":"p","code":"c"}]);
        let rows = json!([{
            "id":"r","status":"validated","room_id":1,"record_date":"2026-02-01",
            "indicator_values":{"c":null,"p":{"numerator":1}},
            "source_import":{"exclude_from_profile_year_metrics":"true"},
            "form_fields":{"synthetic":1},
            "review_rows":[{"record_id":"r","indicator_id":"p","raw_value":3}]
        }]);
        let full =
            project_internal_page(&rows, &profiles, SourceProjection::EffectiveFull).unwrap();
        let slim =
            project_internal_page(&rows, &profiles, SourceProjection::CandidateMinimal).unwrap();
        assert_eq!(full[0]["form_fields"], json!({"synthetic":1}));
        assert!(slim[0]["form_fields"].is_null());
        assert!(slim[0]["source_import"].is_null());
        assert_eq!(slim[0]["review_rows"][0]["raw_value"], 3);
    }

    #[test]
    fn rejects_cross_record_reviews_and_oversized_pages() {
        let profiles = json!([{"id":"p","code":"c"}]);
        let row = json!({"id":"r","status":"validated","room_id":1,
            "review_rows":[{"record_id":"other","indicator_id":"p"}]});
        assert_eq!(
            project_internal_page(&json!([row]), &profiles, SourceProjection::CandidateMinimal),
            Err(ProjectionError::InvalidRows)
        );
        assert_eq!(
            project_internal_page(
                &json!(vec![Value::Null; 401]),
                &profiles,
                SourceProjection::EffectiveFull
            ),
            Err(ProjectionError::InvalidRows)
        );
    }
}
