use aureka_engine::indicator::*;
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
fn source_indicator_parity() {
    let p = std::env::var("AUREKA_INDICATOR_FIXTURE").unwrap();
    let f: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    for c in f["metadata"].as_array().unwrap() {
        let p = &c["profile"];
        let actual = c["actual"].as_f64();
        let v = json!({"kind":measurement_kind(p),"target":read_target(p),"compare":compare_target(p,actual,"="),"attainment":attainment_target(p),"observation":compare_observation(p,actual),"window":visit_window(p),"within":within_visit_window(p,c["time"].as_str().unwrap())});
        assert!(same(&v, &c["expected"]), "{c}: {v}");
    }
    for c in f["coverage"].as_array().unwrap() {
        let v = json!(monthly_coverage(
            c["results"].as_array().unwrap(),
            c["month"].as_u64().unwrap() as u8
        ));
        assert!(same(&v, &c["expected"]), "{c}: {v}");
    }
    let counts = ["metadata", "coverage"].map(|k| f[k].as_array().unwrap().len());
    assert!(counts[0] > 1000 && counts[1] > 100);
    println!("AUREKA_INDICATOR_PARITY={counts:?}");
}
