//! Bounded synthetic calculation contract shared by HTTP and local WASM preview.
//! No persistence or authorization. Never use to process actual clinical records.
use crate::{clinical_pathway, incident_grading, logbook, patient_analytics, realcost, spm};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

pub const MAX_BODY: usize = 512 * 1024;
const MAX_ROWS: usize = 2048;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    Invalid,
    TooLarge,
    Unknown,
}

fn keys(value: &Value, allowed: &[&str]) -> Result<(), Failure> {
    if value
        .as_object()
        .is_some_and(|o| o.keys().all(|k| allowed.contains(&k.as_str())))
    {
        Ok(())
    } else {
        Err(Failure::Invalid)
    }
}

fn rows(value: &Value, allowed: &[&str]) -> Result<(), Failure> {
    let rows = value.as_array().ok_or(Failure::Invalid)?;
    if rows.len() > MAX_ROWS {
        return Err(Failure::TooLarge);
    }
    for row in rows {
        keys(row, allowed)?;
    }
    Ok(())
}

// Bound numeric magnitudes and string sizes before calculation. The schema below
// rejects extra object keys; enum-like strings are validated separately.
fn bounded(v: &Value, depth: usize) -> bool {
    if depth > 12 {
        return false;
    }
    match v {
        Value::Number(n) => n.as_f64().is_some_and(|v| v.is_finite() && v.abs() <= 1e12),
        Value::String(s) => s.len() <= 64,
        Value::Array(a) => a.len() <= MAX_ROWS && a.iter().all(|v| bounded(v, depth + 1)),
        Value::Object(o) => o.len() <= 32 && o.values().all(|v| bounded(v, depth + 1)),
        _ => true,
    }
}

fn decode<T: DeserializeOwned>(value: Value) -> Result<T, Failure> {
    serde_json::from_value(value).map_err(|_| Failure::Invalid)
}

fn output<T: serde::Serialize>(value: T) -> Result<Value, Failure> {
    serde_json::to_value(value).map_err(|_| Failure::Invalid)
}

fn one_of(value: &Value, allowed: &[&str]) -> bool {
    value.as_str().is_some_and(|s| allowed.contains(&s))
}

pub fn evaluate(kind: &str, value: Value) -> Result<Value, Failure> {
    if !bounded(&value, 0) {
        return Err(Failure::Invalid);
    }
    match kind {
        "sum" => {
            keys(&value, &["values"])?;
            let values: Vec<f64> = decode(value["values"].clone())?;
            output(json!({"sum":crate::ordered_sum(&values)}))
        }
        "clinical-pathway" => {
            keys(
                &value,
                &[
                    "ppaServiceObservations",
                    "requiredComponents",
                    "patientEpisodes",
                ],
            )?;
            for (name, fields) in [
                (
                    "ppaServiceObservations",
                    &["status", "exclusionValidated"][..],
                ),
                (
                    "requiredComponents",
                    &[
                        "required",
                        "status",
                        "validated",
                        "clinicallyExcluded",
                        "exclusionValidated",
                    ][..],
                ),
                ("patientEpisodes", &["eligibility", "compliance"][..]),
            ] {
                if let Some(v) = value.get(name) {
                    rows(v, fields)?;
                }
            }
            output(clinical_pathway::calculate(&decode(value)?))
        }
        "incident-grading" => {
            keys(&value, &["A7", "D4", "D7"])?;
            if !one_of(&value["A7"], &["", "KTD", "KNC", "KTC", "KPC", "Sentinel"])
                || !one_of(
                    &value["D4"],
                    &[
                        "",
                        "sangat jarang",
                        "jarang",
                        "mungkin",
                        "sering",
                        "sangat sering",
                    ],
                )
                || !one_of(
                    &value["D7"],
                    &[
                        "",
                        "tidak signifikan",
                        "minor",
                        "moderat",
                        "mayor",
                        "katastropik",
                    ],
                )
            {
                return Err(Failure::Invalid);
            }
            output(incident_grading::grade(&decode(value)?))
        }
        "coverage" => {
            keys(&value, &["observed", "eligible"])?;
            let observed: f64 = decode(value["observed"].clone())?;
            let eligible: f64 = decode(value["eligible"].clone())?;
            output(json!({"percentage":patient_analytics::coverage(observed,eligible)}))
        }
        "realcost" => {
            keys(&value, &["episodes"])?;
            rows(
                &value["episodes"],
                &[
                    "tarif_rs",
                    "tariff_inacbg",
                    "total_tarif",
                    "tarif_poli_eks",
                    "billing_group_total_tarif_rs",
                    "has_billing_group",
                    "costs",
                    "billing",
                ],
            )?;
            let episodes: Vec<realcost::EpisodeFacts> = decode(value["episodes"].clone())?;
            output(realcost::reconcile_episodes(&episodes))
        }
        "logbook" => {
            keys(&value, &["year", "records"])?;
            rows(
                &value["records"],
                &[
                    "status",
                    "archived",
                    "review_required",
                    "has_record_date",
                    "active_room",
                    "response_pending",
                    "profile_mismatch",
                    "source_warning",
                    "has_response_evidence",
                    "verified_provider_day",
                ],
            )?;
            let input: logbook::EvidenceBatch = decode(value)?;
            if !(2000..=2100).contains(&input.year)
                || input.records.iter().any(|r| {
                    !matches!(
                        r.status.as_str(),
                        "ready" | "validated" | "archived" | "draft" | "unknown"
                    )
                })
            {
                return Err(Failure::Invalid);
            }
            output(logbook::preview_evidence(&input))
        }
        "spm" => calculate_spm(&value),
        _ => Err(Failure::Unknown),
    }
}

