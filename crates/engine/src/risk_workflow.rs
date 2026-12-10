//! Pure candidate ports of risk register and FMEA trigger decisions.
use crate::catalog_rules::{calculate_risk_score, risk_level};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskError {
    InvalidScore,
    IncompleteResidual,
    UnacceptableStatus,
    LinkedPrimary,
    InvalidRelationship,
    InvalidTransition,
}

#[derive(Debug, Serialize)]
pub struct RiskRating {
    pub risk_score: i32,
    pub risk_level: &'static str,
    pub residual_score: Option<i32>,
    pub residual_level: Option<&'static str>,
}
pub fn recalculate_risk_register(
    likelihood: i32,
    impact: i32,
    residual_likelihood: Option<i32>,
    residual_impact: Option<i32>,
    status: &str,
) -> Result<RiskRating, RiskError> {
    let score = calculate_risk_score(likelihood, impact).ok_or(RiskError::InvalidScore)?;
    let residual = match (residual_likelihood, residual_impact) {
        (None, None) => None,
        (Some(l), Some(i)) => Some(calculate_risk_score(l, i).ok_or(RiskError::InvalidScore)?),
        _ => return Err(RiskError::IncompleteResidual),
    };
    if !matches!(status, "Open" | "In Progress" | "Controlled" | "Accepted")
        || (status == "Accepted" && residual.unwrap_or(score) >= 10)
        || (status == "Controlled" && residual.is_none_or(|n| n >= 10))
    {
        return Err(RiskError::UnacceptableStatus);
    }
    Ok(RiskRating {
        risk_score: score,
        risk_level: risk_level(score),
        residual_score: residual,
        residual_level: residual.map(risk_level),
    })
}
#[derive(Debug, Serialize)]
pub struct FmeaRating {
    pub rpn: i32,
    pub priority: &'static str,
}
pub fn recalculate_fmea(
    severity: i32,
    occurrence: i32,
    detection: i32,
) -> Result<FmeaRating, RiskError> {
    if ![severity, occurrence, detection]
        .into_iter()
        .all(|n| (1..=5).contains(&n))
    {
        return Err(RiskError::InvalidScore);
    }
    let rpn = severity * occurrence * detection;
    let priority = if severity >= 4 || rpn >= 30 {
        "Tinggi"
    } else if rpn >= 15 {
        "Sedang"
    } else {
        "Rendah"
    };
    Ok(FmeaRating { rpn, priority })
}
pub fn enforce_very_high_relationship_source(level: Option<&str>) -> Result<(), RiskError> {
    if level == Some("Sangat Tinggi") {
        Ok(())
    } else {
        Err(RiskError::InvalidRelationship)
    }
}
pub fn prevent_downgrade_linked_primary_risk(
    new_level: &str,
    has_outgoing_links: bool,
) -> Result<(), RiskError> {
    if has_outgoing_links && new_level != "Sangat Tinggi" {
        Err(RiskError::LinkedPrimary)
    } else {
        Ok(())
    }
}
pub fn can_manage_all(role: &str) -> bool {
    matches!(
        role,
        "ADMIN" | "PMKP" | "MANAGEMENT" | "KABID" | "DIREKTUR" | "DEWAN_PENGAWAS"
    )
}
pub fn can_edit_risk(role: &str, primary: Option<i64>, risk_room: Option<i64>) -> bool {
    can_manage_all(role) || primary.is_some_and(|r| risk_room == Some(r))
}

/// Authoritative creator/unit/role and residual evidence must be obtained under
/// the same database transaction as the resulting plan transition.
pub struct MitigationContext<'a> {
    pub status: &'a str,
    pub role: &'a str,
    pub creator_or_owner: bool,
    pub note: &'a str,
    pub linked_risks: usize,
    pub all_residual_accepted: bool,
}
pub fn transition_mitigation(
    c: MitigationContext<'_>,
    action: &str,
) -> Result<&'static str, RiskError> {
    let note = !c.note.trim_matches(' ').is_empty();
    let owner = c.creator_or_owner;
    let implementer = owner || matches!(c.role, "PMKP" | "KABID" | "DIREKTUR");
    let next = match (action, c.status, c.role) {
        ("submit" | "resubmit", status, _) if owner || matches!(c.role, "ADMIN" | "PMKP") => {
            match status {
                "draft" | "returned_unit" => "pending_kabid",
                "returned_kabid" => "pending_director",
                "returned_director" => "pending_board",
                _ => return Err(RiskError::InvalidTransition),
            }
        }
        ("approve", "pending_kabid", "KABID") if note => "pending_director",
        ("approve", "pending_director", "DIREKTUR") if note => "pending_board",
        ("approve", "pending_board", "DEWAN_PENGAWAS") if note => "approved",
        ("return", "pending_kabid", "KABID") if note => "returned_unit",
        ("return", "pending_director", "DIREKTUR") if note => "returned_kabid",
        ("return", "pending_board", "DEWAN_PENGAWAS") if note => "returned_director",
        ("start", "approved", _) if implementer => "in_progress",
        ("evaluate", "in_progress", _) if implementer && note => "evaluated",
        ("close", "evaluated", "PMKP" | "KABID" | "DIREKTUR")
            if note && c.linked_risks > 0 && c.all_residual_accepted =>
        {
            "closed"
        }
        _ => return Err(RiskError::InvalidTransition),
    };
    Ok(next)
}
