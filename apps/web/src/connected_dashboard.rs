//! Live Neon-backed 7 Domain Overviews and 3-tab Monitoring Workspace.
use crate::connected_api::{
    api_post, csv_data_uri, f64_opt, num_field, parse_year_num, resolve_room_id, str_field,
};
use crate::split_pane_ui::{KpiItem, KpiStrip};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
struct PriorityRow {
    domain: String,
    title: String,
    unit: String,
    metric: String,
    slug: String,
    tone: String,
}

fn domain_heading(domain: &str) -> (&'static str, &'static str) {
    match domain {
        "clinical" => (
            "Ringkasan Kinerja Klinis",
            "Kepatuhan Clinical Pathway, PPK, Audit Medis/Mortalitas, dan evaluasi OPPE/FPPE terkini.",
        ),
        "pmkp" => (
            "Ringkasan Mutu & Keselamatan (PMKP)",
            "Ikhtisar terpadu indikator mutu (INM, IMP-RS, IMP-Unit), keselamatan pasien (IKP), risiko, dan sekretariat.",
        ),
        "ops" => (
            "Ringkasan Operasional & SDM",
            "Capaian Standar Pelayanan Minimal (SPM) 38 unit, direktori SDM, dan cakupan penugasan PIC.",
        ),
        "diklat" => (
            "Ringkasan Diklat & Kompetensi",
            "Kegiatan IHT, pelatihan eksternal, peserta didik Timkordik (R30), dan register sertifikat otomatis.",
        ),
        "gov" => (
            "Ringkasan Tata Kelola & Regulasi",
            "Pengendalian SK Direktur, dokumen SPO lintas unit, profil indikator mutu, dan profil risiko.",
        ),
        "exec-board" => (
            "Ringkasan Direksi & Dewan Pengawas",
            "Disposisi pimpinan, progres Tindak Lanjut (RTL/PDSA), evaluasi efektivitas, dan persetujuan mitigasi risiko.",
        ),
        _ => (
            "Ringkasan Eksekutif RSUD SSMA",
            "Pantauan real-time capaian mutu, keselamatan pasien, risiko, dan tindak lanjut lintas 38 unit.",
        ),
    }
}

