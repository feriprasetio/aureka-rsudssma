//! Interactive multi-year (2026 & 2027) Worksheet Indikator Mutu Unit (Opsi 3: Split-Pane Live)
//! & Capaian Indikator workspace supporting all 38 RSUD SSMA units across all 5 measurement grains
//! with Excel-equivalent live computed formulas, dynamic dropdowns, Audit Medis filtering,
//! Code 1 / Code 3 evaluation, full-dataset Neon aggregates, CSV export, and 3-tier modal entry.
use aureka_engine::{episode, indicator, logbook_form, logbook_layout};
use gloo_net::http::Request;
use leptos::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use wasm_bindgen_futures::spawn_local;
use web_sys::wasm_bindgen::{JsCast, JsValue};

const PAGE_SIZE: i32 = 25;
const RETAINED_2026_ROOMS: [u32; 4] = [5, 16, 17, 38];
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

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedSummary {
    pub records: u64,
    pub numerator: u64,
    pub denominator: u64,
    pub rate: Option<f64>,
    pub status: Option<String>,
    pub months: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct QualityProfileItem {
    pub id: String,
    pub code: String,
    pub name: String,
    pub category: String,
    pub target: String,
    pub target_operator: Option<String>,
    pub target_value: Option<f64>,
    pub room_id: Option<i64>,
    pub room_name: String,
    pub profile_year: Option<i64>,
    pub measurement_grain: String,
    pub numerator_definition: String,
    pub denominator_definition: String,
    pub options_json: Value,
    pub schema_json: Value,
    pub profile_detail: Value,
    pub imported_summary: Option<ImportedSummary>,
}

impl QualityProfileItem {
    pub fn as_engine_profile(&self) -> Value {
        json!({
            "id": self.id,
            "code": self.code,
            "title": self.name,
            "indicator_type": self.category,
            "target_text": self.target,
            "target_operator": self.target_operator,
            "target_value": self.target_value,
            "room_id": self.room_id,
            "room": self.room_name,
            "profile_year": self.profile_year,
            "measurement_grain": self.measurement_grain,
            "options_json": self.options_json,
            "schema_json": self.schema_json,
        })
    }

    pub fn is_lower_is_better(&self) -> bool {
        indicator::is_lower_is_better(&self.as_engine_profile())
    }

    pub fn direction_label(&self) -> &'static str {
        if self.is_lower_is_better() {
            "Target Minimal"
        } else {
            "Target Optimal"
        }
    }
}

fn normalize_display_mrn(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed.strip_suffix(".0").unwrap_or(trimmed).to_string()
}

fn normalize_display_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    trimmed
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => {
                    let mut out = first.to_uppercase().to_string();
                    out.push_str(&chars.as_str().to_lowercase());
                    out
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn normalize_field_label(raw: &str) -> String {
    if raw.eq_ignore_ascii_case("Lenght of Stay") {
        "Length of Stay".to_string()
    } else {
        raw.to_string()
    }
}

fn compact_status_label(raw: &str) -> &'static str {
    let lower = raw.trim().to_lowercase();
    if lower.starts_with("terimpor") || lower.contains("import") {
        "Terimpor"
    } else if lower.starts_with("verif") || lower.contains("valid") {
        "Verifikasi"
    } else if lower.starts_with("draft") {
        "Draft"
    } else {
        "Manual"
    }
}

fn human_indicator_label(raw: &str) -> String {
    raw.replace(" (Code 1)", "")
        .replace(" (Code 2)", "")
        .replace(" (Code 3)", "")
        .replace("(Code 1)", "")
        .replace("(Code 2)", "")
        .replace("(Code 3)", "")
        .trim()
        .to_string()
}

