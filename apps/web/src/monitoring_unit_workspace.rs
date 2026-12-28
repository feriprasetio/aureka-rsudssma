//! Monitoring -> Kinerja Unit (38 Unit Kerja RSUD SSMA)
//! Opsi C Calm Minimalist: 4 KPI, Matriks Bulanan 38x12 + Mini Trend Bar,
//! Ringkasan & Peringkat (Dual Progress Bar), Slide-Over Detail Drawer, Mode Rapat, NARA AI.
use crate::connected_api::{api_post, f64_opt, num_field, parse_year_num, str_field};
use crate::doc_generator::download_csv;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};

const BIDANG_OPTIONS: [&str; 5] = [
    "Semua Bidang",
    "Bagian Umum",
    "Bidang Pelayanan Medik dan Keperawatan",
    "Bidang Penunjang Medik dan Non Medik",
    "Bidang Pengembangan dan Pengendalian Mutu, Pemasaran dan Hubungan Masyarakat",
];

const MONTHS_ID: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

fn unit_rapor_status(compliance: f64, quality: f64) -> &'static str {
    if compliance >= 80.0 && quality >= 80.0 {
        "Teladan"
    } else if compliance >= 80.0 && quality < 80.0 {
        "Mutu Perlu Ditingkatkan"
    } else if compliance < 80.0 && quality >= 80.0 {
        "Belum Rutin Lapor"
    } else {
        "Perlu Pendampingan"
    }
}

