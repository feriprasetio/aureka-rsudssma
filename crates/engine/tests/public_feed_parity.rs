use aureka_engine::{
    public_feed::{Domain, closed_candidate_periods, public_aggregate, public_inm},
    publication::IndicatorResult,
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
#[ignore = "requires pinned source fixture"]
fn source_public_feed_parity() {
    let path = std::env::var("AUREKA_PUBLIC_FEED_FIXTURE").unwrap();
    let f: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for c in f["aggregates"].as_array().unwrap() {
        let domain = if c["domain"] == "safety" {
            Domain::Safety
        } else {
            Domain::Risk
        };
        assert!(
            same(
                &json!(public_aggregate(&c["input"], domain)),
                &c["expected"]
            ),
            "{c}"
        );
    }
    for c in f["inm"].as_array().unwrap() {
        let rows: Vec<IndicatorResult> = serde_json::from_value(c["input"].clone()).unwrap();
        let actual = match public_inm(&rows, 2026, c["month"].as_i64().unwrap() as i32) {
            Ok(v) => json!({"ok":v}),
            Err(e) => json!({"error":e.message()}),
        };
        assert!(same(&actual, &c["expected"]), "INM case: {}", c["name"]);
    }
    for c in f["periods"].as_array().unwrap() {
        let actual = match closed_candidate_periods(&c["input"], c["current"].as_str().unwrap()) {
            Ok(v) => json!({"ok":v}),
            Err(_) => json!({"error":true}),
        };
        assert_eq!(actual, c["expected"], "{c}");
    }
    let counts = ["aggregates", "inm", "periods"].map(|k| f[k].as_array().unwrap().len());
    assert!(counts[0] > 100 && counts[1] > 100 && counts[2] > 10);
    println!("AUREKA_PUBLIC_FEED_PARITY={counts:?}");
}
