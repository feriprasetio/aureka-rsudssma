use aureka_engine::{clinical_contracts as c, profile_versions as p, workbook as w};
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
#[ignore = "requires exact baseline fixture"]
fn source_integration_contract_parity() {
    let path = std::env::var("AUREKA_INTEGRATION_FIXTURE").unwrap();
    let f: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for row in f["workbook"].as_array().unwrap() {
        let fields: Vec<String> = serde_json::from_value(row["fields"].clone()).unwrap();
        let observations: Vec<String> =
            serde_json::from_value(row["observations"].clone()).unwrap();
        assert_eq!(
            json!(w::material_row(&row["values"], &fields, &observations)),
            row["expected"],
            "{row}"
        );
    }
    for row in f["versions"].as_array().unwrap() {
        let rows = row["rows"].as_array().unwrap();
        assert!(
            same(&json!(p::resolve(rows, &row["anchor"])), &row["resolved"]),
            "{row}"
        );
        assert!(
            same(
                &json!(p::compare(&row["anchor"], &row["after"])),
                &row["compared"]
            ),
            "{row}"
        );
    }
    for row in f["contracts"].as_array().unwrap() {
        let value = &row["input"];
        let actual = match row["kind"].as_str().unwrap() {
            "cost" => c::clinical_cost(value, "synthetic"),
            "event" => c::clinical_event_summary(value, 2026, Some(6)),
            "journey" => c::clinical_journey(value, 2026, Some(6)),
            "risk" => c::risk_effectiveness(value, "synthetic"),
            _ => panic!("unknown fixture"),
        };
        assert_eq!(json!(actual), row["expected"], "{row}");
    }
    let counts = ["workbook", "versions", "contracts"].map(|k| f[k].as_array().unwrap().len());
    assert!(counts[0] > 100 && counts[1] > 100 && counts[2] > 100);
    println!("AUREKA_INTEGRATION_CONTRACT_PARITY={counts:?}");
}
