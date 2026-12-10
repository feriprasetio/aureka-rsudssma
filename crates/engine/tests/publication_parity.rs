use aureka_engine::publication::{
    IndicatorResult, PublicCount, build_public_inm, national_code, safe_partition,
};
use serde_json::{Value, json};

fn equivalent(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.get(k).is_some_and(|w| equivalent(v, w)))
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(v, w)| equivalent(v, w))
        }
        _ => a == b,
    }
}

#[test]
#[ignore = "requires exact source fixture"]
fn source_publication_parity() {
    let path = std::env::var("AUREKA_PUBLICATION_FIXTURE").unwrap();
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let titles = fixture["titles"].as_array().unwrap();
    for c in titles {
        assert_eq!(
            national_code(c["input"].as_str().unwrap()),
            c["expected"].as_str()
        );
    }
    let partitions = fixture["partitions"].as_array().unwrap();
    for c in partitions {
        let rows: Vec<PublicCount> = serde_json::from_value(c["input"].clone()).unwrap();
        assert!(equivalent(&json!(safe_partition(&rows)), &c["expected"]));
    }
    let publications = fixture["publications"].as_array().unwrap();
    for c in publications {
        let rows: Vec<IndicatorResult> = serde_json::from_value(c["input"].clone()).unwrap();
        let actual = match build_public_inm(&rows, 2026, c["month"].as_i64().unwrap() as i32) {
            Ok(value) => json!({"ok":value}),
            Err(error) => json!({"error":error.message()}),
        };
        assert!(
            equivalent(&actual, &c["expected"]),
            "case {}: actual {actual}",
            c["name"]
        );
    }
    assert!(titles.len() > 20 && partitions.len() > 100 && publications.len() > 100);
    println!(
        "AUREKA_PUBLICATION_PARITY=[{}, {}, {}]",
        titles.len(),
        partitions.len(),
        publications.len()
    );
}
