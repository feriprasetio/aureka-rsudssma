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
                            <span>{move || format!("Live Neon · {} tercatat", rows.get().len())}</span>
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
                        view! { <div class="empty-state"><p>"Memuat data sekretariat PMKP dari Neon…"</p></div> }.into_any()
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
                                    <p>{if is_surat { "Belum ada surat/undangan tercatat di Neon. Klik '+ Tambah Surat' di kanan atas." } else { "Belum ada agenda rapat PMKP di Neon. Klik '+ Tambah Agenda' di kanan atas." }}</p>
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
        _ => "Manajemen Risiko · Risk Register Live Neon",
    };

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">{heading}</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("Live Neon · Tahun {} · {}", selected_year.get(), selected_unit.get())}</span>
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
                    return view! { <div class="empty-state"><p>"Memuat data manajemen risiko dari Neon…"</p></div> }.into_any();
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
                                                                                        set_notice.set(Some(resp["message"].as_str().unwrap_or("Tautan disimpan ke Neon.").to_string()));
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
                                    view! { <div class="empty-state"><p>"Belum ada Rencana Mitigasi Risiko di Neon. Klik '+ Tambah Mitigasi' di kanan atas."</p></div> }.into_any()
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
                                    <span class="qlw-kpi-sub">"Live Neon aureka_risk.risk_register"</span>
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
                                <h3 style="margin:0 0 10px;font-size:15px">"Matriks Peta Risiko 5×5 (Live Neon)"</h3>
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
                            <span>{move || format!("Live Neon · {} indikator SPM · Tahun {}", rows.get().len(), selected_year.get())}</span>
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
                        view! { <div class="empty-state"><p>"Memuat katalog & kalkulasi SPM dari Neon…"</p></div> }.into_any()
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
    let (search, set_search) = signal(String::new());
    let (local_tick, set_local_tick) = signal(0u64);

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
            match api_post(&origin, &token, ep, json!({ "profile_year": yr })).await {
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

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">{if is_team { "SDM · Matriks Tim & Penugasan PIC (38 Unit)" } else { "SDM · Direktori Sumber Daya Manusia" }}</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("Live Neon · {} baris", rows.get().len())}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_local_tick.update(|t| *t += 1)>"Muat Ulang"</button>
                </div>
            </header>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}

            <div class="qlw-toolbar">
                <div class="qlw-search-wrap">
                    <input type="search" class="qlw-search-input" placeholder="Cari nama staf, profesi, atau unit kerja..." prop:value=move || search.get() on:input=move |ev| set_search.set(event_target_value(&ev)) />
                </div>
                <span class="qlw-row-counter">{move || format!("{} tercatat", rows.get().len())}</span>
            </div>

            {move || {
                if loading.get() {
                    return view! { <div class="empty-state"><p>"Memuat data SDM dari Neon…"</p></div> }.into_any();
                }
                let q = search.get().trim().to_lowercase();
                if is_team {
                    let list: Vec<Value> = rows.get().into_iter().filter(|r| q.is_empty() || str_field(r, "room_name").to_lowercase().contains(&q) || str_field(r, "account_pics").to_lowercase().contains(&q)).collect();
                    view! {
                        <div class="qlw-table-wrap">
                            <table class="qlw-table">
                                <thead><tr><th>"Kode"</th><th>"Unit Kerja (38 Unit)"</th><th>"Akun PIC Unit"</th><th>"Anggota Tim Terkunci"</th></tr></thead>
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
                    let dir: Vec<Value> = rows.get().into_iter().filter(|r| q.is_empty() || str_field(r, "display_name").to_lowercase().contains(&q) || str_field(r, "source_unit").to_lowercase().contains(&q)).collect();
                    let det: Vec<Value> = detected.get().into_iter().filter(|r| q.is_empty() || str_field(r, "name").to_lowercase().contains(&q) || str_field(r, "unit_name").to_lowercase().contains(&q)).collect();
                    view! {
                        <section class="card" style="padding:16px">
                            <h3 style="margin:0 0 10px;font-size:15px">"Direktori SDM Resmi (staff_directory)"</h3>
                            {if dir.is_empty() {
                                view! { <div class="empty-state"><p>"Belum ada entri SDM resmi. Klik '+ Tambah SDM' di kanan atas untuk mendaftarkan."</p></div> }.into_any()
                            } else {
                                view! {
                                    <div class="qlw-table-wrap">
                                        <table class="qlw-table">
                                            <thead><tr><th>"Kode"</th><th>"Nama Lengkap"</th><th>"Profesi"</th><th>"Unit"</th><th>"Status"</th></tr></thead>
                                            <tbody>
                                                {dir.into_iter().map(|r| view! {
                                                    <tr>
                                                        <td class="qlw-num">{str_field(&r, "employee_code")}</td>
                                                        <td><strong>{str_field(&r, "display_name")}</strong></td>
                                                        <td>{str_field(&r, "profession_group")}</td>
                                                        <td>{str_field(&r, "source_unit")}</td>
                                                        <td><span class="qlw-badge is-ok">{str_field(&r, "directory_status")}</span></td>
                                                    </tr>
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                }.into_any()
                            }}
                        </section>

                        <section class="card" style="padding:16px">
                            <h3 style="margin:0 0 10px;font-size:15px">"Nama Staf Terdeteksi Otomatis dari Logbook (26 Unit)"</h3>
                            {if det.is_empty() {
                                view! { <div class="empty-state"><p>"Belum ada nama staf terdeteksi untuk pencarian ini."</p></div> }.into_any()
                            } else {
                                view! {
                                    <div class="qlw-table-wrap">
                                        <table class="qlw-table">
                                            <thead><tr><th>"Nama Staf"</th><th>"Kolom Peran"</th><th>"Unit Asal"</th><th>"Entri Logbook"</th></tr></thead>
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
                        </section>
                        <crate::platform_engines_ui::StaffAliasMergePanel
                            api_origin=origin_sv.get_value()
                            auth_token=token_sv.get_value()
                        />
                    }.into_any()
                }
            }}
        </div>
    }
}
