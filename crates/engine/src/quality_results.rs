//! Shared INM/SPM result calculator adapted from source quality-results-engine.
//! Inputs are selected and hydrated internally by an authorized repository.
//! No source rows, identities or per-record observations in the result DTO.
use crate::indicator;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("").trim()
}
fn n(v: &Value) -> Option<f64> {
    let x = if let Some(x) = v.as_f64() {
        x
    } else {
        let s = s(v).replacen(',', ".", 1);
        s.parse::<f64>().ok()?
    };
    x.is_finite().then_some(x)
}
fn code(v: &Value) -> Option<i32> {
    let a = n(v)?;
    if a.fract() == 0.0 && (1.0..=3.0).contains(&a) {
        Some(a as i32)
    } else {
        None
    }
}
fn norm(v: &Value) -> String {
    s(v).to_lowercase()
        .split(|c: char| c.is_whitespace() || c == '-')
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}
fn direction(p: &Value) -> Option<&str> {
    let a = s(&p["schema_json"]["indicator_direction"]);
    if matches!(a, "positive" | "negative") {
        Some(a)
    } else {
        None
    }
}
fn options(p: &Value) -> &[Value] {
    p["options_json"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
}
pub(crate) fn categorical(p: &Value) -> bool {
    let schema = &p["schema_json"];
    let mode = norm(&schema["response_capture_mode"]);
    if !mode.is_empty() {
        return matches!(
            mode.as_str(),
            "categorical" | "coded_choice" | "option_response"
        );
    }
    if norm(&schema["input_mode"]) == "free_text_event"
        || norm(&p["measurement_grain"]) != "patient_episode"
    {
        return false;
    }
    if [
        &schema["measurement_type"],
        &schema["input_type"],
        &schema["measurement_method"],
        &p["measurement_method"],
        &p["input_type"],
    ]
    .iter()
    .any(|v| {
        matches!(
            norm(v).as_str(),
            "visit_window"
                | "clock_window"
                | "time_window"
                | "visit_time"
                | "door_to_decision"
                | "duration_between_times"
                | "time_interval"
                | "duration_between_events"
                | "duration"
                | "duration_minutes"
                | "minutes"
                | "response_time_minutes"
                | "numeric"
                | "number"
                | "numeric_target"
                | "continuous_numeric"
        )
    }) {
        return false;
    }
    direction(p).is_some()
        && options(p)
            .iter()
            .filter(|o| !s(&o["label"]).is_empty() && code(&o["code"]).is_some())
            .count()
            >= 2
}
pub(crate) fn stored_ratio(p: &Value, r: &Value) -> bool {
    p["schema_json"]["accept_aggregate_responses"] == true
        && (!r["numerator"].is_null() || !r["denominator"].is_null())
        && s(&r["answer"]).is_empty()
        && r["code"].is_null()
        && r["source_code"].is_null()
        && s(&r["source_value"]).is_empty()
        && s(&r["source_label"]).is_empty()
}
fn visit_issue(p: &Value) -> bool {
    p["room_id"].as_i64() == Some(14)
        && p["code"] == "14.4"
        && options(p).iter().any(|o| {
            matches!(
                s(&o["label"]).to_lowercase().as_str(),
                "tidak visite" | "visite hari kerja (diatas 14.00)"
            ) && (code(&o["code"]) != Some(3) || o["numerator"] != false)
        })
}
#[derive(Clone, Copy)]
struct Obs {
    num: f64,
    den: f64,
    val: Option<f64>,
    met: Option<bool>,
}
fn ratio(num: f64, den: f64) -> Obs {
    Obs {
        num,
        den,
        val: None,
        met: None,
    }
}
fn yes(b: bool) -> Obs {
    ratio(if b { 1.0 } else { 0.0 }, 1.0)
}
fn eligible(o: &Value) -> bool {
    o["eligible"] != false && o["denominator_excluded"] != true
}
fn find_option<'a>(p: &'a Value, r: &Value) -> Option<&'a Value> {
    let opts = options(p);
    let answer = s(&r["answer"]);
    let exact = opts
        .iter()
        .filter(|o| s(&o["label"]) == answer && !answer.is_empty())
        .collect::<Vec<_>>();
    if exact.len() == 1 {
        return exact.first().copied();
    }
    if exact.len() > 1 {
        return None;
    }
    let c = n(&r["code"])?;
    let matching = opts
        .iter()
        .filter(|o| n(&o["code"]) == Some(c))
        .collect::<Vec<_>>();
    let first = *matching.first()?;
    if matching.len() == 1 {
        return Some(first);
    }
    let directional = direction(p).is_some() && p["schema_json"]["numerator_from_option"] != true;
    if answer.is_empty()
        && r["code_only"] == true
        && matching.iter().all(|o| {
            eligible(o) == eligible(first)
                && o["review_required"].as_bool().unwrap_or(false)
                    == first["review_required"].as_bool().unwrap_or(false)
                && (directional
                    || (o["numerator"] == first["numerator"]
                        && o["denominator"] == first["denominator"]))
        })
    {
        Some(first)
    } else {
        None
    }
}
// Outer None = no matching option. Inner None = matched but excluded.
fn option_obs(p: &Value, r: &Value) -> Option<Option<Obs>> {
    let o = find_option(p, r)?;
    let mapping = s(&r["mapping_status"]);
    let dir = direction(p);
    if !eligible(o)
        || matches!(
            mapping,
            "source_code_conflict" | "ambiguous_master" | "not_in_master"
        )
    {
        return Some(None);
    }
    let answer = s(&r["answer"]);
    let exact = options(p)
        .iter()
        .filter(|v| !answer.is_empty() && s(&v["label"]) == answer)
        .count();
    let source = n(&r["source_code"]);
    let response = n(&r["code"]).or_else(|| {
        if mapping == "master_pending" && r["review_required"] == true {
            source
        } else {
            None
        }
    });
    let oc = n(&o["code"]);
    let directional = dir.is_some()
        && exact == 1
        && code(&o["code"]).is_some()
        && response == oc
        && (source.is_none() || source == oc);
    if dir.is_some()
        && ((!answer.is_empty() && exact != 1)
            || (response.is_some() && response != oc)
            || (source.is_some() && source != oc))
    {
        return Some(None);
    }
    if (r["review_required"] == true || !mapping.is_empty() && mapping != "mapped") && !directional
    {
        return Some(None);
    }
    if let Some(dir) = dir {
        let Some(c) = code(&o["code"]) else {
            return Some(None);
        };
        let schema = &p["schema_json"];
        let metric = if schema["numerator_from_option"] == true {
            let Some(b) = o["numerator"].as_bool() else {
                return Some(None);
            };
            b
        } else if let Some(cs) = schema["numerator_codes"].as_array().filter(|a| {
            !a.is_empty()
                && a.iter()
                    .all(|v| v.as_i64().is_some_and(|n| (1..=3).contains(&n)))
        }) {
            cs.iter().any(|v| v.as_i64() == Some(c as i64))
        } else {
            if dir == "negative" { c == 3 } else { c == 1 }
        };
        return Some(Some(yes(metric)));
    }
    if o["denominator"] == false {
        return Some(None);
    }
    Some(o["numerator"].as_bool().map(yes))
}
pub(crate) fn date_parts(raw: &str) -> Option<(i32, u32, u32)> {
    static ISO: OnceLock<Regex> = OnceLock::new();
    static LOCAL: OnceLock<Regex> = OnceLock::new();
    let t = raw.trim();
    let iso = ISO.get_or_init(|| Regex::new(r"^(\d{4})-(\d{2})-(\d{2})(?:$|[T ])").unwrap());
    let local =
        LOCAL.get_or_init(|| Regex::new(r"^(\d{1,2})[/.-](\d{1,2})[/.-](\d{4})(?:$| )").unwrap());
    let (y, m, d) = if let Some(c) = iso.captures(t) {
        (
            c[1].parse::<i32>().ok()?,
            c[2].parse::<u32>().ok()?,
            c[3].parse::<u32>().ok()?,
        )
    } else {
        let c = local.captures(t)?;
        (c[3].parse().ok()?, c[2].parse().ok()?, c[1].parse().ok()?)
    };
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        _ => 0,
    };
    ((1900..=2200).contains(&y) && (1..=days).contains(&d)).then_some((y, m, d))
}
fn row_date(row: &Value) -> Option<(i32, u32, u32)> {
    let core = &row["core_data"];
    let form = core
        .get("form_fields")
        .filter(|v| !v.is_null())
        .unwrap_or(&core["form_data"]);
    [
        &row["record_date"],
        &core["record_date"],
        &core["admission_at"],
        &form["Tanggal pengamatan"],
        &form["Tanggal Masuk"],
        &form["Tanggal Audit"],
        &form["Tanggal Aduan"],
        &form["Tanggal Dilayani"],
        &form["Tanggal Permintaan"],
    ]
    .into_iter()
    .find_map(|v| date_parts(s(v)))
}
fn clock(t: &str) -> Option<f64> {
    let t = t.trim().replacen('.', ":", 1);
    let (h, m) = t.split_once(':')?;
    if !(1..=2).contains(&h.len())
        || m.len() != 2
        || !h.bytes().chain(m.bytes()).all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let h = h.parse::<u32>().ok()?;
    let m = m.parse::<u32>().ok()?;
    (h < 24 && m < 60).then_some((h * 60 + m) as f64)
}
fn timestamp(t: &str) -> Option<f64> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(
            r"^(\d{4})-(\d{2})-(\d{2})[T ](\d{1,2}):(\d{2})(?::(\d{2}))?(Z|[+-]\d{2}:?\d{2})?$",
        )
        .unwrap()
    });
    let t = t.trim();
    let c = re.captures(t)?;
    let (y, m, d) = date_parts(t)?;
    let h = c[4].parse::<u32>().ok()?;
    let min = c[5].parse::<u32>().ok()?;
    let sec = c
        .get(6)
        .map_or(Some(0), |v| v.as_str().parse::<u32>().ok())?;
    if h > 23 || min > 59 || sec > 59 {
        return None;
    }
    let leap = |y: i32| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let mut days: i64 = (1900..y).map(|v| if leap(v) { 366i64 } else { 365 }).sum();
    for mm in 1..m {
        days += match mm {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap(y) => 29,
            _ => 28,
        };
    }
    days += i64::from(d - 1);
    let mut offset = 0i32;
    if let Some(tz) = c.get(7).map(|v| v.as_str()).filter(|v| *v != "Z") {
        let z = tz[1..].replace(':', "");
        let a = z[..2].parse::<i32>().ok()?;
        let b = z[2..].parse::<i32>().ok()?;
        if a > 23 || b > 59 {
            return None;
        }
        offset = (a * 60 + b) * if tz.starts_with('+') { 1 } else { -1 };
    }
    Some((days * 1440 + i64::from(h * 60 + min) - i64::from(offset)) as f64 + f64::from(sec) / 60.0)
}
fn round(v: f64) -> f64 {
    ((v * 100.0 + 0.5).floor()) / 100.0
}
fn duration(a: &str, b: &str) -> Option<f64> {
    let x = timestamp(a);
    let y = timestamp(b);
    if x.is_some() || y.is_some() {
        let d = y? - x?;
        return (d >= 0.0).then_some(round(d));
    }
    let x = clock(a)?;
    let y = clock(b)?;
    Some(if y >= x { y - x } else { y + 1440.0 - x })
}
fn waiting(v: &Value) -> Option<f64> {
    if let Some(n) = v.as_f64() {
        return (0.0..=1440.0).contains(&n).then_some(n);
    }
    let t = s(v).to_lowercase();
    let t = t
        .strip_suffix("menits")
        .or_else(|| t.strip_suffix("menit"))
        .unwrap_or(&t);
    let raw = t.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let raw = raw.strip_prefix('+').unwrap_or(&raw);
    if raw.is_empty()
        || !raw.as_bytes()[0].is_ascii_digit()
        || !raw
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'.' || b == b',')
    {
        return None;
    }
    let normalized = match (raw.rfind(','), raw.rfind('.')) {
        (Some(c), Some(d)) if c > d => raw.replace('.', "").replacen(',', ".", 1),
        (Some(_), Some(_)) => raw.replace(',', ""),
        (Some(_), None) => raw.replacen(',', ".", 1),
        _ => raw.to_owned(),
    };
    let v = normalized.parse::<f64>().ok()?;
    (0.0..=1440.0).contains(&v).then_some(v)
}
fn outpatient(p: &Value) -> bool {
    p["room_id"].as_i64() == Some(11) && p["code"] == "11.1"
}
#[derive(Clone, Copy)]
struct ProfileMeta {
    outpatient: bool,
    categorical: bool,
    kind: &'static str,
}

