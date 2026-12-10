//! Candidate source OPPE and staff lifecycle guards. Caller must use authenticated
//! actor identity, locked rows and authoritative roster; no authorization is granted.
use serde_json::Value;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardError {
    InvalidCreator, InvalidTransition, ImmutableSnapshot, InvalidValidation,
    LockedAssignment, ImmutableIdentity,
}
fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}
fn same(old: &Value, new: &Value, fields: &[&str]) -> bool {
    fields.iter().all(|key| old.get(*key).unwrap_or(&Value::Null) == new.get(*key).unwrap_or(&Value::Null))
}
fn present(v: &Value, key: &str) -> bool {
    v.get(key).is_some_and(|x| !x.is_null())
}
pub fn guard_oppe_assessment_transition(old: Option<&Value>, new: &mut Value, actor: &str) -> Result<(), GuardError> {
    use GuardError::*;
    if actor.is_empty() || !new.is_object() { return Err(InvalidCreator); }
    let status = text(new, "status").ok_or(InvalidTransition)?.to_owned();
    let Some(old) = old else {
        if status != "draft" { return Err(InvalidTransition); }
        if text(new, "created_by") != Some(actor) { return Err(InvalidCreator); }
        if present(new,"validated_by") || present(new,"validated_at") { return Err(InvalidValidation); }
        return Ok(());
    };
    if !same(old,new,&["created_by"]) { return Err(InvalidCreator); }
    let prior = text(old, "status").ok_or(InvalidTransition)?;
    let allowed = match prior {
        "draft" => matches!(status.as_str(),"draft"|"submitted"|"archived"),
        "submitted" => matches!(status.as_str(),"validated"|"reopened"|"archived"),
        "reopened" => matches!(status.as_str(),"reopened"|"draft"|"submitted"|"archived"),
        "validated" => matches!(status.as_str(),"reopened"|"archived"),
        _ => false,
    };
    if !allowed { return Err(InvalidTransition); }
    if prior == "submitted" && status == "validated" && !same(old,new,&[
        "room_id","staff_key","staff_identifier","staff_name","profession",
        "period_year","period_quarter","behavior_json","professionalism_json","clinical_snapshot_json",
        "score_json","source_records_count","evaluator_name","evaluator_role","assessment_notes",
        "development_plan","submitted_at"]) {
        return Err(ImmutableSnapshot);
    }
    if status == "validated" {
        if text(new,"validated_by") != Some(actor)
            || text(new,"created_by") == Some(actor)
            || !present(new,"validated_at") { return Err(InvalidValidation); }
    } else {
        new["validated_by"] = Value::Null;
        new["validated_at"] = Value::Null;
    }
    Ok(())
}
pub fn guard_staff_identity_keys(old: &Value, new: &Value) -> Result<(), GuardError> {
    if same(old,new,&["id","employee_code"]) { Ok(()) } else { Err(GuardError::ImmutableIdentity) }
}
pub fn guard_staff_directory_status(old: &Value, new: &Value, assignments: &[Value]) -> Result<(), GuardError> {
    if !same(old,new,&["directory_status"]) && text(new,"directory_status") != Some("available")
        && assignments.iter().any(|a| text(old,"id").is_some() && text(a,"staff_id") == text(old,"id")
            && text(a,"assignment_status") == Some("active")
            && a.get("is_locked").and_then(Value::as_bool) == Some(true)) {
        return Err(GuardError::LockedAssignment);
    }
    Ok(())
}
