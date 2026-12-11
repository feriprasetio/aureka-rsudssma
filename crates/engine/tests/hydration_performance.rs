//! Synthetic baseline parity and repeatable release-mode timing. No hospital data.
use aureka_engine::quality_results;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::hint::black_box;
use std::time::Instant;

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("").trim()
}

fn baseline_hydrate(
    profiles: &[Value],
    rows: &[Value],
    reviews: &[Value],
) -> Result<Vec<Value>, &'static str> {
    if rows.len() > 100000 || reviews.len() > 2_000_000 {
        return Err("source_cap");
    }
    let pmap: HashMap<&str, &Value> = profiles
        .iter()
        .map(|p| Ok((p["id"].as_str().ok_or("profile")?, p)))
        .collect::<Result<_, &str>>()?;
    if pmap.len() != profiles.len() {
        return Err("duplicate_profile");
    }
    let mut result = rows.to_vec();
    let mut indices = HashMap::new();
    for (i, r) in result.iter().enumerate() {
        let id = r["id"].as_str().ok_or("row")?.to_owned();
        if indices.insert(id, i).is_some() {
            return Err("duplicate_row");
        }
    }
    let approved = |s: &str| matches!(s, "classified" | "not_required");
    let mut decisions: HashMap<(String, String), (&Value, String)> = HashMap::new();
    for r in reviews {
        let id = r["record_id"].as_str().ok_or("review_record")?;
        let pid = r["indicator_id"].as_str().ok_or("review_profile")?;
        if !indices.contains_key(id) || !pmap.contains_key(pid) {
            return Err("foreign_review");
        }
        let status = s(&r["review_status"]).to_lowercase();
        let status = if status.is_empty() {
            "pending".to_owned()
        } else {
            status
        };
        let e = decisions
            .entry((id.to_owned(), pid.to_owned()))
            .or_insert((r, status.clone()));
        if !approved(&status) && approved(&e.1) {
            e.1 = status;
        }
    }
    for ((id, pid), (review, status)) in decisions {
        let row = &mut result[indices[&id]];
        let p = pmap[pid.as_str()];
        if row["room_id"] != p["room_id"] {
            return Err("foreign_room");
        }
        let code = p["code"].as_str().ok_or("code")?;
        let mut core = row["core_data"].as_object().cloned().unwrap_or_default();
        let mut vals = core
            .get("indicator_values")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let key = if vals.contains_key(code) {
            code
        } else if vals.contains_key(&pid) {
            &pid
        } else {
            code
        };
        if let Some(v) = vals.get_mut(key).filter(|v| v.is_object()) {
            v["review_status"] = json!(status);
        } else {
            let mut raw = review["raw_value"].as_object().cloned().unwrap_or_default();
            if raw.is_empty()
                && review["response_label"].is_null()
                && review["response_code"].is_null()
            {
                continue;
            }
            if raw.get("answer").is_none_or(Value::is_null) {
                raw.insert(
                    "answer".into(),
                    review
                        .get("response_label")
                        .filter(|v| !v.is_null())
                        .cloned()
                        .unwrap_or(json!("")),
                );
            }
            if raw.get("code").is_none_or(Value::is_null) {
                raw.insert("code".into(), review["response_code"].clone());
            }
            raw.insert("review_status".into(), json!(status));
            vals.insert(code.to_owned(), Value::Object(raw));
        }
        core.insert("indicator_values".into(), Value::Object(vals));
        row["core_data"] = Value::Object(core);
    }
    Ok(result)
}

fn fixture(n: usize) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    let profiles: Vec<Value> = (0..8)
        .map(|i| json!({"id":format!("profile-{i}"),"code":format!("c{i}"),"room_id":1}))
        .collect();
    let mut rows = Vec::with_capacity(n);
    let mut reviews = Vec::with_capacity(n * profiles.len());
    for i in 0..n {
        let id = format!("record-{i}");
        let mut vals = serde_json::Map::new();
        for j in 0..8 {
            vals.insert(
                format!("c{j}"),
                json!({"answer":"synthetic","numerator":1,"denominator":1}),
            );
            reviews.push(json!({"record_id":id,"indicator_id":format!("profile-{j}"),"review_status":if j % 3 == 0 {"pending"} else {"classified"}}));
        }
        rows.push(json!({"id":id,"room_id":1,"core_data":{"indicator_values":vals,"form_data":{"example":"synthetic only"}}}));
    }
    (profiles, rows, reviews)
}

#[test]
fn owned_hydration_matches_previous_algorithm() {
    let (profiles, mut rows, mut reviews) = fixture(25);
    rows[0]["core_data"]["indicator_values"]["c0"] = json!(null);
    reviews[0]["raw_value"] = json!({"answer":"synthetic replacement"});
    reviews
        .push(json!({"record_id":"record-1","indicator_id":"profile-1","review_status":"pending"}));
    let expected = baseline_hydrate(&profiles, &rows, &reviews).unwrap();
    assert_eq!(
        quality_results::hydrate_owned(&profiles, rows.clone(), &reviews).unwrap(),
        expected
    );
    assert_eq!(
        quality_results::hydrate(&profiles, &rows, &reviews).unwrap(),
        expected
    );
    reviews.push(json!({"record_id":"missing","indicator_id":"profile-1"}));
    assert!(quality_results::hydrate_owned(&profiles, rows, &reviews).is_err());
}

