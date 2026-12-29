use gloo_net::http::Request;
use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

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
struct SharedIndicator {
    canonical_code: String,
    title: String,
    unit_count: i64,
    tipe_nilai: String,
    arah_target: String,
    satuan: String,
    target_value: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct CrossUnitKpi {
    hospital_value: Option<f64>,
    highest_unit: Option<String>,
    highest_value: Option<f64>,
    lowest_unit: Option<String>,
    lowest_value: Option<f64>,
    below_target_count: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct CrossUnitRow {
    room_name: String,
    numerator: i64,
    denominator: i64,
    achievement: Option<f64>,
    target_value: Option<f64>,
    meets_target: Option<bool>,
    delta: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct CrossUnitResponse {
    indicators: Vec<SharedIndicator>,
    selected: Option<SharedIndicator>,
    kpi: CrossUnitKpi,
    units: Vec<CrossUnitRow>,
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

fn parse_indicator(x: &Value) -> SharedIndicator {
    SharedIndicator {
        canonical_code: j_str(x, "canonical_code"),
        title: j_str(x, "title"),
        unit_count: j_i64(x, "unit_count"),
        tipe_nilai: j_str(x, "tipe_nilai"),
        arah_target: j_str(x, "arah_target"),
        satuan: j_str(x, "satuan"),
        target_value: j_opt_f64(x, "target_value"),
    }
}

fn parse_response(v: &Value) -> CrossUnitResponse {
    let indicators = v
        .get("indicators")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(parse_indicator).collect())
        .unwrap_or_default();
    let selected = v.get("selected").filter(|x| x.is_object()).map(parse_indicator);
    let k = v.get("kpi").unwrap_or(&Value::Null);
    let kpi = CrossUnitKpi {
        hospital_value: j_opt_f64(k, "hospital_value"),
        highest_unit: j_opt_str(k, "highest_unit"),
        highest_value: j_opt_f64(k, "highest_value"),
        lowest_unit: j_opt_str(k, "lowest_unit"),
        lowest_value: j_opt_f64(k, "lowest_value"),
        below_target_count: j_i64(k, "below_target_count"),
    };
    let units = v
        .get("units")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|r| CrossUnitRow {
                    room_name: j_str(r, "room_name"),
                    numerator: j_i64(r, "numerator"),
                    denominator: j_i64(r, "denominator"),
                    achievement: j_opt_f64(r, "achievement"),
                    target_value: j_opt_f64(r, "target_value"),
                    meets_target: r.get("meets_target").and_then(Value::as_bool),
                    delta: j_opt_f64(r, "delta"),
                })
                .collect()
        })
        .unwrap_or_default();

    CrossUnitResponse {
        indicators,
        selected,
        kpi,
        units,
    }
}