fn numeric_fields(value: &Value, allowed: &[&str]) -> Result<(), Failure> {
    keys(value, allowed)?;
    if value
        .as_object()
        .is_some_and(|o| o.values().all(|v| v.is_null() || v.is_number()))
    {
        Ok(())
    } else {
        Err(Failure::Invalid)
    }
}

fn calculate_spm(value: &Value) -> Result<Value, Failure> {
    keys(value, &["indicator", "months"])?;
    let indicator = &value["indicator"];
    keys(
        indicator,
        &[
            "source_mode",
            "calculation_config",
            "target_operator",
            "target_value",
        ],
    )?;
    let config = &indicator["calculation_config"];
    keys(
        config,
        &[
            "method",
            "aggregation",
            "multiplier",
            "scale_max",
            "result_unit",
        ],
    )?;
    if !one_of(
        &config["method"],
        &[
            "ratio",
            "time_average",
            "score_to_percent",
            "manual_value",
            "no_event_rate",
        ],
    ) || !one_of(
        &config["aggregation"],
        &[
            "weighted_ratio",
            "monthly_average",
            "weighted_mean",
            "derived_ratio",
        ],
    ) || !one_of(
        &config["result_unit"],
        &["%", "menit", "jam", "hari", "angka"],
    ) || !one_of(
        &indicator["source_mode"],
        &["manual", "quality_linked", "quality_denominator_linked"],
    ) || !one_of(
        &indicator["target_operator"],
        &["=", ">", ">=", "<", "<=", "≥", "≤"],
    ) || !indicator["target_value"].is_number()
        || !config["multiplier"].as_f64().is_some_and(|n| n > 0.0)
        || !config["scale_max"].as_f64().is_some_and(|n| n > 0.0)
    {
        return Err(Failure::Invalid);
    }
    let months = value["months"].as_array().ok_or(Failure::Invalid)?;
    if months.len() > 12 {
        return Err(Failure::TooLarge);
    }
    let mut seen = [false; 12];
    let mut calculated = Vec::with_capacity(months.len());
    for row in months {
        keys(row, &["month", "input", "summary"])?;
        let month: u8 = decode(row["month"].clone())?;
        if !(1..=12).contains(&month) || seen[usize::from(month - 1)] {
            return Err(Failure::Invalid);
        }
        seen[usize::from(month - 1)] = true;
        numeric_fields(
            &row["input"],
            &[
                "numerator",
                "denominator",
                "score_mean",
                "respondents",
                "value",
            ],
        )?;
        if !row["summary"].is_null() {
            keys(&row["summary"], &["visite", "falls"])?;
            for name in ["visite", "falls"] {
                if let Some(entries) = row["summary"].get(name) {
                    rows(entries, &["month", "numerator", "denominator"])?;
                    if entries.as_array().is_none_or(|a| a.len() > 12) {
                        return Err(Failure::Invalid);
                    }
                    for entry in entries.as_array().ok_or(Failure::Invalid)? {
                        numeric_fields(entry, &["month", "numerator", "denominator"])?;
                        if entry["month"].as_u64() != Some(u64::from(month)) {
                            return Err(Failure::Invalid);
                        }
                    }
                }
            }
        }
        calculated.push(spm::calculate_month(
            indicator,
            &row["input"],
            &row["summary"],
            month,
        ));
    }
    let totals = spm::aggregate_months(indicator, &calculated);
    let monthly: Vec<_> = calculated
        .iter()
        .map(|m| json!({"month":m.month,"source":m.source,"totals":m.totals}))
        .collect();
    output(json!({"monthly":monthly,"aggregate":totals}))
}

