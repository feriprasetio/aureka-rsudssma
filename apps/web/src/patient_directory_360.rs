use gloo_net::http::Request;
use leptos::prelude::*;
use serde_json::{Value, json};
use std::collections::HashMap;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

const PAGE_SIZE: i32 = 25;
const LETTERS: [&str; 26] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R",
    "S", "T", "U", "V", "W", "X", "Y", "Z",
];

#[derive(Clone, Debug, Default, PartialEq)]
struct Directory360Kpi {
    complete_patients: i64,
    ever_ikp: i64,
    readmission_30d: i64,
    avg_compliance: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Directory360Row {
    mrn_norm: String,
    mrn: Option<String>,
    patient_name: String,
    age_label: Option<String>,
    gender: Option<String>,
    episode_count: i64,
    units: Vec<String>,
    last_date: Option<String>,
    latest_diagnosis: Option<String>,
    latest_icd10: Option<String>,
    latest_dpjp: Option<String>,
    avg_los: Option<f64>,
    compliance_pct: Option<f64>,
    visite_pct: Option<f64>,
    ikp_count: i64,
    has_readmission_30d: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Directory360Response {
    total: i64,
    limit: i32,
    offset: i32,
    kpi: Directory360Kpi,
    letter_counts: HashMap<String, i64>,
    rows: Vec<Directory360Row>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct TimelineItem {
    event_date: Option<String>,
    room_name: String,
    status_color: String,
    title: String,
    subtitle: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct RoomQualityItem {
    room_name: String,
    episode_count: i64,
    avg_los: Option<f64>,
    compliant_ind: i64,
    total_ind: i64,
    compliance_pct: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct EpisodeTrendItem {
    event_date: Option<String>,
    room_name: String,
    los_days: Option<f64>,
    compliance_pct: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct IkpHistoryItem {
    code: String,
    category: String,
    risk_grading: String,
    room_name: String,
    incident_date: Option<String>,
    chronology: String,
    follow_up: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct VisiteLogItem {
    date: Option<String>,
    room_name: String,
    dpjp: Option<String>,
    visite_time: Option<String>,
    on_time: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Detail360Response {
    mrn: String,
    patient_name: String,
    age_label: Option<String>,
    gender: Option<String>,
    episode_count: i64,
    avg_los: Option<f64>,
    compliance_pct: Option<f64>,
    ikp_count: i64,
    visite_pct: Option<f64>,
    has_readmission_30d: bool,
    timeline: Vec<TimelineItem>,
    room_quality: Vec<RoomQualityItem>,
    episode_trend: Vec<EpisodeTrendItem>,
    ikp_history: Vec<IkpHistoryItem>,
    visite_on_time: i64,
    visite_late: i64,
    visite_logs: Vec<VisiteLogItem>,
    nara_summary: String,
}

fn j_i64(v: &Value, k: &str) -> i64 {
    v.get(k)
        .and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f as i64)))
        .unwrap_or(0)
}

fn j_opt_f64(v: &Value, k: &str) -> Option<f64> {
    v.get(k)
        .and_then(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))
}

fn j_str(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn j_opt_str(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn j_bool(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

fn mask_name(s: &str, masked: bool) -> String {
    if !masked {
        return s.to_string();
    }
    let mut out = String::new();
    for (idx, word) in s.split_whitespace().enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            out.push(first);
            let rest = chars.count();
            for _ in 0..rest.min(4) {
                out.push('*');
            }
        }
    }
    if out.is_empty() { "—".to_string() } else { out }
}

fn mask_mrn(mrn: Option<&str>, masked: bool) -> String {
    let Some(raw) = mrn.map(str::trim).filter(|s| !s.is_empty()) else {
        return "—".to_string();
    };
    if !masked {
        return raw.to_string();
    }
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() <= 3 {
        return "***".to_string();
    }
    let tail: String = chars[chars.len() - 3..].iter().collect();
    format!("***{tail}")
}

fn fmt_pct(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.1}%")).unwrap_or_else(|| "—".to_string())
}

fn fmt_days(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.1} hr")).unwrap_or_else(|| "—".to_string())
}

fn input_value(ev: leptos::ev::Event) -> String {
    ev.target()
        .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        .map(|el| el.value())
        .unwrap_or_default()
}

fn select_value(ev: leptos::ev::Event) -> String {
    ev.target()
        .and_then(|t| t.dyn_into::<web_sys::HtmlSelectElement>().ok())
        .map(|el| el.value())
        .unwrap_or_default()
}

async fn post_rpc(origin: &str, token: &str, path: &str, body: Value) -> Result<Value, String> {
    let url = format!("{}{}", origin.trim_end_matches('/'), path);
    let resp = Request::post(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .body(body.to_string())
        .map_err(|e| format!("Gagal menyusun permintaan: {e}"))?
        .send()
        .await
        .map_err(|e| format!("Gagal menghubungi server: {e}"))?;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| format!("Gagal membaca respons: {e}"))?;
    if !(200..300).contains(&status) {
        return Err(format!("Server mengembalikan status {status}."));
    }
    serde_json::from_str::<Value>(&text).map_err(|e| format!("Respons JSON tidak valid: {e}"))
}

fn parse_directory(v: &Value) -> Directory360Response {
    let k = v.get("kpi").unwrap_or(&Value::Null);
    let kpi = Directory360Kpi {
        complete_patients: j_i64(k, "complete_patients"),
        ever_ikp: j_i64(k, "ever_ikp"),
        readmission_30d: j_i64(k, "readmission_30d"),
        avg_compliance: j_opt_f64(k, "avg_compliance"),
    };
    let mut letter_counts = HashMap::new();
    if let Some(obj) = v.get("letter_counts").and_then(Value::as_object) {
        for (key, val) in obj {
            letter_counts.insert(key.clone(), val.as_i64().unwrap_or(0));
        }
    }
    let rows = v
        .get("rows")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|r| Directory360Row {
                    mrn_norm: j_str(r, "mrn_norm"),
                    mrn: j_opt_str(r, "mrn"),
                    patient_name: j_str(r, "patient_name"),
                    age_label: j_opt_str(r, "age_label"),
                    gender: j_opt_str(r, "gender"),
                    episode_count: j_i64(r, "episode_count"),
                    units: r
                        .get("units")
                        .and_then(Value::as_array)
                        .map(|u| {
                            u.iter()
                                .filter_map(Value::as_str)
                                .map(str::to_string)
                                .collect()
                        })
                        .unwrap_or_default(),
                    last_date: j_opt_str(r, "last_date"),
                    latest_diagnosis: j_opt_str(r, "latest_diagnosis"),
                    latest_icd10: j_opt_str(r, "latest_icd10"),
                    latest_dpjp: j_opt_str(r, "latest_dpjp"),
                    avg_los: j_opt_f64(r, "avg_los"),
                    compliance_pct: j_opt_f64(r, "compliance_pct"),
                    visite_pct: j_opt_f64(r, "visite_pct"),
                    ikp_count: j_i64(r, "ikp_count"),
                    has_readmission_30d: j_bool(r, "has_readmission_30d"),
                })
                .collect()
        })
        .unwrap_or_default();

