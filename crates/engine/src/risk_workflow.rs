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

/// A server-grouped residual rating. Missing values must remain missing;
/// the caller must not substitute the register's inherent-score defaults.
#[derive(Debug, Clone)]
pub struct ResidualGroup {
    pub likelihood: Option<i32>,
    pub impact: Option<i32>,
    pub score: Option<i32>,
    pub level: Option<String>,
    pub count: u64,
}

/// Candidate matrix for internal review, not publication authorization.
/// Withhold the full distribution for invalid ratings, small nonzero cells,
/// duplicate coordinates or missing residual assessments.
pub fn residual_review_matrix(groups: &[ResidualGroup]) -> Option<[[u64; 5]; 5]> {
    if groups.is_empty() || groups.len() > 25 {
        return None;
    }
    let mut cells = [[0; 5]; 5];
    let mut total = 0_u64;
    for group in groups {
        let l = group.likelihood?;
        let i = group.impact?;
        let score = calculate_risk_score(l, i)?;
        if group.score != Some(score)
            || group.level.as_deref() != Some(risk_level(score))
            || group.count < 5
        {
            return None;
        }
        let cell = &mut cells[(l - 1) as usize][(i - 1) as usize];
        if *cell != 0 {
            return None;
        }
        total = total.checked_add(group.count)?;
        if total > 9_007_199_254_740_991 {
            return None;
        }
        *cell = group.count;
    }
    Some(cells)
}

#[cfg(test)]
mod residual_review_tests {
    use super::*;

    fn group(l: i32, i: i32, count: u64) -> ResidualGroup {
        let score = calculate_risk_score(l, i).unwrap();
        ResidualGroup {
            likelihood: Some(l),
            impact: Some(i),
            score: Some(score),
            level: Some(risk_level(score).to_owned()),
            count,
        }
    }

    #[test]
    fn uses_only_explicit_consistent_residual_groups() {
        let first = group(1, 1, 5);
        let last = group(5, 5, 10);
        let matrix = residual_review_matrix(&[first.clone(), last]).unwrap();
        assert_eq!(matrix[0][0], 5);
        assert_eq!(matrix[4][4], 10);
        assert_eq!(matrix.iter().flatten().sum::<u64>(), 15);
        assert!(residual_review_matrix(&[]).is_none());
        assert!(residual_review_matrix(&[group(1, 1, 4)]).is_none());
        assert!(residual_review_matrix(&[first.clone(), first.clone()]).is_none());
        let mut invalid = first;
        invalid.likelihood = None;
        assert!(residual_review_matrix(&[invalid.clone()]).is_none());
        invalid.likelihood = Some(1);
        invalid.score = Some(25);
        assert!(residual_review_matrix(&[invalid]).is_none());
        assert!(residual_review_matrix(&[group(1, 1, u64::MAX)]).is_none());
    }
}
