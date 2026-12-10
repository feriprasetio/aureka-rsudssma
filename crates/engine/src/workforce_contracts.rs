//! Source-defined integrity checks for already-authorized training and linked records.
use regex::Regex;
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};

fn id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty())
}
fn count(v: &Value) -> Option<u64> {
    let n = v.as_f64()?;
    (n.fract() == 0.0 && (0.0..=9_007_199_254_740_991.0).contains(&n)).then_some(n as u64)
}
fn uuid(v: &Value) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    v.as_str().is_some_and(|s| {
        RE.get_or_init(|| {
            Regex::new(r"(?i)^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")
                .unwrap()
        })
        .is_match(s)
    })
}
pub fn training_detail(event: &str, participants: &Value, certificates: &Value) -> bool {
    if event.is_empty() {
        return false;
    }
    let (Some(participants), Some(certificates)) =
        (participants.as_array(), certificates.as_array())
    else {
        return false;
    };
    let mut ids = BTreeSet::new();
    let mut cert_ids = BTreeSet::new();
    let mut issued = BTreeSet::new();
    participants.iter().all(|p| {
        p.is_object()
            && p["event_id"].as_str() == Some(event)
            && id(&p["id"]).is_some_and(|s| ids.insert(s))
    }) && certificates.iter().all(|c| {
        c.is_object()
            && c["event_id"].as_str() == Some(event)
            && id(&c["id"]).is_some_and(|s| cert_ids.insert(s))
            && id(&c["participant_id"]).is_some_and(|s| issued.insert(s))
            && c.get("revoked_at").is_some_and(Value::is_null)
    })
}
pub fn training_snapshot(v: &Value, event: &str, participant: &str) -> bool {
    let d = &v["data"];
    v.is_object()
        && v["kind"] == "in_house_training"
        && v["layout"].is_object()
        && d.is_object()
        && d["event"].is_object()
        && d["participant"].is_object()
        && v["event_id"].as_str() == Some(event)
        && v["participant_id"].as_str() == Some(participant)
        && d["event"]["id"].as_str() == Some(event)
        && d["participant"]["id"].as_str() == Some(participant)
        && d["participant"]["event_id"].as_str() == Some(event)
}
pub fn orientation_snapshot(v: &Value, event: &str, participant: &str) -> bool {
    let d = &v["data"];
    v.is_object()
        && v["kind"] == "student_orientation"
        && v["layout"].is_object()
        && d.is_object()
        && d["saved"].is_object()
        && v["event_id"].as_str() == Some(event)
        && v["participant_id"].as_str() == Some(participant)
        && d["saved"]["id"].as_str() == Some(participant)
        && d["saved"]["event_id"].as_str() == Some(event)
        && d["name"].is_string()
}
pub fn staff_education(v: &Value, staff_id: &str) -> bool {
    v.is_object()
        && v["staff_id"].as_str() == Some(staff_id)
        && v["rows"].as_array().is_some_and(|rows| {
            rows.iter().all(|r| {
                r.is_object()
                    && uuid(&r["participant_id"])
                    && uuid(&r["event_id"])
                    && ["title", "event_type", "participant_status"]
                        .iter()
                        .all(|k| r[*k].is_string())
                    && r.get("start_at")
                        .is_some_and(|s| s.is_null() || s.is_string())
                    && count(&r["present_sessions"])
                        .zip(count(&r["recorded_sessions"]))
                        .is_some_and(|(p, n)| p <= n)
                    && count(&r["valid_certificates"]).is_some()
            })
        })
}
pub const SOURCE_KINDS: [&str; 13] = [
    "indicator",
    "incident",
    "investigation",
    "risk",
    "fmea",
    "mitigation",
    "pathway",
    "clinical_audit",
    "priority",
    "annual_activity",
    "meeting",
    "education",
    "sop",
];
fn source(v: &Value) -> bool {
    v.is_object()
        && uuid(&v["source_id"])
        && v["label"].is_string()
        && v.get("source_status")
            .is_some_and(|s| s.is_null() || s.is_string())
        && v.get("room_id")
            .is_some_and(|r| r.is_null() || count(r).is_some_and(|n| n > 0))
}
pub fn sources(v: &Value) -> bool {
    let mut seen = BTreeSet::new();
    v.as_array().is_some_and(|a| {
        a.iter()
            .all(|r| source(r) && seen.insert(r["source_id"].as_str().unwrap_or_default()))
    })
}
pub fn links(v: &Value) -> bool {
    let mut seen = BTreeSet::new();
    v.as_array().is_some_and(|a| {
        a.iter().all(|r| {
            source(r)
                && r["linked_at"].is_string()
                && r["source_kind"].as_str().is_some_and(|k| {
                    SOURCE_KINDS.contains(&k)
                        && seen.insert((k, r["source_id"].as_str().unwrap_or_default()))
                })
        })
    })
}
