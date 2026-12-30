//! Live Neon-backed Diklat & Kompetensi, Tata Kelola & Regulasi, Direksi & Dewas,
//! and 3-Zone System Settings Workspaces.
use crate::connected_api::{api_get, api_post, num_field, parse_year_num, str_field, str_raw};
use crate::shell::controls::ToggleSwitch;
use crate::split_pane_ui::{KpiItem, KpiStrip};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};

#[component]
pub fn DiklatLiveWorkspace(
    mode: String,
    api_origin: String,
    auth_token: String,
    selected_year: ReadSignal<String>,
    refresh_tick: ReadSignal<u64>,
) -> impl IntoView {
    let (payload, set_payload) = signal(Value::Null);
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (search, set_search) = signal(String::new());
    let (local_tick, set_local_tick) = signal(0u64);

    let mode_sv = StoredValue::new(mode.clone());
    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let yr = parse_year_num(&selected_year.get());
        let _r1 = refresh_tick.get();
        let _r2 = local_tick.get();
        let m = mode_sv.get_value();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let (ep, body) = match m.as_str() {
            "students" => (
                "/api/v1/diklat/students/list",
                json!({ "profile_year": yr }),
            ),
            "certificates" => ("/api/v1/diklat/certificates/list", json!({})),
            "other-training" => (
                "/api/v1/diklat/events/list",
                json!({ "type": "external", "profile_year": yr }),
            ),
            "orientation" => (
                "/api/v1/diklat/events/list",
                json!({ "type": "orientation", "profile_year": yr }),
            ),
            "research" => (
                "/api/v1/diklat/events/list",
                json!({ "type": "research", "profile_year": yr }),
            ),
            _ => (
                "/api/v1/diklat/events/list",
                json!({ "type": "iht", "profile_year": yr }),
            ),
        };
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(&origin, &token, ep, body).await {
                Ok(val) => {
                    set_payload.set(val);
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    let heading = match mode.as_str() {
        "other-training" => "Pengembangan Profesi · Pelatihan Eksternal",
        "students" => "Peserta Didik · Direktori Mahasiswa (+ Auto-pull R30 Timkordik)",
        "orientation" => "Peserta Didik · Orientasi & Praktikum (+ Indikator R30)",
        "research" => "Peserta Didik · Pendidikan & Penelitian",
        "certificates" => "Register Sertifikat Otomatis (Read-Only)",
        _ => "Pengembangan Profesi · In-House Training (+ Sinyal R15 Komite Medik)",
    };

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">{heading}</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("Data Aktif · Tahun {}", selected_year.get())}</span>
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
                    <input type="search" class="qlw-search-input" placeholder="Cari judul, nama peserta, kampus, atau nomor sertifikat..." prop:value=move || search.get() on:input=move |ev| set_search.set(event_target_value(&ev)) />
                </div>
            </div>

            {move || {
                if loading.get() {
                    return view! { <div class="empty-state"><p>"Memuat data Diklat & Kompetensi dari server…"</p></div> }.into_any();
                }
                let val = payload.get();
                let q = search.get().trim().to_lowercase();
                match mode_sv.get_value().as_str() {
                    "students" => {
                        let reg = val["registered"].as_array().cloned().unwrap_or_default();
                        let r30: Vec<Value> = val["r30_students"].as_array().cloned().unwrap_or_default().into_iter().filter(|r| q.is_empty() || str_field(r, "full_name").to_lowercase().contains(&q) || str_field(r, "institution").to_lowercase().contains(&q)).collect();
                        view! {
                            <section class="qlw-kpi-strip">
                                <article class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Mahasiswa dari Logbook R30 Timkordik"</span>
                                    <strong class="qlw-kpi-value is-ok">{r30.len()}</strong>
                                    <span class="qlw-kpi-sub">"Ditarik otomatis dari kualitas R30"</span>
                                </article>
                                <article class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">"Peserta Terdaftar Manual"</span>
                                    <strong class="qlw-kpi-value">{reg.len()}</strong>
                                    <span class="qlw-kpi-sub">"education_participants"</span>
                                </article>
                            </section>
                            <div class="qlw-table-wrap">
                                <table class="qlw-table">
                                    <thead><tr><th>"Sumber"</th><th>"Nama Mahasiswa"</th><th>"Profesi / Prodi"</th><th>"Kampus / Institusi"</th><th>"Stase / CI"</th><th>"Tanggal"</th></tr></thead>
                                    <tbody>
                                        {reg.into_iter().map(|r| view! {
                                            <tr>
                                                <td><span class="chip info">"Register"</span></td>
                                                <td><strong>{str_field(&r, "full_name")}</strong></td>
                                                <td>{str_field(&r, "profession_or_program")}</td>
                                                <td>{str_field(&r, "institution")}</td>
                                                <td>{str_field(&r, "period_label")}</td>
                                                <td class="qlw-num">{str_field(&r, "status")}</td>
                                            </tr>
                                        }).collect_view()}
                                        {r30.into_iter().map(|r| view! {
                                            <tr>
                                                <td><span class="qlw-badge is-ok">"Logbook R30"</span></td>
                                                <td><strong>{str_field(&r, "full_name")}</strong></td>
                                                <td>{str_field(&r, "profession_or_program")}</td>
                                                <td>{str_field(&r, "institution")}</td>
                                                <td>{format!("{} · CI: {}", str_field(&r, "stase"), str_field(&r, "ci_name"))}</td>
                                                <td class="qlw-num">{str_field(&r, "record_date")}</td>
                                            </tr>
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }
                    "certificates" => {
                        let list: Vec<Value> = val["rows"].as_array().cloned().unwrap_or_default().into_iter().filter(|r| q.is_empty() || str_field(r, "recipient_name").to_lowercase().contains(&q) || str_field(r, "certificate_number").to_lowercase().contains(&q)).collect();
                        let origin_c = origin_sv.get_value();
                        let token_c = token_sv.get_value();
                        view! {
                            <crate::platform_engines_ui::CertificateIssuerPanel
                                api_origin=origin_c
                                auth_token=token_c
                                on_issued=Callback::new(move |_| set_local_tick.update(|t| *t += 1))
                            />
                            <section class="card" style="padding:16px">
                                <p class="hint" style="margin:0 0 10px">"Register sertifikat diterbitkan otomatis oleh sistem AUREKA dengan penomoran atomik RSUD SSMA dan tautan verifikasi QR publik."</p>
                                {if list.is_empty() {
                                    view! { <div class="empty-state"><p>"Belum ada sertifikat yang diterbitkan otomatis pada periode ini."</p></div> }.into_any()
                                } else {
                                    view! {
                                        <div class="qlw-table-wrap">
                                            <table class="qlw-table">
                                                <thead><tr><th>"Nomor Sertifikat"</th><th>"Penerima"</th><th>"Kegiatan"</th><th>"Tanggal Terbit"</th><th>"Verifikasi QR"</th><th>"Status"</th></tr></thead>
                                                <tbody>
                                                    {list.into_iter().map(|r| {
                                                        let vcode = str_raw(&r, "verification_code");
                                                        let vhref = format!("#/verify/{vcode}");
                                                        view! {
                                                            <tr>
                                                                <td class="qlw-num">{str_field(&r, "certificate_number")}</td>
                                                                <td><strong>{str_field(&r, "recipient_name")}</strong></td>
                                                                <td>{str_field(&r, "event_title")}</td>
                                                                <td class="qlw-num">{str_field(&r, "issue_date")}</td>
                                                                <td class="mono"><a href=vhref target="_blank" rel="noopener">{vcode}</a></td>
                                                                <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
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
                    _ => {
                        let events: Vec<Value> = val["rows"].as_array().cloned().unwrap_or_default().into_iter().filter(|r| q.is_empty() || str_field(r, "title").to_lowercase().contains(&q) || str_field(r, "topic").to_lowercase().contains(&q)).collect();
                        let signals = val["signals"].as_array().cloned().unwrap_or_default();
                        view! {
                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 10px;font-size:15px">"Daftar Kegiatan Tersimpan "</h3>
                                {if events.is_empty() {
                                    view! { <div class="empty-state"><p>"Belum ada kegiatan tercatat . Gunakan tombol '+ Tambah ...' di kanan atas untuk membuat kegiatan baru."</p></div> }.into_any()
                                } else {
                                    view! {
                                        <div class="qlw-table-wrap">
                                            <table class="qlw-table">
                                                <thead><tr><th>"Kode"</th><th>"Judul Kegiatan"</th><th>"Topik"</th><th>"Penyelenggara"</th><th>"Peserta / Lulus"</th><th>"Status"</th></tr></thead>
                                                <tbody>
                                                    {events.into_iter().map(|r| view! {
                                                        <tr>
                                                            <td class="qlw-num">{str_field(&r, "event_code")}</td>
                                                            <td><strong>{str_field(&r, "title")}</strong></td>
                                                            <td>{str_field(&r, "topic")}</td>
                                                            <td>{str_field(&r, "organizer")}</td>
                                                            <td class="qlw-num">{format!("{} / {}", num_field(&r, "participants"), num_field(&r, "passed"))}</td>
                                                            <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
                                                        </tr>
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        </div>
                                    }.into_any()
                                }}
                            </section>
                            {(!signals.is_empty()).then(|| view! {
                                <section class="card" style="padding:16px">
                                    <h3 style="margin:0 0 10px;font-size:15px">"Sinyal Otomatis dari Logbook Mutu (R15 Komite Medik / R30 Timkordik)"</h3>
                                    <div class="qlw-table-wrap">
                                        <table class="qlw-table">
                                            <thead><tr><th>"Kode / Tanggal"</th><th>"Uraian / Indikator"</th><th>"Kepatuhan / Unit"</th></tr></thead>
                                            <tbody>
                                                {signals.into_iter().map(|s| {
                                                    let col1 = if !str_raw(&s, "code").is_empty() { str_field(&s, "code") } else { str_field(&s, "record_date") };
                                                    let col3 = if !str_raw(&s, "unit").is_empty() { str_field(&s, "unit") } else { format!("{} / {} patuh", num_field(&s, "compliant"), num_field(&s, "total")) };
                                                    view! {
                                                        <tr>
                                                            <td class="qlw-num">{col1}</td>
                                                            <td>{str_field(&s, "title")}</td>
                                                            <td><span class="chip info">{col3}</span></td>
                                                        </tr>
                                                    }
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                </section>
                            })}
                        }.into_any()
                    }
                }
            }}
        </div>
    }
}

#[component]
pub fn GovernanceLiveWorkspace(
    slug: String,
    tab: String,
    api_origin: String,
    auth_token: String,
    selected_year: ReadSignal<String>,
    refresh_tick: ReadSignal<u64>,
    on_navigate: Callback<(String, Option<String>)>,
    on_select_unit: Callback<String>,
    on_reload_catalog: Callback<()>,
) -> impl IntoView {
    let (payload, set_payload) = signal(Value::Null);
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (search, set_search) = signal(String::new());
    let (unit_filter, set_unit_filter) = signal(String::new());
    let (pic_filter, set_pic_filter) = signal("all".to_string());
    let (selected_do, set_selected_do) = signal(Option::<Value>::None);
    let (form_open, set_form_open) = signal(false);
    let (editing_profile, set_editing_profile) = signal(Option::<Value>::None);
    let (local_tick, set_local_tick) = signal(0u64);

    let slug_sv = StoredValue::new(slug.clone());
    let tab_sv = StoredValue::new(tab.clone());
    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let yr = parse_year_num(&selected_year.get());
        let _r1 = refresh_tick.get();
        let _r2 = local_tick.get();
        let sl = slug_sv.get_value();
        let tb = tab_sv.get_value();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let (ep, body) = match sl.as_str() {
            "regulasi-sk" => ("/api/v1/gov/documents/list", json!({ "type": "SK" })),
            "regulasi-spo" => ("/api/v1/gov/spo/list", json!({})),
            _ => {
                let ptab = match tb.as_str() {
                    "profil-mutu" => "mutu",
                    "profil-risiko" => "risiko",
                    _ => "rs",
                };
                (
                    "/api/v1/gov/profiles",
                    json!({ "tab": ptab, "profile_year": yr }),
                )
            }
        };
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(&origin, &token, ep, body).await {
                Ok(val) => {
                    set_payload.set(val);
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    let heading = match (slug.as_str(), tab.as_str()) {
        ("regulasi-sk", _) => "Tata Kelola · Direktori Surat Keputusan (SK) Direktur",
        ("regulasi-spo", _) => "Tata Kelola · Direktori Dokumen SPO Terkendali",
        (_, "profil-mutu") => "Profil · Katalog Definisi Operasional Indikator Mutu",
        (_, "profil-risiko") => "Profil · Profil Risiko Rumah Sakit",
        _ => "Profil · Profil RSUD Sultan Syarif Mohamad Alkadrie",
    };

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">{heading}</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("Data Aktif · Tahun {}", selected_year.get())}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    {(tab == "profil-mutu").then(|| view! {
                        <button
                            type="button"
                            class="qlw-btn qlw-btn-primary"
                            on:click=move |_| {
                                set_editing_profile.set(None);
                                set_form_open.set(true);
                            }
                        >"+ Profil Indikator Mutu"</button>
                    })}
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_local_tick.update(|t| *t += 1)>"Muat Ulang"</button>
                </div>
            </header>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}

            {move || {
                if loading.get() {
                    return view! { <div class="empty-state"><p>"Memuat data tata kelola & regulasi dari server…"</p></div> }.into_any();
                }
                let val = payload.get();
                let q = search.get().trim().to_lowercase();
                match (slug_sv.get_value().as_str(), tab_sv.get_value().as_str()) {
                    ("regulasi-sk", _) => {
                        let list = val["rows"].as_array().cloned().unwrap_or_default();
                        let (rag_msg, set_rag_msg) = signal(Option::<String>::None);
                        view! {
                            {move || rag_msg.get().map(|m| view! { <div class="chip success">{m}</div> })}
                            <div class="qlw-table-wrap">
                                {if list.is_empty() {
                                    view! { <div class="empty-state"><p>"Belum ada SK Direktur tersimpan . Klik '+ Tambah SK' di kanan atas."</p></div> }.into_any()
                                } else {
                                    view! {
                                        <table class="qlw-table">
                                            <thead><tr><th>"Nomor SK"</th><th>"Judul SK"</th><th>"Unit Pemilik"</th><th>"Berlaku"</th><th>"Jatuh Tempo Tinjau"</th><th>"Status"</th><th>"NARA RAG"</th></tr></thead>
                                            <tbody>
                                                {list.into_iter().map(|r| {
                                                    let doc_id = str_raw(&r, "id");
                                                    let title_s = str_raw(&r, "title");
                                                    let orig = origin_sv.get_value();
                                                    let tok = token_sv.get_value();
                                                    view! {
                                                        <tr>
                                                            <td class="qlw-num">{str_field(&r, "document_code")}</td>
                                                            <td><strong>{str_field(&r, "title")}</strong></td>
                                                            <td>{str_field(&r, "unit_name")}</td>
                                                            <td class="qlw-num">{str_field(&r, "effective_date")}</td>
                                                            <td class="qlw-num">{str_field(&r, "review_due_date")}</td>
                                                            <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
                                                            <td>
                                                                <button type="button" class="btn" on:click=move |_| {
                                                                    let d_id = doc_id.clone();
                                                                    let ttl = title_s.clone();
                                                                    let o = orig.clone();
                                                                    let t = tok.clone();
                                                                    spawn_local(async move {
                                                                        match api_post(&o, &t, "/api/v1/nara/rag/index", json!({ "document_id": d_id, "content": ttl })).await {
                                                                            Ok(v) => set_rag_msg.set(Some(str_field(&v, "message"))),
                                                                            Err(e) => set_rag_msg.set(Some(e)),
                                                                        }
                                                                    });
                                                                }>"Indeks ke NARA RAG"</button>
                                                            </td>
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
                    ("regulasi-spo", _) => {
                        let list = val["rows"].as_array().cloned().unwrap_or_default();
                        view! {
                            <div class="qlw-table-wrap">
                                {if list.is_empty() {
                                    view! { <div class="empty-state"><p>"Belum ada dokumen SPO tersimpan . Klik '+ Tambah SPO' di kanan atas."</p></div> }.into_any()
                                } else {
                                    view! {
                                        <table class="qlw-table">
                                            <thead><tr><th>"Nomor SPO"</th><th>"Revisi"</th><th>"Judul SPO"</th><th>"Unit Terkait"</th><th>"Referensi"</th><th>"Status"</th></tr></thead>
                                            <tbody>
                                                {list.into_iter().map(|r| {
                                                    let units = r["related_units"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_else(|| "—".to_string());
                                                    view! {
                                                        <tr>
                                                            <td class="qlw-num">{str_field(&r, "document_number")}</td>
                                                            <td class="qlw-num">{str_field(&r, "revision_number")}</td>
                                                            <td><strong>{str_field(&r, "title")}</strong></td>
                                                            <td>{units}</td>
                                                            <td class="qlw-num">{num_field(&r, "reference_count")}</td>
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
                    (_, "profil-mutu") => {
                        let d = &val["data"];
                        let all_rows = d["rows"].as_array().cloned().unwrap_or_default();
                        let units_list: Vec<(i64, String)> = d["units"]
                            .as_array()
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|u| {
                                        let id = u.get("id").and_then(Value::as_i64)?;
                                        let name = str_raw(u, "name");
                                        if name.is_empty() { None } else { Some((id, name)) }
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        let uf = unit_filter.get();
                        let pf = pic_filter.get();
                        let list: Vec<Value> = all_rows
                            .iter()
                            .filter(|r| {
                                let matches_q = q.is_empty()
                                    || str_field(r, "code").to_lowercase().contains(&q)
                                    || str_field(r, "title").to_lowercase().contains(&q)
                                    || str_field(r, "room_name").to_lowercase().contains(&q)
                                    || str_field(r, "unit_name").to_lowercase().contains(&q)
                                    || str_field(r, "indicator_type").to_lowercase().contains(&q);
                                let matches_u = uf.is_empty() || str_raw(r, "room_name") == uf;
                                let pic_rec = r
                                    .get("pic_total_records")
                                    .and_then(Value::as_i64)
                                    .unwrap_or(0);
                                let matches_p = match pf.as_str() {
                                    "linked" => pic_rec > 0,
                                    "empty" => pic_rec == 0,
                                    _ => true,
                                };
                                matches_q && matches_u && matches_p
                            })
                            .cloned()
                            .collect();
                        let total_profiles = d.get("total_profiles").and_then(Value::as_i64).unwrap_or(all_rows.len() as i64);
                        let linked_pic = d.get("linked_with_pic_count").and_then(Value::as_i64).unwrap_or(0);
                        let total_obs = d.get("total_pic_observations").and_then(Value::as_i64).unwrap_or(0);
                        let total_units = d.get("total_units").and_then(Value::as_i64).unwrap_or(0);
                        let yr_now = parse_year_num(&selected_year.get());
                        let units_for_form = units_list.clone();

                        view! {
                            <KpiStrip items=Signal::derive(move || vec![
                                KpiItem {
                                    label: "Total Profil Indikator".to_string(),
                                    value: total_profiles.to_string(),
                                    sub: format!("Tahun {}", selected_year.get()),
                                    tone: "ok",
                                },
                                KpiItem {
                                    label: "Terhubung Laporan PIC".to_string(),
                                    value: format!("{linked_pic} / {total_profiles}"),
                                    sub: "Memiliki data Logbook PIC".to_string(),
                                    tone: "ok",
                                },
                                KpiItem {
                                    label: "Total Observasi PIC".to_string(),
                                    value: total_obs.to_string(),
                                    sub: "Rekaman tervalidasi/ready".to_string(),
                                    tone: "info",
                                },
                                KpiItem {
                                    label: "Unit Kerja Tercakup".to_string(),
                                    value: total_units.to_string(),
                                    sub: "Master Unit RSUD SSMA".to_string(),
                                    tone: "info",
                                },
                            ]) />

                            {move || selected_do.get().map(|d_row| {
                                view! {
                                    <crate::indicator_profile_modal::IndicatorProfileDetailModal
                                        profile=d_row
                                        on_close=Callback::new(move |_| set_selected_do.set(None))
                                        on_edit=Callback::new(move |row_val| {
                                            set_editing_profile.set(Some(row_val));
                                            set_form_open.set(true);
                                        })
                                        on_open_pic_report=Callback::new(move |rname: String| {
                                            on_select_unit.run(rname);
                                            on_navigate.run(("quality".to_string(), None));
                                        })
                                    />
                                }
                            })}

                            {move || {
                                let u_form = units_for_form.clone();
                                form_open.get().then(move || view! {
                                    <crate::indicator_profile_modal::IndicatorProfileFormModal
                                        api_origin=origin_sv.get_value()
                                        auth_token=token_sv.get_value()
                                        profile_year=yr_now
                                        units=u_form.clone()
                                        initial=editing_profile.get()
                                        on_close=Callback::new(move |_| {
                                            set_form_open.set(false);
                                            set_editing_profile.set(None);
                                        })
                                        on_saved=Callback::new(move |_| {
                                            set_form_open.set(false);
                                            set_editing_profile.set(None);
                                            set_local_tick.update(|t| *t += 1);
                                            on_reload_catalog.run(());
                                        })
                                    />
                                })
                            }}

                            <div class="qlw-toolbar" style="flex-wrap:wrap;gap:8px">
                                <div class="qlw-search-wrap">
                                    <input
                                        type="search"
                                        class="qlw-search-input"
                                        placeholder="Cari kode, judul indikator, jenis, atau unit..."
                                        prop:value=move || search.get()
                                        on:input=move |ev| set_search.set(event_target_value(&ev))
                                    />
                                </div>
                                <select
                                    class="qlw-input"
                                    style="max-width:260px"
                                    prop:value=move || unit_filter.get()
                                    on:change=move |ev| set_unit_filter.set(event_target_value(&ev))
                                >
                                    <option value="">"Semua Unit Kerja"</option>
                                    {units_list.into_iter().map(|(_, uname)| {
                                        let uval = uname.clone();
                                        view! { <option value=uval>{uname}</option> }
                                    }).collect_view()}
                                </select>
                                <select
                                    class="qlw-input"
                                    style="max-width:200px"
                                    prop:value=move || pic_filter.get()
                                    on:change=move |ev| set_pic_filter.set(event_target_value(&ev))
                                >
                                    <option value="all">"Semua Status PIC"</option>
                                    <option value="linked">"Sudah Dilapor PIC"</option>
                                    <option value="empty">"Belum Ada Laporan PIC"</option>
                                </select>
                                <span class="qlw-row-counter">{format!("{} profil", list.len())}</span>
                            </div>

                            <div class="qlw-table-wrap">
                                <table class="qlw-table">
                                    <thead>
                                        <tr>
                                            <th>"Kode"</th>
                                            <th>"Unit Kerja"</th>
                                            <th>"Jenis"</th>
                                            <th>"Judul Indikator"</th>
                                            <th>"Target"</th>
                                            <th>"Laporan PIC (Live)"</th>
                                            <th>"Aksi"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {list.into_iter().map(|r| {
                                            let r_view = r.clone();
                                            let r_edit = r.clone();
                                            let rname_jump = str_raw(&r, "room_name");
                                            let pic_rec = r.get("pic_total_records").and_then(Value::as_i64).unwrap_or(0);
                                            let pic_num = num_field(&r, "pic_numerator");
                                            let pic_den = num_field(&r, "pic_denominator");
                                            let pic_rate = r.get("pic_rate").and_then(Value::as_f64);
                                            let pic_st = str_raw(&r, "pic_status");
                                            let badge_cls = match pic_st.as_str() {
                                                "tercapai" => "qlw-badge is-ok",
                                                "perhatian" => "qlw-badge is-warn",
                                                "terlapor" => "qlw-badge is-ok",
                                                _ => "qlw-badge is-neutral",
                                            };
                                            let pic_text = if pic_rec > 0 {
                                                match pic_rate {
                                                    Some(rt) => format!("{rt:.1}% ({pic_num}/{pic_den})"),
                                                    None => format!("{pic_rec} entri"),
                                                }
                                            } else {
                                                "Belum Lapor".to_string()
                                            };
                                            view! {
                                                <tr>
                                                    <td class="qlw-num">{str_field(&r, "code")}</td>
                                                    <td>{str_field(&r, "room_name")}</td>
                                                    <td><span class="chip info">{str_field(&r, "bucket")}</span></td>
                                                    <td><strong>{str_field(&r, "title")}</strong></td>
                                                    <td class="qlw-num">{str_field(&r, "target_text")}</td>
                                                    <td>
                                                        <span class=badge_cls>{pic_text}</span>
                                                    </td>
                                                    <td style="white-space:nowrap">
                                                        <button
                                                            type="button"
                                                            class="aureka-link-btn"
                                                            style="margin-right:8px"
                                                            on:click=move |_| set_selected_do.set(Some(r_view.clone()))
                                                        >"Profil (25)"</button>
                                                        <button
                                                            type="button"
                                                            class="aureka-link-btn"
                                                            style="margin-right:8px"
                                                            on:click=move |_| {
                                                                set_editing_profile.set(Some(r_edit.clone()));
                                                                set_form_open.set(true);
                                                            }
                                                        >"Edit"</button>
                                                        <button
                                                            type="button"
                                                            class="aureka-link-btn"
                                                            on:click=move |_| {
                                                                on_select_unit.run(rname_jump.clone());
                                                                on_navigate.run(("quality".to_string(), None));
                                                            }
                                                        >"Logbook PIC →"</button>
                                                    </td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }
                    (_, "profil-risiko") => {
                        let d = &val["data"];
                        let pri = d["priority_risks"].as_array().cloned().unwrap_or_default();
                        let by_lvl = d["by_level"].as_array().cloned().unwrap_or_default();
                        view! {
                            <section class="qlw-kpi-strip">
                                {by_lvl.into_iter().map(|b| view! {
                                    <article class="qlw-kpi-card">
                                        <span class="qlw-kpi-label">{str_field(&b, "level")}</span>
                                        <strong class="qlw-kpi-value">{num_field(&b, "count")}</strong>
                                        <span class="qlw-kpi-sub">"Distribusi Risk Register"</span>
                                    </article>
                                }).collect_view()}
                            </section>
                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 10px;font-size:15px">"Top Risiko Prioritas RSUD SSMA"</h3>
                                {if pri.is_empty() {
                                    view! { <div class="empty-state"><p>"Belum ada profil risiko tercatat di Risk Register Neon."</p></div> }.into_any()
                                } else {
                                    view! {
                                        <div class="qlw-table-wrap">
                                            <table class="qlw-table">
                                                <thead><tr><th>"Kode"</th><th>"Unit"</th><th>"Kategori"</th><th>"Risiko"</th><th>"Skor"</th><th>"Level"</th></tr></thead>
                                                <tbody>
                                                    {pri.into_iter().map(|r| view! {
                                                        <tr>
                                                            <td class="qlw-num">{str_field(&r, "risk_code")}</td>
                                                            <td>{str_field(&r, "unit_name")}</td>
                                                            <td>{str_field(&r, "category")}</td>
                                                            <td><strong>{str_field(&r, "risk_event")}</strong></td>
                                                            <td class="qlw-num">{num_field(&r, "risk_score")}</td>
                                                            <td><span class="qlw-badge is-warn">{str_field(&r, "risk_level")}</span></td>
                                                        </tr>
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        </div>
                                    }.into_any()
                                }}
                            </section>
                        }.into_any()
                    }
                    _ => {
                        // profil-rs
                        let d = &val["data"];
                        let units = d["units"].as_array().cloned().unwrap_or_default();
                        view! {
                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 6px;font-size:16px">{str_field(d, "hospital_name")}</h3>
                                <p class="hint" style="margin:0 0 12px">{str_field(d, "hospital_class")}</p>
                                <section class="qlw-kpi-strip">
                                    <article class="qlw-kpi-card"><span class="qlw-kpi-label">"Total Unit Aktif"</span><strong class="qlw-kpi-value is-ok">{num_field(d, "total_units")}</strong><span class="qlw-kpi-sub">"Pelayanan & penunjang"</span></article>
                                    <article class="qlw-kpi-card"><span class="qlw-kpi-label">"Profil Indikator Aktif"</span><strong class="qlw-kpi-value">{num_field(d, "total_indicators")}</strong><span class="qlw-kpi-sub">{format!("Tahun {}", selected_year.get())}</span></article>
                                    <article class="qlw-kpi-card"><span class="qlw-kpi-label">"SDM Terdaftar"</span><strong class="qlw-kpi-value">{num_field(d, "total_staff")}</strong><span class="qlw-kpi-sub">"Direktori SDM aktif"</span></article>
                                </section>
                            </section>
                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 10px;font-size:15px">"Daftar 38 Unit Kerja Aktif RSUD SSMA"</h3>
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead><tr><th>"ID"</th><th>"Kode"</th><th>"Nama Unit Kerja"</th></tr></thead>
                                        <tbody>
                                            {units.into_iter().map(|u| view! {
                                                <tr>
                                                    <td class="qlw-num">{num_field(&u, "id")}</td>
                                                    <td class="mono">{str_field(&u, "code")}</td>
                                                    <td><strong>{str_field(&u, "name")}</strong></td>
                                                </tr>
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            </section>
                        }.into_any()
                    }
                }
            }}
        </div>
    }
}

#[component]
pub fn ExecutiveLiveWorkspace(
    slug: String,
    api_origin: String,
    auth_token: String,
    refresh_tick: ReadSignal<u64>,
) -> impl IntoView {
    let (payload, set_payload) = signal(Value::Null);
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (local_tick, set_local_tick) = signal(0u64);

    let slug_sv = StoredValue::new(slug.clone());
    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let _r1 = refresh_tick.get();
        let _r2 = local_tick.get();
        let sl = slug_sv.get_value();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let ep = match sl.as_str() {
            "executive-disposisi" => "/api/v1/exec/recommendations/list",
            "executive-rtl" => "/api/v1/exec/evaluations/list",
            _ => "/api/v1/exec/actions/list",
        };
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(&origin, &token, ep, json!({})).await {
                Ok(val) => {
                    set_payload.set(val);
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    let heading = match slug.as_str() {
        "executive-disposisi" => "Direksi & Dewas · Register Disposisi & Rekomendasi",
        "executive-rtl" => "Direksi & Dewas · Evaluasi Tindak Lanjut (RTL)",
        _ => "Direksi & Dewas · Tindak Lanjut Terpadu (PDSA / PDCA)",
    };

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">{heading}</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("Data Aktif · {} baris", payload.get()["rows"].as_array().map(|a| a.len()).unwrap_or(0))}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_local_tick.update(|t| *t += 1)>"Muat Ulang"</button>
                </div>
            </header>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}

            <div class="qlw-table-wrap">
                {move || {
                    if loading.get() {
                        return view! { <div class="empty-state"><p>"Memuat data Direksi & Dewas dari server…"</p></div> }.into_any();
                    }
                    let list = payload.get()["rows"].as_array().cloned().unwrap_or_default();
                    if list.is_empty() {
                        return view! { <div class="empty-state"><p>"Belum ada catatan . Gunakan tombol aksi utama di kanan atas untuk menambahkan."</p></div> }.into_any();
                    }
                    match slug_sv.get_value().as_str() {
                        "executive-disposisi" => view! {
                            <table class="qlw-table">
                                <thead><tr><th>"Kode"</th><th>"Pemberi"</th><th>"Sumber"</th><th>"Disposisi / Rekomendasi"</th><th>"Prioritas"</th><th>"RTL Tertaut"</th><th>"Status"</th></tr></thead>
                                <tbody>
                                    {list.into_iter().map(|r| view! {
                                        <tr>
                                            <td class="qlw-num">{str_field(&r, "code")}</td>
                                            <td>{format!("{} ({})", str_field(&r, "given_by_name"), str_field(&r, "issued_by_level"))}</td>
                                            <td><span class="chip info">{str_field(&r, "source")}</span></td>
                                            <td><strong>{str_field(&r, "title")}</strong></td>
                                            <td><span class="qlw-badge is-warn">{str_field(&r, "priority")}</span></td>
                                            <td class="qlw-num">{num_field(&r, "rtl_count")}</td>
                                            <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
                                        </tr>
                                    }).collect_view()}
                                </tbody>
                            </table>
                        }.into_any(),
                        "executive-rtl" => view! {
                            <table class="qlw-table">
                                <thead><tr><th>"Tindak Lanjut (RTL)"</th><th>"Hasil"</th><th>"Keputusan"</th><th>"Catatan Evaluasi"</th><th>"Evaluator"</th></tr></thead>
                                <tbody>
                                    {list.into_iter().map(|r| view! {
                                        <tr>
                                            <td><strong>{str_field(&r, "action_title")}</strong></td>
                                            <td><span class="qlw-badge is-ok">{str_field(&r, "result")}</span></td>
                                            <td><span class="chip info">{str_field(&r, "decision")}</span></td>
                                            <td>{str_field(&r, "note")}</td>
                                            <td>{str_field(&r, "evaluator_name")}</td>
                                        </tr>
                                    }).collect_view()}
                                </tbody>
                            </table>
                        }.into_any(),
                        _ => view! {
                            <table class="qlw-table">
                                <thead><tr><th>"Tindak Lanjut (RTL)"</th><th>"Metode"</th><th>"Unit / PJ"</th><th>"Tenggat"</th><th>"Plan (PDSA)"</th><th>"Status"</th></tr></thead>
                                <tbody>
                                    {list.into_iter().map(|r| view! {
                                        <tr>
                                            <td><strong>{str_field(&r, "title")}</strong></td>
                                            <td><span class="chip info">{str_field(&r, "improvement_method")}</span></td>
                                            <td>{format!("{} · {}", str_field(&r, "unit_name"), str_field(&r, "assigned_to_name"))}</td>
                                            <td class="qlw-num">{str_field(&r, "due_date")}</td>
                                            <td>{str_field(&r, "cycle_plan")}</td>
                                            <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
                                        </tr>
                                    }).collect_view()}
                                </tbody>
                            </table>
                        }.into_any(),
                    }
                }}
            </div>
        </div>
    }
}

#[component]
fn UserRoleRowEditor(
    user: Value,
    roles: Vec<Value>,
    rooms: Vec<Value>,
    origin: String,
    token: String,
    on_saved: Callback<String>,
    on_error: Callback<String>,
) -> impl IntoView {
    let uid = str_raw(&user, "user_id");
    let full_name = str_field(&user, "full_name");
    let email = str_field(&user, "email");
    let initial_role = str_raw(&user, "role_code");
    let initial_room = user["primary_room_id"]
        .as_i64()
        .map(|id| id.to_string())
        .unwrap_or_default();
    let initial_active = user["is_active"].as_bool().unwrap_or(true);

    let (role_val, set_role_val) = signal(initial_role);
    let (room_val, set_room_val) = signal(initial_room);
    let (active_val, set_active_val) = signal(if initial_active {
        "true".to_string()
    } else {
        "false".to_string()
    });
    let (saving, set_saving) = signal(false);

    let on_save = move |_| {
        let uid_c = uid.clone();
        let origin_c = origin.clone();
        let token_c = token.clone();
        let r_code = role_val.get_untracked();
        let rm_txt = room_val.get_untracked();
        let act = active_val.get_untracked() == "true";
        let room_json = if rm_txt.is_empty() {
            Value::Null
        } else {
            json!(rm_txt)
        };
        set_saving.set(true);
        spawn_local(async move {
            match api_post(
                &origin_c,
                &token_c,
                "/api/v1/settings/users",
                json!({
                    "user_id": uid_c,
                    "role_code": r_code,
                    "primary_room_id": room_json,
                    "is_active": act
                }),
            )
            .await
            {
                Ok(resp) => {
                    set_saving.set(false);
                    on_saved.run(
                        resp["message"]
                            .as_str()
                            .unwrap_or("Role pengguna berhasil diperbarui.")
                            .to_string(),
                    );
                }
                Err(e) => {
                    set_saving.set(false);
                    on_error.run(e);
                }
            }
        });
    };

    view! {
        <tr>
            <td>
                <strong>{full_name}</strong>
                <br/>
                <small class="mono">{email}</small>
            </td>
            <td>
                <select
                    class="qlw-input"
                    aria-label="Pilih role pengguna"
                    prop:value=move || role_val.get()
                    on:change=move |ev| set_role_val.set(event_target_value(&ev))
                >
                    {roles.into_iter().map(|r| {
                        let code = str_raw(&r, "code");
                        let label = format!("{} — {}", code, str_field(&r, "name"));
                        view! { <option value=code>{label}</option> }
                    }).collect_view()}
                </select>
            </td>
            <td>
                <select
                    class="qlw-input"
                    aria-label="Pilih unit utama pengguna"
                    prop:value=move || room_val.get()
                    on:change=move |ev| set_room_val.set(event_target_value(&ev))
                >
                    <option value="">"Semua Unit (RS / PMKP)"</option>
                    {rooms.into_iter().map(|rm| {
                        let id_s = num_field(&rm, "id").to_string();
                        let nm = str_field(&rm, "name");
                        view! { <option value=id_s>{nm}</option> }
                    }).collect_view()}
                </select>
            </td>
            <td>
                <select
                    class="qlw-input"
                    aria-label="Status aktif pengguna"
                    prop:value=move || active_val.get()
                    on:change=move |ev| set_active_val.set(event_target_value(&ev))
                >
                    <option value="true">"Aktif"</option>
                    <option value="false">"Nonaktif"</option>
                </select>
            </td>
            <td>
                <button
                    type="button"
                    class="qlw-btn qlw-btn-primary"
                    disabled=move || saving.get()
                    on:click=on_save
                >
                    {move || if saving.get() { "Menyimpan..." } else { "Simpan Role" }}
                </button>
            </td>
        </tr>
    }
}

#[component]
pub fn SystemSettingsLiveWorkspace(
    api_origin: String,
    auth_token: String,
    user_role_label: String,
    #[prop(default = false)] is_superadmin: bool,
    neon_status: ReadSignal<String>,
    compact_density: ReadSignal<bool>,
    set_compact_density: WriteSignal<bool>,
) -> impl IntoView {
    let initial_tab = if is_superadmin {
        "users".to_string()
    } else {
        "prefs".to_string()
    };
    let (zone_tab, set_zone_tab) = signal(initial_tab);
    let (data, set_data) = signal(Value::Null);
    let (users_data, set_users_data) = signal(Value::Null);
    let (user_search, set_user_search) = signal(String::new());
    let (loading, set_loading) = signal(true);
    let (users_loading, set_users_loading) = signal(false);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (save_notice, set_save_notice) = signal(Option::<String>::None);
    let (setting_key, set_setting_key) = signal("active_program_year".to_string());
    let (setting_val, set_setting_val) = signal("2026".to_string());
    let (saving, set_saving) = signal(false);
    let (local_tick, set_local_tick) = signal(0u64);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let _tick = local_tick.get();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_get(&origin, &token, "/api/v1/settings/system").await {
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

    Effect::new(move |_| {
        let _tick = local_tick.get();
        if !is_superadmin {
            return;
        }
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_users_loading.set(true);
        spawn_local(async move {
            match api_get(&origin, &token, "/api/v1/settings/users").await {
                Ok(val) => {
                    set_users_data.set(val);
                    set_users_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_users_loading.set(false);
                }
            }
        });
    });

    let save_setting = move |_| {
        let k = setting_key.get_untracked().trim().to_string();
        let v = setting_val.get_untracked().trim().to_string();
        if k.is_empty() {
            return;
        }
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_saving.set(true);
        set_err_msg.set(None);
        set_save_notice.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/settings/system",
                json!({ "key": k, "label": k, "value": v }),
            )
            .await
            {
                Ok(resp) => {
                    set_saving.set(false);
                    set_save_notice.set(Some(
                        resp["message"].as_str().unwrap_or("Tersimpan.").to_string(),
                    ));
                    set_local_tick.update(|t| *t += 1);
                }
                Err(e) => {
                    set_saving.set(false);
                    set_err_msg.set(Some(e));
                }
            }
        });
    };

    let toggle_permission = Callback::new(
        move |(role_code, perm_code, next_val): (String, String, bool)| {
            let origin = origin_sv.get_value();
            let token = token_sv.get_value();
            set_err_msg.set(None);
            set_save_notice.set(None);
            spawn_local(async move {
                match api_post(
                    &origin,
                    &token,
                    "/api/v1/settings/role-permissions",
                    json!({
                        "role_code": role_code,
                        "permission": perm_code,
                        "granted": next_val
                    }),
                )
                .await
                {
                    Ok(resp) => {
                        set_save_notice.set(Some(
                            resp["message"]
                                .as_str()
                                .unwrap_or("Hak akses diperbarui.")
                                .to_string(),
                        ));
                        set_local_tick.update(|t| *t += 1);
                    }
                    Err(e) => set_err_msg.set(Some(e)),
                }
            });
        },
    );

    let tab_items: Vec<(&'static str, &'static str)> = if is_superadmin {
        vec![
            ("users", "Pengguna & Role"),
            ("rbac", "Role & Hak Akses"),
            ("security", "Keamanan & 3 Platform"),
            ("prefs", "Preferensi Sistem"),
            ("rooms", "Master 38 Unit"),
            ("audit", "Audit Log"),
            ("legal", "Legal & Aset TTE"),
        ]
    } else {
        vec![
            ("prefs", "Preferensi Sistem"),
            ("security", "Keamanan & 3 Platform"),
            ("rbac", "Role & Hak Akses"),
            ("rooms", "Master 38 Unit"),
            ("audit", "Audit Log"),
            ("legal", "Legal & Aset TTE"),
        ]
    };

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">"Konfigurasi Sistem & Manajemen Role (Superadmin / PMKP)"</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("Peran: {} · {}", user_role_label, neon_status.get())}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_local_tick.update(|t| *t += 1)>"Muat Ulang"</button>
                </div>
            </header>

            <div class="portal-tabs" role="tablist" aria-label="Tab konfigurasi sistem">
                {tab_items.into_iter().map(|(id, lbl)| {
                    let id_a = id.to_string();
                    let id_c = id.to_string();
                    view! {
                        <button
                            type="button"
                            role="tab"
                            aria-pressed=move || (zone_tab.get() == id_a).to_string()
                            on:click=move |_| set_zone_tab.set(id_c.clone())
                        >{lbl}</button>
                    }
                }).collect_view()}
            </div>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || save_notice.get().map(|m| view! { <div class="chip success">{m}</div> })}

            {move || {
                let d = data.get();
                let can_edit = is_superadmin || d["can_edit"].as_bool().unwrap_or(false);
                let sa_server = is_superadmin || d["is_superadmin"].as_bool().unwrap_or(false);
                match zone_tab.get().as_str() {
                    "users" => {
                        let ud = users_data.get();
                        let all_users = ud["users"].as_array().cloned().unwrap_or_default();
                        let roles = ud["roles"].as_array().cloned().unwrap_or_default();
                        let rooms = ud["rooms"].as_array().cloned().unwrap_or_default();
                        let q = user_search.get().to_lowercase();
                        let filtered_users: Vec<Value> = all_users
                            .iter()
                            .filter(|u| {
                                q.is_empty()
                                    || str_raw(u, "full_name").to_lowercase().contains(&q)
                                    || str_raw(u, "email").to_lowercase().contains(&q)
                                    || str_raw(u, "role_code").to_lowercase().contains(&q)
                                    || str_raw(u, "primary_room_name").to_lowercase().contains(&q)
                            })
                            .cloned()
                            .collect();
                        let total_cnt = all_users.len();
                        let active_cnt = all_users
                            .iter()
                            .filter(|u| u["is_active"].as_bool().unwrap_or(false))
                            .count();
                        let admin_pmkp_cnt = all_users
                            .iter()
                            .filter(|u| matches!(u["role_code"].as_str(), Some("ADMIN" | "PMKP" | "SUPERADMIN" | "SUPER_ADMIN")))
                            .count();
                        let roles_cnt = roles.len();
                        let kpis = Signal::derive(move || {
                            vec![
                                KpiItem::new(
                                    "Total Akun Terdaftar",
                                    total_cnt.to_string(),
                                    "Autentikasi Aktif",
                                    "default",
                                ),
                                KpiItem::new(
                                    "Akun Aktif",
                                    active_cnt.to_string(),
                                    "Dapat mengakses sistem",
                                    "ok",
                                ),
                                KpiItem::new(
                                    "Superadmin & PMKP",
                                    admin_pmkp_cnt.to_string(),
                                    "Akses penuh lintas 38 unit",
                                    "ok",
                                ),
                                KpiItem::new(
                                    "Role Tersedia",
                                    roles_cnt.to_string(),
                                    "Dapat ditetapkan Superadmin",
                                    "default",
                                ),
                            ]
                        });
                        let origin_u = origin_sv.get_value();
                        let token_u = token_sv.get_value();
                        view! {
                            <KpiStrip items=kpis />
                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 6px;font-size:15px">"Manajemen Pengguna & Pengaturan Role (Khusus Superadmin)"</h3>
                                <p class="hint" style="margin:0 0 12px">
                                    "Superadmin memiliki akses penuh seluruh RS & PMKP dan dapat mengubah role, unit kerja utama, serta status aktif seluruh pengguna secara langsung ."
                                </p>
                                <div class="qlw-toolbar">
                                    <div class="qlw-search-wrap">
                                        <input
                                            type="search"
                                            class="qlw-search-input"
                                            placeholder="Cari nama, email, role, atau unit kerja..."
                                            prop:value=move || user_search.get()
                                            on:input=move |ev| set_user_search.set(event_target_value(&ev))
                                        />
                                    </div>
                                    <span class="qlw-row-counter">{format!("{} pengguna", filtered_users.len())}</span>
                                </div>
                                {if users_loading.get() {
                                    view! { <div class="empty-state"><p>"Memuat daftar seluruh pengguna dari server…"</p></div> }.into_any()
                                } else if filtered_users.is_empty() {
                                    view! { <div class="empty-state"><p>"Belum ada pengguna yang cocok dengan filter pencarian."</p></div> }.into_any()
                                } else {
                                    view! {
                                        <div class="qlw-table-wrap">
                                            <table class="qlw-table">
                                                <thead>
                                                    <tr>
                                                        <th>"Pengguna"</th>
                                                        <th>"Role AUREKA"</th>
                                                        <th>"Cakupan Unit Utama"</th>
                                                        <th>"Status"</th>
                                                        <th>"Aksi"</th>
                                                    </tr>
                                                </thead>
                                                <tbody>
                                                    {filtered_users.into_iter().map(|u| view! {
                                                        <UserRoleRowEditor
                                                            user=u
                                                            roles=roles.clone()
                                                            rooms=rooms.clone()
                                                            origin=origin_u.clone()
                                                            token=token_u.clone()
                                                            on_saved=Callback::new(move |msg: String| {
                                                                set_err_msg.set(None);
                                                                set_save_notice.set(Some(msg));
                                                                set_local_tick.update(|t| *t += 1);
                                                            })
                                                            on_error=Callback::new(move |err: String| {
                                                                set_save_notice.set(None);
                                                                set_err_msg.set(Some(err));
                                                            })
                                                        />
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        </div>
                                    }.into_any()
                                }}
                            </section>
                        }.into_any()
                    }
                    "rbac" => {
                        let roles = d["roles"].as_array().cloned().unwrap_or_default();
                        let perms = d["permissions"].as_array().cloned().unwrap_or_default();
                        let grants = d["grants"].as_array().cloned().unwrap_or_default();
                        view! {
                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 6px;font-size:15px">"Matriks Role & Hak Akses Sistem"</h3>
                                <p class="hint" style="margin:0 0 12px">
                                    {if sa_server {
                                        "Role ADMIN (Superadmin) selalu memiliki akses penuh (100% semua hak akses tanpa terkecuali). Klik sel role lain untuk mengubah hak akses secara langsung."
                                    } else {
                                        "Ringkasan hak akses aktif lintas peran pada AUREKA RSUD SSMA."
                                    }}
                                </p>
                                {if loading.get() {
                                    view! { <div class="empty-state"><p>"Memuat matriks RBAC…"</p></div> }.into_any()
                                } else {
                                    view! {
                                        <div class="qlw-table-wrap">
                                            <table class="qlw-table">
                                                <thead>
                                                    <tr>
                                                        <th>"Hak Akses"</th>
                                                        {roles.iter().map(|r| view! { <th>{str_field(r, "code")}</th> }).collect_view()}
                                                    </tr>
                                                </thead>
                                                <tbody>
                                                    {perms.into_iter().map(|p| {
                                                        let pcode = str_raw(&p, "code");
                                                        let roles_r = roles.clone();
                                                        let grants_r = grants.clone();
                                                        view! {
                                                            <tr>
                                                                <td><strong>{str_field(&p, "label")}</strong><br/><small class="mono">{pcode.clone()}</small></td>
                                                                {roles_r.into_iter().map(|r| {
                                                                    let rc = str_raw(&r, "code");
                                                                    let is_admin_col = rc.eq_ignore_ascii_case("ADMIN");
                                                                    let ok = is_admin_col || grants_r.iter().any(|g| g["role_code"].as_str() == Some(rc.as_str()) && g["permission"].as_str() == Some(pcode.as_str()) && g["granted"].as_bool() == Some(true));
                                                                    if sa_server && !is_admin_col {
                                                                        let rc_c = rc.clone();
                                                                        let pc_c = pcode.clone();
                                                                        let next_v = !ok;
                                                                        view! {
                                                                            <td>
                                                                                <button
                                                                                    type="button"
                                                                                    class={if ok { "qlw-badge is-ok" } else { "qlw-badge is-neutral" }}
                                                                                    on:click=move |_| toggle_permission.run((rc_c.clone(), pc_c.clone(), next_v))
                                                                                >
                                                                                    {if ok { "Ya" } else { "—" }}
                                                                                </button>
                                                                            </td>
                                                                        }.into_any()
                                                                    } else {
                                                                        view! {
                                                                            <td>
                                                                                <span class={if ok { "qlw-badge is-ok" } else { "qlw-badge is-neutral" }}>
                                                                                    {if is_admin_col { "Penuh" } else if ok { "Ya" } else { "—" }}
                                                                                </span>
                                                                            </td>
                                                                        }.into_any()
                                                                    }
                                                                }).collect_view()}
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
                    "rooms" => {
                        let rooms = d["rooms"].as_array().cloned().unwrap_or_default();
                        view! {
                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 10px;font-size:15px">{format!("Master {} Unit Kerja RSUD SSMA", rooms.len())}</h3>
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead><tr><th>"ID"</th><th>"Kode"</th><th>"Nama Unit"</th><th>"Status"</th></tr></thead>
                                        <tbody>
                                            {rooms.into_iter().map(|r| view! {
                                                <tr>
                                                    <td class="qlw-num">{num_field(&r, "id")}</td>
                                                    <td class="mono">{str_field(&r, "code")}</td>
                                                    <td><strong>{str_field(&r, "name")}</strong></td>
                                                    <td><span class="qlw-badge is-ok">{if r["is_active"].as_bool().unwrap_or(true) { "Aktif" } else { "Nonaktif" }}</span></td>
                                                </tr>
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            </section>
                        }.into_any()
                    }
                    "security" => view! {
                        <crate::enterprise_wave3_ui::SecurityAuditDashboardPanel
                            api_origin=origin_sv.get_value()
                            auth_token=token_sv.get_value()
                        />
                        {is_superadmin.then(|| view! {
                            <crate::platform_engines_ui::R2QuotaGuardPanel
                                api_origin=origin_sv.get_value()
                                auth_token=token_sv.get_value()
                            />
                        })}
                    }.into_any(),
                    "audit" => {
                        let logs = d["audit_log"].as_array().cloned().unwrap_or_default();
                        view! {
                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 10px;font-size:15px">"Audit Log Tata Kelola (40 Aktivitas Terbaru)"</h3>
                                {if logs.is_empty() {
                                    view! { <div class="empty-state"><p>"Belum ada entri audit log tata kelola."</p></div> }.into_any()
                                } else {
                                    view! {
                                        <div class="qlw-table-wrap">
                                            <table class="qlw-table">
                                                <thead><tr><th>"Aktor"</th><th>"Peran"</th><th>"Aksi"</th><th>"Objek"</th><th>"Waktu"</th></tr></thead>
                                                <tbody>
                                                    {logs.into_iter().map(|l| view! {
                                                        <tr>
                                                            <td><strong>{str_field(&l, "actor_name")}</strong></td>
                                                            <td><span class="chip info">{str_field(&l, "actor_role")}</span></td>
                                                            <td>{str_field(&l, "action")}</td>
                                                            <td>{str_field(&l, "object_type")}</td>
                                                            <td class="qlw-num">{str_field(&l, "created_at")}</td>
                                                        </tr>
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        </div>
                                    }.into_any()
                                }}
                            </section>
                        }.into_any()
                    }
                    "legal" => {
                        let assets = d["legal_assets"].as_array().cloned().unwrap_or_default();
                        view! {
                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 10px;font-size:15px">"Legal & Aset Tanda Tangan Terkendali"</h3>
                                {if assets.is_empty() {
                                    view! { <div class="empty-state"><p>"Belum ada aset tanda tangan legal yang diotorisasi."</p></div> }.into_any()
                                } else {
                                    view! {
                                        <div class="qlw-table-wrap">
                                            <table class="qlw-table">
                                                <thead><tr><th>"Kode Aset"</th><th>"Penanda Tangan"</th><th>"Jabatan"</th><th>"Role Wajib"</th><th>"Status"</th></tr></thead>
                                                <tbody>
                                                    {assets.into_iter().map(|a| view! {
                                                        <tr>
                                                            <td class="mono">{str_field(&a, "asset_code")}</td>
                                                            <td><strong>{str_field(&a, "signer_name")}</strong></td>
                                                            <td>{str_field(&a, "signer_position")}</td>
                                                            <td>{str_field(&a, "required_role")}</td>
                                                            <td><span class="qlw-badge is-ok">{str_field(&a, "status")}</span></td>
                                                        </tr>
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        </div>
                                    }.into_any()
                                }}
                            </section>
                        }.into_any()
                    }
                    _ => {
                        let settings = d["settings"].as_array().cloned().unwrap_or_default();
                        view! {
                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 12px;font-size:15px">"Preferensi Tampilan & Parameter Sistem Neon"</h3>
                                <ToggleSwitch
                                    label="Mode Kerapatan Ringkas"
                                    description="Mengurangi jarak vertikal pada tabel dan daftar kerja."
                                    checked=compact_density
                                    on_toggle=Callback::new(move |v| set_compact_density.set(v))
                                />
                                {can_edit.then(|| view! {
                                    <div class="aureka-form-grid" style="margin-top:16px">
                                        <label class="aureka-field">
                                            <span>"Kunci Konfigurasi"</span>
                                            <input type="text" prop:value=move || setting_key.get() on:input=move |ev| set_setting_key.set(event_target_value(&ev)) />
                                        </label>
                                        <label class="aureka-field">
                                            <span>"Nilai Konfigurasi"</span>
                                            <input type="text" prop:value=move || setting_val.get() on:input=move |ev| set_setting_val.set(event_target_value(&ev)) />
                                        </label>
                                    </div>
                                    <div class="actions" style="margin-top:10px">
                                        <button type="button" class="btn primary" disabled=move || saving.get() on:click=save_setting>
                                            {move || if saving.get() { "Menyimpan..." } else { "Simpan Parameter Sistem" }}
                                        </button>
                                    </div>
                                })}
                                {(!settings.is_empty()).then(|| view! {
                                    <div class="qlw-table-wrap" style="margin-top:14px">
                                        <table class="qlw-table">
                                            <thead><tr><th>"Kunci"</th><th>"Label"</th><th>"Nilai Aktif"</th></tr></thead>
                                            <tbody>
                                                {settings.into_iter().map(|s| view! {
                                                    <tr>
                                                        <td class="mono">{str_field(&s, "key")}</td>
                                                        <td>{str_field(&s, "label")}</td>
                                                        <td><strong>{s["value"].to_string()}</strong></td>
                                                    </tr>
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                })}
                            </section>
                        }.into_any()
                    }
                }
            }}
            <crate::platform_engines_ui::SettingsV2Panel
                api_origin=origin_sv.get_value()
                auth_token=token_sv.get_value()
            />
        </div>
    }
}
