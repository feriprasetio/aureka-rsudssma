//! Presentation-side quality read contract; server authorization remains authoritative.
use serde_json::Value;

fn valid_cursor(cursor: &str) -> bool {
    cursor.len() == 36
        && cursor != "00000000-0000-0000-0000-000000000000"
        && cursor.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
            }
        })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Scope {
    pub(crate) room_id: u64,
    pub(crate) year: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct Profile {
    pub(crate) code: String,
    pub(crate) title: String,
    pub(crate) unit: Option<String>,
    pub(crate) target: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Count {
    pub(crate) month: u64,
    pub(crate) grain: String,
    pub(crate) total: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct Report {
    pub(crate) month: u64,
    pub(crate) total: u64,
    pub(crate) period: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Projection {
    pub(crate) profiles: Vec<Profile>,
    pub(crate) has_more_profiles: bool,
    pub(crate) next_cursor: Option<String>,
    pub(crate) counts: Vec<Count>,
    pub(crate) reports: Vec<Report>,
}

fn page(value: &Value, scope: Scope) -> Option<&[Value]> {
    let returned = Scope {
        room_id: value["room_id"].as_u64()?,
        year: value["year"].as_u64()?,
    };
    if returned != scope {
        return None;
    }
    Some(value["items"].as_array()?.as_slice())
}

fn string(value: &Value) -> Option<String> {
    let field = value.as_str()?.trim();
    (!field.is_empty()).then(|| field.to_owned())
}

fn month(value: &Value) -> Option<u64> {
    value["month"].as_u64().filter(|n| (1..=12).contains(n))
}

fn scoped(value: &Value, scope: Scope) -> Option<()> {
    (value["room_id"].as_u64() == Some(scope.room_id)).then_some(())
}

impl Projection {
    pub(crate) fn decode_envelope(scope: Scope, value: &Value) -> Option<Self> {
        let returned = Scope {
            room_id: value["room_id"].as_u64()?,
            year: value["year"].as_u64()?,
        };
        if returned != scope
            || !(1..=9_007_199_254_740_991).contains(&scope.room_id)
            || !(2000..=2100).contains(&scope.year)
        {
            return None;
        }
        Self::decode(
            scope,
            &value["profiles"],
            &value["month_counts"],
            &value["reporting_status"],
        )
    }

    pub(crate) fn decode_requested_page(
        scope: Scope,
        value: &Value,
        after: Option<&str>,
        limit: usize,
    ) -> Option<Self> {
        if !(1..=100).contains(&limit) || after.is_some_and(|cursor| !valid_cursor(cursor)) {
            return None;
        }
        let projection = Self::decode_envelope(scope, value)?;
        let rows = value["profiles"]["items"].as_array()?;
        if rows.len() > limit
            || (projection.next_cursor.is_some() && rows.len() != limit)
            || after.is_some_and(|cursor| {
                rows.iter()
                    .any(|row| row["id"].as_str().is_none_or(|id| id <= cursor))
            })
        {
            return None;
        }
        Some(projection)
    }

    fn decode(scope: Scope, profiles: &Value, counts: &Value, reports: &Value) -> Option<Self> {
        let profile_rows = page(profiles, scope)?;
        let count_rows = page(counts, scope)?;
        let report_rows = page(reports, scope)?;
        if profile_rows.len() > 100 || count_rows.len() > 768 || report_rows.len() > 12 {
            return None;
        }
        let mut previous = None;
        for row in profile_rows {
            let id = row["id"].as_str()?;
            if !valid_cursor(id) || previous.is_some_and(|last: &str| last >= id) {
                return None;
            }
            previous = Some(id);
        }
        let next_cursor = match profiles.get("next_cursor")? {
            Value::Null => None,
            Value::String(cursor) if previous == Some(cursor.as_str()) => Some(cursor.clone()),
            _ => return None,
        };
        let has_more_profiles = next_cursor.is_some();
        let mut seen_counts = std::collections::BTreeSet::new();
        let mut seen_reports = std::collections::BTreeSet::new();
        Some(Self {
            profiles: profile_rows
                .iter()
                .map(|row| {
                    scoped(row, scope)?;
                    if row["profile_year"].as_u64() != Some(scope.year)
                        || row["status"] != "published"
                        || row["is_active"] != true
                    {
                        return None;
                    }
                    let target = match (&row["target_value"], string(&row["target_operator"])) {
                        (Value::Number(n), Some(op)) => Some(format!("{op} {n}")),
                        (Value::String(n), Some(op)) if !n.trim().is_empty() => {
                            Some(format!("{op} {n}"))
                        }
                        _ => None,
                    };
                    Some(Profile {
                        code: string(&row["code"])?,
                        title: string(&row["title"])?,
                        unit: string(&row["unit_of_measure"]),
                        target,
                    })
                })
                .collect::<Option<_>>()?,
            has_more_profiles,
            next_cursor,
            counts: count_rows
                .iter()
                .map(|row| {
                    scoped(row, scope)?;
                    let month = month(row)?;
                    let grain = string(&row["measurement_grain"])?;
                    if !seen_counts.insert((month, grain.clone())) {
                        return None;
                    }
                    Some(Count {
                        month,
                        grain,
                        total: row["total"].as_u64()?,
                    })
                })
                .collect::<Option<_>>()?,
            reports: report_rows
                .iter()
                .map(|row| {
                    scoped(row, scope)?;
                    let month = month(row)?;
                    if !seen_reports.insert(month) {
                        return None;
                    }
                    Some(Report {
                        month,
                        total: row["total"].as_u64()?,
                        period: string(&row["latest_period"]),
                    })
                })
                .collect::<Option<_>>()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ID: &str = "00000000-0000-4000-8000-000000000001";

    fn scope() -> Scope {
        Scope {
            room_id: 30,
            year: 2027,
        }
    }

    fn envelope() -> Value {
        json!({
            "room_id": 30, "year": 2027,
            "profiles": {"room_id": 30, "year": 2027, "next_cursor": ID, "items": [
                {"id": ID, "room_id": 30, "profile_year": 2027, "status": "published",
                 "is_active": true, "code": "TEST", "title": "Synthetic",
                 "unit_of_measure": "%", "target_operator": ">=", "target_value": 80}
            ]},
            "month_counts": {"room_id": 30, "year": 2027, "items": [
                {"room_id": 30, "month": 1, "measurement_grain": "monthly", "total": 0}
            ]},
            "reporting_status": {"room_id": 30, "year": 2027, "items": [
                {"room_id": 30, "month": 1, "total": 0, "latest_period": null}
            ]}
        })
    }

    #[test]
    fn valid_snapshot_preserves_zero_and_unknown() {
        let p = Projection::decode_envelope(scope(), &envelope()).unwrap();
        assert!(p.has_more_profiles);
        let profile = &p.profiles[0];
        assert_eq!(profile.code, "TEST");
        assert_eq!(profile.title, "Synthetic");
        assert_eq!(profile.unit.as_deref(), Some("%"));
        assert_eq!(profile.target.as_deref(), Some(">= 80"));
        assert_eq!(p.counts[0].month, 1);
        assert_eq!(p.counts[0].grain, "monthly");
        assert_eq!(p.counts[0].total, 0);
        assert_eq!(p.reports[0].month, 1);
        assert_eq!(p.reports[0].total, 0);
        assert_eq!(p.reports[0].period, None);
    }

    #[test]
    fn rejects_wrong_scope_and_malformed_pagination() {
        let mut v = envelope();
        v["profiles"]["items"][0]["room_id"] = json!(31);
        assert!(Projection::decode_envelope(scope(), &v).is_none());
        v = envelope();
        v["profiles"]["next_cursor"] = json!("invalid");
        assert!(Projection::decode_envelope(scope(), &v).is_none());
        v = envelope();
        let row = v["profiles"]["items"][0].clone();
        v["profiles"]["items"] = json!([row.clone(), row]);
        assert!(Projection::decode_envelope(scope(), &v).is_none());
        v = envelope();
        v["reporting_status"]["year"] = json!(2026);
        assert!(Projection::decode_envelope(scope(), &v).is_none());
    }

    #[test]
    fn requested_page_rejects_replayed_cursor_and_enforces_limit() {
        let mut v = envelope();
        assert!(Projection::decode_requested_page(scope(), &v, None, 1).is_some());
        assert!(Projection::decode_requested_page(scope(), &v, Some(ID), 1).is_none());
        assert!(Projection::decode_requested_page(scope(), &v, Some("bad"), 1).is_none());
        assert!(Projection::decode_requested_page(scope(), &v, None, 2).is_none());
        let next = "00000000-0000-4000-8000-000000000002";
        v["profiles"]["items"][0]["id"] = json!(next);
        v["profiles"]["next_cursor"] = Value::Null;
        let page = Projection::decode_requested_page(scope(), &v, Some(ID), 1).unwrap();
        assert_eq!(page.next_cursor, None);
        let row = v["profiles"]["items"][0].clone();
        v["profiles"]["items"] = json!([row, {
            "id": "00000000-0000-4000-8000-000000000003",
            "room_id": 30, "profile_year": 2027, "status": "published",
            "is_active": true, "code": "NEXT", "title": "Synthetic"
        }]);
        assert!(Projection::decode_requested_page(scope(), &v, Some(ID), 1).is_none());
    }

    #[test]
    fn empty_snapshot_requires_explicit_end_of_page() {
        let mut v = envelope();
        v["profiles"]["items"] = json!([]);
        assert!(Projection::decode_envelope(scope(), &v).is_none());
        v["profiles"]["next_cursor"] = Value::Null;
        v["month_counts"]["items"] = json!([]);
        v["reporting_status"]["items"] = json!([]);
        let p = Projection::decode_envelope(scope(), &v).unwrap();
        assert!(p.profiles.is_empty() && p.counts.is_empty() && p.reports.is_empty());
        assert!(!p.has_more_profiles);
    }

    #[test]
    fn rejects_duplicate_counts_invalid_month_and_oversized_page() {
        let mut v = envelope();
        let row = v["month_counts"]["items"][0].clone();
        v["month_counts"]["items"] = json!([row.clone(), row]);
        assert!(Projection::decode_envelope(scope(), &v).is_none());
        v = envelope();
        v["reporting_status"]["items"][0]["month"] = json!(13);
        assert!(Projection::decode_envelope(scope(), &v).is_none());
        v = envelope();
        v["profiles"]["items"] = Value::Array(vec![Value::Null; 101]);
        assert!(Projection::decode_envelope(scope(), &v).is_none());
    }
}
