use aureka_engine::tabular as t;
use serde_json::{Value, json};

#[test]
#[ignore = "requires source fixture"]
fn source_tabular_parity() {
    let path = std::env::var("AUREKA_TABULAR_FIXTURE").unwrap();
    let f: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for c in f["paste"].as_array().unwrap() {
        let allowed: Vec<String> = serde_json::from_value(c["allowed"].clone()).unwrap();
        assert_eq!(
            json!(t::paste(c["text"].as_str().unwrap(), &allowed)),
            c["expected"],
            "{c}"
        );
    }
    for c in f["columns"].as_array().unwrap() {
        let cols = t::detect_columns(c["cells"].as_array().unwrap());
        assert_eq!(json!(cols), c["detected"]);
        assert_eq!(
            json!(t::rule_column(&cols, "Sheet 1", 2, &c["rule"])),
            c["expected"],
            "{c}"
        );
    }
    for c in f["retry"].as_array().unwrap() {
        assert_eq!(
            json!(t::retry_size(
                &c["error"],
                c["current"].as_u64().unwrap(),
                c["minimum"].as_u64().unwrap()
            )),
            c["expected"],
            "{c}"
        );
    }
    for c in f["csv"].as_array().unwrap() {
        let rows: Vec<Vec<Value>> = serde_json::from_value(c["rows"].clone()).unwrap();
        assert_eq!(
            t::csv_table(c["headers"].as_array().unwrap(), &rows),
            c["expected"].as_str().unwrap(),
            "{c}"
        );
    }
    let counts = ["paste", "columns", "retry", "csv"].map(|k| f[k].as_array().unwrap().len());
    println!("AUREKA_TABULAR_PARITY={counts:?}");
}