    Directory360Response {
        total: j_i64(v, "total"),
        limit: j_i64(v, "limit").max(1) as i32,
        offset: j_i64(v, "offset").max(0) as i32,
        kpi,
        letter_counts,
        rows,
    }
}

fn parse_detail(v: &Value) -> Detail360Response {
    let p = v.get("profile").unwrap_or(&Value::Null);
    let vs = v.get("visite_summary").unwrap_or(&Value::Null);
    Detail360Response {
        mrn: j_str(p, "mrn"),
        patient_name: j_str(p, "patient_name"),
        age_label: j_opt_str(p, "age_label"),
        gender: j_opt_str(p, "gender"),
        episode_count: j_i64(p, "episode_count"),
        avg_los: j_opt_f64(p, "avg_los"),
        compliance_pct: j_opt_f64(p, "compliance_pct"),
        ikp_count: j_i64(p, "ikp_count"),
        visite_pct: j_opt_f64(p, "visite_pct"),
        has_readmission_30d: j_bool(p, "has_readmission_30d"),
        timeline: v
            .get("timeline")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|x| TimelineItem {
                        event_date: j_opt_str(x, "event_date"),
                        room_name: j_str(x, "room_name"),
                        status_color: j_str(x, "status_color"),
                        title: j_str(x, "title"),
                        subtitle: j_str(x, "subtitle"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        room_quality: v
            .get("room_quality")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|x| RoomQualityItem {
                        room_name: j_str(x, "room_name"),
                        episode_count: j_i64(x, "episode_count"),
                        avg_los: j_opt_f64(x, "avg_los"),
                        compliant_ind: j_i64(x, "compliant_ind"),
                        total_ind: j_i64(x, "total_ind"),
                        compliance_pct: j_opt_f64(x, "compliance_pct"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        episode_trend: v
            .get("episode_trend")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|x| EpisodeTrendItem {
                        event_date: j_opt_str(x, "event_date"),
                        room_name: j_str(x, "room_name"),
                        los_days: j_opt_f64(x, "los_days"),
                        compliance_pct: j_opt_f64(x, "compliance_pct"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        ikp_history: v
            .get("ikp_history")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|x| IkpHistoryItem {
                        code: j_str(x, "code"),
                        category: j_str(x, "category"),
                        risk_grading: j_str(x, "risk_grading"),
                        room_name: j_str(x, "room_name"),
                        incident_date: j_opt_str(x, "incident_date"),
                        chronology: j_str(x, "chronology"),
                        follow_up: j_str(x, "follow_up"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        visite_on_time: j_i64(vs, "on_time_count"),
        visite_late: j_i64(vs, "late_count"),
        visite_logs: vs
            .get("logs")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|x| VisiteLogItem {
                        date: j_opt_str(x, "date"),
                        room_name: j_str(x, "room_name"),
                        dpjp: j_opt_str(x, "dpjp"),
                        visite_time: j_opt_str(x, "visite_time"),
                        on_time: x.get("on_time").and_then(Value::as_bool),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        nara_summary: j_str(v, "nara_summary"),
    }
}

#[component]
pub fn PatientDirectory360Live(
    api_origin: String,
    auth_token: String,
    rooms: Vec<(i64, String)>,
    is_superadmin: bool,
    default_room_id: Option<i64>,
    synced_year: Option<ReadSignal<String>>,
    synced_unit: Option<ReadSignal<String>>,
) -> impl IntoView {
    if auth_token.trim().is_empty() {
        return view! {
            <section id="patient-directory-live" class="card" style="padding:20px;color:var(--muted)">
                "Masuk terlebih dahulu untuk melihat Indeks Pasien 360°."
            </section>
        }
        .into_any();
    }

    let initial_room = if is_superadmin { None } else { default_room_id };
    let (year, set_year) = signal(2026i32);
    let (room_id, set_room_id) = signal(initial_room);
    let (letter, set_letter) = signal(String::new());
    let (search_input, set_search_input) = signal(String::new());
    let (search_applied, set_search_applied) = signal(String::new());
    let (filter_mode, set_filter_mode) = signal("all".to_string());
    let (sort_mode, set_sort_mode) = signal("name_asc".to_string());
    let (offset, set_offset) = signal(0i32);
    let (masked, set_masked) = signal(true);
    let (loading, set_loading) = signal(false);
    let (error_msg, set_error_msg) = signal(Option::<String>::None);
    let (data, set_data) = signal(Option::<Directory360Response>::None);

    // Lazy-loaded 360° Drawer state
    let (selected_mrn, set_selected_mrn) = signal(Option::<String>::None);
    let (detail_loading, set_detail_loading) = signal(false);
    let (detail_err, set_detail_err) = signal(Option::<String>::None);
    let (detail_data, set_detail_data) = signal(Option::<Detail360Response>::None);
    let (drawer_tab, set_drawer_tab) = signal("timeline".to_string());
    let (show_nara, set_show_nara) = signal(false);
    let (print_anon, set_print_anon) = signal(false);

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

    let origin_list = api_origin.clone();
    let token_list = auth_token.clone();
    Effect::new(move |_| {
        let payload = json!({
            "profile_year": year.get(),
            "room_id": room_id.get(),
            "letter": letter.get(),
            "search": search_applied.get(),
            "filter": filter_mode.get(),
            "sort": sort_mode.get(),
            "limit": PAGE_SIZE,
            "offset": offset.get(),
        });
        let origin = origin_list.clone();
        let token = token_list.clone();
        set_loading.set(true);
        set_error_msg.set(None);
        spawn_local(async move {
            match post_rpc(&origin, &token, "/api/v1/patients/directory-360", payload).await {
                Ok(v) => {
                    set_data.set(Some(parse_directory(&v)));
                    set_error_msg.set(None);
                }
                Err(e) => set_error_msg.set(Some(e)),
            }
            set_loading.set(false);
        });
    });

    let origin_det = api_origin.clone();
    let token_det = auth_token.clone();
    Effect::new(move |_| {
        let Some(mrn) = selected_mrn.get() else {
            set_detail_data.set(None);
            set_show_nara.set(false);
            return;
        };
        let origin = origin_det.clone();
        let token = token_det.clone();
        set_detail_loading.set(true);
        set_detail_err.set(None);
        set_show_nara.set(false);
        set_drawer_tab.set("timeline".to_string());
        spawn_local(async move {
            match post_rpc(
                &origin,
                &token,
                "/api/v1/patients/detail-360",
                json!({ "no_rm": mrn }),
            )
            .await
            {
                Ok(v) => set_detail_data.set(Some(parse_detail(&v))),
                Err(e) => set_detail_err.set(Some(e)),
            }
            set_detail_loading.set(false);
        });
    });

    view! {
        <div id="patient-directory-live" style="display:flex;flex-direction:column;gap:14px">
            // 1. 4 Click-to-Filter KPI Cards
            {move || {
                let kpi = data.get().map(|d| d.kpi).unwrap_or_default();
                let cur_f = filter_mode.get();
                view! {
                    <div class="aureka-kpi-strip" role="region" aria-label="KPI Indeks Pasien 360">
                        <button
                            type="button"
                            class="aureka-kpi-card"
                            style=move || if cur_f == "all" { "text-align:left;cursor:pointer;border-color:var(--accent)" } else { "text-align:left;cursor:pointer" }
                            on:click=move |_| { set_filter_mode.set("all".to_string()); set_offset.set(0); }
                        >
                            <span class="aureka-kpi-label">"Pasien Identitas Lengkap"</span>
                            <span class="aureka-kpi-value tabular-nums">{kpi.complete_patients}</span>
                        </button>
                        <button
                            type="button"
                            class="aureka-kpi-card"
                            style=move || if filter_mode.get() == "ikp" { "text-align:left;cursor:pointer;border-color:var(--danger)" } else { "text-align:left;cursor:pointer" }
                            on:click=move |_| { set_filter_mode.set("ikp".to_string()); set_offset.set(0); }
                        >
                            <span class="aureka-kpi-label">"Pernah Terkait IKP"</span>
                            <span class="aureka-kpi-value tabular-nums">{kpi.ever_ikp}</span>
                        </button>
                        <button
                            type="button"
                            class="aureka-kpi-card"
                            style=move || if filter_mode.get() == "readmisi" { "text-align:left;cursor:pointer;border-color:var(--warn)" } else { "text-align:left;cursor:pointer" }
                            on:click=move |_| { set_filter_mode.set("readmisi".to_string()); set_offset.set(0); }
                        >
                            <span class="aureka-kpi-label">"Readmisi <30 Hari"</span>
                            <span class="aureka-kpi-value tabular-nums">{kpi.readmission_30d}</span>
                        </button>
                        <button
                            type="button"
                            class="aureka-kpi-card"
                            style=move || if filter_mode.get() == "mutu_high" { "text-align:left;cursor:pointer;border-color:var(--ok)" } else { "text-align:left;cursor:pointer" }
                            on:click=move |_| { set_filter_mode.set("mutu_high".to_string()); set_offset.set(0); }
                        >
                            <span class="aureka-kpi-label">"Rerata Kepatuhan Mutu"</span>
                            <span class="aureka-kpi-value tabular-nums">{fmt_pct(kpi.avg_compliance)}</span>
                        </button>
                    </div>
                }
            }}

            // 2. Toolbar, Quick Filter Chips & A-Z Alphabet Bar
            <section class="card" style="padding:14px 16px;display:flex;flex-direction:column;gap:12px">
                <div style="display:flex;flex-wrap:wrap;gap:10px;align-items:center">
                    <form
                        style="display:flex;flex:1;min-width:240px;gap:8px"
                        on:submit=move |ev| {
                            ev.prevent_default();
                            set_offset.set(0);
                            set_search_applied.set(search_input.get());
                        }
                    >
                        <input
                            type="search"
                            placeholder="Cari Nama, No. RM, Diagnosa/ICD-10, Ruangan, DPJP..."
                            aria-label="Cari pasien 360"
                            style="flex:1;min-width:0;padding:7px 12px;border:1px solid var(--border);border-radius:8px;background:var(--field);color:var(--text);font:inherit"
                            prop:value=move || search_input.get()
                            on:input=move |ev| set_search_input.set(input_value(ev))
                        />
                        <button type="submit" class="btn primary">"Cari"</button>
                    </form>

                    {if is_superadmin {
                        let rooms_opt = rooms.clone();
                        view! {
                            <select
                                aria-label="Filter ruangan"
                                style="padding:7px 10px;border:1px solid var(--border);border-radius:8px;background:var(--field);color:var(--text);font:inherit"
                                on:change=move |ev| {
                                    let val = select_value(ev);
                                    set_room_id.set(val.parse::<i64>().ok());
                                    set_offset.set(0);
                                }
                            >
                                <option value="">"Semua Ruangan"</option>
                                {rooms_opt.into_iter().map(|(rid, rname)| {
                                    let selected = move || room_id.get() == Some(rid);
                                    view! { <option value=rid.to_string() selected=selected>{rname}</option> }
                                }).collect_view()}
                            </select>
                        }.into_any()
                    } else {
                        view! { <span></span> }.into_any()
                    }}

                    <select
                        aria-label="Urutkan pasien"
                        style="padding:7px 10px;border:1px solid var(--border);border-radius:8px;background:var(--field);color:var(--text);font:inherit"
                        on:change=move |ev| {
                            set_sort_mode.set(select_value(ev));
                            set_offset.set(0);
                        }
                    >
                        <option value="name_asc" selected=move || sort_mode.get() == "name_asc">"Nama A → Z"</option>
                        <option value="name_desc" selected=move || sort_mode.get() == "name_desc">"Nama Z → A"</option>
                        <option value="ikp_desc" selected=move || sort_mode.get() == "ikp_desc">"IKP Terbanyak"</option>
                        <option value="mutu_asc" selected=move || sort_mode.get() == "mutu_asc">"Mutu Terendah"</option>
                        <option value="episodes_desc" selected=move || sort_mode.get() == "episodes_desc">"Episode Terbanyak"</option>
                    </select>

                    <button
                        type="button"
                        class="btn"
                        on:click=move |_| set_masked.update(|v| *v = !*v)
                    >
                        {move || if masked.get() { "Tampilkan Identitas" } else { "Samarkan Identitas" }}
                    </button>
                </div>

                // Quick filter chips
                <div style="display:flex;flex-wrap:wrap;gap:6px">
                    {[
                        ("all", "Semua"),
                        ("ikp", "Pernah IKP"),
                        ("readmisi", "Readmisi <30 Hari"),
                        ("visite_deviasi", "Deviasi Visite (<90%)"),
                        ("multi", "Multi-Episode (≥2)"),
                        ("mutu_high", "Mutu Prima (≥90%)"),
                    ].into_iter().map(|(key, label)| {
                        let k = key.to_string();
                        let k_click = k.clone();
                        view! {
                            <button
                                type="button"
                                class=move || if filter_mode.get() == k { "btn primary" } else { "btn" }
                                style="padding:4px 10px;font-size:12px"
                                on:click=move |_| {
                                    set_filter_mode.set(k_click.clone());
                                    set_offset.set(0);
                                }
                            >
                                {label}
                            </button>
                        }
                    }).collect_view()}
                </div>

                // A-Z Alphabet Bar
                {move || {
                    let counts = data.get().map(|d| d.letter_counts).unwrap_or_default();
                    let active_l = letter.get();
                    view! {
                        <div style="display:flex;flex-wrap:wrap;gap:4px;align-items:center" role="navigation" aria-label="Filter abjad nama pasien">
                            <button
                                type="button"
                                class=move || if active_l.is_empty() { "btn primary" } else { "btn" }
                                style="padding:3px 8px;font-size:11.5px"
                                on:click=move |_| { set_letter.set(String::new()); set_offset.set(0); }
                            >
                                "Semua"
                            </button>
                            {LETTERS.into_iter().map(|ch| {
                                let cnt = counts.get(ch).copied().unwrap_or(0);
                                let ch_s = ch.to_string();
                                let is_cur = active_l == ch_s;
                                let style = if is_cur {
                                    "padding:3px 7px;font-size:11.5px;font-weight:600"
                                } else if cnt > 0 {
                                    "padding:3px 7px;font-size:11.5px;font-weight:600;color:var(--text)"
                                } else {
                                    "padding:3px 7px;font-size:11.5px;opacity:0.45"
                                };
                                view! {
                                    <button
                                        type="button"
                                        class=if is_cur { "btn primary" } else { "btn" }
                                        style=style
                                        on:click=move |_| { set_letter.set(ch_s.clone()); set_offset.set(0); }
                                    >
                                        {ch}
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    }
                }}
            </section>

            // Privacy unmasked banner
            <Show when=move || !masked.get()>
                <div class="card" style="padding:8px 14px;border-color:var(--warn);font-size:12.5px;color:var(--text)">
                    "Mode Identitas Terbuka aktif — pastikan privasi layar sesuai kebijakan kerahasiaan rekam medis RSUD SSMA."
                </div>
            </Show>

            // 3. Main Table
            {move || {
                if let Some(err) = error_msg.get() {
                    return view! {
                        <section class="card" style="padding:16px;color:var(--text)">
                            <p style="margin:0;font-size:13.5px">{err}</p>
                        </section>
                    }.into_any();
                }
                let Some(dir) = data.get() else {
                    return view! {
                        <section class="card" style="padding:20px;color:var(--muted);font-size:13.5px">
                            "Memuat Indeks Pasien 360°..."
                        </section>
                    }.into_any();
                };
                let is_masked = masked.get();
                let total = dir.total;
                let cur_off = dir.offset;
                let has_prev = cur_off > 0;
                let has_next = (cur_off as i64 + dir.limit as i64) < total;

                view! {
                    <section class="card" style="padding:16px;display:flex;flex-direction:column;gap:12px">
                        <div style="display:flex;justify-content:space-between;flex-wrap:wrap;gap:8px;font-size:12.5px;color:var(--muted)">
                            <span>"Menampilkan pasien dengan identitas lengkap. Data agregat/tanpa identitas tetap terhitung di Monitoring Unit."</span>
                            <span class="tabular-nums">{format!("Total: {total} pasien unik")}</span>
                        </div>

                        {if dir.rows.is_empty() {
                            view! {
                                <p style="margin:8px 0;color:var(--muted);font-size:13.5px">
                                    "Tidak ada pasien beridentitas lengkap yang cocok dengan filter saat ini."
                                </p>
                            }.into_any()
                        } else {
                            view! {
                                <div style="overflow-x:auto">
                                    <table style="width:100%;border-collapse:collapse;font-size:13px">
                                        <thead>
                                            <tr style="border-bottom:1px solid var(--border);text-align:left;color:var(--muted)">
                                                <th style="padding:8px 10px">"Pasien & No. RM"</th>
                                                <th style="padding:8px 10px">"Usia / JK"</th>
                                                <th style="padding:8px 10px;text-align:right">"Episode"</th>
                                                <th style="padding:8px 10px">"Ruangan Terkait"</th>
                                                <th style="padding:8px 10px">"Skor Mutu & LOS"</th>
                                                <th style="padding:8px 10px">"IKP & Visite"</th>
                                                <th style="padding:8px 10px">"Kunjungan Terakhir"</th>
                                                <th style="padding:8px 10px;text-align:right">"Aksi"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {dir.rows.into_iter().map(|row| {
                                                let mrn_key = row.mrn_norm.clone();
                                                let name_txt = mask_name(&row.patient_name, is_masked);
                                                let mrn_txt = mask_mrn(row.mrn.as_deref(), is_masked);
                                                let demo_txt = format!(
                                                    "{} / {}",
                                                    row.age_label.as_deref().unwrap_or("—"),
                                                    row.gender.as_deref().unwrap_or("—")
                                                );
                                                let pct_w = row.compliance_pct.unwrap_or(0.0).clamp(0.0, 100.0);
                                                let ikp_style = if row.ikp_count > 0 {
                                                    "color:var(--danger);font-weight:600"
                                                } else {
                                                    "color:var(--ok);font-weight:500"
                                                };
                                                view! {
                                                    <tr style="border-bottom:1px solid var(--border)">
                                                        <td style="padding:8px 10px">
                                                            <div style="font-weight:600;color:var(--text)">{name_txt}</div>
                                                            <div class="tabular-nums" style="font-size:12px;color:var(--muted)">{mrn_txt}</div>
                                                        </td>
                                                        <td style="padding:8px 10px;color:var(--muted)">{demo_txt}</td>
                                                        <td class="tabular-nums" style="padding:8px 10px;text-align:right;font-weight:600">{row.episode_count}</td>
                                                        <td style="padding:8px 10px">
                                                            <div style="display:flex;flex-wrap:wrap;gap:4px">
                                                                {row.units.into_iter().take(3).map(|u| view! {
                                                                    <span style="padding:2px 6px;border:1px solid var(--border);border-radius:6px;font-size:11.5px;color:var(--text)">{u}</span>
                                                                }).collect_view()}
                                                            </div>
                                                        </td>
                                                        <td style="padding:8px 10px;min-width:130px">
                                                            <div style="display:flex;justify-content:space-between;font-size:12px" class="tabular-nums">
                                                                <span>{fmt_pct(row.compliance_pct)}</span>
                                                                <span style="color:var(--muted)">{fmt_days(row.avg_los)}</span>
                                                            </div>
                                                            <div style="height:5px;background:var(--border);border-radius:3px;margin-top:4px;overflow:hidden">
                                                                <div style=format!("height:100%;width:{pct_w:.0}%;background:var(--accent)")></div>
                                                            </div>
                                                        </td>
                                                        <td style="padding:8px 10px;font-size:12px" class="tabular-nums">
                                                            <div style=ikp_style>
                                                                {if row.ikp_count > 0 { format!("{} IKP", row.ikp_count) } else { "0 IKP (Aman)".to_string() }}
                                                            </div>
                                                            <div style="color:var(--muted)">{format!("Visite {}", fmt_pct(row.visite_pct))}</div>
                                                        </td>
                                                        <td style="padding:8px 10px;font-size:12px">
                                                            <div class="tabular-nums" style="color:var(--text)">{row.last_date.unwrap_or_else(|| "—".to_string())}</div>
                                                            <div style="color:var(--muted)">{row.latest_dpjp.unwrap_or_else(|| "—".to_string())}</div>
                                                        </td>
                                                        <td style="padding:8px 10px;text-align:right">
                                                            <button
                                                                type="button"
                                                                class="btn"
                                                                on:click=move |_| set_selected_mrn.set(Some(mrn_key.clone()))
                                                            >
                                                                "Detail"
                                                            </button>
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            }.into_any()
                        }}

                        <div style="display:flex;justify-content:flex-end;gap:8px;padding-top:4px">
                            <button
                                type="button"
                                class="btn"
                                disabled=move || !has_prev || loading.get()
                                on:click=move |_| set_offset.set((cur_off - PAGE_SIZE).max(0))
                            >
                                "Sebelumnya"
                            </button>
                            <button
                                type="button"
                                class="btn"
                                disabled=move || !has_next || loading.get()
                                on:click=move |_| set_offset.set(cur_off + PAGE_SIZE)
                            >
                                "Berikutnya"
                            </button>
                        </div>
                    </section>
                }.into_any()
            }}

            // 4. Lazy-Loaded Slide-Over Drawer Detail 360°
            <Show when=move || selected_mrn.get().is_some()>
                <div
                    class="qlw-modal-backdrop"
                    style="display:flex;justify-content:flex-end;align-items:stretch;padding:0"
                    on:click=move |_| set_selected_mrn.set(None)
                >
                    <aside
                        role="dialog"
                        aria-modal="true"
                        aria-label="Detail Pasien 360 Derajat"
                        style="width:min(680px,96vw);height:100vh;background:var(--elevated);border-left:1px solid var(--border);display:flex;flex-direction:column;overflow:hidden"
                        on:click=move |ev| ev.stop_propagation()
                    >
                        {move || {
                            if detail_loading.get() {
                                return view! {
                                    <div style="padding:24px;color:var(--muted)">"Memuat dossier 360° pasien..."</div>
                                }.into_any();
                            }
                            if let Some(err) = detail_err.get() {
                                return view! {
                                    <div style="padding:24px;color:var(--text)">{err}</div>
                                }.into_any();
                            }
                            let Some(det) = detail_data.get() else {
                                return view! { <div></div> }.into_any();
                            };
                            let hide_id = masked.get() || print_anon.get();
                            let d_name = mask_name(&det.patient_name, hide_id);
                            let d_mrn = mask_mrn(Some(&det.mrn), hide_id);
                            let nara_txt = det.nara_summary.clone();

                            view! {
                                <div class="qlw-modal-header" style="flex-wrap:wrap;gap:10px">
                                    <div>
                                        <h3 style="margin:0;font-size:16px;color:var(--text)">{d_name}</h3>
                                        <div class="tabular-nums" style="font-size:12px;color:var(--muted)">
                                            {format!("No. RM: {d_mrn} • {} Episode • LOS {} • Mutu {} • IKP {} • Visite {}",
                                                det.episode_count, fmt_days(det.avg_los), fmt_pct(det.compliance_pct), det.ikp_count, fmt_pct(det.visite_pct))}
                                        </div>
                                    </div>
                                    <div style="display:flex;flex-wrap:wrap;gap:6px;align-items:center">
                                        <button
                                            type="button"
                                            class="btn"
                                            on:click=move |_| set_show_nara.update(|v| *v = !*v)
                                        >
                                            "Ringkas dengan NARA AI"
                                        </button>
                                        <label style="display:inline-flex;align-items:center;gap:4px;font-size:12px;color:var(--muted);cursor:pointer">
                                            <input
                                                type="checkbox"
                                                prop:checked=move || print_anon.get()
                                                on:change=move |_| set_print_anon.update(|v| *v = !*v)
                                            />
                                            "Mode Anonim"
                                        </label>
                                        <button
                                            type="button"
                                            class="btn"
                                            on:click=move |_| {
                                                if let Some(w) = web_sys::window() {
                                                    let _ = w.print();
                                                }
                                            }
                                        >
                                            "Ekspor PDF"
                                        </button>
                                        <button
                                            type="button"
                                            class="btn"
                                            on:click=move |_| set_selected_mrn.set(None)
                                        >
                                            "Tutup"
                                        </button>
                                    </div>
                                </div>

                                <Show when=move || show_nara.get()>
                                    <div style="margin:12px 16px 0;padding:12px;border:1px solid var(--accent);border-radius:8px;background:var(--surface);font-size:13px;color:var(--text)">
                                        <strong>"Ringkasan NARA AI: "</strong>
                                        <span>{nara_txt.clone()}</span>
                                    </div>
                                </Show>

                                // 4 Drawer Tabs
                                <div style="display:flex;gap:6px;padding:12px 16px 0;border-bottom:1px solid var(--border)">
                                    {[
                                        ("timeline", "Care Timeline"),
                                        ("mutu", "Mutu per Ruangan"),
                                        ("ikp", "Riwayat IKP"),
                                        ("visite", "Visite & DPJP"),
                                    ].into_iter().map(|(tk, tl)| {
                                        let tk_s = tk.to_string();
                                        let tk_c = tk_s.clone();
                                        view! {
                                            <button
                                                type="button"
                                                class=move || if drawer_tab.get() == tk_s { "btn primary" } else { "btn" }
                                                style="border-bottom-left-radius:0;border-bottom-right-radius:0;font-size:12.5px"
                                                on:click=move |_| set_drawer_tab.set(tk_c.clone())
                                            >
                                                {tl}
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>

                                <div style="padding:16px;overflow-y:auto;flex:1;display:flex;flex-direction:column;gap:12px">
                                    {move || match drawer_tab.get().as_str() {
                                        "mutu" => {
                                            let rq = det.room_quality.clone();
                                            let tr = det.episode_trend.clone();
                                            view! {
                                                <div style="display:flex;flex-direction:column;gap:12px">
                                                    <h4 style="margin:0;font-size:13.5px">"Capaian Mutu per Ruangan vs Target RS (85%)"</h4>
                                                    {rq.iter().map(|r| {
                                                        let pct = r.compliance_pct.unwrap_or(0.0).clamp(0.0, 100.0);
                                                        let bar_color = if pct >= 85.0 { "var(--ok)" } else { "var(--warn)" };
                                                        view! {
                                                            <div style="display:flex;flex-direction:column;gap:4px">
                                                                <div style="display:flex;justify-content:space-between;font-size:12.5px">
                                                                    <span>{r.room_name.clone()}</span>
                                                                    <span class="tabular-nums">{format!("{} ({}/{} ind · LOS {})", fmt_pct(r.compliance_pct), r.compliant_ind, r.total_ind, fmt_days(r.avg_los))}</span>
                                                                </div>
                                                                <div style="position:relative;height:10px;background:var(--border);border-radius:4px;overflow:hidden">
                                                                    <div style=format!("height:100%;width:{pct:.1}%;background:{bar_color}")></div>
                                                                    <div title="Target RS 85%" style="position:absolute;top:0;bottom:0;left:85%;width:2px;background:var(--text)"></div>
                                                                </div>
                                                            </div>
                                                        }
                                                    }).collect_view()}

                                                    <h4 style="margin:8px 0 0;font-size:13.5px">"Tren LOS & Kepatuhan Antar Episode"</h4>
                                                    <div style="display:flex;flex-direction:column;gap:6px">
                                                        {tr.into_iter().map(|e| view! {
                                                            <div class="card" style="padding:8px 12px;display:flex;justify-content:space-between;font-size:12.5px">
                                                                <span>{format!("{} — {}", e.event_date.unwrap_or_else(|| "—".to_string()), e.room_name)}</span>
                                                                <span class="tabular-nums">{format!("LOS {} · Mutu {}", fmt_days(e.los_days), fmt_pct(e.compliance_pct))}</span>
                                                            </div>
                                                        }).collect_view()}
                                                    </div>
                                                </div>
                                            }.into_any()
                                        }
                                        "ikp" => {
                                            let ikps = det.ikp_history.clone();
                                            if ikps.is_empty() {
                                                view! {
                                                    <div class="card" style="padding:20px;text-align:center;color:var(--ok)">
                                                        "Aman — Tidak ada laporan Insiden Keselamatan Pasien (IKP) tercatat untuk pasien ini."
                                                    </div>
                                                }.into_any()
                                            } else {
                                                view! {
                                                    <div style="display:flex;flex-direction:column;gap:10px">
                                                        {ikps.into_iter().map(|i| view! {
                                                            <div class="card" style="padding:12px;border-left:3px solid var(--danger);display:flex;flex-direction:column;gap:4px">
                                                                <div style="display:flex;justify-content:space-between;font-size:13px">
                                                                    <strong>{format!("{} · {}", i.code, i.category)}</strong>
                                                                    <span class="tabular-nums" style="color:var(--muted)">{i.incident_date.unwrap_or_else(|| "—".to_string())}</span>
                                                                </div>
                                                                <div style="font-size:12px;color:var(--muted)">{format!("Grading: {} · Ruangan: {}", i.risk_grading, i.room_name)}</div>
                                                                <p style="margin:4px 0 0;font-size:12.5px">{i.chronology}</p>
                                                                {(!i.follow_up.is_empty()).then(|| view! {
                                                                    <p style="margin:2px 0 0;font-size:12px;color:var(--muted)">{format!("Tindak lanjut: {}", i.follow_up)}</p>
                                                                })}
                                                            </div>
                                                        }).collect_view()}
                                                    </div>
                                                }.into_any()
                                            }
                                        }
                                        "visite" => {
                                            let logs = det.visite_logs.clone();
                                            view! {
                                                <div style="display:flex;flex-direction:column;gap:12px">
                                                    <div style="display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:8px">
                                                        <div class="card" style="padding:10px">
                                                            <div style="font-size:11.5px;color:var(--muted)">"Kepatuhan Visite"</div>
                                                            <div class="tabular-nums" style="font-size:16px;font-weight:700">{fmt_pct(det.visite_pct)}</div>
                                                        </div>
                                                        <div class="card" style="padding:10px">
                                                            <div style="font-size:11.5px;color:var(--muted)">"Tepat Waktu (≤14.00)"</div>
                                                            <div class="tabular-nums" style="font-size:16px;font-weight:700;color:var(--ok)">{det.visite_on_time}</div>
                                                        </div>
                                                        <div class="card" style="padding:10px">
                                                            <div style="font-size:11.5px;color:var(--muted)">"Terlambat (>14.00)"</div>
                                                            <div class="tabular-nums" style="font-size:16px;font-weight:700;color:var(--warn)">{det.visite_late}</div>
                                                        </div>
                                                    </div>
                                                    <div style="font-size:12px;color:var(--muted)">
                                                        "Catatan PMKP: Visite >14.00 WIB adalah deviasi indikator mutu (INM), bukan laporan IKP."
                                                    </div>
                                                    {if logs.is_empty() {
                                                        view! { <p style="color:var(--muted);font-size:13px">"Belum ada log jam visite tercatat."</p> }.into_any()
                                                    } else {
                                                        view! {
                                                            <table style="width:100%;border-collapse:collapse;font-size:12.5px">
                                                                <thead>
                                                                    <tr style="border-bottom:1px solid var(--border);text-align:left;color:var(--muted)">
                                                                        <th style="padding:6px">"Tanggal"</th>
                                                                        <th style="padding:6px">"Ruangan"</th>
                                                                        <th style="padding:6px">"DPJP"</th>
                                                                        <th style="padding:6px">"Jam"</th>
                                                                        <th style="padding:6px">"Status"</th>
                                                                    </tr>
                                                                </thead>
                                                                <tbody>
                                                                    {logs.into_iter().map(|l| view! {
                                                                        <tr style="border-bottom:1px solid var(--border)">
                                                                            <td class="tabular-nums" style="padding:6px">{l.date.unwrap_or_else(|| "—".to_string())}</td>
                                                                            <td style="padding:6px">{l.room_name}</td>
                                                                            <td style="padding:6px">{l.dpjp.unwrap_or_else(|| "—".to_string())}</td>
                                                                            <td class="tabular-nums" style="padding:6px">{l.visite_time.unwrap_or_else(|| "—".to_string())}</td>
                                                                            <td style="padding:6px">
                                                                                {match l.on_time {
                                                                                    Some(true) => "Tepat Waktu",
                                                                                    Some(false) => "Deviasi (>14.00)",
                                                                                    None => "—",
                                                                                }}
                                                                            </td>
                                                                        </tr>
                                                                    }).collect_view()}
                                                                </tbody>
                                                            </table>
                                                        }.into_any()
                                                    }}
                                                </div>
                                            }.into_any()
                                        }
                                        _ => {
                                            let tl = det.timeline.clone();
                                            view! {
                                                <div style="display:flex;flex-direction:column;gap:10px">
                                                    {tl.into_iter().map(|ev| {
                                                        let dot_col = match ev.status_color.as_str() {
                                                            "red" => "var(--danger)",
                                                            "yellow" => "var(--warn)",
                                                            _ => "var(--ok)",
                                                        };
                                                        view! {
                                                            <div class="card" style="padding:10px 12px;display:flex;gap:10px;align-items:flex-start">
                                                                <span style=format!("width:10px;height:10px;border-radius:50%;background:{dot_col};margin-top:5px;flex-shrink:0")></span>
                                                                <div style="flex:1;min-width:0">
                                                                    <div style="display:flex;justify-content:space-between;gap:8px;font-size:12.5px">
                                                                        <strong>{ev.room_name}</strong>
                                                                        <span class="tabular-nums" style="color:var(--muted)">{ev.event_date.unwrap_or_else(|| "—".to_string())}</span>
                                                                    </div>
                                                                    <div style="font-size:13px;color:var(--text)">{ev.title}</div>
                                                                    {(!ev.subtitle.is_empty()).then(|| view! {
                                                                        <div style="font-size:12px;color:var(--muted)">{ev.subtitle}</div>
                                                                    })}
                                                                </div>
                                                            </div>
                                                        }
                                                    }).collect_view()}
                                                </div>
                                            }.into_any()
                                        }
                                    }}
                                </div>
                            }.into_any()
                        }}
                    </aside>
                </div>
            </Show>
        </div>
    }
    .into_any()
}
