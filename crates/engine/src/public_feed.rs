//! Explicit public-only projections of the pinned feed contract.
//! No source reader, credentials, identity, publication authorization or HTTP route.
use crate::publication::{
    IndicatorResult, PublicCount, PublicationError, build_public_inm, safe_partition,
};
use serde_json::{Map, Value, json};

/// Same incident types as the incident register. Unknown master values fail closed.
pub const INCIDENT_TYPES: [&str; 5] = ["KPC", "KNC", "KTC", "KTD", "Sentinel"];

/// Withhold the whole chart unless the safe canonical partition covers the
/// entire source population. Never expose arbitrary source fields.
pub fn complete_incident_partition(rows: &Value, total: f64) -> Option<Value> {
    let rows = rows.as_array()?;
    if rows.len() != INCIDENT_TYPES.len()
        || !total.is_finite()
        || total <= 0.0
        || total.fract() != 0.0
        || total > 9_007_199_254_740_991.0
    {
        return None;
    }
    let parsed: Option<Vec<PublicCount>> = rows
        .iter()
        .map(|row| {
            let label = row["label"].as_str()?;
            if !INCIDENT_TYPES.contains(&label) {
                return None;
            }
            Some(PublicCount {
                label: label.to_owned(),
                count: row["count"].as_f64()?,
            })
        })
        .collect();
    let counts = safe_partition(&parsed?);
    if counts.len() != INCIDENT_TYPES.len()
        || counts.iter().map(|row| row.count).sum::<f64>() != total
    {
        return None;
    }
    Some(json!(counts))
}

/// An approved snapshot reader must enforce publication status and scope before
/// calling this projection. Empty or incomplete partitions are unavailable.
pub fn incident_chart_counts(value: &Value) -> Option<[u64; 5]> {
    let projected = public_aggregate(value, Domain::Safety)?;
    let rows = projected["payload"]["classifications"].as_array()?;
    if rows.len() != INCIDENT_TYPES.len() {
        return None;
    }
    let mut counts = [0; 5];
    for (index, kind) in INCIDENT_TYPES.iter().enumerate() {
        let row = rows
            .iter()
            .find(|row| row["label"].as_str() == Some(*kind))?;
        counts[index] = row["count"].as_f64()? as u64;
    }
    Some(counts)
}

/// Contract for a complete, approved five-by-five matrix snapshot. It accepts
/// no raw records, unscored defaults, or inferred coordinates. Matrix version
/// and assessment basis must be approved by the publisher, not by the browser.
pub fn risk_chart_counts(value: &Value) -> Option<[[u64; 5]; 5]> {
    if value["schema_version"].as_u64()? != 1
        || value["matrix_version"].as_str()? != "aureka-catalog-5x5-v1"
        || !matches!(value["basis"].as_str()?, "inherent" | "residual")
        || !year(value["period"].as_str()?)
    {
        return None;
    }
    let date = value["as_of"].as_str()?;
    if !calendar_date(date) {
        return None;
    }
    let rows = value["cells"].as_array()?;
    if rows.len() != 25 {
        return None;
    }
    let mut counts = [[0; 5]; 5];
    let mut seen = [[false; 5]; 5];
    for row in rows {
        let l = row["likelihood"].as_u64()?;
        let i = row["impact"].as_u64()?;
        if !(1..=5).contains(&l) || !(1..=5).contains(&i) {
            return None;
        }
        let (r, c) = ((l - 1) as usize, (i - 1) as usize);
        let count = row["count"].as_u64()?;
        if seen[r][c] || (1..5).contains(&count) || count > 9_007_199_254_740_991 {
            return None;
        }
        counts[r][c] = count;
        seen[r][c] = true;
    }
    counts.iter().flatten().any(|n| *n > 0).then_some(counts)
}