impl ProfileMeta {
    fn new(p: &Value) -> Self {
        let outpatient = outpatient(p);
        Self {
            outpatient,
            categorical: categorical(p),
            kind: if outpatient {
                "ratio"
            } else {
                indicator::measurement_kind(p)
            },
        }
    }
}

fn observation(p: &Value, row: &Value, meta: ProfileMeta) -> Option<Obs> {
    let core = &row["core_data"];
    if core["source_import"]["exclude_from_profile_year_metrics"] == true {
        return None;
    }
    let values = &core["indicator_values"];
    let response = values
        .get(s(&p["code"]))
        .filter(|v| !v.is_null())
        .unwrap_or_else(|| &values[s(&p["id"])]);
    if matches!(
        s(&response["resolution_action"]),
        "source_text_code" | "source_text_exclusion"
    ) {
        if response["review_status"] != "classified"
            || response["mapping_status"] != "mapped"
            || response["review_required"] != false
            || s(&response["classified_by"]).is_empty()
            || response["resolution_action"] == "source_text_exclusion"
            || !response["code"]
                .as_i64()
                .is_some_and(|n| (1..=3).contains(&n))
            || response["eligible"] != true
            || response["denominator"] != true
        {
            return None;
        }
        return response["numerator"].as_bool().map(yes);
    }
    if meta.outpatient {
        // form_fields overrides form_data, including explicit null values.
        // Borrow the matching entry instead of cloning both full form maps.
        let field = |key: &str| {
            core["form_fields"]
                .as_object()
                .and_then(|form| form.get(key))
                .or_else(|| core["form_data"].as_object().and_then(|form| form.get(key)))
        };
        if ["Klinik", "Dokter"]
            .iter()
            .any(|k| field(k).is_none_or(|v| s(v).is_empty()))
        {
            return None;
        }
        let v = [
            "Waktu Tunggu Rawat Jalan (Menit)",
            "Waktu Tunggu (Menit)",
            "Rata-Rata Waktu Tunggu Rawat Jalan",
            "waiting_minutes",
        ]
        .iter()
        .find_map(|k| field(k).filter(|v| !v.is_null() && (!s(v).is_empty() || v.is_number())))?;
        let v = waiting(v)?;
        let threshold = waiting(&p["schema_json"]["threshold_minutes"]).unwrap_or(60.0);
        return Some(Obs {
            val: Some(v),
            ..yes(v < threshold)
        });
    }
    if !response.is_object() {
        return None;
    }
    let status = s(&response["review_status"]).to_lowercase();
    if !status.is_empty() && !matches!(status.as_str(), "classified" | "not_required") {
        return None;
    }
    if meta.categorical && !stored_ratio(p, response) {
        if let Some(result) = option_obs(p, response) {
            return result;
        }
        if !s(&p["schema_json"]["response_capture_mode"]).is_empty()
            || !s(&response["answer"]).is_empty()
            || !response["code"].is_null()
            || !response["source_code"].is_null()
            || !s(&response["source_value"]).is_empty()
            || !s(&response["source_label"]).is_empty()
        {
            return None;
        }
    }
    let kind = meta.kind;
    match kind {
        "ratio" => {
            let a = n(&response["numerator"]);
            let b = n(&response["denominator"]);
            if a.is_none()
                && b.is_none()
                && direction(p).is_some()
                && let Some(result) = option_obs(p, response)
            {
                return result;
            }
            let (a, b) = (a?, b?);
            (b > 0.0 && a >= 0.0 && a <= b).then_some(ratio(a, b))
        }
        "visit" => indicator::within_visit_window(p, s(&response["time"])).map(|b| Obs {
            met: Some(b),
            ..yes(b)
        }),
        "door" | "minutes" | "numeric" => {
            let v = match kind {
                "door" => duration(s(&response["start"]), s(&response["end"]))?,
                "minutes" => n(&response["minutes"]).filter(|v| *v >= 0.0)?,
                _ => n(&response["value"])?,
            };
            let met = if indicator::attainment_target(p) {
                indicator::compare_observation(p, Some(v))
            } else {
                indicator::compare_target(p, Some(v), if kind == "numeric" { ">=" } else { "<=" })
            };
            Some(Obs {
                num: 0.0,
                den: 1.0,
                val: Some(v),
                met,
            })
        }
        _ => {
            if let Some(result) = option_obs(p, response) {
                return result;
            }
            if kind == "occurrence" {
                match s(&response["occurrence"]).to_lowercase().as_str() {
                    "terjadi" | "ya" | "ada" => Some(yes(true)),
                    "tidak terjadi" | "tidak" | "nihil" | "tidak ada" => Some(yes(false)),
                    _ => None,
                }
            } else {
                None
            }
        }
    }
}
#[derive(Default)]
struct Bucket {
    num: f64,
    den: f64,
    sum: f64,
    values: u64,
    met: u64,
    assessed: u64,
    observations: u64,
    ready: u64,
    validated: u64,
}
fn percent(a: f64, b: f64) -> Option<f64> {
    (b > 0.0).then(|| round(a / b * 100.0))
}
/// Validate source scope, compute 12 monthly buckets per profile. The profile
/// object is internal metadata only; public publication must project it again.
pub fn calculate_results(
    profiles: &[Value],
    rows: &[Value],
    year: i32,
    include_ready: bool,
) -> Result<Vec<Value>, &'static str> {
    calculate_with_validated(profiles, rows, year, include_ready, false)
        .map(|result| result.results)
}

