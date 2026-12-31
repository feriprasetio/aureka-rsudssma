use crate::spm::compare_target;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusV2 {
    NoData,
    NotApplicable,
    Invalid,
    Unassessed,
    Met,
    NotMet,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AnomalyKind {
    NumeratorExceedsDenominator,
    UnitMixingDetected,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Anomaly {
    pub kind: AnomalyKind,
    pub month: Option<u8>,
    pub message: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct MonthResultV2 {
    pub month: u8,
    pub numerator: Option<f64>,
    pub denominator: Option<f64>,
    pub value: Option<f64>,
    pub target_met: Option<bool>,
    pub status: StatusV2,
    pub source_label: String,
    #[serde(default)]
    pub is_compliance_ratio: bool,
    pub anomalies: Vec<Anomaly>,
    pub input: Value,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct AggregateV2 {
    pub numerator: Option<f64>,
    pub denominator: Option<f64>,
    pub value: Option<f64>,
    pub target_met: Option<bool>,
    pub status: StatusV2,
    #[serde(default)]
    pub is_compliance_ratio: bool,
    pub months_assessed: usize,
    pub months_na: usize,
    pub anomalies: Vec<Anomaly>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct QualityLiveRow {
    pub code: String,
    #[serde(default)]
    pub room_id: Option<i64>,
    #[serde(default)]
    pub room_code: Option<String>,
    pub room_name: String,
    pub month: u8,
    pub numerator: f64,
    pub denominator: f64,
    #[serde(default)]
    pub metric_kind: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QualitySyncResult {
    pub numerator: f64,
    pub denominator: f64,
    pub value: f64,
    pub is_compliance_ratio: bool,
}

fn finite(v: &Value) -> Option<f64> {
    if let Some(s) = v.as_str() {
        let trimmed = s.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("#div/0!") {
            return None;
        }
        trimmed
            .replacen(',', ".", 1)
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
    } else {
        v.as_f64().filter(|n| n.is_finite())
    }
}

pub fn effective_multiplier(indicator: &Value) -> f64 {
    let unit = indicator["unit_of_measure"]
        .as_str()
        .unwrap_or("persen")
        .to_lowercase();
    match unit.as_str() {
        "per_mille" => return 1000.0,
        "minutes" | "menit" | "hours" | "jam" | "days" | "hari" | "tim" | "count" => return 1.0,
        _ => {}
    }
    if let Some(m) = finite(&indicator["calculation_config"]["multiplier"]) {
        return m;
    }
    if finite(&indicator["target_value"]).is_some_and(|t| t > 1.0) {
        100.0
    } else {
        1.0
    }
}

fn is_skm_indicator(indicator: &Value) -> bool {
    let method = indicator["calculation_config"]["method"]
        .as_str()
        .unwrap_or("");
    let unit = indicator["unit_of_measure"]
        .as_str()
        .unwrap_or("")
        .to_lowercase();
    method == "score_to_percent" || unit == "skm_score"
}

fn is_duration_indicator(indicator: &Value) -> bool {
    let method = indicator["calculation_config"]["method"]
        .as_str()
        .unwrap_or("");
    let unit = indicator["unit_of_measure"]
        .as_str()
        .unwrap_or("")
        .to_lowercase();
    method == "time_average"
        || matches!(
            unit.as_str(),
            "minutes" | "menit" | "hours" | "jam" | "days" | "hari"
        )
}

fn trim_num(v: f64) -> String {
    let s = format!("{v:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn format_target_clean(indicator: &Value) -> String {
    let raw = indicator["target_text"].as_str().unwrap_or("").trim();
    let op = indicator["target_operator"].as_str().unwrap_or("≥");
    let unit = indicator["unit_of_measure"]
        .as_str()
        .unwrap_or("persen")
        .to_lowercase();
    let val = finite(&indicator["target_value"]);

    let raw_is_bare_num = !raw.is_empty()
        && raw
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',');

    if !raw.is_empty() && raw != "1" && !raw_is_bare_num {
        return raw.to_string();
    }
    if is_skm_indicator(indicator)
        && let Some(v) = val
    {
        return format!("{op} {}", trim_num(v));
    }
    match (val, unit.as_str()) {
        (Some(v), "persen" | "percent" | "%" | "proporsi" | "proportion" | "nilai" | "") => {
            let pct = if v > 0.0 && v <= 1.0 && effective_multiplier(indicator) <= 1.0 {
                v * 100.0
            } else {
                v
            };
            if (pct - 100.0).abs() < 1e-9 && matches!(op, "≥" | ">=" | "=") {
                "100%".to_string()
            } else if pct.abs() < 1e-9 && op == "=" {
                "0%".to_string()
            } else {
                format!("{op} {}%", trim_num(pct))
            }
        }
        (Some(v), "per_mille") => format!("{op} {}‰", trim_num(v)),
        (Some(v), "minutes" | "menit") if (v - 120.0).abs() < 1e-9 => format!("{op} 2 Jam"),
        (Some(v), "minutes" | "menit") => format!("{op} {} mnt", trim_num(v)),
        (Some(v), "hours" | "jam") => format!("{op} {} Jam", trim_num(v)),
        (Some(v), "days" | "hari") => format!("{op} {} Hari", trim_num(v)),
        (Some(v), "tim") => format!("{} Tim", trim_num(v)),
        (Some(v), _) => format!("{op} {}", trim_num(v)),
        (None, _) if !raw.is_empty() => raw.to_string(),
        (None, _) => "—".to_string(),
    }
}

pub fn format_value_v2(indicator: &Value, value: f64, is_compliance_ratio: bool) -> String {
    if !value.is_finite() {
        return "—".to_string();
    }
    if is_compliance_ratio {
        return format!("{:.1}%", value * 100.0);
    }
    if is_skm_indicator(indicator) {
        return format!("{value:.1}");
    }
    let unit = indicator["unit_of_measure"]
        .as_str()
        .unwrap_or("persen")
        .to_lowercase();
    match unit.as_str() {
        "per_mille" => format!("{value:.2}‰"),
        "minutes" | "menit" => format!("{value:.1} mnt"),
        "hours" | "jam" => format!("{value:.1} jam"),
        "days" | "hari" => format!("{value:.1} hr"),
        "tim" => format!("{value:.0} Tim"),
        "count" => format!("{value:.0}"),
        _ => {
            if effective_multiplier(indicator) <= 1.0 {
                format!("{:.1}%", value * 100.0)
            } else {
                format!("{value:.1}%")
            }
        }
    }
}

pub fn format_value_compact_v2(indicator: &Value, value: f64, is_compliance_ratio: bool) -> String {
    if !value.is_finite() {
        return "—".to_string();
    }
    if is_compliance_ratio {
        return format!("{:.0}%", value * 100.0);
    }
    if is_skm_indicator(indicator) {
        return format!("{value:.0}");
    }
    let unit = indicator["unit_of_measure"]
        .as_str()
        .unwrap_or("persen")
        .to_lowercase();
    match unit.as_str() {
        "per_mille" => format!("{value:.1}‰"),
        "minutes" | "menit" => format!("{value:.0}m"),
        "hours" | "jam" => format!("{value:.0}j"),
        "days" | "hari" => format!("{value:.0}h"),
        "tim" | "count" => format!("{value:.0}"),
        _ => {
            if effective_multiplier(indicator) <= 1.0 {
                format!("{:.0}%", value * 100.0)
            } else {
                format!("{value:.0}%")
            }
        }
    }
}

pub fn is_autosync_active(indicator: &Value) -> bool {
    let mode = indicator["source_mode"].as_str().unwrap_or("standalone");
    if mode != "quality_linked" {
        return false;
    }
    indicator["source_config"]["enabled"]
        .as_bool()
        .unwrap_or(true)
}

pub fn is_denominator_linked_active(indicator: &Value) -> bool {
    let mode = indicator["source_mode"].as_str().unwrap_or("standalone");
    if mode != "quality_denominator_linked" {
        return false;
    }
    indicator["source_config"]["enabled"]
        .as_bool()
        .unwrap_or(false)
}

pub fn apply_quality_sync_v2(
    indicator: &Value,
    quality_live: &[QualityLiveRow],
    month: u8,
) -> Option<QualitySyncResult> {
    let cfg = &indicator["source_config"];
    let codes: Vec<&str> = cfg["quality_codes"]
        .as_array()?
        .iter()
        .filter_map(|c| c.as_str())
        .collect();
    if codes.is_empty() {
        return None;
    }
    let mut sum_n = 0.0;
    let mut sum_d = 0.0;
    let mut has_compliance_ratio = false;
    for row in quality_live {
        if row.month == month && codes.iter().any(|c| *c == row.code) {
            sum_n += row.numerator;
            sum_d += row.denominator;
            if row.metric_kind.as_deref() == Some("compliance_ratio") {
                has_compliance_ratio = true;
            }
        }
    }
    if sum_d <= 0.0 {
        return None;
    }
    if has_compliance_ratio {
        let value = sum_n / sum_d;
        return value.is_finite().then_some(QualitySyncResult {
            numerator: sum_n,
            denominator: sum_d,
            value,
            is_compliance_ratio: true,
        });
    }
    let transform = cfg["transform"].as_str().unwrap_or("direct_ratio");
    let multiplier = effective_multiplier(indicator);
    let (eff_n, eff_d, value) = match transform {
        "complement_ratio" => {
            let comp_n = (sum_d - sum_n).max(0.0);
            (comp_n, sum_d, (comp_n / sum_d) * multiplier)
        }
        "time_average" => (sum_n, sum_d, sum_n / sum_d),
        _ => (sum_n, sum_d, (sum_n / sum_d) * multiplier),
    };
    value.is_finite().then_some(QualitySyncResult {
        numerator: eff_n,
        denominator: eff_d,
        value,
        is_compliance_ratio: false,
    })
}

pub fn evaluate_lab_thresholds(indicator: &Value, input: &Value) -> Option<(usize, usize, bool)> {
    let lab = input.get("lab_params")?.as_object()?;
    let th = &indicator["calculation_config"]["thresholds"];
    let bod_max = finite(&th["bod_max"]).unwrap_or(30.0);
    let cod_max = finite(&th["cod_max"]).unwrap_or(80.0);
    let tss_max = finite(&th["tss_max"]).unwrap_or(30.0);
    let ph_min = finite(&th["ph_min"]).unwrap_or(6.0);
    let ph_max = finite(&th["ph_max"]).unwrap_or(9.0);

    let mut checked = 0usize;
    let mut passed = 0usize;
    if let Some(bod) = lab.get("bod").and_then(finite) {
        checked += 1;
        if bod <= bod_max {
            passed += 1;
        }
    }
    if let Some(cod) = lab.get("cod").and_then(finite) {
        checked += 1;
        if cod <= cod_max {
            passed += 1;
        }
    }
    if let Some(tss) = lab.get("tss").and_then(finite) {
        checked += 1;
        if tss <= tss_max {
            passed += 1;
        }
    }
    if let Some(ph) = lab.get("ph").and_then(finite) {
        checked += 1;
        if ph >= ph_min && ph <= ph_max {
            passed += 1;
        }
    }
    if checked == 0 {
        return None;
    }
    Some((passed, checked, passed == checked))
}

fn empty_result(month: u8, source_label: &str, status: StatusV2, input: &Value) -> MonthResultV2 {
    MonthResultV2 {
        month,
        numerator: None,
        denominator: None,
        value: None,
        target_met: None,
        status,
        source_label: source_label.to_string(),
        is_compliance_ratio: false,
        anomalies: Vec::new(),
        input: input.clone(),
    }
}

pub fn evaluate_month_v2(
    indicator: &Value,
    input: &Value,
    quality_live: &[QualityLiveRow],
    month: u8,
) -> MonthResultV2 {
    let mut anomalies = Vec::new();
    let cfg = &indicator["calculation_config"];
    let method = cfg["method"].as_str().unwrap_or("ratio");
    let unit = indicator["unit_of_measure"]
        .as_str()
        .unwrap_or("persen")
        .to_lowercase();

    if is_autosync_active(indicator) {
        if let Some(res) = apply_quality_sync_v2(indicator, quality_live, month) {
            let met = if res.is_compliance_ratio {
                Some(res.value >= 1.0 - 1e-9)
            } else {
                compare_target(
                    Some(res.value),
                    &indicator["target_operator"],
                    &indicator["target_value"],
                )
            };
            let status = match met {
                Some(true) => StatusV2::Met,
                Some(false) => StatusV2::NotMet,
                None => StatusV2::Unassessed,
            };
            return MonthResultV2 {
                month,
                numerator: Some(res.numerator),
                denominator: Some(res.denominator),
                value: Some(res.value),
                target_met: met,
                status,
                source_label: "Auto · IMUT".to_string(),
                is_compliance_ratio: res.is_compliance_ratio,
                anomalies,
                input: input.clone(),
            };
        }
        return empty_result(month, "Auto · IMUT", StatusV2::NoData, input);
    }

    if is_denominator_linked_active(indicator) {
        let codes: Vec<&str> = indicator["source_config"]["quality_codes"]
            .as_array()
            .map(|arr| arr.iter().filter_map(|c| c.as_str()).collect())
            .unwrap_or_default();
        let sum_d: f64 = quality_live
            .iter()
            .filter(|r| r.month == month && codes.iter().any(|c| *c == r.code))
            .map(|r| r.denominator)
            .sum();
        let n = finite(&input["numerator"]);
        if sum_d <= 0.0 {
            return empty_result(month, "Hybrid · IKP", StatusV2::NoData, input);
        }
        if let Some(nv) = n {
            if nv < 0.0 {
                return MonthResultV2 {
                    month,
                    numerator: Some(nv),
                    denominator: Some(sum_d),
                    value: None,
                    target_met: None,
                    status: StatusV2::Invalid,
                    source_label: "Hybrid · IKP".to_string(),
                    is_compliance_ratio: false,
                    anomalies,
                    input: input.clone(),
                };
            }
            if nv > sum_d {
                anomalies.push(Anomaly {
                    kind: AnomalyKind::NumeratorExceedsDenominator,
                    month: Some(month),
                    message: format!(
                        "Numerator ({nv:.0}) > Denominator ({sum_d:.0}) pada bulan {month}."
                    ),
                });
            }
            let mult = effective_multiplier(indicator);
            let val = (nv / sum_d) * mult;
            let met = compare_target(
                Some(val),
                &indicator["target_operator"],
                &indicator["target_value"],
            );
            let status = match met {
                Some(true) => StatusV2::Met,
                Some(false) => StatusV2::NotMet,
                None => StatusV2::Unassessed,
            };
            return MonthResultV2 {
                month,
                numerator: Some(nv),
                denominator: Some(sum_d),
                value: Some(val),
                target_met: met,
                status,
                source_label: "Hybrid · IKP".to_string(),
                is_compliance_ratio: false,
                anomalies,
                input: input.clone(),
            };
        }
        return MonthResultV2 {
            month,
            numerator: None,
            denominator: Some(sum_d),
            value: None,
            target_met: None,
            status: StatusV2::NoData,
            source_label: "Hybrid · IKP".to_string(),
            is_compliance_ratio: false,
            anomalies,
            input: input.clone(),
        };
    }

    if input.get("not_applicable").and_then(|v| v.as_bool()) == Some(true) {
        return MonthResultV2 {
            month,
            numerator: None,
            denominator: Some(0.0),
            value: None,
            target_met: None,
            status: StatusV2::NotApplicable,
            source_label: "Manual".to_string(),
            is_compliance_ratio: false,
            anomalies,
            input: input.clone(),
        };
    }

    if method == "lab_thresholds"
        && let Some((passed, checked, all_pass)) = evaluate_lab_thresholds(indicator, input)
    {
        return MonthResultV2 {
            month,
            numerator: Some(passed as f64),
            denominator: Some(checked as f64),
            value: Some(passed as f64 / checked as f64),
            target_met: Some(all_pass),
            status: if all_pass {
                StatusV2::Met
            } else {
                StatusV2::NotMet
            },
            source_label: "Manual".to_string(),
            is_compliance_ratio: false,
            anomalies,
            input: input.clone(),
        };
    }

    if is_skm_indicator(indicator) {
        let score = finite(&input["score_mean"]);
        let resp = finite(&input["respondents"]);
        if let (Some(s), Some(r)) = (score, resp) {
            if r <= 0.0 {
                return MonthResultV2 {
                    month,
                    numerator: None,
                    denominator: Some(0.0),
                    value: None,
                    target_met: None,
                    status: StatusV2::NotApplicable,
                    source_label: "Manual".to_string(),
                    is_compliance_ratio: false,
                    anomalies,
                    input: input.clone(),
                };
            }
            let scale = finite(&cfg["scale_max"]).unwrap_or(100.0);
            let val = if scale <= 4.0 { (s / scale) * 100.0 } else { s };
            let met = compare_target(
                Some(val),
                &indicator["target_operator"],
                &indicator["target_value"],
            );
            let status = match met {
                Some(true) => StatusV2::Met,
                Some(false) => StatusV2::NotMet,
                None => StatusV2::Unassessed,
            };
            return MonthResultV2 {
                month,
                numerator: Some(val * r),
                denominator: Some(r),
                value: Some(val),
                target_met: met,
                status,
                source_label: "Manual".to_string(),
                is_compliance_ratio: false,
                anomalies,
                input: input.clone(),
            };
        }
    }

    if (method == "manual_value" || unit == "tim" || unit == "count")
        && let Some(val) = finite(&input["value"]).or_else(|| finite(&input["numerator"]))
    {
        let met = compare_target(
            Some(val),
            &indicator["target_operator"],
            &indicator["target_value"],
        );
        let status = match met {
            Some(true) => StatusV2::Met,
            Some(false) => StatusV2::NotMet,
            None => StatusV2::Unassessed,
        };
        return MonthResultV2 {
            month,
            numerator: Some(val),
            denominator: Some(1.0),
            value: Some(val),
            target_met: met,
            status,
            source_label: "Manual".to_string(),
            is_compliance_ratio: false,
            anomalies,
            input: input.clone(),
        };
    }

    let n = finite(&input["numerator"]);
    let d = finite(&input["denominator"]);

    if let Some(dv) = d
        && dv == 0.0
    {
        return MonthResultV2 {
            month,
            numerator: n,
            denominator: Some(0.0),
            value: None,
            target_met: None,
            status: StatusV2::NotApplicable,
            source_label: "Manual".to_string(),
            is_compliance_ratio: false,
            anomalies,
            input: input.clone(),
        };
    }

    if let (Some(nv), Some(dv)) = (n, d) {
        if nv < 0.0 || dv < 0.0 {
            return MonthResultV2 {
                month,
                numerator: Some(nv),
                denominator: Some(dv),
                value: None,
                target_met: None,
                status: StatusV2::Invalid,
                source_label: "Manual".to_string(),
                is_compliance_ratio: false,
                anomalies,
                input: input.clone(),
            };
        }
        let is_proportion = matches!(
            unit.as_str(),
            "persen" | "percent" | "%" | "proporsi" | "proportion"
        );
        if is_proportion && nv > dv {
            anomalies.push(Anomaly {
                kind: AnomalyKind::NumeratorExceedsDenominator,
                month: Some(month),
                message: format!("Numerator ({nv:.0}) > Denominator ({dv:.0}) pada bulan {month}."),
            });
        }
        let multiplier = effective_multiplier(indicator);
        let val = (nv / dv) * multiplier;
        let met = compare_target(
            Some(val),
            &indicator["target_operator"],
            &indicator["target_value"],
        );
        let status = match met {
            Some(true) => StatusV2::Met,
            Some(false) => StatusV2::NotMet,
            None => StatusV2::Unassessed,
        };
        return MonthResultV2 {
            month,
            numerator: Some(nv),
            denominator: Some(dv),
            value: Some(val),
            target_met: met,
            status,
            source_label: "Manual".to_string(),
            is_compliance_ratio: false,
            anomalies,
            input: input.clone(),
        };
    }

    if let Some(val) = finite(&input["value"]) {
        let met = compare_target(
            Some(val),
            &indicator["target_operator"],
            &indicator["target_value"],
        );
        let status = match met {
            Some(true) => StatusV2::Met,
            Some(false) => StatusV2::NotMet,
            None => StatusV2::Unassessed,
        };
        return MonthResultV2 {
            month,
            numerator: Some(val),
            denominator: Some(1.0),
            value: Some(val),
            target_met: met,
            status,
            source_label: "Manual".to_string(),
            is_compliance_ratio: false,
            anomalies,
            input: input.clone(),
        };
    }

    empty_result(month, "Manual", StatusV2::NoData, input)
}

pub fn detect_unit_mixing_for(indicator: &Value, months: &[MonthResultV2]) -> Option<Anomaly> {
    if months.iter().any(|m| m.is_compliance_ratio) {
        return None;
    }
    let vals: Vec<f64> = months
        .iter()
        .filter_map(|m| m.value)
        .filter(|v| *v > 0.0)
        .collect();
    if vals.len() < 2 {
        return None;
    }
    let has_ratio = vals.iter().any(|v| *v > 0.0 && *v <= 1.0);
    if is_duration_indicator(indicator) {
        let has_large = vals.iter().any(|v| *v >= 3.0);
        if has_ratio && has_large {
            return Some(Anomaly {
                kind: AnomalyKind::UnitMixingDetected,
                month: None,
                message:
                    "Terdeteksi pencampuran satuan (rasio ≤ 1 vs durasi ≥ 3) dalam seri waktu."
                        .to_string(),
            });
        }
    } else if effective_multiplier(indicator) <= 1.0 && !is_skm_indicator(indicator) {
        let has_large = vals.iter().any(|v| *v >= 10.0);
        if has_ratio && has_large {
            return Some(Anomaly {
                kind: AnomalyKind::UnitMixingDetected,
                month: None,
                message:
                    "Terdeteksi pencampuran skala (rasio ≤ 1 vs persen ≥ 10) dalam seri waktu."
                        .to_string(),
            });
        }
    }
    None
}

pub fn detect_unit_mixing(months: &[MonthResultV2]) -> Option<Anomaly> {
    let vals: Vec<f64> = months
        .iter()
        .filter_map(|m| m.value)
        .filter(|v| *v > 0.0)
        .collect();
    if vals.len() < 2 {
        return None;
    }
    let has_ratio = vals.iter().any(|v| *v > 0.0 && *v <= 1.0);
    let has_large = vals.iter().any(|v| *v >= 3.0);
    if has_ratio && has_large {
        Some(Anomaly {
            kind: AnomalyKind::UnitMixingDetected,
            month: None,
            message:
                "Terdeteksi pencampuran satuan (rasio ≤ 1 vs durasi/nilai ≥ 3) dalam seri waktu."
                    .to_string(),
        })
    } else {
        None
    }
}

pub fn aggregate_range_v2(
    indicator: &Value,
    months: &[MonthResultV2],
    from: u8,
    to: u8,
) -> AggregateV2 {
    let slice: Vec<&MonthResultV2> = months
        .iter()
        .filter(|m| m.month >= from && m.month <= to)
        .collect();
    let months_na = slice
        .iter()
        .filter(|m| m.status == StatusV2::NotApplicable)
        .count();
    let assessed: Vec<&MonthResultV2> = slice
        .iter()
        .copied()
        .filter(|m| {
            m.value.is_some()
                && !matches!(
                    m.status,
                    StatusV2::Invalid | StatusV2::NotApplicable | StatusV2::NoData
                )
        })
        .collect();

    let mut anomalies: Vec<Anomaly> = slice.iter().flat_map(|m| m.anomalies.clone()).collect();
    let owned_slice: Vec<MonthResultV2> = slice.iter().map(|m| (*m).clone()).collect();
    if let Some(mix) = detect_unit_mixing_for(indicator, &owned_slice) {
        anomalies.push(mix);
    }

    if assessed.is_empty() {
        let status = if months_na > 0 {
            StatusV2::NotApplicable
        } else {
            StatusV2::NoData
        };
        return AggregateV2 {
            numerator: None,
            denominator: None,
            value: None,
            target_met: None,
            status,
            is_compliance_ratio: false,
            months_assessed: 0,
            months_na,
            anomalies,
        };
    }

    let cfg = &indicator["calculation_config"];
    let method = cfg["method"].as_str().unwrap_or("ratio");
    let unit = indicator["unit_of_measure"]
        .as_str()
        .unwrap_or("persen")
        .to_lowercase();
    let is_compliance_ratio = assessed.iter().any(|m| m.is_compliance_ratio);

    let sum_n: f64 = assessed.iter().filter_map(|m| m.numerator).sum();
    let sum_d: f64 = assessed.iter().filter_map(|m| m.denominator).sum();

    let value = if is_compliance_ratio || method == "lab_thresholds" || is_skm_indicator(indicator)
    {
        (sum_d > 0.0).then(|| sum_n / sum_d)
    } else if method == "manual_value" || unit == "tim" || unit == "count" {
        Some(assessed.iter().filter_map(|m| m.value).sum::<f64>() / assessed.len() as f64)
    } else {
        let multiplier = effective_multiplier(indicator);
        (sum_d > 0.0).then(|| (sum_n / sum_d) * multiplier)
    };

    let met = if is_compliance_ratio {
        value.map(|v| v >= 1.0 - 1e-9)
    } else {
        compare_target(
            value,
            &indicator["target_operator"],
            &indicator["target_value"],
        )
    };
    let status = match (value, met) {
        (None, _) => StatusV2::NoData,
        (_, Some(true)) => StatusV2::Met,
        (_, Some(false)) => StatusV2::NotMet,
        (_, None) => StatusV2::Unassessed,
    };

    AggregateV2 {
        numerator: Some(sum_n),
        denominator: Some(sum_d),
        value,
        target_met: met,
        status,
        is_compliance_ratio,
        months_assessed: assessed.len(),
        months_na,
        anomalies,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fixes_11_excel_target_and_unit_bugs() {
        let spm092 = json!({"code":"SPM-092","target_operator":"≥","target_value":1,"target_text":"100%","unit_of_measure":"persen","calculation_config":{"method":"ratio","multiplier":1}});
        let r92 = evaluate_month_v2(&spm092, &json!({"numerator":50,"denominator":100}), &[], 1);
        assert_eq!(r92.status, StatusV2::NotMet);
        assert_eq!(format_value_v2(&spm092, r92.value.unwrap(), false), "50.0%");

        let spm087 = json!({"code":"SPM-087","target_operator":"≤","target_value":120,"target_text":"≤ 2 Jam","unit_of_measure":"minutes","calculation_config":{"method":"time_average","input_unit":"minutes","multiplier":1}});
        let r87 = evaluate_month_v2(&spm087, &json!({"numerator":27,"denominator":1}), &[], 1);
        assert_eq!(r87.status, StatusV2::Met);
        assert_eq!(r87.value, Some(27.0));
        assert_eq!(format_value_v2(&spm087, 27.0, false), "27.0 mnt");

        let spm007 = json!({"code":"SPM-007","target_operator":"≤","target_value":2,"target_text":"≤ 2‰","unit_of_measure":"per_mille","calculation_config":{"method":"ratio","multiplier":1000}});
        let r07 = evaluate_month_v2(&spm007, &json!({"numerator":1,"denominator":1000}), &[], 1);
        assert_eq!(r07.value, Some(1.0));
        assert_eq!(r07.status, StatusV2::Met);
        assert_eq!(format_value_v2(&spm007, 1.0, false), "1.00‰");

        let spm004 = json!({"code":"SPM-004","target_operator":"≥","target_value":1,"target_text":"1 Tim","unit_of_measure":"tim","calculation_config":{"method":"manual_value","multiplier":1}});
        assert_eq!(
            evaluate_month_v2(&spm004, &json!({"value":1}), &[], 1).status,
            StatusV2::Met
        );

        let spm033 = json!({"code":"SPM-033","target_operator":"=","target_value":0,"target_text":"0%","unit_of_measure":"persen","calculation_config":{"method":"ratio","multiplier":1}});
        assert_eq!(
            evaluate_month_v2(&spm033, &json!({"numerator":0,"denominator":100}), &[], 1).status,
            StatusV2::Met
        );

        let spm066 = json!({"code":"SPM-066","target_operator":"≤","target_value":20,"target_text":"≤ 20%","unit_of_measure":"persen","calculation_config":{"method":"ratio","multiplier":100}});
        assert_eq!(
            evaluate_month_v2(&spm066, &json!({"numerator":15,"denominator":100}), &[], 1).status,
            StatusV2::Met
        );

        let spm073 = json!({"code":"SPM-073","target_operator":"≥","target_value":1,"target_text":"100%","unit_of_measure":"persen","calculation_config":{"method":"lab_thresholds","multiplier":1,"thresholds":{"bod_max":30,"cod_max":80,"tss_max":30,"ph_min":6.0,"ph_max":9.0}}});
        let r73_ok = evaluate_month_v2(
            &spm073,
            &json!({"lab_params":{"bod":18,"cod":40,"tss":12,"ph":7.1}}),
            &[],
            1,
        );
        assert_eq!(r73_ok.value, Some(1.0));
        assert_eq!(r73_ok.status, StatusV2::Met);
        let r73_fail = evaluate_month_v2(
            &spm073,
            &json!({"lab_params":{"bod":45,"cod":40,"tss":12,"ph":7.1}}),
            &[],
            2,
        );
        assert_eq!(r73_fail.value, Some(0.75));
        assert_eq!(r73_fail.status, StatusV2::NotMet);
    }

    #[test]
    fn formats_raw_targets_cleanly() {
        assert_eq!(
            format_target_clean(
                &json!({"target_operator":"=","target_value":1,"target_text":"1","unit_of_measure":"nilai","calculation_config":{"multiplier":1}})
            ),
            "100%"
        );
        assert_eq!(
            format_target_clean(
                &json!({"target_operator":"≤","target_value":0.02,"target_text":"0.02","unit_of_measure":"proporsi","calculation_config":{"multiplier":1}})
            ),
            "≤ 2%"
        );
        assert_eq!(
            format_target_clean(
                &json!({"target_operator":"≥","target_value":80,"target_text":"80","unit_of_measure":"persen","calculation_config":{"method":"score_to_percent"}})
            ),
            "≥ 80"
        );
    }

    #[test]
    fn weighted_pooling_and_zero_denominator_na() {
        let ind = json!({"target_operator":"≥","target_value":0.8,"unit_of_measure":"persen","calculation_config":{"method":"ratio","multiplier":1}});
        let m1 = evaluate_month_v2(&ind, &json!({"numerator":1,"denominator":1}), &[], 1);
        let m2 = evaluate_month_v2(&ind, &json!({"numerator":0,"denominator":9}), &[], 2);
        let m3 = evaluate_month_v2(&ind, &json!({"numerator":0,"denominator":0}), &[], 3);
        assert_eq!(m3.status, StatusV2::NotApplicable);
        let agg = aggregate_range_v2(&ind, &[m1, m2, m3], 1, 12);
        assert!((agg.value.unwrap() - 0.1).abs() < 1e-9);
        assert_eq!(agg.months_assessed, 2);
        assert_eq!(agg.months_na, 1);
    }

    #[test]
    fn anomaly_guards_numerator_gt_denominator_and_unit_mixing() {
        let spm016 = json!({"code":"SPM-016","target_operator":"≥","target_value":1,"unit_of_measure":"persen","calculation_config":{"method":"ratio","multiplier":1}});
        let r16 = evaluate_month_v2(&spm016, &json!({"numerator":166,"denominator":164}), &[], 1);
        assert_eq!(r16.status, StatusV2::Met);
        assert_eq!(r16.anomalies.len(), 1);
        assert_eq!(
            r16.anomalies[0].kind,
            AnomalyKind::NumeratorExceedsDenominator
        );

        let spm005 = json!({"code":"SPM-005","target_operator":"≤","target_value":5,"unit_of_measure":"minutes","calculation_config":{"method":"time_average","multiplier":1}});
        let jan = evaluate_month_v2(&spm005, &json!({"value":4.9}), &[], 1);
        let feb = evaluate_month_v2(&spm005, &json!({"value":0.92}), &[], 2);
        let agg = aggregate_range_v2(&spm005, &[jan, feb], 1, 12);
        assert!(
            agg.anomalies
                .iter()
                .any(|a| a.kind == AnomalyKind::UnitMixingDetected)
        );
    }

    #[test]
    fn autosync_direct_complement_weighted_time_and_compliance_ratio() {
        let live = vec![
            QualityLiveRow {
                code: "14.4".into(),
                room_id: Some(14),
                room_code: Some("ICU_HCU".into()),
                room_name: "ICU".into(),
                month: 1,
                numerator: 8.0,
                denominator: 10.0,
                metric_kind: Some("code1_ratio".into()),
            },
            QualityLiveRow {
                code: "18.4".into(),
                room_id: Some(18),
                room_code: Some("NICU_PHDU".into()),
                room_name: "NICU".into(),
                month: 1,
                numerator: 90.0,
                denominator: 100.0,
                metric_kind: Some("code1_ratio".into()),
            },
            QualityLiveRow {
                code: "13.2".into(),
                room_id: Some(13),
                room_code: Some("RM".into()),
                room_name: "RM".into(),
                month: 1,
                numerator: 5.0,
                denominator: 100.0,
                metric_kind: Some("event_ratio".into()),
            },
            QualityLiveRow {
                code: "11.1".into(),
                room_id: Some(11),
                room_code: Some("IRJ".into()),
                room_name: "IRJ".into(),
                month: 1,
                numerator: 730.0,
                denominator: 20.0,
                metric_kind: Some("time_average".into()),
            },
            QualityLiveRow {
                code: "6.7".into(),
                room_id: Some(6),
                room_code: Some("IGD".into()),
                room_name: "IGD".into(),
                month: 1,
                numerator: 100.0,
                denominator: 100.0,
                metric_kind: Some("compliance_ratio".into()),
            },
        ];
        let spm019 = json!({
            "code":"SPM-019","source_mode":"quality_linked","target_operator":"≥","target_value":0.8,"unit_of_measure":"persen",
            "calculation_config":{"method":"ratio","multiplier":1},
            "source_config":{"enabled":true,"transform":"weighted_multi_unit","quality_codes":["14.4","18.4"]}
        });
        let r19 = evaluate_month_v2(&spm019, &json!({}), &live, 1);
        assert!((r19.value.unwrap() - (98.0 / 110.0)).abs() < 1e-6);
        assert_eq!(r19.status, StatusV2::Met);

        let spm069 = json!({
            "code":"SPM-069","source_mode":"quality_linked","target_operator":"≥","target_value":1,"unit_of_measure":"persen",
            "calculation_config":{"method":"ratio","multiplier":1},
            "source_config":{"enabled":true,"transform":"complement_ratio","quality_codes":["13.2"]}
        });
        let r69 = evaluate_month_v2(&spm069, &json!({}), &live, 1);
        assert!((r69.value.unwrap() - 0.95).abs() < 1e-9);
        assert_eq!(r69.status, StatusV2::NotMet);

        let spm013 = json!({
            "code":"SPM-013","source_mode":"quality_linked","target_operator":"≤","target_value":60,"unit_of_measure":"minutes",
            "calculation_config":{"method":"time_average","multiplier":1},
            "source_config":{"enabled":true,"transform":"time_average","quality_codes":["11.1"]}
        });
        let r13 = evaluate_month_v2(&spm013, &json!({}), &live, 1);
        assert!((r13.value.unwrap() - 36.5).abs() < 1e-9);
        assert_eq!(r13.status, StatusV2::Met);

        let spm005 = json!({
            "code":"SPM-005","source_mode":"quality_linked","target_operator":"≤","target_value":5,"unit_of_measure":"minutes",
            "calculation_config":{"method":"time_average","multiplier":1},
            "source_config":{"enabled":true,"transform":"time_average","quality_codes":["6.7"]}
        });
        let r05 = evaluate_month_v2(&spm005, &json!({}), &live, 1);
        assert!(r05.is_compliance_ratio);
        assert_eq!(r05.value, Some(1.0));
        assert_eq!(r05.status, StatusV2::Met);
        assert_eq!(format_value_v2(&spm005, 1.0, true), "100.0%");

        let spm022 = json!({
            "code":"SPM-022","source_mode":"quality_denominator_linked","target_operator":"≥","target_value":1,"unit_of_measure":"persen",
            "calculation_config":{"method":"no_event_rate","multiplier":1},
            "source_config":{"enabled":true,"transform":"denominator_only","quality_codes":["14.4","18.4"]}
        });
        let r22 = evaluate_month_v2(&spm022, &json!({"numerator":110}), &live, 1);
        assert_eq!(r22.status, StatusV2::Met);
        assert_eq!(r22.source_label, "Hybrid · IKP");
    }
}
