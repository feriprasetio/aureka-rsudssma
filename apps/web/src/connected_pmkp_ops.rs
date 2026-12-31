//! Live Neon-backed PMKP & Operasional/SDM Workspaces:
//! - SecretariatLiveWorkspace (Agenda & Kegiatan + Korespondensi)
//! - RiskLiveWorkspace (Risk Register 5x5 Matrix + Konektor Risiko + Mitigasi RTP)
//! - SpmLiveWorkspace (98 SPM indicators with Auto/Manual badges & live monthly save)
//! - WorkforceLiveWorkspace (Direktori SDM + auto-detected staff across 26 units, Tim & Penugasan 38 unit)
use crate::connected_api::{
    api_post, num_field, parse_year_num, resolve_room_id, str_field, str_raw,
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

async fn read_spm_file_sheets(
    file: web_sys::File,
) -> Result<Vec<(String, Vec<Vec<String>>)>, String> {
    let fname = file.name();
    let lower = fname.to_ascii_lowercase();
    if lower.ends_with(".csv") || lower.ends_with(".tsv") || lower.ends_with(".txt") {
        let js_text = wasm_bindgen_futures::JsFuture::from(file.text())
            .await
            .map_err(|_| "Gagal membaca teks berkas CSV/TSV.".to_string())?;
        let text = js_text.as_string().unwrap_or_default();
        let first_line = text.lines().next().unwrap_or("");
        let sep = if lower.ends_with(".tsv")
            || first_line.matches('\t').count() > first_line.matches(',').count()
        {
            '\t'
        } else if first_line.matches(';').count() > first_line.matches(',').count() {
            ';'
        } else {
            ','
        };
        let rows: Vec<Vec<String>> = text
            .lines()
            .map(|line| {
                line.split(sep)
                    .map(|cell| cell.trim().to_string())
                    .collect()
            })
            .collect();
        return Ok(vec![(fname, rows)]);
    }
    let js_buf = wasm_bindgen_futures::JsFuture::from(file.array_buffer())
        .await
        .map_err(|_| "Gagal membaca byte berkas Excel (.xlsx).".to_string())?;
    let bytes = js_sys::Uint8Array::new(&js_buf).to_vec();
    let (_report, tables) = aureka_workbook::display::read(&fname, bytes, 1)
        .map_err(|e| format!("Berkas Excel tidak dapat diproses: {e}"))?;
    let sheets = tables
        .into_iter()
        .map(|table| {
            let mut rows = Vec::with_capacity(table.row_count());
            for idx in 0..table.row_count() {
                rows.push(
                    table
                        .cells(idx)
                        .map(|c| c.unwrap_or("").to_string())
                        .collect(),
                );
            }
            (table.name, rows)
        })
        .collect();
    Ok(sheets)
}

#[component]
pub fn SpmLiveWorkspace(
    api_origin: String,
    auth_token: String,
    selected_year: ReadSignal<String>,
    refresh_tick: ReadSignal<u64>,
) -> impl IntoView {
    use aureka_engine::spm_import::{SpmImportPreview, parse_spm_multiblock_sheets};
    use aureka_engine::spm_v2::{
        AggregateV2, MonthResultV2, QualityLiveRow, StatusV2, aggregate_range_v2,
        evaluate_lab_thresholds, evaluate_month_v2, format_target_clean, format_value_compact_v2,
        format_value_v2, is_autosync_active, is_denominator_linked_active,
    };
    use std::collections::{BTreeMap, HashSet};

    const MONTH_NAMES: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    const RANAP_SUBUNITS: [(&str, &str, &str); 6] = [
        ("a. RANAK", "RANAK", "22.7"),
        ("b. RBEDAH", "RBEDAH", "23.5"),
        ("c. RISOLASI", "RISOLASI", "24.8"),
        ("d. RPENYDALAM", "RPENYDALAM", "25.12"),
        ("e. RSARAF", "RSARAF", "26.7"),
        ("f. RVIP", "RVIP", "27.9"),
    ];

    let (rows, set_rows) = signal(Vec::<Value>::new());
    let (quality_live, set_quality_live) = signal(Vec::<QualityLiveRow>::new());
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (local_tick, set_local_tick) = signal(0u64);

    let (active_tab, set_active_tab) = signal(1u8);
    let (unit_filter, set_unit_filter) = signal(String::new());
    let (search, set_search) = signal(String::new());
    let (source_filter, set_source_filter) = signal("all".to_string());
    let (status_filter, set_status_filter) = signal("all".to_string());
    let (expand_ranap, set_expand_ranap) = signal(false);

    let (modal_code, set_modal_code) = signal(Option::<String>::None);
    let (month_in, set_month_in) = signal("1".to_string());
    let (num_in, set_num_in) = signal(String::new());
    let (den_in, set_den_in) = signal(String::new());
    let (val_in, set_val_in) = signal(String::new());
    let (score_in, set_score_in) = signal(String::new());
    let (resp_in, set_resp_in) = signal(String::new());
    let (bod_in, set_bod_in) = signal(String::new());
    let (cod_in, set_cod_in) = signal(String::new());
    let (tss_in, set_tss_in) = signal(String::new());
    let (ph_in, set_ph_in) = signal(String::new());
    let (cause_bleed, set_cause_bleed) = signal(String::new());
    let (cause_pre, set_cause_pre) = signal(String::new());
    let (cause_sep, set_cause_sep) = signal(String::new());
    let (saving, set_saving) = signal(false);

    let (import_preview, set_import_preview) = signal(Option::<SpmImportPreview>::None);
    let (importing, set_importing) = signal(false);
    let (parsing_xlsx, set_parsing_xlsx) = signal(false);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    let open_modal = move |code: String| {
        set_num_in.set(String::new());
        set_den_in.set(String::new());
        set_val_in.set(String::new());
        set_score_in.set(String::new());
        set_resp_in.set(String::new());
        set_bod_in.set(String::new());
        set_cod_in.set(String::new());
        set_tss_in.set(String::new());
        set_ph_in.set(String::new());
        set_cause_bleed.set(String::new());
        set_cause_pre.set(String::new());
        set_cause_sep.set(String::new());
        set_modal_code.set(Some(code));
    };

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
                    let ql: Vec<QualityLiveRow> = val["quality_live"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|item| serde_json::from_value(item.clone()).ok())
                                .collect()
                        })
                        .unwrap_or_default();
                    set_quality_live.set(ql);
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    let eval_all =
        move || -> Vec<(Value, Vec<MonthResultV2>, AggregateV2, AggregateV2, AggregateV2)> {
            let ql = quality_live.get();
            rows.get()
                .into_iter()
                .map(|ind| {
                    let mut by_month: BTreeMap<u8, Value> = BTreeMap::new();
                    if let Some(arr) = ind["measurements"].as_array() {
                        for m in arr {
                            if let Some(mo) = m["month"].as_u64()
                                && m["room_id"].is_null()
                            {
                                by_month.insert(mo as u8, m["input_json"].clone());
                            }
                        }
                    }
                    let empty = json!({});
                    let months: Vec<MonthResultV2> = (1u8..=12u8)
                        .map(|mo| {
                            let inp = by_month.get(&mo).unwrap_or(&empty);
                            evaluate_month_v2(&ind, inp, &ql, mo)
                        })
                        .collect();
                    let s1 = aggregate_range_v2(&ind, &months, 1, 6);
                    let s2 = aggregate_range_v2(&ind, &months, 7, 12);
                    let ann = aggregate_range_v2(&ind, &months, 1, 12);
                    (ind, months, s1, s2, ann)
                })
                .collect()
        };

    let save_modal = move |_| {
        let Some(code) = modal_code.get_untracked() else {
            return;
        };
        let ind_opt = rows
            .get_untracked()
            .into_iter()
            .find(|r| str_raw(r, "code") == code);
        let is_skm = ind_opt.as_ref().is_some_and(|r| {
            r["calculation_config"]["method"].as_str() == Some("score_to_percent")
                || r["unit_of_measure"].as_str() == Some("skm_score")
        });
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let yr = parse_year_num(&selected_year.get_untracked());
        let mo = month_in.get_untracked();
        let payload = if code == "SPM-073" {
            json!({
                "code": code,
                "profile_year": yr,
                "period_month": mo,
                "input_json": {
                    "lab_params": {
                        "bod": bod_in.get_untracked(),
                        "cod": cod_in.get_untracked(),
                        "tss": tss_in.get_untracked(),
                        "ph": ph_in.get_untracked()
                    }
                }
            })
        } else if is_skm {
            json!({
                "code": code,
                "profile_year": yr,
                "period_month": mo,
                "score_mean": score_in.get_untracked(),
                "respondents": resp_in.get_untracked()
            })
        } else if code == "SPM-038" {
            json!({
                "code": code,
                "profile_year": yr,
                "period_month": mo,
                "numerator": num_in.get_untracked(),
                "denominator": den_in.get_untracked(),
                "causes": {
                    "pendarahan": cause_bleed.get_untracked(),
                    "preeklampsia": cause_pre.get_untracked(),
                    "sepsis": cause_sep.get_untracked()
                }
            })
        } else {
            json!({
                "code": code,
                "profile_year": yr,
                "period_month": mo,
                "numerator": num_in.get_untracked(),
                "denominator": den_in.get_untracked(),
                "value": val_in.get_untracked()
            })
        };
        set_saving.set(true);
        set_err_msg.set(None);
        set_notice.set(None);
        spawn_local(async move {
            match api_post(&origin, &token, "/api/v1/ops/spm/save", payload).await {
                Ok(resp) => {
                    set_saving.set(false);
                    set_notice.set(Some(
                        resp["message"]
                            .as_str()
                            .unwrap_or("Pengukuran SPM tersimpan.")
                            .to_string(),
                    ));
                    set_modal_code.set(None);
                    set_local_tick.update(|t| *t += 1);
                }
                Err(e) => {
                    set_saving.set(false);
                    set_err_msg.set(Some(e));
                }
            }
        });
    };

    let on_pick_excel = move |ev: web_sys::Event| {
        let Some(input) = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(files) = input.files() else { return };
        let Some(file) = files.get(0) else { return };
        let autosync_set: HashSet<String> = rows
            .get_untracked()
            .iter()
            .filter(|r| is_autosync_active(r))
            .map(|r| str_raw(r, "code"))
            .collect();
        set_err_msg.set(None);
        set_parsing_xlsx.set(true);
        spawn_local(async move {
            match read_spm_file_sheets(file).await {
                Ok(sheets) => {
                    let preview = parse_spm_multiblock_sheets(&sheets, &autosync_set);
                    set_import_preview.set(Some(preview));
                    set_parsing_xlsx.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_parsing_xlsx.set(false);
                }
            }
        });
    };

    let commit_import = move |_| {
        let Some(prev) = import_preview.get_untracked() else {
            return;
        };
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let yr = parse_year_num(&selected_year.get_untracked());
        let items: Vec<Value> = prev
            .items
            .into_iter()
            .map(|it| {
                json!({
                    "code": it.code,
                    "period_month": it.period_month,
                    "room_code": it.room_code,
                    "input_json": it.input_json,
                    "notes": "Impor Excel SPM Multi-Block"
                })
            })
            .collect();
        set_importing.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/ops/spm/import",
                json!({ "profile_year": yr, "items": items }),
            )
            .await
            {
                Ok(resp) => {
                    set_importing.set(false);
                    set_import_preview.set(None);
                    set_notice.set(Some(
                        resp["message"]
                            .as_str()
                            .unwrap_or("Impor Excel SPM selesai.")
                            .to_string(),
                    ));
                    set_local_tick.update(|t| *t += 1);
                }
                Err(e) => {
                    set_importing.set(false);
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
                        <h2 class="qlw-h2">"Standar Pelayanan Minimal (SPM) · Engine v2"</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("{} indikator aktif · Tahun {}", rows.get().len(), selected_year.get())}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    <select
                        class="qlw-select"
                        style="max-width:240px"
                        prop:value=move || unit_filter.get()
                        on:change=move |ev| set_unit_filter.set(event_target_value(&ev))
                    >
                        <option value="">"Semua Instalasi (22)"</option>
                        {move || {
                            let mut groups: Vec<String> = rows
                                .get()
                                .iter()
                                .map(|r| str_field(r, "group_name"))
                                .collect();
                            groups.sort();
                            groups.dedup();
                            groups
                                .into_iter()
                                .map(|g| {
                                    let g_val = g.clone();
                                    view! { <option value=g_val>{g}</option> }
                                })
                                .collect_view()
                        }}
                    </select>
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_active_tab.set(4)>"Import Excel SPM"</button>
                    <button type="button" class="qlw-btn qlw-btn-primary" on:click=move |_| {
                        if let Some(first) = rows.get_untracked().first() {
                            open_modal(str_raw(first, "code"));
                        }
                    }>"+ Input Pengukuran"</button>
                </div>
            </header>

            <div class="qlw-filter-pills" role="tablist" aria-label="Tab Modul SPM" style="flex-wrap:wrap">
                <button type="button" role="tab" class=move || if active_tab.get() == 1 { "qlw-pill is-active" } else { "qlw-pill" } on:click=move |_| set_active_tab.set(1)>"1. Ringkasan Eksekutif"</button>
                <button type="button" role="tab" class=move || if active_tab.get() == 2 { "qlw-pill is-active" } else { "qlw-pill" } on:click=move |_| set_active_tab.set(2)>"2. Matriks Tahunan (Jan–Des)"</button>
                <button type="button" role="tab" class=move || if active_tab.get() == 3 { "qlw-pill is-active" } else { "qlw-pill" } on:click=move |_| set_active_tab.set(3)>"3. Monitor Pelaporan Unit"</button>
                <button type="button" role="tab" class=move || if active_tab.get() == 4 { "qlw-pill is-active" } else { "qlw-pill" } on:click=move |_| set_active_tab.set(4)>"4. Impor Excel & Konfigurasi Sync"</button>
            </div>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice.get().map(|m| view! { <div class="qlw-toast"><span>{m}</span><button type="button" class="qlw-toast-close" on:click=move |_| set_notice.set(None)>"×"</button></div> })}

            {move || {
                if loading.get() {
                    return view! {
                        <div class="qlw-skeleton-list">
                            <div class="qlw-skeleton-row"></div>
                            <div class="qlw-skeleton-row"></div>
                            <div class="qlw-skeleton-row"></div>
                        </div>
                    }.into_any();
                }
                let evaluated = eval_all();
                match active_tab.get() {
                    1 => {
                        let met_cnt = evaluated.iter().filter(|(_, _, _, _, a)| a.status == StatusV2::Met).count();
                        let not_met_cnt = evaluated.iter().filter(|(_, _, _, _, a)| a.status == StatusV2::NotMet).count();
                        let na_cnt = evaluated.iter().filter(|(_, _, _, _, a)| a.status == StatusV2::NotApplicable).count();
                        let assessed_total = met_cnt + not_met_cnt;
                        let compliance_pct = if assessed_total > 0 { (met_cnt as f64 / assessed_total as f64) * 100.0 } else { 0.0 };
                        let sync_cnt = evaluated.iter().filter(|(ind, _, _, _, _)| is_autosync_active(ind)).count();
                        let anomaly_items: Vec<(String, String, String)> = evaluated
                            .iter()
                            .filter_map(|(ind, _, _, _, a)| {
                                if !a.anomalies.is_empty() {
                                    Some((str_raw(ind, "code"), str_field(ind, "title"), a.anomalies[0].message.clone()))
                                } else if a.status == StatusV2::NotMet {
                                    Some((str_raw(ind, "code"), str_field(ind, "title"), "Capaian tahunan di bawah target SPM.".to_string()))
                                } else {
                                    None
                                }
                            })
                            .collect();
                        let anomaly_cnt = anomaly_items.len();

                        let monthly_trend: Vec<(&str, usize, usize)> = (0usize..12usize)
                            .map(|idx| {
                                let mut m_met = 0usize;
                                let mut m_tot = 0usize;
                                for (_, ms, _, _, _) in &evaluated {
                                    if let Some(m) = ms.get(idx) {
                                        if m.status == StatusV2::Met {
                                            m_met += 1;
                                            m_tot += 1;
                                        } else if m.status == StatusV2::NotMet {
                                            m_tot += 1;
                                        }
                                    }
                                }
                                (MONTH_NAMES[idx], m_met, m_tot)
                            })
                            .collect();

                        let mut group_stats: BTreeMap<String, (usize, usize)> = BTreeMap::new();
                        for (ind, _, _, _, a) in &evaluated {
                            let g = str_field(ind, "group_name");
                            let entry = group_stats.entry(g).or_insert((0, 0));
                            if a.status == StatusV2::Met {
                                entry.0 += 1;
                                entry.1 += 1;
                            } else if a.status == StatusV2::NotMet {
                                entry.1 += 1;
                            }
                        }

                        view! {
                            <div class="qlw-kpi-strip">
                                <section class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Kepatuhan SPM Tahunan"</span>
                                    <strong class={if compliance_pct >= 80.0 { "qlw-kpi-value is-ok" } else { "qlw-kpi-value is-warn" }}>{format!("{compliance_pct:.1}%")}</strong>
                                    <span class="qlw-kpi-sub">{format!("Engine v2 · {assessed_total} indikator dinilai")}</span>
                                </section>
                                <section class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Tercapai / Belum / N/A"</span>
                                    <strong class="qlw-kpi-value">{format!("{met_cnt} / {not_met_cnt} / {na_cnt}")}</strong>
                                    <span class="qlw-kpi-sub">{format!("Dari {} indikator aktif", evaluated.len())}</span>
                                </section>
                                <section class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Auto-Sync Indikator Mutu"</span>
                                    <strong class="qlw-kpi-value is-ok">{format!("{sync_cnt}")}</strong>
                                    <span class="qlw-kpi-sub">"Live read-only bridge aktif"</span>
                                </section>
                                <section class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Anomali & Kritis"</span>
                                    <strong class={if anomaly_cnt == 0 { "qlw-kpi-value is-ok" } else { "qlw-kpi-value is-warn" }}>{anomaly_cnt}</strong>
                                    <span class="qlw-kpi-sub">"Perlu tinjauan PMKP/Unit"</span>
                                </section>
                            </div>

                            <section class="qlw-pane-left">
                                <h3 style="margin:0;font-size:15px">"Tren Kepatuhan Bulanan (Jan–Des)"</h3>
                                <div style="display:grid;grid-template-columns:repeat(12,minmax(0,1fr));gap:6px;align-items:end;height:130px;padding:8px 0">
                                    {monthly_trend.into_iter().map(|(label, m_met, m_tot)| {
                                        let pct = if m_tot > 0 { (m_met as f64 / m_tot as f64) * 100.0 } else { 0.0 };
                                        let bar_h = if m_tot > 0 { format!("{}%", pct.max(8.0) as u32) } else { "4px".to_string() };
                                        let bar_bg = if m_tot == 0 {
                                            "color-mix(in srgb,var(--muted) 25%,transparent)"
                                        } else if pct >= 80.0 {
                                            "#059669"
                                        } else if pct >= 60.0 {
                                            "#d97706"
                                        } else {
                                            "#dc2626"
                                        };
                                        view! {
                                            <div style="display:flex;flex-direction:column;align-items:center;gap:4px;height:100%;justify-content:end">
                                                <span class="qlw-cell-sub">{if m_tot > 0 { format!("{pct:.0}%") } else { "—".to_string() }}</span>
                                                <div style=format!("width:100%;max-width:34px;height:{bar_h};background:{bar_bg};border-radius:6px 6px 2px 2px")></div>
                                                <span class="qlw-cell-sub">{label}</span>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            </section>

                            <section class="qlw-pane-left">
                                <h3 style="margin:0;font-size:15px">"Peta Kepatuhan 22 Instalasi (Klik untuk Filter Matriks)"</h3>
                                <div style="display:grid;grid-template-columns:repeat(auto-fill,minmax(240px,1fr));gap:8px">
                                    {group_stats.into_iter().map(|(g, (m, t))| {
                                        let pct = if t > 0 { (m as f64 / t as f64) * 100.0 } else { 0.0 };
                                        let badge_cls = if t == 0 {
                                            "qlw-badge is-neutral"
                                        } else if pct >= 80.0 {
                                            "qlw-badge is-ok"
                                        } else if pct >= 50.0 {
                                            "qlw-badge is-warn"
                                        } else {
                                            "qlw-badge is-bad"
                                        };
                                        let g_click = g.clone();
                                        view! {
                                            <button type="button" class="qlw-btn qlw-btn-outline" style="justify-content:space-between;text-align:left;height:auto;padding:10px 12px" on:click=move |_| {
                                                set_unit_filter.set(g_click.clone());
                                                set_active_tab.set(2);
                                            }>
                                                <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">{g}</span>
                                                <span class=badge_cls>{if t > 0 { format!("{pct:.0}% ({m}/{t})") } else { "—".to_string() }}</span>
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>
                            </section>

                            <section class="qlw-pane-left">
                                <h3 style="margin:0;font-size:15px">"Daftar Anomali & Indikator Kritis"</h3>
                                {if anomaly_items.is_empty() {
                                    view! { <p class="qlw-cell-sub" style="margin:0">"Tidak ada anomali kebersihan data atau indikator kritis terdeteksi."</p> }.into_any()
                                } else {
                                    view! {
                                        <div class="qlw-table-wrap">
                                            <table class="qlw-table">
                                                <thead><tr><th>"Kode"</th><th>"Indikator"</th><th>"Keterangan"</th><th>"Aksi"</th></tr></thead>
                                                <tbody>
                                                    {anomaly_items.into_iter().take(25).map(|(c, t, msg)| {
                                                        let c_open = c.clone();
                                                        view! {
                                                            <tr class="qlw-row">
                                                                <td class="qlw-cell-main">{c}</td>
                                                                <td>{t}</td>
                                                                <td><span class="qlw-badge is-warn">{msg}</span></td>
                                                                <td class="qlw-col-actions"><button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| open_modal(c_open.clone())>"Detail"</button></td>
                                                            </tr>
                                                        }
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        </div>
                                    }.into_any()
                                }}
                            </section>
                        }.into_any()
                    }
                    2 => {
                        let q = search.get().trim().to_lowercase();
                        let uf = unit_filter.get();
                        let sf = source_filter.get();
                        let stf = status_filter.get();
                        let filtered: Vec<_> = evaluated
                            .into_iter()
                            .filter(|(ind, _, _, _, ann)| {
                                let match_q = q.is_empty()
                                    || str_field(ind, "code").to_lowercase().contains(&q)
                                    || str_field(ind, "title").to_lowercase().contains(&q)
                                    || str_field(ind, "group_name").to_lowercase().contains(&q);
                                let match_u = uf.is_empty() || str_field(ind, "group_name") == uf;
                                let auto = is_autosync_active(ind);
                                let hybrid = is_denominator_linked_active(ind);
                                let match_src = match sf.as_str() {
                                    "auto" => auto || hybrid,
                                    "manual" => !auto && !hybrid,
                                    _ => true,
                                };
                                let match_st = match stf.as_str() {
                                    "met" => ann.status == StatusV2::Met,
                                    "not_met" => ann.status == StatusV2::NotMet,
                                    "anomaly" => !ann.anomalies.is_empty(),
                                    _ => true,
                                };
                                match_q && match_u && match_src && match_st
                            })
                            .collect();

                        view! {
                            <div class="qlw-toolbar">
                                <div class="qlw-search-wrap">
                                    <input type="search" class="qlw-search-input" placeholder="Cari kode atau judul SPM..." prop:value=move || search.get() on:input=move |ev| set_search.set(event_target_value(&ev)) />
                                </div>
                                <select class="qlw-select" style="max-width:200px" prop:value=move || source_filter.get() on:change=move |ev| set_source_filter.set(event_target_value(&ev))>
                                    <option value="all">"Semua Sumber"</option>
                                    <option value="auto">"Auto · Indikator Mutu"</option>
                                    <option value="manual">"Manual / Impor"</option>
                                </select>
                                <select class="qlw-select" style="max-width:180px" prop:value=move || status_filter.get() on:change=move |ev| set_status_filter.set(event_target_value(&ev))>
                                    <option value="all">"Semua Status"</option>
                                    <option value="met">"Tercapai"</option>
                                    <option value="not_met">"Belum Tercapai"</option>
                                    <option value="anomaly">"Ada Anomali"</option>
                                </select>
                                <span class="qlw-row-counter">{format!("{} indikator", filtered.len())}</span>
                            </div>

                            <div class="qlw-table-wrap">
                                <table class="qlw-table">
                                    <thead>
                                        <tr>
                                            <th style="position:sticky;left:0;z-index:3;background:var(--elevated);min-width:260px">"Kode & Indikator"</th>
                                            <th>"Sumber"</th>
                                            <th>"Target"</th>
                                            <th>"Jan"</th><th>"Feb"</th><th>"Mar"</th><th>"Apr"</th><th>"Mei"</th><th>"Jun"</th>
                                            <th>"Jul"</th><th>"Agu"</th><th>"Sep"</th><th>"Okt"</th><th>"Nov"</th><th>"Des"</th>
                                            <th>"Tahunan"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {filtered.into_iter().map(|(ind, months, _, _, ann)| {
                                            let code = str_raw(&ind, "code");
                                            let code_click = code.clone();
                                            let auto = is_autosync_active(&ind);
                                            let hybrid = is_denominator_linked_active(&ind) || ind["source_mode"].as_str() == Some("quality_denominator_linked");
                                            let src_lbl = if auto { "Auto · IMUT" } else if hybrid { "Hybrid · IKP" } else { "Manual" };
                                            let src_cls = if auto { "qlw-badge is-ok" } else if hybrid { "qlw-badge is-info" } else { "qlw-badge is-neutral" };
                                            let target = format_target_clean(&ind);
                                            let has_anomaly = !ann.anomalies.is_empty();
                                            let ann_lbl = match ann.status {
                                                StatusV2::NotApplicable => "N/A".to_string(),
                                                StatusV2::NoData => "—".to_string(),
                                                _ => ann.value.map(|v| format_value_v2(&ind, v, ann.is_compliance_ratio)).unwrap_or_else(|| "—".to_string()),
                                            };
                                            let ann_cls = match ann.status {
                                                StatusV2::Met => "qlw-badge is-ok",
                                                StatusV2::NotMet => "qlw-badge is-bad",
                                                _ => "qlw-badge is-neutral",
                                            };
                                            view! {
                                                <tr class="qlw-row" on:click=move |_| open_modal(code_click.clone())>
                                                    <td style="position:sticky;left:0;z-index:1;background:var(--surface);min-width:260px">
                                                        <div class="qlw-cell-main">{code}" · "{str_field(&ind, "title")}</div>
                                                        <div class="qlw-cell-sub">{str_field(&ind, "group_name")}{has_anomaly.then(|| view! { <span class="qlw-badge is-warn" style="margin-left:6px">"Anomali"</span> })}</div>
                                                    </td>
                                                    <td><span class=src_cls>{src_lbl}</span></td>
                                                    <td class="qlw-cell-calc">{target}</td>
                                                    {months.into_iter().map(|m| {
                                                        let txt = match m.status {
                                                            StatusV2::NotApplicable => "N/A".to_string(),
                                                            StatusV2::NoData => "—".to_string(),
                                                            _ => m.value.map(|v| format_value_compact_v2(&ind, v, m.is_compliance_ratio)).unwrap_or_else(|| "—".to_string()),
                                                        };
                                                        let cls = match m.status {
                                                            StatusV2::Met => "qlw-badge is-ok",
                                                            StatusV2::NotMet => "qlw-badge is-bad",
                                                            _ => "qlw-badge is-neutral",
                                                        };
                                                        view! { <td><span class=cls>{txt}</span></td> }
                                                    }).collect_view()}
                                                    <td><span class=ann_cls>{ann_lbl}</span></td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }
                    3 => {
                        #[derive(Default)]
                        struct GroupMonitor {
                            cnt: usize,
                            last_m: u8,
                            s1m: usize,
                            s1t: usize,
                            s2m: usize,
                            s2t: usize,
                            am: usize,
                            at: usize,
                        }
                        let mut by_group: BTreeMap<String, GroupMonitor> = BTreeMap::new();
                        for (ind, months, s1, s2, ann) in &evaluated {
                            let g = str_field(ind, "group_name");
                            let e = by_group.entry(g).or_default();
                            e.cnt += 1;
                            if let Some(last_m) = months
                                .iter()
                                .rev()
                                .find(|m| m.status != StatusV2::NoData)
                                .map(|m| m.month)
                                && last_m > e.last_m
                            {
                                e.last_m = last_m;
                            }
                            if s1.status == StatusV2::Met {
                                e.s1m += 1;
                                e.s1t += 1;
                            } else if s1.status == StatusV2::NotMet {
                                e.s1t += 1;
                            }
                            if s2.status == StatusV2::Met {
                                e.s2m += 1;
                                e.s2t += 1;
                            } else if s2.status == StatusV2::NotMet {
                                e.s2t += 1;
                            }
                            if ann.status == StatusV2::Met {
                                e.am += 1;
                                e.at += 1;
                            } else if ann.status == StatusV2::NotMet {
                                e.at += 1;
                            }
                        }

                        let ql_now = quality_live.get();
                        let rows_now = rows.get();
                        #[derive(Clone, Copy)]
                        struct RanapStat {
                            label: &'static str,
                            qcode: &'static str,
                            cnt: usize,
                            last_m: u8,
                            p1: Option<f64>,
                            p2: Option<f64>,
                            pa: Option<f64>,
                        }
                        let ranap_stats: Vec<RanapStat> = RANAP_SUBUNITS
                            .into_iter()
                            .map(|(label, rcode, qcode)| {
                                let mut last_m = 0u8;
                                let mut s1_n = 0.0;
                                let mut s1_d = 0.0;
                                let mut s2_n = 0.0;
                                let mut s2_d = 0.0;
                                let mut ind_set: HashSet<String> = HashSet::new();
                                for r in &rows_now {
                                    if let Some(ms) = r["measurements"].as_array() {
                                        for m in ms {
                                            if m["room_code"].as_str() == Some(rcode) {
                                                ind_set.insert(str_raw(r, "code"));
                                                let mo = m["month"].as_u64().unwrap_or(0) as u8;
                                                if mo > last_m {
                                                    last_m = mo;
                                                }
                                            }
                                        }
                                    }
                                }
                                for qrow in &ql_now {
                                    if qrow.code == qcode || qrow.room_code.as_deref() == Some(rcode) {
                                        ind_set.insert("SPM-019".to_string());
                                        if qrow.month > last_m {
                                            last_m = qrow.month;
                                        }
                                        if qrow.month <= 6 {
                                            s1_n += qrow.numerator;
                                            s1_d += qrow.denominator;
                                        } else {
                                            s2_n += qrow.numerator;
                                            s2_d += qrow.denominator;
                                        }
                                    }
                                }
                                let p1 = (s1_d > 0.0).then(|| (s1_n / s1_d) * 100.0);
                                let p2 = (s2_d > 0.0).then(|| (s2_n / s2_d) * 100.0);
                                let pa = ((s1_d + s2_d) > 0.0)
                                    .then(|| ((s1_n + s2_n) / (s1_d + s2_d)) * 100.0);
                                RanapStat {
                                    label,
                                    qcode,
                                    cnt: ind_set.len(),
                                    last_m,
                                    p1,
                                    p2,
                                    pa,
                                }
                            })
                            .collect();

                        view! {
                            <div class="qlw-toolbar">
                                <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_expand_ranap.update(|v| *v = !*v)>
                                    {move || if expand_ranap.get() { "Sembunyikan 6 Sub-Unit Rawat Inap" } else { "Tampilkan 6 Sub-Unit Rawat Inap (RANAK–RVIP)" }}
                                </button>
                                <span class="qlw-row-counter">{format!("{} instalasi aktif", by_group.len())}</span>
                            </div>
                            <div class="qlw-table-wrap">
                                <table class="qlw-table">
                                    <thead>
                                        <tr>
                                            <th>"Instalasi / Unit"</th>
                                            <th>"Bulan Terakhir"</th>
                                            <th>"Indikator Aktif"</th>
                                            <th>"Kepatuhan Sem 1"</th>
                                            <th>"Kepatuhan Sem 2"</th>
                                            <th>"Kepatuhan Tahunan"</th>
                                            <th style="min-width:140px">"Progres"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {by_group.into_iter().map(|(g, e)| {
                                            let p1 = if e.s1t > 0 { format!("{:.1}%", e.s1m as f64 / e.s1t as f64 * 100.0) } else { "—".into() };
                                            let p2 = if e.s2t > 0 { format!("{:.1}%", e.s2m as f64 / e.s2t as f64 * 100.0) } else { "—".into() };
                                            let pct_ann = if e.at > 0 { Some(e.am as f64 / e.at as f64 * 100.0) } else { None };
                                            let pa = pct_ann.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".into());
                                            let lm = if e.last_m > 0 { MONTH_NAMES[(e.last_m - 1).min(11) as usize].to_string() } else { "Belum ada".into() };
                                            let fill_w = pct_ann.map(|v| v.clamp(0.0, 100.0)).unwrap_or(0.0);
                                            let fill_color = if fill_w >= 80.0 { "#059669" } else if fill_w >= 50.0 { "#d97706" } else { "#dc2626" };
                                            view! {
                                                <tr>
                                                    <td class="qlw-cell-main">{g}</td>
                                                    <td>{lm}</td>
                                                    <td class="qlw-cell-calc">{e.cnt}</td>
                                                    <td class="qlw-cell-calc">{p1}</td>
                                                    <td class="qlw-cell-calc">{p2}</td>
                                                    <td class="qlw-cell-main">{pa}</td>
                                                    <td>
                                                        <div style="height:8px;width:100%;background:color-mix(in srgb,var(--muted) 20%,transparent);border-radius:999px;overflow:hidden">
                                                            <div style=format!("height:100%;width:{fill_w:.1}%;background:{fill_color};border-radius:999px")></div>
                                                        </div>
                                                    </td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                        {move || expand_ranap.get().then(|| {
                                            ranap_stats.iter().copied().map(|st| {
                                                let lm = if st.last_m > 0 { MONTH_NAMES[(st.last_m - 1).min(11) as usize].to_string() } else { "Belum ada".into() };
                                                let f1 = st.p1.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".into());
                                                let f2 = st.p2.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".into());
                                                let fa = st.pa.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".into());
                                                let fill_w = st.pa.map(|v| v.clamp(0.0, 100.0)).unwrap_or(0.0);
                                                let fill_color = if fill_w >= 80.0 { "#059669" } else if fill_w >= 50.0 { "#d97706" } else { "#dc2626" };
                                                view! {
                                                    <tr>
                                                        <td style="padding-left:24px">{st.label}<span class="qlw-cell-sub" style="margin-left:6px">{format!("(IMUT {})", st.qcode)}</span></td>
                                                        <td>{lm}</td>
                                                        <td class="qlw-cell-calc">{st.cnt}</td>
                                                        <td class="qlw-cell-calc">{f1}</td>
                                                        <td class="qlw-cell-calc">{f2}</td>
                                                        <td class="qlw-cell-main">{fa}</td>
                                                        <td>
                                                            <div style="height:8px;width:100%;background:color-mix(in srgb,var(--muted) 20%,transparent);border-radius:999px;overflow:hidden">
                                                                <div style=format!("height:100%;width:{fill_w:.1}%;background:{fill_color};border-radius:999px")></div>
                                                            </div>
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()
                                        })}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }
                    _ => {
                        let sync_rows: Vec<Value> = rows
                            .get()
                            .into_iter()
                            .filter(|r| r["source_config"]["tier"].as_u64().is_some())
                            .collect();
                        view! {
                            <section class="qlw-pane-left">
                                <h3 style="margin:0;font-size:15px">"Smart Multi-Block Excel Importer (.xlsx)"</h3>
                                <p class="qlw-cell-sub" style="margin:0">"Membaca seluruh sheet Excel langsung di browser (WASM), termasuk blok kanan IPAL (SPM-073 + BOD/COD/TSS/pH) & Unit Surveilance (SPM-096..098), 6 sub-unit Rawat Inap (RANAK–RVIP), #DIV/0! menjadi N/A, serta proteksi otomatis indikator Auto-Sync."</p>
                                <label class="qlw-btn qlw-btn-outline" style="align-self:flex-start;cursor:pointer">
                                    <span>{move || if parsing_xlsx.get() { "Membaca file Excel..." } else { "Pilih File Excel SPM (.xlsx / .csv)" }}</span>
                                    <input type="file" accept=".xlsx,.csv,.tsv" style="display:none" on:change=on_pick_excel />
                                </label>
                                {move || import_preview.get().map(|p| {
                                    let warns = p.warnings.clone();
                                    view! {
                                        <div style="display:flex;flex-direction:column;gap:10px;padding:12px;border:1px solid var(--border);border-radius:10px;background:var(--surface)">
                                            <div class="qlw-filter-pills" style="flex-wrap:wrap">
                                                <span class="qlw-badge is-ok">{format!("Siap impor: {} nilai", p.ready_count)}</span>
                                                <span class="qlw-badge is-info">{format!("Diproteksi Auto-Sync: {}", p.skipped_autosync_count)}</span>
                                                <span class="qlw-badge is-ok">{format!("Blok Kanan (IPAL/Surveilance): {}", p.right_block_count)}</span>
                                                <span class="qlw-badge is-neutral">{format!("Sub-Unit Rawat Inap: {}", p.subunit_count)}</span>
                                                <span class="qlw-badge is-neutral">{format!("N/A (#DIV/0!): {}", p.na_count)}</span>
                                            </div>
                                            {(!warns.is_empty()).then(|| view! {
                                                <div style="max-height:160px;overflow:auto;padding:8px 10px;border:1px solid var(--border);border-radius:8px;background:var(--elevated)">
                                                    <div class="qlw-cell-main" style="margin-bottom:4px">{format!("Peringatan & Anomali ({})", warns.len())}</div>
                                                    <ul style="margin:0;padding-left:18px;font-size:.8rem">
                                                        {warns.into_iter().take(50).map(|w| view! { <li>{w}</li> }).collect_view()}
                                                    </ul>
                                                </div>
                                            })}
                                            <div>
                                                <button type="button" class="qlw-btn qlw-btn-primary" disabled=move || importing.get() || p.ready_count == 0 on:click=commit_import>
                                                    {move || if importing.get() { "Mengimpor..." } else { "Terapkan Impor Atomik" }}
                                                </button>
                                            </div>
                                        </div>
                                    }
                                })}
                            </section>

                            <section class="qlw-pane-left">
                                <h3 style="margin:0;font-size:15px">"Konfigurasi Auto-Sync Indikator Mutu (Tier 1 & Tier 2)"</h3>
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead><tr><th>"Kode"</th><th>"Tier"</th><th>"Pemetaan Indikator Mutu"</th><th>"Status Sync"</th><th>"Aksi"</th></tr></thead>
                                        <tbody>
                                            {sync_rows.into_iter().map(|r| {
                                                let code = str_raw(&r, "code");
                                                let tier = r["source_config"]["tier"].as_u64().unwrap_or(1);
                                                let label = r["source_config"]["label"].as_str().unwrap_or("").to_string();
                                                let enabled = is_autosync_active(&r) || is_denominator_linked_active(&r);
                                                let code_toggle = code.clone();
                                                let code_sel = code.clone();
                                                let selected_64 = r["source_config"]["selected_code"].as_str().unwrap_or("5.4").to_string();
                                                view! {
                                                    <tr>
                                                        <td class="qlw-cell-main">{code.clone()}</td>
                                                        <td><span class="qlw-badge is-info">{format!("Tier {tier}")}</span></td>
                                                        <td>{label}</td>
                                                        <td><span class={if enabled { "qlw-badge is-ok" } else { "qlw-badge is-neutral" }}>{if enabled { "Aktif" } else { "Nonaktif (Manual)" }}</span></td>
                                                        <td class="qlw-col-actions" style="display:flex;gap:6px;justify-content:flex-end">
                                                            {(code == "SPM-064").then(|| view! {
                                                                <select class="qlw-select" style="width:auto" prop:value=selected_64 on:change=move |ev| {
                                                                    let origin = origin_sv.get_value();
                                                                    let token = token_sv.get_value();
                                                                    let c = code_sel.clone();
                                                                    let sel = event_target_value(&ev);
                                                                    spawn_local(async move {
                                                                        let _ = api_post(&origin, &token, "/api/v1/ops/spm/sync-config", json!({ "code": c, "selected_code": sel })).await;
                                                                        set_local_tick.update(|t| *t += 1);
                                                                    });
                                                                }>
                                                                    <option value="5.4">"5.4 Fornas"</option>
                                                                    <option value="5.5">"5.5 ForRS"</option>
                                                                </select>
                                                            })}
                                                            <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| {
                                                                let origin = origin_sv.get_value();
                                                                let token = token_sv.get_value();
                                                                let c = code_toggle.clone();
                                                                let next = !enabled;
                                                                spawn_local(async move {
                                                                    match api_post(&origin, &token, "/api/v1/ops/spm/sync-config", json!({ "code": c, "enabled": next })).await {
                                                                        Ok(_) => set_local_tick.update(|t| *t += 1),
                                                                        Err(e) => set_err_msg.set(Some(e)),
                                                                    }
                                                                });
                                                            }>
                                                                {if enabled { "Matikan Sync" } else { "Aktifkan Sync" }}
                                                            </button>
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            </section>
                        }.into_any()
                    }
                }
            }}

            {move || modal_code.get().map(|code| {
                let ind = rows.get().into_iter().find(|r| str_raw(r, "code") == code);
                let locked = ind.as_ref().is_some_and(is_autosync_active);
                let is_ipal = code == "SPM-073";
                let is_maternal = code == "SPM-038";
                let is_skm = ind.as_ref().is_some_and(|r| {
                    r["calculation_config"]["method"].as_str() == Some("score_to_percent")
                        || r["unit_of_measure"].as_str() == Some("skm_score")
                });
                let title = ind.as_ref().map(|r| str_field(r, "title")).unwrap_or_default();
                let transform = ind.as_ref().and_then(|r| r["source_config"]["transform"].as_str()).unwrap_or("direct_ratio").to_string();
                let q_codes: Vec<String> = ind
                    .as_ref()
                    .and_then(|r| r["source_config"]["quality_codes"].as_array())
                    .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                    .unwrap_or_default();
                let target_lbl = ind.as_ref().map(format_target_clean).unwrap_or_default();
                let ipal_rows: Vec<(u64, Value)> = ind
                    .as_ref()
                    .and_then(|r| r["measurements"].as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|m| Some((m["month"].as_u64()?, m["input_json"]["lab_params"].clone())))
                            .filter(|(_, lp)| lp.is_object())
                            .collect()
                    })
                    .unwrap_or_default();
                let ql_now = quality_live.get();
                let room_drill: Vec<(String, f64, f64)> = if code == "SPM-019" {
                    let mut map: BTreeMap<String, (f64, f64)> = BTreeMap::new();
                    for qr in &ql_now {
                        if q_codes.iter().any(|c| c == &qr.code) {
                            let e = map.entry(qr.room_name.clone()).or_insert((0.0, 0.0));
                            e.0 += qr.numerator;
                            e.1 += qr.denominator;
                        }
                    }
                    map.into_iter().map(|(rn, (n, d))| (rn, n, d)).collect()
                } else {
                    Vec::new()
                };
                let ind_preview = ind.clone().unwrap_or_else(|| json!({}));

                view! {
                    <section class="qlw-pane-left" style="border:1px solid var(--brand)">
                        <div class="qlw-cmd-header" style="margin:0">
                            <div>
                                <h3 style="margin:0;font-size:15px">{format!("{code} · {title}")}</h3>
                                <span class="qlw-cell-sub">{format!("Target: {target_lbl}")}</span>
                            </div>
                            <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_modal_code.set(None)>"Tutup"</button>
                        </div>
                        {if locked {
                            let src_text = q_codes.join(", ");
                            view! {
                                <div style="display:flex;flex-direction:column;gap:8px">
                                    <p class="qlw-cell-sub" style="margin:0">{format!("Sumber Auto-Sync read-only: Indikator Mutu [{src_text}] · Transformasi: {transform}. Nonaktifkan toggle di Tab 4 bila perlu input manual.")}</p>
                                    {(!room_drill.is_empty()).then(|| view! {
                                        <div class="qlw-table-wrap">
                                            <table class="qlw-table">
                                                <thead><tr><th>"Ruangan Rawat Inap"</th><th>"Numerator"</th><th>"Denominator"</th><th>"Capaian"</th></tr></thead>
                                                <tbody>
                                                    {room_drill.into_iter().map(|(rn, n, d)| {
                                                        let pct = if d > 0.0 { (n / d) * 100.0 } else { 0.0 };
                                                        let cls = if pct >= 80.0 { "qlw-badge is-ok" } else { "qlw-badge is-bad" };
                                                        view! {
                                                            <tr>
                                                                <td class="qlw-cell-main">{rn}</td>
                                                                <td class="qlw-cell-calc">{format!("{n:.0}")}</td>
                                                                <td class="qlw-cell-calc">{format!("{d:.0}")}</td>
                                                                <td><span class=cls>{format!("{pct:.1}%")}</span></td>
                                                            </tr>
                                                        }
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        </div>
                                    })}
                                </div>
                            }.into_any()
                        } else if is_ipal {
                            let ipal_ind = ind_preview.clone();
                            view! {
                                {(!ipal_rows.is_empty()).then(|| view! {
                                    <div class="qlw-table-wrap">
                                        <table class="qlw-table">
                                            <thead><tr><th>"Bulan"</th><th>"BOD (≤ 30)"</th><th>"COD (≤ 80)"</th><th>"TSS (≤ 30)"</th><th>"pH (6–9)"</th><th>"Status"</th></tr></thead>
                                            <tbody>
                                                {ipal_rows.into_iter().map(|(mo, lp)| {
                                                    let eval = evaluate_lab_thresholds(&ipal_ind, &json!({ "lab_params": lp }));
                                                    let ok = eval.is_some_and(|(_, _, pass)| pass);
                                                    view! {
                                                        <tr>
                                                            <td>{MONTH_NAMES[(mo.saturating_sub(1) as usize).min(11)]}</td>
                                                            <td>{lp["bod"].to_string()}</td>
                                                            <td>{lp["cod"].to_string()}</td>
                                                            <td>{lp["tss"].to_string()}</td>
                                                            <td>{lp["ph"].to_string()}</td>
                                                            <td><span class={if ok { "qlw-badge is-ok" } else { "qlw-badge is-bad" }}>{if ok { "Memenuhi" } else { "Melebihi" }}</span></td>
                                                        </tr>
                                                    }
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                })}
                                <div class="aureka-form-grid">
                                    <label class="aureka-field"><span>"Bulan (1–12)"</span><input class="qlw-input" type="number" min="1" max="12" prop:value=move || month_in.get() on:input=move |ev| set_month_in.set(event_target_value(&ev)) /></label>
                                    <label class="aureka-field"><span>"BOD (≤ 30 mg/L)"</span><input class="qlw-input" type="number" step="any" prop:value=move || bod_in.get() on:input=move |ev| set_bod_in.set(event_target_value(&ev)) /></label>
                                    <label class="aureka-field"><span>"COD (≤ 80 mg/L)"</span><input class="qlw-input" type="number" step="any" prop:value=move || cod_in.get() on:input=move |ev| set_cod_in.set(event_target_value(&ev)) /></label>
                                    <label class="aureka-field"><span>"TSS (≤ 30 mg/L)"</span><input class="qlw-input" type="number" step="any" prop:value=move || tss_in.get() on:input=move |ev| set_tss_in.set(event_target_value(&ev)) /></label>
                                    <label class="aureka-field"><span>"pH (6.0–9.0)"</span><input class="qlw-input" type="number" step="any" prop:value=move || ph_in.get() on:input=move |ev| set_ph_in.set(event_target_value(&ev)) /></label>
                                </div>
                                <div class="actions">
                                    <button type="button" class="qlw-btn qlw-btn-primary" disabled=move || saving.get() on:click=save_modal>"Simpan Parameter IPAL"</button>
                                </div>
                            }.into_any()
                        } else if is_skm {
                            view! {
                                <div class="aureka-form-grid">
                                    <label class="aureka-field"><span>"Bulan (1–12)"</span><input class="qlw-input" type="number" min="1" max="12" prop:value=move || month_in.get() on:input=move |ev| set_month_in.set(event_target_value(&ev)) /></label>
                                    <label class="aureka-field"><span>"Skor Rata-rata SKM"</span><input class="qlw-input" type="number" step="any" prop:value=move || score_in.get() on:input=move |ev| set_score_in.set(event_target_value(&ev)) /></label>
                                    <label class="aureka-field"><span>"Jumlah Responden"</span><input class="qlw-input" type="number" min="0" prop:value=move || resp_in.get() on:input=move |ev| set_resp_in.set(event_target_value(&ev)) /></label>
                                </div>
                                <div class="qlw-cell-sub">{move || {
                                    let s = score_in.get();
                                    let r = resp_in.get();
                                    let res = evaluate_month_v2(&ind_preview, &json!({"score_mean": s, "respondents": r}), &[], 1);
                                    res.value.map(|v| format!("Pratinjau Engine v2: {}", format_value_v2(&ind_preview, v, false))).unwrap_or_else(|| "Masukkan skor dan jumlah responden.".to_string())
                                }}</div>
                                <div class="actions">
                                    <button type="button" class="qlw-btn qlw-btn-primary" disabled=move || saving.get() on:click=save_modal>{move || if saving.get() { "Menyimpan..." } else { "Simpan Skor SKM" }}</button>
                                </div>
                            }.into_any()
                        } else {
                            let ind_calc = ind_preview.clone();
                            view! {
                                <div class="aureka-form-grid">
                                    <label class="aureka-field"><span>"Bulan (1–12)"</span><input class="qlw-input" type="number" min="1" max="12" prop:value=move || month_in.get() on:input=move |ev| set_month_in.set(event_target_value(&ev)) /></label>
                                    <label class="aureka-field"><span>"Numerator"</span><input class="qlw-input" type="number" step="any" prop:value=move || num_in.get() on:input=move |ev| set_num_in.set(event_target_value(&ev)) /></label>
                                    <label class="aureka-field"><span>"Denominator"</span><input class="qlw-input" type="number" step="any" prop:value=move || den_in.get() on:input=move |ev| set_den_in.set(event_target_value(&ev)) /></label>
                                    <label class="aureka-field"><span>"Atau Nilai Langsung"</span><input class="qlw-input" type="number" step="any" prop:value=move || val_in.get() on:input=move |ev| set_val_in.set(event_target_value(&ev)) /></label>
                                    {is_maternal.then(|| view! {
                                        <label class="aureka-field"><span>"Pendarahan"</span><input class="qlw-input" type="number" min="0" prop:value=move || cause_bleed.get() on:input=move |ev| set_cause_bleed.set(event_target_value(&ev)) /></label>
                                        <label class="aureka-field"><span>"Preeklampsia"</span><input class="qlw-input" type="number" min="0" prop:value=move || cause_pre.get() on:input=move |ev| set_cause_pre.set(event_target_value(&ev)) /></label>
                                        <label class="aureka-field"><span>"Sepsis"</span><input class="qlw-input" type="number" min="0" prop:value=move || cause_sep.get() on:input=move |ev| set_cause_sep.set(event_target_value(&ev)) /></label>
                                    })}
                                </div>
                                <div class="qlw-cell-sub">{move || {
                                    let res = evaluate_month_v2(
                                        &ind_calc,
                                        &json!({"numerator": num_in.get(), "denominator": den_in.get(), "value": val_in.get()}),
                                        &[],
                                        1,
                                    );
                                    match res.status {
                                        StatusV2::NotApplicable => "Pratinjau Engine v2: N/A (Denominator 0)".to_string(),
                                        StatusV2::NoData => "Isi numerator/denominator atau nilai langsung untuk pratinjau.".to_string(),
                                        _ => res.value.map(|v| {
                                            let st = match res.status {
                                                StatusV2::Met => "Tercapai",
                                                StatusV2::NotMet => "Belum Tercapai",
                                                _ => "Perlu Tinjauan",
                                            };
                                            format!("Pratinjau Engine v2: {} ({st})", format_value_v2(&ind_calc, v, false))
                                        }).unwrap_or_else(|| "Input belum valid.".to_string()),
                                    }
                                }}</div>
                                <div class="actions">
                                    <button type="button" class="qlw-btn qlw-btn-primary" disabled=move || saving.get() on:click=save_modal>{move || if saving.get() { "Menyimpan..." } else { "Simpan Pengukuran SPM" }}</button>
                                </div>
                            }.into_any()
                        }}
                    </section>
                }
            })}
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
