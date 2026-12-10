//! Clinical Pathway audit scoring based on the immutable published template.
//! This is distinct from official INM PPA compliance calculation.
use serde_json::{Value, json};
use std::collections::HashSet;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidAudit;

fn array(v: &Value) -> Result<&[Value], InvalidAudit> {
    if v.is_null() {
        Ok(&[])
    } else {
        v.as_array().map(Vec::as_slice).ok_or(InvalidAudit)
    }
}
fn bool_value(v: &Value, default: bool) -> Result<bool, InvalidAudit> {
    match v {
        Value::Null => Ok(default),
        Value::Bool(b) => Ok(*b),
        Value::String(s) if s == "true" => Ok(true),
        Value::String(s) if s == "false" => Ok(false),
        _ => Err(InvalidAudit),
    }
}
fn threshold(v: &Value, default: f64) -> Result<f64, InvalidAudit> {
    if v.is_null() || v.as_str() == Some("") {
        return Ok(default);
    }
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        .filter(|n| n.is_finite() && (0.0..=100.0).contains(n))
        .ok_or(InvalidAudit)
}
fn nonempty(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.trim_matches(' ').is_empty())
}
fn rate(n: u64, d: u64) -> Option<f64> {
    if d == 0 {
        None
    } else {
        Some(((u128::from(n) * 10000 + u128::from(d) / 2) / u128::from(d)) as f64 / 100.0)
    }
}
#[derive(Default)]
struct Counts {
    selected: u64,
    expected: u64,
    filled: u64,
    done: u64,
    not_done: u64,
    na: u64,
}
impl Counts {
    fn cell(&mut self, answer: &Value) {
        self.expected += 1;
        match answer["status"].as_str() {
            Some("done") => {
                self.filled += 1;
                self.done += 1;
            }
            Some("not_done") => {
                self.filled += 1;
                self.not_done += 1;
            }
            Some("not_applicable") => {
                self.filled += 1;
                self.na += 1;
            }
            _ => {}
        }
    }
}
/// Candidate port of recalculate_clinical_pathway_audit's scoring portion.
/// The repository must resolve/lock the snapshot and own validation metadata.
pub fn recalculate(
    template: &Value,
    selected: &Value,
    answers: &Value,
    inclusion: &Value,
    phases: &Value,
    variations: &Value,
) -> Result<Value, InvalidAudit> {
    if !template.is_object()
        || ![selected, answers, inclusion, variations]
            .iter()
            .all(|v| v.is_object())
    {
        return Err(InvalidAudit);
    }
    let phases = array(phases)?;
    let rules = &template["scoring_rules"];
    let completion_threshold = threshold(&rules["completion_threshold_pct"], 85.0)?;
    let compliance_target = threshold(&rules["compliance_target_pct"], 100.0)?;
    let variation_required = bool_value(&rules["variation_required"], true)?;
    let basis = format!(
        "{} {}",
        template["code"].as_str().unwrap_or(""),
        template["name"].as_str().unwrap_or("")
    )
    .to_lowercase();
    let stroke = ["stroke", "iskemik", "haemor", "hemorag", "hemorrh"]
        .iter()
        .any(|s| basis.contains(s));
    let surgery = [
        "seksio sesarea",
        "caesarean",
        "cesarean",
        "histerektomi",
        "mastektomi",
        "soft tissue tumor",
        "stt",
    ]
    .iter()
    .any(|s| basis.contains(s));
    let distinct: HashSet<&str> = phases.iter().filter_map(Value::as_str).collect();
    if distinct.len() > 3 || phases.iter().any(|v| !v.is_string()) {
        return Err(InvalidAudit);
    }
    let mut counts = Counts::default();
    let items = array(&template["items"])?;
    if items.len() > 1000 || phases.len() > 100 {
        return Err(InvalidAudit);
    }
    let mut item_ids = HashSet::new();
    for item in items {
        let id = item["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(InvalidAudit)?;
        if !item_ids.insert(id) {
            return Err(InvalidAudit);
        }
        if !bool_value(&selected[id], false)? {
            continue;
        }
        counts.selected += 1;
        let schedule = array(&item["schedule"])?;
        if schedule.len() > 1000 {
            return Err(InvalidAudit);
        }
        let mut scheduled = HashSet::new();
        for slot in schedule {
            if matches!(slot["policy"].as_str(), Some("required" | "conditional")) {
                let day = slot["day"].as_str().ok_or(InvalidAudit)?;
                if !scheduled.insert(day) {
                    return Err(InvalidAudit);
                }
                counts.cell(&answers[id][day]);
            }
        }
        for phase in &distinct {
            if (*phase == "phase_h0" && stroke)
                || (matches!(*phase, "phase_preop" | "phase_intraop" | "phase_postop_h0")
                    && surgery)
            {
                if !scheduled.insert(*phase) {
                    return Err(InvalidAudit);
                }
                counts.cell(&answers[id][*phase]);
            }
        }
    }
    let variation_items = array(&variations["items"])?;
    let reviewed = bool_value(&variations["reviewed"], false)?;
    let variation_complete = !variation_required
        || (reviewed
            && variation_items.iter().all(|r| {
                ["date", "variation", "reason", "justification"]
                    .iter()
                    .all(|key| nonempty(&r[*key]))
            }));
    let (mut ready, mut included) = (true, true);
    for rule in array(&rules["inclusion_criteria"])? {
        let Some(id) = rule["id"].as_str() else {
            ready = false;
            included = false;
            continue;
        };
        match inclusion[id].as_bool() {
            None => {
                ready = false;
                included = false;
            }
            Some(answer) => {
                if answer != bool_value(&rule["expected"], true)? {
                    included = false;
                }
            }
        }
    }
    let completion = rate(counts.filled, counts.expected);
    let evaluation = counts.done + counts.not_done;
    let compliance = rate(counts.done, evaluation);
    let completion_pass = completion.is_some_and(|p| p >= completion_threshold);
    let compliance_pass = compliance.is_some_and(|p| p >= compliance_target);
    Ok(
        json!({"selected_item_count":counts.selected,"active_phase_count":phases.len(),
        "expected_cells":counts.expected,"filled_cells":counts.filled,"completion_pct":completion,
        "completion_threshold_pct":completion_threshold,"completion_pass":completion_pass,
        "evaluation_cells":evaluation,"compliant_cells":counts.done,"noncompliant_cells":counts.not_done,
        "not_applicable_cells":counts.na,"compliance_pct":compliance,"compliance_target_pct":compliance_target,
        "compliance_pass":compliance_pass,"inclusion_ready":ready,"included":ready&&included,
        "variation_count":variation_items.len(),"variation_required":variation_required,"variation_reviewed":reviewed,
        "variation_complete":variation_complete,"section_d_pass":ready&&included&&completion_pass&&compliance_pass&&variation_complete}),
    )
}