fn fmt_val(v: Option<f64>, satuan: &str) -> String {
    match v {
        Some(x) if satuan == "%" => format!("{x:.1}%"),
        Some(x) if satuan.is_empty() => format!("{x:.1}"),
        Some(x) => format!("{x:.1} {satuan}"),
        None => "—".to_string(),
    }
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

#[component]
pub fn QualityCrossUnitView(
    selected_year: ReadSignal<String>,
    api_origin: String,
    user_token: String,
) -> impl IntoView {
    let (month, set_month) = signal(Option::<i32>::None);
    let (selected_code, set_selected_code) = signal(String::new());
    let (search_ind, set_search_ind) = signal(String::new());
    let (loading, set_loading) = signal(false);
    let (error_msg, set_error_msg) = signal(Option::<String>::None);
    let (data, set_data) = signal(Option::<CrossUnitResponse>::None);

    let origin_eff = api_origin.clone();
    let token_eff = user_token.clone();
    Effect::new(move |_| {
        let year_val = selected_year.get().parse::<i32>().unwrap_or(2026);
        let m = month.get();
        let code = selected_code.get();
        let origin = origin_eff.clone();
        let token = token_eff.clone();
        if token.trim().is_empty() {
            return;
        }
        set_loading.set(true);
        set_error_msg.set(None);
        spawn_local(async move {
            let url = format!("{}/api/v1/quality/cross-unit-comparison", origin.trim_end_matches('/'));
            let payload = json!({
                "profile_year": year_val,
                "month": m,
                "canonical_code": code,
            });
            let res = Request::post(&url)
                .header("Authorization", &format!("Bearer {token}"))
                .header("Content-Type", "application/json")
                .body(payload.to_string());
            match res {
                Ok(req) => match req.send().await {
                    Ok(resp) if (200..300).contains(&resp.status()) => match resp.text().await {
                        Ok(txt) => match serde_json::from_str::<Value>(&txt) {
                            Ok(v) => set_data.set(Some(parse_response(&v))),
                            Err(e) => set_error_msg.set(Some(format!("JSON tidak valid: {e}"))),
                        },
                        Err(e) => set_error_msg.set(Some(format!("Gagal membaca respons: {e}"))),
                    },
                    Ok(resp) => set_error_msg.set(Some(format!("Server mengembalikan status {}.", resp.status()))),
                    Err(e) => set_error_msg.set(Some(format!("Gagal menghubungi server: {e}"))),
                },
                Err(e) => set_error_msg.set(Some(format!("Gagal menyusun permintaan: {e}"))),
            }
            set_loading.set(false);
        });
    });

    view! {
        <div id="quality-cross-unit" style="display:flex;flex-direction:column;gap:14px">
            <section class="card" style="padding:14px 16px;display:flex;flex-direction:column;gap:10px">
                <div style="display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:10px">
                    <div>
                        <h3 style="margin:0;font-size:15px">"Komparasi Lintas Unit (Deteksi Otomatis ≥2 Unit)"</h3>
                        <p style="margin:2px 0 0;font-size:12.5px;color:var(--muted)">
                            "Semua indikator yang dikerjakan oleh lebih dari 1 unit tampil otomatis berdasarkan kode kanonik."
                        </p>
                    </div>
                    <div style="display:flex;gap:8px;align-items:center">
                        <input
                            type="search"
                            placeholder="Cari indikator bersama..."
                            aria-label="Cari indikator lintas unit"
                            style="padding:6px 10px;border:1px solid var(--border);border-radius:8px;background:var(--field);color:var(--text);font:inherit;font-size:13px"
                            prop:value=move || search_ind.get()
                            on:input=move |ev| set_search_ind.set(input_value(ev))
                        />
                        <select
                            aria-label="Filter bulan komparasi"
                            style="padding:6px 10px;border:1px solid var(--border);border-radius:8px;background:var(--field);color:var(--text);font:inherit;font-size:13px"
                            on:change=move |ev| set_month.set(select_value(ev).parse::<i32>().ok())
                        >
                            <option value="">"Semua Bulan"</option>
                            {MONTHS_ID.into_iter().map(|(m, label)| view! {
                                <option value=m.to_string()>{label}</option>
                            }).collect_view()}
                        </select>
                    </div>
                </div>

                // Shared Indicator Picker
                {move || {
                    let Some(resp) = data.get() else {
                        return view! { <div style="font-size:13px;color:var(--muted)">"Mendeteksi indikator lintas unit..."</div> }.into_any();
                    };
                    let q = search_ind.get().to_lowercase();
                    let active_code = resp.selected.as_ref().map(|s| s.canonical_code.clone()).unwrap_or_default();
                    let filtered: Vec<SharedIndicator> = resp
                        .indicators
                        .into_iter()
                        .filter(|i| q.is_empty() || i.title.to_lowercase().contains(&q) || i.canonical_code.to_lowercase().contains(&q))
                        .collect();

                    if filtered.is_empty() {
                        return view! { <p style="margin:0;font-size:13px;color:var(--muted)">"Belum ada indikator lintas unit yang cocok."</p> }.into_any();
                    }

                    view! {
                        <div style="display:flex;flex-wrap:wrap;gap:6px">
                            {filtered.into_iter().map(|ind| {
                                let code = ind.canonical_code.clone();
                                let is_active = code == active_code;
                                let label = format!("{} · {} Unit", ind.title, ind.unit_count);
                                view! {
                                    <button
                                        type="button"
                                        class=if is_active { "btn primary" } else { "btn" }
                                        style="font-size:12px;padding:5px 10px"
                                        on:click=move |_| set_selected_code.set(code.clone())
                                    >
                                        {label}
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }}
            </section>

            {move || {
                if let Some(err) = error_msg.get() {
                    return view! { <section class="card" style="padding:16px">{err}</section> }.into_any();
                }
                if loading.get() && data.get().is_none() {
                    return view! { <section class="card" style="padding:16px;color:var(--muted)">"Memuat analisis lintas unit..."</section> }.into_any();
                }
                let Some(resp) = data.get() else {
                    return view! { <div></div> }.into_any();
                };
                let Some(sel) = resp.selected else {
                    return view! { <section class="card" style="padding:16px;color:var(--muted)">"Pilih indikator bersama untuk melihat perbandingan antar unit."</section> }.into_any();
                };
                let satuan = sel.satuan.clone();
                let arah = sel.arah_target.clone();
                let is_monitoring = arah == "monitoring";
                let max_val = resp
                    .units
                    .iter()
                    .filter_map(|u| u.achievement)
                    .fold(100.0_f64, f64::max)
                    .max(1.0);

                view! {
                    <div class="aureka-kpi-strip" role="region" aria-label="Ringkasan Komparasi Lintas Unit">
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">{if sel.tipe_nilai == "jumlah" { "Total RS" } else { "Rerata RS" }}</span>
                            <span class="aureka-kpi-value tabular-nums">{fmt_val(resp.kpi.hospital_value, &satuan)}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Unit Tertinggi"</span>
                            <span class="aureka-kpi-value tabular-nums">{fmt_val(resp.kpi.highest_value, &satuan)}</span>
                            <span style="font-size:11.5px;color:var(--muted)">{resp.kpi.highest_unit.unwrap_or_else(|| "—".to_string())}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Unit Terendah"</span>
                            <span class="aureka-kpi-value tabular-nums">{fmt_val(resp.kpi.lowest_value, &satuan)}</span>
                            <span style="font-size:11.5px;color:var(--muted)">{resp.kpi.lowest_unit.unwrap_or_else(|| "—".to_string())}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">{if is_monitoring { "Mode Monitoring" } else { "Unit Belum Capai Target" }}</span>
                            <span class="aureka-kpi-value tabular-nums">{resp.kpi.below_target_count}</span>
                        </div>
                    </div>

                    <section class="card" style="padding:16px;display:flex;flex-direction:column;gap:12px">
                        <h4 style="margin:0;font-size:14px">{format!("Ranking Unit — {}", sel.title)}</h4>
                        <div style="display:flex;flex-direction:column;gap:8px">
                            {resp.units.iter().map(|u| {
                                let val = u.achievement.unwrap_or(0.0);
                                let width_pct = if satuan == "%" { val.clamp(0.0, 100.0) } else { ((val / max_val) * 100.0).clamp(0.0, 100.0) };
                                let bar_col = match u.meets_target {
                                    Some(true) => "var(--ok)",
                                    Some(false) => "var(--danger)",
                                    None => "var(--accent)",
                                };
                                let target_pos = sel.target_value.filter(|_| !is_monitoring && satuan == "%").map(|t| t.clamp(0.0, 100.0));
                                view! {
                                    <div style="display:flex;flex-direction:column;gap:3px">
                                        <div style="display:flex;justify-content:space-between;font-size:12.5px">
                                            <span>{u.room_name.clone()}</span>
                                            <span class="tabular-nums" style="font-weight:600">{fmt_val(u.achievement, &satuan)}</span>
                                        </div>
                                        <div style="position:relative;height:10px;background:var(--border);border-radius:4px;overflow:hidden">
                                            <div style=format!("height:100%;width:{width_pct:.1}%;background:{bar_col}")></div>
                                            {target_pos.map(|tp| view! {
                                                <div title="Target RS" style=format!("position:absolute;top:0;bottom:0;left:{tp:.1}%;width:2px;background:var(--text)")></div>
                                            })}
                                        </div>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    </section>

                    <section class="card" style="padding:16px;overflow-x:auto">
                        <table style="width:100%;border-collapse:collapse;font-size:13px">
                            <thead>
                                <tr style="border-bottom:1px solid var(--border);text-align:left;color:var(--muted)">
                                    <th style="padding:8px">"Nama Unit"</th>
                                    <th style="padding:8px;text-align:right">"Numerator / Volume"</th>
                                    <th style="padding:8px;text-align:right">"Denominator"</th>
                                    <th style="padding:8px;text-align:right">"Capaian"</th>
                                    <th style="padding:8px">"Status Target"</th>
                                    <th style="padding:8px;text-align:right">"Tren vs Bln Lalu"</th>
                                </tr>
                            </thead>
                            <tbody>
                                {resp.units.into_iter().map(|u| {
                                    let status_txt = match u.meets_target {
                                        Some(true) => "Tercapai",
                                        Some(false) => "Belum Tercapai",
                                        None => "Monitoring",
                                    };
                                    let delta_txt = match u.delta {
                                        Some(d) if d > 0.0 => format!("+{d:.1}"),
                                        Some(d) => format!("{d:.1}"),
                                        None => "—".to_string(),
                                    };
                                    view! {
                                        <tr style="border-bottom:1px solid var(--border)">
                                            <td style="padding:8px;font-weight:500">{u.room_name}</td>
                                            <td class="tabular-nums" style="padding:8px;text-align:right">{u.numerator}</td>
                                            <td class="tabular-nums" style="padding:8px;text-align:right">{u.denominator}</td>
                                            <td class="tabular-nums" style="padding:8px;text-align:right;font-weight:600">{fmt_val(u.achievement, &satuan)}</td>
                                            <td style="padding:8px">{status_txt}</td>
                                            <td class="tabular-nums" style="padding:8px;text-align:right;color:var(--muted)">{delta_txt}</td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                    </section>
                }.into_any()
            }}
        </div>
    }
}
