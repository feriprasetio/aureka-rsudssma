use crate::connected_api::api_post;
use crate::doc_generator::download_csv;
use aureka_engine::icd10_deterministic::RawDiagnosisInput;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};

const MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

#[derive(Clone, Debug, Default)]
pub struct LosInput {
    pub count: i64,
    pub mean: Option<f64>,
    pub median: Option<f64>,
    pub p25: Option<f64>,
    pub p75: Option<f64>,
    pub bands: Vec<(String, i64)>,
    pub icd10_rows: Vec<RawDiagnosisInput>,
}

#[derive(Clone, Debug, Default)]
pub struct ReadmisiInput {
    pub eligible_episodes: i64,
    pub repeat_30d: i64,
    pub rate_pct: Option<f64>,
    pub same_day_or_overlap: i64,
    pub icd10_rows: Vec<RawDiagnosisInput>,
}

#[derive(Clone, Debug, Default)]
pub struct DischargeInput {
    pub raw_statuses: Vec<(String, i64)>,
    pub total_episodes: i64,
}

#[component]
pub fn LosAnalyticsPanel(
    api_origin: String,
    auth_token: String,
    year: ReadSignal<i32>,
    room_id: ReadSignal<Option<i64>>,
    month: ReadSignal<Option<i32>>,
    reload_tick: ReadSignal<u32>,
    input: LosInput,
) -> impl IntoView {
    let (cohort, set_cohort) = signal("ALL".to_string());
    let (table_tab, set_table_tab) = signal("ward".to_string());
    let (show_prefs, set_show_prefs) = signal(false);
    let (rpc_data, set_rpc_data) = signal(Option::<Value>::None);
    let (rpc_err, set_rpc_err) = signal(Option::<String>::None);
    let (loading, set_loading) = signal(false);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);
    let fallback_sv = StoredValue::new(input);

    Effect::new(move |_| {
        let y = year.get();
        let r = room_id.get();
        let m = month.get();
        let c = cohort.get();
        let _rt = reload_tick.get();
        let o = origin_sv.get_value();
        let t = token_sv.get_value();
        if t.trim().is_empty() {
            return;
        }
        set_loading.set(true);
        set_rpc_err.set(None);
        spawn_local(async move {
            let payload = json!({
                "profile_year": y,
                "room_id": r,
                "month": m,
                "cohort": c
            });
            match api_post(&o, &t, "/api/v1/patients/pola-perawatan/los", payload).await {
                Ok(v) if v["status"].as_i64() == Some(200) => {
                    set_rpc_data.set(Some(v));
                    set_rpc_err.set(None);
                }
                Ok(v) => {
                    let st = v["status"].as_i64().unwrap_or(500);
                    let msg = v["error"].as_str().unwrap_or("gagal memuat LOS");
                    set_rpc_err.set(Some(format!(
                        "Layanan LOS mengembalikan status {st}: {msg}"
                    )));
                }
                Err(e) => {
                    set_rpc_err.set(Some(format!("Gagal memuat analisis LOS: {e}")));
                }
            }
            set_loading.set(false);
        });
    });

    view! {
        <div style="display:flex;flex-direction:column;gap:14px">
            {move || rpc_err.get().map(|m| view! { <div class="chip">{m}</div> })}

            {move || {
                let d = rpc_data.get();
                if d.as_ref().and_then(|v| v["is_outpatient_unit"].as_bool()) == Some(true) {
                    return view! {
                        <div style="padding:14px;border:1px solid var(--border);border-radius:8px;font-size:13px;color:var(--muted)">
                            "LOS hanya berlaku untuk Rawat Inap. Pilih unit Rawat Inap atau Semua Unit untuk melihat analisis lama rawat."
                        </div>
                    }.into_any();
                }

                let fb = fallback_sv.get_value();
                let count = d.as_ref().and_then(|v| v["count"].as_u64()).map(|n| n as usize).unwrap_or(fb.count.max(0) as usize);
                let mean = d.as_ref().and_then(|v| v["mean"].as_f64()).or(fb.mean);
                let median = d.as_ref().and_then(|v| v["median"].as_f64()).or(fb.median);
                let p25 = d.as_ref().and_then(|v| v["p25"].as_f64()).or(fb.p25);
                let p75 = d.as_ref().and_then(|v| v["p75"].as_f64()).or(fb.p75);
                let patient_days = d.as_ref().and_then(|v| v["total_patient_days"].as_f64()).unwrap_or(0.0);
                let excess_days = d.as_ref().and_then(|v| v["excess_bed_days"].as_f64()).unwrap_or(0.0);
                let ls8 = d.as_ref().and_then(|v| v["long_stay_8"].as_u64()).unwrap_or(0);
                let prolonged_gt7 = d.as_ref().and_then(|v| v["prolonged_gt7"].as_u64()).unwrap_or(ls8);
                let ls14 = d.as_ref().and_then(|v| v["long_stay_14"].as_u64()).unwrap_or(0);

                let bands: Vec<(String, usize)> = d.as_ref()
                    .and_then(|v| v["bands"].as_array())
                    .map(|arr| arr.iter().map(|b| (
                        b["label"].as_str().unwrap_or("—").to_string(),
                        b["count"].as_u64().unwrap_or(0) as usize,
                    )).collect())
                    .unwrap_or_else(|| fb.bands.iter().map(|(l, c)| (l.clone(), (*c).max(0) as usize)).collect());
                let max_band = bands.iter().map(|(_, c)| *c).max().unwrap_or(1).max(1);

                let monthly: Vec<(usize, f64, usize)> = d.as_ref()
                    .and_then(|v| v["monthly_trend"].as_array())
                    .map(|arr| arr.iter().map(|m| (
                        m["month"].as_u64().unwrap_or(1) as usize,
                        m["alos"].as_f64().unwrap_or(0.0),
                        m["episodes"].as_u64().unwrap_or(0) as usize,
                    )).collect())
                    .unwrap_or_default();
                let spc_mean = d.as_ref().and_then(|v| v["spc"]["mean"].as_f64()).unwrap_or(0.0);
                let spc_ucl = d.as_ref().and_then(|v| v["spc"]["ucl"].as_f64()).unwrap_or(0.0);
                let spc_lcl = d.as_ref().and_then(|v| v["spc"]["lcl"].as_f64()).unwrap_or(0.0);
                let max_y = monthly.iter().map(|(_, a, _)| *a).fold(spc_ucl.max(1.0), f64::max);

                let by_ward = d.as_ref().and_then(|v| v["by_ward"].as_array()).cloned().unwrap_or_default();
                let by_icd = d.as_ref().and_then(|v| v["by_icd_smf"].as_array()).cloned().unwrap_or_default();

                view! {
                    <div style="display:flex;flex-direction:column;gap:14px">
                        <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;flex-wrap:wrap">
                            <div style="display:flex;gap:6px;flex-wrap:wrap">
                                <button type="button" class=move || if cohort.get() == "ALL" { "btn primary" } else { "btn" } on:click=move |_| set_cohort.set("ALL".to_string())>"Semua Episode"</button>
                                <button type="button" class=move || if cohort.get() == "SURVIVOR" { "btn primary" } else { "btn" } on:click=move |_| set_cohort.set("SURVIVOR".to_string())>"Pulang Hidup (Survivor)"</button>
                            </div>
                            <div style="position:relative">
                                <button type="button" class="btn" on:click=move |_| set_show_prefs.update(|v| *v = !*v)>"Preferensi Halaman ▾"</button>
                                {move || show_prefs.get().then(|| {
                                    let d_csv = rpc_data.get();
                                    view! {
                                        <div class="card" style="position:absolute;right:0;top:calc(100% + 6px);z-index:40;min-width:220px;padding:10px;display:flex;flex-direction:column;gap:8px">
                                            <button type="button" class="btn" style="text-align:left" on:click=move |_| {
                                                set_show_prefs.set(false);
                                                let rows: Vec<Vec<String>> = d_csv.as_ref()
                                                    .and_then(|v| v["by_ward"].as_array())
                                                    .map(|arr| arr.iter().map(|r| vec![
                                                        r["room_name"].as_str().unwrap_or("—").to_string(),
                                                        r["episodes"].as_i64().unwrap_or(0).to_string(),
                                                        format!("{:.1}", r["patient_days"].as_f64().unwrap_or(0.0)),
                                                        format!("{:.2}", r["alos"].as_f64().unwrap_or(0.0)),
                                                        format!("{:.1}", r["excess_days"].as_f64().unwrap_or(0.0)),
                                                    ]).collect())
                                                    .unwrap_or_default();
                                                download_csv("rekap_los_unit.csv", &["Ruang Rawat Inap", "Episode", "Patient-Days", "ALOS", "Excess Days"], &rows);
                                            }>"Ekspor Rekap LOS (CSV)"</button>
                                        </div>
                                    }
                                })}
                            </div>
                        </div>

                        <div style="display:grid;gap:12px;grid-template-columns:repeat(auto-fit,minmax(170px,1fr))">
                            <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                                <span style="font-size:11px;color:var(--muted)">"ALOS (Rata-rata)"</span>
                                <strong style="font-size:20px;line-height:1.2">{mean.map(|v| format!("{v:.2} hr")).unwrap_or_else(|| "—".to_string())}</strong>
                                <span style="font-size:11px;color:var(--muted)">{if loading.get() { "Memuat..." } else { "Episode rawat inap aktual" }}</span>
                            </div>
                            <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                                <span style="font-size:11px;color:var(--muted)">"Median (IQR)"</span>
                                <strong style="font-size:20px;line-height:1.2">{median.map(|v| format!("{v:.1} hr")).unwrap_or_else(|| "—".to_string())}</strong>
                                <span style="font-size:11px;color:var(--muted)">{format!("P25 {} · P75 {}", p25.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".to_string()), p75.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".to_string()))}</span>
                            </div>
                            <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                                <span style="font-size:11px;color:var(--muted)">"Total Patient-Days"</span>
                                <strong style="font-size:20px;line-height:1.2">{format!("{patient_days:.0}")}</strong>
                                <span style="font-size:11px;color:var(--muted)">{format!("{count} episode")}</span>
                            </div>
                            <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                                <span style="font-size:11px;color:var(--muted)">"Excess Bed Days"</span>
                                <strong style="font-size:20px;line-height:1.2">{format!("{excess_days:.0} hr")}</strong>
                                <span style="font-size:11px;color:var(--muted)">{format!(">7 hr (Prolonged): {prolonged_gt7} · ≥14 hr: {ls14}")}</span>
                            </div>
                        </div>

                        <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(320px,1fr));gap:14px">
                            <section class="card" style="padding:14px">
                                <h4 style="margin:0 0 10px">"Distribusi Lama Rawat"</h4>
                                <div style="display:flex;flex-direction:column;gap:8px">
                                    {bands.into_iter().map(|(lbl, cnt)| {
                                        let w = ((cnt as f64 / max_band as f64) * 100.0).min(100.0);
                                        view! {
                                            <div style="display:grid;grid-template-columns:125px 1fr 56px;gap:8px;align-items:center;font-size:12px">
                                                <span>{lbl}</span>
                                                <div style="height:10px;background:var(--border);border-radius:4px;overflow:hidden">
                                                    <div style=format!("height:100%;width:{w:.1}%;background:var(--accent)")></div>
                                                </div>
                                                <strong class="qlw-num">{cnt}</strong>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            </section>

                            <section class="card" style="padding:14px">
                                <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;flex-wrap:wrap;gap:4px">
                                    <h4 style="margin:0">"SPC Run Chart ALOS Bulanan"</h4>
                                    <span style="font-size:11px;color:var(--muted)">{format!("Mean {spc_mean:.2} · UCL {spc_ucl:.2} · LCL {spc_lcl:.2}")}</span>
                                </div>
                                {if monthly.iter().all(|(_, _, ep)| *ep == 0) {
                                    view! { <div style="padding:24px;text-align:center;color:var(--muted);font-size:12px">"Belum ada data tren bulanan pada filter aktif."</div> }.into_any()
                                } else {
                                    let pts: String = monthly.iter().enumerate().map(|(i, (_, alos, _))| {
                                        let x = 24.0 + (i as f64) * 32.0;
                                        let y = 120.0 - ((*alos / max_y) * 95.0);
                                        format!("{x:.1},{y:.1}")
                                    }).collect::<Vec<_>>().join(" ");
                                    let mean_y = 120.0 - ((spc_mean / max_y) * 95.0);
                                    let ucl_y = 120.0 - ((spc_ucl / max_y) * 95.0);
                                    view! {
                                        <svg viewBox="0 0 410 148" style="width:100%;height:160px;display:block">
                                            <line x1="20" y1=format!("{ucl_y:.1}") x2="390" y2=format!("{ucl_y:.1}") stroke="var(--danger, #c53030)" stroke-dasharray="4 3" stroke-width="1" />
                                            <line x1="20" y1=format!("{mean_y:.1}") x2="390" y2=format!("{mean_y:.1}") stroke="var(--accent)" stroke-dasharray="3 3" stroke-width="1" />
                                            <polyline fill="none" stroke="var(--accent)" stroke-width="2" points=pts />
                                            {monthly.into_iter().enumerate().map(|(i, (m, alos, ep))| {
                                                let x = 24.0 + (i as f64) * 32.0;
                                                let y = 120.0 - ((alos / max_y) * 95.0);
                                                let mlbl = MONTHS_SHORT.get(m.saturating_sub(1)).copied().unwrap_or("—");
                                                view! {
                                                    <g>
                                                        <circle cx=format!("{x:.1}") cy=format!("{y:.1}") r="3.5" fill="var(--accent)">
                                                            <title>{format!("{mlbl}: ALOS {alos:.2} hr ({ep} ep)")}</title>
                                                        </circle>
                                                        <text x=format!("{x:.1}") y="140" text-anchor="middle" font-size="9" fill="var(--muted)">{mlbl}</text>
                                                    </g>
                                                }
                                            }).collect_view()}
                                        </svg>
                                    }.into_any()
                                }}
                            </section>
                        </div>

                        <div style="display:flex;gap:6px;flex-wrap:wrap">
                            <button type="button" class=move || if table_tab.get() == "ward" { "btn primary" } else { "btn" } on:click=move |_| set_table_tab.set("ward".to_string())>"Per Ruang Rawat Inap"</button>
                            <button type="button" class=move || if table_tab.get() == "icd" { "btn primary" } else { "btn" } on:click=move |_| set_table_tab.set("icd".to_string())>"Per ICD-10 & SMF"</button>
                        </div>

                        {move || if table_tab.get() == "ward" {
                            let rows = by_ward.clone();
                            view! {
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead>
                                            <tr>
                                                <th>"Ruang Rawat Inap"</th>
                                                <th class="qlw-num">"Episode"</th>
                                                <th class="qlw-num">"Patient-Days"</th>
                                                <th class="qlw-num">"ALOS"</th>
                                                <th class="qlw-num">"Median"</th>
                                                <th class="qlw-num">"Excess Days"</th>
                                                <th class="qlw-num">"Long-Stay >7 hr"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {if rows.is_empty() {
                                                view! { <tr><td colspan="7" style="text-align:center;color:var(--muted)">"Belum ada data ruang rawat inap."</td></tr> }.into_any()
                                            } else {
                                                rows.into_iter().map(|r| view! {
                                                    <tr>
                                                        <td><strong>{r["room_name"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                        <td class="qlw-num">{r["episodes"].as_i64().unwrap_or(0)}</td>
                                                        <td class="qlw-num">{format!("{:.1}", r["patient_days"].as_f64().unwrap_or(0.0))}</td>
                                                        <td class="qlw-num">{format!("{:.2}", r["alos"].as_f64().unwrap_or(0.0))}</td>
                                                        <td class="qlw-num">{format!("{:.1}", r["median_los"].as_f64().unwrap_or(0.0))}</td>
                                                        <td class="qlw-num">{format!("{:.1}", r["excess_days"].as_f64().unwrap_or(0.0))}</td>
                                                        <td class="qlw-num">{r["long_stay_8"].as_i64().unwrap_or(0)}</td>
                                                    </tr>
                                                }).collect_view().into_any()
                                            }}
                                        </tbody>
                                    </table>
                                </div>
                            }.into_any()
                        } else {
                            let rows = by_icd.clone();
                            view! {
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead>
                                            <tr>
                                                <th>"ICD-10"</th>
                                                <th>"Diagnosa"</th>
                                                <th>"SMF"</th>
                                                <th class="qlw-num">"Episode"</th>
                                                <th class="qlw-num">"Patient-Days"</th>
                                                <th class="qlw-num">"ALOS"</th>
                                                <th class="qlw-num">"Excess Days"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {if rows.is_empty() {
                                                view! { <tr><td colspan="7" style="text-align:center;color:var(--muted)">"Belum ada data ICD-10 & SMF."</td></tr> }.into_any()
                                            } else {
                                                rows.into_iter().map(|r| view! {
                                                    <tr>
                                                        <td><strong>{r["icd10_code"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                        <td>{r["diagnosis_name"].as_str().unwrap_or("—").to_string()}</td>
                                                        <td>{r["smf"].as_str().unwrap_or("—").to_string()}</td>
                                                        <td class="qlw-num">{r["episodes"].as_i64().unwrap_or(0)}</td>
                                                        <td class="qlw-num">{format!("{:.1}", r["patient_days"].as_f64().unwrap_or(0.0))}</td>
                                                        <td class="qlw-num">{format!("{:.2}", r["alos"].as_f64().unwrap_or(0.0))}</td>
                                                        <td class="qlw-num">{format!("{:.1}", r["excess_days"].as_f64().unwrap_or(0.0))}</td>
                                                    </tr>
                                                }).collect_view().into_any()
                                            }}
                                        </tbody>
                                    </table>
                                </div>
                            }.into_any()
                        }}
                    </div>
                }.into_any()
            }}
        </div>
    }
}

#[component]
pub fn ReadmisiAnalyticsPanel(
    api_origin: String,
    auth_token: String,
    year: ReadSignal<i32>,
    room_id: ReadSignal<Option<i64>>,
    month: ReadSignal<Option<i32>>,
    reload_tick: ReadSignal<u32>,
    input: ReadmisiInput,
) -> impl IntoView {
    let (mode, set_mode) = signal("UNPLANNED".to_string());
    let (sub_view, set_sub_view) = signal("summary".to_string());
    let (rpc_data, set_rpc_data) = signal(Option::<Value>::None);
    let (rpc_err, set_rpc_err) = signal(Option::<String>::None);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);
    let fb_sv = StoredValue::new(input);

    Effect::new(move |_| {
        let y = year.get();
        let r = room_id.get();
        let m = month.get();
        let md = mode.get();
        let _rt = reload_tick.get();
        let o = origin_sv.get_value();
        let t = token_sv.get_value();
        if t.trim().is_empty() {
            return;
        }
        set_rpc_err.set(None);
        spawn_local(async move {
            let payload = json!({
                "profile_year": y,
                "room_id": r,
                "month": m,
                "mode": md
            });
            match api_post(&o, &t, "/api/v1/patients/pola-perawatan/readmisi", payload).await {
                Ok(v) if v["status"].as_i64() == Some(200) => {
                    set_rpc_data.set(Some(v));
                    set_rpc_err.set(None);
                }
                Ok(v) => {
                    let st = v["status"].as_i64().unwrap_or(500);
                    let msg = v["error"].as_str().unwrap_or("gagal memuat readmisi");
                    set_rpc_err.set(Some(format!(
                        "Layanan readmisi mengembalikan status {st}: {msg}"
                    )));
                }
                Err(e) => {
                    set_rpc_err.set(Some(format!("Gagal memuat analisis readmisi: {e}")));
                }
            }
        });
    });

    view! {
        <div style="display:flex;flex-direction:column;gap:14px">
            {move || rpc_err.get().map(|m| view! { <div class="chip">{m}</div> })}

            <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;flex-wrap:wrap">
                <div style="display:flex;gap:6px;flex-wrap:wrap">
                    <button type="button" class=move || if mode.get() == "UNPLANNED" { "btn primary" } else { "btn" } on:click=move |_| set_mode.set("UNPLANNED".to_string())>"Tidak Terencana (Unplanned)"</button>
                    <button type="button" class=move || if mode.get() == "ALL" { "btn primary" } else { "btn" } on:click=move |_| set_mode.set("ALL".to_string())>"Semua Readmisi"</button>
                </div>
                <div style="display:flex;gap:6px;flex-wrap:wrap">
                    <button type="button" class=move || if sub_view.get() == "summary" { "btn primary" } else { "btn" } on:click=move |_| set_sub_view.set("summary".to_string())>"Ringkasan & ICD-10"</button>
                    <button type="button" class=move || if sub_view.get() == "audit" { "btn primary" } else { "btn" } on:click=move |_| set_sub_view.set("audit".to_string())>"Log Audit Kasus"</button>
                    <button type="button" class=move || if sub_view.get() == "mpp" { "btn primary" } else { "btn" } on:click=move |_| set_sub_view.set("mpp".to_string())>"Pasien Berulang ≥3× (MPP)"</button>
                </div>
            </div>

            {move || {
                let d = rpc_data.get();
                let fb = fb_sv.get_value();
                let eligible = d.as_ref().and_then(|v| v["eligible_episodes"].as_u64()).unwrap_or(fb.eligible_episodes as u64);
                let rep30 = d.as_ref().and_then(|v| v["repeat_30d"].as_u64()).unwrap_or(fb.repeat_30d as u64);
                let rate = d.as_ref().and_then(|v| v["rate_pct"].as_f64()).or(fb.rate_pct).unwrap_or(0.0);
                let early7 = d.as_ref().and_then(|v| v["early_7d"].as_u64()).unwrap_or(0);
                let same_icd = d.as_ref().and_then(|v| v["same_icd10_count"].as_u64()).unwrap_or(0);
                let freq = d.as_ref().and_then(|v| v["frequent_flyers_count"].as_u64()).unwrap_or(0);
                let zones = d.as_ref().and_then(|v| v["staar_zones"].as_array()).cloned().unwrap_or_default();
                let max_z = zones.iter().map(|z| z["count"].as_u64().unwrap_or(0)).max().unwrap_or(1).max(1);
                let by_unit = d.as_ref().and_then(|v| v["by_unit"].as_array()).cloned().unwrap_or_default();
                let top_causes = d.as_ref().and_then(|v| v["top_causes"].as_array()).cloned().unwrap_or_default();
                let audit_log = d.as_ref().and_then(|v| v["audit_log"].as_array()).cloned().unwrap_or_default();
                let mpp_list = d.as_ref().and_then(|v| v["mpp_list"].as_array()).cloned().unwrap_or_default();

                view! {
                    <div style="display:grid;gap:12px;grid-template-columns:repeat(auto-fit,minmax(170px,1fr))">
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                            <span style="font-size:11px;color:var(--muted)">"Tingkat Readmisi <30 Hr"</span>
                            <strong style="font-size:20px;line-height:1.2">{format!("{rate:.2}%")}</strong>
                            <span style="font-size:11px;color:var(--muted)">{format!("{rep30} dari {eligible} episode")}</span>
                        </div>
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                            <span style="font-size:11px;color:var(--muted)">"Readmisi Dini (1–7 Hr)"</span>
                            <strong style="font-size:20px;line-height:1.2">{early7}</strong>
                            <span style="font-size:11px;color:var(--muted)">"Aktual dari pasangan episode"</span>
                        </div>
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                            <span style="font-size:11px;color:var(--muted)">"Diagnosa / ICD-10 Sama"</span>
                            <strong style="font-size:20px;line-height:1.2">{same_icd}</strong>
                            <span style="font-size:11px;color:var(--muted)">"Kembali dengan diagnosa identik"</span>
                        </div>
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                            <span style="font-size:11px;color:var(--muted)">"Pasien Berulang ≥3×"</span>
                            <strong style="font-size:20px;line-height:1.2">{freq}</strong>
                            <span style="font-size:11px;color:var(--muted)">"Kandidat intervensi MPP"</span>
                        </div>
                    </div>

                    {move || match sub_view.get().as_str() {
                        "summary" => {
                            let z_view = zones.clone();
                            let u_view = by_unit.clone();
                            let c_view = top_causes.clone();
                            view! {
                                <div style="display:flex;flex-direction:column;gap:14px">
                                    <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(280px,1fr));gap:14px">
                                        <section class="card" style="padding:14px">
                                            <h4 style="margin:0 0 10px">"Distribusi Zona STAAR (Aktual)"</h4>
                                            <div style="display:flex;flex-direction:column;gap:8px">
                                                {z_view.into_iter().map(|z| {
                                                    let lbl = z["label"].as_str().unwrap_or("—").to_string();
                                                    let cnt = z["count"].as_u64().unwrap_or(0);
                                                    let w = ((cnt as f64 / max_z as f64) * 100.0).min(100.0);
                                                    view! {
                                                        <div style="display:grid;grid-template-columns:80px 1fr 48px;gap:8px;align-items:center;font-size:12px">
                                                            <span>{lbl}</span>
                                                            <div style="height:10px;background:var(--border);border-radius:4px;overflow:hidden">
                                                                <div style=format!("height:100%;width:{w:.1}%;background:var(--accent)")></div>
                                                            </div>
                                                            <strong class="qlw-num">{cnt}</strong>
                                                        </div>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        </section>

                                        <section class="card" style="padding:14px">
                                            <h4 style="margin:0 0 10px">"Ruangan dengan Readmisi Tertinggi"</h4>
                                            <div class="qlw-table-wrap">
                                                <table class="qlw-table">
                                                    <thead><tr><th>"Unit"</th><th class="qlw-num">"Kasus"</th><th class="qlw-num">"Eligible"</th><th class="qlw-num">"Rasio"</th></tr></thead>
                                                    <tbody>
                                                        {if u_view.is_empty() {
                                                            view! { <tr><td colspan="4" style="text-align:center;color:var(--muted)">"Belum ada data readmisi per ruangan."</td></tr> }.into_any()
                                                        } else {
                                                            u_view.into_iter().map(|u| view! {
                                                                <tr>
                                                                    <td><strong>{u["room_name"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                                    <td class="qlw-num">{u["cases"].as_i64().unwrap_or(0)}</td>
                                                                    <td class="qlw-num">{u["eligible"].as_i64().unwrap_or(0)}</td>
                                                                    <td class="qlw-num"><strong>{format!("{:.2}%", u["rate_pct"].as_f64().unwrap_or(0.0))}</strong></td>
                                                                </tr>
                                                            }).collect_view().into_any()
                                                        }}
                                                    </tbody>
                                                </table>
                                            </div>
                                        </section>
                                    </div>

                                    <section class="card" style="padding:14px">
                                        <h4 style="margin:0 0 10px">"Diagnosa Penyebab Readmisi Tertinggi"</h4>
                                        <div class="qlw-table-wrap">
                                            <table class="qlw-table">
                                                <thead><tr><th>"ICD-10"</th><th>"Diagnosa"</th><th class="qlw-num">"Kasus"</th><th class="qlw-num">"Median Jeda"</th><th>"STAAR"</th></tr></thead>
                                                <tbody>
                                                    {if c_view.is_empty() {
                                                        view! { <tr><td colspan="5" style="text-align:center;color:var(--muted)">"Belum ada kasus readmisi pada filter aktif."</td></tr> }.into_any()
                                                    } else {
                                                        c_view.into_iter().map(|c| view! {
                                                            <tr>
                                                                <td><strong>{c["icd10"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                                <td>{c["diagnosis"].as_str().unwrap_or("—").to_string()}</td>
                                                                <td class="qlw-num">{c["cases"].as_i64().unwrap_or(0)}</td>
                                                                <td class="qlw-num">{format!("{:.1} hr", c["median_gap"].as_f64().unwrap_or(0.0))}</td>
                                                                <td style="font-size:12px">{c["staar_class"].as_str().unwrap_or("—").to_string()}</td>
                                                            </tr>
                                                        }).collect_view().into_any()
                                                    }}
                                                </tbody>
                                            </table>
                                        </div>
                                    </section>
                                </div>
                            }.into_any()
                        }
                        "audit" => {
                            let rows = audit_log.clone();
                            view! {
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead><tr><th>"RM (Anonim)"</th><th>"Alur Unit"</th><th class="qlw-num">"Jeda"</th><th>"Diagnosa Awal → Kembali"</th><th>"STAAR"</th><th>"Jenis"</th></tr></thead>
                                        <tbody>
                                            {if rows.is_empty() {
                                                view! { <tr><td colspan="6" style="text-align:center;color:var(--muted)">"Belum ada log audit readmisi."</td></tr> }.into_any()
                                            } else {
                                                rows.into_iter().map(|r| view! {
                                                    <tr>
                                                        <td><strong>{r["rm_masked"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                        <td>{r["unit_flow"].as_str().unwrap_or("—").to_string()}</td>
                                                        <td class="qlw-num">{format!("{} hr", r["gap_days"].as_i64().unwrap_or(0))}</td>
                                                        <td>{r["diag_flow"].as_str().unwrap_or("—").to_string()}</td>
                                                        <td>{r["staar"].as_str().unwrap_or("—").to_string()}</td>
                                                        <td>{if r["planned"].as_bool().unwrap_or(false) { "Terencana" } else { "Tidak Terencana" }}</td>
                                                    </tr>
                                                }).collect_view().into_any()
                                            }}
                                        </tbody>
                                    </table>
                                </div>
                            }.into_any()
                        }
                        _ => {
                            let rows = mpp_list.clone();
                            view! {
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead><tr><th>"RM (Anonim)"</th><th class="qlw-num">"Episode"</th><th>"Unit Dominan"</th><th>"Diagnosa Utama"</th><th class="qlw-num">"Total LOS"</th><th>"Tautan"</th></tr></thead>
                                        <tbody>
                                            {if rows.is_empty() {
                                                view! { <tr><td colspan="6" style="text-align:center;color:var(--muted)">"Belum ada pasien berulang ≥3× pada filter aktif."</td></tr> }.into_any()
                                            } else {
                                                rows.into_iter().map(|r| view! {
                                                    <tr>
                                                        <td><strong>{r["rm_masked"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                        <td class="qlw-num">{r["episodes"].as_i64().unwrap_or(0)}</td>
                                                        <td>{r["dominant_unit"].as_str().unwrap_or("—").to_string()}</td>
                                                        <td>{r["main_diag"].as_str().unwrap_or("—").to_string()}</td>
                                                        <td class="qlw-num">{format!("{:.1} hr", r["total_los"].as_f64().unwrap_or(0.0))}</td>
                                                        <td><a href="#/patient-directory" style="color:var(--accent);text-decoration:none;font-size:12px">"Profil 360° →"</a></td>
                                                    </tr>
                                                }).collect_view().into_any()
                                            }}
                                        </tbody>
                                    </table>
                                </div>
                            }.into_any()
                        }
                    }}
                }
            }}
        </div>
    }
}

#[component]
pub fn DischargeAnalyticsPanel(
    api_origin: String,
    auth_token: String,
    year: ReadSignal<i32>,
    room_id: ReadSignal<Option<i64>>,
    month: ReadSignal<Option<i32>>,
    reload_tick: ReadSignal<u32>,
    input: DischargeInput,
) -> impl IntoView {
    let (segment, set_segment) = signal("ALL".to_string());
    let (metric_pill, set_metric_pill) = signal("aps_pct".to_string());
    let (right_tab, set_right_tab) = signal("weekday".to_string());
    let (rpc_data, set_rpc_data) = signal(Option::<Value>::None);
    let (rpc_err, set_rpc_err) = signal(Option::<String>::None);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);
    let _fb_sv = StoredValue::new(input);

    Effect::new(move |_| {
        let y = year.get();
        let r = room_id.get();
        let m = month.get();
        let seg = segment.get();
        let _rt = reload_tick.get();
        let o = origin_sv.get_value();
        let t = token_sv.get_value();
        if t.trim().is_empty() {
            return;
        }
        set_rpc_err.set(None);
        spawn_local(async move {
            let payload = json!({
                "profile_year": y,
                "room_id": r,
                "month": m,
                "segment": seg
            });
            match api_post(&o, &t, "/api/v1/patients/pola-perawatan/discharge", payload).await {
                Ok(v) if v["status"].as_i64() == Some(200) => {
                    set_rpc_data.set(Some(v));
                    set_rpc_err.set(None);
                }
                Ok(v) => {
                    let st = v["status"].as_i64().unwrap_or(500);
                    let msg = v["error"].as_str().unwrap_or("gagal memuat pemulangan");
                    set_rpc_err.set(Some(format!(
                        "Layanan pemulangan mengembalikan status {st}: {msg}"
                    )));
                }
                Err(e) => {
                    set_rpc_err.set(Some(format!("Gagal memuat alur & pemulangan pasien: {e}")));
                }
            }
        });
    });

    view! {
        <div style="display:flex;flex-direction:column;gap:14px">
            {move || rpc_err.get().map(|m| view! { <div class="chip">{m}</div> })}

            {move || {
                let d = rpc_data.get();
                let flows = d.as_ref().and_then(|v| v["patient_flows"].as_array()).cloned().unwrap_or_default();
                let max_flow = flows.iter().map(|f| f["count"].as_u64().unwrap_or(0)).max().unwrap_or(1).max(1);

                let total = d.as_ref().and_then(|v| v["total"].as_u64()).unwrap_or(0);
                let apd = d.as_ref().and_then(|v| v["apd"].as_u64()).unwrap_or(0);
                let aps = d.as_ref().and_then(|v| v["aps"].as_u64()).unwrap_or(0);
                let aps_pct = d.as_ref().and_then(|v| v["aps_pct"].as_f64()).unwrap_or(0.0);
                let rujuk = d.as_ref().and_then(|v| v["rujuk"].as_u64()).unwrap_or(0);
                let pindah = d.as_ref().and_then(|v| v["pindah"].as_u64()).unwrap_or(0);
                let m_lt48 = d.as_ref().and_then(|v| v["m_lt48"].as_u64()).unwrap_or(0);
                let m_ge48 = d.as_ref().and_then(|v| v["m_ge48"].as_u64()).unwrap_or(0);
                let ndr = d.as_ref().and_then(|v| v["ndr"].as_f64()).unwrap_or(0.0);
                let gdr = d.as_ref().and_then(|v| v["gdr"].as_f64()).unwrap_or(0.0);
                let wk_gap = d.as_ref().and_then(|v| v["weekend_discharge_gap_pct"].as_f64()).unwrap_or(0.0);
                let time_obs = d.as_ref().and_then(|v| v["time_observations"].as_u64()).unwrap_or(0);
                let before_noon = d.as_ref().and_then(|v| v["before_noon_pct"].as_f64());

                let mut units = d.as_ref().and_then(|v| v["by_unit"].as_array()).cloned().unwrap_or_default();
                let mp = metric_pill.get();
                units.sort_by(|a, b| {
                    let va = a[&mp].as_f64().unwrap_or(0.0);
                    let vb = b[&mp].as_f64().unwrap_or(0.0);
                    vb.partial_cmp(&va).unwrap_or(std::cmp::Ordering::Equal)
                });
                let weekdays = d.as_ref().and_then(|v| v["by_weekday"].as_array()).cloned().unwrap_or_default();
                let max_wk = weekdays.iter().map(|w| w["count"].as_u64().unwrap_or(0)).max().unwrap_or(1).max(1);
                let ndr_trend = d.as_ref().and_then(|v| v["monthly_ndr_trend"].as_array()).cloned().unwrap_or_default();

                view! {
                    <div style="display:flex;flex-direction:column;gap:14px">
                        {(!flows.is_empty()).then(|| view! {
                            <section class="card" style="padding:14px;display:flex;flex-direction:column;gap:10px">
                                <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:6px">
                                    <h4 style="margin:0;font-size:14px">"Perpindahan Pasien Aktual (Asal Ruangan → Tujuan)"</h4>
                                    <span style="font-size:11px;color:var(--muted)">"Top 15 transisi lintas ruangan"</span>
                                </div>
                                <div style="display:flex;flex-direction:column;gap:7px">
                                    {flows.into_iter().map(|f| {
                                        let from_u = f["from_unit"].as_str().unwrap_or("—").to_string();
                                        let to_u = f["to_unit"].as_str().unwrap_or("—").to_string();
                                        let cnt = f["count"].as_u64().unwrap_or(0);
                                        let w = ((cnt as f64 / max_flow as f64) * 100.0).clamp(0.0, 100.0);
                                        view! {
                                            <div style="display:grid;grid-template-columns:minmax(180px,320px) 1fr 64px;gap:8px;align-items:center;font-size:12px">
                                                <span style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis" title=format!("{from_u} → {to_u}")>
                                                    {format!("{from_u} → {to_u}")}
                                                </span>
                                                <div style="height:8px;background:var(--border);border-radius:4px;overflow:hidden">
                                                    <div style=format!("height:100%;width:{w:.1}%;background:var(--accent)")></div>
                                                </div>
                                                <strong class="qlw-num">{cnt}</strong>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            </section>
                        })}

                        <section class="card" style="padding:14px;display:flex;flex-direction:column;gap:12px">
                            <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px">
                                <h4 style="margin:0;font-size:15px">"Pemulangan Pasien (Discharge) & Cara Pulang"</h4>
                                <div style="display:flex;gap:6px;flex-wrap:wrap">
                                    <button type="button" class=move || if segment.get() == "ALL" { "btn primary" } else { "btn" } on:click=move |_| set_segment.set("ALL".to_string())>"Semua"</button>
                                    <button type="button" class=move || if segment.get() == "REGULER" { "btn primary" } else { "btn" } on:click=move |_| set_segment.set("REGULER".to_string())>"Bangsal Reguler"</button>
                                    <button type="button" class=move || if segment.get() == "INTENSIF" { "btn primary" } else { "btn" } on:click=move |_| set_segment.set("INTENSIF".to_string())>"Intensif (ICU/HCU)"</button>
                                </div>
                            </div>

                            <div style="display:grid;gap:10px;grid-template-columns:repeat(auto-fit,minmax(145px,1fr))">
                                <div class="card" style="padding:10px;display:flex;flex-direction:column;gap:3px"><span style="font-size:11px;color:var(--muted)">"Total Pemulangan"</span><strong style="font-size:18px">{total}</strong><span style="font-size:11px;color:var(--muted)">{format!("APD: {apd}")}</span></div>
                                <div class="card" style="padding:10px;display:flex;flex-direction:column;gap:3px"><span style="font-size:11px;color:var(--muted)">"Pulang Sembuh / APD"</span><strong style="font-size:18px">{apd}</strong><span style="font-size:11px;color:var(--muted)">"Atas persetujuan dokter"</span></div>
                                <div class="card" style="padding:10px;display:flex;flex-direction:column;gap:3px"><span style="font-size:11px;color:var(--muted)">"Pulang Paksa / APS"</span><strong style="font-size:18px">{aps}</strong><span style="font-size:11px;color:var(--muted)">{format!("{aps_pct:.2}%")}</span></div>
                                <div class="card" style="padding:10px;display:flex;flex-direction:column;gap:3px"><span style="font-size:11px;color:var(--muted)">"Dirujuk / Pindah"</span><strong style="font-size:18px">{format!("{rujuk} / {pindah}")}</strong><span style="font-size:11px;color:var(--muted)">"Faskes / antar ruang"</span></div>
                                <div class="card" style="padding:10px;display:flex;flex-direction:column;gap:3px"><span style="font-size:11px;color:var(--muted)">"Meninggal <48j / ≥48j"</span><strong style="font-size:18px">{format!("{m_lt48} / {m_ge48}")}</strong><span style="font-size:11px;color:var(--muted)">{format!("NDR {ndr:.1}‰ · GDR {gdr:.1}‰")}</span></div>
                                <div class="card" style="padding:10px;display:flex;flex-direction:column;gap:3px"><span style="font-size:11px;color:var(--muted)">"Gap Akhir Pekan"</span><strong style="font-size:18px">{format!("{wk_gap:+.1}%")}</strong><span style="font-size:11px;color:var(--muted)">"Sab–Min vs Sen–Jum"</span></div>
                            </div>
                        </section>

                        <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(320px,1fr));gap:14px">
                            <section class="card" style="padding:14px">
                                <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;flex-wrap:wrap;margin-bottom:10px">
                                    <h4 style="margin:0">"Peringkat Luaran Pemulangan per Unit"</h4>
                                    <div style="display:flex;gap:4px;flex-wrap:wrap">
                                        <button type="button" class=move || if metric_pill.get() == "aps_pct" { "btn primary" } else { "btn" } on:click=move |_| set_metric_pill.set("aps_pct".to_string())>"APS (%)"</button>
                                        <button type="button" class=move || if metric_pill.get() == "ndr" { "btn primary" } else { "btn" } on:click=move |_| set_metric_pill.set("ndr".to_string())>"NDR (‰)"</button>
                                        <button type="button" class=move || if metric_pill.get() == "rujuk" { "btn primary" } else { "btn" } on:click=move |_| set_metric_pill.set("rujuk".to_string())>"Rujuk"</button>
                                        <button type="button" class=move || if metric_pill.get() == "pindah" { "btn primary" } else { "btn" } on:click=move |_| set_metric_pill.set("pindah".to_string())>"Pindah"</button>
                                        <button type="button" class=move || if metric_pill.get() == "apd" { "btn primary" } else { "btn" } on:click=move |_| set_metric_pill.set("apd".to_string())>"Pulang APD"</button>
                                    </div>
                                </div>
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead><tr><th>"Unit"</th><th class="qlw-num">"Total"</th><th class="qlw-num">"Nilai Metrik"</th></tr></thead>
                                        <tbody>
                                            {if units.is_empty() {
                                                view! { <tr><td colspan="3" style="text-align:center;color:var(--muted)">"Belum ada data unit."</td></tr> }.into_any()
                                            } else {
                                                let mp_c = mp.clone();
                                                units.into_iter().take(12).map(|u| {
                                                    let val = u[&mp_c].as_f64().unwrap_or(0.0);
                                                    let fmt_val = match mp_c.as_str() {
                                                        "aps_pct" => format!("{val:.2}%"),
                                                        "ndr" => format!("{val:.1}‰"),
                                                        _ => format!("{val:.0}"),
                                                    };
                                                    view! {
                                                        <tr>
                                                            <td><strong>{u["room_name"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                            <td class="qlw-num">{u["total"].as_i64().unwrap_or(0)}</td>
                                                            <td class="qlw-num"><strong>{fmt_val}</strong></td>
                                                        </tr>
                                                    }
                                                }).collect_view().into_any()
                                            }}
                                        </tbody>
                                    </table>
                                </div>
                            </section>

                            <section class="card" style="padding:14px">
                                <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;flex-wrap:wrap;margin-bottom:10px">
                                    <h4 style="margin:0">"Distribusi & Tren Pemulangan"</h4>
                                    <div style="display:flex;gap:4px;flex-wrap:wrap">
                                        <button type="button" class=move || if right_tab.get() == "weekday" { "btn primary" } else { "btn" } on:click=move |_| set_right_tab.set("weekday".to_string())>"Hari (Sen–Min)"</button>
                                        <button type="button" class=move || if right_tab.get() == "hour" { "btn primary" } else { "btn" } on:click=move |_| set_right_tab.set("hour".to_string())>"Jam (<12:00)"</button>
                                        <button type="button" class=move || if right_tab.get() == "ndr" { "btn primary" } else { "btn" } on:click=move |_| set_right_tab.set("ndr".to_string())>"Tren NDR"</button>
                                    </div>
                                </div>
                                {move || match right_tab.get().as_str() {
                                    "weekday" => {
                                        let w_view = weekdays.clone();
                                        view! {
                                            <div style="display:flex;flex-direction:column;gap:8px">
                                                {w_view.into_iter().map(|w| {
                                                    let lbl = w["label"].as_str().unwrap_or("—").to_string();
                                                    let cnt = w["count"].as_u64().unwrap_or(0);
                                                    let pct = ((cnt as f64 / max_wk as f64) * 100.0).min(100.0);
                                                    view! {
                                                        <div style="display:grid;grid-template-columns:44px 1fr 48px;gap:8px;align-items:center;font-size:12px">
                                                            <span>{lbl}</span>
                                                            <div style="height:10px;background:var(--border);border-radius:4px;overflow:hidden">
                                                                <div style=format!("height:100%;width:{pct:.1}%;background:var(--accent)")></div>
                                                            </div>
                                                            <strong class="qlw-num">{cnt}</strong>
                                                        </div>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        }.into_any()
                                    }
                                    "hour" => {
                                        if time_obs == 0 {
                                            view! { <div style="padding:24px;text-align:center;color:var(--muted);font-size:12px">"Belum dicatat — kolom jam pulang belum tersedia pada data periode ini."</div> }.into_any()
                                        } else {
                                            view! {
                                                <div style="padding:18px;text-align:center">
                                                    <div style="font-size:28px;font-weight:700">{before_noon.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string())}</div>
                                                    <div style="font-size:12px;color:var(--muted)">{format!("Pemulangan sebelum 12:00 WIB ({time_obs} observasi jam pulang)")}</div>
                                                </div>
                                            }.into_any()
                                        }
                                    }
                                    _ => {
                                        let t_view = ndr_trend.clone();
                                        view! {
                                            <div class="qlw-table-wrap">
                                                <table class="qlw-table">
                                                    <thead><tr><th>"Bulan"</th><th class="qlw-num">"Total"</th><th class="qlw-num">"NDR (‰)"</th></tr></thead>
                                                    <tbody>
                                                        {t_view.into_iter().map(|r| {
                                                            let m = r["month"].as_u64().unwrap_or(1) as usize;
                                                            let mlbl = MONTHS_SHORT.get(m.saturating_sub(1)).copied().unwrap_or("—");
                                                            view! {
                                                                <tr>
                                                                    <td>{mlbl}</td>
                                                                    <td class="qlw-num">{r["total"].as_i64().unwrap_or(0)}</td>
                                                                    <td class="qlw-num"><strong>{format!("{:.1}‰", r["ndr"].as_f64().unwrap_or(0.0))}</strong></td>
                                                                </tr>
                                                            }
                                                        }).collect_view()}
                                                    </tbody>
                                                </table>
                                            </div>
                                        }.into_any()
                                    }
                                }}
                            </section>
                        </div>
                    </div>
                }
            }}
        </div>
    }
}