/// Whitelist only the chart fields from the already-published domain snapshots.
/// The caller must have established publication approval, retention and privacy
/// across related snapshots. Do not call on raw source rows or draft snapshots.
pub fn public_visual_snapshot(published: &Value) -> Value {
    let safety = &published["safety"];
    let risk = &published["risk"]["payload"]["matrix"];
    let safety = incident_chart_counts(safety).map(|counts| {
        json!({"period":safety["period"],"payload":{"classifications":
            INCIDENT_TYPES.into_iter().zip(counts).map(|(label,count)| json!({"label":label,"count":count})).collect::<Vec<_>>()
        }})
    });
    let risk_counts = risk_chart_counts(risk)
        .filter(|_| published["risk"]["period"].as_str() == risk["period"].as_str());
    let risk = risk_counts.map(|counts| {
        let cells: Vec<_> = counts
            .into_iter()
            .enumerate()
            .flat_map(|(l, row)| {
                row.into_iter()
                    .enumerate()
                    .map(move |(i, count)| json!({"likelihood":l+1,"impact":i+1,"count":count}))
            })
            .collect();
        json!({"schema_version":1,"matrix_version":"aureka-catalog-5x5-v1",
            "basis":risk["basis"],"as_of":risk["as_of"],"period":risk["period"],"cells":cells})
    });
    json!({"safety":safety,"risk":risk})
}

/// Validate the exact static artifact shape using the same projection as the
/// publisher. Additional fields, suppressed partitions or partial charts fail.
/// The publication decision and cross-snapshot privacy review happen upstream.
pub fn validate_public_visual_artifact(artifact: &Value) -> Option<Value> {
    let canonical = public_visual_snapshot(&json!({
        "safety": artifact["safety"],
        "risk": {"period": artifact["risk"]["period"], "payload": {"matrix": artifact["risk"]}},
    }));
    (&canonical == artifact).then_some(canonical)
}

#[derive(Clone, Copy, Debug)]
pub enum Domain {
    Safety,
    Risk,
}

fn year(s: &str) -> bool {
    s.len() == 4 && s.starts_with("20") && s.bytes().all(|b| b.is_ascii_digit())
}

fn month(s: &str) -> bool {
    s.len() == 7
        && s.get(..4).is_some_and(year)
        && s.as_bytes().get(4) == Some(&b'-')
        && s.get(5..).is_some_and(|m| {
            matches!(
                m,
                "01" | "02" | "03" | "04" | "05" | "06" | "07" | "08" | "09" | "10" | "11" | "12"
            )
        })
}

