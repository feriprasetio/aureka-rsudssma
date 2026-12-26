use aureka_engine::{indicator, logbook_form::*, pharmacy::*, quality_results};
use serde_json::{Value, json};
fn list(v: &Value) -> &[Value] {
    v.as_array().unwrap()
}
fn string(v: &Value) -> &str {
    v.as_str().unwrap()
}
fn compare(a: &Value, b: &Value, key: &str) {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{key}");
            for (k, v) in b {
                compare(&a[k], v, &format!("{key}/{k}"))
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{key}");
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                compare(x, y, &format!("{key}/{i}"))
            }
        }
        (Value::Number(a), Value::Number(b)) => assert!(
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-9,
            "{key}: {a} vs {b}"
        ),
        _ => assert_eq!(a, b, "{key}"),
    }
}
fn read(name: &str) -> Value {
    let dir =
        std::env::var("AUREKA_QUALITY_CACHE").expect("Run audit/quality-parity/extract.mjs first");
    serde_json::from_reader(std::fs::File::open(std::path::Path::new(&dir).join(name)).unwrap())
        .unwrap()
}
#[test]
fn ambiguity_and_missing_codes() {
    let p = json!({"options_json":[{"label":"A","code":1},{"label":"a","code":2},{"label":"B","code":null}]});
    let opts = choices(
        &p,
        &[
            "Ａ".into(),
            "A (code 2)".into(),
            "a (code 7)".into(),
            "B".into(),
        ],
    );
    assert!(opts[0].source_only && opts[0].review_required && opts[0].code.is_none());
    assert_eq!(opts[1].code, Some(2));
    assert!(opts[2].source_only && opts[2].code.is_none());
    assert!(!opts[3].source_only && opts[3].code.is_none());
    assert_eq!(selected(&opts, &json!({"answer":"unknown"})), None);
    assert!(complete(&p, &json!({"answer":"B","code":null})));
    assert!(!complete(&p, &json!({"answer":"B","code":1})));
    assert!(!applicable("audit medis tidak dikenal", "Stroke"));
    assert!(!applicable("audit medis Diabetes Mellitus", "admis"));
    assert!(applicable("audit medis Tuberkulosis", "ＴＢＣ"));
    assert_eq!(high_alert(Some(f64::INFINITY), Some(2.)), None);
    assert_eq!(aggregate(&[], "5.3", Stream::Inpatient).rate, None);
}

