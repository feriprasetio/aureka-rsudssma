//! Candidate source OPPE and staff lifecycle guards. Caller must use authenticated
//! actor identity, locked rows and authoritative roster; no authorization is granted.
use serde_json::Value;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardError {
    InvalidCreator,
    InvalidTransition,
    ImmutableSnapshot,
    InvalidValidation,
    LockedAssignment,
    ImmutableIdentity,
    StaffUnavailable,
    StaffIdentityMismatch,
    StaffNotAssigned,
    IncompleteSubmission,
}
fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}
fn same(old: &Value, new: &Value, fields: &[&str]) -> bool {
    fields
        .iter()
        .all(|key| old.get(*key).unwrap_or(&Value::Null) == new.get(*key).unwrap_or(&Value::Null))
}
fn present(v: &Value, key: &str) -> bool {
    v.get(key).is_some_and(|x| !x.is_null())
}
fn transition(
    old: Option<&Value>,
    new: &mut Value,
    actor: &str,
    locked_fields: &[&str],
) -> Result<(), GuardError> {
    use GuardError::*;
    if actor.is_empty() || !new.is_object() {
        return Err(InvalidCreator);
    }
    let status = text(new, "status").ok_or(InvalidTransition)?.to_owned();
    let Some(old) = old else {
        if status != "draft" {
            return Err(InvalidTransition);
        }
        if text(new, "created_by") != Some(actor) {
            return Err(InvalidCreator);
        }
        if present(new, "validated_by") || present(new, "validated_at") {
            return Err(InvalidValidation);
        }
        return Ok(());
    };
    if !same(old, new, &["created_by"]) {
        return Err(InvalidCreator);
    }
    let prior = text(old, "status").ok_or(InvalidTransition)?;
    let allowed = match prior {
        "draft" => matches!(status.as_str(), "draft" | "submitted" | "archived"),
        "submitted" => matches!(status.as_str(), "validated" | "reopened" | "archived"),
        "reopened" => matches!(
            status.as_str(),
            "reopened" | "draft" | "submitted" | "archived"
        ),
        "validated" => matches!(status.as_str(), "reopened" | "archived"),
        _ => false,
    };
    if !allowed {
        return Err(InvalidTransition);
    }
    if prior == "submitted" && status == "validated" && !same(old, new, locked_fields) {
        return Err(ImmutableSnapshot);
    }
    if status == "validated" {
        if text(new, "validated_by") != Some(actor)
            || text(new, "created_by") == Some(actor)
            || !present(new, "validated_at")
        {
            return Err(InvalidValidation);
        }
    } else {
        new["validated_by"] = Value::Null;
        new["validated_at"] = Value::Null;
    }
    Ok(())
}
pub fn guard_staff_identity_keys(old: &Value, new: &Value) -> Result<(), GuardError> {
    if same(old, new, &["id", "employee_code"]) {
        Ok(())
    } else {
        Err(GuardError::ImmutableIdentity)
    }
}
pub fn guard_staff_directory_status(
    old: &Value,
    new: &Value,
    assignments: &[Value],
) -> Result<(), GuardError> {
    if !same(old, new, &["directory_status"])
        && text(new, "directory_status") != Some("available")
        && assignments.iter().any(|a| {
            text(old, "id").is_some()
                && text(a, "staff_id") == text(old, "id")
                && text(a, "assignment_status") == Some("active")
                && a.get("is_locked").and_then(Value::as_bool) == Some(true)
        })
    {
        return Err(GuardError::LockedAssignment);
    }
    Ok(())
}

