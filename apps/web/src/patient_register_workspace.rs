//! Live read-only Patient Register & Care Pattern analytics workspace.
//! Derives all metrics and patient timelines automatically from Indikator Mutu
//! via /api/v1/patients/summary and /api/v1/patients/directory.
use gloo_net::http::Request;
use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen_futures::spawn_local;

const PAGE_SIZE: i32 = 25;
const MONTHS_ID: [(i32, &str); 12] = [
    (1, "Januari"),
    (2, "Februari"),
    (3, "Maret"),
    (4, "April"),
    (5, "Mei"),
    (6, "Juni"),
    (7, "Juli"),
    (8, "Agustus"),
    (9, "September"),
    (10, "Oktober"),
    (11, "November"),
    (12, "Desember"),
];

#[derive(Clone, Debug, Default, PartialEq)]
struct MonthlyPoint {
    month: i32,
    episodes: i64,
    unique_patients: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct UnitSummaryRow {
    room_id: i64,
    room_name: String,
    episodes: i64,
    unique_patients: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct OverviewData {
    total_episodes: i64,
    unique_patients: i64,
    units_with_data: i64,
    valid_mrn: i64,
    diagnosis_available: i64,
    icd10_coded: i64,
    los_count: i64,
    los_mean: Option<f64>,
    los_median: Option<f64>,
    monthly: Vec<MonthlyPoint>,
    by_unit: Vec<UnitSummaryRow>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Icd10Row {
    code: String,
    diagnosis: String,
    count: Option<i64>,
    los_mean: Option<f64>,
    suppressed: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct LosBand {
    label: String,
    count: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct LosData {
    count: i64,
    mean: Option<f64>,
    median: Option<f64>,
    p25: Option<f64>,
    p75: Option<f64>,
    bands: Vec<LosBand>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct ReadmissionData {
    eligible_episodes: i64,
    repeat_30d: i64,
    rate_pct: Option<f64>,
    same_day_or_overlap: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct VisiteUnitRow {
    room_id: i64,
    room_name: String,
    observations: Option<i64>,
    suppressed: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct VisiteData {
    total_observations: i64,
    dpjp_count: i64,
    by_unit: Vec<VisiteUnitRow>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct DischargeDistRow {
    status: String,
    count: Option<i64>,
    suppressed: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct DischargeData {
    total_observations: i64,
    time_observations: i64,
    mean_minutes: Option<f64>,
    median_minutes: Option<f64>,
    distribution: Vec<DischargeDistRow>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct RealcostUnitRow {
    room_id: i64,
    room_name: String,
    episodes: i64,
    total_tarif_rs: f64,
    total_tariff_inacbg: f64,
    total_selisih: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct RealcostInacbgRow {
    code: String,
    description: String,
    episodes: Option<i64>,
    total_tarif_rs: Option<f64>,
    total_tariff_inacbg: Option<f64>,
    total_selisih: Option<f64>,
    suppressed: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct RealcostData {
    matched_episodes: i64,
    total_tarif_rs: f64,
    total_tariff_inacbg: f64,
    total_selisih: f64,
    by_unit: Vec<RealcostUnitRow>,
    top_inacbg: Vec<RealcostInacbgRow>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct SummaryResponse {
    overview: OverviewData,
    icd10: Vec<Icd10Row>,
    los: LosData,
    readmission: ReadmissionData,
    visite: VisiteData,
    discharge: DischargeData,
    realcost: RealcostData,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct PatientEpisodeItem {
    id: String,
    record_date: Option<String>,
    room_id: i64,
    room_name: String,
    diagnosis: Option<String>,
    icd10: Option<String>,
    dpjp: Option<String>,
    los_days: Option<f64>,
    discharge_status: Option<String>,
    inacbg_code: Option<String>,
    tarif_rs: Option<f64>,
    tariff_inacbg: Option<f64>,
    status: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct PatientDirectoryRow {
    patient_key: String,
    mrn: Option<String>,
    patient_name: Option<String>,
    episode_count: i64,
    unit_count: i64,
    units: Vec<String>,
    first_date: Option<String>,
    last_date: Option<String>,
    latest_diagnosis: Option<String>,
    latest_icd10: Option<String>,
    latest_dpjp: Option<String>,
    avg_los: Option<f64>,
    has_readmission_30d: bool,
    recent_episodes: Vec<PatientEpisodeItem>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct DirectoryResponse {
    total: i64,
    limit: i32,
    offset: i32,
    rows: Vec<PatientDirectoryRow>,
}

fn j_i64(v: &Value, key: &str) -> i64 {
    v.get(key)
        .and_then(|x| {
            x.as_i64()
                .or_else(|| x.as_f64().map(|n| n as i64))
                .or_else(|| x.as_str().and_then(|s| s.parse::<i64>().ok()))
        })
        .unwrap_or(0)
}

fn j_opt_i64(v: &Value, key: &str) -> Option<i64> {
    v.get(key).and_then(|x| {
        if x.is_null() {
            None
        } else {
            x.as_i64()
                .or_else(|| x.as_f64().map(|n| n as i64))
                .or_else(|| x.as_str().and_then(|s| s.parse::<i64>().ok()))
        }
    })
}

fn j_opt_f64(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(|x| {
        if x.is_null() {
            None
        } else {
            x.as_f64()
                .or_else(|| x.as_i64().map(|n| n as f64))
                .or_else(|| x.as_str().and_then(|s| s.parse::<f64>().ok()))
        }
    })
}

fn j_f64(v: &Value, key: &str) -> f64 {
    j_opt_f64(v, key).unwrap_or(0.0)
}

fn j_str(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn j_opt_str(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn j_bool(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn parse_summary(v: &Value) -> SummaryResponse {
    let ov = v.get("overview").unwrap_or(&Value::Null);
    let monthly = ov
        .get("monthly")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|m| MonthlyPoint {
                    month: j_i64(m, "month") as i32,
                    episodes: j_i64(m, "episodes"),
                    unique_patients: j_i64(m, "unique_patients"),
                })
                .collect()
        })
        .unwrap_or_default();
    let by_unit = ov
        .get("by_unit")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|u| UnitSummaryRow {
                    room_id: j_i64(u, "room_id"),
                    room_name: j_str(u, "room_name"),
                    episodes: j_i64(u, "episodes"),
                    unique_patients: j_i64(u, "unique_patients"),
                })
                .collect()
        })
        .unwrap_or_default();
    let overview = OverviewData {
        total_episodes: j_i64(ov, "total_episodes"),
        unique_patients: j_i64(ov, "unique_patients"),
        units_with_data: j_i64(ov, "units_with_data"),
        valid_mrn: j_i64(ov, "valid_mrn"),
        diagnosis_available: j_i64(ov, "diagnosis_available"),
        icd10_coded: j_i64(ov, "icd10_coded"),
        los_count: j_i64(ov, "los_count"),
        los_mean: j_opt_f64(ov, "los_mean"),
        los_median: j_opt_f64(ov, "los_median"),
        monthly,
        by_unit,
    };

    let icd10 = v
        .get("icd10")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|r| Icd10Row {
                    code: j_str(r, "code"),
                    diagnosis: j_str(r, "diagnosis"),
                    count: j_opt_i64(r, "count"),
                    los_mean: j_opt_f64(r, "los_mean"),
                    suppressed: j_bool(r, "suppressed"),
                })
                .collect()
        })
        .unwrap_or_default();

    let lv = v.get("los").unwrap_or(&Value::Null);
    let los = LosData {
        count: j_i64(lv, "count"),
        mean: j_opt_f64(lv, "mean"),
        median: j_opt_f64(lv, "median"),
        p25: j_opt_f64(lv, "p25"),
        p75: j_opt_f64(lv, "p75"),
        bands: lv
            .get("bands")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(|b| LosBand {
                        label: j_str(b, "label"),
                        count: j_i64(b, "count"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    };

    let rv = v.get("readmission").unwrap_or(&Value::Null);
    let readmission = ReadmissionData {
        eligible_episodes: j_i64(rv, "eligible_episodes"),
        repeat_30d: j_i64(rv, "repeat_30d"),
        rate_pct: j_opt_f64(rv, "rate_pct"),
        same_day_or_overlap: j_i64(rv, "same_day_or_overlap"),
    };

    let vv = v.get("visite").unwrap_or(&Value::Null);
    let visite = VisiteData {
        total_observations: j_i64(vv, "total_observations"),
        dpjp_count: j_i64(vv, "dpjp_count"),
        by_unit: vv
            .get("by_unit")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(|u| VisiteUnitRow {
                        room_id: j_i64(u, "room_id"),
                        room_name: j_str(u, "room_name"),
                        observations: j_opt_i64(u, "observations"),
                        suppressed: j_bool(u, "suppressed"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    };

    let dv = v.get("discharge").unwrap_or(&Value::Null);
    let discharge = DischargeData {
        total_observations: j_i64(dv, "total_observations"),
        time_observations: j_i64(dv, "time_observations"),
        mean_minutes: j_opt_f64(dv, "mean_minutes"),
        median_minutes: j_opt_f64(dv, "median_minutes"),
        distribution: dv
            .get("distribution")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(|d| DischargeDistRow {
                        status: j_str(d, "status"),
                        count: j_opt_i64(d, "count"),
                        suppressed: j_bool(d, "suppressed"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    };

    let cv = v.get("realcost").unwrap_or(&Value::Null);
    let realcost = RealcostData {
        matched_episodes: j_i64(cv, "matched_episodes"),
        total_tarif_rs: j_f64(cv, "total_tarif_rs"),
        total_tariff_inacbg: j_f64(cv, "total_tariff_inacbg"),
        total_selisih: j_f64(cv, "total_selisih"),
        by_unit: cv
            .get("by_unit")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(|u| RealcostUnitRow {
                        room_id: j_i64(u, "room_id"),
                        room_name: j_str(u, "room_name"),
                        episodes: j_i64(u, "episodes"),
                        total_tarif_rs: j_f64(u, "total_tarif_rs"),
                        total_tariff_inacbg: j_f64(u, "total_tariff_inacbg"),
                        total_selisih: j_f64(u, "total_selisih"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        top_inacbg: cv
            .get("top_inacbg")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(|c| RealcostInacbgRow {
                        code: j_str(c, "code"),
                        description: j_str(c, "description"),
                        episodes: j_opt_i64(c, "episodes"),
                        total_tarif_rs: j_opt_f64(c, "total_tarif_rs"),
                        total_tariff_inacbg: j_opt_f64(c, "total_tariff_inacbg"),
                        total_selisih: j_opt_f64(c, "total_selisih"),
                        suppressed: j_bool(c, "suppressed"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    };

    SummaryResponse {
        overview,
        icd10,
        los,
        readmission,
        visite,
        discharge,
        realcost,
    }
}

fn parse_directory(v: &Value) -> DirectoryResponse {
    let rows = v
        .get("rows")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|r| PatientDirectoryRow {
                    patient_key: j_str(r, "patient_key"),
                    mrn: j_opt_str(r, "mrn"),
                    patient_name: j_opt_str(r, "patient_name"),
                    episode_count: j_i64(r, "episode_count"),
                    unit_count: j_i64(r, "unit_count"),
                    units: r
                        .get("units")
                        .and_then(Value::as_array)
                        .map(|uarr| {
                            uarr.iter()
                                .filter_map(Value::as_str)
                                .map(str::to_string)
                                .collect()
                        })
                        .unwrap_or_default(),
                    first_date: j_opt_str(r, "first_date"),
                    last_date: j_opt_str(r, "last_date"),
                    latest_diagnosis: j_opt_str(r, "latest_diagnosis"),
                    latest_icd10: j_opt_str(r, "latest_icd10"),
                    latest_dpjp: j_opt_str(r, "latest_dpjp"),
                    avg_los: j_opt_f64(r, "avg_los"),
                    has_readmission_30d: j_bool(r, "has_readmission_30d"),
                    recent_episodes: r
                        .get("recent_episodes")
                        .and_then(Value::as_array)
                        .map(|earr| {
                            earr.iter()
                                .map(|ep| PatientEpisodeItem {
                                    id: j_str(ep, "id"),
                                    record_date: j_opt_str(ep, "record_date"),
                                    room_id: j_i64(ep, "room_id"),
                                    room_name: j_str(ep, "room_name"),
                                    diagnosis: j_opt_str(ep, "diagnosis"),
                                    icd10: j_opt_str(ep, "icd10"),
                                    dpjp: j_opt_str(ep, "dpjp"),
                                    los_days: j_opt_f64(ep, "los_days"),
                                    discharge_status: j_opt_str(ep, "discharge_status"),
                                    inacbg_code: j_opt_str(ep, "inacbg_code"),
                                    tarif_rs: j_opt_f64(ep, "tarif_rs"),
                                    tariff_inacbg: j_opt_f64(ep, "tariff_inacbg"),
                                    status: j_str(ep, "status"),
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default();

    DirectoryResponse {
        total: j_i64(v, "total"),
        limit: j_i64(v, "limit").max(1) as i32,
        offset: j_i64(v, "offset").max(0) as i32,
        rows,
    }
}

fn format_int(n: i64) -> String {
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (idx, ch) in digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if neg {
        format!("-{formatted}")
    } else {
        formatted
    }
}

fn format_rupiah(v: f64) -> String {
    if !v.is_finite() {
        return "—".to_string();
    }
    let rounded = v.round() as i64;
    if rounded < 0 {
        format!("-Rp {}", format_int(rounded.abs()))
    } else {
        format!("Rp {}", format_int(rounded))
    }
}

fn format_opt_days(v: Option<f64>) -> String {
    match v {
        Some(n) if n.is_finite() => format!("{n:.1} hari"),
        _ => "—".to_string(),
    }
}

fn format_opt_pct(v: Option<f64>) -> String {
    match v {
        Some(n) if n.is_finite() => format!("{n:.2}%"),
        _ => "—".to_string(),
    }
}

fn format_opt_count(count: Option<i64>, suppressed: bool) -> String {
    if suppressed {
        "< 5".to_string()
    } else if let Some(c) = count {
        format_int(c)
    } else {
        "—".to_string()
    }
}

fn mask_text(raw: &str, masked: bool) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "—".to_string();
    }
    if !masked {
        return trimmed.to_string();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 2 {
        return "••".to_string();
    }
    let first = chars[0];
    let last = chars[chars.len() - 1];
    format!("{first}••••{last}")
}

fn mask_mrn(raw: Option<&str>, masked: bool) -> String {
    let Some(val) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return "—".to_string();
    };
    if !masked {
        return val.to_string();
    }
    let chars: Vec<char> = val.chars().collect();
    if chars.len() <= 3 {
        return "•••".to_string();
    }
    let tail: String = chars[chars.len() - 3..].iter().collect();
    format!("•••{tail}")
}

fn month_label(m: i32) -> &'static str {
    MONTHS_ID
        .iter()
        .find(|(num, _)| *num == m)
        .map(|(_, lbl)| *lbl)
        .unwrap_or("—")
}

fn canonical_pattern_tab(section: &str) -> &'static str {
    match section.trim().to_ascii_lowercase().as_str() {
        "icd10" | "icd" | "patterns" | "case-mix" | "directory" | "" => "icd10",
        "los" => "los",
        "readmission" | "readmisi" => "readmission",
        "visite" => "visite",
        "discharge" | "pemulangan" => "discharge",
        "realcost" => "realcost",
        _ => "icd10",
    }
}

fn select_value(ev: web_sys::Event) -> String {
    event_target_value(&ev)
}

fn input_value(ev: web_sys::Event) -> String {
    event_target_value(&ev)
}

async fn post_summary(
    api_origin: &str,
    auth_token: &str,
    year: i32,
    room_id: Option<i64>,
    month: Option<i32>,
) -> Result<SummaryResponse, String> {
    let url = format!(
        "{}/api/v1/patients/summary",
        api_origin.trim_end_matches('/')
    );
    let body = json!({
        "profile_year": year,
        "room_id": room_id,
        "month": month,
    });
    let req = Request::post(&url)
        .header("Authorization", &format!("Bearer {auth_token}"))
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .map_err(|_| "Gagal menyusun permintaan ringkasan pasien.".to_string())?;
    let resp = req
        .send()
        .await
        .map_err(|_| "Tidak dapat terhubung ke layanan analitik pasien.".to_string())?;
    if resp.status() == 401 {
        return Err("Sesi tidak aktif. Silakan masuk kembali.".to_string());
    }
    if resp.status() == 403 {
        return Err("Anda tidak memiliki akses untuk cakupan unit ini.".to_string());
    }
    if !resp.ok() {
        return Err(format!("Layanan mengembalikan status {}.", resp.status()));
    }
    let val = resp
        .json::<Value>()
        .await
        .map_err(|_| "Format respons ringkasan pasien tidak valid.".to_string())?;
    Ok(parse_summary(&val))
}

struct DirectoryQuery {
    year: i32,
    room_id: Option<i64>,
    month: Option<i32>,
    search: String,
    limit: i32,
    offset: i32,
}

async fn post_directory(
    api_origin: &str,
    auth_token: &str,
    query: &DirectoryQuery,
) -> Result<DirectoryResponse, String> {
    let url = format!(
        "{}/api/v1/patients/directory",
        api_origin.trim_end_matches('/')
    );
    let body = json!({
        "profile_year": query.year,
        "room_id": query.room_id,
        "month": query.month,
        "search": query.search,
        "limit": query.limit,
        "offset": query.offset,
    });
    let req = Request::post(&url)
        .header("Authorization", &format!("Bearer {auth_token}"))
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .map_err(|_| "Gagal menyusun permintaan indeks pasien.".to_string())?;
    let resp = req
        .send()
        .await
        .map_err(|_| "Tidak dapat terhubung ke layanan indeks pasien.".to_string())?;
    if resp.status() == 401 {
        return Err("Sesi tidak aktif. Silakan masuk kembali.".to_string());
    }
    if resp.status() == 403 {
        return Err("Anda tidak memiliki akses untuk cakupan unit ini.".to_string());
    }
    if !resp.ok() {
        return Err(format!("Layanan mengembalikan status {}.", resp.status()));
    }
    let val = resp
        .json::<Value>()
        .await
        .map_err(|_| "Format respons indeks pasien tidak valid.".to_string())?;
    Ok(parse_directory(&val))
}

fn empty_auth_notice(id: &'static str, title: &'static str) -> AnyView {
    view! {
        <section id=id class="card" style="padding:24px;display:flex;flex-direction:column;gap:8px">
            <h2 style="margin:0;font-size:17px;color:var(--text)">{title}</h2>
            <p style="margin:0;font-size:13.5px;color:var(--muted)">
                "Masuk dengan akun staf aktif untuk melihat data pasien yang dihitung otomatis dari Indikator Mutu."
            </p>
        </section>
    }
    .into_any()
}

/// Filter toolbar shared by Overview, Directory, and Patterns.
#[component]
fn PatientFilterBar(
    year: ReadSignal<i32>,
    set_year: WriteSignal<i32>,
    room_id: ReadSignal<Option<i64>>,
    set_room_id: WriteSignal<Option<i64>>,
    month: ReadSignal<Option<i32>>,
    set_month: WriteSignal<Option<i32>>,
    rooms: Vec<(i64, String)>,
    is_superadmin: bool,
    loading: ReadSignal<bool>,
    on_reload: Callback<()>,
) -> impl IntoView {
    let unit_opts = rooms;
    view! {
        <div
            class="card"
            style="padding:12px 16px;display:flex;flex-wrap:wrap;align-items:center;gap:10px;justify-content:space-between"
        >
            <div style="display:flex;flex-wrap:wrap;align-items:center;gap:10px">
                <label style="display:flex;align-items:center;gap:6px;font-size:12.5px;color:var(--muted)">
                    <span>"Tahun"</span>
                    <select
                        aria-label="Filter Tahun"
                        style="padding:6px 10px;border:1px solid var(--border);border-radius:8px;background:var(--field);color:var(--text);font:inherit"
                        prop:value=move || year.get().to_string()
                        on:change=move |ev| {
                            if let Ok(parsed) = select_value(ev).parse::<i32>()
                                && matches!(parsed, 2026 | 2027)
                            {
                                set_year.set(parsed);
                            }
                        }
                    >
                        <option value="2026">"2026"</option>
                        <option value="2027">"2027"</option>
                    </select>
                </label>

                <label style="display:flex;align-items:center;gap:6px;font-size:12.5px;color:var(--muted)">
                    <span>"Unit"</span>
                    <select
                        aria-label="Filter Unit"
                        style="padding:6px 10px;border:1px solid var(--border);border-radius:8px;background:var(--field);color:var(--text);font:inherit;max-width:240px"
                        prop:value=move || room_id.get().map(|v| v.to_string()).unwrap_or_default()
                        on:change=move |ev| {
                            let val = select_value(ev);
                            if val.is_empty() {
                                if is_superadmin {
                                    set_room_id.set(None);
                                }
                            } else if let Ok(parsed) = val.parse::<i64>() {
                                set_room_id.set(Some(parsed));
                            }
                        }
                    >
                        {is_superadmin.then(|| view! { <option value="">"Semua Unit"</option> })}
                        {unit_opts
                            .into_iter()
                            .map(|(rid, rname)| {
                                view! { <option value=rid.to_string()>{rname}</option> }
                            })
                            .collect_view()}
                    </select>
                </label>

                <label style="display:flex;align-items:center;gap:6px;font-size:12.5px;color:var(--muted)">
                    <span>"Bulan"</span>
                    <select
                        aria-label="Filter Bulan"
                        style="padding:6px 10px;border:1px solid var(--border);border-radius:8px;background:var(--field);color:var(--text);font:inherit"
                        prop:value=move || month.get().map(|v| v.to_string()).unwrap_or_default()
                        on:change=move |ev| {
                            let val = select_value(ev);
                            if val.is_empty() {
                                set_month.set(None);
                            } else if let Ok(parsed) = val.parse::<i32>()
                                && (1..=12).contains(&parsed)
                            {
                                set_month.set(Some(parsed));
                            }
                        }
                    >
                        <option value="">"Semua Bulan"</option>
                        {MONTHS_ID
                            .into_iter()
                            .map(|(m, lbl)| {
                                view! { <option value=m.to_string()>{lbl}</option> }
                            })
                            .collect_view()}
                    </select>
                </label>
            </div>

            <button
                type="button"
                class="btn"
                disabled=move || loading.get()
                on:click=move |_| on_reload.run(())
            >
                {move || if loading.get() { "Memuat..." } else { "Muat Ulang" }}
            </button>
        </div>
    }
}

/// 1. Register Pasien / Ikhtisar (`patients-overview`).
#[component]
pub fn PatientRegisterOverview(
    api_origin: String,
    auth_token: String,
    rooms: Vec<(i64, String)>,
    is_superadmin: bool,
    default_room_id: Option<i64>,
    #[prop(optional)] synced_year: Option<ReadSignal<String>>,
    #[prop(optional)] synced_unit: Option<ReadSignal<String>>,
) -> impl IntoView {
    if auth_token.trim().is_empty() {
        return empty_auth_notice("patient-register-overview", "Ikhtisar Register Pasien");
    }

    let initial_room = if is_superadmin { None } else { default_room_id };
    let (year, set_year) = signal(2026i32);
    let (room_id, set_room_id) = signal(initial_room);
    let (month, set_month) = signal(Option::<i32>::None);
    let (reload_tick, set_reload_tick) = signal(0u32);
    let (loading, set_loading) = signal(false);
    let (error_msg, set_error_msg) = signal(Option::<String>::None);
    let (summary, set_summary) = signal(Option::<SummaryResponse>::None);

    let rooms_sync = rooms.clone();
    Effect::new(move |_| {
        if let Some(sy) = synced_year
            && let Ok(parsed) = sy.get().parse::<i32>()
            && matches!(parsed, 2026 | 2027)
        {
            set_year.set(parsed);
        }
        if let Some(su) = synced_unit {
            let unit_name = su.get();
            if is_superadmin {
                if unit_name == "Semua Unit" {
                    set_room_id.set(None);
                } else if let Some((rid, _)) = rooms_sync.iter().find(|(_, n)| *n == unit_name) {
                    set_room_id.set(Some(*rid));
                }
            }
        }
    });

    let origin_eff = api_origin.clone();
    let token_eff = auth_token.clone();
    Effect::new(move |_| {
        let y = year.get();
        let r = room_id.get();
        let m = month.get();
        let _tick = reload_tick.get();
        let origin = origin_eff.clone();
        let token = token_eff.clone();
        set_loading.set(true);
        set_error_msg.set(None);
        spawn_local(async move {
            match post_summary(&origin, &token, y, r, m).await {
                Ok(data) => {
                    set_summary.set(Some(data));
                    set_error_msg.set(None);
                }
                Err(err) => {
                    set_error_msg.set(Some(err));
                }
            }
            set_loading.set(false);
        });
    });

    view! {
        <div id="patient-register-overview" style="display:flex;flex-direction:column;gap:14px">
            <PatientFilterBar
                year=year
                set_year=set_year
                room_id=room_id
                set_room_id=set_room_id
                month=month
                set_month=set_month
                rooms=rooms
                is_superadmin=is_superadmin
                loading=loading
                on_reload=Callback::new(move |_| set_reload_tick.update(|v| *v = v.wrapping_add(1)))
            />

            {move || {
                if let Some(err) = error_msg.get() {
                    return view! {
                        <section class="card" style="padding:16px;color:var(--text)">
                            <p style="margin:0;font-size:13.5px">{err}</p>
                        </section>
                    }
                    .into_any();
                }
                let Some(data) = summary.get() else {
                    return view! {
                        <section class="card" style="padding:20px;color:var(--muted);font-size:13.5px">
                            "Menghitung ringkasan pasien dari logbook indikator..."
                        </section>
                    }
                    .into_any();
                };
                let ov = data.overview;
                let max_month = ov.monthly.iter().map(|p| p.episodes).max().unwrap_or(1).max(1);
                let total_ep = ov.total_episodes.max(1);

                view! {
                    <div class="aureka-kpi-strip" role="region" aria-label="Ringkasan Register Pasien">
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Total Episode"</span>
                            <span class="aureka-kpi-value tabular-nums">{format_int(ov.total_episodes)}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Pasien Unik"</span>
                            <span class="aureka-kpi-value tabular-nums">{format_int(ov.unique_patients)}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Unit Terdata"</span>
                            <span class="aureka-kpi-value tabular-nums">{format_int(ov.units_with_data)}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"No. RM Valid"</span>
                            <span class="aureka-kpi-value tabular-nums">{format_int(ov.valid_mrn)}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Diagnosa / ICD-10"</span>
                            <span class="aureka-kpi-value tabular-nums">
                                {format!("{} / {}", format_int(ov.diagnosis_available), format_int(ov.icd10_coded))}
                            </span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Rerata / Median LOS"</span>
                            <span class="aureka-kpi-value tabular-nums">
                                {format!("{} / {}", format_opt_days(ov.los_mean), format_opt_days(ov.los_median))}
                            </span>
                        </div>
                    </div>

                    <section class="card" style="padding:18px;display:flex;flex-direction:column;gap:12px">
                        <h3 style="margin:0;font-size:15px;color:var(--text)">"Tren Bulanan (12 Bulan)"</h3>
                        <div style="display:flex;flex-direction:column;gap:8px">
                            {ov.monthly.into_iter().map(|pt| {
                                let pct = ((pt.episodes as f64 / max_month as f64) * 100.0).clamp(0.0, 100.0);
                                view! {
                                    <div style="display:grid;grid-template-columns:92px 1fr 140px;align-items:center;gap:10px;font-size:13px">
                                        <span style="color:var(--muted)">{month_label(pt.month)}</span>
                                        <div style="height:8px;border-radius:999px;background:var(--border);overflow:hidden">
                                            <div style=format!("height:100%;width:{pct:.1}%;background:var(--brand);border-radius:999px")></div>
                                        </div>
                                        <span class="tabular-nums" style="text-align:right;color:var(--text)">
                                            {format!("{} ep • {} psn", format_int(pt.episodes), format_int(pt.unique_patients))}
                                        </span>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    </section>

                    <section class="card" style="padding:18px;display:flex;flex-direction:column;gap:12px">
                        <h3 style="margin:0;font-size:15px;color:var(--text)">"Sebaran Episode per Unit"</h3>
                        {if ov.by_unit.is_empty() {
                            view! { <p style="margin:0;color:var(--muted);font-size:13.5px">"Belum ada episode pada filter ini."</p> }.into_any()
                        } else {
                            view! {
                                <table style="width:100%;border-collapse:collapse;font-size:13.5px">
                                    <thead>
                                        <tr style="border-bottom:1px solid var(--border);text-align:left;color:var(--muted)">
                                            <th style="padding:8px 10px">"Unit Layanan"</th>
                                            <th style="padding:8px 10px;text-align:right">"Episode"</th>
                                            <th style="padding:8px 10px;text-align:right">"Pasien Unik"</th>
                                            <th style="padding:8px 10px;text-align:right">"Proporsi"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {ov.by_unit.into_iter().map(|u| {
                                            let share = (u.episodes as f64 / total_ep as f64) * 100.0;
                                            view! {
                                                <tr style="border-bottom:1px solid var(--border)">
                                                    <td style="padding:8px 10px;color:var(--text);font-weight:500">{u.room_name}</td>
                                                    <td class="tabular-nums" style="padding:8px 10px;text-align:right">{format_int(u.episodes)}</td>
                                                    <td class="tabular-nums" style="padding:8px 10px;text-align:right">{format_int(u.unique_patients)}</td>
                                                    <td class="tabular-nums" style="padding:8px 10px;text-align:right;color:var(--muted)">{format!("{share:.1}%")}</td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            }.into_any()
                        }}
                    </section>
                }
                .into_any()
            }}
        </div>
    }
    .into_any()
}

/// 2. Indeks Pasien (`patient-directory`) — read-only, searchable, paginated, with episode slide-over.
#[component]
pub fn PatientDirectoryLive(
    api_origin: String,
    auth_token: String,
    rooms: Vec<(i64, String)>,
    is_superadmin: bool,
    default_room_id: Option<i64>,
    #[prop(optional)] synced_year: Option<ReadSignal<String>>,
    #[prop(optional)] synced_unit: Option<ReadSignal<String>>,
) -> impl IntoView {
    if auth_token.trim().is_empty() {
        return empty_auth_notice("patient-directory-live", "Indeks Pasien");
    }

    let initial_room = if is_superadmin { None } else { default_room_id };
    let (year, set_year) = signal(2026i32);
    let (room_id, set_room_id) = signal(initial_room);
    let (month, set_month) = signal(Option::<i32>::None);
    let (search_input, set_search_input) = signal(String::new());
    let (search_applied, set_search_applied) = signal(String::new());
    let (offset, set_offset) = signal(0i32);
    let (masked, set_masked) = signal(true);
    let (reload_tick, set_reload_tick) = signal(0u32);
    let (loading, set_loading) = signal(false);
    let (error_msg, set_error_msg) = signal(Option::<String>::None);
    let (directory, set_directory) = signal(Option::<DirectoryResponse>::None);
    let (selected_patient, set_selected_patient) = signal(Option::<PatientDirectoryRow>::None);

    let rooms_sync = rooms.clone();
    Effect::new(move |_| {
        if let Some(sy) = synced_year
            && let Ok(parsed) = sy.get().parse::<i32>()
            && matches!(parsed, 2026 | 2027)
        {
            set_year.set(parsed);
            set_offset.set(0);
        }
        if let Some(su) = synced_unit {
            let unit_name = su.get();
            if is_superadmin {
                if unit_name == "Semua Unit" {
                    set_room_id.set(None);
                    set_offset.set(0);
                } else if let Some((rid, _)) = rooms_sync.iter().find(|(_, n)| *n == unit_name) {
                    set_room_id.set(Some(*rid));
                    set_offset.set(0);
                }
            }
        }
    });

    let origin_eff = api_origin.clone();
    let token_eff = auth_token.clone();
    Effect::new(move |_| {
        let y = year.get();
        let r = room_id.get();
        let m = month.get();
        let q = search_applied.get();
        let off = offset.get();
        let _tick = reload_tick.get();
        let origin = origin_eff.clone();
        let token = token_eff.clone();
        set_loading.set(true);
        set_error_msg.set(None);
        let query = DirectoryQuery {
            year: y,
            room_id: r,
            month: m,
            search: q,
            limit: PAGE_SIZE,
            offset: off,
        };
        spawn_local(async move {
            match post_directory(&origin, &token, &query).await {
                Ok(data) => {
                    set_directory.set(Some(data));
                    set_error_msg.set(None);
                }
                Err(err) => {
                    set_error_msg.set(Some(err));
                }
            }
            set_loading.set(false);
        });
    });

    view! {
        <div id="patient-directory-live" style="display:flex;flex-direction:column;gap:14px">
            <PatientFilterBar
                year=year
                set_year=set_year
                room_id=room_id
                set_room_id=set_room_id
                month=month
                set_month=set_month
                rooms=rooms
                is_superadmin=is_superadmin
                loading=loading
                on_reload=Callback::new(move |_| {
                    set_offset.set(0);
                    set_reload_tick.update(|v| *v = v.wrapping_add(1));
                })
            />

            <div
                class="card"
                style="padding:12px 16px;display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:10px"
            >
                <form
                    style="display:flex;flex:1;min-width:240px;gap:8px;align-items:center"
                    on:submit=move |ev| {
                        ev.prevent_default();
                        set_offset.set(0);
                        set_search_applied.set(search_input.get());
                    }
                >
                    <input
                        type="search"
                        placeholder="Cari No. RM, nama pasien, diagnosa, ICD-10, atau DPJP..."
                        aria-label="Cari pasien"
                        style="flex:1;min-width:0;padding:7px 12px;border:1px solid var(--border);border-radius:8px;background:var(--field);color:var(--text);font:inherit"
                        prop:value=move || search_input.get()
                        on:input=move |ev| set_search_input.set(input_value(ev))
                    />
                    <button type="submit" class="btn primary">"Cari"</button>
                </form>

                <button
                    type="button"
                    class="btn"
                    on:click=move |_| set_masked.update(|v| *v = !*v)
                >
                    {move || if masked.get() { "Tampilkan Identitas" } else { "Samarkan Identitas" }}
                </button>
            </div>

            {move || {
                if let Some(err) = error_msg.get() {
                    return view! {
                        <section class="card" style="padding:16px;color:var(--text)">
                            <p style="margin:0;font-size:13.5px">{err}</p>
                        </section>
                    }
                    .into_any();
                }
                let Some(dir) = directory.get() else {
                    return view! {
                        <section class="card" style="padding:20px;color:var(--muted);font-size:13.5px">
                            "Memuat indeks pasien..."
                        </section>
                    }
                    .into_any();
                };
                let is_masked = masked.get();
                let total = dir.total;
                let cur_offset = dir.offset;
                let cur_limit = dir.limit.max(1);
                let showing_start = if total == 0 { 0 } else { cur_offset + 1 };
                let showing_end = ((cur_offset + dir.rows.len() as i32) as i64).min(total);
                let has_prev = cur_offset > 0;
                let has_next = (cur_offset as i64 + cur_limit as i64) < total;

                view! {
                    <section class="card" style="padding:16px;display:flex;flex-direction:column;gap:12px">
                        <div style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:8px;font-size:13px;color:var(--muted)">
                            <span class="tabular-nums">
                                {format!("Menampilkan {showing_start}–{showing_end} dari {} pasien unik", format_int(total))}
                            </span>
                            <span>"Mode baca-saja otomatis dari Logbook Indikator"</span>
                        </div>

                        {if dir.rows.is_empty() {
                            view! {
                                <p style="margin:8px 0;color:var(--muted);font-size:13.5px">
                                    "Tidak ada pasien yang cocok dengan filter saat ini."
                                </p>
                            }.into_any()
                        } else {
                            view! {
                                <table style="width:100%;border-collapse:collapse;font-size:13.5px">
                                    <thead>
                                        <tr style="border-bottom:1px solid var(--border);text-align:left;color:var(--muted)">
                                            <th style="padding:8px 10px">"No. RM"</th>
                                            <th style="padding:8px 10px">"Nama Pasien"</th>
                                            <th style="padding:8px 10px;text-align:right">"Episode"</th>
                                            <th style="padding:8px 10px">"Unit"</th>
                                            <th style="padding:8px 10px">"Diagnosa / ICD-10"</th>
                                            <th style="padding:8px 10px">"Kunjungan Terakhir"</th>
                                            <th style="padding:8px 10px;text-align:right">"Rerata LOS"</th>
                                            <th style="padding:8px 10px;text-align:right">"Riwayat"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {dir.rows.into_iter().map(|row| {
                                            let row_for_click = row.clone();
                                            let mrn_txt = mask_mrn(row.mrn.as_deref(), is_masked);
                                            let name_txt = row
                                                .patient_name
                                                .as_deref()
                                                .map(|n| mask_text(n, is_masked))
                                                .unwrap_or_else(|| "—".to_string());
                                            let units_txt = if row.units.is_empty() {
                                                "—".to_string()
                                            } else {
                                                row.units.join(", ")
                                            };
                                            let diag_txt = match (row.latest_icd10.as_deref(), row.latest_diagnosis.as_deref()) {
                                                (Some(c), Some(d)) if !c.is_empty() && !d.is_empty() => format!("{c} — {d}"),
                                                (Some(c), _) if !c.is_empty() => c.to_string(),
                                                (_, Some(d)) if !d.is_empty() => d.to_string(),
                                                _ => "—".to_string(),
                                            };
                                            let last_dt = row.last_date.clone().unwrap_or_else(|| "—".to_string());
                                            let readm = row.has_readmission_30d;
                                            view! {
                                                <tr style="border-bottom:1px solid var(--border)">
                                                    <td class="tabular-nums privacy-mask" style="padding:8px 10px;font-weight:500">{mrn_txt}</td>
                                                    <td style="padding:8px 10px;color:var(--text)">
                                                        <div class="privacy-mask">{name_txt}</div>
                                                        {readm.then(|| view! {
                                                            <span class="chip neutral" style="margin-top:4px;font-size:11px">"Readmisi ≤30h"</span>
                                                        })}
                                                    </td>
                                                    <td class="tabular-nums" style="padding:8px 10px;text-align:right">{format_int(row.episode_count)}</td>
                                                    <td style="padding:8px 10px;color:var(--muted)">{units_txt}</td>
                                                    <td style="padding:8px 10px;color:var(--text)">{diag_txt}</td>
                                                    <td class="tabular-nums" style="padding:8px 10px;color:var(--muted)">{last_dt}</td>
                                                    <td class="tabular-nums" style="padding:8px 10px;text-align:right">{format_opt_days(row.avg_los)}</td>
                                                    <td style="padding:8px 10px;text-align:right">
                                                        <button
                                                            type="button"
                                                            class="btn"
                                                            on:click=move |_| set_selected_patient.set(Some(row_for_click.clone()))
                                                        >
                                                            "Detail"
                                                        </button>
                                                    </td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            }.into_any()
                        }}

                        <div style="display:flex;align-items:center;justify-content:flex-end;gap:8px;padding-top:4px">
                            <button
                                type="button"
                                class="btn"
                                disabled=move || !has_prev || loading.get()
                                on:click=move |_| set_offset.set((cur_offset - PAGE_SIZE).max(0))
                            >
                                "Sebelumnya"
                            </button>
                            <button
                                type="button"
                                class="btn"
                                disabled=move || !has_next || loading.get()
                                on:click=move |_| set_offset.set(cur_offset + PAGE_SIZE)
                            >
                                "Berikutnya"
                            </button>
                        </div>
                    </section>
                }
                .into_any()
            }}

            <Show when=move || selected_patient.get().is_some()>
                {move || {
                    let Some(p) = selected_patient.get() else {
                        return view! { <div></div> }.into_any();
                    };
                    let is_masked = masked.get();
                    let title_name = p
                        .patient_name
                        .as_deref()
                        .map(|n| mask_text(n, is_masked))
                        .unwrap_or_else(|| "Pasien".to_string());
                    let mrn_val = mask_mrn(p.mrn.as_deref(), is_masked);
                    view! {
                        <div
                            class="qlw-modal-backdrop"
                            style="display:flex;justify-content:flex-end;align-items:stretch;padding:0"
                            on:click=move |_| set_selected_patient.set(None)
                        >
                            <aside
                                role="dialog"
                                aria-modal="true"
                                aria-label="Detail Riwayat Episode Pasien"
                                style="width:min(560px,95vw);height:100vh;background:var(--elevated);border-left:1px solid var(--border);display:flex;flex-direction:column;overflow:hidden"
                                on:click=move |ev| ev.stop_propagation()
                            >
                                <div class="qlw-modal-header">
                                    <div>
                                        <h3 style="margin:0;font-size:16px;color:var(--text)">{title_name}</h3>
                                        <div class="tabular-nums" style="font-size:12.5px;color:var(--muted)">
                                            {format!("No. RM: {mrn_val} • {} episode • {} unit", format_int(p.episode_count), format_int(p.unit_count))}
                                        </div>
                                    </div>
                                    <button
                                        type="button"
                                        class="btn"
                                        on:click=move |_| set_selected_patient.set(None)
                                    >
                                        "Tutup"
                                    </button>
                                </div>

                                <div style="padding:16px;overflow-y:auto;display:flex;flex-direction:column;gap:12px">
                                    <div style="display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:10px">
                                        <div class="card" style="padding:10px 12px">
                                            <div style="font-size:11.5px;color:var(--muted)">"Rentang Kunjungan"</div>
                                            <div class="tabular-nums" style="font-size:13.5px;font-weight:600;color:var(--text)">
                                                {format!(
                                                    "{} s.d. {}",
                                                    p.first_date.clone().unwrap_or_else(|| "—".to_string()),
                                                    p.last_date.clone().unwrap_or_else(|| "—".to_string())
                                                )}
                                            </div>
                                        </div>
                                        <div class="card" style="padding:10px 12px">
                                            <div style="font-size:11.5px;color:var(--muted)">"Rerata LOS / Readmisi"</div>
                                            <div class="tabular-nums" style="font-size:13.5px;font-weight:600;color:var(--text)">
                                                {format!(
                                                    "{} • {}",
                                                    format_opt_days(p.avg_los),
                                                    if p.has_readmission_30d { "Ya (≤30h)" } else { "Tidak" }
                                                )}
                                            </div>
                                        </div>
                                    </div>

                                    <h4 style="margin:4px 0 0;font-size:13.5px;color:var(--text)">"Riwayat Episode Terbaru (maks. 10)"</h4>
                                    {if p.recent_episodes.is_empty() {
                                        view! { <p style="margin:0;color:var(--muted);font-size:13px">"Tidak ada rincian episode."</p> }.into_any()
                                    } else {
                                        view! {
                                            <div style="display:flex;flex-direction:column;gap:8px">
                                                {p.recent_episodes.into_iter().map(|ep| {
                                                    let dt = ep.record_date.unwrap_or_else(|| "—".to_string());
                                                    let diag = ep.diagnosis.unwrap_or_else(|| "—".to_string());
                                                    let icd = ep.icd10.unwrap_or_default();
                                                    let dpjp = ep.dpjp.unwrap_or_else(|| "—".to_string());
                                                    let discharge = ep.discharge_status.unwrap_or_else(|| "—".to_string());
                                                    view! {
                                                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                                                            <div style="display:flex;justify-content:space-between;gap:8px;align-items:center">
                                                                <strong style="font-size:13.5px;color:var(--text)">{ep.room_name}</strong>
                                                                <span class="tabular-nums" style="font-size:12px;color:var(--muted)">{dt}</span>
                                                            </div>
                                                            <div style="font-size:13px;color:var(--text)">
                                                                {if icd.is_empty() { diag } else { format!("{icd} — {diag}") }}
                                                            </div>
                                                            <div style="font-size:12px;color:var(--muted);display:flex;flex-wrap:wrap;gap:10px">
                                                                <span>{format!("DPJP: {dpjp}")}</span>
                                                                <span>{format!("LOS: {}", format_opt_days(ep.los_days))}</span>
                                                                <span>{format!("Pulang: {discharge}")}</span>
                                                            </div>
                                                            {ep.inacbg_code.map(|code| view! {
                                                                <div class="tabular-nums" style="font-size:12px;color:var(--muted);padding-top:4px;border-top:1px solid var(--border)">
                                                                    {format!(
                                                                        "INA-CBG: {code} • Tarif RS {} • INA-CBG {}",
                                                                        ep.tarif_rs.map(format_rupiah).unwrap_or_else(|| "—".to_string()),
                                                                        ep.tariff_inacbg.map(format_rupiah).unwrap_or_else(|| "—".to_string())
                                                                    )}
                                                                </div>
                                                            })}
                                                        </div>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        }.into_any()
                                    }}
                                </div>
                            </aside>
                        </div>
                    }.into_any()
                }}
            </Show>
        </div>
    }
    .into_any()
}

/// 3. Pola Perawatan (`patient-patterns` & `realcost`) — 6 tabs:
/// `icd10`, `los`, `readmission`, `visite`, `discharge`, `realcost`.
#[component]
pub fn PatientPatternsLive(
    section: String,
    api_origin: String,
    auth_token: String,
    rooms: Vec<(i64, String)>,
    is_superadmin: bool,
    default_room_id: Option<i64>,
    #[prop(optional)] synced_year: Option<ReadSignal<String>>,
    #[prop(optional)] synced_unit: Option<ReadSignal<String>>,
) -> impl IntoView {
    let tab = canonical_pattern_tab(&section);
    if auth_token.trim().is_empty() {
        return empty_auth_notice("patient-patterns-live", "Pola Perawatan Pasien");
    }

    let initial_room = if is_superadmin { None } else { default_room_id };
    let (year, set_year) = signal(2026i32);
    let (room_id, set_room_id) = signal(initial_room);
    let (month, set_month) = signal(Option::<i32>::None);
    let (reload_tick, set_reload_tick) = signal(0u32);
    let (loading, set_loading) = signal(false);
    let (error_msg, set_error_msg) = signal(Option::<String>::None);
    let (summary, set_summary) = signal(Option::<SummaryResponse>::None);

    let rooms_sync = rooms.clone();
    Effect::new(move |_| {
        if let Some(sy) = synced_year
            && let Ok(parsed) = sy.get().parse::<i32>()
            && matches!(parsed, 2026 | 2027)
        {
            set_year.set(parsed);
        }
        if let Some(su) = synced_unit {
            let unit_name = su.get();
            if is_superadmin {
                if unit_name == "Semua Unit" {
                    set_room_id.set(None);
                } else if let Some((rid, _)) = rooms_sync.iter().find(|(_, n)| *n == unit_name) {
                    set_room_id.set(Some(*rid));
                }
            }
        }
    });

    let origin_eff = api_origin.clone();
    let token_eff = auth_token.clone();
    Effect::new(move |_| {
        let y = year.get();
        let r = room_id.get();
        let m = month.get();
        let _tick = reload_tick.get();
        let origin = origin_eff.clone();
        let token = token_eff.clone();
        set_loading.set(true);
        set_error_msg.set(None);
        spawn_local(async move {
            match post_summary(&origin, &token, y, r, m).await {
                Ok(data) => {
                    set_summary.set(Some(data));
                    set_error_msg.set(None);
                }
                Err(err) => {
                    set_error_msg.set(Some(err));
                }
            }
            set_loading.set(false);
        });
    });

    view! {
        <div id="patient-patterns-live" data-pattern-tab=tab style="display:flex;flex-direction:column;gap:14px">
            <PatientFilterBar
                year=year
                set_year=set_year
                room_id=room_id
                set_room_id=set_room_id
                month=month
                set_month=set_month
                rooms=rooms
                is_superadmin=is_superadmin
                loading=loading
                on_reload=Callback::new(move |_| set_reload_tick.update(|v| *v = v.wrapping_add(1)))
            />

            {move || {
                if let Some(err) = error_msg.get() {
                    return view! {
                        <section class="card" style="padding:16px;color:var(--text)">
                            <p style="margin:0;font-size:13.5px">{err}</p>
                        </section>
                    }
                    .into_any();
                }
                let Some(data) = summary.get() else {
                    return view! {
                        <section class="card" style="padding:20px;color:var(--muted);font-size:13.5px">
                            "Menghitung pola perawatan pasien..."
                        </section>
                    }
                    .into_any();
                };

                match tab {
                    "icd10" => {
                        let rows = data.icd10;
                        view! {
                            <section class="card" style="padding:18px;display:flex;flex-direction:column;gap:12px">
                                <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px">
                                    <h3 style="margin:0;font-size:15px;color:var(--text)">"Top 25 Diagnosis & Kode ICD-10"</h3>
                                    <span style="font-size:12px;color:var(--muted)">"Proteksi sel kecil aktif (n < 5 disamarkan)"</span>
                                </div>
                                {if rows.is_empty() {
                                    view! { <p style="margin:0;color:var(--muted);font-size:13.5px">"Belum ada data diagnosa pada filter ini."</p> }.into_any()
                                } else {
                                    view! {
                                        <table style="width:100%;border-collapse:collapse;font-size:13.5px">
                                            <thead>
                                                <tr style="border-bottom:1px solid var(--border);text-align:left;color:var(--muted)">
                                                    <th style="padding:8px 10px">"Kode ICD-10"</th>
                                                    <th style="padding:8px 10px">"Diagnosa"</th>
                                                    <th style="padding:8px 10px;text-align:right">"Jumlah Episode"</th>
                                                    <th style="padding:8px 10px;text-align:right">"Rerata LOS"</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {rows.into_iter().map(|r| {
                                                    let code_lbl = if r.code.is_empty() { "—".to_string() } else { r.code };
                                                    view! {
                                                        <tr style="border-bottom:1px solid var(--border)">
                                                            <td class="tabular-nums" style="padding:8px 10px;font-weight:600">{code_lbl}</td>
                                                            <td style="padding:8px 10px;color:var(--text)">{r.diagnosis}</td>
                                                            <td class="tabular-nums" style="padding:8px 10px;text-align:right">
                                                                {format_opt_count(r.count, r.suppressed)}
                                                            </td>
                                                            <td class="tabular-nums" style="padding:8px 10px;text-align:right;color:var(--muted)">
                                                                {format_opt_days(r.los_mean)}
                                                            </td>
                                                        </tr>
                                                    }
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    }.into_any()
                                }}
                            </section>
                        }.into_any()
                    }
                    "los" => {
                        let los = data.los;
                        let max_band = los.bands.iter().map(|b| b.count).max().unwrap_or(1).max(1);
                        view! {
                            <div style="display:flex;flex-direction:column;gap:14px">
                                <div class="aureka-kpi-strip" role="region" aria-label="Statistik Length of Stay">
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Observasi LOS"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_int(los.count)}</span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Rerata LOS"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_opt_days(los.mean)}</span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Median LOS"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_opt_days(los.median)}</span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Rentang P25 – P75"</span>
                                        <span class="aureka-kpi-value tabular-nums">
                                            {format!("{} – {}", format_opt_days(los.p25), format_opt_days(los.p75))}
                                        </span>
                                    </div>
                                </div>

                                <section class="card" style="padding:18px;display:flex;flex-direction:column;gap:12px">
                                    <h3 style="margin:0;font-size:15px;color:var(--text)">"Distribusi Lama Rawat (LOS)"</h3>
                                    <div style="display:flex;flex-direction:column;gap:10px">
                                        {los.bands.into_iter().map(|b| {
                                            let pct = ((b.count as f64 / max_band as f64) * 100.0).clamp(0.0, 100.0);
                                            view! {
                                                <div style="display:grid;grid-template-columns:100px 1fr 90px;align-items:center;gap:10px;font-size:13.5px">
                                                    <span style="color:var(--text)">{b.label}</span>
                                                    <div style="height:10px;border-radius:999px;background:var(--border);overflow:hidden">
                                                        <div style=format!("height:100%;width:{pct:.1}%;background:var(--brand);border-radius:999px")></div>
                                                    </div>
                                                    <span class="tabular-nums" style="text-align:right;color:var(--muted)">
                                                        {format!("{} ep", format_int(b.count))}
                                                    </span>
                                                </div>
                                            }
                                        }).collect_view()}
                                    </div>
                                </section>
                            </div>
                        }.into_any()
                    }
                    "readmission" => {
                        let rd = data.readmission;
                        view! {
                            <div style="display:flex;flex-direction:column;gap:14px">
                                <div class="aureka-kpi-strip" role="region" aria-label="Ringkasan Readmisi 30 Hari">
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Episode Teridentifikasi RM"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_int(rd.eligible_episodes)}</span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Kunjungan Ulang ≤30 Hari"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_int(rd.repeat_30d)}</span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Tingkat Readmisi"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_opt_pct(rd.rate_pct)}</span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Hari Sama / Tumpang Tindih"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_int(rd.same_day_or_overlap)}</span>
                                    </div>
                                </div>
                                <section class="card" style="padding:18px;font-size:13.5px;color:var(--muted)">
                                    "Kunjungan ulang dihitung otomatis berdasarkan nomor rekam medis ternormalisasi dalam jendela 1 hingga 30 hari setelah episode sebelumnya pada periode dan cakupan unit terpilih."
                                </section>
                            </div>
                        }.into_any()
                    }
                    "visite" => {
                        let vs = data.visite;
                        view! {
                            <div style="display:flex;flex-direction:column;gap:14px">
                                <div class="aureka-kpi-strip" role="region" aria-label="Ringkasan Visite Dokter">
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Total Observasi Visite / DPJP"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_int(vs.total_observations)}</span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"DPJP Terdata"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_int(vs.dpjp_count)}</span>
                                    </div>
                                </div>

                                <section class="card" style="padding:18px;display:flex;flex-direction:column;gap:12px">
                                    <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px">
                                        <h3 style="margin:0;font-size:15px;color:var(--text)">"Sebaran Observasi Visite per Unit"</h3>
                                        <span style="font-size:12px;color:var(--muted)">"Proteksi sel kecil aktif (n < 5 disamarkan)"</span>
                                    </div>
                                    {if vs.by_unit.is_empty() {
                                        view! { <p style="margin:0;color:var(--muted);font-size:13.5px">"Belum ada observasi visite pada filter ini."</p> }.into_any()
                                    } else {
                                        view! {
                                            <table style="width:100%;border-collapse:collapse;font-size:13.5px">
                                                <thead>
                                                    <tr style="border-bottom:1px solid var(--border);text-align:left;color:var(--muted)">
                                                        <th style="padding:8px 10px">"Unit Layanan"</th>
                                                        <th style="padding:8px 10px;text-align:right">"Jumlah Observasi"</th>
                                                    </tr>
                                                </thead>
                                                <tbody>
                                                    {vs.by_unit.into_iter().map(|u| view! {
                                                        <tr style="border-bottom:1px solid var(--border)">
                                                            <td style="padding:8px 10px;color:var(--text)">{u.room_name}</td>
                                                            <td class="tabular-nums" style="padding:8px 10px;text-align:right">
                                                                {format_opt_count(u.observations, u.suppressed)}
                                                            </td>
                                                        </tr>
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        }.into_any()
                                    }}
                                </section>
                            </div>
                        }.into_any()
                    }
                    "discharge" => {
                        let dc = data.discharge;
                        view! {
                            <div style="display:flex;flex-direction:column;gap:14px">
                                <div class="aureka-kpi-strip" role="region" aria-label="Ringkasan Discharge">
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Observasi Status Pulang"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_int(dc.total_observations)}</span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Observasi Waktu Pulang"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_int(dc.time_observations)}</span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Rerata Waktu Pulang"</span>
                                        <span class="aureka-kpi-value tabular-nums">
                                            {dc.mean_minutes.map(|v| format!("{v:.1} mnt")).unwrap_or_else(|| "—".to_string())}
                                        </span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Median Waktu Pulang"</span>
                                        <span class="aureka-kpi-value tabular-nums">
                                            {dc.median_minutes.map(|v| format!("{v:.1} mnt")).unwrap_or_else(|| "—".to_string())}
                                        </span>
                                    </div>
                                </div>

                                <section class="card" style="padding:18px;display:flex;flex-direction:column;gap:12px">
                                    <h3 style="margin:0;font-size:15px;color:var(--text)">"Distribusi Status Pulang"</h3>
                                    {if dc.distribution.is_empty() {
                                        view! { <p style="margin:0;color:var(--muted);font-size:13.5px">"Belum ada observasi status pulang pada filter ini."</p> }.into_any()
                                    } else {
                                        view! {
                                            <table style="width:100%;border-collapse:collapse;font-size:13.5px">
                                                <thead>
                                                    <tr style="border-bottom:1px solid var(--border);text-align:left;color:var(--muted)">
                                                        <th style="padding:8px 10px">"Status Pulang"</th>
                                                        <th style="padding:8px 10px;text-align:right">"Jumlah"</th>
                                                    </tr>
                                                </thead>
                                                <tbody>
                                                    {dc.distribution.into_iter().map(|d| view! {
                                                        <tr style="border-bottom:1px solid var(--border)">
                                                            <td style="padding:8px 10px;color:var(--text)">{d.status}</td>
                                                            <td class="tabular-nums" style="padding:8px 10px;text-align:right">
                                                                {format_opt_count(d.count, d.suppressed)}
                                                            </td>
                                                        </tr>
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        }.into_any()
                                    }}
                                </section>
                            </div>
                        }.into_any()
                    }
                    _ => {
                        let rc = data.realcost;
                        view! {
                            <div style="display:flex;flex-direction:column;gap:14px">
                                <div class="aureka-kpi-strip" role="region" aria-label="Ringkasan Biaya Riil">
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Episode Terhubung INA-CBG"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_int(rc.matched_episodes)}</span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Total Tarif RS"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_rupiah(rc.total_tarif_rs)}</span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Total Tarif INA-CBG"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_rupiah(rc.total_tariff_inacbg)}</span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Total Selisih"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_rupiah(rc.total_selisih)}</span>
                                    </div>
                                </div>

                                <section class="card" style="padding:18px;display:flex;flex-direction:column;gap:12px">
                                    <h3 style="margin:0;font-size:15px;color:var(--text)">"Rekap Biaya Riil per Unit"</h3>
                                    {if rc.by_unit.is_empty() {
                                        view! { <p style="margin:0;color:var(--muted);font-size:13.5px">"Belum ada episode yang terhubung dengan data Biaya Riil pada filter ini."</p> }.into_any()
                                    } else {
                                        view! {
                                            <table style="width:100%;border-collapse:collapse;font-size:13.5px">
                                                <thead>
                                                    <tr style="border-bottom:1px solid var(--border);text-align:left;color:var(--muted)">
                                                        <th style="padding:8px 10px">"Unit Layanan"</th>
                                                        <th style="padding:8px 10px;text-align:right">"Episode"</th>
                                                        <th style="padding:8px 10px;text-align:right">"Tarif RS"</th>
                                                        <th style="padding:8px 10px;text-align:right">"Tarif INA-CBG"</th>
                                                        <th style="padding:8px 10px;text-align:right">"Selisih"</th>
                                                    </tr>
                                                </thead>
                                                <tbody>
                                                    {rc.by_unit.into_iter().map(|u| view! {
                                                        <tr style="border-bottom:1px solid var(--border)">
                                                            <td style="padding:8px 10px;color:var(--text)">{u.room_name}</td>
                                                            <td class="tabular-nums" style="padding:8px 10px;text-align:right">{format_int(u.episodes)}</td>
                                                            <td class="tabular-nums" style="padding:8px 10px;text-align:right">{format_rupiah(u.total_tarif_rs)}</td>
                                                            <td class="tabular-nums" style="padding:8px 10px;text-align:right">{format_rupiah(u.total_tariff_inacbg)}</td>
                                                            <td class="tabular-nums" style="padding:8px 10px;text-align:right">{format_rupiah(u.total_selisih)}</td>
                                                        </tr>
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        }.into_any()
                                    }}
                                </section>

                                <section class="card" style="padding:18px;display:flex;flex-direction:column;gap:12px">
                                    <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px">
                                        <h3 style="margin:0;font-size:15px;color:var(--text)">"Top 20 Kode INA-CBG"</h3>
                                        <span style="font-size:12px;color:var(--muted)">"Proteksi sel kecil aktif (n < 5 disamarkan)"</span>
                                    </div>
                                    {if rc.top_inacbg.is_empty() {
                                        view! { <p style="margin:0;color:var(--muted);font-size:13.5px">"Belum ada kode INA-CBG terhubung."</p> }.into_any()
                                    } else {
                                        view! {
                                            <table style="width:100%;border-collapse:collapse;font-size:13.5px">
                                                <thead>
                                                    <tr style="border-bottom:1px solid var(--border);text-align:left;color:var(--muted)">
                                                        <th style="padding:8px 10px">"Kode INA-CBG"</th>
                                                        <th style="padding:8px 10px">"Deskripsi"</th>
                                                        <th style="padding:8px 10px;text-align:right">"Episode"</th>
                                                        <th style="padding:8px 10px;text-align:right">"Tarif RS"</th>
                                                        <th style="padding:8px 10px;text-align:right">"Tarif INA-CBG"</th>
                                                        <th style="padding:8px 10px;text-align:right">"Selisih"</th>
                                                    </tr>
                                                </thead>
                                                <tbody>
                                                    {rc.top_inacbg.into_iter().map(|c| view! {
                                                        <tr style="border-bottom:1px solid var(--border)">
                                                            <td class="tabular-nums" style="padding:8px 10px;font-weight:600">{c.code}</td>
                                                            <td style="padding:8px 10px;color:var(--text)">{c.description}</td>
                                                            <td class="tabular-nums" style="padding:8px 10px;text-align:right">
                                                                {format_opt_count(c.episodes, c.suppressed)}
                                                            </td>
                                                            <td class="tabular-nums" style="padding:8px 10px;text-align:right">
                                                                {c.total_tarif_rs.map(format_rupiah).unwrap_or_else(|| "—".to_string())}
                                                            </td>
                                                            <td class="tabular-nums" style="padding:8px 10px;text-align:right">
                                                                {c.total_tariff_inacbg.map(format_rupiah).unwrap_or_else(|| "—".to_string())}
                                                            </td>
                                                            <td class="tabular-nums" style="padding:8px 10px;text-align:right">
                                                                {c.total_selisih.map(format_rupiah).unwrap_or_else(|| "—".to_string())}
                                                            </td>
                                                        </tr>
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        }.into_any()
                                    }}
                                </section>
                            </div>
                        }.into_any()
                    }
                }
            }}
        </div>
    }
    .into_any()
}
