//! Modern PMKP Risk Register 2026 & 5x5 Risk Matrix workspace.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiskRegisterItem {
    pub no: u32,
    pub title: String,
    pub impact_desc: String,
    pub unit: String,
    pub probability: u8,
    pub impact: u8,
    pub score: u8,
    pub grading: String,
    pub category: String,
    pub rtp_activity: String,
    pub rtp_target_time: String,
    pub rtp_owner: String,
    pub rtp_target_score: String,
}

fn score(likelihood: u8, impact: u8) -> Option<u8> {
    aureka_engine::catalog_rules::calculate_risk_score(i32::from(likelihood), i32::from(impact))
        .and_then(|score| u8::try_from(score).ok())
}

fn level(score: u8) -> &'static str {
    aureka_engine::catalog_rules::risk_level(i32::from(score))
}

pub fn parse_risk_register_json(raw: &str) -> Result<Vec<RiskRegisterItem>, String> {
    let parsed: serde_json::Value =
        serde_json::from_str(raw).map_err(|err| format!("Gagal membaca JSON risiko: {err}"))?;
    let Some(array) = parsed.as_array() else {
        return Err("Format data risk register tidak valid (harus berupa array).".to_owned());
    };
    let mut items = Vec::with_capacity(array.len());
    for (idx, row) in array.iter().enumerate() {
        let str_field = |key: &str| {
            row.get(key)
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned()
        };
        let u8_field = |key: &str| {
            row.get(key)
                .and_then(serde_json::Value::as_u64)
                .and_then(|v| u8::try_from(v).ok())
                .unwrap_or(0)
        };
        let no = row
            .get("n")
            .and_then(serde_json::Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or_else(|| u32::try_from(idx + 1).unwrap_or(0));
        let probability = u8_field("p");
        let impact = u8_field("i");
        let raw_score = u8_field("s");
        let computed_score = if raw_score > 0 {
            raw_score
        } else {
            score(probability, impact).unwrap_or(0)
        };
        let raw_grading = str_field("g");
        let grading = if raw_grading.is_empty() {
            level(computed_score).to_owned()
        } else {
            raw_grading
        };
        items.push(RiskRegisterItem {
            no,
            title: str_field("t"),
            impact_desc: str_field("d"),
            unit: str_field("u"),
            probability,
            impact,
            score: computed_score,
            grading,
            category: str_field("c"),
            rtp_activity: str_field("ra"),
            rtp_target_time: str_field("rt"),
            rtp_owner: str_field("rp"),
            rtp_target_score: str_field("rs"),
        });
    }
    Ok(items)
}

#[cfg(target_arch = "wasm32")]
fn grading_class(grading: &str) -> &'static str {
    match grading {
        "Sangat Tinggi" => "rr-badge rr-badge-vh",
        "Tinggi" => "rr-badge rr-badge-h",
        "Sedang" => "rr-badge rr-badge-m",
        "Rendah" => "rr-badge rr-badge-l",
        _ => "rr-badge rr-badge-vl",
    }
}

#[cfg(target_arch = "wasm32")]
fn cell_tone_class(score_val: u8) -> &'static str {
    match score_val {
        20..=25 => "rr-cell-vh",
        15..=19 => "rr-cell-h",
        10..=14 => "rr-cell-m",
        5..=9 => "rr-cell-l",
        _ => "rr-cell-vl",
    }
}

#[cfg(target_arch = "wasm32")]
fn dash_if_empty(value: &str) -> &str {
    if value.trim().is_empty() { "-" } else { value }
}

#[cfg(target_arch = "wasm32")]
mod ui {
    use super::*;
    use leptos::prelude::*;
    use std::collections::BTreeSet;

    const PAGE_SIZE: usize = 25;

    const LIKELIHOOD: [&str; 5] = [
        "Jarang",
        "Kemungkinan kecil",
        "Kemungkinan sedang",
        "Kemungkinan besar",
        "Hampir pasti terjadi",
    ];
    const IMPACT: [&str; 5] = [
        "Tidak signifikan",
        "Kecil",
        "Sedang",
        "Besar",
        "Katastropik",
    ];

