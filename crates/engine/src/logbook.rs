//! Technical preview of scoped logbook evidence. Never grants permission or writes records.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Evidence {
    pub status: String,
    pub archived: bool,
    pub review_required: Option<bool>,
    pub has_record_date: bool,
    pub active_room: bool,
    pub response_pending: bool,
    pub profile_mismatch: bool,
    pub source_warning: bool,
    pub has_response_evidence: bool,
    pub verified_provider_day: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EvidenceBatch {
    pub year: i32,
    pub room_id: Option<i64>,
    pub records: Vec<Evidence>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StateCount {
    pub state: String,
    pub count: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Preview {
    pub year: i32,
    pub room_id: Option<i64>,
    pub total: usize,
    pub eligible: usize,
    pub validated: usize,
    pub states: Vec<StateCount>,
}

fn classify(row: &Evidence) -> Option<&'static str> {
    if row.archived || row.status == "archived" {
        return None;
    }
    let state = if row.status == "validated" {
        "validated"
    } else if row.status != "ready" {
        "not_ready"
    } else if row.review_required != Some(false) {
        "record_review_required"
    } else if !row.has_record_date {
        "missing_record_date"
    } else if !row.active_room {
        "inactive_room"
    } else if row.response_pending {
        "response_pending"
    } else if row.profile_mismatch {
        "profile_mismatch"
    } else if row.source_warning {
        "source_warning"
    } else if !row.has_response_evidence && !row.verified_provider_day {
        "missing_response_evidence"
    } else {
        "eligible"
    };
    Some(state)
}

/// Count in lexical state order, omitting empty states as in the source.
pub fn preview_evidence(input: &EvidenceBatch) -> Preview {
    let mut counts = BTreeMap::<&str, usize>::new();
    for row in &input.records {
        if let Some(state) = classify(row) {
            *counts.entry(state).or_default() += 1;
        }
    }
    Preview {
        year: input.year,
        room_id: input.room_id,
        total: counts.values().sum(),
        eligible: counts.get("eligible").copied().unwrap_or(0),
        validated: counts.get("validated").copied().unwrap_or(0),
        states: counts
            .into_iter()
            .map(|(state, count)| StateCount {
                state: state.to_owned(),
                count,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_batch_retains_scope() {
        let preview = preview_evidence(&EvidenceBatch {
            year: 2026,
            room_id: Some(2),
            records: Vec::new(),
        });
        assert_eq!(preview.year, 2026);
        assert_eq!(preview.room_id, Some(2));
        assert_eq!(preview.total, 0);
        assert!(preview.states.is_empty());
    }
}