fn calendar_date(date: &str) -> bool {
    if date.len() != 10
        || !date.get(..7).is_some_and(month)
        || date.as_bytes().get(7) != Some(&b'-')
        || !date
            .get(8..)
            .is_some_and(|day| day.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    let (Some(y), Some(m), Some(d)) = (
        date.get(..4).and_then(|s| s.parse::<u32>().ok()),
        date.get(5..7).and_then(|s| s.parse::<u32>().ok()),
        date.get(8..).and_then(|s| s.parse::<u32>().ok()),
    ) else {
        return false;
    };
    let max = match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    (1..=max).contains(&d)
}

fn risk_period(s: &str) -> bool {
    let Some((date, trend)) = s
        .strip_prefix("Posisi ")
        .and_then(|s| s.split_once(" / tren "))
    else {
        return false;
    };
    date.len() == 10
        && date.get(..4).is_some_and(year)
        && date.as_bytes().get(4) == Some(&b'-')
        && date.as_bytes().get(7) == Some(&b'-')
        && date
            .get(5..7)
            .is_some_and(|s| s.bytes().all(|b| b.is_ascii_digit()))
        && date
            .get(8..)
            .is_some_and(|s| s.bytes().all(|b| b.is_ascii_digit()))
        && year(trend)
}

fn allowed_label(key: &str, label: &str) -> bool {
    match key {
        "monthly" => month(label),
        "classifications" => matches!(label, "KPC" | "KNC" | "KTC" | "KTD" | "Sentinel"),
        "actions" => matches!(label, "Terbuka" | "Ditutup"),
        "levels" => matches!(
            label,
            "Sangat Rendah" | "Rendah" | "Sedang" | "Tinggi" | "Sangat Tinggi"
        ),
        "controls" => matches!(label, "Terkendali/diterima" | "Belum terkendali"),
        _ => false,
    }
}

/// Return only whitelisted period, partition names, labels and counts.
/// Discard an entire unsafe partition, not just its sensitive cell.
pub fn public_aggregate(value: &Value, domain: Domain) -> Option<Value> {
    let period = value.get("period")?.as_str()?;
    let source = value.get("payload")?.as_object()?;
    let keys = match domain {
        Domain::Safety if year(period) => ["classifications", "monthly", "actions"],
        Domain::Risk if risk_period(period) => ["levels", "controls", "monthly"],
        _ => return None,
    };
    let mut payload = Map::new();
    for key in keys {
        let Some(rows) = source
            .get(key)
            .and_then(Value::as_array)
            .filter(|a| a.len() <= 12)
        else {
            continue;
        };
        let parsed: Option<Vec<PublicCount>> = rows
            .iter()
            .map(|r| {
                let label = r.get("label")?.as_str()?;
                if !allowed_label(key, label) {
                    return None;
                }
                Some(PublicCount {
                    label: label.to_owned(),
                    count: r.get("count")?.as_f64()?,
                })
            })
            .collect();
        if let Some(rows) = parsed {
            let safe = safe_partition(&rows);
            if !safe.is_empty() {
                payload.insert(key.to_owned(), json!(safe));
            }
        }
    }
    (!payload.is_empty()).then(|| json!({"period":period,"payload":payload}))
}

/// Final INM feed projection: removes profile-code provenance and exposes at
/// most six same-unit months. Caller must authorize publication independently.
pub fn public_inm(
    results: &[IndicatorResult],
    year: i32,
    month: i32,
) -> Result<Value, PublicationError> {
    let current = build_public_inm(results, year, month)?;
    let period = format!("{year}-{month:02}");
    let previous: Vec<_> = ((month - 5).max(1)..=month)
        .filter_map(|m| build_public_inm(results, year, m).ok())
        .collect();
    let indicators: Vec<_> = current
        .indicators
        .iter()
        .map(|i| {
            let trend: Vec<_> = previous
                .iter()
                .flat_map(|p| &p.indicators)
                .filter(|p| p.code == i.code && p.unit == i.unit)
                .map(|p| json!({"period":p.period,"actual":p.actual,"target":p.target}))
                .collect();
            json!({
                "code":i.code,"title":i.title,"actual":i.actual,"target":i.target,
                "operator":i.operator,"unit":i.unit,"period":i.period,
                "numerator":i.numerator,"denominator":i.denominator,"status":i.status,
                "source":format!("Indikator Mutu tervalidasi · {period}"),"trend":trend
            })
        })
        .collect();
    Ok(json!({"period":period,"payload":{"indicators":indicators}}))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidPeriods;

/// The current month must be obtained from a trusted server clock in
/// Asia/Pontianak. This pure function deliberately takes that month explicitly.
pub fn closed_candidate_periods(
    value: &Value,
    current: &str,
) -> Result<Vec<String>, InvalidPeriods> {
    if !month(current) {
        return Err(InvalidPeriods);
    }
    let periods = value
        .as_array()
        .filter(|a| a.len() <= 3)
        .ok_or(InvalidPeriods)?;
    let mut output = Vec::new();
    for p in periods {
        let p = p.as_str().filter(|s| month(s)).ok_or(InvalidPeriods)?;
        if p < current {
            output.push(p.to_owned());
        }
    }
    output.sort_unstable_by(|a, b| b.cmp(a));
    output.dedup();
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_unapproved_fields_or_small_cells_escape() {
        let input = json!({"period":"2026","payload":{
            "classifications":[{"label":"KTD","count":4},{"label":"KNC","count":20}],
            "actions":[{"label":"Ditutup","count":9,"patient_name":"synthetic"}],
            "private":[{"label":"KTD","count":10}]
        }});
        assert_eq!(
            public_aggregate(&input, Domain::Safety),
            Some(json!({"period":"2026","payload":{"actions":[{"label":"Ditutup","count":9.0}]}}))
        );
    }

    #[test]
    fn visual_counts_require_complete_safe_partitions() {
        let feed = json!({"period":"2026","payload":{"classifications":
            INCIDENT_TYPES.iter().map(|label| json!({"label":label,"count":5})).collect::<Vec<_>>()
        }});
        assert_eq!(incident_chart_counts(&feed), Some([5; 5]));
        let mut unsafe_feed = feed.clone();
        unsafe_feed["payload"]["classifications"][0]["count"] = json!(1);
        assert_eq!(incident_chart_counts(&unsafe_feed), None);
        assert_eq!(incident_chart_counts(&Value::Null), None);
        assert_eq!(
            public_visual_snapshot(&Value::Null),
            json!({"safety":null,"risk":null})
        );
        let mut risk = json!({"schema_version":1,"matrix_version":"aureka-catalog-5x5-v1",
            "basis":"inherent","as_of":"2026-12-01","period":"2026","cells":
            (1..=5).flat_map(|l| (1..=5).map(move |i| json!({"likelihood":l,"impact":i,"count":5}))).collect::<Vec<_>>()
        });
        assert_eq!(risk_chart_counts(&risk), Some([[5; 5]; 5]));
        let exported = public_visual_snapshot(&json!({
            "safety":feed,"risk":{"period":"2026","payload":{"matrix":risk,"private":"must not export"}}
        }));
        assert_eq!(incident_chart_counts(&exported["safety"]), Some([5; 5]));
        assert_eq!(risk_chart_counts(&exported["risk"]), Some([[5; 5]; 5]));
        assert!(exported["risk"].get("private").is_none());
        assert_eq!(
            validate_public_visual_artifact(&exported),
            Some(exported.clone())
        );
        let mut unexpected = exported.clone();
        unexpected["safety"]["payload"]["classifications"][0]["private"] = json!("synthetic");
        assert_eq!(validate_public_visual_artifact(&unexpected), None);
        let mut suppressed = exported.clone();
        suppressed["risk"]["cells"][0]["count"] = json!(4);
        assert_eq!(validate_public_visual_artifact(&suppressed), None);
        assert_eq!(
            validate_public_visual_artifact(&json!({"safety":null,"risk":null})),
            Some(json!({"safety":null,"risk":null}))
        );
        assert_eq!(validate_public_visual_artifact(&json!({})), None);
        risk["cells"][0]["count"] = json!(2);
        assert_eq!(risk_chart_counts(&risk), None);
        risk["cells"][0]["count"] = Value::Null;
        assert_eq!(risk_chart_counts(&risk), None);
        assert_eq!(risk_chart_counts(&Value::Null), None);
    }

    #[test]
    fn complete_source_partition_and_calendar_validation() {
        let rows = json!(
            INCIDENT_TYPES
                .iter()
                .map(|label| json!({"label":label,"count":5,"private":"not exported"}))
                .collect::<Vec<_>>()
        );
        let projected = complete_incident_partition(&rows, 25.0).unwrap();
        assert!(projected[0].get("private").is_none());
        assert!(complete_incident_partition(&rows, 26.0).is_none());
        assert!(complete_incident_partition(&rows, 0.0).is_none());
        let mut small = rows.clone();
        small[0]["count"] = json!(1);
        assert!(complete_incident_partition(&small, 21.0).is_none());
        small[0]["count"] = json!(5);
        small[0]["label"] = json!("unknown");
        assert!(complete_incident_partition(&small, 25.0).is_none());
        for date in ["2026-02-29", "2026-04-31", "2026-01-00", "2026-01-+1"] {
            assert!(!calendar_date(date), "{date}");
        }
        assert!(calendar_date("2028-02-29"));
        assert!(calendar_date("2026-12-31"));
    }

    #[test]
    fn periods_are_strictly_closed_and_deduplicated() {
        assert_eq!(
            closed_candidate_periods(&json!(["2026-12", "2026-11", "2026-11"]), "2026-12"),
            Ok(vec!["2026-11".into()])
        );
        assert!(closed_candidate_periods(&json!(["2026-13"]), "2026-12").is_err());
    }
}