#[component]
pub fn MonitoringUnitWorkspace(
    api_origin: String,
    auth_token: String,
    selected_year: ReadSignal<String>,
    on_select_unit: Callback<String>,
    on_navigate: Callback<(String, Option<String>)>,
) -> impl IntoView {
    let (data, set_data) = signal(json!({}));
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (report_type, set_report_type) = signal("ALL".to_string());
    let (view_mode, set_view_mode) = signal("matriks".to_string());
    let (bidang_filter, set_bidang_filter) = signal("Semua Bidang".to_string());
    let (search, set_search) = signal(String::new());
    let (only_delinquent, set_only_delinquent) = signal(false);
    let (sort_asc, set_sort_asc) = signal(true);
    let (rapor_filter, set_rapor_filter) = signal("ALL".to_string());
    let (meeting_mode, set_meeting_mode) = signal(false);
    let (drawer_unit, set_drawer_unit) = signal(Option::<Value>::None);
    let (local_tick, set_local_tick) = signal(0u32);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let yr = parse_year_num(&selected_year.get());
        let rtype = report_type.get();
        let _tick = local_tick.get();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/monitoring/unit-compliance",
                json!({ "year": yr, "report_type": rtype }),
            )
            .await
            {
                Ok(val) => {
                    set_data.set(val["data"].clone());
                    set_loading.set(false);
                }
                Err(_) => {
                    match api_post(
                        &origin,
                        &token,
                        "/api/v1/dashboard/monitoring",
                        json!({ "tab": "kinerja-unit", "profile_year": yr }),
                    )
                    .await
                    {
                        Ok(val) => {
                            let raw_units =
                                val["data"]["units"].as_array().cloned().unwrap_or_default();
                            let units: Vec<Value> = raw_units
                                .into_iter()
                                .enumerate()
                                .map(|(idx, u)| {
                                    let name = str_field(&u, "name");
                                    let low = name.to_lowercase();
                                    let bidang = if low.contains("umum")
                                        || low.contains("keuangan")
                                        || low.contains("sdm")
                                        || low.contains("tu")
                                    {
                                        "Bagian Umum"
                                    } else if low.contains("mutu")
                                        || low.contains("pmkp")
                                        || low.contains("humas")
                                        || low.contains("diklat")
                                    {
                                        "Bidang Pengembangan dan Pengendalian Mutu, Pemasaran dan Hubungan Masyarakat"
                                    } else if low.contains("lab")
                                        || low.contains("radiologi")
                                        || low.contains("farmasi")
                                        || low.contains("gizi")
                                        || low.contains("cssd")
                                        || low.contains("rekam medis")
                                        || low.contains("ipsrs")
                                    {
                                        "Bidang Penunjang Medik dan Non Medik"
                                    } else {
                                        "Bidang Pelayanan Medik dan Keperawatan"
                                    };
                                    let entries = num_field(&u, "total_entries");
                                    let met = num_field(&u, "met_indicators");
                                    let tot = num_field(&u, "total_indicators").max(1);
                                    let qual_pct = ((met as f64 / tot as f64) * 100.0).min(100.0);
                                    let comp_pct = if entries > 0 { 100.0 } else { 0.0 };
                                    let val_st = str_field(&u, "validation_status");
                                    let cell_st = if entries > 0 {
                                        if val_st == "Terlambat" {
                                            "terlambat"
                                        } else {
                                            "tepat_waktu"
                                        }
                                    } else {
                                        "belum_lapor"
                                    };
                                    let months: Vec<Value> = (1..=12)
                                        .map(|m| {
                                            json!({
                                                "month": m,
                                                "status": cell_st,
                                                "entries": entries,
                                                "delay_days": 0
                                            })
                                        })
                                        .collect();
                                    json!({
                                        "room_id": (idx + 1) as i64,
                                        "code": str_field(&u, "code"),
                                        "name": name,
                                        "pic": str_field(&u, "pic"),
                                        "bidang": bidang,
                                        "reported_months": if entries > 0 { 12 } else { 0 },
                                        "ontime_months": if cell_st == "tepat_waktu" { 12 } else { 0 },
                                        "elapsed_months": 12,
                                        "compliance_pct": comp_pct,
                                        "quality_achievement_pct": qual_pct,
                                        "streak_months": if cell_st == "tepat_waktu" { 12 } else { 0 },
                                        "reminder_count": 0,
                                        "months": months
                                    })
                                })
                                .collect();
                            let active = units
                                .iter()
                                .filter(|u| f64_opt(u, "compliance_pct").unwrap_or(0.0) > 0.0)
                                .count();
                            let pct = if units.is_empty() {
                                0.0
                            } else {
                                (active as f64 / units.len() as f64) * 100.0
                            };
                            let monthly_rates: Vec<Value> = (1..=12)
                                .map(|m| json!({ "month": m, "pct": pct }))
                                .collect();
                            set_data.set(json!({
                                "year": yr,
                                "report_type": rtype,
                                "cutoff_day": 5,
                                "monthly_rates": monthly_rates,
                                "units": units
                            }));
                            set_loading.set(false);
                        }
                        Err(e) => {
                            set_err_msg.set(Some(e));
                            set_loading.set(false);
                        }
                    }
                }
            }
        });
    });

    let send_reminder = move |room_id: i64, code: String, name: String| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let yr = parse_year_num(&selected_year.get());
        let rtype = report_type.get_untracked();
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/monitoring/unit-reminder",
                json!({
                    "unit_id": code,
                    "room_id": room_id,
                    "period_year": yr,
                    "period_month": 12,
                    "report_type": rtype,
                    "message": format!("Pengingat pelaporan bulanan untuk unit {}. Mohon segera melengkapi laporan sebelum batas cut-off.", name)
                }),
            )
            .await
            {
                Ok(_) => {
                    set_notice.set(Some(format!("Pengingat terkirim ke PIC {name}.")));
                    set_local_tick.update(|t| *t += 1);
                }
                Err(e) => set_err_msg.set(Some(e)),
            }
        });
    };

    let submit_ikp_nihil = move |room_id: i64, name: String| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let yr = parse_year_num(&selected_year.get());
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/monitoring/ikp-nihil",
                json!({ "room_id": room_id, "period_year": yr, "period_month": 12 }),
            )
            .await
            {
                Ok(_) => {
                    set_notice.set(Some(format!("Lapor Nihil IKP tercatat untuk {name}.")));
                    set_local_tick.update(|t| *t += 1);
                }
                Err(e) => set_err_msg.set(Some(e)),
            }
        });
    };

    let root_class = move || {
        if meeting_mode.get() {
            "qlw-root is-meeting-mode"
        } else {
            "qlw-root"
        }
    };

    view! {
        <div class=root_class>
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">"Monitoring · Kinerja Unit Kerja"</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || {
                                let cutoff = num_field(&data.get(), "cutoff_day").max(5);
                                format!("Status Kepatuhan Pelaporan · Tahun {} · Batas Lapor Tgl {}", selected_year.get(), cutoff)
                            }}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    <button
                        type="button"
                        class=move || if meeting_mode.get() { "qlw-btn qlw-btn-primary" } else { "qlw-btn qlw-btn-outline" }
                        on:click=move |_| set_meeting_mode.update(|m| *m = !*m)
                    >
                        {move || if meeting_mode.get() { "Keluar Mode Rapat" } else { "Mode Rapat" }}
                    </button>
                    <button
                        type="button"
                        class="qlw-btn qlw-btn-outline"
                        on:click=move |_| on_navigate.run(("nara".to_string(), None))
                    >
                        "Analisis NARA"
                    </button>
                    <button
                        type="button"
                        class="qlw-btn qlw-btn-outline"
                        on:click=move |_| {
                            let units = data.get()["units"].as_array().cloned().unwrap_or_default();
                            let rows: Vec<Vec<String>> = units.iter().map(|u| vec![
                                str_field(u, "code"),
                                str_field(u, "name"),
                                str_field(u, "bidang"),
                                str_field(u, "pic"),
                                format!("{}%", f64_opt(u, "compliance_pct").unwrap_or(0.0)),
                                format!("{}%", f64_opt(u, "quality_achievement_pct").unwrap_or(0.0)),
                            ]).collect();
                            download_csv(
                                &format!("rekap-kinerja-unit-{}.csv", selected_year.get_untracked()),
                                &["Kode", "Unit Kerja", "Bidang", "PIC", "Kepatuhan Lapor", "Capaian Mutu"],
                                &rows,
                            );
                        }
                    >
                        "Ekspor Rekap"
                    </button>
                </div>
            </header>

            {move || err_msg.get().map(|err| view! {
                <div class="qlw-error-banner" role="alert">
                    <span>{err}</span>
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_local_tick.update(|t| *t += 1)>"Coba Lagi"</button>
                </div>
            })}
            {move || notice.get().map(|msg| view! {
                <div class="chip success">{msg}</div>
            })}

            {move || {
                if loading.get() {
                    return view! { <div class="empty-state"><p>"Memuat data kepatuhan 38 unit kerja…"</p></div> }.into_any();
                }
                let d = data.get();
                let all_units = d["units"].as_array().cloned().unwrap_or_default();
                let total_units = all_units.len().max(1);
                let reported_now = all_units.iter().filter(|u| f64_opt(u, "compliance_pct").unwrap_or(0.0) > 0.0).count();
                let ontime_now = all_units.iter().filter(|u| num_field(u, "ontime_months") > 0).count();
                let delinquent_now = total_units.saturating_sub(reported_now);
                let ytd_avg = if all_units.is_empty() {
                    0.0
                } else {
                    all_units.iter().map(|u| f64_opt(u, "compliance_pct").unwrap_or(0.0)).sum::<f64>() / all_units.len() as f64
                };
                let pct_now = (reported_now as f64 / total_units as f64) * 100.0;
                let pct_ontime = (ontime_now as f64 / total_units as f64) * 100.0;

                let q = search.get().trim().to_lowercase();
                let bf = bidang_filter.get();
                let only_del = only_delinquent.get();
                let rf = rapor_filter.get();

                let mut filtered: Vec<Value> = all_units
                    .iter()
                    .filter(|u| {
                        let ok_q = q.is_empty()
                            || str_field(u, "name").to_lowercase().contains(&q)
                            || str_field(u, "pic").to_lowercase().contains(&q)
                            || str_field(u, "code").to_lowercase().contains(&q);
                        let ok_b = bf == "Semua Bidang" || str_field(u, "bidang") == bf;
                        let comp = f64_opt(u, "compliance_pct").unwrap_or(0.0);
                        let qual = f64_opt(u, "quality_achievement_pct").unwrap_or(0.0);
                        let ok_del = !only_del || comp < 80.0;
                        let ok_rapor = rf == "ALL" || unit_rapor_status(comp, qual) == rf;
                        ok_q && ok_b && ok_del && ok_rapor
                    })
                    .cloned()
                    .collect();

                filtered.sort_by(|a, b| {
                    let ca = f64_opt(a, "compliance_pct").unwrap_or(0.0);
                    let cb = f64_opt(b, "compliance_pct").unwrap_or(0.0);
                    if sort_asc.get() {
                        ca.partial_cmp(&cb).unwrap_or(std::cmp::Ordering::Equal)
                    } else {
                        cb.partial_cmp(&ca).unwrap_or(std::cmp::Ordering::Equal)
                    }
                });

                let monthly_rates = d["monthly_rates"].as_array().cloned().unwrap_or_default();

                view! {
                    <section class="qlw-kpi-strip">
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"Kepatuhan Bulan Ini"</span>
                            <strong class="qlw-kpi-value is-ok">{format!("{pct_now:.1}%")}</strong>
                            <span class="qlw-kpi-sub">{format!("{reported_now}/{} unit melapor", all_units.len())}</span>
                        </article>
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"Tepat Waktu (On-Time)"</span>
                            <strong class="qlw-kpi-value">{format!("{pct_ontime:.1}%")}</strong>
                            <span class="qlw-kpi-sub">{format!("{ontime_now} unit sebelum batas cut-off")}</span>
                        </article>
                        <article
                            class="qlw-kpi-card"
                            style="cursor:pointer"
                            on:click=move |_| set_only_delinquent.update(|v| *v = !*v)
                        >
                            <span class="qlw-kpi-label">"Perlu Tindak Lanjut"</span>
                            <strong class="qlw-kpi-value is-warn">{delinquent_now}</strong>
                            <span class="qlw-kpi-sub">{move || if only_delinquent.get() { "Filter aktif · Klik untuk reset" } else { "Klik untuk filter unit menunggak" }}</span>
                        </article>
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"Kepatuhan YTD"</span>
                            <strong class="qlw-kpi-value">{format!("{ytd_avg:.1}%")}</strong>
                            <span class="qlw-kpi-sub">{format!("Rata-rata kumulatif tahun {}", selected_year.get())}</span>
                        </article>
                    </section>

                    <div class="qlw-toolbar" style="flex-wrap:wrap;gap:10px">
                        <div class="btn-group">
                            {[
                                ("ALL", "Semua Laporan"),
                                ("INM", "Indikator Mutu"),
                                ("SPM", "SPM"),
                                ("IKP", "IKP / Nihil"),
                            ].into_iter().map(|(k, lbl)| {
                                let k_s = k.to_string();
                                let k_click = k_s.clone();
                                view! {
                                    <button
                                        type="button"
                                        class=move || if report_type.get() == k_s { "seg-pill is-active" } else { "seg-pill" }
                                        on:click=move |_| set_report_type.set(k_click.clone())
                                    >{lbl}</button>
                                }
                            }).collect_view()}
                        </div>
                        <div style="display:flex;gap:8px;flex-wrap:wrap;align-items:center;margin-left:auto">
                            <div class="btn-group">
                                <button
                                    type="button"
                                    class=move || if view_mode.get() == "matriks" { "seg-pill is-active" } else { "seg-pill" }
                                    on:click=move |_| set_view_mode.set("matriks".to_string())
                                >"Matriks Bulanan"</button>
                                <button
                                    type="button"
                                    class=move || if view_mode.get() == "peringkat" { "seg-pill is-active" } else { "seg-pill" }
                                    on:click=move |_| set_view_mode.set("peringkat".to_string())
                                >"Ringkasan & Peringkat"</button>
                            </div>
                            <select
                                class="qlw-select"
                                on:change=move |ev| set_bidang_filter.set(event_target_value(&ev))
                            >
                                {BIDANG_OPTIONS.into_iter().map(|b| view! {
                                    <option value=b selected=move || bidang_filter.get() == b>{b}</option>
                                }).collect_view()}
                            </select>
                            <input
                                type="search"
                                class="qlw-search-input"
                                placeholder="Cari nama unit atau PIC..."
                                prop:value=move || search.get()
                                on:input=move |ev| set_search.set(event_target_value(&ev))
                            />
                        </div>
                    </div>

                    {if view_mode.get() == "matriks" {
                        view! {
                            <section class="card" style="padding:14px">
                                <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
                                    <strong style="font-size:13px">"Tren Kepatuhan Bulanan RS (Jan–Des)"</strong>
                                    <button
                                        type="button"
                                        class="btn"
                                        on:click=move |_| set_sort_asc.update(|s| *s = !*s)
                                    >
                                        {move || if sort_asc.get() { "Urut: Tertinggal → Terpatuh" } else { "Urut: Terpatuh → Tertinggal" }}
                                    </button>
                                </div>
                                <div style="display:grid;grid-template-columns:repeat(12,1fr);gap:6px;align-items:end;height:56px;margin-bottom:12px">
                                    {monthly_rates.into_iter().enumerate().map(|(idx, mr)| {
                                        let pct = f64_opt(&mr, "pct").unwrap_or(0.0);
                                        let h = (pct * 0.42).max(4.0);
                                        view! {
                                            <div style="display:flex;flex-direction:column;align-items:center;gap:2px">
                                                <div style=format!("width:100%;height:{h:.0}px;background:var(--accent);border-radius:3px 3px 0 0;opacity:0.85") title=format!("{}: {pct:.0}%", MONTHS_ID[idx])></div>
                                                <span style="font-size:10px;color:var(--muted)">{format!("{pct:.0}%")}</span>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>

                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead>
                                            <tr>
                                                <th>"Unit Kerja & PIC"</th>
                                                {MONTHS_ID.into_iter().map(|m| view! { <th class="qlw-num">{m}</th> }).collect_view()}
                                                <th class="qlw-num">"Skor"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {filtered.into_iter().map(|u| {
                                                let u_click = u.clone();
                                                let uname = str_field(&u, "name");
                                                let pic = str_field(&u, "pic");
                                                let rep = num_field(&u, "reported_months");
                                                let elap = num_field(&u, "elapsed_months").max(1);
                                                let comp = f64_opt(&u, "compliance_pct").unwrap_or(0.0);
                                                let months = u["months"].as_array().cloned().unwrap_or_default();
                                                view! {
                                                    <tr style="cursor:pointer" tabindex="0" role="button" on:click=move |_| set_drawer_unit.set(Some(u_click.clone()))>
                                                        <td>
                                                            <strong>{uname}</strong>
                                                            <div style="font-size:11px;color:var(--muted)">{pic}</div>
                                                        </td>
                                                        {months.into_iter().map(|cell| {
                                                            let st = str_field(&cell, "status");
                                                            let entries = num_field(&cell, "entries");
                                                            let delay = num_field(&cell, "delay_days");
                                                            let (sym, cls, tip) = match st.as_str() {
                                                                "tepat_waktu" => ("✓", "qlw-badge is-ok", format!("Tepat Waktu · {entries} entri")),
                                                                "terlambat" => ("⏱", "qlw-badge is-warn", format!("Terlambat {delay} hari · {entries} entri")),
                                                                "draft" => ("◐", "chip info", format!("Draft · {entries} entri belum final")),
                                                                "belum_lapor" => ("!", "qlw-badge is-bad", "Belum Lapor".to_string()),
                                                                _ => ("—", "qlw-badge is-neutral", "Belum Jatuh Tempo".to_string()),
                                                            };
                                                            view! {
                                                                <td class="qlw-num" title=tip>
                                                                    <span class=cls>{sym}</span>
                                                                </td>
                                                            }
                                                        }).collect_view()}
                                                        <td class="qlw-num">
                                                            <strong>{format!("{rep}/{elap} · {comp:.0}%")}</strong>
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                                <div style="display:flex;gap:14px;flex-wrap:wrap;margin-top:10px;font-size:12px;color:var(--muted)">
                                    <span>"✓ Tepat Waktu"</span>
                                    <span>"⏱ Terlambat"</span>
                                    <span>"◐ Draft"</span>
                                    <span>"! Belum Lapor"</span>
                                    <span>"— Belum Jatuh Tempo"</span>
                                </div>
                            </section>
                        }.into_any()
                    } else {
                        let mut top5 = all_units.clone();
                        top5.sort_by(|a, b| f64_opt(b, "compliance_pct").unwrap_or(0.0).partial_cmp(&f64_opt(a, "compliance_pct").unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal));
                        top5.truncate(5);

                        let mut lag5 = all_units.clone();
                        lag5.sort_by(|a, b| f64_opt(a, "compliance_pct").unwrap_or(0.0).partial_cmp(&f64_opt(b, "compliance_pct").unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal));
                        lag5.truncate(5);

                        view! {
                            <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(320px,1fr));gap:14px;margin-bottom:14px">
                                <section class="card" style="padding:14px">
                                    <h3 style="margin:0 0 10px;font-size:14px">"Apresiasi · Unit Paling Patuh"</h3>
                                    {top5.into_iter().map(|u| {
                                        let streak = num_field(&u, "streak_months");
                                        let comp = f64_opt(&u, "compliance_pct").unwrap_or(0.0);
                                        view! {
                                            <div style="display:flex;justify-content:space-between;align-items:center;padding:6px 0;border-bottom:1px solid var(--border)">
                                                <div>
                                                    <strong>{str_field(&u, "name")}</strong>
                                                    <div style="font-size:11px;color:var(--muted)">{format!("{streak} bln berturut")}</div>
                                                </div>
                                                <span class="qlw-badge is-ok">{format!("{comp:.0}%")}</span>
                                            </div>
                                        }
                                    }).collect_view()}
                                </section>
                                <section class="card" style="padding:14px">
                                    <h3 style="margin:0 0 10px;font-size:14px">"Prioritas Pendampingan"</h3>
                                    {lag5.into_iter().map(|u| {
                                        let rid = num_field(&u, "room_id");
                                        let code = str_field(&u, "code");
                                        let uname = str_field(&u, "name");
                                        let uname_btn = uname.clone();
                                        let rem = num_field(&u, "reminder_count");
                                        let rem_lbl = if rem > 0 { format!("Diingatkan {rem}x") } else { "Belum diingatkan".to_string() };
                                        view! {
                                            <div style="display:flex;justify-content:space-between;align-items:center;padding:6px 0;border-bottom:1px solid var(--border)">
                                                <div>
                                                    <strong>{uname}</strong>
                                                    <div style="font-size:11px;color:var(--muted)">{rem_lbl}</div>
                                                </div>
                                                <button
                                                    type="button"
                                                    class="btn"
                                                    on:click=move |_| send_reminder(rid, code.clone(), uname_btn.clone())
                                                >"Ingatkan PIC"</button>
                                            </div>
                                        }
                                    }).collect_view()}
                                </section>
                            </div>

                            <section class="card" style="padding:14px">
                                <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px;margin-bottom:10px">
                                    <h3 style="margin:0;font-size:15px">"Rapor Kinerja Unit"</h3>
                                    <div class="btn-group">
                                        {["ALL", "Teladan", "Mutu Perlu Ditingkatkan", "Belum Rutin Lapor", "Perlu Pendampingan"].into_iter().map(|st| {
                                            let st_s = st.to_string();
                                            let st_c = st_s.clone();
                                            let lbl = if st == "ALL" { "Semua" } else { st };
                                            view! {
                                                <button
                                                    type="button"
                                                    class=move || if rapor_filter.get() == st_s { "btn primary" } else { "btn" }
                                                    on:click=move |_| set_rapor_filter.set(st_c.clone())
                                                >{lbl}</button>
                                            }
                                        }).collect_view()}
                                    </div>
                                </div>
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead>
                                            <tr>
                                                <th>"Unit Kerja"</th>
                                                <th>"Kepatuhan Lapor (%)"</th>
                                                <th>"Capaian Mutu (%)"</th>
                                                <th>"Status"</th>
                                                <th>"Aksi"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {filtered.into_iter().map(|u| {
                                                let u_click = u.clone();
                                                let comp = f64_opt(&u, "compliance_pct").unwrap_or(0.0);
                                                let qual = f64_opt(&u, "quality_achievement_pct").unwrap_or(0.0);
                                                let st = unit_rapor_status(comp, qual);
                                                let cls = match st {
                                                    "Teladan" => "qlw-badge is-ok",
                                                    "Perlu Pendampingan" => "qlw-badge is-bad",
                                                    _ => "qlw-badge is-warn",
                                                };
                                                view! {
                                                    <tr>
                                                        <td><strong>{str_field(&u, "name")}</strong></td>
                                                        <td>
                                                            <div style="display:flex;align-items:center;gap:6px">
                                                                <div style="flex:1;height:8px;background:var(--surface-2);border-radius:4px;overflow:hidden">
                                                                    <div style=format!("width:{comp:.0}%;height:100%;background:var(--accent)")></div>
                                                                </div>
                                                                <span class="qlw-num">{format!("{comp:.0}%")}</span>
                                                            </div>
                                                        </td>
                                                        <td>
                                                            <div style="display:flex;align-items:center;gap:6px">
                                                                <div style="flex:1;height:8px;background:var(--surface-2);border-radius:4px;overflow:hidden">
                                                                    <div style=format!("width:{qual:.0}%;height:100%;background:var(--success)")></div>
                                                                </div>
                                                                <span class="qlw-num">{format!("{qual:.0}%")}</span>
                                                            </div>
                                                        </td>
                                                        <td><span class=cls>{st}</span></td>
                                                        <td>
                                                            <button type="button" class="btn" on:click=move |_| set_drawer_unit.set(Some(u_click.clone()))>"Detail"</button>
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            </section>
                        }.into_any()
                    }}

                    {move || drawer_unit.get().map(|du| {
                        let rid = num_field(&du, "room_id");
                        let code = str_field(&du, "code");
                        let uname = str_field(&du, "name");
                        let uname_rem = uname.clone();
                        let uname_nihil = uname.clone();
                        let uname_jump = uname.clone();
                        view! {
                            <section class="card" style="padding:16px;margin-top:12px;border-left:3px solid var(--accent)">
                                <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px">
                                    <div>
                                        <h3 style="margin:0;font-size:15px">{format!("Detail Unit · {} ({})", uname, code)}</h3>
                                        <p class="hint" style="margin:2px 0 0">{format!("PIC: {} · {}", str_field(&du, "pic"), str_field(&du, "bidang"))}</p>
                                    </div>
                                    <button type="button" class="btn" on:click=move |_| set_drawer_unit.set(None)>"Tutup"</button>
                                </div>
                                <div style="display:flex;gap:8px;flex-wrap:wrap">
                                    <button type="button" class="btn primary" on:click=move |_| send_reminder(rid, code.clone(), uname_rem.clone())>"Ingatkan PIC"</button>
                                    <button type="button" class="btn" on:click=move |_| submit_ikp_nihil(rid, uname_nihil.clone())>"Catat Lapor Nihil IKP"</button>
                                    <button type="button" class="btn" on:click=move |_| {
                                        on_select_unit.run(uname_jump.clone());
                                        on_navigate.run(("quality".to_string(), None));
                                    }>"Buka Logbook Unit →"</button>
                                </div>
                            </section>
                        }
                    })}
                }.into_any()
            }}
        </div>
    }
}