/// Live Overview component powering all 7 domain overview pages.
#[component]
pub fn DomainOverviewWorkspace(
    domain: String,
    api_origin: String,
    auth_token: String,
    rooms: Signal<Vec<(i64, String)>>,
    is_superadmin: bool,
    default_room_id: Option<i64>,
    selected_year: ReadSignal<String>,
    selected_unit: ReadSignal<String>,
    on_navigate: Callback<(String, Option<String>)>,
    refresh_tick: ReadSignal<u64>,
) -> impl IntoView {
    let (kpis, set_kpis) = signal(Vec::<KpiItem>::new());
    let (priorities, set_priorities) = signal(Vec::<PriorityRow>::new());
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (local_tick, set_local_tick) = signal(0u64);

    let (title, desc) = domain_heading(&domain);
    let domain_sv = StoredValue::new(domain);
    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let yr = parse_year_num(&selected_year.get());
        let unit = selected_unit.get();
        let rm_list = rooms.get();
        let room_id = resolve_room_id(&rm_list, &unit, is_superadmin, default_room_id);
        let _r1 = refresh_tick.get();
        let _r2 = local_tick.get();

        let dom = domain_sv.get_value();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_loading.set(true);
        set_err_msg.set(None);

        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/dashboard/overview",
                json!({ "domain": dom, "profile_year": yr, "room_id": room_id }),
            )
            .await
            {
                Ok(val) => {
                    let parsed_kpis: Vec<KpiItem> = val["kpis"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .map(|item| {
                                    let tone: &'static str = match item["tone"].as_str() {
                                        Some("ok") => "ok",
                                        Some("warn") => "warn",
                                        Some("bad") => "bad",
                                        _ => "default",
                                    };
                                    KpiItem::new(
                                        str_field(item, "label"),
                                        str_field(item, "value"),
                                        str_field(item, "sub"),
                                        tone,
                                    )
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let parsed_pri: Vec<PriorityRow> = val["priorities"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .map(|item| PriorityRow {
                                    domain: str_field(item, "domain"),
                                    title: str_field(item, "title"),
                                    unit: str_field(item, "unit"),
                                    metric: str_field(item, "metric"),
                                    slug: item["slug"].as_str().unwrap_or("dashboard").to_string(),
                                    tone: item["tone"].as_str().unwrap_or("default").to_string(),
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    set_kpis.set(parsed_kpis);
                    set_priorities.set(parsed_pri);
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    let kpi_sig = Signal::derive(move || kpis.get());

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">{title}</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("Data Aktif · Tahun {} · {}", selected_year.get(), selected_unit.get())}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    <button
                        type="button"
                        class="qlw-btn qlw-btn-outline"
                        on:click=move |_| set_local_tick.update(|t| *t += 1)
                    >
                        {move || if loading.get() { "Memuat..." } else { "Muat Ulang" }}
                    </button>
                </div>
            </header>

            <p class="hint" style="margin:0 0 8px">{desc}</p>

            {move || err_msg.get().map(|err| view! {
                <div class="qlw-error-banner" role="alert">
                    <span>{err}</span>
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_local_tick.update(|t| *t += 1)>"Coba Lagi"</button>
                </div>
            })}

            <KpiStrip items=kpi_sig />

            <section class="card" style="padding:16px">
                <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;margin-bottom:10px">
                    <h3 style="margin:0;font-size:15px">"Daftar Prioritas Perhatian & Akses Cepat"</h3>
                    <span class="chip info">{move || format!("{} item", priorities.get().len())}</span>
                </div>
                {move || {
                    if loading.get() {
                        view! { <div class="empty-state"><p>"Memuat agregasi live dari server…"</p></div> }.into_any()
                    } else {
                        let list = priorities.get();
                        if list.is_empty() {
                            view! {
                                <div class="empty-state">
                                    <p>"Seluruh indikator pada cakupan ini dalam kondisi terkendali atau belum memerlukan eskalasi segera."</p>
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead>
                                            <tr>
                                                <th>"Domain"</th>
                                                <th>"Prioritas / Perhatian"</th>
                                                <th>"Unit"</th>
                                                <th>"Capaian / Status"</th>
                                                <th>"Tindakan"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {list.into_iter().map(|row| {
                                                let slug = row.slug.clone();
                                                let badge = match row.tone.as_str() {
                                                    "ok" => "qlw-badge is-ok",
                                                    "warn" => "qlw-badge is-warn",
                                                    "bad" => "qlw-badge is-bad",
                                                    _ => "qlw-badge is-neutral",
                                                };
                                                view! {
                                                    <tr>
                                                        <td><span class="chip info">{row.domain}</span></td>
                                                        <td><strong>{row.title}</strong></td>
                                                        <td>{row.unit}</td>
                                                        <td><span class=badge>{row.metric}</span></td>
                                                        <td>
                                                            <button
                                                                type="button"
                                                                class="aureka-link-btn"
                                                                on:click=move |_| on_navigate.run((slug.clone(), None))
                                                            >
                                                                "Buka Modul →"
                                                            </button>
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            }.into_any()
                        }
                    }
                }}
            </section>
            {(domain_sv.get_value() == "gov").then(|| view! {
                <crate::platform_engines_ui::GovernanceEnginesPanel
                    api_origin=origin_sv.get_value()
                    auth_token=token_sv.get_value()
                />
                <crate::enterprise_wave3_ui::AccreditationVaultPanel
                    api_origin=origin_sv.get_value()
                    auth_token=token_sv.get_value()
                    selected_year=selected_year
                />
            })}
            {(domain_sv.get_value() == "exec").then(|| view! {
                <section class="pe-drawer-bar" style="margin-top:12px">
                    <div>
                        <strong>"Kesiapan Akreditasi STARKES-2024 (Evidence Vault)"</strong>
                        <p class="hint" style="margin:2px 0 0">"Pantau kelengkapan 24 EP lintas Bab PMKP, SKP, TKRS, KPS, PPI, MRMIK & ekspor 1-klik Paket Telusur Surveior."</p>
                    </div>
                    <button type="button" class="btn primary" on:click=move |_| on_navigate.run(("akreditasi".to_string(), None))>
                        "Buka Evidence Vault STARKES →"
                    </button>
                </section>
            })}
        </div>
    }
}

/// Live 3-tab Monitoring Workspace:
/// - `capaian-rs`: Hospital KPIs, INM/IMP-RS/IMP-Unit monthly matrix & below-target alerts
/// - `laporan-presentasi`: Presentation-ready quarterly & 4-pillar summary + CSV/print export
/// - `kinerja-unit`: All 38 units table with PIC, entries, met/total indicators, validation & Logbook jump
#[component]
pub fn MonitoringWorkspace(
    tab: String,
    api_origin: String,
    auth_token: String,
    rooms: Signal<Vec<(i64, String)>>,
    is_superadmin: bool,
    default_room_id: Option<i64>,
    selected_year: ReadSignal<String>,
    selected_unit: ReadSignal<String>,
    on_select_unit: Callback<String>,
    on_navigate: Callback<(String, Option<String>)>,
) -> impl IntoView {
    let resolved_tab = if tab.is_empty() {
        "capaian-rs".to_string()
    } else {
        tab
    };
    if resolved_tab == "kinerja-unit" {
        return view! {
            <crate::monitoring_unit_workspace::MonitoringUnitWorkspace
                api_origin=api_origin
                auth_token=auth_token
                selected_year=selected_year
                on_select_unit=on_select_unit
                on_navigate=on_navigate
            />
        }
        .into_any();
    }
    let (payload, set_payload) = signal(Value::Null);
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (search, set_search) = signal(String::new());
    let (local_tick, set_local_tick) = signal(0u64);

    let tab_sv = StoredValue::new(resolved_tab.clone());
    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let yr = parse_year_num(&selected_year.get());
        let unit = selected_unit.get();
        let rm_list = rooms.get();
        let room_id = resolve_room_id(&rm_list, &unit, is_superadmin, default_room_id);
        let _tick = local_tick.get();

        let tab_now = tab_sv.get_value();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_loading.set(true);
        set_err_msg.set(None);

        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/dashboard/monitoring",
                json!({ "tab": tab_now, "profile_year": yr, "room_id": room_id }),
            )
            .await
            {
                Ok(val) => {
                    set_payload.set(val["data"].clone());
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    let heading = match resolved_tab.as_str() {
        "laporan-presentasi" => "Monitoring · Laporan & Presentasi",
        "kinerja-unit" => "Monitoring · Kinerja 38 Unit Kerja",
        _ => "Monitoring · Capaian Rumah Sakit",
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
                    {(resolved_tab == "laporan-presentasi").then(|| view! {
                        <button
                            type="button"
                            class="qlw-btn qlw-btn-outline"
                            on:click=move |_| {
                                if let Some(w) = web_sys::window() {
                                    let _ = w.print();
                                }
                            }
                        >
                            "Cetak / PDF"
                        </button>
                    })}
                    <button
                        type="button"
                        class="qlw-btn qlw-btn-outline"
                        on:click=move |_| set_local_tick.update(|t| *t += 1)
                    >
                        {move || if loading.get() { "Memuat..." } else { "Muat Ulang" }}
                    </button>
                </div>
            </header>

            {move || err_msg.get().map(|err| view! {
                <div class="qlw-error-banner" role="alert">
                    <span>{err}</span>
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_local_tick.update(|t| *t += 1)>"Coba Lagi"</button>
                </div>
            })}

            {move || {
                if loading.get() {
                    return view! { <div class="empty-state"><p>"Memuat data monitoring dari server…"</p></div> }.into_any();
                }
                let data = payload.get();
                match tab_sv.get_value().as_str() {
                    "laporan-presentasi" => {
                        let quarters = data["quarters"].as_array().cloned().unwrap_or_default();
                        let pillars = data["domain_recap"].as_array().cloned().unwrap_or_default();
                        let csv_rows: Vec<Vec<String>> = pillars
                            .iter()
                            .map(|p| vec![
                                str_field(p, "pillar"),
                                num_field(p, "total").to_string(),
                                num_field(p, "observations").to_string(),
                                str_field(p, "status"),
                            ])
                            .collect();
                        let csv_href = csv_data_uri(&["Pilar", "Jumlah Master", "Total Observasi/Tindak Lanjut", "Sumber"], &csv_rows);
                        view! {
                            <section class="qlw-kpi-strip">
                                {quarters.into_iter().map(|q| view! {
                                    <article class="qlw-kpi-card">
                                        <span class="qlw-kpi-label">{str_field(&q, "quarter")}</span>
                                        <strong class="qlw-kpi-value">{num_field(&q, "records")}</strong>
                                        <span class="qlw-kpi-sub">{format!("{} unit aktif melapor", num_field(&q, "active_units"))}</span>
                                    </article>
                                }).collect_view()}
                            </section>
                            <section class="card" style="padding:16px">
                                <div style="display:flex;justify-content:space-between;align-items:center;gap:12px;margin-bottom:10px;flex-wrap:wrap">
                                    <h3 style="margin:0;font-size:15px">"Rekap Eksekutif 4 Pilar Siap Presentasi (PMKP, IKP, Risiko, SPM)"</h3>
                                    <a class="qlw-btn qlw-btn-outline" href=csv_href download="rekap-presentasi-aureka.csv">"Unduh CSV Rekap"</a>
                                </div>
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead>
                                            <tr>
                                                <th>"Pilar Mutu & Keselamatan"</th>
                                                <th>"Total Profil / Register"</th>
                                                <th>"Observasi / Tindak Lanjut"</th>
                                                <th>"Status Data"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {pillars.into_iter().map(|p| view! {
                                                <tr>
                                                    <td><strong>{str_field(&p, "pillar")}</strong></td>
                                                    <td class="qlw-num">{num_field(&p, "total")}</td>
                                                    <td class="qlw-num">{num_field(&p, "observations")}</td>
                                                    <td><span class="qlw-badge is-ok">{str_field(&p, "status")}</span></td>
                                                </tr>
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            </section>
                            <crate::enterprise_wave3_ui::ExternalStandardExportPanel
                                api_origin=origin_sv.get_value()
                                auth_token=token_sv.get_value()
                                selected_year=selected_year
                            />
                        }.into_any()
                    }
                    "kinerja-unit" => {
                        let q = search.get().trim().to_lowercase();
                        let units: Vec<Value> = data["units"]
                            .as_array()
                            .cloned()
                            .unwrap_or_default()
                            .into_iter()
                            .filter(|u| {
                                q.is_empty()
                                    || str_field(u, "name").to_lowercase().contains(&q)
                                    || str_field(u, "pic").to_lowercase().contains(&q)
                                    || str_field(u, "code").to_lowercase().contains(&q)
                            })
                            .collect();
                        let active_units = units.iter().filter(|u| num_field(u, "total_entries") > 0).count();
                        let total_entries: i64 = units.iter().map(|u| num_field(u, "total_entries")).sum();
                        view! {
                            <section class="qlw-kpi-strip">
                                <article class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Total Unit RSUD SSMA"</span>
                                    <strong class="qlw-kpi-value">{units.len()}</strong>
                                    <span class="qlw-kpi-sub">"Master unit pelayanan & penunjang"</span>
                                </article>
                                <article class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Unit Aktif Melapor"</span>
                                    <strong class="qlw-kpi-value is-ok">{active_units}</strong>
                                    <span class="qlw-kpi-sub">"Memiliki entri logbook aktif"</span>
                                </article>
                                <article class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Total Entri Logbook"</span>
                                    <strong class="qlw-kpi-value">{total_entries}</strong>
                                    <span class="qlw-kpi-sub">{format!("Tahun {}", selected_year.get())}</span>
                                </article>
                            </section>
                            <div class="qlw-toolbar">
                                <div class="qlw-search-wrap">
                                    <input
                                        type="search"
                                        class="qlw-search-input"
                                        placeholder="Cari nama unit, kode, atau PIC unit..."
                                        prop:value=move || search.get()
                                        on:input=move |ev| set_search.set(event_target_value(&ev))
                                    />
                                </div>
                                <span class="qlw-row-counter">{format!("{} unit", units.len())}</span>
                            </div>
                            <div class="qlw-table-wrap">
                                <table class="qlw-table">
                                    <thead>
                                        <tr>
                                            <th>"Kode"</th>
                                            <th>"Nama Unit"</th>
                                            <th>"PIC Unit"</th>
                                            <th>"Total Entri"</th>
                                            <th>"Indikator Tercapai"</th>
                                            <th>"Status Validasi"</th>
                                            <th>"Aksi"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {units.into_iter().map(|u| {
                                            let uname = str_field(&u, "name");
                                            let uname_click = uname.clone();
                                            let val_st = str_field(&u, "validation_status");
                                            let badge = match val_st.as_str() {
                                                "Tepat Waktu" | "Data Aktif" => "qlw-badge is-ok",
                                                "Terlambat" => "qlw-badge is-warn",
                                                _ => "qlw-badge is-neutral",
                                            };
                                            view! {
                                                <tr>
                                                    <td class="qlw-num">{str_field(&u, "code")}</td>
                                                    <td><strong>{uname}</strong></td>
                                                    <td>{str_field(&u, "pic")}</td>
                                                    <td class="qlw-num">{num_field(&u, "total_entries")}</td>
                                                    <td class="qlw-num">{format!("{} / {}", num_field(&u, "met_indicators"), num_field(&u, "total_indicators"))}</td>
                                                    <td><span class=badge>{val_st}</span></td>
                                                    <td>
                                                        <button
                                                            type="button"
                                                            class="aureka-link-btn"
                                                            on:click=move |_| {
                                                                on_select_unit.run(uname_click.clone());
                                                                on_navigate.run(("quality".to_string(), None));
                                                            }
                                                        >
                                                            "Buka Logbook →"
                                                        </button>
                                                    </td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }
                    _ => {
                        // capaian-rs
                        let buckets = data["bucket_summary"].as_array().cloned().unwrap_or_default();
                        let monthly = data["monthly"].as_array().cloned().unwrap_or_default();
                        let below = data["below_target"].as_array().cloned().unwrap_or_default();
                        view! {
                            <section class="qlw-kpi-strip">
                                {buckets.into_iter().map(|b| {
                                    let avg = f64_opt(&b, "avg_rate").map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string());
                                    view! {
                                        <article class="qlw-kpi-card">
                                            <span class="qlw-kpi-label">{str_field(&b, "bucket")}</span>
                                            <strong class="qlw-kpi-value is-ok">{avg}</strong>
                                            <span class="qlw-kpi-sub">{format!("{} / {} indikator tercapai ({} berdata)", num_field(&b, "met"), num_field(&b, "total"), num_field(&b, "with_data"))}</span>
                                        </article>
                                    }
                                }).collect_view()}
                            </section>

                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 10px;font-size:15px">"Matriks Capaian Bulanan (Jan–Des) per Kategori"</h3>
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead>
                                            <tr>
                                                <th>"Kategori"</th>
                                                <th>"Jan"</th><th>"Feb"</th><th>"Mar"</th><th>"Apr"</th>
                                                <th>"Mei"</th><th>"Jun"</th><th>"Jul"</th><th>"Agu"</th>
                                                <th>"Sep"</th><th>"Okt"</th><th>"Nov"</th><th>"Des"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {["INM", "IMP-RS", "IMP-Unit"].into_iter().map(|bk| {
                                                let monthly_ref = monthly.clone();
                                                view! {
                                                    <tr>
                                                        <td><strong>{bk}</strong></td>
                                                        {(1..=12).map(|m| {
                                                            let cell = monthly_ref.iter().find(|r| r["bucket"].as_str() == Some(bk) && num_field(r, "month") == m);
                                                            let txt = cell.and_then(|c| f64_opt(c, "rate")).map(|v| format!("{v:.0}%")).unwrap_or_else(|| "—".to_string());
                                                            view! { <td class="qlw-num">{txt}</td> }
                                                        }).collect_view()}
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            </section>

                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 10px;font-size:15px">"Indikator di Bawah Target (Prioritas Perbaikan)"</h3>
                                {if below.is_empty() {
                                    view! { <div class="empty-state"><p>"Seluruh indikator dengan data saat ini memenuhi target standar."</p></div> }.into_any()
                                } else {
                                    view! {
                                        <div class="qlw-table-wrap">
                                            <table class="qlw-table">
                                                <thead>
                                                    <tr>
                                                        <th>"Kode"</th>
                                                        <th>"Kategori"</th>
                                                        <th>"Unit"</th>
                                                        <th>"Indikator"</th>
                                                        <th>"Target"</th>
                                                        <th>"Capaian"</th>
                                                    </tr>
                                                </thead>
                                                <tbody>
                                                    {below.into_iter().map(|b| {
                                                        let rate = f64_opt(&b, "rate").map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string());
                                                        view! {
                                                            <tr>
                                                                <td class="qlw-num">{str_field(&b, "code")}</td>
                                                                <td><span class="chip info">{str_field(&b, "bucket")}</span></td>
                                                                <td>{str_field(&b, "room_name")}</td>
                                                                <td>{str_field(&b, "title")}</td>
                                                                <td class="qlw-num">{str_field(&b, "target_text")}</td>
                                                                <td><span class="qlw-badge is-warn">{format!("{} ({}/{})", rate, num_field(&b, "num"), num_field(&b, "den"))}</span></td>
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
                }
            }}
        </div>
    }
    .into_any()
}
