//! Validate the bounded deterministic Neon report contract. No network or auth.
use serde_json::{Value, json};

pub const PATH: &str = "/api/v1/nara/pmkp-summary";
pub fn fields(topic: &str) -> Option<&'static [&'static str]> {
    match topic {
        "overview" => Some(&[
            "active_published_profiles",
            "active_spm_profiles",
            "reviewed_rooms",
            "risk_register_entries",
            "overdue_open_actions",
        ]),
        "quality" => Some(&[
            "active_published_profiles",
            "active_spm_profiles",
            "spm_with_validated_measurements",
            "reviewed_rooms",
            "validated_rooms",
            "on_time_validated_rooms",
        ]),
        "risk" => Some(&[
            "risk_register_entries",
            "high_or_very_high_risk_entries",
            "overdue_unclosed_mitigations",
            "overdue_unclosed_fmea",
            "overdue_open_actions",
        ]),
        _ => None,
    }
}

/// Project the existing database privacy-banded view into the same wire contract.
/// Never accept raw numeric counts, missing bands, or arbitrary topic names.
pub fn from_banded_report(topic: &str, period: &str, report: &Value) -> Option<Value> {
    let mut counts = serde_json::Map::new();
    let report = report.as_object()?;
    for field in fields(topic)? {
        counts.insert((*field).to_owned(), report.get(*field)?.clone());
    }
    validate(
        topic,
        &json!({
            "mode": "deterministic",
            "model": "aureka-rule-engine-v1",
            "topic": topic,
            "period": period,
            "counts": counts
        }),
    )
}

/// Reconstruct a response only from allowed fields. Never relay upstream free text.
pub fn validate(topic: &str, input: &Value) -> Option<Value> {
    let fields = fields(topic)?;
    if input["mode"] != "deterministic"
        || input["model"] != "aureka-rule-engine-v1"
        || input["topic"] != topic
    {
        return None;
    }
    let period = input["period"].as_str()?;
    let bytes = period.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || &bytes[8..] != b"01"
        || !(2000..=2099).contains(&period[..4].parse::<u32>().ok()?)
        || !(1..=12).contains(&period[5..7].parse::<u32>().ok()?)
    {
        return None;
    }
    let raw = input["counts"].as_object()?;
    if raw.len() != fields.len() {
        return None;
    }
    let mut counts = serde_json::Map::new();
    for field in fields {
        let band = raw.get(*field)?.as_str()?;
        if !matches!(band, "not shared" | "10-49" | "50-99" | "100-499" | "500+") {
            return None;
        }
        counts.insert((*field).to_owned(), json!(band));
    }
    Some(json!({
        "mode": "deterministic",
        "model": "aureka-rule-engine-v1",
        "topic": topic,
        "period": period,
        "counts": counts,
        "note": "Rentang bukan angka persis. Nilai not shared bukan nol. Jumlah entri bukan capaian indikator."
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Value {
        let mut counts = serde_json::Map::new();
        for field in fields("overview").unwrap() {
            counts.insert((*field).to_owned(), json!("10-49"));
        }
        json!({"mode":"deterministic","model":"aureka-rule-engine-v1","topic":"overview","period":"2026-11-01","counts":counts,"answer":"synthetic upstream narrative"})
    }

    #[test]
    fn database_projection_preserves_contract_and_suppresses_other_fields() {
        for topic in ["overview", "quality", "risk"] {
            let mut report = serde_json::Map::new();
            for field in fields(topic).unwrap() {
                report.insert((*field).to_owned(), json!("not shared"));
            }
            report.insert("incident_records_in_period".into(), json!(17));
            let mut report = Value::Object(report);
            let actual = from_banded_report(topic, "2026-11-01", &report).unwrap();
            assert_eq!(
                actual["counts"].as_object().unwrap().len(),
                fields(topic).unwrap().len()
            );
            assert!(actual["counts"].get("incident_records_in_period").is_none());
            assert!(actual.get("answer").is_none());
            let key = fields(topic).unwrap()[0];
            report[key] = json!(12);
            assert!(from_banded_report(topic, "2026-11-01", &report).is_none());
            report[key] = json!("10-49");
            assert!(from_banded_report(topic, "2026-00-01", &report).is_none());
            report.as_object_mut().unwrap().remove(key);
            assert!(from_banded_report(topic, "2026-11-01", &report).is_none());
        }
        assert!(from_banded_report("unknown", "2026-11-01", &json!({})).is_none());
    }

    #[test]
    fn exact_bands_only_and_no_upstream_narrative() {
        let response = validate("overview", &example()).unwrap();
        assert!(response.get("answer").is_none());
        assert_eq!(response["counts"]["reviewed_rooms"], "10-49");
        assert!(validate("other", &example()).is_none());
        let mut wrong = example();
        wrong["counts"]["reviewed_rooms"] = json!(13);
        assert!(validate("overview", &wrong).is_none());
        let mut wrong = example();
        wrong["counts"]["incident_records_in_period"] = json!("10-49");
        assert!(validate("overview", &wrong).is_none());
        let mut wrong = example();
        wrong["period"] = json!("2026-99-01");
        assert!(validate("overview", &wrong).is_none());
    }
}
