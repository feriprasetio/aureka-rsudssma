use aureka_engine::safety_survey::{Response, aggregate};
use serde_json::{Value, json};

fn equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| equal(v, w)))
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(v, w)| equal(v, w))
        }
        _ => a == b,
    }
}

#[test]
#[ignore = "requires exact pinned source fixture"]
fn source_survey_parity() {
    let path = std::env::var("AUREKA_SURVEY_FIXTURE").unwrap();
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cases = fixture.as_array().unwrap();
    for c in cases {
        let rows: Vec<Response> = serde_json::from_value(c["input"].clone()).unwrap();
        let actual = match aggregate(&rows, c["minimum"].as_u64().unwrap() as usize) {
            Ok(v) => json!({"ok":v}),
            Err(_) => json!({"error":true}),
        };
        assert!(equal(&actual, &c["expected"]), "{c}");
    }
    assert!(cases.len() > 100);
    println!("AUREKA_SURVEY_PARITY={}", cases.len());
}
