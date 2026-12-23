//! Interactive multi-year (2026 & 2027) Form Logbook & Capaian Indikator workspace
//! supporting all 38 RSUD SSMA units across all 5 measurement grains with Excel-equivalent
//! live computed formulas, dynamic dropdowns, Audit Medis filtering, Code 1 / Code 3 evaluation,
//! and direct Neon Postgres row listing (`/api/v1/quality/logbook-records`) & persistence (`/api/v1/quality/episode-drafts`).
use aureka_engine::{episode, indicator, logbook_form, logbook_layout};
use gloo_net::http::Request;
use leptos::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use wasm_bindgen_futures::spawn_local;

const PAGE_SIZE: i32 = 100;
const RETAINED_2026_ROOMS: [u32; 4] = [5, 16, 17, 38];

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
            "Negatif (Code 3)"
        } else {
            "Positif (Code 1)"
        }
    }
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
    status: String,
    revision: u32,
    fields: Value,
    answers: Value,
}

#[derive(Clone, Debug, PartialEq)]
struct EditingTarget {
    id: String,
    revision: u32,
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
        .map(ToOwned::to_owned);
    let mut months = BTreeMap::new();
    if let Some(obj) = summary.get("months").and_then(Value::as_object) {
        for (k, v) in obj {
            if let Some(c) = v.as_u64() {
                months.insert(k.clone(), c);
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

fn grain_label(grain: logbook_form::Grain) -> &'static str {
    crate::logbook::label(grain)
}

fn format_rate(rate: Option<f64>) -> String {
    match rate {
        Some(v) => format!("{v:.2}%"),
        None => "—".to_string(),
    }
}

fn format_count(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(b as char);
    }
    out
}

fn field_str<'a>(fields: &'a Value, key: &str) -> &'a str {
    fields.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn current_diagnosis(fields: &Value) -> String {
    episode::DIAGNOSIS
        .iter()
        .find_map(|key| {
            let v = field_str(fields, key).trim();
            (!v.is_empty()).then(|| v.to_owned())
        })
        .unwrap_or_default()
}

fn row_status_badge(status: &str, year: i32) -> (&'static str, String) {
    match status {
        "imported" => ("chip info", format!("Terimpor {year}")),
        "validated" | "ready" | "submitted" => ("chip success", "Tersimpan".to_string()),
        "draft" => ("chip neutral", "Draft".to_string()),
        _ => ("chip neutral", "Tercatat".to_string()),
    }
}

async fn persist_record_to_neon(
    origin: &str,
    token: &str,
    room: u32,
    year: i32,
    edit_target: Option<EditingTarget>,
    fields: Value,
    answers: Value,
) -> Result<(String, u32), String> {
    if origin.trim().is_empty() || token.trim().is_empty() {
        return Err("Sesi autentikasi Neon belum aktif.".to_string());
    }
    let url = format!("{origin}{}", episode::PATH);
    let init_resp = Request::post(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .body(json!({"room": room, "profile_year": year, "save": null}).to_string())
        .map_err(|_| "Gagal menyiapkan permintaan ke Neon.".to_string())?
        .send()
        .await
        .map_err(|_| "Tidak dapat menghubungi Worker API Neon.".to_string())?;
    if !init_resp.ok() {
        return Err(format!(
            "Endpoint simpan Neon belum aktif (HTTP {}).",
            init_resp.status()
        ));
    }
    let init_json: Value = init_resp
        .json()
        .await
        .map_err(|_| "Respons katalog draf Neon tidak valid.".to_string())?;
    let catalog = init_json["catalog"]
        .as_str()
        .filter(|s| s.len() == 64)
        .ok_or_else(|| "Fingerprint katalog Neon tidak tersedia.".to_string())?
        .to_string();
    let (rec_id, rev) = match edit_target {
        Some(t) if t.id.len() == 36 => (t.id, t.revision),
        _ => {
            let fresh_id = init_json["id"]
                .as_str()
                .filter(|s| s.len() == 36)
                .ok_or_else(|| "ID draf baru tidak tersedia dari Neon.".to_string())?
                .to_string();
            (fresh_id, 0)
        }
    };
    let save_body = json!({
        "room": room,
        "profile_year": year,
        "save": {
            "id": rec_id,
            "revision": rev,
            "catalog": catalog,
            "fields": fields,
            "answers": answers,
        }
    });
    let save_resp = Request::post(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .body(save_body.to_string())
        .map_err(|_| "Gagal menyiapkan payload simpan Neon.".to_string())?
        .send()
        .await
        .map_err(|_| "Koneksi ke Worker API Neon terputus saat menyimpan.".to_string())?;
    if !save_resp.ok() {
        return Err(format!(
            "Gagal menyimpan ke Neon (HTTP {}).",
            save_resp.status()
        ));
    }
    let saved: Value = save_resp
        .json()
        .await
        .map_err(|_| "Respons simpan Neon tidak valid.".to_string())?;
    let next_rev = saved["revision"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(rev + 1);
    Ok((rec_id, next_rev))
}

#[component]
pub fn QualityLogbookWorkspace(
    tab: String,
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
    let schema: Value = serde_json::from_str(episode::LAYOUTS).expect("validated 38-room layout");
    let (local_room_id, set_local_room_id) = signal(
        user_room_id
            .and_then(|id| u32::try_from(id).ok())
            .filter(|id| (1..=38).contains(id))
            .unwrap_or(1u32),
    );
    let (neon_rows, set_neon_rows) = signal(Vec::<LogbookRow>::new());
    let (neon_total, set_neon_total) = signal(0u64);
    let (rows_loading, set_rows_loading) = signal(false);
    let (rows_error, set_rows_error) = signal(Option::<String>::None);
    let (row_search_input, set_row_search_input) = signal(String::new());
    let (row_search_applied, set_row_search_applied) = signal(String::new());
    let (page_index, set_page_index) = signal(0i32);
    let (refresh_seq, set_refresh_seq) = signal(0u64);
    let (local_entries, set_local_entries) = signal(Vec::<LogbookRow>::new());
    let (next_local_id, set_next_local_id) = signal(1u64);
    let (search_q, set_search_q) = signal(String::new());

    // Keep local_room_id synchronized with the top workspace unit selector when a specific unit is selected
    Effect::new(move |_| {
        let cur_unit = selected_unit.get();
        let all_rooms = rooms.get();
        if !is_superadmin {
            if let Some(rid) = user_room_id.and_then(|id| u32::try_from(id).ok())
                && (1..=38).contains(&rid)
            {
                set_local_room_id.set(rid);
            }
            return;
        }
        if cur_unit != "Semua Unit"
            && let Some(found) = all_rooms.iter().find(|r| r.name == cur_unit)
            && let Ok(rid) = u32::try_from(found.id)
            && (1..=38).contains(&rid)
        {
            set_local_room_id.set(rid);
        }
    });

    let active_year = Signal::derive(move || match selected_year.get().parse::<i32>().ok() {
        Some(2026) => 2026,
        _ => 2027,
    });

    // Fetch real paginated rows from Neon Postgres via /api/v1/quality/logbook-records
    let origin_fetch = api_origin.clone();
    let token_fetch = user_token.clone();
    Effect::new(move |_| {
        let rid = local_room_id.get();
        let yr = active_year.get();
        let q = row_search_applied.get();
        let page = page_index.get();
        let _seq = refresh_seq.get();

        if origin_fetch.trim().is_empty() || token_fetch.trim().is_empty() {
            set_neon_rows.set(Vec::new());
            set_neon_total.set(0);
            set_rows_error.set(None);
            return;
        }
        let origin_c = origin_fetch.clone();
        let token_c = token_fetch.clone();
        let offset = page.saturating_mul(PAGE_SIZE);
        set_rows_loading.set(true);
        set_rows_error.set(None);

        spawn_local(async move {
            let url = format!("{origin_c}/api/v1/quality/logbook-records");
            let body = json!({
                "room_id": i64::from(rid),
                "profile_year": yr,
                "search": q,
                "limit": PAGE_SIZE,
                "offset": offset,
            });
            match Request::post(&url)
                .header("Authorization", &format!("Bearer {token_c}"))
                .header("Content-Type", "application/json")
                .body(body.to_string())
            {
                Ok(req) => match req.send().await {
                    Ok(resp) if resp.ok() => match resp.json::<Value>().await {
                        Ok(val) if val["status"].as_u64() == Some(200) => {
                            let total = val["total"].as_u64().unwrap_or(0);
                            let parsed: Vec<LogbookRow> = val["rows"]
                                .as_array()
                                .map(|arr| {
                                    arr.iter()
                                        .map(|item| LogbookRow {
                                            id: item["id"].as_str().unwrap_or_default().to_string(),
                                            room: rid,
                                            year: yr,
                                            status: item["status"]
                                                .as_str()
                                                .unwrap_or("ready")
                                                .to_string(),
                                            revision: item["revision"]
                                                .as_u64()
                                                .and_then(|n| u32::try_from(n).ok())
                                                .unwrap_or(0),
                                            fields: item
                                                .get("fields")
                                                .cloned()
                                                .unwrap_or_else(|| json!({})),
                                            answers: item
                                                .get("answers")
                                                .cloned()
                                                .unwrap_or_else(|| json!({})),
                                        })
                                        .collect()
                                })
                                .unwrap_or_default();
                            set_neon_total.set(total);
                            set_neon_rows.set(parsed);
                            set_rows_error.set(None);
                        }
                        Ok(_) => {
                            set_rows_error.set(Some(
                                "Format respons baris logbook dari Neon tidak valid.".to_string(),
                            ));
                        }
                        Err(_) => {
                            set_rows_error.set(Some(
                                "Gagal membaca JSON baris logbook dari Neon.".to_string(),
                            ));
                        }
                    },
                    Ok(resp) => {
                        set_rows_error.set(Some(format!(
                            "Gagal memuat baris logbook dari Neon (HTTP {}).",
                            resp.status()
                        )));
                    }
                    Err(_) => {
                        set_rows_error.set(Some(
                            "Tidak dapat menghubungi gateway /api/v1/quality/logbook-records."
                                .to_string(),
                        ));
                    }
                },
                Err(_) => {
                    set_rows_error.set(Some(
                        "Gagal membentuk permintaan ke /api/v1/quality/logbook-records."
                            .to_string(),
                    ));
                }
            }
            set_rows_loading.set(false);
        });
    });

    if tab == "capaian" {
        return view! {
            <QualityAchievementView
                rooms=rooms
                profiles=profiles
                active_year=active_year
                on_select_year=on_select_year
                selected_unit=selected_unit
                is_superadmin=is_superadmin
                user_room_id=user_room_id
                catalog_loading=catalog_loading
                search_q=search_q
                set_search_q=set_search_q
                entries=local_entries
                on_reload=on_reload
            />
        }
        .into_any();
    }

    // Default tab: Form Logbook (38 units x 2026/2027)
    let schema_stored = StoredValue::new(schema);
    let (form_fields, set_form_fields) = signal(json!({}));
    let (form_answers, set_form_answers) = signal(json!({}));
    let (editing_target, set_editing_target) = signal(Option::<EditingTarget>::None);
    let (form_status, set_form_status) = signal(Option::<(bool, String)>::None);
    let (form_saving, set_form_saving) = signal(false);
    let (invalid_field, set_invalid_field) = signal(String::new());

    // Reset form draft & pagination when switching unit or year
    Effect::new(move |_| {
        let _room = local_room_id.get();
        let _yr = active_year.get();
        set_form_fields.set(json!({}));
        set_form_answers.set(json!({}));
        set_editing_target.set(None);
        set_form_status.set(None);
        set_invalid_field.set(String::new());
        set_page_index.set(0);
    });

    let scoped_profiles = Signal::derive(move || {
        let rid = i64::from(local_room_id.get());
        let yr = i64::from(active_year.get());
        profiles
            .get()
            .into_iter()
            .filter(|p| p.room_id == Some(rid) && p.profile_year == Some(yr))
            .collect::<Vec<_>>()
    });

    let on_year_change = move |ev: web_sys::Event| {
        let v = event_target_value(&ev);
        if v == "2026" || v == "2027" {
            set_page_index.set(0);
            on_select_year.run(v);
        }
    };

    let on_room_change = move |ev: web_sys::Event| {
        if let Ok(rid) = event_target_value(&ev).parse::<u32>()
            && (1..=38).contains(&rid)
        {
            set_page_index.set(0);
            set_local_room_id.set(rid);
            if is_superadmin
                && let Some(rm) = rooms
                    .get_untracked()
                    .into_iter()
                    .find(|r| r.id == i64::from(rid))
            {
                on_select_unit.run(rm.name);
            }
        }
    };

    let origin_save = StoredValue::new(api_origin);
    let token_save = StoredValue::new(user_token);

    view! {
        <section id="unit-logbook" class="card workspace-form" style="display:flex;flex-direction:column;gap:18px;padding:20px">
            // Top bar: title + year selector (2027 | 2026) + 38-unit selector
            <div style="display:flex;align-items:flex-end;justify-content:space-between;gap:14px;flex-wrap:wrap">
                <div>
                    <h2 id="unit-title" style="margin:0;font-size:18px">
                        {move || format!("Form Logbook Indikator Mutu · {}", active_year.get())}
                    </h2>
                    <p class="hint" style="margin:4px 0 0">
                        {move || {
                            let yr = active_year.get();
                            let rid = local_room_id.get();
                            if yr == 2027 && RETAINED_2026_ROOMS.contains(&rid) {
                                "Skema 2027 aktif (retensi skema tervalidasi 2026 untuk unit ini)."
                            } else if yr == 2027 {
                                "Skema 2027 aktif — 38 unit, 5 measurement grain, kalkulasi otomatis setara Excel."
                            } else {
                                "Data & skema 2026 aktif — menampilkan baris nyata terimpor dari 31 unit di Neon PostgreSQL."
                            }
                        }}
                    </p>
                </div>

                <div style="display:flex;gap:10px;flex-wrap:wrap;align-items:end">
                    <label style="display:flex;flex-direction:column;gap:4px;font-size:12.5px;font-weight:600;min-width:110px">
                        <span>"Tahun Logbook"</span>
                        <select
                            id="logbook-year-select"
                            aria-label="Pilih Tahun Logbook"
                            prop:value=move || active_year.get().to_string()
                            on:change=on_year_change
                        >
                            <option value="2027" selected=move || active_year.get() == 2027>"2027"</option>
                            <option value="2026" selected=move || active_year.get() == 2026>"2026"</option>
                        </select>
                    </label>

                    <label style="display:flex;flex-direction:column;gap:4px;font-size:12.5px;font-weight:600;min-width:240px">
                        <span>"Unit / Ruangan (38 Unit)"</span>
                        <select
                            id="logbook-unit-select"
                            aria-label="Pilih Unit Logbook"
                            disabled=!is_superadmin
                            prop:value=move || local_room_id.get().to_string()
                            on:change=on_room_change
                        >
                            {move || {
                                let all_rooms = rooms.get();
                                let cur_id = local_room_id.get();
                                if all_rooms.is_empty() {
                                    (1u32..=38u32)
                                        .map(|rid| {
                                            view! {
                                                <option value=rid.to_string() selected=rid == cur_id>
                                                    {format!("Unit {rid}")}
                                                </option>
                                            }
                                        })
                                        .collect_view()
                                        .into_any()
                                } else {
                                    all_rooms
                                        .into_iter()
                                        .filter(|rm| is_superadmin || user_room_id.is_none() || user_room_id == Some(rm.id))
                                        .map(|rm| {
                                            let val = rm.id.to_string();
                                            let sel = rm.id == i64::from(cur_id);
                                            view! {
                                                <option value=val selected=sel>
                                                    {format!("{:02} · {}", rm.id, rm.name)}
                                                </option>
                                            }
                                        })
                                        .collect_view()
                                        .into_any()
                                }
                            }}
                        </select>
                    </label>

                    <button
                        type="button"
                        class="aureka-btn aureka-btn-secondary"
                        on:click=move |_| {
                            set_refresh_seq.update(|n| *n += 1);
                            on_reload.run(());
                        }
                    >
                        "Muat Ulang Neon"
                    </button>
                </div>
            </div>

            // Unit summary banner (grain, column/field/indicator count, Neon row count badge)
            {move || {
                let rid = local_room_id.get();
                let yr = active_year.get();
                let unit_profiles = scoped_profiles.get();
                let grain = episode::room_grain(rid).unwrap_or(logbook_form::Grain::PatientEpisode);
                let (h_count, f_count, comp_count) = schema_stored.with_value(|sc| {
                    let lay = &sc[rid.to_string()];
                    let hc = lay["headers"].as_array().map_or(0, Vec::len);
                    let fields = lay["fields"].as_array();
                    let fc = fields.map_or(0, Vec::len);
                    let cc = fields.map_or(0, |a| a.iter().filter(|f| f[1] == "computed").count());
                    (hc, fc, cc)
                });
                let total_db = neon_total.get();
                let imported_records: u64 = unit_profiles
                    .iter()
                    .filter_map(|p| p.imported_summary.as_ref().map(|s| s.records))
                    .max()
                    .unwrap_or(0);
                let badge_count = total_db.max(imported_records);
                view! {
                    <div class="register-summary">
                        <div style="display:flex;align-items:center;gap:10px;flex-wrap:wrap">
                            <h3>{grain_label(grain)}</h3>
                            <span class="chip info">{format!("Room {rid}")}</span>
                            {(yr == 2027 && RETAINED_2026_ROOMS.contains(&rid)).then(|| view! {
                                <span class="chip neutral">"Retensi Skema 2026"</span>
                            })}
                            {(badge_count > 0).then(|| view! {
                                <span class="chip success">
                                    {format!("{} entri {yr} di Neon", format_count(badge_count))}
                                </span>
                            })}
                        </div>
                        <span class="tabular-nums">
                            {format!("{h_count} kolom · {f_count} isian ({comp_count} otomatis) · {} indikator", unit_profiles.len())}
                        </span>
                    </div>
                }
            }}

            // Interactive Form Input for ALL 38 units
            {move || {
                let rid = local_room_id.get();
                let yr = active_year.get();
                let unit_profiles = scoped_profiles.get();
                let layout = schema_stored.with_value(|sc| sc[rid.to_string()].clone());
                let field_defs = layout["fields"].as_array().cloned().unwrap_or_default();
                let req_fields = episode::required_fields(rid);
                let today_ref = format!("{yr}-01-01");

                let field_controls = field_defs.iter().map(|v| {
                    let name = v[0].as_str().unwrap_or_default().to_owned();
                    let kind = v[1].as_str().unwrap_or("text").to_owned();
                    let is_req = req_fields.contains(&name.as_str());

                    if kind == "computed" {
                        let cname = name.clone();
                        let tref = today_ref.clone();
                        return view! {
                            <label>
                                <span>{format!("{name} (Otomatis)")}</span>
                                <input
                                    type="text"
                                    readonly
                                    style="background:var(--soft);font-weight:600"
                                    prop:value=move || {
                                        form_fields.with(|f| {
                                            logbook_layout::computed_display(rid, &cname, f, &tref)
                                                .unwrap_or_else(|| "—".to_string())
                                        })
                                    }
                                />
                            </label>
                        }.into_any();
                    }

                    let key_read = name.clone();
                    let key_write = name.clone();
                    let key_err = name.clone();
                    let check_dx = episode::DIAGNOSIS.contains(&name.as_str());
                    let profiles_for_dx = unit_profiles.clone();

                    let on_val = move |val: String| {
                        set_form_fields.update(|f| {
                            if let Some(obj) = f.as_object_mut() {
                                obj.insert(key_write.clone(), json!(val));
                            }
                        });
                        set_invalid_field.set(String::new());
                        set_form_status.set(None);
                        if check_dx {
                            let dx = form_fields.with_untracked(current_diagnosis);
                            set_form_answers.update(|ans| {
                                if let Some(obj) = ans.as_object_mut() {
                                    for p in &profiles_for_dx {
                                        if !logbook_form::applicable(&p.category, &dx) {
                                            obj.remove(&p.code);
                                        }
                                    }
                                }
                            });
                        }
                    };

                    let has_err = move || invalid_field.with(|k| *k == key_err).then_some("true");
                    let cur_val = move || form_fields.with(|f| field_str(f, &key_read).to_owned());

                    let control = if kind == "select" {
                        let opts = episode::field_options(rid, &name);
                        if opts.is_empty() {
                            view! {
                                <input
                                    type="text"
                                    aria-invalid=has_err
                                    required=is_req
                                    autocomplete="off"
                                    placeholder=format!("Isi {name}")
                                    prop:value=cur_val
                                    on:input=move |ev| on_val(event_target_value(&ev))
                                />
                            }.into_any()
                        } else {
                            let placeholder = format!("Pilih {name}");
                            view! {
                                <select
                                    aria-invalid=has_err
                                    required=is_req
                                    prop:value=cur_val
                                    on:change=move |ev| on_val(event_target_value(&ev))
                                >
                                    <option value="">{placeholder}</option>
                                    {opts.into_iter().map(|opt| {
                                        let opt_val = opt.clone();
                                        view! { <option value=opt_val>{opt}</option> }
                                    }).collect_view()}
                                </select>
                            }.into_any()
                        }
                    } else if kind == "textarea" {
                        view! {
                            <textarea
                                aria-invalid=has_err
                                required=is_req
                                autocomplete="off"
                                style="min-height:76px;height:76px"
                                prop:value=cur_val
                                on:input=move |ev| on_val(event_target_value(&ev))
                            ></textarea>
                        }.into_any()
                    } else {
                        view! {
                            <input
                                type=kind
                                aria-invalid=has_err
                                required=is_req
                                autocomplete="off"
                                prop:value=cur_val
                                on:input=move |ev| on_val(event_target_value(&ev))
                            />
                        }.into_any()
                    };

                    view! {
                        <label>
                            <span>{name}{is_req.then_some(" *")}</span>
                            {control}
                        </label>
                    }.into_any()
                }).collect_view();

                // Dynamic indicator answer controls
                let indicator_controls = unit_profiles.iter().map(|prof| {
                    let eng = prof.as_engine_profile();
                    let code = prof.code.clone();
                    let label_title = format!("{} · {}", prof.code, prof.name);
                    let category = prof.category.clone();
                    let dir_tag = prof.direction_label();
                    let target_tag = prof.target.clone();
                    let is_free_event = prof.schema_json["input_mode"] == "free_text_event";

                    if is_free_event {
                        let c_read = code.clone();
                        let c_sel = code.clone();
                        let c_txt = code.clone();
                        let c_txt_read = code.clone();
                        let cat_vis = category.clone();
                        return view! {
                            <div
                                class="portal-card"
                                style="display:flex;flex-direction:column;gap:8px"
                                hidden=move || !form_fields.with(|f| logbook_form::applicable(&cat_vis, &current_diagnosis(f)))
                            >
                                <strong style="font-size:13px">{label_title}</strong>
                                <div style="display:flex;gap:6px;flex-wrap:wrap">
                                    <span class="chip neutral">{dir_tag}</span>
                                    <span class="chip info">{format!("Target: {target_tag}")}</span>
                                </div>
                                <select
                                    prop:value=move || {
                                        form_answers.with(|a| match a[&c_read]["code"].as_i64() {
                                            Some(1) => "none".to_string(),
                                            Some(3) => "event".to_string(),
                                            _ => String::new(),
                                        })
                                    }
                                    on:change=move |ev| {
                                        let v = event_target_value(&ev);
                                        set_form_answers.update(|a| {
                                            if let Some(obj) = a.as_object_mut() {
                                                match v.as_str() {
                                                    "none" => {
                                                        obj.insert(c_sel.clone(), json!({"answer":"Tidak terjadi kekosongan obat","code":1,"free_text":""}));
                                                    }
                                                    "event" => {
                                                        obj.insert(c_sel.clone(), json!({"answer":"Terjadi kekosongan obat","code":3,"free_text":""}));
                                                    }
                                                    _ => {
                                                        obj.remove(&c_sel);
                                                    }
                                                }
                                            }
                                        });
                                        set_form_status.set(None);
                                    }
                                >
                                    <option value="">"Belum diamati"</option>
                                    <option value="none">"Tidak terjadi kekosongan (Code 1)"</option>
                                    <option value="event">"Terjadi kekosongan (Code 3)"</option>
                                </select>
                                <input
                                    type="text"
                                    placeholder="Nama obat jika terjadi kekosongan"
                                    prop:value=move || form_answers.with(|a| a[&c_txt_read]["free_text"].as_str().unwrap_or_default().to_owned())
                                    on:input=move |ev| {
                                        let v = event_target_value(&ev);
                                        set_form_answers.update(|a| {
                                            if a[&c_txt].is_object() {
                                                a[&c_txt]["free_text"] = json!(v);
                                            }
                                        });
                                    }
                                />
                            </div>
                        }.into_any();
                    }

                    let choices = logbook_form::choices(&eng, &[]);
                    let choices_data: Vec<(String, String, Option<i64>)> = choices
                        .iter()
                        .map(|c| (c.label.clone(), c.answer.clone(), c.code))
                        .collect();
                    let choices_for_change = choices_data.clone();
                    let code_read = code.clone();
                    let code_write = code.clone();
                    let cat_vis = category.clone();
                    let choices_read = choices_data.clone();

                    view! {
                        <label
                            hidden=move || !form_fields.with(|f| logbook_form::applicable(&cat_vis, &current_diagnosis(f)))
                            style="display:flex;flex-direction:column;gap:6px"
                        >
                            <span style="font-size:13px;font-weight:600">{label_title}</span>
                            <span class="hint" style="font-size:11.5px">{format!("{dir_tag} · Target {target_tag}")}</span>
                            <select
                                prop:value=move || {
                                    form_answers.with(|a| {
                                        let ans = a[&code_read]["answer"].as_str().unwrap_or_default();
                                        let c = a[&code_read]["code"].as_i64();
                                        choices_read
                                            .iter()
                                            .position(|(_, ca, cc)| ca == ans && (*cc == c || c.is_none()))
                                            .map(|i| i.to_string())
                                            .unwrap_or_default()
                                    })
                                }
                                on:change=move |ev| {
                                    let idx = event_target_value(&ev).parse::<usize>().ok();
                                    set_form_answers.update(|a| {
                                        if let Some(obj) = a.as_object_mut() {
                                            if let Some((_, ans_text, code_val)) = idx.and_then(|i| choices_for_change.get(i)) {
                                                obj.insert(
                                                    code_write.clone(),
                                                    json!({"answer": ans_text, "code": code_val}),
                                                );
                                            } else {
                                                obj.remove(&code_write);
                                            }
                                        }
                                    });
                                    set_form_status.set(None);
                                }
                            >
                                <option value="">"Belum dinilai"</option>
                                {choices_data.into_iter().enumerate().map(|(i, (lbl, _, _))| {
                                    view! { <option value=i.to_string()>{lbl}</option> }
                                }).collect_view()}
                            </select>
                        </label>
                    }.into_any()
                }).collect_view();

                let computed_names: Vec<String> = field_defs
                    .iter()
                    .filter(|v| v[1] == "computed")
                    .map(|v| v[0].as_str().unwrap_or_default().to_owned())
                    .collect();
                let profiles_for_submit = unit_profiles.clone();
                let on_submit = move |ev: web_sys::SubmitEvent| {
                    ev.prevent_default();
                    if form_saving.get_untracked() {
                        return;
                    }
                    let mut values = form_fields.get_untracked();
                    let tref = format!("{yr}-01-01");
                    if let Some(obj) = values.as_object_mut() {
                        let snap = Value::Object(obj.clone());
                        for cname in &computed_names {
                            if let Some(calc) = logbook_layout::computed_display(rid, cname, &snap, &tref) {
                                obj.insert(cname.clone(), json!(calc));
                            }
                        }
                    }
                    let mut ans = form_answers.get_untracked();
                    let dx = current_diagnosis(&values);
                    if let Some(obj) = ans.as_object_mut() {
                        for p in &profiles_for_submit {
                            if !logbook_form::applicable(&p.category, &dx) {
                                obj.remove(&p.code);
                            }
                        }
                    }
                    let draft_req = json!({
                        "room": rid,
                        "profile_year": yr,
                        "save": {
                            "id": "00000000-0000-4000-8000-000000000001",
                            "revision": 0,
                            "catalog": "a".repeat(64),
                            "fields": values,
                            "answers": ans,
                        }
                    });
                    match serde_json::from_value::<episode::Request>(draft_req) {
                        Ok(req) => {
                            if let Err(err) = req.validate() {
                                use episode::Invalid;
                                let adm = episode::admission(rid).unwrap_or("Tanggal");
                                let (fld, msg) = match err {
                                    Invalid::Required(k) => (k, format!("Kolom wajib '{k}' belum diisi.")),
                                    Invalid::Field(k) => (k, format!("Periksa format atau pilihan kolom '{k}'.")),
                                    Invalid::AdmissionYear => (adm, format!("Kolom '{adm}' harus berada pada tahun {yr}.")),
                                    Invalid::Chronology("Tanggal Lahir") => ("Tanggal Lahir", format!("Tanggal Lahir tidak boleh setelah {adm}.")),
                                    Invalid::Chronology(k) => (k, format!("'{k}' tidak boleh lebih awal dari {adm}.")),
                                    Invalid::Answer => ("", "Periksa pilihan indikator atau keterangan obat kosong.".to_string()),
                                    _ => ("", "Periksa kembali kelengkapan isian formulir.".to_string()),
                                };
                                set_invalid_field.set(fld.to_owned());
                                set_form_status.set(Some((false, msg)));
                                return;
                            }
                        }
                        Err(_) => {
                            set_form_status.set(Some((false, "Format formulir tidak valid. Periksa kembali isian.".to_string())));
                            return;
                        }
                    }

                    let target = editing_target.get_untracked();
                    let origin = origin_save.get_value();
                    let token = token_save.get_value();
                    set_form_saving.set(true);
                    set_form_status.set(Some((true, "Menyimpan catatan ke Neon PostgreSQL…".to_string())));
                    spawn_local(async move {
                        match persist_record_to_neon(&origin, &token, rid, yr, target.clone(), values.clone(), ans.clone()).await {
                            Ok((_saved_id, rev)) => {
                                set_editing_target.set(None);
                                set_form_fields.set(json!({}));
                                set_form_answers.set(json!({}));
                                set_invalid_field.set(String::new());
                                set_form_status.set(Some((
                                    true,
                                    format!("Catatan tersimpan permanen ke Neon PostgreSQL (revisi {rev}). Memuat ulang daftar…"),
                                )));
                                set_page_index.set(0);
                                set_refresh_seq.update(|n| *n += 1);
                            }
                            Err(err_msg) => {
                                // Keep input in local session register so user never loses work
                                if let Some(t) = target {
                                    set_local_entries.update(|list| {
                                        if let Some(item) = list.iter_mut().find(|e| e.id == t.id) {
                                            item.fields = values.clone();
                                            item.answers = ans.clone();
                                        }
                                    });
                                } else {
                                    let lid = next_local_id.get_untracked();
                                    set_next_local_id.set(lid + 1);
                                    set_local_entries.update(|list| {
                                        list.insert(0, LogbookRow {
                                            id: format!("local-{lid}"),
                                            room: rid,
                                            year: yr,
                                            status: "draft".to_string(),
                                            revision: 0,
                                            fields: values.clone(),
                                            answers: ans.clone(),
                                        });
                                    });
                                }
                                set_editing_target.set(None);
                                set_form_fields.set(json!({}));
                                set_form_answers.set(json!({}));
                                set_invalid_field.set(String::new());
                                set_form_status.set(Some((
                                    false,
                                    format!("{err_msg} Catatan disimpan sementara di sesi browser."),
                                )));
                            }
                        }
                        set_form_saving.set(false);
                    });
                };

                view! {
                    <form on:submit=on_submit style="display:flex;flex-direction:column;gap:16px">
                        <fieldset disabled=move || form_saving.get() style="border:1px solid var(--border);border-radius:10px;padding:16px">
                            <legend style="font-weight:700;padding:0 8px">
                                {move || match editing_target.get() {
                                    Some(t) => format!("Edit Catatan (rev {}) · Room {rid} ({yr})", t.revision),
                                    None => format!("Input Data Logbook · Room {rid} ({yr})"),
                                }}
                            </legend>
                            <p class="hint" style="margin:0 0 12px">
                                "Kolom bertanda * wajib diisi. Kolom bertanda (Otomatis) dihitung langsung mengikuti rumus Excel 2027."
                            </p>
                            <div class="episode-grid">{field_controls}</div>

                            <h3 style="margin:18px 0 10px;font-size:15px">
                                {format!("Penilaian Indikator Mutu ({} indikator aktif {yr})", unit_profiles.len())}
                            </h3>
                            {if unit_profiles.is_empty() {
                                view! {
                                    <p class="hint">
                                        {if catalog_loading.get() {
                                            "Memuat profil indikator dari Neon PostgreSQL…"
                                        } else {
                                            "Belum ada profil indikator untuk unit & tahun ini. Klik 'Muat Ulang Neon'."
                                        }}
                                    </p>
                                }.into_any()
                            } else {
                                view! { <div class="episode-grid">{indicator_controls}</div> }.into_any()
                            }}

                            {move || form_status.get().map(|(ok, msg)| {
                                let cls = if ok { "chip success" } else { "chip danger" };
                                view! {
                                    <div style="margin-top:12px">
                                        <span class=cls role="status">{msg}</span>
                                    </div>
                                }
                            })}

                            <div class="episode-actions" style="display:flex;gap:10px;margin-top:16px;flex-wrap:wrap">
                                <button type="submit" class="aureka-btn aureka-btn-primary" disabled=move || form_saving.get()>
                                    {move || if form_saving.get() {
                                        "Menyimpan ke Neon…"
                                    } else if editing_target.get().is_some() {
                                        "Perbarui Catatan"
                                    } else {
                                        "Simpan ke Register Logbook"
                                    }}
                                </button>
                                <button
                                    type="button"
                                    class="aureka-btn aureka-btn-secondary"
                                    on:click=move |_| {
                                        set_form_fields.set(json!({}));
                                        set_form_answers.set(json!({}));
                                        set_editing_target.set(None);
                                        set_form_status.set(None);
                                        set_invalid_field.set(String::new());
                                    }
                                >
                                    "Reset Form"
                                </button>
                            </div>
                        </fieldset>
                    </form>
                }
            }}

            // Register table backed by real Neon Postgres rows + search + pagination
            {move || {
                let rid = local_room_id.get();
                let yr = active_year.get();
                let headers: Vec<String> = schema_stored.with_value(|sc| {
                    sc[rid.to_string()]["headers"]
                        .as_array()
                        .map(|a| a.iter().filter_map(Value::as_str).map(ToOwned::to_owned).collect())
                        .unwrap_or_default()
                });
                let db_rows = neon_rows.get();
                let total = neon_total.get();
                let page = page_index.get();
                let is_loading = rows_loading.get();
                let err_opt = rows_error.get();

                let mut combined: Vec<LogbookRow> = local_entries
                    .get()
                    .into_iter()
                    .filter(|e| e.room == rid && e.year == yr)
                    .collect();
                combined.extend(db_rows);

                let start_idx = if total == 0 {
                    0u64
                } else {
                    (page as u64) * (PAGE_SIZE as u64) + 1
                };
                let end_idx = ((page as u64) * (PAGE_SIZE as u64) + (combined.len() as u64)).min(total.max(combined.len() as u64));
                let has_prev = page > 0;
                let has_next = ((page as u64 + 1) * (PAGE_SIZE as u64)) < total;
                let tref = format!("{yr}-01-01");
                let colspan = headers.len().max(1).to_string();

                let on_search_submit = move |ev: web_sys::SubmitEvent| {
                    ev.prevent_default();
                    set_page_index.set(0);
                    set_row_search_applied.set(row_search_input.get_untracked().trim().to_string());
                };

                view! {
                    <div style="display:flex;flex-direction:column;gap:10px">
                        <div style="display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap">
                            <div>
                                <h3 style="margin:0;font-size:15px">
                                    {format!("Register Data Logbook · Room {rid} ({yr})")}
                                </h3>
                                <p class="hint tabular-nums" style="margin:2px 0 0;font-size:12.5px">
                                    {if is_loading {
                                        "Memuat baris logbook dari Neon PostgreSQL…".to_string()
                                    } else if total > 0 {
                                        format!(
                                            "Menampilkan {}–{} dari {} entri · {}",
                                            format_count(start_idx),
                                            format_count(end_idx),
                                            format_count(total),
                                            yr
                                        )
                                    } else if !combined.is_empty() {
                                        format!("Menampilkan {} entri sesi · {}", combined.len(), yr)
                                    } else {
                                        format!("Belum ada entri di Neon untuk Room {rid} tahun {yr}.")
                                    }}
                                </p>
                            </div>

                            <form on:submit=on_search_submit style="display:flex;gap:8px;flex-wrap:wrap;align-items:center">
                                <input
                                    type="search"
                                    class="aureka-ws-search"
                                    placeholder="Cari Nama Pasien / No. RM / Diagnosa…"
                                    aria-label="Cari baris logbook"
                                    prop:value=move || row_search_input.get()
                                    on:input=move |ev| set_row_search_input.set(event_target_value(&ev))
                                />
                                <button type="submit" class="aureka-btn aureka-btn-secondary">
                                    "Cari"
                                </button>
                                {move || (!row_search_applied.get().is_empty()).then(|| view! {
                                    <button
                                        type="button"
                                        class="aureka-btn aureka-btn-secondary"
                                        on:click=move |_| {
                                            set_row_search_input.set(String::new());
                                            set_row_search_applied.set(String::new());
                                            set_page_index.set(0);
                                        }
                                    >
                                        "Reset"
                                    </button>
                                })}
                            </form>
                        </div>

                        {err_opt.map(|e| view! {
                            <div><span class="chip danger" role="alert">{e}</span></div>
                        })}

                        <div class="table-scroll staff-table record-table">
                            <table class="portal-table">
                                <thead>
                                    <tr>
                                        {headers.iter().map(|h| view! { <th scope="col">{h.clone()}</th> }).collect_view()}
                                    </tr>
                                </thead>
                                <tbody>
                                    {if is_loading && combined.is_empty() {
                                        view! {
                                            <tr>
                                                <td colspan=colspan style="text-align:center;color:var(--muted)">
                                                    "Memuat data baris dari Neon PostgreSQL…"
                                                </td>
                                            </tr>
                                        }.into_any()
                                    } else if combined.is_empty() {
                                        view! {
                                            <tr>
                                                <td colspan=colspan style="text-align:center;color:var(--muted)">
                                                    {if yr == 2026 {
                                                        "Tidak ada baris yang cocok pada filter pencarian ini."
                                                    } else {
                                                        "Belum ada entri tahun 2027. Lengkapi formulir di atas lalu klik Simpan ke Register Logbook."
                                                    }}
                                                </td>
                                            </tr>
                                        }.into_any()
                                    } else {
                                        let row_offset = (page as usize) * (PAGE_SIZE as usize);
                                        combined.into_iter().enumerate().map(|(idx, ent)| {
                                            let ent_edit = ent.clone();
                                            let row_headers = headers.clone();
                                            let tref_row = tref.clone();
                                            let (badge_cls, badge_lbl) = row_status_badge(&ent.status, yr);
                                            view! {
                                                <tr>
                                                    {row_headers.into_iter().map(|h| {
                                                        if h == "Tindakan" {
                                                            let e_clone = ent_edit.clone();
                                                            return view! {
                                                                <td style="white-space:nowrap">
                                                                    <button
                                                                        type="button"
                                                                        class="aureka-link-btn"
                                                                        on:click=move |_| {
                                                                            set_form_fields.set(e_clone.fields.clone());
                                                                            set_form_answers.set(e_clone.answers.clone());
                                                                            set_editing_target.set(Some(EditingTarget {
                                                                                id: e_clone.id.clone(),
                                                                                revision: e_clone.revision,
                                                                            }));
                                                                            set_form_status.set(None);
                                                                        }
                                                                    >
                                                                        "Edit"
                                                                    </button>
                                                                </td>
                                                            }.into_any();
                                                        }
                                                        if h == "Status" {
                                                            return view! {
                                                                <td><span class=badge_cls>{badge_lbl.clone()}</span></td>
                                                            }.into_any();
                                                        }
                                                        let val = match h.as_str() {
                                                            "No." => (row_offset + idx + 1).to_string(),
                                                            "Indikator terisi" | "Pengukuran terisi" => {
                                                                ent.answers.as_object().map_or(0, serde_json::Map::len).to_string()
                                                            }
                                                            other => {
                                                                let s = field_str(&ent.fields, other).to_owned();
                                                                if s.is_empty() {
                                                                    logbook_layout::computed_display(rid, other, &ent.fields, &tref_row)
                                                                        .unwrap_or_else(|| "—".to_string())
                                                                } else {
                                                                    s
                                                                }
                                                            }
                                                        };
                                                        view! { <td>{if val.is_empty() { "—".to_string() } else { val }}</td> }.into_any()
                                                    }).collect_view()}
                                                </tr>
                                            }
                                        }).collect_view().into_any()
                                    }}
                                </tbody>
                            </table>
                        </div>

                        {(total > PAGE_SIZE as u64).then(|| view! {
                            <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap">
                                <span class="hint tabular-nums" style="font-size:12.5px">
                                    {format!("Halaman {} dari {}", page + 1, total.div_ceil(PAGE_SIZE as u64))}
                                </span>
                                <div style="display:flex;gap:8px">
                                    <button
                                        type="button"
                                        class="aureka-btn aureka-btn-secondary"
                                        disabled=!has_prev || is_loading
                                        on:click=move |_| set_page_index.update(|p| *p = (*p - 1).max(0))
                                    >
                                        "Sebelumnya"
                                    </button>
                                    <button
                                        type="button"
                                        class="aureka-btn aureka-btn-secondary"
                                        disabled=!has_next || is_loading
                                        on:click=move |_| set_page_index.update(|p| *p += 1)
                                    >
                                        "Berikutnya"
                                    </button>
                                </div>
                            </div>
                        })}
                    </div>
                }
            }}

            // Live Indicator Evaluation & Neon 2026 Imported Summary table
            {move || {
                let rid = local_room_id.get();
                let yr = active_year.get();
                let unit_profiles = scoped_profiles.get();
                let unit_entries: Vec<LogbookRow> = local_entries
                    .get()
                    .into_iter()
                    .filter(|e| e.room == rid && e.year == yr)
                    .collect();
                view! {
                    <div style="display:flex;flex-direction:column;gap:8px">
                        <h3 style="margin:0;font-size:15px">
                            {format!("Evaluasi Capaian Indikator Unit · {yr} (Code 1 Positif / Code 3 Negatif)")}
                        </h3>
                        <div class="table-scroll staff-table unit-indicators">
                            <table class="portal-table">
                                <thead>
                                    <tr>
                                        <th scope="col">"Kode"</th>
                                        <th scope="col">"Indikator Mutu"</th>
                                        <th scope="col">"Arah"</th>
                                        <th scope="col">"Target"</th>
                                        <th scope="col">"Num / Den"</th>
                                        <th scope="col">"Capaian"</th>
                                        <th scope="col">"Status"</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {unit_profiles.into_iter().map(|prof| {
                                        let eng = prof.as_engine_profile();
                                        let session_answers: Vec<String> = unit_entries
                                            .iter()
                                            .filter_map(|e| e.answers.get(&prof.code)?.get("answer")?.as_str().map(ToOwned::to_owned))
                                            .collect();
                                        let session_refs: Vec<&str> = session_answers.iter().map(String::as_str).collect();
                                        let eval = logbook_form::evaluate_coded_answers(&eng, &session_refs);
                                        let (num, den, rate, status_opt) = if eval.denominator > 0 {
                                            let base_n = prof.imported_summary.as_ref().map_or(0, |s| s.numerator);
                                            let base_d = prof.imported_summary.as_ref().map_or(0, |s| s.denominator);
                                            let tot_n = base_n + eval.numerator;
                                            let tot_d = base_d + eval.denominator;
                                            let r = (tot_d > 0).then(|| ((tot_n as f64 / tot_d as f64) * 10000.0).round() / 100.0);
                                            let st = indicator::target_status(&eng, r).map(ToOwned::to_owned);
                                            (tot_n, tot_d, r, st)
                                        } else if let Some(ref imp) = prof.imported_summary {
                                            (imp.numerator, imp.denominator, imp.rate, imp.status.clone())
                                        } else {
                                            (0, 0, None, None)
                                        };
                                        let chip_cls = match status_opt.as_deref() {
                                            Some("Terpenuhi") => "chip success",
                                            Some("Tidak") => "chip danger",
                                            _ => "chip neutral",
                                        };
                                        let status_text = match status_opt.as_deref() {
                                            Some("Terpenuhi") => "Terpenuhi",
                                            Some("Tidak") => "Tidak",
                                            _ => "Belum ada data",
                                        };
                                        view! {
                                            <tr>
                                                <td class="mono">{prof.code.clone()}</td>
                                                <td>
                                                    <strong>{prof.name.clone()}</strong>
                                                    <div class="hint" style="font-size:11.5px">{prof.category.clone()}</div>
                                                </td>
                                                <td><span class="chip neutral">{prof.direction_label()}</span></td>
                                                <td class="tabular-nums">{prof.target.clone()}</td>
                                                <td class="tabular-nums">{format!("{num} / {den}")}</td>
                                                <td class="tabular-nums"><strong>{format_rate(rate)}</strong></td>
                                                <td><span class=chip_cls>{status_text}</span></td>
                                            </tr>
                                        }
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    </div>
                }
            }}
        </section>
    }
    .into_any()
}

#[component]
fn QualityAchievementView(
    rooms: Signal<Vec<RoomEntry>>,
    profiles: Signal<Vec<QualityProfileItem>>,
    active_year: Signal<i32>,
    on_select_year: Callback<String>,
    selected_unit: ReadSignal<String>,
    is_superadmin: bool,
    user_room_id: Option<i64>,
    catalog_loading: ReadSignal<bool>,
    search_q: ReadSignal<String>,
    set_search_q: WriteSignal<String>,
    entries: ReadSignal<Vec<LogbookRow>>,
    on_reload: Callback<()>,
) -> impl IntoView {
    view! {
        <section class="card" style="display:flex;flex-direction:column;gap:16px;padding:20px">
            <div style="display:flex;align-items:flex-end;justify-content:space-between;gap:12px;flex-wrap:wrap">
                <div>
                    <h2 style="margin:0;font-size:18px">
                        {move || format!("Capaian Indikator Mutu · {}", active_year.get())}
                    </h2>
                    <p class="hint" style="margin:4px 0 0">
                        {move || if active_year.get() == 2026 {
                            "Rekapitulasi capaian 2026 dari 31 unit Data Masuk Sementara di Neon PostgreSQL (evaluasi Code 1 / Code 3)."
                        } else {
                            "Daftar target dan capaian aktif tahun 2027 (terpisah penuh dari data 2026)."
                        }}
                    </p>
                </div>
                <div style="display:flex;gap:10px;flex-wrap:wrap;align-items:center">
                    <select
                        aria-label="Filter Tahun Capaian"
                        prop:value=move || active_year.get().to_string()
                        on:change=move |ev| {
                            let v = event_target_value(&ev);
                            if v == "2026" || v == "2027" {
                                on_select_year.run(v);
                            }
                        }
                    >
                        <option value="2027" selected=move || active_year.get() == 2027>"2027"</option>
                        <option value="2026" selected=move || active_year.get() == 2026>"2026"</option>
                    </select>
                    <input
                        type="search"
                        class="aureka-ws-search"
                        placeholder="Cari unit, kode, atau indikator…"
                        aria-label="Cari indikator"
                        prop:value=move || search_q.get()
                        on:input=move |ev| set_search_q.set(event_target_value(&ev))
                    />
                    <button
                        type="button"
                        class="aureka-btn aureka-btn-secondary"
                        on:click=move |_| on_reload.run(())
                    >
                        "Muat Ulang Neon"
                    </button>
                </div>
            </div>

            {move || {
                let yr = active_year.get();
                let yr_i64 = i64::from(yr);
                let unit_filter = selected_unit.get();
                let all_rooms = rooms.get();
                let active_rid = if is_superadmin {
                    if unit_filter == "Semua Unit" {
                        None
                    } else {
                        all_rooms.iter().find(|r| r.name == unit_filter).map(|r| r.id)
                    }
                } else {
                    user_room_id
                };
                let q = search_q.get().trim().to_lowercase();
                let all_entries = entries.get();

                struct AchievementRow {
                    prof: QualityProfileItem,
                    recs: u64,
                    num: u64,
                    den: u64,
                    rate: Option<f64>,
                    status: Option<String>,
                }
                let mut filtered: Vec<AchievementRow> = Vec::new();
                for prof in profiles.get() {
                    if prof.profile_year != Some(yr_i64) {
                        continue;
                    }
                    if let Some(rid) = active_rid
                        && prof.room_id != Some(rid)
                    {
                        continue;
                    }
                    if !q.is_empty()
                        && !prof.code.to_lowercase().contains(&q)
                        && !prof.name.to_lowercase().contains(&q)
                        && !prof.room_name.to_lowercase().contains(&q)
                        && !prof.category.to_lowercase().contains(&q)
                    {
                        continue;
                    }
                    let eng = prof.as_engine_profile();
                    let sess_ans: Vec<String> = all_entries
                        .iter()
                        .filter(|e| e.year == yr && Some(i64::from(e.room)) == prof.room_id)
                        .filter_map(|e| e.answers.get(&prof.code)?.get("answer")?.as_str().map(ToOwned::to_owned))
                        .collect();
                    let refs: Vec<&str> = sess_ans.iter().map(String::as_str).collect();
                    let eval = logbook_form::evaluate_coded_answers(&eng, &refs);
                    let (recs, num, den, rate, status) = if let Some(ref imp) = prof.imported_summary {
                        let tot_n = imp.numerator + eval.numerator;
                        let tot_d = imp.denominator + eval.denominator;
                        let r = if eval.denominator > 0 {
                            (tot_d > 0).then(|| ((tot_n as f64 / tot_d as f64) * 10000.0).round() / 100.0)
                        } else {
                            imp.rate
                        };
                        let st = if eval.denominator > 0 {
                            indicator::target_status(&eng, r).map(ToOwned::to_owned)
                        } else {
                            imp.status.clone()
                        };
                        (imp.records + sess_ans.len() as u64, tot_n, tot_d, r, st)
                    } else if eval.denominator > 0 {
                        (
                            sess_ans.len() as u64,
                            eval.numerator,
                            eval.denominator,
                            eval.rate,
                            eval.status.map(ToOwned::to_owned),
                        )
                    } else {
                        (0, 0, 0, None, None)
                    };
                    filtered.push(AchievementRow {
                        prof,
                        recs,
                        num,
                        den,
                        rate,
                        status,
                    });
                }

                let total_ind = filtered.len();
                let terpenuhi = filtered.iter().filter(|x| x.status.as_deref() == Some("Terpenuhi")).count();
                let tidak = filtered.iter().filter(|x| x.status.as_deref() == Some("Tidak")).count();
                let with_data = filtered.iter().filter(|x| x.den > 0 || x.recs > 0).count();

                view! {
                    <div class="portal-grid">
                        <div class="portal-card">
                            <strong>{format!("Indikator Aktif {yr}")}</strong>
                            <div class="portal-value tabular-nums">{total_ind}</div>
                        </div>
                        <div class="portal-card">
                            <strong>"Indikator Memiliki Data"</strong>
                            <div class="portal-value tabular-nums">{with_data}</div>
                        </div>
                        <div class="portal-card">
                            <strong>"Target Terpenuhi"</strong>
                            <div class="portal-value tabular-nums">{terpenuhi}</div>
                        </div>
                        <div class="portal-card">
                            <strong>"Belum Terpenuhi"</strong>
                            <div class="portal-value tabular-nums">{tidak}</div>
                        </div>
                    </div>

                    {if catalog_loading.get() {
                        view! { <p class="hint">"Memuat data capaian dari Neon PostgreSQL…"</p> }.into_any()
                    } else if filtered.is_empty() {
                        view! { <p class="hint">"Belum ada indikator untuk filter tahun/unit ini."</p> }.into_any()
                    } else {
                        view! {
                            <div class="table-scroll">
                                <table class="portal-table">
                                    <thead>
                                        <tr>
                                            <th>"Kode"</th>
                                            <th>"Unit"</th>
                                            <th>"Indikator"</th>
                                            <th>"Arah"</th>
                                            <th>"Target"</th>
                                            <th>"Num / Den"</th>
                                            <th>"Capaian"</th>
                                            <th>"Status"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {filtered.into_iter().map(|row| {
                                            let AchievementRow { prof, num, den, rate, status: status_opt, .. } = row;
                                            let chip_cls = match status_opt.as_deref() {
                                                Some("Terpenuhi") => "chip success",
                                                Some("Tidak") => "chip danger",
                                                _ => "chip neutral",
                                            };
                                            let status_label = match status_opt.as_deref() {
                                                Some("Terpenuhi") => "Terpenuhi",
                                                Some("Tidak") => "Tidak",
                                                _ => "Belum ada data",
                                            };
                                            view! {
                                                <tr>
                                                    <td class="mono">{prof.code.clone()}</td>
                                                    <td>{prof.room_name.clone()}</td>
                                                    <td>
                                                        <strong>{prof.name.clone()}</strong>
                                                        <div class="hint" style="font-size:11.5px">{prof.category.clone()}</div>
                                                    </td>
                                                    <td><span class="chip neutral">{prof.direction_label()}</span></td>
                                                    <td class="tabular-nums">{prof.target.clone()}</td>
                                                    <td class="tabular-nums">{format!("{num} / {den}")}</td>
                                                    <td class="tabular-nums"><strong>{format_rate(rate)}</strong></td>
                                                    <td><span class=chip_cls>{status_label}</span></td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }}
                }
            }}
        </section>
    }
    .into_any()
}
