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
    pub months_assessed: usize,
    pub months_na: usize,
    pub anomalies: Vec<Anomaly>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct QualityLiveRow {
    pub code: String,
    pub room_name: String,
    pub month: u8,
    pub numerator: f64,
    pub denominator: f64,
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

pub fn format_target_clean(indicator: &Value) -> String {
    let raw = indicator["target_text"].as_str().unwrap_or("").trim();
    if !raw.is_empty() && raw != "1" {
        return raw.to_string();
    }
    let op = indicator["target_operator"].as_str().unwrap_or("≥");
    let unit = indicator["unit_of_measure"]
        .as_str()
        .unwrap_or("persen")
        .to_lowercase();
    let val = finite(&indicator["target_value"]);
    match (val, unit.as_str()) {
        (Some(v), "persen" | "percent" | "%") => {
            let pct = if v > 0.0 && v <= 1.0 && raw == "1" {
                v * 100.0
            } else {
                v
            };
            if op == "≥" && (pct - 100.0).abs() < 1e-9 {
                "100%".to_string()
            } else {
                format!("{op} {pct:.0}%")
            }
        }
        (Some(v), "per_mille") => format!("{op} {v:.0}‰"),
        (Some(v), "minutes") if (v - 120.0).abs() < 1e-9 => format!("{op} 2 Jam"),
        (Some(v), "minutes") => format!("{op} {v:.0} mnt"),
        (Some(v), "tim") => format!("{v:.0} Tim"),
        (Some(v), _) => format!("{op} {v}"),
        (None, _) => "—".to_string(),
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

pub fn apply_quality_sync_v2(
    indicator: &Value,
    quality_live: &[QualityLiveRow],
    month: u8,
) -> Option<(f64, f64, f64)> {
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
    for row in quality_live {
        if row.month == month && codes.iter().any(|c| *c == row.code) {
            sum_n += row.numerator;
            sum_d += row.denominator;
        }
    }
    if sum_d <= 0.0 {
        return None;
    }
    let transform = cfg["transform"].as_str().unwrap_or("direct_ratio");
    let multiplier = finite(&indicator["calculation_config"]["multiplier"]).unwrap_or(100.0);
    let (eff_n, eff_d, value) = match transform {
        "complement_ratio" => {
            let comp_n = (sum_d - sum_n).max(0.0);
            (comp_n, sum_d, (comp_n / sum_d) * multiplier)
        }
        "time_average" => (sum_n, sum_d, sum_n / sum_d),
        _ => (sum_n, sum_d, (sum_n / sum_d) * multiplier),
    };
    value.is_finite().then_some((eff_n, eff_d, value))
}

fn evaluate_lab_thresholds(indicator: &Value, input: &Value) -> Option<(f64, bool)> {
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
    let pct = (passed as f64 / checked as f64) * 100.0;
    Some((pct, passed == checked))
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
        if let Some((n, d, val)) = apply_quality_sync_v2(indicator, quality_live, month) {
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
                numerator: Some(n),
                denominator: Some(d),
                value: Some(val),
                target_met: met,
                status,
                source_label: "Auto · IMUT".to_string(),
                anomalies,
                input: input.clone(),
            };
        }
        return MonthResultV2 {
            month,
            numerator: None,
            denominator: None,
            value: None,
            target_met: None,
            status: StatusV2::NoData,
            source_label: "Auto · IMUT".to_string(),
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
            anomalies,
            input: input.clone(),
        };
    }

    if method == "lab_thresholds"
        && let Some((pct, all_pass)) = evaluate_lab_thresholds(indicator, input)
    {
        return MonthResultV2 {
            month,
            numerator: Some(if all_pass { 1.0 } else { 0.0 }),
            denominator: Some(1.0),
            value: Some(pct),
            target_met: Some(all_pass),
            status: if all_pass {
                StatusV2::Met
            } else {
                StatusV2::NotMet
            },
            source_label: "Manual".to_string(),
            anomalies,
            input: input.clone(),
        };
    }

    if method == "score_to_percent" || unit == "skm_score" {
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
        let multiplier = match unit.as_str() {
            "per_mille" => 1000.0,
            "minutes" | "hours" | "days" => 1.0,
            _ => finite(&cfg["multiplier"]).unwrap_or(100.0),
        };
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
            anomalies,
            input: input.clone(),
        };
    }

    MonthResultV2 {
        month,
        numerator: None,
        denominator: None,
        value: None,
        target_met: None,
        status: StatusV2::NoData,
        source_label: "Manual".to_string(),
        anomalies,
        input: input.clone(),
    }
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
    if let Some(mix) = detect_unit_mixing(&owned_slice) {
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

    let sum_n: f64 = assessed.iter().filter_map(|m| m.numerator).sum();
    let sum_d: f64 = assessed.iter().filter_map(|m| m.denominator).sum();

    let value = if method == "score_to_percent" || unit == "skm_score" {
        (sum_d > 0.0).then(|| sum_n / sum_d)
    } else if method == "manual_value"
        || method == "lab_thresholds"
        || unit == "tim"
        || unit == "count"
    {
        Some(assessed.iter().filter_map(|m| m.value).sum::<f64>() / assessed.len() as f64)
    } else {
        let multiplier = match unit.as_str() {
            "per_mille" => 1000.0,
            "minutes" | "hours" | "days" => 1.0,
            _ => finite(&cfg["multiplier"]).unwrap_or(100.0),
        };
        (sum_d > 0.0).then(|| (sum_n / sum_d) * multiplier)
    };

    let met = compare_target(
        value,
        &indicator["target_operator"],
        &indicator["target_value"],
    );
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
        let spm092 = json!({"code":"SPM-092","target_operator":"≥","target_value":100,"target_text":"100%","unit_of_measure":"persen","calculation_config":{"method":"ratio","multiplier":100}});
        let r92 = evaluate_month_v2(&spm092, &json!({"numerator":50,"denominator":100}), &[], 1);
        assert_eq!(r92.status, StatusV2::NotMet);

        let spm087 = json!({"code":"SPM-087","target_operator":"≤","target_value":120,"target_text":"≤ 2 Jam","unit_of_measure":"minutes","calculation_config":{"method":"time_average","input_unit":"minutes"}});
        let r87 = evaluate_month_v2(&spm087, &json!({"numerator":27,"denominator":1}), &[], 1);
        assert_eq!(r87.status, StatusV2::Met);
        assert_eq!(r87.value, Some(27.0));

        let spm007 = json!({"code":"SPM-007","target_operator":"≤","target_value":2,"target_text":"≤ 2‰","unit_of_measure":"per_mille","calculation_config":{"method":"ratio","multiplier":1000}});
        let r07 = evaluate_month_v2(&spm007, &json!({"numerator":1,"denominator":1000}), &[], 1);
        assert_eq!(r07.value, Some(1.0));
        assert_eq!(r07.status, StatusV2::Met);

        let spm004 = json!({"code":"SPM-004","target_operator":"≥","target_value":1,"target_text":"1 Tim","unit_of_measure":"tim","calculation_config":{"method":"manual_value"}});
        assert_eq!(
            evaluate_month_v2(&spm004, &json!({"value":1}), &[], 1).status,
            StatusV2::Met
        );

        let spm033 = json!({"code":"SPM-033","target_operator":"=","target_value":0,"target_text":"0%","unit_of_measure":"persen","calculation_config":{"method":"ratio","multiplier":100}});
        assert_eq!(
            evaluate_month_v2(&spm033, &json!({"numerator":0,"denominator":100}), &[], 1).status,
            StatusV2::Met
        );

        let spm066 = json!({"code":"SPM-066","target_operator":"≤","target_value":20,"target_text":"≤ 20%","unit_of_measure":"persen","calculation_config":{"method":"ratio","multiplier":100}});
        assert_eq!(
            evaluate_month_v2(&spm066, &json!({"numerator":15,"denominator":100}), &[], 1).status,
            StatusV2::Met
        );
    }

    #[test]
    fn weighted_pooling_and_zero_denominator_na() {
        let ind = json!({"target_operator":"≥","target_value":80,"unit_of_measure":"persen","calculation_config":{"method":"ratio","multiplier":100}});
        let m1 = evaluate_month_v2(&ind, &json!({"numerator":1,"denominator":1}), &[], 1);
        let m2 = evaluate_month_v2(&ind, &json!({"numerator":0,"denominator":9}), &[], 2);
        let m3 = evaluate_month_v2(&ind, &json!({"numerator":0,"denominator":0}), &[], 3);
        assert_eq!(m3.status, StatusV2::NotApplicable);
        let agg = aggregate_range_v2(&ind, &[m1, m2, m3], 1, 12);
        assert_eq!(agg.value, Some(10.0));
        assert_eq!(agg.months_assessed, 2);
        assert_eq!(agg.months_na, 1);
    }

    #[test]
    fn anomaly_guards_numerator_gt_denominator_and_unit_mixing() {
        let spm016 = json!({"code":"SPM-016","target_operator":"≥","target_value":100,"unit_of_measure":"persen","calculation_config":{"method":"ratio","multiplier":100}});
        let r16 = evaluate_month_v2(&spm016, &json!({"numerator":166,"denominator":164}), &[], 1);
        assert_eq!(r16.status, StatusV2::Met);
        assert_eq!(r16.anomalies.len(), 1);
        assert_eq!(
            r16.anomalies[0].kind,
            AnomalyKind::NumeratorExceedsDenominator
        );

        let spm005 = json!({"code":"SPM-005","target_operator":"≤","target_value":5,"unit_of_measure":"minutes","calculation_config":{"method":"time_average"}});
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
    fn autosync_direct_complement_and_weighted_multi_unit() {
        let live = vec![
            QualityLiveRow {
                code: "14.4".into(),
                room_name: "RANAK".into(),
                month: 1,
                numerator: 8.0,
                denominator: 10.0,
            },
            QualityLiveRow {
                code: "18.4".into(),
                room_name: "RBEDAH".into(),
                month: 1,
                numerator: 90.0,
                denominator: 100.0,
            },
            QualityLiveRow {
                code: "13.2".into(),
                room_name: "RM".into(),
                month: 1,
                numerator: 5.0,
                denominator: 100.0,
            },
        ];
        let spm019 = json!({
            "code":"SPM-019","source_mode":"quality_linked","target_operator":"≥","target_value":80,"unit_of_measure":"persen",
            "calculation_config":{"method":"ratio","multiplier":100},
            "source_config":{"enabled":true,"transform":"weighted_multi_unit","quality_codes":["14.4","18.4"]}
        });
        let r19 = evaluate_month_v2(&spm019, &json!({}), &live, 1);
        assert!((r19.value.unwrap() - (98.0 / 110.0 * 100.0)).abs() < 1e-6);
        assert_eq!(r19.status, StatusV2::Met);

        let spm069 = json!({
            "code":"SPM-069","source_mode":"quality_linked","target_operator":"≥","target_value":100,"unit_of_measure":"persen",
            "calculation_config":{"method":"ratio","multiplier":100},
            "source_config":{"enabled":true,"transform":"complement_ratio","quality_codes":["13.2"]}
        });
        let r69 = evaluate_month_v2(&spm069, &json!({}), &live, 1);
        assert_eq!(r69.value, Some(95.0));
        assert_eq!(r69.status, StatusV2::NotMet);
    }
}