#[test]
#[ignore = "run explicitly in release mode; no flaky wall-clock assertion"]
fn benchmark_hydration() {
    let (profiles, rows, reviews) = fixture(5000);
    let expected = baseline_hydrate(&profiles, &rows, &reviews).unwrap();
    assert_eq!(
        quality_results::hydrate(&profiles, &rows, &reviews).unwrap(),
        expected
    );
    let mut before = Vec::new();
    let mut after = Vec::new();
    for _ in 0..5 {
        let input = rows.clone();
        let start = Instant::now();
        black_box(baseline_hydrate(&profiles, &input, &reviews).unwrap());
        before.push(start.elapsed().as_secs_f64() * 1000.0);
        let input = rows.clone();
        let start = Instant::now();
        black_box(quality_results::hydrate_owned(&profiles, input, &reviews).unwrap());
        after.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    before.sort_by(f64::total_cmp);
    after.sort_by(f64::total_cmp);
    println!(
        "HYDRATION_BENCH rows=5000 reviews=40000 baseline_ms={:.3} optimized_ms={:.3}",
        before[2], after[2]
    );
}

fn spm_fixture(n: usize) -> (Vec<Value>, Vec<Value>) {
    let codes = [
        "14.4", "18.4", "19.8", "20.8", "22.7", "23.5", "24.8", "25.12", "26.7", "27.9", "37.6",
    ];
    let profiles: Vec<Value> = codes
        .iter()
        .enumerate()
        .map(|(i, code)| json!({
            "id":format!("p{i}"),"code":code,"room_id":code.split('.').next().unwrap().parse::<i64>().unwrap(),
            "profile_year":2026,"schema_json":{"measurement_type":"ratio"}
        }))
        .collect();
    let rows = (0..n)
        .map(|i| {
            let profile = &profiles[i % profiles.len()];
            let mut values = serde_json::Map::new();
            values.insert(
                profile["code"].as_str().unwrap().to_owned(),
                json!({"numerator":if i % 3 == 0 {0} else {1},"denominator":1}),
            );
            json!({"id":format!("r{i}"),"room_id":profile["room_id"],
                "record_date":format!("2026-{:02}-01",i%12+1),
                "status":if i % 7 == 0 {"rejected"} else if i % 2 == 0 {"validated"} else {" READY "},
                "core_data":{"indicator_values":values}})
        })
        .collect();
    (profiles, rows)
}

fn two_pass_spm(profiles: &[Value], rows: &[Value]) -> Value {
    let draft = quality_results::calculate_results(profiles, rows, 2026, true).unwrap();
    let valid = quality_results::calculate_results(profiles, rows, 2026, false).unwrap();
    json!((0..12).map(|i|{
        let sum=|r:&[Value],key:&str|r.iter().map(|r|r["monthly"][i][key].as_f64().unwrap_or(0.0)).sum::<f64>();
        json!({"month":i+1,"numerator":sum(&draft,"numerator"),"denominator":sum(&draft,"denominator"),"validated_numerator":sum(&valid,"numerator"),"validated_denominator":sum(&valid,"denominator"),"ready_records":sum(&draft,"readyRecords"),"validated_records":sum(&draft,"validatedRecords")})
    }).collect::<Vec<_>>())
}

#[test]
fn spm_single_pass_matches_two_pass() {
    let (profiles, rows) = spm_fixture(5000);
    let expected = two_pass_spm(&profiles, &rows);
    assert_eq!(
        quality_results::spm_visite(&profiles, &rows, 2026).unwrap(),
        expected
    );
    assert_eq!(
        quality_results::spm_visite(&profiles, &[], 2026).unwrap(),
        two_pass_spm(&profiles, &[])
    );
    let mut invalid = rows;
    invalid.push(invalid[0].clone());
    assert!(quality_results::spm_visite(&profiles, &invalid, 2026).is_err());
}

#[test]
#[ignore = "run explicitly in release mode; no flaky wall-clock assertion"]
fn benchmark_spm() {
    let (profiles, rows) = spm_fixture(25000);
    assert_eq!(
        quality_results::spm_visite(&profiles, &rows, 2026).unwrap(),
        two_pass_spm(&profiles, &rows)
    );
    let mut before = Vec::new();
    let mut after = Vec::new();
    for _ in 0..5 {
        let start = Instant::now();
        black_box(two_pass_spm(&profiles, &rows));
        before.push(start.elapsed().as_secs_f64() * 1000.0);
        let start = Instant::now();
        black_box(quality_results::spm_visite(&profiles, &rows, 2026).unwrap());
        after.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    before.sort_by(f64::total_cmp);
    after.sort_by(f64::total_cmp);
    println!(
        "SPM_BENCH rows=25000 baseline_ms={:.3} optimized_ms={:.3}",
        before[2], after[2]
    );
}
