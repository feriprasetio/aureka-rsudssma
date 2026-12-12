use aureka_engine::{nara_artifacts as n, workbook_routing as w};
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
fn source_nara_workbook_parity() {
    let f: Value = serde_json::from_str(
        &std::fs::read_to_string(std::env::var("AUREKA_NARA_WORKBOOK_FIXTURE").unwrap()).unwrap(),
    )
    .unwrap();
    for c in f["tables"].as_array().unwrap() {
        assert!(
            same(
                &json!(n::read_tables(c["input"].as_str().unwrap())),
                &c["expected"]
            ),
            "{c}"
        );
    }
    for c in f["visuals"].as_array().unwrap() {
        let p = n::parse_visual(c["input"].as_str().unwrap());
        assert!(same(&json!(p), &c["expected"]), "{c}");
        assert!(
            same(&json!(p.visual.as_ref().map(n::visual_table)), &c["table"]),
            "{c}"
        );
    }
    for c in f["workbooks"].as_array().unwrap() {
        let hint = w::classify(c["name"].as_str().unwrap());
        assert!(same(&json!(hint), &c["hint"]), "{c}");
        let sheets: Vec<String> = serde_json::from_value(c["sheets"].clone()).unwrap();
        assert_eq!(
            json!(w::standard(
                hint.as_ref(),
                c["room"].as_u64().unwrap() as u32,
                &sheets
            )),
            c["standard"],
            "{c}"
        );
    }
    for c in f["logbookRouting"].as_array().unwrap() {
        let actual: Vec<_> = w::logbook_routing_blockers(
            c["name"].as_str().unwrap(),
            c["room"].as_u64().unwrap() as u32,
            c["year"].as_u64().unwrap() as u32,
        )
        .into_iter()
        .map(|blocker| match blocker {
            w::LogbookRoutingBlocker::YearMismatch(year) => json!(["year", year]),
            w::LogbookRoutingBlocker::AnnualMaster => json!(["master"]),
            w::LogbookRoutingBlocker::OtherRoom { id, label } => json!(["room", id, label]),
        })
        .collect();
        assert_eq!(json!(actual), c["blockers"], "{c}");
    }
    let keys = ["tables", "visuals", "workbooks", "logbookRouting"];
    println!(
        "AUREKA_NARA_WORKBOOK_PARITY={:?}",
        keys.map(|k| f[k].as_array().unwrap().len())
    );
}