struct Calculation {
    results: Vec<Value>,
    validated_totals: Vec<[[f64; 2]; 12]>,
}

struct DatedRow<'a> {
    value: &'a Value,
    month: usize,
    validated: bool,
}

fn calculate_with_validated(
    profiles: &[Value],
    rows: &[Value],
    year: i32,
    include_ready: bool,
    collect_validated: bool,
) -> Result<Calculation, &'static str> {
    if !(1900..=2200).contains(&year)
        || profiles.is_empty()
        || profiles.len() > 500
        || rows.len() > 100000
    {
        return Err("scope");
    }
    let mut rooms: HashMap<i64, Vec<DatedRow<'_>>> = HashMap::new();
    let mut seen = HashSet::with_capacity(rows.len());
    for row in rows {
        let id = row["id"].as_str().ok_or("record_id")?;
        if !seen.insert(id) {
            return Err("duplicate_record");
        }
        if let Some(room) = row["room_id"].as_i64() {
            let status = s(&row["status"]).to_lowercase();
            if !matches!(status.as_str(), "ready" | "validated") {
                continue;
            }
            if let Some((y, m, _)) = row_date(row)
                && y == year
            {
                rooms.entry(room).or_default().push(DatedRow {
                    value: row,
                    month: m as usize - 1,
                    validated: status == "validated",
                });
            }
        }
    }
    let mut ids = HashSet::new();
    let mut out = Vec::with_capacity(profiles.len());
    let mut validated_totals = Vec::new();
    if collect_validated {
        validated_totals.reserve(profiles.len());
    }
    for p in profiles {
        let id = p["id"].as_str().ok_or("profile_id")?;
        if !ids.insert(id) || p["profile_year"].as_i64() != Some(year as i64) || visit_issue(p) {
            return Err("profile_contract");
        }
        let room = p["room_id"].as_i64().ok_or("profile_room")?;
        let meta = ProfileMeta::new(p);
        let kind = meta.kind;
        let continuous = !meta.categorical && matches!(kind, "door" | "minutes" | "numeric");
        let mut buckets: [Bucket; 12] = std::array::from_fn(|_| Bucket::default());
        let mut valid = [[0.0; 2]; 12];
        for row in rooms.get(&room).into_iter().flatten() {
            let Some(o) = observation(p, row.value, meta) else {
                continue;
            };
            let b = &mut buckets[row.month];
            b.observations += 1;
            if row.validated {
                b.validated += 1;
                if collect_validated {
                    valid[row.month][0] += o.num;
                    valid[row.month][1] += o.den;
                }
            } else {
                b.ready += 1;
            }
            if row.validated || include_ready {
                b.num += o.num;
                b.den += o.den;
                if let Some(v) = o.val {
                    b.sum += v;
                    b.values += 1;
                }
                if let Some(met) = o.met {
                    b.assessed += 1;
                    b.met += u64::from(met);
                }
            }
        }
        if collect_validated {
            validated_totals.push(valid);
        }
        let monthly=buckets.iter().enumerate().map(|(i,b)|{
            let attainment=percent(b.met as f64,b.assessed as f64);
            json!({"month":i+1,"numerator":b.num,"denominator":b.den,"rate":if continuous{attainment}else{percent(b.num,b.den)},
                "mean":(b.values>0).then(||round(b.sum/b.values as f64)),"targetAttainment":attainment,"observations":b.observations,"readyRecords":b.ready,"validatedRecords":b.validated})
        }).collect::<Vec<_>>();
        let annual_num = buckets.iter().map(|b| b.num).sum::<f64>();
        let annual_den = buckets.iter().map(|b| b.den).sum::<f64>();
        let annual_values = buckets.iter().map(|b| b.values).sum::<u64>();
        let annual_sum = buckets.iter().map(|b| b.sum).sum::<f64>();
        let met = buckets.iter().map(|b| b.met).sum::<u64>();
        let assessed = buckets.iter().map(|b| b.assessed).sum::<u64>();
        let annual_mean = (annual_values > 0).then(|| round(annual_sum / annual_values as f64));
        let annual_rate = if continuous {
            percent(met as f64, assessed as f64)
        } else {
            percent(annual_num, annual_den)
        };
        let target = if continuous && !indicator::attainment_target(p) {
            annual_mean
        } else {
            annual_rate
        };
        out.push(json!({"profile":p,"kind":kind,"continuous":continuous,"unit":s(&p["unit_of_measure"]),"monthly":monthly,"annualNumerator":annual_num,"annualDenominator":annual_den,
            "annualMean":annual_mean,"annualRate":annual_rate,"annualTargetAttainment":percent(met as f64,assessed as f64),
            "targetMet":indicator::compare_target(p,target,if matches!(kind,"door"|"minutes"){"<="}else{"="}),
            "observations":buckets.iter().map(|b|b.observations).sum::<u64>(),"readyRecords":buckets.iter().map(|b|b.ready).sum::<u64>(),"validatedRecords":buckets.iter().map(|b|b.validated).sum::<u64>()}));
    }
    Ok(Calculation {
        results: out,
        validated_totals,
    })
}
/// Restore only response-level review metadata, with pending/unknown review
/// taking precedence over an approved duplicate. No fabricated answers.
pub fn hydrate(
    profiles: &[Value],
    rows: &[Value],
    reviews: &[Value],
) -> Result<Vec<Value>, &'static str> {
    if rows.len() > 100000 || reviews.len() > 2_000_000 {
        return Err("source_cap");
    }
    hydrate_owned(profiles, rows.to_vec(), reviews)
}

