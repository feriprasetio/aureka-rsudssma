use aureka_engine::{
    encounter_trace as e, governance as g, oppe_score as o, workforce_contracts as w,
};
use serde_json::{Value, json};
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w)))
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(v, w)| same(v, w))
        }
        _ => a == b,
    }
}
#[test]
#[ignore = "requires exact source fixtures"]
fn source_governance_workforce_parity() {
    let f: Value = serde_json::from_str(
        &std::fs::read_to_string(std::env::var("AUREKA_GOVERNANCE_FIXTURE").unwrap()).unwrap(),
    )
    .unwrap();
    for c in f["governance"].as_array().unwrap() {
        let rows: Vec<g::Action> = serde_json::from_value(c["rows"].clone()).unwrap();
        let visible: Vec<String> = serde_json::from_value(c["visible"].clone()).unwrap();
        assert!(
            same(&json!(g::review(&rows, "2026-12-10")), &c["expected"]),
            "{c}"
        );
        assert!(
            same(
                &json!(g::scoped_actions(c["rows"].as_array().unwrap(), &visible)),
                &c["scoped"]
            ),
            "{c}"
        );
    }
    for c in f["oppe"].as_array().unwrap() {
        let b: Vec<o::ManualItem> = serde_json::from_value(c["behavior"].clone()).unwrap();
        let p: Vec<o::ManualItem> = serde_json::from_value(c["professionalism"].clone()).unwrap();
        let clinical: Vec<o::ClinicalItem> = serde_json::from_value(c["clinical"].clone()).unwrap();
        assert!(
            same(
                &json!(o::build(
                    &b,
                    &p,
                    &clinical,
                    c["quarter"].as_i64().unwrap() as i32
                )),
                &c["expected"]
            ),
            "{c}"
        );
    }
    for c in f["contracts"].as_array().unwrap() {
        let v = &c["input"];
        let actual = match c["kind"].as_str().unwrap() {
            "training" => w::training_detail("event", &v["participants"], &v["certificates"]),
            "training_snapshot" => w::training_snapshot(v, "event", "participant"),
            "orientation" => w::orientation_snapshot(v, "event", "participant"),
            "education" => w::staff_education(v, "staff"),
            "sources" => w::sources(v),
            "links" => w::links(v),
            "encounter" => e::approved_encounters(v, 2026, Some(6)),
            "trace" => e::incident_trace(v, "incident"),
            _ => panic!("unknown contract"),
        };
        assert_eq!(json!(actual), c["expected"], "{c}");
    }
    for c in f["relations"].as_array().unwrap() {
        assert!(
            same(
                &json!(g::visible_risk_relations(
                    c["rows"].as_array().unwrap(),
                    c["edges"].as_array().unwrap(),
                    c["id"].as_str().unwrap()
                )),
                &c["expected"]
            ),
            "{c}"
        );
    }
    println!(
        "AUREKA_GOVERNANCE_PARITY={:?}",
        ["governance", "oppe", "contracts", "relations"].map(|k| f[k].as_array().unwrap().len())
    );
}