    #[component]
    pub fn RiskWorkspace(
        #[prop(default = "register".to_string())] tab: String,
        #[prop(default = String::new())] api_origin: String,
        #[prop(default = String::new())] auth_token: String,
        #[prop(optional)] rooms: Option<Signal<Vec<(i64, String)>>>,
        #[prop(default = false)] is_superadmin: bool,
        #[prop(optional)] default_room_id: Option<i64>,
        #[prop(optional)] selected_year: Option<ReadSignal<String>>,
        #[prop(optional)] selected_unit: Option<ReadSignal<String>>,
        #[prop(optional)] refresh_tick: Option<ReadSignal<u64>>,
    ) -> impl IntoView {
        if !api_origin.is_empty() && !auth_token.is_empty() {
            let (fallback_yr, _) = signal("2026".to_string());
            let (fallback_unit, _) = signal("Semua Unit".to_string());
            let (fallback_tick, _) = signal(0u64);
            let rooms_sig = rooms.unwrap_or_else(|| Signal::derive(Vec::new));
            return view! {
                <crate::connected_pmkp_ops::RiskLiveWorkspace
                    tab=tab
                    api_origin=api_origin
                    auth_token=auth_token
                    rooms=rooms_sig
                    is_superadmin=is_superadmin
                    default_room_id=default_room_id
                    selected_year=selected_year.unwrap_or(fallback_yr)
                    selected_unit=selected_unit.unwrap_or(fallback_unit)
                    refresh_tick=refresh_tick.unwrap_or(fallback_tick)
                />
            }
            .into_any();
        }
        use crate::split_pane_ui::{
            KpiItem, KpiStrip, SplitPaneLayout, ThreeTierModal, WorkspaceCommandHeader,
        };

        const PAGE_SIZE: usize = 25;
        let items = RwSignal::new(Vec::<RiskRegisterItem>::new());
        let loading = RwSignal::new(true);
        let error_msg = RwSignal::new(Option::<String>::None);
        let search_query = RwSignal::new(String::new());
        let unit_filter = RwSignal::new(String::new());
        let grading_filter = RwSignal::new(String::new());
        let page = RwSignal::new(1_usize);
        let selected_no = RwSignal::new(Option::<u32>::None);
        let (right_tab, set_right_tab) = signal("live".to_string());

        let (modal_open, set_modal_open) = signal(false);
        let editing_no = RwSignal::new(Option::<u32>::None);
        let form_title = RwSignal::new(String::new());
        let form_unit = RwSignal::new(String::new());
        let form_category = RwSignal::new("Risiko Keselamatan Pasien (Klinis)".to_string());
        let form_impact_desc = RwSignal::new(String::new());
        let form_prob = RwSignal::new(3_u8);
        let form_impact = RwSignal::new(3_u8);
        let form_mitigation = RwSignal::new(String::new());
        let form_pic = RwSignal::new(String::new());

        Effect::new(move |_| {
            wasm_bindgen_futures::spawn_local(async move {
                match gloo_net::http::Request::get("./risk-register-2026.json")
                    .send()
                    .await
                {
                    Ok(resp) if resp.ok() => match resp.text().await {
                        Ok(body) => match parse_risk_register_json(&body) {
                            Ok(parsed) => {
                                items.set(parsed);
                                error_msg.set(None);
                            }
                            Err(err) => error_msg.set(Some(err)),
                        },
                        Err(err) => {
                            error_msg.set(Some(format!("Gagal membaca respons data risiko: {err}")))
                        }
                    },
                    Ok(resp) => error_msg.set(Some(format!(
                        "Data risk register tidak dapat dimuat (HTTP {}).",
                        resp.status()
                    ))),
                    Err(err) => {
                        error_msg.set(Some(format!("Gagal memuat data risk register: {err}")))
                    }
                }
                loading.set(false);
            });
        });

        let units = Memo::new(move |_| {
            let set: BTreeSet<String> = items
                .get()
                .into_iter()
                .filter(|r| !r.unit.is_empty())
                .map(|r| r.unit)
                .collect();
            set.into_iter().collect::<Vec<_>>()
        });

        let filtered_items = Memo::new(move |_| {
            let q = search_query.get().trim().to_lowercase();
            let u = unit_filter.get();
            let g = grading_filter.get();
            let mut list: Vec<RiskRegisterItem> = items
                .get()
                .into_iter()
                .filter(|item| {
                    if !u.is_empty() && item.unit != u {
                        return false;
                    }
                    if !g.is_empty() && item.grading != g {
                        return false;
                    }
                    if !q.is_empty() {
                        let hay = format!(
                            "{} {} {} {} {}",
                            item.no, item.title, item.unit, item.category, item.impact_desc
                        )
                        .to_lowercase();
                        if !hay.contains(&q) {
                            return false;
                        }
                    }
                    true
                })
                .collect();
            list.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.no.cmp(&b.no)));
            list
        });

        let kpis = Signal::derive(move || {
            let all = items.get();
            let extreme = all.iter().filter(|r| r.grading == "Sangat Tinggi").count();
            let high = all.iter().filter(|r| r.grading == "Tinggi").count();
            let med = all.iter().filter(|r| r.grading == "Sedang").count();
            vec![
                KpiItem::new(
                    "Total Risk Register",
                    all.len().to_string(),
                    "Register RSUD SSMA",
                    "default",
                ),
                KpiItem::new(
                    "Sangat Tinggi / Ekstrem",
                    extreme.to_string(),
                    "Prioritas mitigasi segera",
                    if extreme > 0 { "bad" } else { "ok" },
                ),
                KpiItem::new(
                    "Risiko Tinggi",
                    high.to_string(),
                    "Pemantauan intensif unit",
                    if high > 0 { "warn" } else { "ok" },
                ),
                KpiItem::new(
                    "Risiko Sedang",
                    med.to_string(),
                    "Kontrol rutin berkala",
                    "default",
                ),
            ]
        });

        let sync_meta = Signal::derive(move || {
            format!(
                "Risk Register 2026 · {} total risiko · {} tampil",
                items.get().len(),
                filtered_items.get().len()
            )
        });
        let has_err = Signal::derive(move || error_msg.get().is_some());

        let open_create = move || {
            editing_no.set(None);
            form_title.set(String::new());
            form_unit.set(String::new());
            form_category.set("Risiko Keselamatan Pasien (Klinis)".to_string());
            form_impact_desc.set(String::new());
            form_prob.set(3);
            form_impact.set(3);
            form_mitigation.set(String::new());
            form_pic.set(String::new());
            set_modal_open.set(true);
        };

        let open_edit = move |item: RiskRegisterItem| {
            editing_no.set(Some(item.no));
            form_title.set(item.title);
            form_unit.set(item.unit);
            form_category.set(item.category);
            form_impact_desc.set(item.impact_desc);
            form_prob.set(item.probability.clamp(1, 5));
            form_impact.set(item.impact.clamp(1, 5));
            form_mitigation.set(item.rtp_activity);
            form_pic.set(item.rtp_owner);
            set_modal_open.set(true);
        };

        let save_risk = Callback::new(move |_| {
            let t = form_title.get().trim().to_string();
            if t.is_empty() {
                return;
            }
            let p = form_prob.get().clamp(1, 5);
            let i = form_impact.get().clamp(1, 5);
            let sc = score(p, i).unwrap_or(9);
            let gr = level(sc).to_string();
            if let Some(eno) = editing_no.get() {
                items.update(|list| {
                    if let Some(row) = list.iter_mut().find(|r| r.no == eno) {
                        row.title = t;
                        row.unit = form_unit.get().trim().to_string();
                        row.category = form_category.get().trim().to_string();
                        row.impact_desc = form_impact_desc.get().trim().to_string();
                        row.probability = p;
                        row.impact = i;
                        row.score = sc;
                        row.grading = gr;
                        row.rtp_activity = form_mitigation.get().trim().to_string();
                        row.rtp_owner = form_pic.get().trim().to_string();
                    }
                });
            } else {
                let next_no = items.get().iter().map(|r| r.no).max().unwrap_or(0) + 1;
                items.update(|list| {
                    list.push(RiskRegisterItem {
                        no: next_no,
                        title: t,
                        impact_desc: form_impact_desc.get().trim().to_string(),
                        unit: form_unit.get().trim().to_string(),
                        probability: p,
                        impact: i,
                        score: sc,
                        grading: gr,
                        category: form_category.get().trim().to_string(),
                        rtp_activity: form_mitigation.get().trim().to_string(),
                        rtp_target_time: String::new(),
                        rtp_owner: form_pic.get().trim().to_string(),
                        rtp_target_score: String::new(),
                    });
                });
            }
            set_modal_open.set(false);
        });

        view! {
            <div class="qlw-root">
                <WorkspaceCommandHeader
                    title="Manajemen Risiko · Risk Register".to_string()
                    sync_meta=sync_meta
                    has_error=has_err
                    cta_label="+ Risiko Baru".to_string()
                    on_cta=Callback::new(move |_| open_create())
                />

                <KpiStrip items=kpis />

                <SplitPaneLayout
                    right_tab=right_tab
                    set_right_tab=set_right_tab
                    live_tab_label="Live Matriks".to_string()
                    detail_tab_label="Detail Baris".to_string()
                    left=Box::new(move || view! {
                        <div class="qlw-toolbar">
                            <div class="qlw-search-wrap">
                                <svg class="qlw-search-icon" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                                    <circle cx="11" cy="11" r="8" />
                                    <line x1="21" y1="21" x2="16.65" y2="16.65" />
                                </svg>
                                <input
                                    type="search"
                                    class="qlw-search-input"
                                    placeholder="Cari Judul Risiko, Unit, Kategori, atau Dampak..."
                                    prop:value=move || search_query.get()
                                    on:input=move |ev| {
                                        search_query.set(event_target_value(&ev));
                                        page.set(1);
                                    }
                                />
                            </div>
                            <select
                                class="qlw-select qlw-select-unit"
                                aria-label="Filter Unit"
                                prop:value=move || unit_filter.get()
                                on:change=move |ev| {
                                    unit_filter.set(event_target_value(&ev));
                                    page.set(1);
                                }
                            >
                                <option value="">"Semua Unit"</option>
                                {move || units.get().into_iter().map(|u| {
                                    let uv = u.clone();
                                    view! { <option value=uv>{u}</option> }
                                }).collect_view()}
                            </select>
                            <select
                                class="qlw-select qlw-select-month"
                                aria-label="Filter Level Risiko"
                                prop:value=move || grading_filter.get()
                                on:change=move |ev| {
                                    grading_filter.set(event_target_value(&ev));
                                    page.set(1);
                                }
                            >
                                <option value="">"Semua Level"</option>
                                <option value="Sangat Tinggi">"Sangat Tinggi"</option>
                                <option value="Tinggi">"Tinggi"</option>
                                <option value="Sedang">"Sedang"</option>
                                <option value="Rendah">"Rendah"</option>
                                <option value="Sangat Rendah">"Sangat Rendah"</option>
                            </select>
                        </div>

                        {move || error_msg.get().map(|err| view! {
                            <div class="qlw-error-banner" role="alert"><span>{err}</span></div>
                        })}

                        <div class="qlw-table-wrap">
                            {move || {
                                if loading.get() {
                                    return view! {
                                        <div class="qlw-skeleton-list">
                                            {(0..6).map(|_| view! { <div class="qlw-skeleton-row"></div> }).collect_view()}
                                        </div>
                                    }.into_any();
                                }
                                let all = filtered_items.get();
                                let cur = page.get().max(1);
                                let start = (cur - 1) * PAGE_SIZE;
                                let slice: Vec<RiskRegisterItem> = all.into_iter().skip(start).take(PAGE_SIZE).collect();
                                view! {
                                    <table class="qlw-table">
                                        <thead>
                                            <tr>
                                                <th>"No"</th>
                                                <th>"Risiko & Unit"</th>
                                                <th>"P × D"</th>
                                                <th>"Skor"</th>
                                                <th>"Level"</th>
                                                <th class="qlw-col-actions">"Aksi"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {slice.into_iter().map(|row| {
                                                let rno = row.no;
                                                let row_edit = row.clone();
                                                let badge_cls = match row.grading.as_str() {
                                                    "Sangat Tinggi" => "qlw-badge is-bad",
                                                    "Tinggi" => "qlw-badge is-warn",
                                                    "Sedang" => "qlw-badge is-info",
                                                    _ => "qlw-badge is-ok",
                                                };
                                                view! {
                                                    <tr
                                                        class=move || if selected_no.get() == Some(rno) { "qlw-row selected-row" } else { "qlw-row" }
                                                        on:click=move |_| {
                                                            selected_no.set(Some(rno));
                                                            set_right_tab.set("detail".to_string());
                                                        }
                                                    >
                                                        <td class="qlw-num">{row.no}</td>
                                                        <td>
                                                            <div class="qlw-cell-main">{row.title}</div>
                                                            <div class="qlw-cell-sub">{row.unit}</div>
                                                        </td>
                                                        <td class="qlw-num">{format!("{} × {}", row.probability, row.impact)}</td>
                                                        <td class="qlw-num"><strong>{row.score}</strong></td>
                                                        <td><span class=badge_cls>{row.grading}</span></td>
                                                        <td class="qlw-col-actions" on:click=move |ev| ev.stop_propagation()>
                                                            <button type="button" class="qlw-btn-ghost" on:click=move |_| open_edit(row_edit.clone())>"Edit"</button>
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                }.into_any()
                            }}
                        </div>

                        <footer class="qlw-pagination">
                            <button
                                type="button"
                                class="qlw-btn qlw-btn-outline"
                                disabled=move || { page.get() <= 1 }
                                on:click=move |_| page.update(|p| *p = p.saturating_sub(1).max(1))
                            >"‹ Sebelumnya"</button>
                            <span class="qlw-page-info">
                                {move || {
                                    let total = filtered_items.get().len();
                                    let pages = total.div_ceil(PAGE_SIZE).max(1);
                                    format!("Halaman {} / {} ({} risiko)", page.get(), pages, total)
                                }}
                            </span>
                            <button
                                type="button"
                                class="qlw-btn qlw-btn-outline"
                                disabled=move || { page.get() * PAGE_SIZE >= filtered_items.get().len() }
                                on:click=move |_| page.update(|p| *p += 1)
                            >"Berikutnya ›"</button>
                        </footer>
                    }.into_any())
                    right_live=std::sync::Arc::new(move || {
                        let all = items.get();
                        let total = all.len().max(1) as f64;
                        view! {
                            <div class="qlw-live-list">
                                {[
                                    ("Sangat Tinggi", "bad"),
                                    ("Tinggi", "warn"),
                                    ("Sedang", "info"),
                                    ("Rendah", "ok"),
                                    ("Sangat Rendah", "neutral"),
                                ].into_iter().map(|(lvl, tone)| {
                                    let cnt = all.iter().filter(|r| r.grading == lvl).count();
                                    let pct = (cnt as f64 / total) * 100.0;
                                    let bar_w = format!("width: {:.1}%", pct.clamp(0.0, 100.0));
                                    let badge_cls = format!("qlw-badge is-{tone}");
                                    let bar_cls = format!("qlw-bar-fill is-{tone}");
                                    view! {
                                        <article
                                            class="qlw-ind-card"
                                            style="cursor:pointer"
                                            on:click=move |_| {
                                                grading_filter.set(if grading_filter.get() == lvl { String::new() } else { lvl.to_string() });
                                                page.set(1);
                                            }
                                        >
                                            <div class="qlw-ind-top">
                                                <span class="qlw-ind-code">{lvl}</span>
                                                <span class=badge_cls>{format!("{cnt} ({pct:.1}%)")}</span>
                                            </div>
                                            <div class="qlw-bar-track"><div class=bar_cls style=bar_w></div></div>
                                        </article>
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any()
                    })
                    right_detail=std::sync::Arc::new(move || {
                        let found = selected_no.get().and_then(|no| items.get().into_iter().find(|r| r.no == no));
                        match found {
                            Some(row) => {
                                let row_btn = row.clone();
                                view! {
                                    <div class="qlw-detail-body">
                                        <div class="qlw-detail-head">
                                            <strong>{format!("Risiko #{}", row.no)}</strong>
                                            <span class="qlw-badge is-info">{row.grading.clone()}</span>
                                        </div>
                                        <p class="qlw-detail-ind-name">{row.title.clone()}</p>
                                        <div class="qlw-calc-strip">
                                            <span class="qlw-calc-pill"><small>"Unit"</small><strong>{row.unit.clone()}</strong></span>
                                            <span class="qlw-calc-pill"><small>"Skor (P×D)"</small><strong>{format!("{} ({}×{})", row.score, row.probability, row.impact)}</strong></span>
                                        </div>
                                        <p class="qlw-detail-ind-ans">{format!("Dampak: {}", if row.impact_desc.is_empty() { "—" } else { &row.impact_desc })}</p>
                                        <p class="qlw-detail-ind-ans">{format!("Mitigasi: {}", if row.rtp_activity.is_empty() { "—" } else { &row.rtp_activity })}</p>
                                        <p class="qlw-detail-ind-ans">{format!("PIC: {}", if row.rtp_owner.is_empty() { "—" } else { &row.rtp_owner })}</p>
                                        <button type="button" class="qlw-btn qlw-btn-primary qlw-btn-block" on:click=move |_| open_edit(row_btn.clone())>"Edit Risiko Ini"</button>
                                    </div>
                                }.into_any()
                            }
                            None => view! {
                                <div class="qlw-detail-empty">
                                    <p>"Klik salah satu baris risiko di tabel kiri untuk melihat skor P×D, dampak, dan rencana mitigasi."</p>
                                </div>
                            }.into_any(),
                        }
                    })
                />

                <ThreeTierModal
                    open=modal_open
                    title=Signal::derive(move || if editing_no.get().is_some() { "Edit Data Risiko".to_string() } else { "Tambah Risiko Baru".to_string() })
                    subtitle=Signal::derive(|| "Matriks Risiko 5×5 RSUD SSMA · Perhitungan skor otomatis".to_string())
                    on_close=Callback::new(move |_| set_modal_open.set(false))
                >
                    <section class="qlw-tier">
                        <h4 class="qlw-tier-title">"1. Identitas Risiko"</h4>
                        <div class="qlw-form-grid">
                            <label class="qlw-field">
                                <span>"Judul Risiko" <em class="qlw-req">" *"</em></span>
                                <input type="text" class="qlw-input" prop:value=move || form_title.get() on:input=move |ev| form_title.set(event_target_value(&ev)) />
                            </label>
                            <label class="qlw-field">
                                <span>"Unit Kerja"</span>
                                <input type="text" class="qlw-input" prop:value=move || form_unit.get() on:input=move |ev| form_unit.set(event_target_value(&ev)) />
                            </label>
                            <label class="qlw-field">
                                <span>"Kategori Risiko"</span>
                                <input type="text" class="qlw-input" prop:value=move || form_category.get() on:input=move |ev| form_category.set(event_target_value(&ev)) />
                            </label>
                            <label class="qlw-field">
                                <span>"Deskripsi Dampak"</span>
                                <input type="text" class="qlw-input" prop:value=move || form_impact_desc.get() on:input=move |ev| form_impact_desc.set(event_target_value(&ev)) />
                            </label>
                        </div>
                    </section>

                    <section class="qlw-tier">
                        <h4 class="qlw-tier-title">"2. Penilaian Matriks 5×5 (Kalkulasi Otomatis Live)"</h4>
                        <div class="qlw-form-grid">
                            <label class="qlw-field">
                                <span>"Probabilitas (1–5)"</span>
                                <select class="qlw-input" prop:value=move || form_prob.get().to_string() on:change=move |ev| { if let Ok(v) = event_target_value(&ev).parse::<u8>() { form_prob.set(v); } }>
                                    {(1..=5u8).map(|n| view! { <option value=n.to_string()>{format!("{n} · {}", LIKELIHOOD[(n - 1) as usize])}</option> }).collect_view()}
                                </select>
                            </label>
                            <label class="qlw-field">
                                <span>"Dampak (1–5)"</span>
                                <select class="qlw-input" prop:value=move || form_impact.get().to_string() on:change=move |ev| { if let Ok(v) = event_target_value(&ev).parse::<u8>() { form_impact.set(v); } }>
                                    {(1..=5u8).map(|n| view! { <option value=n.to_string()>{format!("{n} · {}", IMPACT[(n - 1) as usize])}</option> }).collect_view()}
                                </select>
                            </label>
                        </div>
                        <div class="qlw-calc-strip">
                            <span class="qlw-calc-pill">
                                <small>"Skor Risiko"</small>
                                <strong class="qlw-num">{move || score(form_prob.get(), form_impact.get()).unwrap_or(0)}</strong>
                            </span>
                            <span class="qlw-calc-pill">
                                <small>"Level Risiko"</small>
                                <strong>{move || level(score(form_prob.get(), form_impact.get()).unwrap_or(1))}</strong>
                            </span>
                        </div>
                    </section>

                    <section class="qlw-tier">
                        <h4 class="qlw-tier-title">"3. Rencana Mitigasi & Penanggung Jawab"</h4>
                        <div class="qlw-form-grid">
                            <label class="qlw-field">
                                <span>"Rencana Mitigasi"</span>
                                <input type="text" class="qlw-input" prop:value=move || form_mitigation.get() on:input=move |ev| form_mitigation.set(event_target_value(&ev)) />
                            </label>
                            <label class="qlw-field">
                                <span>"PIC / Penanggung Jawab"</span>
                                <input type="text" class="qlw-input" prop:value=move || form_pic.get() on:input=move |ev| form_pic.set(event_target_value(&ev)) />
                            </label>
                        </div>
                    </section>

                    <footer class="qlw-modal-footer">
                        <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_modal_open.set(false)>"Batal"</button>
                        <button type="button" class="qlw-btn qlw-btn-primary" on:click=move |_| save_risk.run(())>"Simpan Data"</button>
                    </footer>
                </ThreeTierModal>
            </div>
        }
        .into_any()
    }
}

#[cfg(target_arch = "wasm32")]
pub use ui::RiskWorkspace;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_matrix_scores_are_unique_and_match_source_rows() {
        let mut values = Vec::new();
        for row in 1..=5 {
            for col in 1..=5 {
                values.push(score(row, col).unwrap());
            }
        }
        assert_eq!(
            values,
            vec![
                1, 3, 6, 12, 20, 2, 7, 11, 15, 21, 4, 9, 13, 18, 22, 5, 10, 16, 19, 24, 8, 14, 17,
                23, 25
            ]
        );
        values.sort_unstable();
        assert_eq!(values, (1..=25).collect::<Vec<_>>());
        assert_eq!(score(0, 1), None);
        assert_eq!(score(1, 0), None);
        assert_eq!(score(6, 1), None);
        assert_eq!(score(1, 6), None);
    }

    #[test]
    fn risk_level_boundaries_match_source() {
        for (value, expected) in [
            (1, "Sangat Rendah"),
            (4, "Sangat Rendah"),
            (5, "Rendah"),
            (9, "Rendah"),
            (10, "Sedang"),
            (14, "Sedang"),
            (15, "Tinggi"),
            (19, "Tinggi"),
            (20, "Sangat Tinggi"),
            (25, "Sangat Tinggi"),
        ] {
            assert_eq!(level(value), expected);
        }
    }

    #[test]
    fn parses_risk_register_json_records() {
        let sample = r#"[{"n":1,"t":"Kegagalan Proses Sterilisasi","d":"Infeksi silang","u":"CSSD","p":3,"i":5,"s":23,"g":"Sangat Tinggi","c":"Risiko Keselamatan Pasien (Klinis)","ra":"","rt":"","rp":"","rs":""}]"#;
        let parsed = parse_risk_register_json(sample).expect("valid json");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].no, 1);
        assert_eq!(parsed[0].title, "Kegagalan Proses Sterilisasi");
        assert_eq!(parsed[0].score, 23);
        assert_eq!(parsed[0].grading, "Sangat Tinggi");
    }
}