/// Consume owned rows, avoiding a second full copy of every JSON record.
pub fn hydrate_owned(
    profiles: &[Value],
    mut result: Vec<Value>,
    reviews: &[Value],
) -> Result<Vec<Value>, &'static str> {
    if result.len() > 100000 || reviews.len() > 2_000_000 {
        return Err("source_cap");
    }
    let pmap: HashMap<&str, &Value> = profiles
        .iter()
        .map(|p| Ok((p["id"].as_str().ok_or("profile")?, p)))
        .collect::<Result<_, &str>>()?;
    if pmap.len() != profiles.len() {
        return Err("duplicate_profile");
    }
    let mut indices = HashMap::with_capacity(result.len());
    for (i, r) in result.iter().enumerate() {
        let id = r["id"].as_str().ok_or("row")?.to_owned();
        if indices.insert(id, i).is_some() {
            return Err("duplicate_row");
        }
    }
    let approved = |s: &str| matches!(s, "classified" | "not_required");
    let mut decisions: HashMap<(&str, &str), (&Value, String)> = HashMap::new();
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
            .entry((id, pid))
            .or_insert_with(|| (r, status.clone()));
        if !approved(&status) && approved(&e.1) {
            e.1 = status;
        }
    }
    for ((id, pid), (review, status)) in decisions {
        let row = &mut result[indices[id]];
        let p = pmap[pid];
        if row["room_id"] != p["room_id"] {
            return Err("foreign_room");
        }
        let code = p["code"].as_str().ok_or("code")?;
        let vals = row["core_data"]["indicator_values"].as_object();
        let key = if vals.is_some_and(|v| v.contains_key(code)) {
            code
        } else if vals.is_some_and(|v| v.contains_key(pid)) {
            pid
        } else {
            code
        };
        if let Some(v) = row
            .get_mut("core_data")
            .and_then(|core| core.get_mut("indicator_values"))
            .and_then(|vals| vals.get_mut(key))
            .filter(|v| v.is_object())
        {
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
            let mut core = row["core_data"].take();
            if !core.is_object() {
                core = json!({});
            }
            if !core["indicator_values"].is_object() {
                core["indicator_values"] = json!({});
            }
            core["indicator_values"][code] = Value::Object(raw);
            row["core_data"] = core;
        }
    }
    Ok(result)
}
/// INM repository emits flattened internal fields. Reconstruct the same
/// envelope as the source calculator, then hydrate review metadata.
pub fn hydrate_inm(profiles: &[Value], flat: &[Value]) -> Result<Vec<Value>, &'static str> {
    let mut rows = Vec::with_capacity(flat.len());
    let mut reviews = Vec::new();
    for r in flat {
        let rs = r["review_rows"].as_array().ok_or("review_rows")?;
        reviews.extend(rs.iter().cloned());
        rows.push(json!({"id":r["id"],"room_id":r["room_id"],"record_date":r["record_date"],"status":r["status"],"created_at":r["created_at"],"updated_at":r["updated_at"],
            "core_data":{"indicator_values":r["indicator_values"],"source_import":r["source_import"],"record_date":r["core_record_date"],"admission_at":r["admission_at"],"form_fields":r["form_fields"],"form_data":r["form_data"]}}));
    }
    hydrate_owned(profiles, rows, &reviews)
}
/// SPM visitation uses the same result engine for provisional and validated
/// sets. Count denominator episodes separately in the authorized manifest.
pub fn spm_visite(profiles: &[Value], rows: &[Value], year: i32) -> Result<Value, &'static str> {
    let expected = [
        "14.4", "18.4", "19.8", "20.8", "22.7", "23.5", "24.8", "25.12", "26.7", "27.9", "37.6",
    ];
    let codes: HashSet<&str> = profiles.iter().filter_map(|p| p["code"].as_str()).collect();
    if profiles.len() != 11
        || codes.len() != 11
        || expected.iter().any(|c| !codes.contains(c))
        || profiles.iter().any(|p| {
            s(&p["code"])
                .split('.')
                .next()
                .and_then(|s| s.parse::<i64>().ok())
                != p["room_id"].as_i64()
        })
    {
        return Err("spm_profile_scope");
    }
    // Both result sets share eligibility, date and response classification.
    // Preserve per-profile accumulation order for IEEE-754 parity.
    let calculated = calculate_with_validated(profiles, rows, year, true, true)?;
    let draft = calculated.results;
    let valid = calculated.validated_totals;
    if draft.iter().any(|r| r["continuous"] == true) {
        return Err("spm_continuous");
    }
    let output=(0..12).map(|i|{
        let sum=|r:&[Value],key:&str|r.iter().map(|r|r["monthly"][i][key].as_f64().unwrap_or(0.0)).sum::<f64>();
        let validated_sum = |index: usize| valid.iter().map(|p| { let value=p[i][index]; if value.is_finite() {value} else {0.0} }).sum::<f64>();
        json!({"month":i+1,"numerator":sum(&draft,"numerator"),"denominator":sum(&draft,"denominator"),"validated_numerator":validated_sum(0),"validated_denominator":validated_sum(1),"ready_records":sum(&draft,"readyRecords"),"validated_records":sum(&draft,"validatedRecords")})
    }).collect::<Vec<_>>();
    Ok(json!(output))
}