#[test]
fn coded_direction_exclusion_and_dbd_audit_medis() {
    // Positive indicator (= 100%, Code 1) e.g. Room 27 #12 Tidak Diamputasi
    let pos_eq = json!({
        "target_operator": "=",
        "target_value": 100,
        "schema_json": {"indicator_direction": "positive"},
        "options_json": [
            {"code": 1, "label": "Tidak Diamputasi (Code 1)"},
            {"code": 2, "label": "Dilakukan Amputasi (Indikasi Vital) (Code 2)"},
            {"code": 3, "label": "Dilakukan Amputasi (Keterlambatan) (Code 3)"},
            {"code": null, "label": "Tidak dilakukan (Tidak ada intruksi DPJP atau indikasi)"}
        ]
    });
    // Non-coded option is excluded from denominator
    let ev = evaluate_coded_answers(
        &pos_eq,
        &[
            "Tidak Diamputasi (Code 1)",
            "Tidak Diamputasi (Code 1)",
            "Tidak dilakukan (Tidak ada intruksi DPJP atau indikasi)",
        ],
    );
    assert!(!ev.lower_is_better);
    assert_eq!(ev.numerator, 2);
    assert_eq!(ev.denominator, 2);
    assert_eq!(ev.rate, Some(100.0));
    assert_eq!(ev.status, Some("Terpenuhi"));

    // Positive indicator (>= 80%, Code 1)
    let pos_gte = json!({
        "target_operator": ">=",
        "target_value": 80,
        "schema_json": {"indicator_direction": "positive"},
        "options_json": []
    });
    let ev2 = evaluate_coded_answers(
        &pos_gte,
        &[
            "Visite Hari Kerja (06.00-14.00) (Code 1)",
            "Visite Hari Kerja (06.00-14.00) (Code 1)",
            "Visite Hari Kerja (06.00-14.00) (Code 1)",
            "Visite Hari Kerja (06.00-14.00) (Code 1)",
            "Tidak Visite (Code 3)",
            "Visite Hari Libur",
            "Divisitekan Spesialis Lain",
        ],
    );
    assert_eq!(ev2.numerator, 4);
    assert_eq!(ev2.denominator, 5);
    assert_eq!(ev2.rate, Some(80.0));
    assert_eq!(ev2.status, Some("Terpenuhi"));

    // Negative indicator (<= 5%, Code 3) and (= 0%, Code 3)
    let neg_lte = json!({
        "target_operator": "<=",
        "target_value": 5,
        "schema_json": {"indicator_direction": "negative"},
        "options_json": []
    });
    let ev3 = evaluate_coded_answers(
        &neg_lte,
        &[
            "Tepat Waktu (Code 1)",
            "Alasan Medis (Code 2)",
            "Kelalaian (Code 3)",
            "Bukan Sampling Plebotomi",
        ],
    );
    assert!(ev3.lower_is_better);
    assert_eq!(ev3.numerator, 1);
    assert_eq!(ev3.denominator, 3);
    assert_eq!(ev3.rate, Some(33.33));
    assert_eq!(ev3.status, Some("Tidak"));

    let neg_zero = json!({
        "target_operator": "=",
        "target_value": 0,
        "schema_json": {"indicator_direction": "negative"},
        "options_json": []
    });
    let ev4 = evaluate_coded_answers(
        &neg_zero,
        &["Tanpa Kendala (Code 1)", "Kondisi Force Majeure (Code 2)"],
    );
    assert_eq!(ev4.numerator, 0);
    assert_eq!(ev4.denominator, 2);
    assert_eq!(ev4.rate, Some(0.0));
    assert_eq!(ev4.status, Some("Terpenuhi"));

    // Audit Medis DBD / DHF (Room 22 Rawat Inap Anak)
    assert!(applicable("(IMP-Unit) Audit Medis DBD", "DBD grade II"));
    assert!(applicable("(IMP-Unit) Audit Medis DBD", "DHF anak"));
    assert!(applicable(
        "(IMP-Unit) Audit Medis DBD",
        "Demam Berdarah Dengue"
    ));
    assert!(applicable("(IMP-Unit) Audit Medis DBD", "DSS syok"));
    assert!(!applicable("(IMP-Unit) Audit Medis DBD", "Pneumonia"));
}
#[test]
#[ignore = "Pinned source checkout, run via audit/quality-parity/extract.mjs"]
fn all_quality_profiles() {
    compare_forms("profiles.json");
}
#[test]
#[ignore = "Isolated post-snapshot migration replay"]
fn revised_quality_profiles() {
    compare_forms("revised-forms.json");
}
fn compare_forms(file: &str) {
    let other = read("other.json");
    let mut count = 0;
    let forms = read(file);
    assert!(!list(&forms).is_empty());
    for case in list(&forms) {
        let mut p = case["profile"].clone();
        let id = string(&p["code"]).to_string();
        p["id"] = json!(format!("synthetic-{id}"));
        let grain: Grain = serde_json::from_value(p["measurement_grain"].clone()).unwrap();
        assert_eq!(json!(grain), p["measurement_grain"]);
        assert_eq!(measurement(&p), case["kind"], "{id}");
        compare(&json!(indicator::read_target(&p)), &case["target"], &id);
        let opts = choices(
            &p,
            &serde_json::from_value::<Vec<String>>(case["labels"].clone()).unwrap(),
        );
        assert_eq!(json!(opts), case["options"], "{id}");
        assert_eq!(should_use_dropdown(&p), case["dropdown"], "{id}");
        assert_eq!(initial(&p), case["initial"], "{id}");
        for (i, a) in list(&case["answers"]).iter().enumerate() {
            let r = &a["r"];
            assert_eq!(show_choices(&p, r, &opts), a["generic"], "{id}/{i}");
            assert_eq!(complete(&p, r), a["complete"], "{id}/{i}");
            assert_eq!(
                selected(&opts, r).map_or(-1, |n| n as i64),
                a["select"],
                "{id}/{i}"
            );
            count += 1;
        }
        for (j, d) in list(&other["dx"]).iter().enumerate() {
            assert_eq!(
                applicable(string(&p["indicator_type"]), string(d)),
                case["eligibility"][j],
                "{id}/{j}"
            );
        }
        if let Some(expected) = case["individual"].as_array() {
            assert_eq!(expected.len(), list(&case["rows"]).len());
            for (i, row) in list(&case["rows"]).iter().enumerate() {
                check_observation(&p, row, &expected[i], i);
            }
        }
        for (i, include) in [false, true].into_iter().enumerate() {
            let mut result = quality_results::calculate_results(
                std::slice::from_ref(&p),
                list(&case["rows"]),
                2026,
                include,
            )
            .unwrap()
            .remove(0);
            result.as_object_mut().unwrap().remove("profile");
            compare(&result, &case["expected"][i], &id);
        }
    }
    println!("{count} response checks");
}
use indicator::measurement_kind as measurement;
#[test]
#[ignore = "External source reference fixture"]
fn source_choices_and_pharmacy() {
    let other = read("other.json");
    let x = &other["extra"];
    assert_eq!(
        json!(choices(
            &json!({"options_json":x["master"]}),
            &serde_json::from_value::<Vec<String>>(x["labels"].clone()).unwrap()
        )),
        x["options"]
    );
    for a in list(&other["high"]) {
        let counts = high_alert(a[0].as_f64(), a[1].as_f64())
            .map(|(n, d)| json!({"numerator":n,"denominator":d}));
        compare(&json!(counts), &a[2], "5.3");
    }
    for case in list(&other["pharmacy"]) {
        let id = string(&case["code"]);
        let totals =
            [Stream::Outpatient, Stream::Inpatient].map(|s| aggregate(list(&case["rows"]), id, s));
        compare(&json!(totals), &case["totals"], id);
        compare(&json!(totals[0].combined(totals[1])), &case["combined"], id);
    }
}
#[test]
#[ignore = "Source layout input from the pinned workspace"]
fn all_layouts() {
    use aureka_engine::logbook_layout::{computed, field_kind, headers};
    let cases = read("layout.json");
    let units = read("units.json");
    assert_eq!(list(&cases["cases"]).len(), list(&units).len());
    for c in list(&cases["cases"]) {
        let l = &c["layout"];
        let room = l["roomId"].as_u64().unwrap() as u32;
        let unit = list(&units).iter().find(|u| u["room"] == room).unwrap();
        let fields: Vec<String> = serde_json::from_value(l["fields"].clone()).unwrap();
        assert_eq!(
            json!(headers(room, &fields)),
            unit["headers"],
            "room {room}"
        );
        assert_eq!(fields.len(), list(&unit["fields"]).len());
        for (i, f) in fields.iter().enumerate() {
            assert_eq!(*f, unit["fields"][i]["label"]);
            assert_eq!(
                field_kind(f, l),
                unit["fields"][i]["kind"],
                "room {room} field {i}"
            );
        }
        for v in list(&c["computed"]) {
            assert_eq!(
                json!(computed(string(&v["field"]), &v["data"], "2026-01-01")),
                v["expected"],
                "room {room}"
            );
        }
    }
    assert_eq!(
        computed("LOS", &json!({"Tanggal Masuk":"2025-02-29"}), "2025-03-01"),
        None
    );
}