pub fn guard_oppe_assessment_transition(
    old: Option<&Value>,
    new: &mut Value,
    actor: &str,
) -> Result<(), GuardError> {
    transition(
        old,
        new,
        actor,
        &[
            "room_id",
            "staff_key",
            "staff_identifier",
            "staff_name",
            "profession",
            "period_year",
            "period_quarter",
            "behavior_json",
            "professionalism_json",
            "clinical_snapshot_json",
            "score_json",
            "source_records_count",
            "evaluator_name",
            "evaluator_role",
            "assessment_notes",
            "development_plan",
            "submitted_at",
        ],
    )
}
fn nonempty(v: &Value, key: &str, min: usize) -> bool {
    text(v, key).is_some_and(|s| s.trim_matches(' ').chars().count() >= min)
}
fn count(v: &Value, key: &str) -> Option<i32> {
    match v.get(key)? {
        Value::Number(n) => i32::try_from(n.as_i64()?).ok(),
        Value::String(s) => s.trim().parse().ok(),
        Value::Null => Some(0),
        _ => None,
    }
}
/// Requires staff and assignments from the same authorized transaction.
pub fn guard_oppe_fppe_evaluation_transition(
    old: Option<&Value>,
    new: &mut Value,
    actor: &str,
    staff: Option<&Value>,
    assignments: &[Value],
) -> Result<(), GuardError> {
    use GuardError::*;
    let status = text(new, "status").ok_or(InvalidTransition)?;
    let check_identity = old.is_none_or(|o| {
        matches!(status, "draft" | "submitted")
            || !same(
                o,
                new,
                &[
                    "staff_id",
                    "staff_code_snapshot",
                    "staff_name_snapshot",
                    "position_snapshot",
                    "unit_snapshot",
                ],
            )
    });
    let form = new.get("form_json").unwrap_or(&Value::Null);
    let meta = form.get("meta").unwrap_or(&Value::Null);
    let evidence = form.get("evidence").unwrap_or(&Value::Null);
    if check_identity {
        let staff = staff
            .filter(|s| {
                text(s, "directory_status") == Some("available")
                    && text(s, "id").is_some()
                    && text(s, "id") == text(new, "staff_id")
            })
            .ok_or(StaffUnavailable)?;
        for (snapshot, master) in [
            ("staff_code_snapshot", "employee_code"),
            ("staff_name_snapshot", "display_name"),
            ("position_snapshot", "position_title"),
        ] {
            if text(new, snapshot).is_none() || text(new, snapshot) != text(staff, master) {
                return Err(StaffIdentityMismatch);
            }
        }
        for (form_key, row_key) in [
            ("staffUuid", "staff_id"),
            ("staffId", "staff_code_snapshot"),
            ("staffName", "staff_name_snapshot"),
            ("profession", "profession_snapshot"),
            ("unit", "unit_snapshot"),
            ("fppeType", "evaluation_type"),
            ("trigger", "trigger_reason"),
            ("triggerDetail", "trigger_detail"),
            ("scope", "scope_text"),
            ("startDate", "period_start"),
            ("endDate", "period_end"),
        ] {
            if text(meta, form_key).unwrap_or("") != text(new, row_key).unwrap_or("") {
                return Err(StaffIdentityMismatch);
            }
        }
        if !assignments.iter().any(|a| {
            text(a, "staff_id") == text(new, "staff_id")
                && present(new, "room_id")
                && a.get("room_id") == new.get("room_id")
                && text(a, "assignment_status") == Some("active")
                && a.get("is_locked").and_then(Value::as_bool) == Some(true)
        }) {
            return Err(StaffNotAssigned);
        }
    }
    if status == "submitted" {
        let summary = new.get("summary_json").unwrap_or(&Value::Null);
        let total = count(summary, "totalCompetencies").unwrap_or(0);
        let assessed = count(summary, "assessed").unwrap_or(0);
        if !present(new, "period_start")
            || !present(new, "period_end")
            || !nonempty(new, "scope_text", 1)
            || !nonempty(meta, "profession", 1)
            || !nonempty(meta, "directSupervisor", 1)
            || !nonempty(evidence, "overallDecision", 1)
            || !nonempty(evidence, "conclusion", 1)
            || total < 1
            || assessed < total
            || ![
                "evidenceObservation",
                "evidenceRecord",
                "evidenceLogbook",
                "evidenceOther",
            ]
            .iter()
            .any(|key| nonempty(evidence, key, 3))
            || (text(new, "evaluation_type") == Some("triggered")
                && !nonempty(new, "trigger_detail", 1))
        {
            return Err(IncompleteSubmission);
        }
    }
    transition(
        old,
        new,
        actor,
        &[
            "room_id",
            "staff_id",
            "staff_code_snapshot",
            "staff_name_snapshot",
            "profession_snapshot",
            "position_snapshot",
            "unit_snapshot",
            "evaluation_type",
            "trigger_reason",
            "trigger_detail",
            "period_start",
            "period_end",
            "scope_text",
            "form_json",
            "summary_json",
            "submitted_at",
        ],
    )
}
