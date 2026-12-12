//! Source PMKP report validation. No network or database access.
use serde_json::Value;

pub const CRON: &str = "5 17 * * *";
pub const FIELDS: [&str; 12] = [
    "active_published_profiles",
    "active_spm_profiles",
    "spm_with_validated_measurements",
    "reviewed_rooms",
    "validated_rooms",
    "on_time_validated_rooms",
    "risk_register_entries",
    "high_or_very_high_risk_entries",
    "overdue_unclosed_mitigations",
    "overdue_unclosed_fmea",
    "overdue_open_actions",
    "incident_records_in_period",
];

pub fn delivery(cron: &str, scheduled: f64, now: u64) -> Option<i64> {
    if cron != CRON
        || !scheduled.is_finite()
        || scheduled.fract() != 0.0
        || !(946_684_800_000.0..4_102_444_800_000.0).contains(&scheduled)
    {
        return None;
    }
    let at = scheduled as u64;
    if at > now.saturating_add(60_000) || now.saturating_sub(at) > 86_400_000 {
        return None;
    }
    if at % 86_400_000 != 61_500_000 {
        return None;
    }
    i64::try_from(at).ok()
}

pub fn valid_counts(report: &Value) -> bool {
    let Some(counts) = report.as_object() else {
        return false;
    };
    counts.len() == FIELDS.len()
        && FIELDS.iter().all(|field| {
            counts
                .get(*field)
                .and_then(Value::as_u64)
                .is_some_and(|count| count <= 9_007_199_254_740_991)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn delivery_rejects_bad_cron_future_stale_and_fractional_times() {
        let at = 20_817_u64 * 86_400_000 + 61_500_000;
        assert_eq!(delivery(CRON, at as f64, at), Some(at as i64));
        assert!(delivery(CRON, at as f64, at - 60_001).is_none());
        assert!(delivery(CRON, at as f64, at + 86_400_001).is_none());
        assert!(delivery(CRON, at as f64 + 1.0, at).is_none());
        assert!(delivery(CRON, at as f64 + 0.5, at).is_none());
        assert!(delivery(CRON, f64::NAN, at).is_none());
        assert!(delivery("* * * * *", at as f64, at).is_none());
    }

    #[test]
    fn counts_require_every_exact_source_metric_and_no_invalid_values() {
        let mut report = serde_json::Map::new();
        for key in FIELDS {
            report.insert(key.into(), json!(0));
        }
        let mut report = Value::Object(report);
        assert!(valid_counts(&report));
        for invalid in [
            json!(-1),
            json!(0.5),
            json!("1"),
            json!(9_007_199_254_740_992_u64),
        ] {
            report[FIELDS[0]] = invalid;
            assert!(!valid_counts(&report));
        }
        report[FIELDS[0]] = json!(1);
        report["unexpected"] = json!(1);
        assert!(!valid_counts(&report));
        report.as_object_mut().unwrap().remove("unexpected");
        report.as_object_mut().unwrap().remove(FIELDS[1]);
        assert!(!valid_counts(&report));
    }
}
