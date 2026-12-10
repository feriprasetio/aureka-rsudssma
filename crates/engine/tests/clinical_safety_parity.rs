use aureka_engine::{clinical_pathway, incident_grading, patient_analytics};
use serde_json::Value;

// JSON numeric types are representation-independent (e.g. 80 and 80.0).
// Compare exact numeric values, not a widened tolerance.
fn same_json(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.get(k).is_some_and(|w| same_json(v, w)))
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(v, w)| same_json(v, w))
        }
        _ => a == b,
    }
}

#[test]
#[ignore = "requires generated synthetic fixture from pinned source"]
fn clinical_safety_source_parity() {
    let path = std::env::var("AUREKA_CLINICAL_FIXTURE").unwrap();
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for case in fixture["pathway"].as_array().unwrap() {
        let input = serde_json::from_value(case["input"].clone()).unwrap();
        let actual = serde_json::to_value(clinical_pathway::calculate(&input)).unwrap();
        assert!(same_json(&actual, &case["expected"]), "pathway: {case}");
    }
    for case in fixture["grading"].as_array().unwrap() {
        let input = serde_json::from_value(case["input"].clone()).unwrap();
        assert_eq!(
            serde_json::to_value(incident_grading::grade(&input)).unwrap(),
            case["expected"]
        );
    }
    for case in fixture["analytics"].as_array().unwrap() {
        let year = case["year"].as_i64().unwrap() as i32;
        let room = case["room_id"].as_i64();
        let outcome = patient_analytics::validate(&case["input"], year, room);
        let code = outcome.map_or_else(|e| e.code(), |()| "ok");
        assert_eq!(Some(code), case["expected"].as_str());
    }
    for case in fixture["coverage"].as_array().unwrap() {
        let observed = case["observed"].as_f64().unwrap();
        let eligible = case["eligible"].as_f64().unwrap();
        assert_eq!(
            patient_analytics::coverage(observed, eligible),
            case["expected"].as_f64()
        );
    }
    let counts = ["pathway", "grading", "analytics", "coverage"]
        .map(|key| fixture[key].as_array().unwrap().len());
    assert!(counts[0] >= 100 && counts[1] >= 100 && counts[2] >= 20 && counts[3] >= 20);
    println!("AUREKA_CLINICAL_PARITY={counts:?}");
}
