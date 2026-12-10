use aureka_engine::spm::{aggregate_months, calculate_month};
use serde_json::Value;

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
#[ignore = "requires synthetic fixture generated from pinned SPM source"]
fn source_spm_parity() {
    let path = std::env::var("AUREKA_SPM_FIXTURE").unwrap();
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cases = fixture["monthly"].as_array().unwrap();
    for case in cases {
        let result = calculate_month(
            &case["indicator"],
            &case["input"],
            &case["summary"],
            case["month"].as_u64().unwrap() as u8,
        );
        let actual = serde_json::to_value(result).unwrap();
        assert!(
            same_json(&actual, &case["expected"]),
            "case: {case}; actual: {actual}"
        );
    }
    let annual = fixture["annual"].as_array().unwrap();
    for case in annual {
        let months: Vec<_> = case["months"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| {
                calculate_month(
                    &case["indicator"],
                    &m["input"],
                    &m["summary"],
                    m["month"].as_u64().unwrap() as u8,
                )
            })
            .collect();
        let actual = serde_json::to_value(aggregate_months(&case["indicator"], &months)).unwrap();
        assert!(
            same_json(&actual, &case["expected"]),
            "annual: {case}; actual: {actual}"
        );
    }
    assert!(cases.len() > 100 && annual.len() > 20);
    println!("AUREKA_SPM_PARITY=[{}, {}]", cases.len(), annual.len());
}
