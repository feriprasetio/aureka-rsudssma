//! Explicit public-only projections of the pinned feed contract.
//! No source reader, credentials, identity, publication authorization or HTTP route.
use crate::publication::{
    IndicatorResult, PublicCount, PublicationError, build_public_inm, safe_partition,
};
use serde_json::{Map, Value, json};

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
    fn periods_are_strictly_closed_and_deduplicated() {
        assert_eq!(
            closed_candidate_periods(&json!(["2026-12", "2026-11", "2026-11"]), "2026-12"),
            Ok(vec!["2026-11".into()])
        );
        assert!(closed_candidate_periods(&json!(["2026-13"]), "2026-12").is_err());
    }
}
