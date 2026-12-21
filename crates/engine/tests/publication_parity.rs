use aureka_engine::publication::{
    IndicatorResult, NATIONAL, NATIONAL_GROUPS, PublicCount, build_public_inm, national_catalog,
    national_code, safe_partition,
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
    assert_eq!(fixture["national"], json!(NATIONAL));
    for (index, (label, codes)) in NATIONAL_GROUPS.iter().enumerate() {
        assert_eq!(
            fixture["groups"][index],
            json!({"label":label,"codes":codes})
        );
    }
    assert_eq!(
        fixture["groups"].as_array().unwrap().len(),
        NATIONAL_GROUPS.len()
    );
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

#[test]
fn national_search_intersects_the_partition_in_catalog_order() {
    let mut all = vec![];
    for i in 0..NATIONAL_GROUPS.len() {
        all.extend(national_catalog("", Some(i)));
    }
    let mut expected = NATIONAL;
    expected.sort();
    all.sort();
    assert_eq!(all, expected);
    assert_eq!(national_catalog("  TaNGan   kkt ", Some(0)), [NATIONAL[0]]);
    assert!(national_catalog("KKT", Some(1)).is_empty());
    assert!(national_catalog("", Some(4)).is_empty());
    assert_eq!(national_catalog(" ", None), NATIONAL);
}
