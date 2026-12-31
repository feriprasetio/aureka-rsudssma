//! Live Neon-backed PMKP & Operasional/SDM Workspaces:
//! - SecretariatLiveWorkspace (Agenda & Kegiatan + Korespondensi)
//! - RiskLiveWorkspace (Risk Register 5x5 Matrix + Konektor Risiko + Mitigasi RTP)
//! - SpmLiveWorkspace (98 SPM indicators with Auto/Manual badges & live monthly save)
//! - WorkforceLiveWorkspace (Direktori SDM + auto-detected staff across 26 units, Tim & Penugasan 38 unit)
use crate::connected_api::{
    api_post, f64_opt, num_field, parse_year_num, resolve_room_id, str_field, str_raw,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen_futures::JsFuture;
use web_sys::wasm_bindgen::{JsCast, JsValue};

#[component]
pub fn SecretariatLiveWorkspace(
    tab: String,
    api_origin: String,
    auth_token: String,
    refresh_tick: ReadSignal<u64>,
) -> impl IntoView {
    let is_surat = tab == "surat";
    let (rows, set_rows) = signal(Vec::<Value>::new());
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (search, set_search) = signal(String::new());
    let (local_tick, set_local_tick) = signal(0u64);
    let (invite_notice, set_invite_notice) = signal(Option::<String>::None);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let _r1 = refresh_tick.get();
        let _r2 = local_tick.get();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let ep = if is_surat {
            "/api/v1/secretariat/correspondence/list"
        } else {
            "/api/v1/secretariat/meetings/list"
        };
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(&origin, &token, ep, json!({})).await {
                Ok(val) => {
                    set_rows.set(val["rows"].as_array().cloned().unwrap_or_default());
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">{if is_surat { "Sekretariat PMKP · Korespondensi & Undangan" } else { "Sekretariat PMKP · Agenda & Kegiatan Rapat" }}</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("Data Aktif · {} tercatat", rows.get().len())}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_local_tick.update(|t| *t += 1)>"Muat Ulang"</button>
                </div>
            </header>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || invite_notice.get().map(|m| view! { <div class="chip success" style="margin-bottom:8px">{m}</div> })}

            <div class="qlw-toolbar">
                <div class="qlw-search-wrap">
                    <input type="search" class="qlw-search-input" placeholder="Cari judul, nomor surat, atau lokasi..." prop:value=move || search.get() on:input=move |ev| set_search.set(event_target_value(&ev)) />
                </div>
                <span class="qlw-row-counter">{move || format!("{} baris", rows.get().len())}</span>
            </div>

            <div class="qlw-table-wrap">
                {move || {
                    if loading.get() {
                        view! { <div class="empty-state"><p>"Memuat data sekretariat PMKP dari server…"</p></div> }.into_any()
                    } else {
                        let q = search.get().trim().to_lowercase();
                        let list: Vec<Value> = rows.get().into_iter().filter(|r| {
                            q.is_empty()
                                || str_field(r, "title").to_lowercase().contains(&q)
                                || str_field(r, "meeting_code").to_lowercase().contains(&q)
                                || str_field(r, "document_number").to_lowercase().contains(&q)
                        }).collect();
                        if list.is_empty() {
                            view! {
                                <div class="empty-state">
                                    <p>{if is_surat { "Belum ada surat/undangan tercatat . Klik '+ Tambah Surat' di kanan atas." } else { "Belum ada agenda rapat PMKP . Klik '+ Tambah Agenda' di kanan atas." }}</p>
                                </div>
                            }.into_any()
                        } else if is_surat {
                            view! {
                                <table class="qlw-table">
                                    <thead><tr><th>"Nomor Surat"</th><th>"Tanggal"</th><th>"Jenis"</th><th>"Perihal / Judul"</th><th>"Kegiatan Terkait"</th><th>"Status"</th></tr></thead>
                                    <tbody>
                                        {list.into_iter().map(|r| view! {
                                            <tr>
                                                <td class="qlw-num">{str_field(&r, "document_number")}</td>
                                                <td class="qlw-num">{str_field(&r, "document_date")}</td>
                                                <td><span class="chip info">{str_field(&r, "document_type")}</span></td>
                                                <td><strong>{str_field(&r, "title")}</strong></td>
                                                <td>{str_field(&r, "meeting_title")}</td>
                                                <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
                                            </tr>
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            }.into_any()
                        } else {
                            view! {
                                <table class="qlw-table">
                                    <thead><tr><th>"Kode"</th><th>"Tanggal"</th><th>"Jenis"</th><th>"Agenda / Judul Rapat"</th><th>"Lokasi"</th><th>"Hadir"</th><th>"Notulen"</th><th>"Status"</th><th>"Undangan Resmi"</th></tr></thead>
                                    <tbody>
                                        {list.into_iter().map(|r| {
                                            let has_min = r["has_minutes"].as_bool().unwrap_or(false);
                                            let mid = str_raw(&r, "id");
                                            let mtitle = str_field(&r, "title");
                                            let orig = origin_sv.get_value();
                                            let tok = token_sv.get_value();
                                            view! {
                                                <tr>
                                                    <td class="qlw-num">{str_field(&r, "meeting_code")}</td>
                                                    <td class="qlw-num">{str_field(&r, "meeting_date")}</td>
                                                    <td><span class="chip info">{str_field(&r, "meeting_type")}</span></td>
                                                    <td><strong>{mtitle.clone()}</strong></td>
                                                    <td>{str_field(&r, "location")}</td>
                                                    <td class="qlw-num">{num_field(&r, "attendee_count")}</td>
                                                    <td><span class={if has_min { "qlw-badge is-ok" } else { "qlw-badge is-neutral" }}>{if has_min { "Tersedia" } else { "Belum" }}</span></td>
                                                    <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
                                                    <td>
                                                        <crate::comms_workspace::SecretariatInviteDispatcher
                                                            meeting_id=mid
                                                            meeting_title=mtitle
                                                            api_origin=orig
                                                            auth_token=tok
                                                            on_done=Callback::new(move |msg| {
                                                                set_invite_notice.set(Some(msg));
                                                                set_local_tick.update(|t| *t += 1);
                                                            })
                                                        />
                                                    </td>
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

fn risk_badge_class(level: &str) -> &'static str {
    match level {
        "Sangat Tinggi" => "rr-badge rr-badge-vh",
        "Tinggi" => "rr-badge rr-badge-h",
        "Sedang" => "rr-badge rr-badge-m",
        "Rendah" => "rr-badge rr-badge-l",
        _ => "rr-badge rr-badge-vl",
    }
}

fn risk_cell_class(score: i32) -> &'static str {
    match score {
        20..=25 => "rr-cell-vh",
        15..=19 => "rr-cell-h",
        10..=14 => "rr-cell-m",
        5..=9 => "rr-cell-l",
        _ => "rr-cell-vl",
    }
}

/// Live 3-tab Manajemen Risiko Workspace (`register` | `connections` | `mitigation`) backed by Neon.
#[component]
pub fn RiskLiveWorkspace(
    tab: String,
    api_origin: String,
    auth_token: String,
    rooms: Signal<Vec<(i64, String)>>,
    is_superadmin: bool,
    default_room_id: Option<i64>,
    selected_year: ReadSignal<String>,
    selected_unit: ReadSignal<String>,
    refresh_tick: ReadSignal<u64>,
) -> impl IntoView {
    let active_tab = match tab.as_str() {
        "connections" => "connections".to_string(),
        "mitigation" => "mitigation".to_string(),
        _ => "register".to_string(),
    };
    let (data, set_data) = signal(Value::Null);
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (search, set_search) = signal(String::new());
    let (level_filter, set_level_filter) = signal(String::new());
    let (local_tick, set_local_tick) = signal(0u64);
    let (linking_id, set_linking_id) = signal(Option::<String>::None);

    let tab_sv = StoredValue::new(active_tab.clone());
    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let yr = parse_year_num(&selected_year.get());
        let unit = selected_unit.get();
        let rm_list = rooms.get();
        let room_id = resolve_room_id(&rm_list, &unit, is_superadmin, default_room_id);
        let _r1 = refresh_tick.get();
        let _r2 = local_tick.get();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let ep = match tab_sv.get_value().as_str() {
            "connections" => "/api/v1/risk/connections/list",
            "mitigation" => "/api/v1/risk/mitigation/list",
            _ => "/api/v1/risk/register/list",
        };
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                ep,
                json!({ "profile_year": yr, "room_id": room_id }),
            )
            .await
            {
                Ok(val) => {
                    set_data.set(val);
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    let heading = match active_tab.as_str() {
        "connections" => "Manajemen Risiko · Konektor Risiko & Sinyal Indikator",
        "mitigation" => "Manajemen Risiko · Rencana Tindak Pengendalian (Mitigasi)",
        _ => "Manajemen Risiko · Risk Register",
    };

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">{heading}</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("Data Aktif · Tahun {} · {}", selected_year.get(), selected_unit.get())}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_local_tick.update(|t| *t += 1)>"Muat Ulang"</button>
                </div>
            </header>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice.get().map(|m| view! { <div class="chip success">{m}</div> })}

            {move || {
                if loading.get() {
                    return view! { <div class="empty-state"><p>"Memuat data manajemen risiko dari server…"</p></div> }.into_any();
                }
                let val = data.get();
                match tab_sv.get_value().as_str() {
                    "connections" => {
                        let links = val["indicator_links"].as_array().cloned().unwrap_or_default();
                        let rels = val["risk_relationships"].as_array().cloned().unwrap_or_default();
                        let signals = val["signals"].as_array().cloned().unwrap_or_default();
                        view! {
                            <section class="qlw-kpi-strip">
                                <article class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Sinyal Indikator Bermasalah"</span>
                                    <strong class="qlw-kpi-value is-warn">{signals.len()}</strong>
                                    <span class="qlw-kpi-sub">"R01 Komplain · R02 IT · R28 SPI · BHP/Linen"</span>
                                </article>
                                <article class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Tautan Indikator ↔ Risiko"</span>
                                    <strong class="qlw-kpi-value is-ok">{links.len()}</strong>
                                    <span class="qlw-kpi-sub">"Tersimpan di indicator_review_links"</span>
                                </article>
                                <article class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Relasi Antar Risiko"</span>
                                    <strong class="qlw-kpi-value">{rels.len()}</strong>
                                    <span class="qlw-kpi-sub">"Tersimpan di risk_relationships"</span>
                                </article>
                            </section>

                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 10px;font-size:15px">"Sinyal Otomatis Indikator Bermasalah (Siap Ditautkan ke Risk Register)"</h3>
                                {if signals.is_empty() {
                                    view! { <div class="empty-state"><p>"Tidak ada sinyal indikator bermasalah aktif pada periode ini."</p></div> }.into_any()
                                } else {
                                    view! {
                                        <div class="qlw-table-wrap">
                                            <table class="qlw-table">
                                                <thead><tr><th>"Sumber"</th><th>"Kode"</th><th>"Unit"</th><th>"Indikator"</th><th>"Tidak Patuh / Total"</th><th>"Aksi"</th></tr></thead>
                                                <tbody>
                                                    {signals.into_iter().map(|s| {
                                                        let ind_id = str_raw(&s, "indicator_id");
                                                        let ind_id_btn = ind_id.clone();
                                                        let ind_id_dis = ind_id.clone();
                                                        view! {
                                                            <tr>
                                                                <td><span class="chip info">{str_field(&s, "signal_source")}</span></td>
                                                                <td class="qlw-num">{str_field(&s, "code")}</td>
                                                                <td>{str_field(&s, "unit_name")}</td>
                                                                <td>{str_field(&s, "title")}</td>
                                                                <td><span class="qlw-badge is-warn">{format!("{} / {}", num_field(&s, "non_compliant"), num_field(&s, "total"))}</span></td>
                                                                <td>
                                                                    <button
                                                                        type="button"
                                                                        class="aureka-link-btn"
                                                                        disabled=move || linking_id.get().as_deref() == Some(ind_id_dis.as_str())
                                                                        on:click=move |_| {
                                                                            let iid = ind_id_btn.clone();
                                                                            let origin = origin_sv.get_value();
                                                                            let token = token_sv.get_value();
                                                                            set_linking_id.set(Some(iid.clone()));
                                                                            set_err_msg.set(None);
                                                                            set_notice.set(None);
                                                                            spawn_local(async move {
                                                                                match api_post(&origin, &token, "/api/v1/risk/connections/link", json!({ "indicator_id": iid })).await {
                                                                                    Ok(resp) => {
                                                                                        set_notice.set(Some(resp["message"].as_str().unwrap_or("Tautan disimpan .").to_string()));
                                                                                        set_linking_id.set(None);
                                                                                        set_local_tick.update(|t| *t += 1);
                                                                                    }
                                                                                    Err(e) => {
                                                                                        set_err_msg.set(Some(e));
                                                                                        set_linking_id.set(None);
                                                                                    }
                                                                                }
                                                                            });
                                                                        }
                                                                    >"+ Tautkan ke Risiko"</button>
                                                                </td>
                                                            </tr>
                                                        }
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        </div>
                                    }.into_any()
                                }}
                            </section>

                            {(!links.is_empty()).then(|| view! {
                                <section class="card" style="padding:16px">
                                    <h3 style="margin:0 0 10px;font-size:15px">"Tautan Indikator ↔ Risk Register Aktif"</h3>
                                    <div class="qlw-table-wrap">
                                        <table class="qlw-table">
                                            <thead><tr><th>"Indikator"</th><th>"Risiko Tertaut"</th><th>"Rasional"</th><th>"Status"</th></tr></thead>
                                            <tbody>
                                                {links.into_iter().map(|l| view! {
                                                    <tr>
                                                        <td><strong>{format!("{} · {}", str_field(&l, "indicator_code"), str_field(&l, "indicator_title"))}</strong></td>
                                                        <td>{format!("{} · {}", str_field(&l, "risk_code"), str_field(&l, "risk_event"))}</td>
                                                        <td>{str_field(&l, "rationale")}</td>
                                                        <td><span class="qlw-badge is-ok">{str_field(&l, "status")}</span></td>
                                                    </tr>
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                </section>
                            })}
                        }.into_any()
                    }
                    "mitigation" => {
                        let list = val["rows"].as_array().cloned().unwrap_or_default();
                        view! {
                            <section class="qlw-kpi-strip">
                                <article class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Total Rencana Mitigasi (RTP)"</span>
                                    <strong class="qlw-kpi-value">{list.len()}</strong>
                                    <span class="qlw-kpi-sub">"Alur persetujuan Kabid → Direktur → Dewas"</span>
                                </article>
                            </section>
                            <div class="qlw-table-wrap">
                                {if list.is_empty() {
                                    view! { <div class="empty-state"><p>"Belum ada Rencana Mitigasi Risiko . Klik '+ Tambah Mitigasi' di kanan atas."</p></div> }.into_any()
                                } else {
                                    view! {
                                        <table class="qlw-table">
                                            <thead><tr><th>"Kode RTP"</th><th>"Judul Mitigasi"</th><th>"Unit"</th><th>"Penanggung Jawab"</th><th>"Target Waktu"</th><th>"Target Residual (L×I)"</th><th>"Status Persetujuan"</th></tr></thead>
                                            <tbody>
                                                {list.into_iter().map(|r| view! {
                                                    <tr>
                                                        <td class="qlw-num">{str_field(&r, "plan_code")}</td>
                                                        <td><strong>{str_field(&r, "title")}</strong></td>
                                                        <td>{str_field(&r, "unit_name")}</td>
                                                        <td>{str_field(&r, "owner_name")}</td>
                                                        <td class="qlw-num">{str_field(&r, "target_date")}</td>
                                                        <td class="qlw-num">{format!("{} × {}", num_field(&r, "target_likelihood"), num_field(&r, "target_impact"))}</td>
                                                        <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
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
                        // register (Live Neon + 5x5 Heatmap)
                        let all = val["rows"].as_array().cloned().unwrap_or_default();
                        let extreme = all.iter().filter(|r| r["risk_level"].as_str() == Some("Sangat Tinggi")).count();
                        let high = all.iter().filter(|r| r["risk_level"].as_str() == Some("Tinggi")).count();
                        let med = all.iter().filter(|r| r["risk_level"].as_str() == Some("Sedang")).count();
                        let q = search.get().trim().to_lowercase();
                        let lf = level_filter.get();
                        let filtered: Vec<Value> = all.iter().filter(|r| {
                            (lf.is_empty() || r["risk_level"].as_str() == Some(lf.as_str()))
                                && (q.is_empty()
                                    || str_field(r, "risk_event").to_lowercase().contains(&q)
                                    || str_field(r, "unit_name").to_lowercase().contains(&q)
                                    || str_field(r, "category").to_lowercase().contains(&q))
                        }).cloned().collect();
                        let all_for_matrix = all.clone();

                        view! {
                            <section class="qlw-kpi-strip">
                                <article class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Total Risk Register"</span>
                                    <strong class="qlw-kpi-value">{all.len()}</strong>
                                    <span class="qlw-kpi-sub">"Data Register Risiko Aktif"</span>
                                </article>
                                <article class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Sangat Tinggi / Ekstrem"</span>
                                    <strong class="qlw-kpi-value is-warn">{extreme}</strong>
                                    <span class="qlw-kpi-sub">"Skor 20–25 (prioritas segera)"</span>
                                </article>
                                <article class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Risiko Tinggi"</span>
                                    <strong class="qlw-kpi-value is-warn">{high}</strong>
                                    <span class="qlw-kpi-sub">"Skor 15–19"</span>
                                </article>
                                <article class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Risiko Sedang"</span>
                                    <strong class="qlw-kpi-value">{med}</strong>
                                    <span class="qlw-kpi-sub">"Skor 10–14"</span>
                                </article>
                            </section>

                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 10px;font-size:15px">"Matriks Peta Risiko 5×5"</h3>
                                <div class="table-scroll">
                                    <table class="portal-table">
                                        <thead>
                                            <tr>
                                                <th>"Probabilitas \\ Dampak"</th>
                                                <th>"1 · Tidak Signifikan"</th>
                                                <th>"2 · Kecil"</th>
                                                <th>"3 · Sedang"</th>
                                                <th>"4 · Besar"</th>
                                                <th>"5 · Katastropik"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {(1..=5).rev().map(|prob| {
                                                let all_m = all_for_matrix.clone();
                                                view! {
                                                    <tr>
                                                        <td><strong>{format!("P{prob}")}</strong></td>
                                                        {(1..=5).map(|imp| {
                                                            let sc = aureka_engine::catalog_rules::calculate_risk_score(prob, imp).unwrap_or(1);
                                                            let cnt = all_m.iter().filter(|r| num_field(r, "likelihood") == i64::from(prob) && num_field(r, "impact") == i64::from(imp)).count();
                                                            view! {
                                                                <td class=risk_cell_class(sc)>
                                                                    <span class="tabular-nums">{format!("{sc} ({cnt})")}</span>
                                                                </td>
                                                            }
                                                        }).collect_view()}
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            </section>

                            <div class="qlw-toolbar">
                                <div class="qlw-search-wrap">
                                    <input type="search" class="qlw-search-input" placeholder="Cari pernyataan risiko, unit, atau kategori..." prop:value=move || search.get() on:input=move |ev| set_search.set(event_target_value(&ev)) />
                                </div>
                                <select class="qlw-select" aria-label="Filter Grading" prop:value=move || level_filter.get() on:change=move |ev| set_level_filter.set(event_target_value(&ev))>
                                    <option value="">"Semua Level"</option>
                                    <option value="Sangat Tinggi">"Sangat Tinggi"</option>
                                    <option value="Tinggi">"Tinggi"</option>
                                    <option value="Sedang">"Sedang"</option>
                                    <option value="Rendah">"Rendah"</option>
                                    <option value="Sangat Rendah">"Sangat Rendah"</option>
                                </select>
                            </div>

                            <div class="qlw-table-wrap">
                                {if filtered.is_empty() {
                                    view! {
                                        <div class="empty-state">
                                            <p>"Belum ada entri di Risk Register Neon untuk filter ini. Klik '+ Tambah Risiko' di kanan atas atau buka tab 'Konektor Risiko' untuk menarik sinyal indikator bermasalah."</p>
                                        </div>
                                    }.into_any()
                                } else {
                                    view! {
                                        <table class="qlw-table">
                                            <thead><tr><th>"Kode"</th><th>"Unit"</th><th>"Kategori"</th><th>"Pernyataan Risiko"</th><th>"L × I"</th><th>"Skor"</th><th>"Grading"</th><th>"Status"</th></tr></thead>
                                            <tbody>
                                                {filtered.into_iter().map(|r| {
                                                    let lvl = str_field(&r, "risk_level");
                                                    let bcls = risk_badge_class(&lvl);
                                                    view! {
                                                        <tr>
                                                            <td class="qlw-num">{str_field(&r, "risk_code")}</td>
                                                            <td>{str_field(&r, "unit_name")}</td>
                                                            <td>{str_field(&r, "category")}</td>
                                                            <td><strong>{str_field(&r, "risk_event")}</strong></td>
                                                            <td class="qlw-num">{format!("{} × {}", num_field(&r, "likelihood"), num_field(&r, "impact"))}</td>
                                                            <td class="qlw-num">{num_field(&r, "risk_score")}</td>
                                                            <td><span class=bcls>{lvl}</span></td>
                                                            <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
                                                        </tr>
                                                    }
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    }.into_any()
                                }}
                            </div>
                        }.into_any()
                    }
                }
            }}
        </div>
    }
}

#[component]
pub fn SpmLiveWorkspace(
    api_origin: String,
    auth_token: String,
    selected_year: ReadSignal<String>,
    refresh_tick: ReadSignal<u64>,
) -> impl IntoView {
    let (rows, set_rows) = signal(Vec::<Value>::new());
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (search, set_search) = signal(String::new());
    let (local_tick, set_local_tick) = signal(0u64);

    // Inline quick monthly measurement save
    let (selected_spm_id, set_selected_spm_id) = signal(String::new());
    let (month_in, set_month_in) = signal("12".to_string());
    let (num_in, set_num_in) = signal(String::new());
    let (den_in, set_den_in) = signal(String::new());
    let (saving, set_saving) = signal(false);
    let (notice, set_notice) = signal(Option::<String>::None);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let yr = parse_year_num(&selected_year.get());
        let _r1 = refresh_tick.get();
        let _r2 = local_tick.get();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/ops/spm/list",
                json!({ "profile_year": yr }),
            )
            .await
            {
                Ok(val) => {
                    set_rows.set(val["rows"].as_array().cloned().unwrap_or_default());
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    let save_spm = move |_| {
        let ind_id = selected_spm_id.get_untracked();
        if ind_id.is_empty() {
            set_err_msg.set(Some("Pilih indikator SPM terlebih dahulu.".to_string()));
            return;
        }
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let yr = parse_year_num(&selected_year.get_untracked());
        let mo = month_in.get_untracked();
        let nu = num_in.get_untracked();
        let de = den_in.get_untracked();
        set_saving.set(true);
        set_err_msg.set(None);
        set_notice.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/ops/spm/save",
                json!({ "indicator_id": ind_id, "profile_year": yr, "period_month": mo, "numerator": nu, "denominator": de }),
            )
            .await
            {
                Ok(resp) => {
                    set_saving.set(false);
                    set_notice.set(Some(resp["message"].as_str().unwrap_or("SPM tersimpan.").to_string()));
                    set_num_in.set(String::new());
                    set_den_in.set(String::new());
                    set_local_tick.update(|t| *t += 1);
                }
                Err(e) => {
                    set_saving.set(false);
                    set_err_msg.set(Some(e));
                }
            }
        });
    };

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">"Standar Pelayanan Minimal (SPM) Bulanan"</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("Data Aktif · {} indikator SPM · Tahun {}", rows.get().len(), selected_year.get())}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_local_tick.update(|t| *t += 1)>"Muat Ulang"</button>
                </div>
            </header>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice.get().map(|m| view! { <div class="chip success">{m}</div> })}

            <section class="card" style="padding:16px">
                <h3 style="margin:0 0 10px;font-size:15px">"Input Cepat Pengukuran SPM Bulanan"</h3>
                <div class="aureka-form-grid">
                    <label class="aureka-field" style="grid-column:1 / -1">
                        <span>"Indikator SPM"</span>
                        <select prop:value=move || selected_spm_id.get() on:change=move |ev| set_selected_spm_id.set(event_target_value(&ev))>
                            <option value="">"— Pilih indikator SPM —"</option>
                            {move || rows.get().into_iter().map(|r| {
                                let id = str_raw(&r, "id");
                                let lbl = format!("{} · {} ({})", str_field(&r, "code"), str_field(&r, "title"), str_field(&r, "group_name"));
                                view! { <option value=id>{lbl}</option> }
                            }).collect_view()}
                        </select>
                    </label>
                    <label class="aureka-field">
                        <span>"Bulan (1–12)"</span>
                        <input type="number" min="1" max="12" prop:value=move || month_in.get() on:input=move |ev| set_month_in.set(event_target_value(&ev)) />
                    </label>
                    <label class="aureka-field">
                        <span>"Numerator"</span>
                        <input type="number" min="0" placeholder="0" prop:value=move || num_in.get() on:input=move |ev| set_num_in.set(event_target_value(&ev)) />
                    </label>
                    <label class="aureka-field">
                        <span>"Denominator"</span>
                        <input type="number" min="0" placeholder="0" prop:value=move || den_in.get() on:input=move |ev| set_den_in.set(event_target_value(&ev)) />
                    </label>
                </div>
                <div class="actions" style="margin-top:10px">
                    <button type="button" class="btn primary" disabled=move || saving.get() on:click=save_spm>
                        {move || if saving.get() { "Menyimpan..." } else { "Simpan Pengukuran SPM" }}
                    </button>
                </div>
            </section>

            <div class="qlw-toolbar">
                <div class="qlw-search-wrap">
                    <input type="search" class="qlw-search-input" placeholder="Cari kode SPM, kelompok layanan, judul, atau unit..." prop:value=move || search.get() on:input=move |ev| set_search.set(event_target_value(&ev)) />
                </div>
                <span class="qlw-row-counter">{move || format!("{} indikator", rows.get().len())}</span>
            </div>

            <div class="qlw-table-wrap">
                {move || {
                    if loading.get() {
                        view! { <div class="empty-state"><p>"Memuat katalog & kalkulasi SPM dari server…"</p></div> }.into_any()
                    } else {
                        let q = search.get().trim().to_lowercase();
                        let list: Vec<Value> = rows.get().into_iter().filter(|r| {
                            q.is_empty()
                                || str_field(r, "code").to_lowercase().contains(&q)
                                || str_field(r, "title").to_lowercase().contains(&q)
                                || str_field(r, "group_name").to_lowercase().contains(&q)
                                || str_field(r, "room_name").to_lowercase().contains(&q)
                        }).collect();
                        view! {
                            <table class="qlw-table">
                                <thead><tr><th>"Kode"</th><th>"Kelompok Layanan"</th><th>"Indikator SPM"</th><th>"Unit Pemilik"</th><th>"Sumber"</th><th>"Target"</th><th>"Capaian"</th></tr></thead>
                                <tbody>
                                    {list.into_iter().map(|r| {
                                        let mode = str_field(&r, "source_mode");
                                        let mcls = if mode == "Auto" { "qlw-badge is-ok" } else { "qlw-badge is-neutral" };
                                        let rate = f64_opt(&r, "rate").map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string());
                                        view! {
                                            <tr>
                                                <td class="qlw-num">{str_field(&r, "code")}</td>
                                                <td>{str_field(&r, "group_name")}</td>
                                                <td><strong>{str_field(&r, "title")}</strong></td>
                                                <td>{str_field(&r, "room_name")}</td>
                                                <td><span class=mcls>{mode}</span></td>
                                                <td class="qlw-num">{str_field(&r, "target_text")}</td>
                                                <td class="qlw-num">{rate}</td>
                                            </tr>
                                        }
                                    }).collect_view()}
                                </tbody>
                            </table>
                        }.into_any()
                    }
                }}
            </div>
        </div>
    }
}

async fn parse_staff_file_via_browser(file: web_sys::File) -> Result<Value, String> {
    let win = web_sys::window().ok_or_else(|| "Window browser tidak tersedia.".to_string())?;
    let importer =
        js_sys::Reflect::get(&win, &JsValue::from_str("AurekaStaffImporter")).map_err(|_| {
            "Engine pembaca Excel browser belum dimuat. Muat ulang halaman.".to_string()
        })?;
    if importer.is_undefined() || importer.is_null() {
        return Err("Engine pembaca Excel browser belum dimuat. Muat ulang halaman.".to_string());
    }
    let parse_fn = js_sys::Reflect::get(&importer, &JsValue::from_str("parseFile"))
        .ok()
        .and_then(|v| v.dyn_into::<js_sys::Function>().ok())
        .ok_or_else(|| "Fungsi parseFile tidak ditemukan pada engine browser.".to_string())?;
    let promise_val = parse_fn
        .call1(&importer, &file)
        .map_err(|_| "Gagal memulai pembacaan berkas di browser.".to_string())?;
    let promise: js_sys::Promise = promise_val
        .dyn_into()
        .map_err(|_| "Engine browser tidak mengembalikan Promise yang valid.".to_string())?;
    let parsed_js = JsFuture::from(promise).await.map_err(|e| {
        js_sys::Reflect::get(&e, &JsValue::from_str("message"))
            .ok()
            .and_then(|m| m.as_string())
            .unwrap_or_else(|| "Format file Excel (.xlsx) atau CSV tidak dapat dibaca.".to_string())
    })?;
    let json_str = js_sys::JSON::stringify(&parsed_js)
        .map_err(|_| "Gagal mengonversi hasil pembacaan browser ke JSON.".to_string())?
        .as_string()
        .unwrap_or_default();
    serde_json::from_str::<Value>(&json_str)
        .map_err(|e| format!("Struktur data impor tidak valid: {e}"))
}

fn staff_status_badge_class(group: &str) -> &'static str {
    match group {
        "PNS" => "sdm-badge is-pns",
        "PPPK" | "PPPK Paruh Waktu" => "sdm-badge is-pppk",
        "THL" => "sdm-badge is-thl",
        "Dokter Tamu" => "sdm-badge is-guest",
        "Outsourcing" => "sdm-badge is-out",
        _ => "sdm-badge",
    }
}

#[component]
pub fn WorkforceLiveWorkspace(
    tab: String,
    api_origin: String,
    auth_token: String,
    selected_year: ReadSignal<String>,
    refresh_tick: ReadSignal<u64>,
) -> impl IntoView {
    let is_team = tab == "team";
    let (rows, set_rows) = signal(Vec::<Value>::new());
    let (detected, set_detected) = signal(Vec::<Value>::new());
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (notice_msg, set_notice_msg) = signal(Option::<String>::None);
    let (search, set_search) = signal(String::new());
    let (group_filter, set_group_filter) = signal("all".to_string());
    let (prof_filter, set_prof_filter) = signal("all".to_string());
    let (unit_filter, set_unit_filter) = signal("all".to_string());
    let (page, set_page) = signal(1usize);
    let (local_tick, set_local_tick) = signal(0u64);

    // Browser-engine Excel/CSV importer state
    let (show_import, set_show_import) = signal(false);
    let (import_mode, set_import_mode) = signal("replace".to_string());
    let (import_parsing, set_import_parsing) = signal(false);
    let (import_uploading, set_import_uploading) = signal(false);
    let (import_progress, set_import_progress) = signal(String::new());
    let (import_err, set_import_err) = signal(Option::<String>::None);
    let (parsed_preview, set_parsed_preview) = signal(Option::<Value>::None);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let yr = parse_year_num(&selected_year.get());
        let _r1 = refresh_tick.get();
        let _r2 = local_tick.get();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let ep = if is_team {
            "/api/v1/ops/staff/assignments/list"
        } else {
            "/api/v1/ops/staff/list"
        };
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            let body = if is_team {
                json!({ "profile_year": yr })
            } else {
                json!({ "profile_year": yr, "limit": 50, "offset": 0 })
            };
            match api_post(&origin, &token, ep, body).await {
                Ok(val) => {
                    set_rows.set(val["rows"].as_array().cloned().unwrap_or_default());
                    set_detected.set(val["detected"].as_array().cloned().unwrap_or_default());
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    let on_select_import_file = move |ev: web_sys::Event| {
        let Some(input) = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(files) = input.files() else { return };
        let Some(file) = files.get(0) else { return };
        set_import_err.set(None);
        set_parsed_preview.set(None);
        set_import_parsing.set(true);
        set_import_progress.set(format!("Membaca {} dengan engine browser...", file.name()));
        spawn_local(async move {
            match parse_staff_file_via_browser(file).await {
                Ok(parsed) => {
                    let count = parsed["total_rows"].as_u64().unwrap_or(0);
                    if count == 0 {
                        set_import_err.set(Some(
                            "Tidak ada baris pegawai valid yang ditemukan. Pastikan terdapat kolom Nama pada header tabel."
                                .to_string(),
                        ));
                    } else {
                        set_parsed_preview.set(Some(parsed));
                    }
                    set_import_progress.set(String::new());
                    set_import_parsing.set(false);
                }
                Err(e) => {
                    set_import_err.set(Some(e));
                    set_import_progress.set(String::new());
                    set_import_parsing.set(false);
                }
            }
        });
    };

    let on_commit_import = move |_| {
        let Some(parsed) = parsed_preview.get_untracked() else {
            return;
        };
        let all_rows = parsed["rows"].as_array().cloned().unwrap_or_default();
        if all_rows.is_empty() {
            return;
        }
        let source_year = parsed["source_year"].as_i64().unwrap_or(2027);
        let mode = import_mode.get_untracked();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();

        set_import_uploading.set(true);
        set_import_err.set(None);
        set_notice_msg.set(None);

        spawn_local(async move {
            let chunk_size = 80usize;
            let total = all_rows.len();
            let total_batches = total.div_ceil(chunk_size);
            let keep_codes: Vec<String> = all_rows
                .iter()
                .filter_map(|r| r["employee_code"].as_str().map(str::to_string))
                .collect();

            let mut total_upserted = 0i64;
            let mut total_deleted = 0i64;
            let mut total_archived = 0i64;

            for (idx, chunk) in all_rows.chunks(chunk_size).enumerate() {
                let is_last = idx + 1 == total_batches;
                let done_so_far = ((idx + 1) * chunk_size).min(total);
                set_import_progress.set(format!(
                    "Mengimpor batch {}/{} ({}/{} pegawai)...",
                    idx + 1,
                    total_batches,
                    done_so_far,
                    total
                ));

                let mut payload = json!({
                    "mode": mode,
                    "source_year": source_year,
                    "batch_index": idx,
                    "total_batches": total_batches,
                    "finalize_replace": is_last && mode == "replace",
                    "rows": chunk
                });
                if is_last && mode == "replace" {
                    payload["keep_codes"] = json!(keep_codes);
                }

                match api_post(&origin, &token, "/api/v1/ops/staff/import", payload).await {
                    Ok(resp) => {
                        total_upserted += resp["upserted"].as_i64().unwrap_or(chunk.len() as i64);
                        total_deleted += resp["deleted"].as_i64().unwrap_or(0);
                        total_archived += resp["archived"].as_i64().unwrap_or(0);
                    }
                    Err(e) => {
                        set_import_err.set(Some(format!(
                            "Impor berhenti di batch {}/{}: {}",
                            idx + 1,
                            total_batches,
                            e
                        )));
                        set_import_uploading.set(false);
                        set_import_progress.set(String::new());
                        return;
                    }
                }
            }

            let summary = if mode == "replace" {
                format!(
                    "Impor selesai: {} pegawai aktif diperbarui ({} data lama dibersihkan, {} diarsipkan karena terikat catatan klinis).",
                    total_upserted, total_deleted, total_archived
                )
            } else {
                format!(
                    "Impor selesai: {} pegawai berhasil digabungkan ke Direktori SDM.",
                    total_upserted
                )
            };
            set_notice_msg.set(Some(summary));
            set_parsed_preview.set(None);
            set_show_import.set(false);
            set_import_progress.set(String::new());
            set_import_uploading.set(false);
            set_page.set(1);
            set_local_tick.update(|t| *t += 1);
        });
    };

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">
                            {if is_team {
                                "SDM · Matriks Tim & Penugasan PIC (38 Unit)"
                            } else {
                                "Direktori Sumber Daya Manusia"
                            }}
                        </h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>
                                {move || if is_team {
                                    format!("{} unit kerja terpetakan", rows.get().len())
                                } else {
                                    format!("{} pegawai aktif · RSUD Sultan Syarif Mohamad Alkadrie", rows.get().len())
                                }}
                            </span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    {(!is_team).then(|| view! {
                        <button
                            type="button"
                            class="qlw-btn qlw-btn-primary"
                            on:click=move |_| {
                                set_import_err.set(None);
                                set_show_import.update(|v| *v = !*v);
                            }
                        >
                            {move || if show_import.get() { "Tutup Panel Impor" } else { "Impor Excel / CSV" }}
                        </button>
                    })}
                    <button
                        type="button"
                        class="qlw-btn qlw-btn-outline"
                        on:click=move |_| set_local_tick.update(|t| *t += 1)
                    >
                        "Muat Ulang"
                    </button>
                </div>
            </header>

            {move || err_msg.get().map(|e| view! {
                <div class="qlw-error-banner" role="alert"><span>{e}</span></div>
            })}

            {move || notice_msg.get().map(|m| view! {
                <div class="sdm-notice-banner" role="status">
                    <span>{m}</span>
                    <button type="button" class="sdm-notice-close" on:click=move |_| set_notice_msg.set(None)>"×"</button>
                </div>
            })}

            {move || (!is_team && show_import.get()).then(|| view! {
                <section class="card sdm-import-panel" aria-label="Impor Data SDM dengan Engine Browser">
                    <div>
                        <div>
                            <h3 class="sdm-import-title">"Impor Data Pegawai (Engine Browser)"</h3>
                            <p class="sdm-import-sub">
                                "Membaca langsung berkas Excel multi-sheet (.xlsx) seperti format Pegawai RSUD SSMA atau CSV di browser Anda — hanya data bersih yang diimpor ke AUREKA."
                            </p>
                        </div>
                    </div>

                    <div class="sdm-import-controls">
                        <label class="sdm-file-drop">
                            <span class="sdm-file-drop-label">"Pilih File Excel (.xlsx) atau CSV"</span>
                            <span class="sdm-file-drop-hint">"Mendukung multi-sheet (ASN, THL, Outsourcing, Dokter Tamu) · Tanpa kirim file mentah"</span>
                            <input
                                type="file"
                                accept=".xlsx,.csv,.tsv"
                                disabled=move || import_parsing.get() || import_uploading.get()
                                on:change=on_select_import_file
                            />
                        </label>

                        <div>
                            <label class="sdm-mode-label">
                                <span>"Mode Impor"</span>
                                <select
                                    prop:value=move || import_mode.get()
                                    disabled=move || import_uploading.get()
                                    on:change=move |ev| set_import_mode.set(event_target_value(&ev))
                                >
                                    <option value="replace">"Gantikan Seluruh Data SDM (Sinkronisasi Penuh)"</option>
                                    <option value="merge">"Gabung & Perbarui Berdasarkan NIP / Kode"</option>
                                </select>
                            </label>
                            <p class="sdm-mode-hint">
                                {move || if import_mode.get() == "replace" {
                                    "Data pegawai lama yang tidak ada di berkas baru akan dibersihkan (atau diarsipkan aman jika terikat logbook/penilaian)."
                                } else {
                                    "Menambahkan pegawai baru dan memperbarui pegawai yang sudah ada tanpa menghapus data lama."
                                }}
                            </p>
                        </div>
                    </div>

                    {move || (!import_progress.get().is_empty()).then(|| view! {
                        <div class="sdm-import-progress" role="status">{import_progress.get()}</div>
                    })}

                    {move || import_err.get().map(|e| view! {
                        <div class="qlw-error-banner" role="alert"><span>{e}</span></div>
                    })}

                    {move || parsed_preview.get().map(|parsed| {
                        let fname = str_raw(&parsed, "filename");
                        let total = parsed["total_rows"].as_u64().unwrap_or(0);
                        let yr = parsed["source_year"].as_u64().unwrap_or(2027);
                        let sheets = parsed["sheets"].as_array().cloned().unwrap_or_default();
                        let sample: Vec<Value> = parsed["rows"]
                            .as_array()
                            .map(|a| a.iter().take(5).cloned().collect())
                            .unwrap_or_default();
                        view! {
                            <div class="sdm-preview-box">
                                <div class="sdm-preview-meta">
                                    <strong>{format!("{fname} · {total} pegawai terbaca (Periode {yr})")}</strong>
                                    <div class="sdm-sheet-chips">
                                        {sheets.into_iter().map(|sh| {
                                            let sname = str_raw(&sh, "name");
                                            let scount = sh["count"].as_u64().unwrap_or(0);
                                            view! { <span class="sdm-sheet-chip">{format!("{sname}: {scount}")}</span> }
                                        }).collect_view()}
                                    </div>
                                </div>

                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead>
                                            <tr>
                                                <th>"NIP / Kode"</th>
                                                <th>"Nama Lengkap"</th>
                                                <th>"Jabatan"</th>
                                                <th>"Unit Kerja"</th>
                                                <th>"Profesi"</th>
                                                <th>"Status"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {sample.into_iter().map(|r| {
                                                let grp = str_raw(&r, "staff_group");
                                                let grp_cls = staff_status_badge_class(&grp);
                                                view! {
                                                    <tr>
                                                        <td class="qlw-num">{str_field(&r, "employee_code")}</td>
                                                        <td><strong>{str_field(&r, "display_name")}</strong></td>
                                                        <td>{str_field(&r, "position_title")}</td>
                                                        <td>{str_field(&r, "source_unit")}</td>
                                                        <td>{str_field(&r, "profession_group")}</td>
                                                        <td><span class=grp_cls>{grp}</span></td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>

                                <div class="sdm-preview-actions">
                                    <button
                                        type="button"
                                        class="qlw-btn qlw-btn-primary"
                                        disabled=move || import_uploading.get()
                                        on:click=on_commit_import
                                    >
                                        {move || if import_uploading.get() {
                                            "Mengimpor ke AUREKA...".to_string()
                                        } else {
                                            format!("Impor {total} Data Pegawai ke AUREKA")
                                        }}
                                    </button>
                                    <button
                                        type="button"
                                        class="qlw-btn qlw-btn-outline"
                                        disabled=move || import_uploading.get()
                                        on:click=move |_| set_parsed_preview.set(None)
                                    >
                                        "Batal"
                                    </button>
                                </div>
                            </div>
                        }
                    })}
                </section>
            })}

            {move || (!is_team && !loading.get()).then(|| {
                let all = rows.get();
                let total = all.len();
                let pns = all.iter().filter(|r| str_raw(r, "staff_group") == "PNS").count();
                let pppk = all.iter().filter(|r| {
                    let g = str_raw(r, "staff_group");
                    g == "PPPK" || g == "PPPK Paruh Waktu"
                }).count();
                let thl = all.iter().filter(|r| str_raw(r, "staff_group") == "THL").count();
                let outs = all.iter().filter(|r| str_raw(r, "staff_group") == "Outsourcing").count();
                let tamu = all.iter().filter(|r| str_raw(r, "staff_group") == "Dokter Tamu").count();
                view! {
                    <div class="sdm-kpi-grid" aria-label="Ringkasan Komposisi SDM">
                        <div class="sdm-kpi-card is-primary">
                            <span class="sdm-kpi-label">"Total SDM Aktif"</span>
                            <strong class="sdm-kpi-value">{total}</strong>
                        </div>
                        <div class="sdm-kpi-card">
                            <span class="sdm-kpi-label">"PNS"</span>
                            <strong class="sdm-kpi-value">{pns}</strong>
                        </div>
                        <div class="sdm-kpi-card">
                            <span class="sdm-kpi-label">"PPPK & Paruh Waktu"</span>
                            <strong class="sdm-kpi-value">{pppk}</strong>
                        </div>
                        <div class="sdm-kpi-card">
                            <span class="sdm-kpi-label">"Non-ASN (THL)"</span>
                            <strong class="sdm-kpi-value">{thl}</strong>
                        </div>
                        <div class="sdm-kpi-card">
                            <span class="sdm-kpi-label">"Outsourcing"</span>
                            <strong class="sdm-kpi-value">{outs}</strong>
                        </div>
                        <div class="sdm-kpi-card">
                            <span class="sdm-kpi-label">"Dokter Tamu"</span>
                            <strong class="sdm-kpi-value">{tamu}</strong>
                        </div>
                    </div>
                }
            })}

            <div class="sdm-filter-bar">
                <div class="qlw-search-wrap sdm-search-grow">
                    <input
                        type="search"
                        class="qlw-search-input"
                        placeholder={if is_team { "Cari nama unit kerja atau PIC..." } else { "Cari nama, NIP/kode, jabatan, atau unit kerja..." }}
                        prop:value=move || search.get()
                        on:input=move |ev| {
                            set_search.set(event_target_value(&ev));
                            set_page.set(1);
                        }
                    />
                </div>
                {(!is_team).then(|| view! {
                    <select
                        class="sdm-filter-select"
                        aria-label="Filter Status Kepegawaian"
                        prop:value=move || group_filter.get()
                        on:change=move |ev| {
                            set_group_filter.set(event_target_value(&ev));
                            set_page.set(1);
                        }
                    >
                        <option value="all">"Semua Status"</option>
                        <option value="PNS">"PNS"</option>
                        <option value="PPPK">"PPPK"</option>
                        <option value="PPPK Paruh Waktu">"PPPK Paruh Waktu"</option>
                        <option value="THL">"THL (Non-ASN)"</option>
                        <option value="Outsourcing">"Outsourcing"</option>
                        <option value="Dokter Tamu">"Dokter Tamu"</option>
                    </select>
                    <select
                        class="sdm-filter-select"
                        aria-label="Filter Kelompok Profesi"
                        prop:value=move || prof_filter.get()
                        on:change=move |ev| {
                            set_prof_filter.set(event_target_value(&ev));
                            set_page.set(1);
                        }
                    >
                        <option value="all">"Semua Profesi"</option>
                        <option value="Medis">"Medis"</option>
                        <option value="Keperawatan & Kebidanan">"Keperawatan & Kebidanan"</option>
                        <option value="Kefarmasian">"Kefarmasian"</option>
                        <option value="Penunjang Medis">"Penunjang Medis"</option>
                        <option value="Manajemen & Kesehatan Masyarakat">"Manajemen & Kesmas"</option>
                        <option value="Administrasi & Keuangan">"Administrasi & Keuangan"</option>
                        <option value="Operasional & Penunjang Non-Medis">"Operasional & Non-Medis"</option>
                    </select>
                    <select
                        class="sdm-filter-select"
                        aria-label="Filter Unit Kerja"
                        prop:value=move || unit_filter.get()
                        on:change=move |ev| {
                            set_unit_filter.set(event_target_value(&ev));
                            set_page.set(1);
                        }
                    >
                        <option value="all">"Semua Unit Kerja"</option>
                        {move || {
                            let mut units: Vec<String> = rows
                                .get()
                                .iter()
                                .map(|r| str_raw(r, "source_unit"))
                                .filter(|u| !u.is_empty())
                                .collect();
                            units.sort();
                            units.dedup();
                            units
                                .into_iter()
                                .map(|u| {
                                    let u_val = u.clone();
                                    view! { <option value=u_val>{u}</option> }
                                })
                                .collect_view()
                        }}
                    </select>
                })}
            </div>

            {move || {
                if loading.get() {
                    return view! { <div class="empty-state"><p>"Memuat data Sumber Daya Manusia…"</p></div> }.into_any();
                }
                let q = search.get().trim().to_lowercase();
                if is_team {
                    let list: Vec<Value> = rows
                        .get()
                        .into_iter()
                        .filter(|r| {
                            q.is_empty()
                                || str_field(r, "room_name").to_lowercase().contains(&q)
                                || str_field(r, "account_pics").to_lowercase().contains(&q)
                        })
                        .collect();
                    view! {
                        <div class="qlw-table-wrap">
                            <table class="qlw-table">
                                <thead>
                                    <tr>
                                        <th>"Kode"</th>
                                        <th>"Unit Kerja (38 Unit)"</th>
                                        <th>"Akun PIC Unit"</th>
                                        <th>"Anggota Tim Terkunci"</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {list.into_iter().map(|r| {
                                        let members = r["team_members"].as_array().map(|arr| {
                                            let names: Vec<String> = arr.iter().map(|m| str_field(m, "staff_name")).collect();
                                            if names.is_empty() { "—".to_string() } else { names.join(", ") }
                                        }).unwrap_or_else(|| "—".to_string());
                                        view! {
                                            <tr>
                                                <td class="qlw-num">{str_field(&r, "room_code")}</td>
                                                <td><strong>{str_field(&r, "room_name")}</strong></td>
                                                <td>{str_field(&r, "account_pics")}</td>
                                                <td>{members}</td>
                                            </tr>
                                        }
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    }.into_any()
                } else {
                    let gf = group_filter.get();
                    let pf = prof_filter.get();
                    let uf = unit_filter.get();
                    let filtered: Vec<Value> = rows
                        .get()
                        .into_iter()
                        .filter(|r| {
                            (gf == "all" || str_raw(r, "staff_group") == gf)
                                && (pf == "all" || str_raw(r, "profession_group") == pf)
                                && (uf == "all" || str_raw(r, "source_unit") == uf)
                                && (q.is_empty()
                                    || str_raw(r, "display_name").to_lowercase().contains(&q)
                                    || str_raw(r, "employee_code").to_lowercase().contains(&q)
                                    || str_raw(r, "position_title").to_lowercase().contains(&q)
                                    || str_raw(r, "source_unit").to_lowercase().contains(&q)
                                    || str_raw(r, "golongan_pangkat").to_lowercase().contains(&q))
                        })
                        .collect();

                    let total_filtered = filtered.len();
                    let per_page = 50usize;
                    let total_pages = total_filtered.div_ceil(per_page).max(1);
                    let cur_page = page.get().clamp(1, total_pages);
                    let start_idx = (cur_page - 1) * per_page;
                    let end_idx = (start_idx + per_page).min(total_filtered);
                    let page_slice: Vec<(usize, Value)> = filtered
                        .into_iter()
                        .skip(start_idx)
                        .take(per_page)
                        .enumerate()
                        .map(|(i, v)| (start_idx + i + 1, v))
                        .collect();

                    let det: Vec<Value> = detected
                        .get()
                        .into_iter()
                        .filter(|r| {
                            q.is_empty()
                                || str_field(r, "name").to_lowercase().contains(&q)
                                || str_field(r, "unit_name").to_lowercase().contains(&q)
                        })
                        .collect();
                    let det_len = det.len();

                    view! {
                        <section class="card sdm-directory-card">
                            <div class="sdm-table-head">
                                <span class="sdm-table-count">
                                    {if total_filtered == 0 {
                                        "0 pegawai sesuai filter".to_string()
                                    } else {
                                        format!("Menampilkan {}–{} dari {} pegawai", start_idx + 1, end_idx, total_filtered)
                                    }}
                                </span>
                                <div class="sdm-pager">
                                    <button
                                        type="button"
                                        class="qlw-btn qlw-btn-outline sdm-pager-btn"
                                        disabled={move || cur_page <= 1}
                                        on:click=move |_| set_page.set(cur_page.saturating_sub(1).max(1))
                                    >
                                        "‹ Sebelumnya"
                                    </button>
                                    <span class="sdm-pager-info">{format!("Hal {cur_page} / {total_pages}")}</span>
                                    <button
                                        type="button"
                                        class="qlw-btn qlw-btn-outline sdm-pager-btn"
                                        disabled={move || cur_page >= total_pages}
                                        on:click=move |_| set_page.set((cur_page + 1).min(total_pages))
                                    >
                                        "Berikutnya ›"
                                    </button>
                                </div>
                            </div>

                            {if page_slice.is_empty() {
                                view! {
                                    <div class="empty-state">
                                        <p>"Tidak ada data SDM yang cocok dengan pencarian atau filter. Gunakan tombol 'Impor Excel / CSV' di atas untuk memuat data pegawai."</p>
                                    </div>
                                }.into_any()
                            } else {
                                view! {
                                    <div class="qlw-table-wrap">
                                        <table class="qlw-table">
                                            <thead>
                                                <tr>
                                                    <th style="width:48px">"No"</th>
                                                    <th>"NIP / Kode"</th>
                                                    <th>"Nama Lengkap"</th>
                                                    <th>"Jabatan & Golongan"</th>
                                                    <th>"Unit Kerja"</th>
                                                    <th>"Profesi"</th>
                                                    <th>"Status"</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {page_slice.into_iter().map(|(no, r)| {
                                                    let grp = str_raw(&r, "staff_group");
                                                    let grp_cls = staff_status_badge_class(&grp);
                                                    let grp_label = if grp.is_empty() { "Aktif".to_string() } else { grp };
                                                    let gol = str_raw(&r, "golongan_pangkat");
                                                    let tmt = str_raw(&r, "tmt_jabatan");
                                                    let sub_meta = match (gol.is_empty(), tmt.is_empty()) {
                                                        (false, false) => format!("Gol. {gol} · TMT {tmt}"),
                                                        (false, true) => format!("Gol. {gol}"),
                                                        (true, false) => format!("TMT {tmt}"),
                                                        (true, true) => String::new(),
                                                    };
                                                    view! {
                                                        <tr>
                                                            <td class="qlw-num">{no}</td>
                                                            <td class="qlw-num sdm-code-cell">{str_field(&r, "employee_code")}</td>
                                                            <td>
                                                                <strong class="sdm-name-cell">{str_field(&r, "display_name")}</strong>
                                                            </td>
                                                            <td>
                                                                <div class="sdm-pos-cell">{str_field(&r, "position_title")}</div>
                                                                {(!sub_meta.is_empty()).then(|| view! {
                                                                    <div class="sdm-sub-meta">{sub_meta}</div>
                                                                })}
                                                            </td>
                                                            <td class="sdm-unit-cell">{str_field(&r, "source_unit")}</td>
                                                            <td><span class="sdm-prof-pill">{str_field(&r, "profession_group")}</span></td>
                                                            <td><span class=grp_cls>{grp_label}</span></td>
                                                        </tr>
                                                    }
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                }.into_any()
                            }}
                        </section>

                        <details class="card sdm-secondary-details">
                            <summary class="sdm-secondary-summary">
                                <span>{format!("Nama Staf Terdeteksi Otomatis dari Logbook ({det_len})")}</span>
                                <span class="sdm-secondary-hint">"Klik untuk meninjau & menggabungkan alias"</span>
                            </summary>
                            <div class="sdm-secondary-body">
                                {if det.is_empty() {
                                    view! { <div class="empty-state"><p>"Belum ada nama staf terdeteksi untuk pencarian ini."</p></div> }.into_any()
                                } else {
                                    view! {
                                        <div class="qlw-table-wrap">
                                            <table class="qlw-table">
                                                <thead>
                                                    <tr>
                                                        <th>"Nama Staf"</th>
                                                        <th>"Kolom Peran"</th>
                                                        <th>"Unit Asal"</th>
                                                        <th>"Entri Logbook"</th>
                                                    </tr>
                                                </thead>
                                                <tbody>
                                                    {det.into_iter().map(|r| view! {
                                                        <tr>
                                                            <td><strong>{str_field(&r, "name")}</strong></td>
                                                            <td><span class="chip info">{str_field(&r, "role_field")}</span></td>
                                                            <td>{str_field(&r, "unit_name")}</td>
                                                            <td class="qlw-num">{num_field(&r, "records")}</td>
                                                        </tr>
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        </div>
                                    }.into_any()
                                }}
                                <crate::platform_engines_ui::StaffAliasMergePanel
                                    api_origin=origin_sv.get_value()
                                    auth_token=token_sv.get_value()
                                />
                            </div>
                        </details>
                    }.into_any()
                }
            }}
        </div>
    }
}