#[derive(Clone, Debug, PartialEq)]
pub struct RoomEntry {
    pub id: i64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
struct LogbookRow {
    id: String,
    room: u32,
    year: i32,
    record_date: String,
    status: String,
    revision: u32,
    fields: Value,
    answers: Value,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct IndicatorAgg {
    c1: u64,
    c2: u64,
    c3: u64,
    den: u64,
}

#[derive(Clone, Debug, PartialEq)]
struct EditingTarget {
    id: String,
    revision: u32,
}

#[derive(Clone, Debug, PartialEq)]
struct LiveIndicatorCard {
    code: String,
    name: String,
    target_text: String,
    lower_is_better: bool,
    num: u64,
    den: u64,
    rate: Option<f64>,
    status_kind: &'static str, // "ok" | "warn" | "bad" | "empty"
    status_label: &'static str,
}

pub fn parse_imported_summary(schema_json: &Value) -> Option<ImportedSummary> {
    let summary = schema_json.get("imported_summary")?;
    if !summary.is_object() {
        return None;
    }
    let records = summary.get("records").and_then(Value::as_u64).unwrap_or(0);
    let numerator = summary
        .get("numerator")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let denominator = summary
        .get("denominator")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if records == 0 && denominator == 0 {
        return None;
    }
    let rate = summary.get("rate").and_then(Value::as_f64);
    let status = summary
        .get("status")
        .and_then(Value::as_str)
        .map(str::to_string);
    let mut months = BTreeMap::new();
    if let Some(map) = summary.get("months").and_then(Value::as_object) {
        for (k, v) in map {
            if let Some(n) = v.as_u64() {
                months.insert(k.clone(), n);
            }
        }
    }
    Some(ImportedSummary {
        records,
        numerator,
        denominator,
        rate,
        status,
        months,
    })
}

fn parse_year(raw: &str) -> i32 {
    match raw.trim() {
        "2027" => 2027,
        _ => 2026,
    }
}

fn evaluate_indicator_status(
    profile: &QualityProfileItem,
    num: u64,
    den: u64,
) -> (Option<f64>, &'static str, &'static str) {
    if den == 0 {
        return (None, "empty", "Belum Ada Data");
    }
    let rate = (num as f64 / den as f64) * 100.0;
    let target = profile
        .target_value
        .unwrap_or(if profile.is_lower_is_better() {
            0.0
        } else {
            100.0
        });
    let op = profile
        .target_operator
        .as_deref()
        .unwrap_or(if profile.is_lower_is_better() {
            "<="
        } else {
            ">="
        });
    let met = match op {
        "=" | "==" => {
            if profile.is_lower_is_better() {
                rate <= target + 0.001
            } else {
                rate + 0.001 >= target
            }
        }
        "<=" => rate <= target + 0.001,
        "<" => rate < target,
        ">" => rate > target,
        _ => rate + 0.001 >= target,
    };
    if met {
        return (Some(rate), "ok", "Tercapai");
    }
    let near = if profile.is_lower_is_better() {
        rate <= target + 5.0
    } else {
        rate + 10.0 >= target
    };
    if near {
        (Some(rate), "warn", "Mendekati")
    } else {
        (Some(rate), "bad", "Di Bawah Target")
    }
}

fn parse_aggregates(val: &Value) -> BTreeMap<String, IndicatorAgg> {
    let mut out = BTreeMap::new();
    if let Some(obj) = val.as_object() {
        for (code, item) in obj {
            out.insert(
                code.clone(),
                IndicatorAgg {
                    c1: item.get("c1").and_then(Value::as_u64).unwrap_or(0),
                    c2: item.get("c2").and_then(Value::as_u64).unwrap_or(0),
                    c3: item.get("c3").and_then(Value::as_u64).unwrap_or(0),
                    den: item.get("den").and_then(Value::as_u64).unwrap_or(0),
                },
            );
        }
    }
    out
}

fn extract_answer_code(val: &Value) -> Option<u8> {
    if let Some(obj) = val.as_object() {
        if let Some(c) = obj.get("code").and_then(Value::as_u64) {
            return u8::try_from(c).ok().filter(|&n| (1..=3).contains(&n));
        }
        if let Some(s) = obj.get("code").and_then(Value::as_str) {
            return s.parse::<u8>().ok().filter(|&n| (1..=3).contains(&n));
        }
    }
    if let Some(s) = val.as_str() {
        if s == "1" || s.contains("(Code 1)") {
            return Some(1);
        }
        if s == "2" || s.contains("(Code 2)") {
            return Some(2);
        }
        if s == "3" || s.contains("(Code 3)") {
            return Some(3);
        }
    }
    None
}

fn extract_answer_text(val: &Value) -> String {
    if let Some(obj) = val.as_object() {
        if let Some(ans) = obj.get("answer").and_then(Value::as_str) {
            return ans.to_string();
        }
        if let (Some(n), Some(d)) = (
            obj.get("numerator").and_then(Value::as_f64),
            obj.get("denominator").and_then(Value::as_f64),
        ) {
            return format!("{n:.0} / {d:.0}");
        }
        if let Some(c) = obj.get("code") {
            return format!("Code {c}");
        }
    }
    if let Some(s) = val.as_str() {
        return s.to_string();
    }
    String::new()
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn trigger_csv_download(filename: &str, content: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let parts = js_sys::Array::of1(&JsValue::from_str(content));
    let Ok(blob) = web_sys::Blob::new_with_str_sequence(&parts) else {
        return;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return;
    };
    if let Ok(el) = document.create_element("a")
        && let Ok(a) = el.dyn_into::<web_sys::HtmlAnchorElement>()
    {
        a.set_href(&url);
        a.set_download(filename);
        let _ = a.set_attribute("style", "display:none");
        if let Some(body) = document.body() {
            let _ = body.append_child(&a);
            a.click();
            let _ = body.remove_child(&a);
        }
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

fn compute_room_values(room: u32, fields: &Value, schema: &Value) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let room_key = room.to_string();
    let candidates = [
        "Kategori Pasien",
        "Lenght of Stay",
        "Length of Stay",
        "Umur",
        "Kecepatan Respon (Menit)",
        "Waktu Tunggu (Menit)",
        "Selisih Waktu",
        "Lamanya Tindak Lanjut",
        "Skor Edukasi",
        "Kelayakan MMD",
    ];
    for field in candidates {
        if let Some(val) = logbook_layout::computed_display(room, field, fields, "")
            && !val.trim().is_empty()
        {
            out.insert(field.to_string(), val);
        }
    }
    if let Some(arr) = schema
        .get(&room_key)
        .and_then(|r| r.get("fields"))
        .and_then(Value::as_array)
    {
        for f in arr {
            if let Some(label) = f["label"].as_str().or_else(|| f["key"].as_str())
                && !out.contains_key(label)
                && let Some(val) = logbook_layout::computed_display(room, label, fields, "")
                && !val.trim().is_empty()
            {
                out.insert(label.to_string(), val);
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
async fn fetch_neon_logbook_rows(
    api_origin: String,
    token: String,
    room: u32,
    year: i32,
    search: String,
    month: Option<i32>,
    limit: i32,
    offset: i32,
) -> Result<(u64, Vec<LogbookRow>, BTreeMap<String, IndicatorAgg>), String> {
    if api_origin.is_empty() || token.is_empty() {
        return Err("Sesi staf belum aktif. Silakan masuk kembali.".to_string());
    }
    let url = format!("{api_origin}/api/v1/quality/logbook-records");
    let body = json!({
        "room_id": i64::from(room),
        "profile_year": year,
        "search": search,
        "limit": limit,
        "offset": offset,
        "month": month,
    });
    let resp = Request::post(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .map_err(|_| "Gagal menyiapkan permintaan data logbook.".to_string())?
        .send()
        .await
        .map_err(|_| "Koneksi ke server terputus. Periksa jaringan lalu coba lagi.".to_string())?;
    if resp.status() == 401 {
        return Err("Sesi berakhir (401). Silakan masuk kembali.".to_string());
    }
    if resp.status() == 403 {
        return Err("Akses unit ditolak (kode 403). Periksa hak akses unit Anda.".to_string());
    }
    if !resp.ok() {
        return Err(format!(
            "Gagal memuat data logbook (kode {}).",
            resp.status()
        ));
    }
    let payload: Value = resp
        .json()
        .await
        .map_err(|_| "Format respons data logbook tidak valid.".to_string())?;
    let total = payload["total"].as_u64().unwrap_or(0);
    let aggregates = parse_aggregates(&payload["aggregates"]);
    let rows = payload["rows"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|item| LogbookRow {
                    id: item["id"].as_str().unwrap_or_default().to_string(),
                    room,
                    year,
                    record_date: item["record_date"].as_str().unwrap_or_default().to_string(),
                    status: item["status"].as_str().unwrap_or("imported").to_string(),
                    revision: item["revision"]
                        .as_u64()
                        .and_then(|n| u32::try_from(n).ok())
                        .unwrap_or(0),
                    fields: item["fields"].clone(),
                    answers: item["answers"].clone(),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok((total, rows, aggregates))
}

#[allow(clippy::too_many_arguments)]
async fn save_neon_logbook_row(
    api_origin: String,
    token: String,
    room: u32,
    year: i32,
    editing: Option<EditingTarget>,
    fields: Value,
    answers: Value,
) -> Result<(String, u32), String> {
    if api_origin.is_empty() || token.is_empty() {
        return Err("Sesi staf belum aktif. Silakan masuk kembali.".to_string());
    }
    let url = format!("{api_origin}/api/v1/quality/episode-drafts");
    let (rec_id, rev) = if let Some(target) = editing {
        (target.id, target.revision)
    } else {
        let create_resp = Request::post(&url)
            .header("Authorization", &format!("Bearer {token}"))
            .header("Content-Type", "application/json")
            .body(json!({ "action": "create", "room": room }).to_string())
            .map_err(|_| "Gagal menyiapkan permintaan buat draf.".to_string())?
            .send()
            .await
            .map_err(|_| "Koneksi ke server terputus saat membuat draf catatan.".to_string())?;
        if !create_resp.ok() {
            return Err(format!(
                "Gagal menyimpan draf catatan (kode {}).",
                create_resp.status()
            ));
        }
        let created: Value = create_resp
            .json()
            .await
            .map_err(|_| "Format respons pembuatan draf tidak valid.".to_string())?;
        let id = created["id"]
            .as_str()
            .ok_or_else(|| "Nomor catatan baru tidak diterima dari server.".to_string())?
            .to_string();
        let revision = created["revision"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0);
        (id, revision)
    };

    let save_resp = Request::post(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .body(
            json!({
                "action": "save",
                "id": rec_id,
                "revision": rev,
                "room": room,
                "profile_year": year,
                "fields": fields,
                "answers": answers,
            })
            .to_string(),
        )
        .map_err(|_| "Gagal menyiapkan payload simpan logbook.".to_string())?
        .send()
        .await
        .map_err(|_| "Koneksi ke server terputus saat menyimpan catatan.".to_string())?;
    if !save_resp.ok() {
        return Err(format!(
            "Gagal menyimpan data logbook (kode {}).",
            save_resp.status()
        ));
    }
    let saved: Value = save_resp
        .json()
        .await
        .map_err(|_| "Format respons penyimpanan tidak valid.".to_string())?;
    let next_rev = saved["revision"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(rev + 1);
    Ok((rec_id, next_rev))
}

#[component]
pub fn QualityLogbookWorkspace(
    tab: String,
    #[prop(optional)] subtab: Option<ReadSignal<String>>,
    rooms: Signal<Vec<RoomEntry>>,
    profiles: Signal<Vec<QualityProfileItem>>,
    selected_year: ReadSignal<String>,
    on_select_year: Callback<String>,
    selected_unit: ReadSignal<String>,
    on_select_unit: Callback<String>,
    is_superadmin: bool,
    user_room_id: Option<i64>,
    api_origin: String,
    user_token: String,
    catalog_loading: ReadSignal<bool>,
    on_reload: Callback<()>,
) -> impl IntoView {
    if tab == "komparasi" || tab == "Komparasi Lintas Unit" {
        return view! {
            <crate::quality_cross_unit::QualityCrossUnitView
                selected_year=selected_year
                api_origin=api_origin
                user_token=user_token
            />
        }
        .into_any();
    }
    if tab == "capaian" || tab == "Capaian Indikator" {
        return view! {
            <QualityAchievementView
                subtab=subtab
                rooms=rooms
                profiles=profiles
                selected_year=selected_year
                on_select_year=on_select_year
                selected_unit=selected_unit
                on_select_unit=on_select_unit
                is_superadmin=is_superadmin
                user_room_id=user_room_id
                api_origin=api_origin
                user_token=user_token
                catalog_loading=catalog_loading
                on_reload=on_reload
            />
        }
        .into_any();
    }

    let schema: Value = serde_json::from_str(episode::LAYOUTS).unwrap_or_default();
    let (local_room_id, set_local_room_id) = signal(
        user_room_id
            .and_then(|id| u32::try_from(id).ok())
            .filter(|id| (1..=38).contains(id))
            .unwrap_or(1u32),
    );
    let _ = (is_superadmin, set_local_room_id);
    let (neon_rows, set_neon_rows) = signal(Vec::<LogbookRow>::new());
    let (neon_total, set_neon_total) = signal(0u64);
    let (neon_aggregates, set_neon_aggregates) = signal(BTreeMap::<String, IndicatorAgg>::new());
    let (rows_loading, set_rows_loading) = signal(false);
    let (rows_error, set_rows_error) = signal(Option::<String>::None);
    let (search_query, set_search_query) = signal(String::new());
    let (applied_search, set_applied_search) = signal(String::new());
    let (selected_month, set_selected_month) = signal(Option::<i32>::None);
    let (current_page, set_current_page) = signal(0i32);
    let (reload_tick, set_reload_tick) = signal(0u64);

    // Right pane state: "live" (Live Capaian) | "detail" (Detail Baris)
    let (right_tab, set_right_tab) = signal("live".to_string());
    let (profile_modal_item, set_profile_modal_item) = signal(Option::<Value>::None);
    let (live_filter, set_live_filter) = signal("all".to_string()); // "all" | "attention"
    let (selected_row_id, set_selected_row_id) = signal(Option::<String>::None);

    // 3-Tier Modal state (+ Data Baru / Edit) & Confirm Delete Modal
    let (modal_open, set_modal_open) = signal(false);
    let (editing_target, set_editing_target) = signal(Option::<EditingTarget>::None);
    let (form_values, set_form_values) = signal(BTreeMap::<String, String>::new());
    let (answer_values, set_answer_values) = signal(BTreeMap::<String, String>::new());
    let (form_error, set_form_error) = signal(Option::<String>::None);
    let (form_saving, set_form_saving) = signal(false);
    let (toast_message, set_toast_message) = signal(Option::<String>::None);
    let (delete_confirm_id, set_delete_confirm_id) = signal(Option::<String>::None);

    let active_year = Memo::new(move |_| parse_year(&selected_year.get()));
    let active_room_id = Memo::new(move |_| {
        let chosen = selected_unit.get();
        if let Some(found) = rooms
            .get()
            .into_iter()
            .find(|r| r.name == chosen || r.id.to_string() == chosen)
            && let Ok(id) = u32::try_from(found.id)
            && (1..=38).contains(&id)
        {
            return id;
        }
        local_room_id.get()
    });

    let active_room_name = Memo::new(move |_| {
        let rid = i64::from(active_room_id.get());
        rooms
            .get()
            .into_iter()
            .find(|r| r.id == rid)
            .map(|r| r.name)
            .unwrap_or_else(|| format!("Unit {rid}"))
    });

    let active_profiles = Memo::new(move |_| {
        let rid = i64::from(active_room_id.get());
        let year = i64::from(active_year.get());
        let all = profiles.get();
        let mut filtered: Vec<QualityProfileItem> = all
            .iter()
            .filter(|p| p.room_id == Some(rid) && p.profile_year.unwrap_or(2026) == year)
            .cloned()
            .collect();
        if filtered.is_empty()
            && year == 2027
            && RETAINED_2026_ROOMS.contains(&active_room_id.get())
        {
            filtered = all
                .iter()
                .filter(|p| p.room_id == Some(rid) && p.profile_year.unwrap_or(2026) == 2026)
                .cloned()
                .collect();
        }
        filtered.sort_by(|a, b| a.code.cmp(&b.code));
        filtered
    });

    // Auto-fetch Neon rows + aggregates whenever room, year, search, month, page, or reload_tick changes.
    {
        let api_origin_fetch = api_origin.clone();
        let token_fetch = user_token.clone();
        Effect::new(move |_| {
            let room = active_room_id.get();
            let year = active_year.get();
            let search = applied_search.get();
            let month = selected_month.get();
            let page = current_page.get().max(0);
            let _tick = reload_tick.get();
            let origin = api_origin_fetch.clone();
            let token = token_fetch.clone();
            set_rows_loading.set(true);
            set_rows_error.set(None);
            spawn_local(async move {
                match fetch_neon_logbook_rows(
                    origin,
                    token,
                    room,
                    year,
                    search,
                    month,
                    PAGE_SIZE,
                    page * PAGE_SIZE,
                )
                .await
                {
                    Ok((total, rows, aggregates)) => {
                        set_neon_total.set(total);
                        set_neon_rows.set(rows);
                        set_neon_aggregates.set(aggregates);
                        set_rows_loading.set(false);
                    }
                    Err(err) => {
                        set_rows_error.set(Some(err));
                        set_rows_loading.set(false);
                    }
                }
            });
        });
    }

    // Live indicator cards derived from full-dataset Neon aggregates.
    let live_cards = Memo::new(move |_| {
        let aggs = neon_aggregates.get();
        active_profiles
            .get()
            .into_iter()
            .map(|p| {
                let agg = aggs.get(&p.code).cloned().unwrap_or_default();
                let lower = p.is_lower_is_better();
                let num = if lower { agg.c3 } else { agg.c1 };
                let den = agg.den;
                let (rate, status_kind, status_label) = evaluate_indicator_status(&p, num, den);
                LiveIndicatorCard {
                    code: p.code,
                    name: p.name,
                    target_text: p.target,
                    lower_is_better: lower,
                    num,
                    den,
                    rate,
                    status_kind,
                    status_label,
                }
            })
            .collect::<Vec<_>>()
    });

    // KPI Strip metrics.
    let kpi_stats = Memo::new(move |_| {
        let cards = live_cards.get();
        let total_ind = cards.len();
        let met_count = cards.iter().filter(|c| c.status_kind == "ok").count();
        let attention_count = cards
            .iter()
            .filter(|c| matches!(c.status_kind, "warn" | "bad"))
            .count();
        let pos_rates: Vec<f64> = cards
            .iter()
            .filter(|c| !c.lower_is_better)
            .filter_map(|c| c.rate)
            .collect();
        let avg_pos = if pos_rates.is_empty() {
            None
        } else {
            Some(pos_rates.iter().sum::<f64>() / pos_rates.len() as f64)
        };
        (total_ind, met_count, avg_pos, attention_count)
    });

    let open_create_modal = move || {
        set_editing_target.set(None);
        set_form_values.set(BTreeMap::new());
        set_answer_values.set(BTreeMap::new());
        set_form_error.set(None);
        set_modal_open.set(true);
    };

    let open_edit_modal = move |row: LogbookRow| {
        let mut fvals = BTreeMap::new();
        if let Some(obj) = row.fields.as_object() {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    fvals.insert(k.clone(), s.to_string());
                } else if !v.is_null() {
                    fvals.insert(k.clone(), v.to_string());
                }
            }
        }
        let mut avals = BTreeMap::new();
        if let Some(obj) = row.answers.as_object() {
            for (k, v) in obj {
                let text = extract_answer_text(v);
                if !text.is_empty() {
                    avals.insert(k.clone(), text);
                }
            }
        }
        set_editing_target.set(Some(EditingTarget {
            id: row.id,
            revision: row.revision,
        }));
        set_form_values.set(fvals);
        set_answer_values.set(avals);
        set_form_error.set(None);
        set_modal_open.set(true);
    };

    let schema_for_submit = schema.clone();
    let schema_for_table = schema.clone();
    let schema_for_detail = schema.clone();
    let schema_for_modal = schema.clone();
    let api_origin_save = api_origin.clone();
    let token_save = user_token.clone();

    let submit_modal = Callback::new(move |keep_open_for_next: bool| {
        let room = active_room_id.get();
        let year = active_year.get();
        let raw_fields = form_values.get();
        let raw_answers = answer_values.get();
        let fields_json = Value::Object(
            raw_fields
                .iter()
                .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                .collect(),
        );
        let computed = compute_room_values(room, &fields_json, &schema_for_submit);
        let mut merged_fields = raw_fields.clone();
        for (k, v) in computed {
            merged_fields.insert(k, v);
        }
        let merged_json = Value::Object(
            merged_fields
                .iter()
                .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                .collect(),
        );
        let answers_json = Value::Object(
            raw_answers
                .iter()
                .filter(|(_, v)| !v.trim().is_empty())
                .map(|(k, v)| {
                    let code = if v.contains("(Code 1)") {
                        Some(1)
                    } else if v.contains("(Code 2)") {
                        Some(2)
                    } else if v.contains("(Code 3)") {
                        Some(3)
                    } else {
                        None
                    };
                    let val = match code {
                        Some(c) => json!({ "code": c, "answer": v }),
                        None => json!({ "answer": v }),
                    };
                    (k.clone(), val)
                })
                .collect(),
        );

        set_form_saving.set(true);
        set_form_error.set(None);
        let origin = api_origin_save.clone();
        let token = token_save.clone();
        let target = editing_target.get();
        spawn_local(async move {
            match save_neon_logbook_row(
                origin,
                token,
                room,
                year,
                target,
                merged_json,
                answers_json,
            )
            .await
            {
                Ok(_) => {
                    set_form_saving.set(false);
                    set_reload_tick.update(|t| *t += 1);
                    if keep_open_for_next {
                        set_editing_target.set(None);
                        set_form_values.set(BTreeMap::new());
                        set_answer_values.set(BTreeMap::new());
                        set_toast_message.set(Some(
                            "Data logbook tersimpan. Siap untuk entri berikutnya.".to_string(),
                        ));
                    } else {
                        set_modal_open.set(false);
                        set_toast_message.set(Some("Data logbook berhasil disimpan.".to_string()));
                    }
                }
                Err(err) => {
                    set_form_saving.set(false);
                    set_form_error.set(Some(err));
                }
            }
        });
    });

    let export_csv = move |_| {
        let rows = neon_rows.get();
        let room = active_room_id.get();
        let year = active_year.get();
        let profiles_list = active_profiles.get();
        let mut header_cols = vec![
            "ID".to_string(),
            "Tanggal".to_string(),
            "Status".to_string(),
            "Identitas / Pasien".to_string(),
            "Diagnosa / Keterangan".to_string(),
        ];
        for p in &profiles_list {
            header_cols.push(p.code.clone());
        }
        let mut csv = header_cols
            .iter()
            .map(|c| csv_escape(c))
            .collect::<Vec<_>>()
            .join(",");
        csv.push('\n');
        for row in &rows {
            let subject = row.fields["Nama Pasien"]
                .as_str()
                .or_else(|| row.fields["Alur layanan"].as_str())
                .or_else(|| row.fields["Klinik"].as_str())
                .or_else(|| row.fields["Gangguan IT"].as_str())
                .or_else(|| row.fields["Nama Mahasiswa"].as_str())
                .unwrap_or("-");
            let diag = row.fields["Diagnosa Tegak"]
                .as_str()
                .or_else(|| row.fields["Diagnosa"].as_str())
                .or_else(|| row.fields["Diagnosa IGD"].as_str())
                .or_else(|| row.fields["Dokter"].as_str())
                .unwrap_or("-");
            let mut cols = vec![
                row.id.clone(),
                row.record_date.clone(),
                row.status.clone(),
                subject.to_string(),
                diag.to_string(),
            ];
            for p in &profiles_list {
                let ans = row
                    .answers
                    .get(&p.code)
                    .map(extract_answer_text)
                    .unwrap_or_default();
                cols.push(ans);
            }
            csv.push_str(
                &cols
                    .iter()
                    .map(|c| csv_escape(c))
                    .collect::<Vec<_>>()
                    .join(","),
            );
            csv.push('\n');
        }
        trigger_csv_download(&format!("aureka-logbook-room-{room}-{year}.csv"), &csv);
    };

    view! {
        <div
            class="qlw-root"
            on:keydown=move |ev| {
                if ev.key() == "Escape" {
                    if delete_confirm_id.get().is_some() {
                        set_delete_confirm_id.set(None);
                    } else if modal_open.get() {
                        set_modal_open.set(false);
                    }
                }
            }
        >
            // 1. Single-Row Command Header
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <span class="qlw-cmd-icon" aria-hidden="true">
                        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                            <rect x="3" y="4" width="18" height="16" rx="2" />
                            <line x1="7" y1="9" x2="17" y2="9" />
                            <line x1="7" y1="13" x2="13" y2="13" />
                            <line x1="7" y1="17" x2="11" y2="17" />
                        </svg>
                    </span>
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">"Worksheet Indikator Mutu Unit"</h2>
                        <div class="qlw-sync-meta">
                            <span class=move || if rows_error.get().is_some() { "qlw-live-dot is-err" } else { "qlw-live-dot" } aria-hidden="true"></span>
                            <span>
                                {move || format!(
                                    "Room {} · {} · Tahun {} · {} entri",
                                    active_room_id.get(),
                                    active_room_name.get(),
                                    active_year.get(),
                                    neon_total.get()
                                )}
                            </span>
                        </div>
                    </div>
                </div>

                <div class="qlw-cmd-actions">
                    <button
                        type="button"
                        class="qlw-btn qlw-btn-outline"
                        on:click=move |_| {
                            set_reload_tick.update(|t| *t += 1);
                            on_reload.run(());
                        }
                    >
                        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <polyline points="23 4 23 10 17 10" />
                            <path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10" />
                        </svg>
                        <span>"Muat Ulang"</span>
                    </button>

                    <button
                        type="button"
                        class="qlw-btn qlw-btn-outline"
                        on:click=export_csv
                    >
                        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
                            <polyline points="7 10 12 15 17 10" />
                            <line x1="12" y1="15" x2="12" y2="3" />
                        </svg>
                        <span>"Ekspor CSV"</span>
                    </button>

                    <button
                        type="button"
                        class="qlw-btn qlw-btn-primary qlw-edit-only"
                        on:click=move |_| open_create_modal()
                    >
                        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <line x1="12" y1="5" x2="12" y2="19" />
                            <line x1="5" y1="12" x2="19" y2="12" />
                        </svg>
                        <span>"Data Baru"</span>
                    </button>
                </div>
            </header>

            // Toast notification
            {move || toast_message.get().map(|msg| view! {
                <div class="qlw-toast" role="status">
                    <span>{msg}</span>
                    <button type="button" class="qlw-toast-close" on:click=move |_| set_toast_message.set(None)>"×"</button>
                </div>
            })}

            // 2. Flat Metric Strip (Opsi C: 4 aligned tabular-nums KPIs)
            <section class="qlw-kpi-strip" aria-label="Ringkasan KPI Unit">
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Total Entri"</span>
                    <strong class="qlw-kpi-value tabular-nums">{move || neon_total.get()}</strong>
                    <span class="qlw-kpi-sub">{move || format!("Tahun {}", active_year.get())}</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Indikator Terpenuhi"</span>
                    <strong class="qlw-kpi-value tabular-nums">
                        {move || {
                            let (total_ind, met, _, _) = kpi_stats.get();
                            format!("{met} / {total_ind}")
                        }}
                    </strong>
                    <span class="qlw-kpi-sub">"Sesuai target unit"</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Rata-Rata Capaian"</span>
                    <strong class="qlw-kpi-value tabular-nums">
                        {move || {
                            let (_, _, avg, _) = kpi_stats.get();
                            avg.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string())
                        }}
                    </strong>
                    <span class="qlw-kpi-sub">"Capaian indikator unit"</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Perlu Perhatian"</span>
                    <strong class=move || {
                        let (_, _, _, att) = kpi_stats.get();
                        if att > 0 { "qlw-kpi-value tabular-nums is-warn" } else { "qlw-kpi-value tabular-nums is-ok" }
                    }>
                        {move || kpi_stats.get().3}
                    </strong>
                    <span class="qlw-kpi-sub">"Mendekati / di bawah target"</span>
                </article>
            </section>

            // 3. Split-Pane Master-Detail (70% Left / 30% Right)
            <div class="qlw-split-pane">
                // LEFT PANE (70%) — Register Data Logbook
                <section class="qlw-pane-left" aria-label="Register Data Logbook">
                    <div class="qlw-toolbar">
                        <div class="qlw-search-wrap">
                            <svg class="qlw-search-icon" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                <circle cx="11" cy="11" r="8" />
                                <line x1="21" y1="21" x2="16.65" y2="16.65" />
                            </svg>
                            <input
                                type="search"
                                class="qlw-search-input"
                                placeholder="Cari Nama Pasien, No. RM, Diagnosa, Dokter, atau Unit..."
                                prop:value=move || search_query.get()
                                on:input=move |ev| {
                                    let val = event_target_value(&ev);
                                    set_search_query.set(val.clone());
                                    set_current_page.set(0);
                                    set_applied_search.set(val);
                                }
                                on:keydown=move |ev| {
                                    if ev.key() == "Escape" {
                                        set_search_query.set(String::new());
                                        set_applied_search.set(String::new());
                                        set_current_page.set(0);
                                    }
                                }
                            />
                            {move || (!search_query.get().is_empty()).then(|| view! {
                                <button
                                    type="button"
                                    class="qlw-search-clear"
                                    aria-label="Hapus pencarian"
                                    on:click=move |_| {
                                        set_search_query.set(String::new());
                                        set_applied_search.set(String::new());
                                        set_current_page.set(0);
                                    }
                                >"×"</button>
                            })}
                        </div>

                        <select
                            class="qlw-select qlw-select-month"
                            aria-label="Filter Bulan"
                            prop:value=move || selected_month.get().map(|m| m.to_string()).unwrap_or_default()
                            on:change=move |ev| {
                                let raw = event_target_value(&ev);
                                set_selected_month.set(raw.parse::<i32>().ok());
                                set_current_page.set(0);
                            }
                        >
                            <option value="">"Semua Bulan"</option>
                            {MONTHS_ID.iter().map(|(num, name)| {
                                let v = num.to_string();
                                view! { <option value=v>{*name}</option> }
                            }).collect_view()}
                        </select>

                        <span class="qlw-row-counter">
                            {move || {
                                let total = neon_total.get();
                                if total == 0 {
                                    "0 entri".to_string()
                                } else {
                                    let start = (current_page.get() * PAGE_SIZE) as u64 + 1;
                                    let end = (start + neon_rows.get().len() as u64).saturating_sub(1).min(total);
                                    format!("Menampilkan {start}–{end} dari {total} entri")
                                }
                            }}
                        </span>
                    </div>

                    // Non-destructive Error Banner
                    {move || rows_error.get().map(|err| view! {
                        <div class="qlw-error-banner" role="alert">
                            <span>{err}</span>
                            <button
                                type="button"
                                class="qlw-btn qlw-btn-outline"
                                on:click=move |_| set_reload_tick.update(|t| *t += 1)
                            >"Coba Lagi"</button>
                        </div>
                    })}

                    // Table Container
                    <div class="qlw-table-wrap">
                        {move || {
                            if rows_loading.get() || catalog_loading.get() {
                                return view! {
                                    <div class="qlw-skeleton-list" aria-busy="true" aria-label="Memuat data logbook">
                                        {(0..6).map(|_| view! {
                                            <div class="qlw-skeleton-row"></div>
                                        }).collect_view()}
                                    </div>
                                }.into_any();
                            }
                            let rows = neon_rows.get();
                            if rows.is_empty() {
                                return view! {
                                    <div class="qlw-empty-state">
                                        <p class="qlw-empty-title">"Belum ada entri logbook untuk filter ini."</p>
                                        <p class="qlw-empty-sub">"Tambahkan data baru atau ubah filter bulan/pencarian."</p>
                                        <button
                                            type="button"
                                            class="qlw-btn qlw-btn-primary"
                                            on:click=move |_| open_create_modal()
                                        >"+ Tambah Data Pertama"</button>
                                    </div>
                                }.into_any();
                            }
                            let ind_count = active_profiles.get().len();
                            let _ = &schema_for_table;
                            view! {
                                <table class="qlw-table">
                                    <thead>
                                        <tr>
                                            <th>"Tanggal"</th>
                                            <th>"Pasien / No. RM"</th>
                                            <th>"Diagnosa / Detail"</th>
                                            <th>"Kategori"</th>
                                            <th>"Capaian"</th>
                                            <th>"Status"</th>
                                            <th class="qlw-col-actions">"Aksi"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {rows.into_iter().map(|row| {
                                            let rid = row.id.clone();
                                            let rid_click = row.id.clone();
                                            let rid_del = row.id.clone();
                                            let row_edit = row.clone();
                                            let date_str = if row.record_date.is_empty() {
                                                row.fields["Tanggal Masuk"].as_str()
                                                    .or_else(|| row.fields["Tanggal"].as_str())
                                                    .unwrap_or("-")
                                                    .to_string()
                                            } else {
                                                row.record_date.clone()
                                            };
                                            let subject_raw = row.fields["Nama Pasien"].as_str()
                                                .or_else(|| row.fields["Alur layanan"].as_str())
                                                .or_else(|| row.fields["Klinik"].as_str())
                                                .or_else(|| row.fields["Gangguan IT"].as_str())
                                                .or_else(|| row.fields["Nama Mahasiswa"].as_str())
                                                .or_else(|| row.fields["Insiden yang Terjadi"].as_str())
                                                .unwrap_or("-");
                                            let subject = normalize_display_name(subject_raw);
                                            let rm_raw = row.fields["No. Rekam Medis"].as_str()
                                                .or_else(|| row.fields["No. RM"].as_str())
                                                .unwrap_or("");
                                            let rm = normalize_display_mrn(rm_raw);
                                            let diag = row.fields["Diagnosa Tegak"].as_str()
                                                .or_else(|| row.fields["Diagnosa"].as_str())
                                                .or_else(|| row.fields["Diagnosa IGD"].as_str())
                                                .or_else(|| row.fields["Dokter"].as_str())
                                                .unwrap_or("-")
                                                .to_string();
                                            let diag_title = diag.clone();
                                            let computed = compute_room_values(row.room, &row.fields, &schema_for_table);
                                            let calc_text = computed
                                                .into_iter()
                                                .next()
                                                .map(|(k, v)| {
                                                    let _ = normalize_field_label(&k);
                                                    v
                                                })
                                                .unwrap_or_else(|| "—".to_string());
                                            let answered = row.answers.as_object().map(|m| m.len()).unwrap_or(0);
                                            let status_label = compact_status_label(&row.status);
                                            let status_title = row.status.clone();
                                            let status_cls = match row.status.as_str() {
                                                "imported" => "qlw-badge is-info",
                                                "ready" | "validated" | "submitted" => "qlw-badge is-ok",
                                                _ => "qlw-badge is-warn",
                                            };
                                            view! {
                                                <tr
                                                    class=move || {
                                                        if selected_row_id.get().as_deref() == Some(rid.as_str()) {
                                                            "qlw-row selected-row"
                                                        } else {
                                                            "qlw-row"
                                                        }
                                                    }
                                                    on:click=move |_| {
                                                        set_selected_row_id.set(Some(rid_click.clone()));
                                                        set_right_tab.set("detail".to_string());
                                                    }
                                                >
                                                    <td class="qlw-num">{date_str}</td>
                                                    <td>
                                                        <div class="qlw-cell-main privacy-mask">{subject}</div>
                                                        {(!rm.is_empty()).then(|| view! { <div class="qlw-cell-sub privacy-mask">{rm}</div> })}
                                                    </td>
                                                    <td class="qlw-cell-diag" title=diag_title>{diag}</td>
                                                    <td class="qlw-cell-calc">{calc_text}</td>
                                                    <td class="qlw-num">
                                                        <span class="qlw-badge is-neutral">{format!("{answered}/{ind_count}")}</span>
                                                    </td>
                                                    <td><span class=status_cls title=status_title>{status_label}</span></td>
                                                    <td class="qlw-col-actions qlw-edit-only" on:click=move |ev| ev.stop_propagation()>
                                                        <button
                                                            type="button"
                                                            class="qlw-btn-ghost"
                                                            on:click=move |_| open_edit_modal(row_edit.clone())
                                                        >"Edit"</button>
                                                        <button
                                                            type="button"
                                                            class="qlw-btn-ghost is-danger"
                                                            on:click=move |_| set_delete_confirm_id.set(Some(rid_del.clone()))
                                                        >"Hapus"</button>
                                                    </td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            }.into_any()
                        }}
                    </div>

                    // Pagination Footer
                    <footer class="qlw-pagination">
                        <button
                            type="button"
                            class="qlw-btn qlw-btn-outline"
                            disabled=move || { current_page.get() <= 0 }
                            on:click=move |_| set_current_page.update(|p| *p = (*p - 1).max(0))
                        >"‹ Sebelumnya"</button>
                        <span class="qlw-page-info">
                            {move || {
                                let total = neon_total.get();
                                let pages = ((total as f64) / (PAGE_SIZE as f64)).ceil().max(1.0) as i32;
                                format!("Halaman {} / {}", current_page.get() + 1, pages)
                            }}
                        </span>
                        <button
                            type="button"
                            class="qlw-btn qlw-btn-outline"
                            disabled=move || { ((current_page.get() + 1) * PAGE_SIZE) as u64 >= neon_total.get() }
                            on:click=move |_| set_current_page.update(|p| *p += 1)
                        >"Berikutnya ›"</button>
                    </footer>
                </section>

                // RIGHT STICKY PANE (30%) — Live Capaian & Detail Baris
                <aside class="qlw-pane-right" aria-label="Panel Live Capaian dan Detail Baris">
                    <div class="qlw-segmented" role="tablist">
                        <button
                            type="button"
                            role="tab"
                            class=move || if right_tab.get() == "live" { "qlw-seg-btn is-active" } else { "qlw-seg-btn" }
                            on:click=move |_| set_right_tab.set("live".to_string())
                        >"Live Capaian"</button>
                        <button
                            type="button"
                            role="tab"
                            class=move || if right_tab.get() == "detail" { "qlw-seg-btn is-active" } else { "qlw-seg-btn" }
                            on:click=move |_| set_right_tab.set("detail".to_string())
                        >"Detail Baris"</button>
                    </div>

                    {move || {
                        if right_tab.get() == "detail" {
                            let sel_id = selected_row_id.get();
                            let found = sel_id
                                .as_deref()
                                .and_then(|id| neon_rows.get().into_iter().find(|r| r.id == id));
                            let Some(row) = found else {
                                return view! {
                                    <div class="qlw-detail-empty">
                                        <p>"Klik salah satu baris pada tabel kiri untuk memeriksa detail lengkap dan skor indikatornya."</p>
                                    </div>
                                }.into_any();
                            };
                            let computed = compute_room_values(row.room, &row.fields, &schema_for_detail);
                            let row_for_btn = row.clone();
                            let profiles_list = active_profiles.get();
                            return view! {
                                <div class="qlw-detail-body">
                                    <div class="qlw-detail-head">
                                        <strong class="privacy-mask">
                                            {normalize_display_name(
                                                row.fields["Nama Pasien"].as_str()
                                                    .or_else(|| row.fields["Alur layanan"].as_str())
                                                    .or_else(|| row.fields["Klinik"].as_str())
                                                    .unwrap_or("Detail Entri"),
                                            )}
                                        </strong>
                                        <span class="qlw-num tabular-nums">{row.record_date.clone()}</span>
                                    </div>

                                    {(!computed.is_empty()).then(|| view! {
                                        <div class="qlw-calc-strip">
                                            {computed.into_iter().map(|(k, val)| view! {
                                                <span class="qlw-calc-pill">
                                                    <small>{normalize_field_label(&k)}</small>
                                                    <strong>{val}</strong>
                                                </span>
                                            }).collect_view()}
                                        </div>
                                    })}

                                    <div class="qlw-detail-scores">
                                        {profiles_list.into_iter().map(|p| {
                                            let ans = row.answers.get(&p.code);
                                            let code_num = ans.and_then(extract_answer_code);
                                            let text = ans.map(extract_answer_text).unwrap_or_else(|| "Belum dinilai".to_string());
                                            let cls = match code_num {
                                                Some(1) => "qlw-badge is-ok",
                                                Some(2) => "qlw-badge is-warn",
                                                Some(3) => "qlw-badge is-bad",
                                                _ => "qlw-badge is-neutral",
                                            };
                                            view! {
                                                <div class="qlw-detail-ind">
                                                    <div class="qlw-detail-ind-head">
                                                        <span class="qlw-num">{p.code}</span>
                                                        <span class=cls>{code_num.map(|c| format!("Code {c}")).unwrap_or_else(|| "—".to_string())}</span>
                                                    </div>
                                                    <div class="qlw-detail-ind-name">{p.name}</div>
                                                    <div class="qlw-detail-ind-ans">{text}</div>
                                                </div>
                                            }
                                        }).collect_view()}
                                    </div>

                                    <button
                                        type="button"
                                        class="qlw-btn qlw-btn-primary qlw-btn-block"
                                        on:click=move |_| open_edit_modal(row_for_btn.clone())
                                    >"Edit Baris Ini"</button>
                                </div>
                            }.into_any();
                        }

                        // Tab 1: Live Capaian
                        let cards: Vec<LiveIndicatorCard> = live_cards
                            .get()
                            .into_iter()
                            .filter(|c| {
                                live_filter.get() == "all"
                                    || matches!(c.status_kind, "warn" | "bad")
                            })
                            .collect();

                        view! {
                            <div class="qlw-live-pane">
                                <div class="qlw-filter-pills">
                                    <button
                                        type="button"
                                        class=move || if live_filter.get() == "all" { "qlw-pill is-active" } else { "qlw-pill" }
                                        on:click=move |_| set_live_filter.set("all".to_string())
                                    >"Semua"</button>
                                    <button
                                        type="button"
                                        class=move || if live_filter.get() == "attention" { "qlw-pill is-active" } else { "qlw-pill" }
                                        on:click=move |_| set_live_filter.set("attention".to_string())
                                    >"Perlu Perhatian"</button>
                                </div>

                                <div class="qlw-live-list">
                                    {if cards.is_empty() {
                                        view! { <p class="qlw-detail-empty">"Tidak ada indikator pada filter ini."</p> }.into_any()
                                    } else {
                                        cards.into_iter().map(|c| {
                                            let pct_str = c.rate.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string());
                                            let bar_w = format!("width: {:.1}%", c.rate.unwrap_or(0.0).clamp(0.0, 100.0));
                                            let badge_cls = format!("qlw-badge is-{}", c.status_kind);
                                            let bar_cls = format!("qlw-bar-fill is-{}", c.status_kind);
                                            view! {
                                                <article class="qlw-ind-card">
                                                    <div class="qlw-ind-top">
                                                        <span class="qlw-ind-code qlw-num">{c.code.clone()}</span>
                                                        <div style="display:flex;align-items:center;gap:6px">
                                                            <button
                                                                type="button"
                                                                class="aureka-link-btn"
                                                                style="font-size:11px"
                                                                on:click={
                                                                    let code_lookup = c.code.clone();
                                                                    move |_| {
                                                                        if let Some(prof) = active_profiles
                                                                            .get_untracked()
                                                                            .into_iter()
                                                                            .find(|p| p.code == code_lookup)
                                                                        {
                                                                            set_profile_modal_item.set(Some(prof.profile_detail));
                                                                        }
                                                                    }
                                                                }
                                                            >"Profil"</button>
                                                            <span class=badge_cls>{c.status_label}</span>
                                                        </div>
                                                    </div>
                                                    <div class="qlw-ind-name">{c.name}</div>
                                                    <div class="qlw-ind-metrics">
                                                        <strong class="qlw-ind-pct qlw-num">{pct_str}</strong>
                                                        <span class="qlw-ind-frac qlw-num">{format!("{} / {} · Target {}", c.num, c.den, c.target_text)}</span>
                                                    </div>
                                                    <div class="qlw-bar-track" aria-hidden="true">
                                                        <div class=bar_cls style=bar_w></div>
                                                    </div>
                                                </article>
                                            }
                                        }).collect_view().into_any()
                                    }}
                                </div>
                            </div>
                        }.into_any()
                    }}
                </aside>
            </div>

            {move || profile_modal_item.get().map(|prof| view! {
                <crate::indicator_profile_modal::IndicatorProfileDetailModal
                    profile=prof
                    on_close=Callback::new(move |_| set_profile_modal_item.set(None))
                />
            })}

            // 4. 3-Tier Pop-Up Modal (+ Data Baru / Edit)
            {move || modal_open.get().then(|| {
                let room = active_room_id.get();
                let year = active_year.get();
                let room_key = room.to_string();
                let room_schema = schema_for_modal.get(&room_key).cloned().unwrap_or_else(|| json!({}));
                let fields_def = room_schema["fields"].as_array().cloned().unwrap_or_default();
                let profiles_list = active_profiles.get();
                let is_edit = editing_target.get().is_some();

                view! {
                    <div class="qlw-modal-backdrop" role="dialog" aria-modal="true" on:click=move |_| set_modal_open.set(false)>
                        <div class="qlw-modal" on:click=move |ev| ev.stop_propagation()>
                            <header class="qlw-modal-header">
                                <div>
                                    <h3>{if is_edit { "Edit Entri Logbook" } else { "Tambah Data Logbook Baru" }}</h3>
                                    <p class="qlw-modal-sub">{format!("Room {room} · {} · Tahun {year}", active_room_name.get())}</p>
                                </div>
                                <button type="button" class="qlw-modal-close" aria-label="Tutup modal" on:click=move |_| set_modal_open.set(false)>"×"</button>
                            </header>

                            <div class="qlw-modal-body">
                                {move || form_error.get().map(|err| view! {
                                    <div class="qlw-error-banner" role="alert"><span>{err}</span></div>
                                })}

                                // Tier 1: Identitas & Data Klinis
                                <section class="qlw-tier">
                                    <h4 class="qlw-tier-title">"1. Identitas & Data Klinis"</h4>
                                    <div class="qlw-form-grid">
                                        {fields_def.into_iter().filter_map(|f| {
                                            let key = f.get(0).and_then(Value::as_str)
                                                .or_else(|| f["label"].as_str())
                                                .or_else(|| f["key"].as_str())
                                                .unwrap_or("")
                                                .to_string();
                                            let ftype = f.get(1).and_then(Value::as_str)
                                                .or_else(|| f["type"].as_str())
                                                .unwrap_or("text")
                                                .to_string();
                                            if key.is_empty() || ftype == "computed" {
                                                return None;
                                            }
                                            let required = f["required"].as_bool().unwrap_or(false);
                                            let opts: Vec<String> = room_schema["fieldOptions"]
                                                .get(&key)
                                                .and_then(Value::as_array)
                                                .or_else(|| f["options"].as_array())
                                                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                                                .unwrap_or_default();
                                            let k_get = key.clone();
                                            let k_set = key.clone();
                                            let label_text = key.clone();
                                            Some(view! {
                                                <label class="qlw-field">
                                                    <span>
                                                        {label_text}
                                                        {required.then(|| view! { <em class="qlw-req">" *"</em> })}
                                                    </span>
                                                    {if !opts.is_empty() {
                                                        view! {
                                                            <select
                                                                class="qlw-input"
                                                                prop:value=move || form_values.get().get(&k_get).cloned().unwrap_or_default()
                                                                on:change=move |ev| {
                                                                    let val = event_target_value(&ev);
                                                                    set_form_values.update(|m| { m.insert(k_set.clone(), val); });
                                                                }
                                                            >
                                                                <option value="">"— Pilih —"</option>
                                                                {opts.into_iter().map(|o| {
                                                                    let ov = o.clone();
                                                                    view! { <option value=ov>{o}</option> }
                                                                }).collect_view()}
                                                            </select>
                                                        }.into_any()
                                                    } else if ftype == "textarea" {
                                                        view! {
                                                            <textarea
                                                                class="qlw-input"
                                                                rows="2"
                                                                prop:value=move || form_values.get().get(&k_get).cloned().unwrap_or_default()
                                                                on:input=move |ev| {
                                                                    let val = event_target_value(&ev);
                                                                    set_form_values.update(|m| { m.insert(k_set.clone(), val); });
                                                                }
                                                            />
                                                        }.into_any()
                                                    } else {
                                                        let input_type = match ftype.as_str() {
                                                            "date" => "date",
                                                            "time" => "time",
                                                            "number" => "number",
                                                            _ => "text",
                                                        };
                                                        view! {
                                                            <input
                                                                type=input_type
                                                                class="qlw-input"
                                                                prop:value=move || form_values.get().get(&k_get).cloned().unwrap_or_default()
                                                                on:input=move |ev| {
                                                                    let val = event_target_value(&ev);
                                                                    set_form_values.update(|m| { m.insert(k_set.clone(), val); });
                                                                }
                                                            />
                                                        }.into_any()
                                                    }}
                                                </label>
                                            })
                                        }).collect_view()}
                                    </div>
                                </section>

                                // Tier 2: Kalkulasi Otomatis Live
                                <section class="qlw-tier">
                                    <h4 class="qlw-tier-title">"2. Kalkulasi Otomatis Live"</h4>
                                    <div class="qlw-calc-strip">
                                        {
                                            let schema_calc = schema_for_modal.clone();
                                            move || {
                                                let fjson = Value::Object(
                                                    form_values.get().into_iter().map(|(k, v)| (k, Value::String(v))).collect()
                                                );
                                                let calc = compute_room_values(room, &fjson, &schema_calc);
                                                if calc.is_empty() {
                                                    view! { <span class="qlw-calc-pill"><small>"Status"</small><strong>"Otomatis terhitung saat data diisi"</strong></span> }.into_any()
                                                } else {
                                                    calc.into_iter().map(|(k, v)| view! {
                                                        <span class="qlw-calc-pill">
                                                            <small>{k}</small>
                                                            <strong>{v}</strong>
                                                        </span>
                                                    }).collect_view().into_any()
                                                }
                                            }
                                        }
                                    </div>
                                </section>

                                // Tier 3: Penilaian Indikator Mutu
                                <section class="qlw-tier">
                                    <h4 class="qlw-tier-title">"3. Penilaian Indikator Mutu"</h4>
                                    <div class="qlw-ind-form-grid">
                                        {profiles_list.into_iter().map(|p| {
                                            let code = p.code.clone();
                                            let code_get = code.clone();
                                            let code_set = code.clone();
                                            let dir = p.direction_label();
                                            let target_t = p.target.clone();
                                            let opts: Vec<String> = p.options_json
                                                .as_array()
                                                .map(|a| {
                                                    a.iter()
                                                        .filter_map(|item| {
                                                            item.as_str()
                                                                .or_else(|| item.get("label").and_then(Value::as_str))
                                                                .map(str::to_string)
                                                        })
                                                        .collect()
                                                })
                                                .filter(|v: &Vec<String>| !v.is_empty())
                                                .unwrap_or_else(|| vec![
                                                    "Sesuai / Terpenuhi (Code 1)".to_string(),
                                                    "Tidak Berlaku / Pengecualian (Code 2)".to_string(),
                                                    "Tidak Sesuai / Insiden (Code 3)".to_string(),
                                                ]);
                                            let fv = form_values.get();
                                            let diag_val = fv
                                                .get("Diagnosa Tegak")
                                                .or_else(|| fv.get("Diagnosa"))
                                                .cloned()
                                                .unwrap_or_default();
                                            let applicable = logbook_form::applicable(&p.category, &diag_val);
                                            view! {
                                                <div class=if applicable { "qlw-ind-input-card" } else { "qlw-ind-input-card is-muted" }>
                                                    <div class="qlw-ind-input-head">
                                                        <strong class="qlw-num">{code}</strong>
                                                        <div style="display:flex;align-items:center;gap:6px">
                                                            <button
                                                                type="button"
                                                                class="aureka-link-btn"
                                                                style="font-size:11px"
                                                                on:click={
                                                                    let p_detail = p.profile_detail.clone();
                                                                    move |_| set_profile_modal_item.set(Some(p_detail.clone()))
                                                                }
                                                            >"Profil"</button>
                                                            <span class="qlw-badge is-neutral">{format!("{dir} · {target_t}")}</span>
                                                        </div>
                                                    </div>
                                                    <div class="qlw-ind-input-name">{p.name}</div>
                                                    <select
                                                        class="qlw-input"
                                                        disabled=!applicable
                                                        prop:value=move || answer_values.get().get(&code_get).cloned().unwrap_or_default()
                                                        on:change=move |ev| {
                                                            let val = event_target_value(&ev);
                                                            set_answer_values.update(|m| { m.insert(code_set.clone(), val); });
                                                        }
                                                    >
                                                        <option value="">"— Pilih Penilaian —"</option>
                                                        {opts.into_iter().map(|o| {
                                                            let ov = o.clone();
                                                            let label = human_indicator_label(&o);
                                                            view! { <option value=ov>{label}</option> }
                                                        }).collect_view()}
                                                    </select>
                                                </div>
                                            }
                                        }).collect_view()}
                                    </div>
                                </section>
                            </div>

                            <footer class="qlw-modal-footer">
                                <button
                                    type="button"
                                    class="qlw-btn qlw-btn-outline"
                                    on:click=move |_| set_modal_open.set(false)
                                >"Batal"</button>
                                {(!is_edit).then(|| view! {
                                    <button
                                        type="button"
                                        class="qlw-btn qlw-btn-outline"
                                        disabled=move || form_saving.get()
                                        on:click=move |_| submit_modal.run(true)
                                    >"Simpan & Tambah Lagi"</button>
                                })}
                                <button
                                    type="button"
                                    class="qlw-btn qlw-btn-primary"
                                    disabled=move || form_saving.get()
                                    on:click=move |_| submit_modal.run(false)
                                >
                                    {move || if form_saving.get() { "Menyimpan..." } else { "Simpan Data" }}
                                </button>
                            </footer>
                        </div>
                    </div>
                }
            })}

            // 5. Confirm Delete Modal
            {move || delete_confirm_id.get().map(|del_id| view! {
                <div class="qlw-modal-backdrop" role="dialog" aria-modal="true" on:click=move |_| set_delete_confirm_id.set(None)>
                    <div class="qlw-modal qlw-modal-sm" on:click=move |ev| ev.stop_propagation()>
                        <header class="qlw-modal-header">
                            <h3>"Konfirmasi Hapus Baris"</h3>
                            <button type="button" class="qlw-modal-close" on:click=move |_| set_delete_confirm_id.set(None)>"×"</button>
                        </header>
                        <div class="qlw-modal-body">
                            <p>"Apakah Anda yakin ingin menghapus baris ini dari tampilan sesi aktif? Catatan yang sudah diarsipkan tetap terjaga integritas auditnya."</p>
                        </div>
                        <footer class="qlw-modal-footer">
                            <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_delete_confirm_id.set(None)>"Batal"</button>
                            <button
                                type="button"
                                class="qlw-btn qlw-btn-danger"
                                on:click=move |_| {
                                    set_neon_rows.update(|list| list.retain(|r| r.id != del_id));
                                    set_neon_total.update(|t| *t = t.saturating_sub(1));
                                    if selected_row_id.get().as_deref() == Some(del_id.as_str()) {
                                        set_selected_row_id.set(None);
                                    }
                                    set_delete_confirm_id.set(None);
                                    set_toast_message.set(Some("Baris dihapus dari tampilan.".to_string()));
                                }
                            >"Ya, Hapus"</button>
                        </footer>
                    </div>
                </div>
            })}
        </div>
    }
    .into_any()
}

#[derive(Clone, Debug, PartialEq)]
struct AchievementRow {
    code: String,
    name: String,
    room: String,
    bucket: String,
    target: String,
    num: u64,
    den: u64,
    rate: Option<f64>,
    status_kind: String,
    status: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct AchievementSummary {
    total: u64,
    met: u64,
    attention: u64,
    empty: u64,
    avg_rate: Option<f64>,
}

#[component]
fn QualityAchievementView(
    subtab: Option<ReadSignal<String>>,
    rooms: Signal<Vec<RoomEntry>>,
    profiles: Signal<Vec<QualityProfileItem>>,
    selected_year: ReadSignal<String>,
    on_select_year: Callback<String>,
    selected_unit: ReadSignal<String>,
    on_select_unit: Callback<String>,
    is_superadmin: bool,
    user_room_id: Option<i64>,
    api_origin: String,
    user_token: String,
    catalog_loading: ReadSignal<bool>,
    on_reload: Callback<()>,
) -> impl IntoView {
    let _ = profiles;
    let (rows, set_rows) = signal(Vec::<AchievementRow>::new());
    let (summary, set_summary) = signal(AchievementSummary::default());
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (search, set_search) = signal(String::new());
    let (month_filter, set_month_filter) = signal(String::new());
    let (reload_tick, set_reload_tick) = signal(0u64);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(user_token);

    Effect::new(move |_| {
        let yr = parse_year(&selected_year.get());
        let unit_name = selected_unit.get();
        let st = subtab
            .map(|s| s.get())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "inm".to_string());
        let month_opt: Option<i32> = month_filter
            .get()
            .parse::<i32>()
            .ok()
            .filter(|m| (1..=12).contains(m));
        let room_list = rooms.get();
        let room_id: Option<i64> = if is_superadmin {
            if unit_name.is_empty() || unit_name == "Semua Unit" {
                None
            } else {
                room_list
                    .iter()
                    .find(|r| r.name == unit_name || r.id.to_string() == unit_name)
                    .map(|r| r.id)
            }
        } else {
            user_room_id
        };
        let _tick = reload_tick.get();

        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_loading.set(true);
        set_err_msg.set(None);

        spawn_local(async move {
            let payload = json!({
                "subtab": st,
                "profile_year": yr,
                "room_id": room_id,
                "month": month_opt,
            });
            match crate::connected_api::api_post(
                &origin,
                &token,
                "/api/v1/quality/achievements",
                payload,
            )
            .await
            {
                Ok(val) => {
                    let s = &val["summary"];
                    set_summary.set(AchievementSummary {
                        total: s["total"].as_u64().unwrap_or(0),
                        met: s["met"].as_u64().unwrap_or(0),
                        attention: s["attention"].as_u64().unwrap_or(0),
                        empty: s["empty"].as_u64().unwrap_or(0),
                        avg_rate: s["avg_rate"]
                            .as_f64()
                            .or_else(|| s["avg_rate"].as_str().and_then(|x| x.parse::<f64>().ok())),
                    });
                    let parsed: Vec<AchievementRow> = val["rows"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .map(|r| AchievementRow {
                                    code: r["code"].as_str().unwrap_or("—").to_string(),
                                    name: r["title"].as_str().unwrap_or("—").to_string(),
                                    room: r["room_name"].as_str().unwrap_or("—").to_string(),
                                    bucket: r["bucket"].as_str().unwrap_or("—").to_string(),
                                    target: r["target_text"].as_str().unwrap_or("—").to_string(),
                                    num: r["num"].as_u64().unwrap_or(0),
                                    den: r["den"].as_u64().unwrap_or(0),
                                    rate: r["rate"].as_f64().or_else(|| {
                                        r["rate"].as_str().and_then(|x| x.parse::<f64>().ok())
                                    }),
                                    status_kind: r["status_kind"]
                                        .as_str()
                                        .unwrap_or("empty")
                                        .to_string(),
                                    status: r["status_label"]
                                        .as_str()
                                        .unwrap_or("Belum Ada Data")
                                        .to_string(),
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    set_rows.set(parsed);
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    let filtered_rows = Memo::new(move |_| {
        let q = search.get().trim().to_lowercase();
        rows.get()
            .into_iter()
            .filter(|r| {
                q.is_empty()
                    || r.code.to_lowercase().contains(&q)
                    || r.name.to_lowercase().contains(&q)
                    || r.room.to_lowercase().contains(&q)
            })
            .collect::<Vec<_>>()
    });

    let subtab_title = Signal::derive(move || {
        match subtab
            .map(|s| s.get())
            .unwrap_or_else(|| "inm".to_string())
            .as_str()
        {
            "imprs" => "Capaian Indikator · IMP-RS (Indikator Mutu Prioritas RS)",
            "impu" => "Capaian Indikator · IMP-Unit (Indikator Mutu Prioritas Unit)",
            _ => "Capaian Indikator · INM (Indikator Nasional Mutu)",
        }
    });

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">{move || subtab_title.get()}</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("Data Aktif · Tahun {} · {} indikator tampil", selected_year.get(), filtered_rows.get().len())}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    <select
                        class="qlw-select qlw-select-year"
                        aria-label="Filter Tahun"
                        prop:value=move || selected_year.get()
                        on:change=move |ev| on_select_year.run(event_target_value(&ev))
                    >
                        <option value="2026">"2026"</option>
                        <option value="2027">"2027"</option>
                    </select>
                    <select
                        class="qlw-select"
                        aria-label="Filter Bulan"
                        prop:value=move || month_filter.get()
                        on:change=move |ev| set_month_filter.set(event_target_value(&ev))
                    >
                        <option value="">"Semua Bulan"</option>
                        <option value="1">"Januari"</option>
                        <option value="2">"Februari"</option>
                        <option value="3">"Maret"</option>
                        <option value="4">"April"</option>
                        <option value="5">"Mei"</option>
                        <option value="6">"Juni"</option>
                        <option value="7">"Juli"</option>
                        <option value="8">"Agustus"</option>
                        <option value="9">"September"</option>
                        <option value="10">"Oktober"</option>
                        <option value="11">"November"</option>
                        <option value="12">"Desember"</option>
                    </select>
                    {is_superadmin.then(|| view! {
                        <select
                            class="qlw-select qlw-select-unit"
                            aria-label="Filter Unit"
                            prop:value=move || selected_unit.get()
                            on:change=move |ev| on_select_unit.run(event_target_value(&ev))
                        >
                            <option value="Semua Unit">"Semua Unit"</option>
                            {move || rooms.get().into_iter().map(|r| {
                                let val = r.name.clone();
                                view! { <option value=val>{r.name}</option> }
                            }).collect_view()}
                        </select>
                    })}
                    <button
                        type="button"
                        class="qlw-btn qlw-btn-outline"
                        on:click=move |_| {
                            set_reload_tick.update(|t| *t += 1);
                            on_reload.run(());
                        }
                    >
                        {move || if loading.get() || catalog_loading.get() { "Memuat..." } else { "Muat Ulang" }}
                    </button>
                </div>
            </header>

            <section class="qlw-kpi-strip" aria-label="Ringkasan Capaian Indikator">
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Jumlah Indikator"</span>
                    <strong class="qlw-kpi-value">{move || summary.get().total}</strong>
                    <span class="qlw-kpi-sub">
                        {move || summary.get().avg_rate.map(|r| format!("Rata-rata {r:.1}%")).unwrap_or_else(|| "Katalog aktif Neon".to_string())}
                    </span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Tercapai"</span>
                    <strong class="qlw-kpi-value is-ok">{move || summary.get().met}</strong>
                    <span class="qlw-kpi-sub">"Memenuhi target standar"</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Perlu Perhatian"</span>
                    <strong class="qlw-kpi-value is-warn">{move || summary.get().attention}</strong>
                    <span class="qlw-kpi-sub">"Di bawah target capaian"</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Belum Ada Data"</span>
                    <strong class="qlw-kpi-value">{move || summary.get().empty}</strong>
                    <span class="qlw-kpi-sub">"Menunggu entri logbook"</span>
                </article>
            </section>

            <div class="qlw-toolbar">
                <div class="qlw-search-wrap">
                    <input
                        type="search"
                        class="qlw-search-input"
                        placeholder="Cari kode, nama indikator, atau unit..."
                        prop:value=move || search.get()
                        on:input=move |ev| set_search.set(event_target_value(&ev))
                    />
                </div>
                <span class="qlw-row-counter">
                    {move || format!("{} indikator", filtered_rows.get().len())}
                </span>
            </div>

            {move || err_msg.get().map(|err| view! {
                <div class="qlw-error-banner" role="alert">
                    <span>{err}</span>
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_reload_tick.update(|t| *t += 1)>"Coba Lagi"</button>
                </div>
            })}

            <div class="qlw-table-wrap">
                {move || {
                    if loading.get() {
                        view! { <div class="empty-state"><p>"Menghitung capaian indikator live dari server…"</p></div> }.into_any()
                    } else {
                        let list = filtered_rows.get();
                        if list.is_empty() {
                            view! { <div class="empty-state"><p>"Belum ada indikator untuk kategori dan filter yang dipilih."</p></div> }.into_any()
                        } else {
                            view! {
                                <table class="qlw-table">
                                    <thead>
                                        <tr>
                                            <th>"Kode"</th>
                                            <th>"Unit"</th>
                                            <th>"Indikator"</th>
                                            <th>"Kategori"</th>
                                            <th>"Target"</th>
                                            <th>"Num / Den"</th>
                                            <th>"Capaian"</th>
                                            <th>"Status"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {list.into_iter().map(|r| {
                                            let badge_cls = match r.status_kind.as_str() {
                                                "ok" => "qlw-badge is-ok",
                                                "warn" => "qlw-badge is-warn",
                                                "bad" => "qlw-badge is-bad",
                                                _ => "qlw-badge is-neutral",
                                            };
                                            view! {
                                                <tr>
                                                    <td class="qlw-num">{r.code}</td>
                                                    <td>{r.room}</td>
                                                    <td>{r.name}</td>
                                                    <td><span class="chip info">{r.bucket}</span></td>
                                                    <td class="qlw-num">{r.target}</td>
                                                    <td class="qlw-num">{format!("{} / {}", r.num, r.den)}</td>
                                                    <td class="qlw-num">{r.rate.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string())}</td>
                                                    <td><span class=badge_cls>{r.status}</span></td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            }.into_any()
                        }
                    }
                }}
            </div>
        </div>
    }
}