#[test]
#[ignore = "Per-response oracle from the reconciled source"]
fn individual_observations() {
    let profiles = read("profiles.json");
    let expected = read("observations.json");
    assert_eq!(list(&profiles).len(), list(&expected["cases"]).len());
    for (case, oracle) in list(&profiles).iter().zip(list(&expected["cases"])) {
        let mut p = case["profile"].clone();
        assert_eq!(p["code"], oracle["code"]);
        p["id"] = json!(format!("synthetic-{}", p["code"]));
        assert_eq!(list(&case["rows"]).len(), list(&oracle["results"]).len());
        for (i, row) in list(&case["rows"]).iter().enumerate() {
            check_observation(&p, row, &oracle["results"][i], i);
        }
    }
}
#[test]
#[ignore = "Pinned standard workbook mapping oracle"]
fn mapped_workbooks() {
    use aureka_engine::mapped_workbook::*;
    let data = read("workbook.json");
    for a in list(&data["dates"]) {
        assert_eq!(json!(room_date(a[0].as_u64().unwrap() as u32)), a[1]);
    }
    for a in list(&data["headers"]) {
        assert_eq!(json!(header(string(&a[0]))), a[1]);
    }
    for a in list(&data["columns"]) {
        for t in list(&a[1]) {
            let cols = t.get(2).unwrap_or(&a[0]);
            assert_eq!(
                exact_column(list(cols), string(&t[0])).unwrap_or_default(),
                t[1]
            );
        }
    }
    for a in list(&data["choices"]) {
        assert_eq!(json!(read_choice(string(&a[0]))), a[1]);
    }
    for a in list(&data["times"]) {
        compare(
            &json!(elapsed_minutes(string(&a[0]), &a[1], string(&a[2]), &a[3])),
            &a[4],
            "elapsed",
        );
    }
}

fn check_observation(p: &Value, row: &Value, expected: &Value, i: usize) {
    let result = quality_results::calculate_results(
        std::slice::from_ref(p),
        std::slice::from_ref(row),
        2026,
        true,
    )
    .unwrap()
    .remove(0);
    let actual = json!([
        result["annualNumerator"],
        result["annualDenominator"],
        result["annualRate"],
        result["observations"],
        result["targetMet"]
    ]);
    compare(&actual, expected, &format!("{}/{i}", p["code"]));
}