pub const CALCULATORS: [(&str, &str); 7] = [
    ("sum", "Penjumlahan numerik"),
    ("coverage", "Cakupan data pasien"),
    ("clinical-pathway", "Clinical Pathway"),
    ("incident-grading", "Grading insiden"),
    ("realcost", "Rekonsiliasi Realcost"),
    ("logbook", "Validasi logbook"),
    ("spm", "Standar Pelayanan Minimal"),
];

pub fn example(kind: &str) -> Value {
    match kind {
        "sum" => json!({"values":[1,2,3]}),
        "coverage" => json!({"observed":80,"eligible":100}),
        "clinical-pathway" => {
            json!({"ppaServiceObservations":[{"status":"compliant"},{"status":"non_compliant"},{"status":"pending"}]})
        }
        "incident-grading" => json!({"A7":"KTD","D4":"jarang","D7":"moderat"}),
        "realcost" => {
            json!({"episodes":[{"tarif_rs":100,"tariff_inacbg":120,"total_tarif":120,"tarif_poli_eks":0,"billing_group_total_tarif_rs":100,"has_billing_group":true,"costs":vec![5;18],"billing":vec![5;18]}]})
        }
        "logbook" => {
            json!({"year":2026,"records":[{"status":"ready","archived":false,"review_required":false,"has_record_date":true,"active_room":true,"response_pending":false,"profile_mismatch":false,"source_warning":false,"has_response_evidence":true,"verified_provider_day":false}]})
        }
        "spm" => {
            json!({"indicator":{"source_mode":"manual","target_operator":">=","target_value":80,"calculation_config":{"method":"ratio","aggregation":"weighted_ratio","multiplier":100,"scale_max":4,"result_unit":"%"}},"months":[{"month":1,"input":{"numerator":8,"denominator":10}},{"month":2,"input":{"numerator":18,"denominator":20}}]})
        }
        _ => Value::Null,
    }
}

pub fn evaluate_text(kind: &str, text: &str) -> Result<Value, Failure> {
    if text.len() > MAX_BODY {
        return Err(Failure::TooLarge);
    }
    evaluate(
        kind,
        serde_json::from_str(text).map_err(|_| Failure::Invalid)?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_example_is_a_valid_synthetic_calculation() {
        for (kind, _) in CALCULATORS {
            assert!(evaluate(kind, example(kind)).is_ok(), "{kind}");
        }
    }

    #[test]
    fn text_input_is_bounded_and_rejects_invalid_json() {
        assert_eq!(evaluate_text("sum", "{"), Err(Failure::Invalid));
        assert_eq!(
            evaluate_text("sum", &" ".repeat(MAX_BODY + 1)),
            Err(Failure::TooLarge)
        );
    }
}
