//! Redesigned Tata Kelola & Regulasi Workspaces (v2):
//! - Modul 2: Dokumen SPO Terkendali (3-btn header, Client-side Impor DOCX, Full-Viewport Modal, Real NARA AI, On-Demand DOCX/PDF)
//! - Modul 3: Surat Keputusan (SK) Direktur (3-btn header, Client-side Impor DOCX, Full-Viewport Modal, Pustaka Dasar Hukum, Real NARA AI)
use crate::connected_api::{api_post, num_field, parse_year_num, str_field, str_raw};
use crate::doc_generator::{
    download_csv, download_word_doc, extract_sk_from_docx, extract_spo_from_docx,
    format_tanggal_id, open_print_pdf, render_sk_blud_html, render_spo_a4_html,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use web_sys::wasm_bindgen::JsCast;

const PUSTAKA_DASAR_HUKUM: [&str; 12] = [
    "Undang-Undang Nomor 17 Tahun 2023 tentang Kesehatan;",
    "Peraturan Pemerintah Nomor 28 Tahun 2024 tentang Peraturan Pelaksanaan Undang-Undang Nomor 17 Tahun 2023 tentang Kesehatan;",
    "Peraturan Pemerintah Nomor 60 Tahun 2008 tentang Sistem Pengendalian Intern Pemerintah;",
    "Peraturan Menteri Dalam Negeri Nomor 79 Tahun 2018 tentang Badan Layanan Umum Daerah;",
    "Peraturan Menteri Kesehatan Nomor 11 Tahun 2017 tentang Keselamatan Pasien;",
    "Peraturan Menteri Kesehatan Nomor 52 Tahun 2018 tentang Keselamatan dan Kesehatan Kerja di Fasilitas Pelayanan Kesehatan;",
    "Peraturan Menteri Kesehatan Nomor 80 Tahun 2020 tentang Komite Mutu Rumah Sakit;",
    "Keputusan Menteri Kesehatan Nomor HK.01.07/MENKES/1596/2024 tentang Standar Akreditasi Rumah Sakit;",
    "Keputusan Menteri Kesehatan Nomor 1354 Tahun 2024 tentang Pedoman Manajemen Risiko di Fasilitas Pelayanan Kesehatan;",
    "Peraturan Wali Kota Pontianak Nomor 59 Tahun 2011 tentang Pedoman Tata Naskah Dinas di Lingkungan Pemerintah Kota Pontianak;",
    "Peraturan Wali Kota Pontianak Nomor 82 Tahun 2019 tentang Pedoman Pengelolaan Risiko di Lingkungan Pemerintah Kota Pontianak;",
    "Peraturan Wali Kota Pontianak Nomor 103 Tahun 2021 tentang Kedudukan, Susunan Organisasi, Tugas Pokok, Fungsi dan Tata Kerja UPT RSUD Sultan Syarif Mohamad Alkadrie;",
];

async fn read_file_bytes(file: web_sys::File) -> Result<Vec<u8>, String> {
    let promise = file.array_buffer();
    let buf = wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(|_| "Gagal membaca file .docx dari browser.".to_string())?;
    let u8_arr = js_sys::Uint8Array::new(&buf);
    Ok(u8_arr.to_vec())
}

#[component]
pub fn SpoRedesignWorkspace(
    api_origin: String,
    auth_token: String,
    selected_year: ReadSignal<String>,
    refresh_tick: ReadSignal<u64>,
) -> impl IntoView {
    let (payload, set_payload) = signal(json!({}));
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (local_tick, set_local_tick) = signal(0u32);

    let (kat_filter, set_kat_filter) = signal("ALL".to_string());
    let (src_filter, set_src_filter) = signal("ALL".to_string());
    let (status_filter, set_status_filter) = signal("ALL".to_string());
    let (search, set_search) = signal(String::new());

    let (show_modal, set_show_modal) = signal(false);
    let (edit_id, set_edit_id) = signal(Option::<String>::None);
    let (create_rev, set_create_rev) = signal(false);
    let (f_source, set_f_source) = signal("AUREKA".to_string());
    let (f_kategori, set_f_kategori) = signal("PELAYANAN".to_string());
    let (f_nomor_urut, set_f_nomor_urut) = signal(String::new());
    let (f_revisi, set_f_revisi) = signal("00".to_string());
    let (f_judul, set_f_judul) = signal(String::new());
    let (f_unit, set_f_unit) = signal("RSUD SSMA".to_string());
    let (f_terbit, set_f_terbit) = signal("2026-01-05".to_string());
    let (f_pengertian, set_f_pengertian) = signal(String::new());
    let (f_tujuan, set_f_tujuan) = signal(String::new());
    let (f_kebijakan, set_f_kebijakan) = signal(String::new());
    let (f_prosedur, set_f_prosedur) = signal(String::new());
    let (f_unit_terkait, set_f_unit_terkait) = signal("Seluruh Unit Pelayanan".to_string());
    let (nara_topic, set_nara_topic) = signal(String::new());
    let (nara_busy, set_nara_busy) = signal(false);
    let (saving, set_saving) = signal(false);

    let (show_audit, set_show_audit) = signal(false);
    let (audit_data, set_audit_data) = signal(json!({}));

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
                "/api/v1/gov/spo-v2/list",
                json!({ "tahun": yr }),
            )
            .await
            {
                Ok(v) => {
                    set_payload.set(v);
                    set_loading.set(false);
                }
                Err(_) => {
                    match api_post(&origin, &token, "/api/v1/gov/spo/list", json!({})).await {
                        Ok(v) => {
                            let legacy = v["rows"].as_array().cloned().unwrap_or_default();
                            let rows: Vec<Value> = legacy
                                .into_iter()
                                .map(|r| {
                                    json!({
                                        "id": str_raw(&r, "id"),
                                        "nomor_dokumen": str_field(&r, "document_number"),
                                        "nomor_urut": "",
                                        "source": "AUREKA",
                                        "kategori": "PELAYANAN",
                                        "judul": str_field(&r, "title"),
                                        "unit_pemilik": "RSUD SSMA",
                                        "no_revisi": str_field(&r, "revision_number"),
                                        "tanggal_terbit": str_field(&r, "effective_date"),
                                        "tanggal_tinjau_ulang": str_field(&r, "review_due_date"),
                                        "status": str_field(&r, "status").to_uppercase(),
                                        "unit_terkait": r["related_units"].clone()
                                    })
                                })
                                .collect();
                            let total = rows.len();
                            set_payload.set(json!({
                                "status": 200,
                                "rows": rows,
                                "gaps": [],
                                "kpi": { "total_berlaku": total, "pelayanan": total, "manajemen": 0, "perlu_tinjau": 0 },
                                "director_profile": { "name": "dr. Eva Nurfarihah, Sp.THT-KL, M.Kes", "nip": "197405272002122001" }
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

    let open_new = move || {
        set_edit_id.set(None);
        set_create_rev.set(false);
        set_f_source.set("AUREKA".to_string());
        set_f_kategori.set("PELAYANAN".to_string());
        set_f_nomor_urut.set(String::new());
        set_f_revisi.set("00".to_string());
        set_f_judul.set(String::new());
        set_f_unit.set("RSUD SSMA".to_string());
        set_f_pengertian.set(String::new());
        set_f_tujuan.set(String::new());
        set_f_kebijakan.set(String::new());
        set_f_prosedur.set(String::new());
        set_f_unit_terkait.set("Seluruh Unit Pelayanan".to_string());
        set_show_modal.set(true);
    };

    let on_import_docx = move |ev: web_sys::Event| {
        let Some(target) = ev.target() else { return };
        let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>() else {
            return;
        };
        let Some(files) = input.files() else { return };
        let Some(file) = files.get(0) else { return };
        input.set_value("");
        spawn_local(async move {
            match read_file_bytes(file)
                .await
                .and_then(|b| extract_spo_from_docx(&b))
            {
                Ok(parsed) => {
                    set_edit_id.set(None);
                    set_create_rev.set(false);
                    set_f_source.set("MANUAL".to_string());
                    set_f_judul.set(str_field(&parsed, "judul"));
                    set_f_pengertian.set(str_field(&parsed, "pengertian"));
                    set_f_tujuan.set(str_field(&parsed, "tujuan"));
                    set_f_kebijakan.set(str_field(&parsed, "kebijakan"));
                    set_f_prosedur.set(str_field(&parsed, "prosedur"));
                    set_f_unit_terkait.set(str_field(&parsed, "unit_terkait"));
                    set_show_modal.set(true);
                    set_notice.set(Some(
                        "Teks SPO berhasil diekstrak dari file .docx di browser. Verifikasi lalu simpan.".to_string(),
                    ));
                }
                Err(e) => set_err_msg.set(Some(e)),
            }
        });
    };

    let run_nara_generate = move |_| {
        let topic = nara_topic.get_untracked().trim().to_string();
        if topic.is_empty() {
            set_err_msg.set(Some(
                "Isi topik SPO terlebih dahulu sebelum menekan Generate NARA AI.".to_string(),
            ));
            return;
        }
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_nara_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            let prompt = format!(
                "Susun draf SPO resmi RSUD Sultan Syarif Mohamad Alkadrie tentang: {topic}. Jawab dalam format bagian: PENGERTIAN:, TUJUAN:, KEBIJAKAN:, PROSEDUR: (bernomor 1..5), UNIT TERKAIT:."
            );
            match api_post(
                &origin,
                &token,
                "/api/v1/nara/chat",
                json!({ "message": prompt, "module": "regulasi-spo" }),
            )
            .await
            {
                Ok(v) => {
                    set_nara_busy.set(false);
                    let reply = v["reply"]
                        .as_str()
                        .or_else(|| v["data"]["reply"].as_str())
                        .or_else(|| v["message"].as_str())
                        .unwrap_or("");
                    if reply.trim().is_empty() {
                        set_err_msg.set(Some(
                            "NARA AI tidak mengembalikan draf. Silakan coba lagi.".to_string(),
                        ));
                    } else {
                        set_f_judul.set(topic);
                        set_f_prosedur.set(reply.trim().to_string());
                        set_notice.set(Some("Draf SPO berhasil disusun oleh NARA AI.".to_string()));
                    }
                }
                Err(e) => {
                    set_nara_busy.set(false);
                    set_err_msg.set(Some(format!("Gagal menghubungi NARA AI: {e}")));
                }
            }
        });
    };

    let save_spo = move |target_status: &'static str| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let yr = parse_year_num(&selected_year.get_untracked());
        let steps: Vec<String> = f_prosedur
            .get_untracked()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect();
        let units: Vec<String> = f_unit_terkait
            .get_untracked()
            .split(',')
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect();
        let body = json!({
            "id": edit_id.get_untracked(),
            "create_revision": create_rev.get_untracked(),
            "tahun": yr,
            "source": f_source.get_untracked(),
            "kategori": f_kategori.get_untracked(),
            "nomor_urut": f_nomor_urut.get_untracked(),
            "no_revisi": f_revisi.get_untracked(),
            "judul": f_judul.get_untracked(),
            "unit_pemilik": f_unit.get_untracked(),
            "tanggal_terbit": f_terbit.get_untracked(),
            "pengertian": f_pengertian.get_untracked(),
            "tujuan": f_tujuan.get_untracked(),
            "kebijakan": f_kebijakan.get_untracked(),
            "prosedur_steps": steps,
            "unit_terkait": units,
            "status": target_status
        });
        set_saving.set(true);
        spawn_local(async move {
            match api_post(&origin, &token, "/api/v1/gov/spo-v2/save", body.clone()).await {
                Ok(v) => {
                    set_saving.set(false);
                    set_show_modal.set(false);
                    set_notice.set(Some(format!(
                        "SPO tersimpan dengan nomor {}.",
                        str_field(&v, "nomor_dokumen")
                    )));
                    set_local_tick.update(|t| *t += 1);
                }
                Err(e) => {
                    set_saving.set(false);
                    set_err_msg.set(Some(e));
                }
            }
        });
    };

    let open_audit = move |_| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_show_audit.set(true);
        spawn_local(async move {
            if let Ok(v) = api_post(&origin, &token, "/api/v1/gov/spo-v2/audit", json!({})).await {
                set_audit_data.set(v);
            }
        });
    };

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">"Tata Kelola · Dokumen SPO Terkendali"</h2>
                        <div class="qlw-sync-meta">
                            <span>{move || format!("Direktori Indeks Bersama · Tahun {}", selected_year.get())}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    <label class="qlw-btn qlw-btn-outline" style="cursor:pointer">
                        "Impor DOCX"
                        <input type="file" accept=".docx" style="display:none" on:change=on_import_docx />
                    </label>
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=open_audit>"Audit NARA"</button>
                    <button type="button" class="qlw-btn qlw-btn-primary" on:click=move |_| open_new()>"+ Tambah SPO"</button>
                </div>
            </header>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice.get().map(|m| view! { <div class="chip success">{m}</div> })}

            {move || {
                if loading.get() {
                    return view! { <div class="empty-state"><p>"Memuat direktori dokumen SPO…"</p></div> }.into_any();
                }
                let val = payload.get();
                let kpi = &val["kpi"];
                let dir_name = val["director_profile"]["name"].as_str().unwrap_or("dr. Eva Nurfarihah, Sp.THT-KL, M.Kes").to_string();
                let dir_nip = val["director_profile"]["nip"].as_str().unwrap_or("197405272002122001").to_string();
                let gaps = val["gaps"].as_array().cloned().unwrap_or_default();
                let q = search.get().trim().to_lowercase();
                let kf = kat_filter.get();
                let sf = src_filter.get();
                let stf = status_filter.get();

                let rows: Vec<Value> = val["rows"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|r| {
                        let ok_q = q.is_empty()
                            || str_field(r, "nomor_dokumen").to_lowercase().contains(&q)
                            || str_field(r, "judul").to_lowercase().contains(&q);
                        let ok_k = kf == "ALL" || str_field(r, "kategori") == kf;
                        let ok_s = sf == "ALL" || str_field(r, "source") == sf;
                        let ok_st = stf == "ALL" || str_field(r, "status") == stf;
                        ok_q && ok_k && ok_s && ok_st
                    })
                    .collect();

                view! {
                    <section class="qlw-kpi-strip">
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"Total SPO Berlaku"</span>
                            <strong class="qlw-kpi-value is-ok">{num_field(kpi, "total_berlaku")}</strong>
                            <span class="qlw-kpi-sub">"Dokumen terkendali aktif"</span>
                        </article>
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"SPO Pelayanan"</span>
                            <strong class="qlw-kpi-value">{num_field(kpi, "pelayanan")}</strong>
                            <span class="qlw-kpi-sub">"Klinis, asuhan & penunjang"</span>
                        </article>
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"SPO Manajemen"</span>
                            <strong class="qlw-kpi-value">{num_field(kpi, "manajemen")}</strong>
                            <span class="qlw-kpi-sub">"Tata kelola, PMKP, SDM & umum"</span>
                        </article>
                        <article class="qlw-kpi-card" style="cursor:pointer" on:click=move |_| set_status_filter.set("PERLU_REVISI".to_string())>
                            <span class="qlw-kpi-label">"Perlu Tinjau Ulang / Revisi"</span>
                            <strong class="qlw-kpi-value is-warn">{num_field(kpi, "perlu_tinjau")}</strong>
                            <span class="qlw-kpi-sub">"≤90 hari tinjau / terdampak SK"</span>
                        </article>
                    </section>

                    <div class="qlw-toolbar" style="flex-wrap:wrap;gap:8px;justify-content:space-between">
                        <div class="btn-group">
                            {[("ALL", "Semua SPO"), ("PELAYANAN", "SPO Pelayanan"), ("MANAJEMEN", "SPO Manajemen")].into_iter().map(|(k, lbl)| {
                                let ks = k.to_string();
                                let kc = ks.clone();
                                view! {
                                    <button type="button" class=move || if kat_filter.get() == ks { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_kat_filter.set(kc.clone())>{lbl}</button>
                                }
                            }).collect_view()}
                        </div>
                        <div style="display:flex;gap:8px;flex-wrap:wrap;align-items:center">
                            <input type="search" class="qlw-search-input" placeholder="Cari nomor, judul, atau prosedur..." prop:value=move || search.get() on:input=move |ev| set_search.set(event_target_value(&ev)) />
                            <select class="qlw-select" on:change=move |ev| set_src_filter.set(event_target_value(&ev))>
                                <option value="ALL">"Semua Sumber"</option>
                                <option value="AUREKA">"AUREKA"</option>
                                <option value="MANUAL">"Manual"</option>
                            </select>
                            <select class="qlw-select" on:change=move |ev| set_status_filter.set(event_target_value(&ev))>
                                <option value="ALL">"Semua Status"</option>
                                <option value="BERLAKU">"Berlaku"</option>
                                <option value="DRAFT">"Draft"</option>
                                <option value="PERLU_REVISI">"Perlu Revisi"</option>
                            </select>
                            <button
                                type="button"
                                class="seg-pill"
                                on:click=move |_| {
                                    let rows = payload.get()["rows"].as_array().cloned().unwrap_or_default();
                                    let csv: Vec<Vec<String>> = rows.iter().map(|r| vec![
                                        str_field(r, "nomor_dokumen"),
                                        str_field(r, "judul"),
                                        str_field(r, "kategori"),
                                        str_field(r, "no_revisi"),
                                        str_field(r, "status"),
                                    ]).collect();
                                    download_csv("register-spo-rsud-ssma.csv", &["No. Dokumen", "Judul", "Kategori", "Revisi", "Status"], &csv);
                                }
                            >"Ekspor Register"</button>
                        </div>
                    </div>

                    {(!gaps.is_empty()).then(|| view! {
                        <div class="qlw-error-banner" style="background:var(--surface-2);color:var(--warn)">
                            <span>{format!("Celah nomor indeks SPO terdeteksi: No. {} belum tercatat.", gaps.iter().map(|g| str_field(g, "label")).collect::<Vec<_>>().join(", "))}</span>
                        </div>
                    })}

                    <div class="qlw-table-wrap">
                        {if rows.is_empty() {
                            view! { <div class="empty-state"><p>"Belum ada dokumen SPO tercatat. Klik '+ Tambah SPO' atau 'Impor DOCX' di kanan atas."</p></div> }.into_any()
                        } else {
                            view! {
                                <table class="qlw-table">
                                    <thead>
                                        <tr>
                                            <th>"NO. DOKUMEN"</th>
                                            <th>"JUDUL SPO & UNIT PEMILIK"</th>
                                            <th>"KATEGORI"</th>
                                            <th>"REVISI"</th>
                                            <th>"TERBIT / TINJAU"</th>
                                            <th>"STATUS"</th>
                                            <th>"AKSI"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {rows.into_iter().map(|r| {
                                            let r_docx = r.clone();
                                            let r_pdf = r.clone();
                                            let r_rev = r.clone();
                                            let dn1 = dir_name.clone();
                                            let dp1 = dir_nip.clone();
                                            let dn2 = dir_name.clone();
                                            let dp2 = dir_nip.clone();
                                            let kat = str_field(&r, "kategori");
                                            let st = str_field(&r, "status");
                                            let st_cls = match st.as_str() {
                                                "BERLAKU" => "qlw-badge is-ok",
                                                "PERLU_REVISI" => "qlw-badge is-bad",
                                                _ => "qlw-badge is-warn",
                                            };
                                            view! {
                                                <tr>
                                                    <td class="qlw-num">
                                                        <strong>{str_field(&r, "nomor_dokumen")}</strong>
                                                        <div style="font-size:10px;color:var(--muted)">{str_field(&r, "source")}</div>
                                                    </td>
                                                    <td>
                                                        <strong>{str_field(&r, "judul")}</strong>
                                                        <div style="font-size:11px;color:var(--muted)">{str_field(&r, "unit_pemilik")}</div>
                                                    </td>
                                                    <td><span class="chip info">{kat}</span></td>
                                                    <td class="qlw-num">{format!("Rev. {}", str_field(&r, "no_revisi"))}</td>
                                                    <td class="qlw-num">{format!("{} / {}", format_tanggal_id(&str_field(&r, "tanggal_terbit")), format_tanggal_id(&str_field(&r, "tanggal_tinjau_ulang")))}</td>
                                                    <td><span class=st_cls>{st}</span></td>
                                                    <td style="display:flex;gap:4px;flex-wrap:wrap">
                                                        <button type="button" class="seg-pill" on:click=move |_| {
                                                            let html = render_spo_a4_html(&r_docx, &dn1, &dp1);
                                                            download_word_doc(&format!("SPO-{}.docx", str_field(&r_docx, "nomor_urut")), &html);
                                                        }>"Unduh DOCX"</button>
                                                        <button type="button" class="seg-pill" on:click=move |_| {
                                                            let html = render_spo_a4_html(&r_pdf, &dn2, &dp2);
                                                            open_print_pdf(&html);
                                                        }>"Unduh PDF"</button>
                                                        <button type="button" class="seg-pill" on:click=move |_| {
                                                            set_edit_id.set(Some(str_raw(&r_rev, "id")));
                                                            set_create_rev.set(true);
                                                            set_f_judul.set(str_field(&r_rev, "judul"));
                                                            set_f_kategori.set(str_field(&r_rev, "kategori"));
                                                            set_f_pengertian.set(str_field(&r_rev, "pengertian"));
                                                            set_f_tujuan.set(str_field(&r_rev, "tujuan"));
                                                            set_f_kebijakan.set(str_field(&r_rev, "kebijakan"));
                                                            set_show_modal.set(true);
                                                        }>"Buat Revisi"</button>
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
            }}

            {move || show_modal.get().then(|| {
                let preview_doc = json!({
                    "judul": f_judul.get(),
                    "nomor_dokumen": if f_nomor_urut.get().is_empty() { format!("XX / UPT RSUD-SSMA / SPO / {}", selected_year.get()) } else { format!("{:0>3} / UPT RSUD-SSMA / SPO / {}", f_nomor_urut.get(), selected_year.get()) },
                    "no_revisi": f_revisi.get(),
                    "tanggal_terbit": f_terbit.get(),
                    "pengertian": f_pengertian.get(),
                    "tujuan": f_tujuan.get(),
                    "kebijakan": f_kebijakan.get(),
                    "prosedur_steps": f_prosedur.get().lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>(),
                    "unit_terkait": f_unit_terkait.get().split(',').map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>(),
                });
                let preview_html = render_spo_a4_html(&preview_doc, "dr. Eva Nurfarihah, Sp.THT-KL, M.Kes", "197405272002122001");
                let p_docx = preview_html.clone();
                let p_pdf = preview_html.clone();
                view! {
                    <div class="doc-modal-backdrop" role="dialog" aria-modal="true">
                        <div class="doc-modal-shell">
                            <div class="doc-modal-header">
                                <h3 style="margin:0;font-size:16px">{move || if create_rev.get() { "Buat Revisi Dokumen SPO" } else { "Editor Dokumen SPO Terkendali" }}</h3>
                                <button type="button" class="seg-pill" on:click=move |_| set_show_modal.set(false)>"× Tutup"</button>
                            </div>
                            <div class="doc-modal-body">
                                <div class="doc-modal-editor">
                                    <div class="form-field-group">
                                        <label class="form-label">"Mode Penomoran"</label>
                                        <div class="btn-group">
                                            <button type="button" class=move || if f_source.get() == "AUREKA" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_f_source.set("AUREKA".to_string())>"Terbitan AUREKA (Nomor Otomatis)"</button>
                                            <button type="button" class=move || if f_source.get() == "MANUAL" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_f_source.set("MANUAL".to_string())>"Catat Manual (Nomor Eksisting)"</button>
                                        </div>
                                    </div>
                                    <div class="form-field-group">
                                        <label class="form-label">"Topik / Instruksi NARA AI"</label>
                                        <div style="display:flex;gap:6px">
                                            <input type="text" class="qlw-search-input" placeholder="Mis. Analisis dan Validasi Data Mutu" prop:value=move || nara_topic.get() on:input=move |ev| set_nara_topic.set(event_target_value(&ev)) />
                                            <button type="button" class="qlw-btn qlw-btn-primary" disabled=move || nara_busy.get() on:click=run_nara_generate>
                                                {move || if nara_busy.get() { "Menyusun..." } else { "Generate NARA AI" }}
                                            </button>
                                        </div>
                                    </div>
                                    <div style="display:flex;gap:10px;flex-wrap:wrap">
                                        <div class="form-field-group">
                                            <label class="form-label">"Kategori SPO"</label>
                                            <select class="qlw-select" on:change=move |ev| set_f_kategori.set(event_target_value(&ev))>
                                                <option value="PELAYANAN" selected=move || f_kategori.get() == "PELAYANAN">"SPO Pelayanan"</option>
                                                <option value="MANAJEMEN" selected=move || f_kategori.get() == "MANAJEMEN">"SPO Manajemen"</option>
                                            </select>
                                        </div>
                                        {(f_source.get() == "MANUAL").then(|| view! {
                                            <div class="form-field-group">
                                                <label class="form-label">"Nomor Urut"</label>
                                                <input type="number" class="qlw-search-input" style="width:120px" placeholder="Mis. 004" prop:value=move || f_nomor_urut.get() on:input=move |ev| set_f_nomor_urut.set(event_target_value(&ev)) />
                                            </div>
                                        })}
                                        <div class="form-field-group">
                                            <label class="form-label">"No. Revisi"</label>
                                            <input type="text" class="qlw-search-input" style="width:84px" prop:value=move || f_revisi.get() on:input=move |ev| set_f_revisi.set(event_target_value(&ev)) />
                                        </div>
                                        <div class="form-field-group">
                                            <label class="form-label">"Tanggal Terbit"</label>
                                            <input type="date" class="qlw-search-input form-date-input" prop:value=move || f_terbit.get() on:input=move |ev| set_f_terbit.set(event_target_value(&ev)) />
                                        </div>
                                    </div>
                                    <div class="form-field-group">
                                        <label class="form-label">"Judul SPO"</label>
                                        <span class="form-helper">"Mis. Analisis dan Validasi Data Mutu"</span>
                                        <input type="text" class="qlw-search-input" prop:value=move || f_judul.get() on:input=move |ev| set_f_judul.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-field-group">
                                        <label class="form-label">"Unit Pemilik / Penyusun"</label>
                                        <input type="text" class="qlw-search-input" prop:value=move || f_unit.get() on:input=move |ev| set_f_unit.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-field-group">
                                        <label class="form-label">"Pengertian"</label>
                                        <span class="form-helper">"Definisi singkat mengenai prosedur yang diatur"</span>
                                        <textarea rows="2" class="qlw-search-input" prop:value=move || f_pengertian.get() on:input=move |ev| set_f_pengertian.set(event_target_value(&ev))></textarea>
                                    </div>
                                    <div class="form-field-group">
                                        <label class="form-label">"Tujuan"</label>
                                        <span class="form-helper">"Sasaran atau hasil yang ingin dicapai dari pelaksanaan SPO"</span>
                                        <textarea rows="2" class="qlw-search-input" prop:value=move || f_tujuan.get() on:input=move |ev| set_f_tujuan.set(event_target_value(&ev))></textarea>
                                    </div>
                                    <div class="form-field-group">
                                        <label class="form-label">"Kebijakan"</label>
                                        <span class="form-helper">"Dasar kebijakan / SK Direktur yang melandasi SPO"</span>
                                        <textarea rows="2" class="qlw-search-input" prop:value=move || f_kebijakan.get() on:input=move |ev| set_f_kebijakan.set(event_target_value(&ev))></textarea>
                                    </div>
                                    <div class="form-field-group">
                                        <label class="form-label">"Prosedur (Langkah-langkah)"</label>
                                        <span class="form-helper">"1 baris = 1 langkah operasional bernomor 1, 2, 3..."</span>
                                        <textarea rows="5" class="qlw-search-input" prop:value=move || f_prosedur.get() on:input=move |ev| set_f_prosedur.set(event_target_value(&ev))></textarea>
                                    </div>
                                    <div class="form-field-group">
                                        <label class="form-label">"Unit Terkait"</label>
                                        <span class="form-helper">"Pisahkan dengan koma (mis. IGD, Rawat Inap, Komite Mutu)"</span>
                                        <input type="text" class="qlw-search-input" prop:value=move || f_unit_terkait.get() on:input=move |ev| set_f_unit_terkait.set(event_target_value(&ev)) />
                                    </div>
                                </div>
                                <div class="doc-modal-preview-pane">
                                    <div style="font-size:12px;font-weight:600;color:var(--text-2)">"Pratinjau Dokumen Resmi · A4 (Identik Template RSUD SSMA)"</div>
                                    <iframe srcdoc=preview_html class="doc-preview-frame"></iframe>
                                </div>
                            </div>
                            <div class="doc-modal-footer">
                                <span style="font-size:12px;color:var(--muted)">"Penandatangan otomatis dari Profil RS · Zero Binary di Database"</span>
                                <div style="display:flex;gap:8px;flex-wrap:wrap">
                                    <button type="button" class="seg-pill" disabled=move || saving.get() on:click=move |_| save_spo("DRAFT")>"Simpan Draft"</button>
                                    <button type="button" class="seg-pill" on:click=move |_| download_word_doc("SPO-RSUD-SSMA.docx", &p_docx)>"Unduh DOCX"</button>
                                    <button type="button" class="seg-pill" on:click=move |_| open_print_pdf(&p_pdf)>"Unduh PDF"</button>
                                    <button type="button" class="qlw-btn qlw-btn-primary" disabled=move || saving.get() on:click=move |_| save_spo("BERLAKU")>"Simpan & Terbitkan"</button>
                                </div>
                            </div>
                        </div>
                    </div>
                }
            })}

            {move || show_audit.get().then(|| {
                let ad = audit_data.get();
                let dups = ad["duplicates"].as_array().cloned().unwrap_or_default();
                let aff = ad["affected_by_sk"].as_array().cloned().unwrap_or_default();
                let exp = ad["expiring_90d"].as_array().cloned().unwrap_or_default();
                view! {
                    <section class="card" style="padding:16px;margin-top:14px;border-left:3px solid var(--accent)">
                        <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px">
                            <h3 style="margin:0;font-size:15px">"Rekap & Audit Cerdas SPO (NARA AI + Rule Engine)"</h3>
                            <button type="button" class="seg-pill" on:click=move |_| set_show_audit.set(false)>"Tutup"</button>
                        </div>
                        <div class="qlw-kpi-strip">
                            <article class="qlw-kpi-card"><span class="qlw-kpi-label">"Duplikat / Tumpang Tindih"</span><strong class="qlw-kpi-value">{dups.len()}</strong></article>
                            <article class="qlw-kpi-card"><span class="qlw-kpi-label">"Terdampak SK Baru"</span><strong class="qlw-kpi-value is-warn">{aff.len()}</strong></article>
                            <article class="qlw-kpi-card"><span class="qlw-kpi-label">"Jatuh Tempo ≤90 Hari"</span><strong class="qlw-kpi-value is-warn">{exp.len()}</strong></article>
                        </div>
                    </section>
                }
            })}
        </div>
    }
}

#[component]
pub fn SkRedesignWorkspace(
    api_origin: String,
    auth_token: String,
    selected_year: ReadSignal<String>,
    refresh_tick: ReadSignal<u64>,
) -> impl IntoView {
    let (payload, set_payload) = signal(json!({}));
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (local_tick, set_local_tick) = signal(0u32);

    let (kat_filter, set_kat_filter) = signal("ALL".to_string());
    let (jenis_filter, set_jenis_filter) = signal("ALL".to_string());
    let (src_filter, set_src_filter) = signal("ALL".to_string());
    let (status_filter, set_status_filter) = signal("ALL".to_string());
    let (search, set_search) = signal(String::new());

    let (show_modal, set_show_modal) = signal(false);
    let (f_source, set_f_source) = signal("AUREKA".to_string());
    let (f_kategori, set_f_kategori) = signal("MANAJEMEN".to_string());
    let (f_jenis, set_f_jenis) = signal("Kebijakan & Penetapan".to_string());
    let (f_nomor_urut, set_f_nomor_urut) = signal(String::new());
    let (f_tentang, set_f_tentang) = signal(String::new());
    let (f_penetapan, set_f_penetapan) = signal("2026-01-05".to_string());
    let (f_tahunan, set_f_tahunan) = signal(false);
    let (f_revokes_id, set_f_revokes_id) = signal(String::new());
    let (f_menimbang, set_f_menimbang) = signal(String::new());
    let (f_mengingat, set_f_mengingat) = signal(String::new());
    let (f_diktum, set_f_diktum) = signal(String::new());
    let (f_has_lamp, set_f_has_lamp) = signal(false);
    let (f_lamp_judul, set_f_lamp_judul) = signal("SUSUNAN TIM".to_string());
    let (f_lamp_text, set_f_lamp_text) = signal(String::new());
    let (nara_topic, set_nara_topic) = signal(String::new());
    let (nara_busy, set_nara_busy) = signal(false);
    let (saving, set_saving) = signal(false);

    let (show_audit, set_show_audit) = signal(false);
    let (audit_data, set_audit_data) = signal(json!({}));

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
                "/api/v1/gov/sk-v2/list",
                json!({ "tahun": yr }),
            )
            .await
            {
                Ok(v) => {
                    set_payload.set(v);
                    set_loading.set(false);
                }
                Err(_) => {
                    match api_post(
                        &origin,
                        &token,
                        "/api/v1/gov/documents/list",
                        json!({ "type": "SK" }),
                    )
                    .await
                    {
                        Ok(v) => {
                            let legacy = v["rows"].as_array().cloned().unwrap_or_default();
                            let rows: Vec<Value> = legacy
                                .into_iter()
                                .map(|r| {
                                    json!({
                                        "id": str_raw(&r, "id"),
                                        "nomor_sk": str_field(&r, "document_code"),
                                        "nomor_urut": "",
                                        "source": "AUREKA",
                                        "kategori": "MANAJEMEN",
                                        "jenis_sk": "Kebijakan & Penetapan",
                                        "tentang": str_field(&r, "title"),
                                        "tanggal_penetapan": str_field(&r, "effective_date"),
                                        "status": str_field(&r, "status").to_uppercase()
                                    })
                                })
                                .collect();
                            let total = rows.len();
                            set_payload.set(json!({
                                "status": 200,
                                "rows": rows,
                                "gaps": [],
                                "kpi": { "total_berlaku": total, "pelayanan": 0, "manajemen": total, "perlu_tinjau": 0 },
                                "director_profile": { "name_plain": "EVA NURFARIHAH" }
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

    let open_new = move || {
        set_f_source.set("AUREKA".to_string());
        set_f_kategori.set("MANAJEMEN".to_string());
        set_f_jenis.set("Kebijakan & Penetapan".to_string());
        set_f_nomor_urut.set(String::new());
        set_f_tentang.set(String::new());
        set_f_tahunan.set(false);
        set_f_revokes_id.set(String::new());
        set_f_menimbang.set(String::new());
        set_f_mengingat.set(PUSTAKA_DASAR_HUKUM[..4].join("\n"));
        set_f_diktum.set(String::new());
        set_f_has_lamp.set(false);
        set_show_modal.set(true);
    };

    let on_import_docx = move |ev: web_sys::Event| {
        let Some(target) = ev.target() else { return };
        let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>() else {
            return;
        };
        let Some(files) = input.files() else { return };
        let Some(file) = files.get(0) else { return };
        input.set_value("");
        spawn_local(async move {
            match read_file_bytes(file)
                .await
                .and_then(|b| extract_sk_from_docx(&b))
            {
                Ok(parsed) => {
                    set_f_source.set("MANUAL".to_string());
                    set_f_tentang.set(str_field(&parsed, "tentang"));
                    set_f_menimbang.set(str_field(&parsed, "menimbang"));
                    set_f_mengingat.set(str_field(&parsed, "mengingat"));
                    set_f_diktum.set(str_field(&parsed, "diktum"));
                    set_show_modal.set(true);
                    set_notice.set(Some(
                        "Teks SK berhasil diekstrak dari file .docx di browser. Verifikasi lalu simpan.".to_string(),
                    ));
                }
                Err(e) => set_err_msg.set(Some(e)),
            }
        });
    };

    let run_nara_generate = move |_| {
        let topic = nara_topic.get_untracked().trim().to_string();
        if topic.is_empty() {
            set_err_msg.set(Some(
                "Isi topik SK terlebih dahulu sebelum menekan Generate NARA AI.".to_string(),
            ));
            return;
        }
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_nara_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            let prompt = format!(
                "Susun draf Surat Keputusan Pemimpin BLUD UPT RSUD Sultan Syarif Mohamad Alkadrie tentang: {topic}. Sertakan Menimbang (diawali bahwa...), Mengingat (regulasi terbaru UU 17/2023), dan Diktum KESATU sampai KETIGA."
            );
            match api_post(
                &origin,
                &token,
                "/api/v1/nara/chat",
                json!({ "message": prompt, "module": "regulasi-sk" }),
            )
            .await
            {
                Ok(v) => {
                    set_nara_busy.set(false);
                    let reply = v["reply"]
                        .as_str()
                        .or_else(|| v["data"]["reply"].as_str())
                        .or_else(|| v["message"].as_str())
                        .unwrap_or("");
                    if reply.trim().is_empty() {
                        set_err_msg.set(Some(
                            "NARA AI tidak mengembalikan draf. Silakan coba lagi.".to_string(),
                        ));
                    } else {
                        set_f_tentang.set(topic.to_uppercase());
                        set_f_diktum.set(reply.trim().to_string());
                        set_notice.set(Some(
                            "Draf SK BLUD berhasil disusun oleh NARA AI.".to_string(),
                        ));
                    }
                }
                Err(e) => {
                    set_nara_busy.set(false);
                    set_err_msg.set(Some(format!("Gagal menghubungi NARA AI: {e}")));
                }
            }
        });
    };

    let save_sk = move |target_status: &'static str| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let yr = parse_year_num(&selected_year.get_untracked());
        let menimbang: Vec<String> = f_menimbang
            .get_untracked()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect();
        let mengingat: Vec<String> = f_mengingat
            .get_untracked()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect();
        let diktum: Vec<String> = f_diktum
            .get_untracked()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect();
        let lamp_rows: Vec<Value> = f_lamp_text
            .get_untracked()
            .lines()
            .filter_map(|l| {
                let mut parts = l.splitn(2, '|');
                let peran = parts.next()?.trim();
                let nama = parts.next().unwrap_or("").trim();
                if peran.is_empty() && nama.is_empty() {
                    None
                } else {
                    Some(json!({ "peran": peran, "nama": nama }))
                }
            })
            .collect();
        let body = json!({
            "tahun": yr,
            "source": f_source.get_untracked(),
            "kategori": f_kategori.get_untracked(),
            "jenis_sk": f_jenis.get_untracked(),
            "nomor_urut": f_nomor_urut.get_untracked(),
            "tentang": f_tentang.get_untracked(),
            "tanggal_penetapan": f_penetapan.get_untracked(),
            "berlaku_tahunan": f_tahunan.get_untracked(),
            "revokes_sk_id": f_revokes_id.get_untracked(),
            "menimbang": menimbang,
            "mengingat": mengingat,
            "diktum": diktum,
            "has_lampiran": f_has_lamp.get_untracked(),
            "lampiran_judul": f_lamp_judul.get_untracked(),
            "lampiran_rows": lamp_rows,
            "status": target_status
        });
        set_saving.set(true);
        spawn_local(async move {
            match api_post(&origin, &token, "/api/v1/gov/sk-v2/save", body).await {
                Ok(v) => {
                    set_saving.set(false);
                    set_show_modal.set(false);
                    let casc = num_field(&v, "cascaded_spo_count");
                    let msg = if casc > 0 {
                        format!(
                            "SK {} terbit. {} SPO terkait otomatis ditandai Perlu Revisi.",
                            str_field(&v, "nomor_sk"),
                            casc
                        )
                    } else {
                        format!("SK {} berhasil disimpan.", str_field(&v, "nomor_sk"))
                    };
                    set_notice.set(Some(msg));
                    set_local_tick.update(|t| *t += 1);
                }
                Err(e) => {
                    set_saving.set(false);
                    set_err_msg.set(Some(e));
                }
            }
        });
    };

    let clone_next_year = move |sk_id: String| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/gov/sk-v2/clone-next-year",
                json!({ "id": sk_id }),
            )
            .await
            {
                Ok(v) => {
                    set_notice.set(Some(str_field(&v, "message")));
                    set_local_tick.update(|t| *t += 1);
                }
                Err(e) => set_err_msg.set(Some(e)),
            }
        });
    };

    let open_audit = move |_| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_show_audit.set(true);
        spawn_local(async move {
            if let Ok(v) = api_post(&origin, &token, "/api/v1/gov/sk-v2/audit", json!({})).await {
                set_audit_data.set(v);
            }
        });
    };

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">"Tata Kelola · Surat Keputusan (SK) Direktur"</h2>
                        <div class="qlw-sync-meta">
                            <span>{move || format!("Direktori Indeks Bersama BLUD · Tahun {}", selected_year.get())}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    <label class="qlw-btn qlw-btn-outline" style="cursor:pointer">
                        "Impor DOCX"
                        <input type="file" accept=".docx" style="display:none" on:change=on_import_docx />
                    </label>
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=open_audit>"Audit NARA"</button>
                    <button type="button" class="qlw-btn qlw-btn-primary" on:click=move |_| open_new()>"+ Tambah SK"</button>
                </div>
            </header>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice.get().map(|m| view! { <div class="chip success">{m}</div> })}

            {move || {
                if loading.get() {
                    return view! { <div class="empty-state"><p>"Memuat direktori Surat Keputusan…"</p></div> }.into_any();
                }
                let val = payload.get();
                let kpi = &val["kpi"];
                let dir_plain = val["director_profile"]["name_plain"].as_str().unwrap_or("EVA NURFARIHAH").to_string();
                let gaps = val["gaps"].as_array().cloned().unwrap_or_default();
                let all_rows = val["rows"].as_array().cloned().unwrap_or_default();
                let q = search.get().trim().to_lowercase();
                let kf = kat_filter.get();
                let jf = jenis_filter.get();
                let sf = src_filter.get();
                let stf = status_filter.get();

                let rows: Vec<Value> = all_rows
                    .into_iter()
                    .filter(|r| {
                        let ok_q = q.is_empty()
                            || str_field(r, "nomor_sk").to_lowercase().contains(&q)
                            || str_field(r, "tentang").to_lowercase().contains(&q);
                        let ok_k = kf == "ALL" || str_field(r, "kategori") == kf;
                        let ok_j = jf == "ALL" || str_field(r, "jenis_sk") == jf;
                        let ok_s = sf == "ALL" || str_field(r, "source") == sf;
                        let ok_st = stf == "ALL" || str_field(r, "status") == stf;
                        ok_q && ok_k && ok_j && ok_s && ok_st
                    })
                    .collect();

                view! {
                    <section class="qlw-kpi-strip">
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"Total SK Berlaku"</span>
                            <strong class="qlw-kpi-value is-ok">{num_field(kpi, "total_berlaku")}</strong>
                            <span class="qlw-kpi-sub">"Keputusan Direktur aktif"</span>
                        </article>
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"SK Pelayanan"</span>
                            <strong class="qlw-kpi-value">{num_field(kpi, "pelayanan")}</strong>
                            <span class="qlw-kpi-sub">"Klinis & area prioritas"</span>
                        </article>
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"SK Manajemen"</span>
                            <strong class="qlw-kpi-value">{num_field(kpi, "manajemen")}</strong>
                            <span class="qlw-kpi-sub">"Tim, komite & tata kelola"</span>
                        </article>
                        <article class="qlw-kpi-card" style="cursor:pointer" on:click=move |_| set_status_filter.set("PERLU_REVISI".to_string())>
                            <span class="qlw-kpi-label">"Perlu Tinjau / Perpanjang"</span>
                            <strong class="qlw-kpi-value is-warn">{num_field(kpi, "perlu_tinjau")}</strong>
                            <span class="qlw-kpi-sub">"SK tahunan & dasar hukum usang"</span>
                        </article>
                    </section>

                    <div class="qlw-toolbar" style="flex-wrap:wrap;gap:8px;justify-content:space-between">
                        <div class="btn-group">
                            {[("ALL", "Semua SK"), ("PELAYANAN", "SK Pelayanan"), ("MANAJEMEN", "SK Manajemen")].into_iter().map(|(k, lbl)| {
                                let ks = k.to_string();
                                let kc = ks.clone();
                                view! {
                                    <button type="button" class=move || if kat_filter.get() == ks { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_kat_filter.set(kc.clone())>{lbl}</button>
                                }
                            }).collect_view()}
                        </div>
                        <div style="display:flex;gap:8px;flex-wrap:wrap;align-items:center">
                            <input type="search" class="qlw-search-input" placeholder="Cari nomor, tentang, atau diktum..." prop:value=move || search.get() on:input=move |ev| set_search.set(event_target_value(&ev)) />
                            <select class="qlw-select" on:change=move |ev| set_jenis_filter.set(event_target_value(&ev))>
                                <option value="ALL">"Semua Jenis"</option>
                                <option value="Kebijakan & Penetapan">"Kebijakan & Penetapan"</option>
                                <option value="Tim & Komite">"Tim & Komite"</option>
                                <option value="Penugasan & Operasional">"Penugasan & Operasional"</option>
                            </select>
                            <select class="qlw-select" on:change=move |ev| set_src_filter.set(event_target_value(&ev))>
                                <option value="ALL">"Semua Sumber"</option>
                                <option value="AUREKA">"AUREKA"</option>
                                <option value="MANUAL">"Manual"</option>
                            </select>
                            <select class="qlw-select" on:change=move |ev| set_status_filter.set(event_target_value(&ev))>
                                <option value="ALL">"Semua Status"</option>
                                <option value="BERLAKU">"Berlaku"</option>
                                <option value="DRAFT">"Draft"</option>
                                <option value="PERLU_REVISI">"Perlu Revisi"</option>
                                <option value="DICABUT">"Dicabut / Digantikan"</option>
                            </select>
                            <button
                                type="button"
                                class="seg-pill"
                                on:click=move |_| {
                                    let rows = payload.get()["rows"].as_array().cloned().unwrap_or_default();
                                    let csv: Vec<Vec<String>> = rows.iter().map(|r| vec![
                                        str_field(r, "nomor_sk"),
                                        str_field(r, "tentang"),
                                        str_field(r, "kategori"),
                                        str_field(r, "jenis_sk"),
                                        str_field(r, "status"),
                                    ]).collect();
                                    download_csv("register-sk-rsud-ssma.csv", &["Nomor SK", "Tentang", "Kategori", "Jenis", "Status"], &csv);
                                }
                            >"Ekspor Register"</button>
                        </div>
                    </div>

                    {(!gaps.is_empty()).then(|| view! {
                        <div class="qlw-error-banner" style="background:var(--surface-2);color:var(--warn)">
                            <span>{format!("Celah nomor indeks SK terdeteksi: No. {} belum tercatat.", gaps.iter().map(|g| str_field(g, "label")).collect::<Vec<_>>().join(", "))}</span>
                        </div>
                    })}

                    <div class="qlw-table-wrap">
                        {if rows.is_empty() {
                            view! { <div class="empty-state"><p>"Belum ada Surat Keputusan tercatat. Klik '+ Tambah SK' atau 'Impor DOCX' di kanan atas."</p></div> }.into_any()
                        } else {
                            view! {
                                <table class="qlw-table">
                                    <thead>
                                        <tr>
                                            <th>"NOMOR SK"</th>
                                            <th>"TENTANG / JUDUL"</th>
                                            <th>"KATEGORI & JENIS"</th>
                                            <th>"PENETAPAN"</th>
                                            <th>"STATUS"</th>
                                            <th>"AKSI"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {rows.into_iter().map(|r| {
                                            let r_docx = r.clone();
                                            let r_pdf = r.clone();
                                            let sk_id = str_raw(&r, "id");
                                            let dp1 = dir_plain.clone();
                                            let dp2 = dir_plain.clone();
                                            let st = str_field(&r, "status");
                                            let st_cls = match st.as_str() {
                                                "BERLAKU" => "qlw-badge is-ok",
                                                "DICABUT" => "qlw-badge is-neutral",
                                                _ => "qlw-badge is-warn",
                                            };
                                            view! {
                                                <tr>
                                                    <td class="qlw-num">
                                                        <strong>{str_field(&r, "nomor_sk")}</strong>
                                                        <div style="font-size:10px;color:var(--muted)">{str_field(&r, "source")}</div>
                                                    </td>
                                                    <td><strong>{str_field(&r, "tentang")}</strong></td>
                                                    <td>
                                                        <span class="chip info">{str_field(&r, "kategori")}</span>
                                                        <div style="font-size:11px;color:var(--muted)">{str_field(&r, "jenis_sk")}</div>
                                                    </td>
                                                    <td class="qlw-num">{format_tanggal_id(&str_field(&r, "tanggal_penetapan"))}</td>
                                                    <td><span class=st_cls>{st}</span></td>
                                                    <td style="display:flex;gap:4px;flex-wrap:wrap">
                                                        <button type="button" class="seg-pill" on:click=move |_| {
                                                            let html = render_sk_blud_html(&r_docx, &dp1);
                                                            download_word_doc(&format!("SK-{}.docx", str_field(&r_docx, "nomor_urut")), &html);
                                                        }>"Unduh DOCX"</button>
                                                        <button type="button" class="seg-pill" on:click=move |_| {
                                                            let html = render_sk_blud_html(&r_pdf, &dp2);
                                                            open_print_pdf(&html);
                                                        }>"Unduh PDF"</button>
                                                        <button type="button" class="seg-pill" on:click=move |_| clone_next_year(sk_id.clone())>"Tahun Berikutnya"</button>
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
            }}

            {move || show_modal.get().then(|| {
                let preview_doc = json!({
                    "nomor_sk": if f_nomor_urut.get().is_empty() { format!("XX / UPT RSUD-PTK / TAHUN {}", selected_year.get()) } else { format!("{:0>3} / UPT RSUD-PTK / TAHUN {}", f_nomor_urut.get(), selected_year.get()) },
                    "tentang": f_tentang.get(),
                    "tanggal_penetapan": f_penetapan.get(),
                    "menimbang": f_menimbang.get().lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>(),
                    "mengingat": f_mengingat.get().lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>(),
                    "diktum": f_diktum.get().lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>(),
                    "has_lampiran": f_has_lamp.get(),
                    "lampiran_judul": f_lamp_judul.get(),
                    "lampiran_rows": f_lamp_text.get().lines().filter_map(|l| {
                        let mut p = l.splitn(2, '|');
                        let peran = p.next()?.trim();
                        let nama = p.next().unwrap_or("").trim();
                        if peran.is_empty() && nama.is_empty() { None } else { Some(json!({"peran": peran, "nama": nama})) }
                    }).collect::<Vec<_>>(),
                });
                let preview_html = render_sk_blud_html(&preview_doc, "EVA NURFARIHAH");
                let p_docx = preview_html.clone();
                let p_pdf = preview_html.clone();
                view! {
                    <div class="doc-modal-backdrop" role="dialog" aria-modal="true">
                        <div class="doc-modal-shell">
                            <div class="doc-modal-header">
                                <h3 style="margin:0;font-size:16px">"Editor Surat Keputusan (SK) Pemimpin BLUD"</h3>
                                <button type="button" class="seg-pill" on:click=move |_| set_show_modal.set(false)>"× Tutup"</button>
                            </div>
                            <div class="doc-modal-body">
                                <div class="doc-modal-editor">
                                    <div class="form-field-group">
                                        <label class="form-label">"Mode Penomoran"</label>
                                        <div class="btn-group">
                                            <button type="button" class=move || if f_source.get() == "AUREKA" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_f_source.set("AUREKA".to_string())>"Terbitan AUREKA (Nomor Otomatis)"</button>
                                            <button type="button" class=move || if f_source.get() == "MANUAL" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_f_source.set("MANUAL".to_string())>"Catat Manual (Nomor Eksisting)"</button>
                                        </div>
                                    </div>
                                    <div class="form-field-group">
                                        <label class="form-label">"Topik / Instruksi NARA AI"</label>
                                        <div style="display:flex;gap:6px">
                                            <input type="text" class="qlw-search-input" placeholder="Mis. Pembentukan Tim Manajemen Risiko RS" prop:value=move || nara_topic.get() on:input=move |ev| set_nara_topic.set(event_target_value(&ev)) />
                                            <button type="button" class="qlw-btn qlw-btn-primary" disabled=move || nara_busy.get() on:click=run_nara_generate>
                                                {move || if nara_busy.get() { "Menyusun..." } else { "Generate NARA AI" }}
                                            </button>
                                        </div>
                                    </div>
                                    <div style="display:flex;gap:10px;flex-wrap:wrap">
                                        <div class="form-field-group">
                                            <label class="form-label">"Kategori SK"</label>
                                            <select class="qlw-select" on:change=move |ev| set_f_kategori.set(event_target_value(&ev))>
                                                <option value="MANAJEMEN">"SK Manajemen"</option>
                                                <option value="PELAYANAN">"SK Pelayanan"</option>
                                            </select>
                                        </div>
                                        <div class="form-field-group">
                                            <label class="form-label">"Jenis SK"</label>
                                            <select class="qlw-select" on:change=move |ev| set_f_jenis.set(event_target_value(&ev))>
                                                <option value="Kebijakan & Penetapan">"Kebijakan & Penetapan"</option>
                                                <option value="Tim & Komite">"Tim & Komite"</option>
                                                <option value="Penugasan & Operasional">"Penugasan & Operasional"</option>
                                            </select>
                                        </div>
                                        {(f_source.get() == "MANUAL").then(|| view! {
                                            <div class="form-field-group">
                                                <label class="form-label">"Nomor Urut"</label>
                                                <input type="number" class="qlw-search-input" style="width:110px" placeholder="Mis. 019" prop:value=move || f_nomor_urut.get() on:input=move |ev| set_f_nomor_urut.set(event_target_value(&ev)) />
                                            </div>
                                        })}
                                        <div class="form-field-group">
                                            <label class="form-label">"Tanggal Penetapan"</label>
                                            <input type="date" class="qlw-search-input form-date-input" prop:value=move || f_penetapan.get() on:input=move |ev| set_f_penetapan.set(event_target_value(&ev)) />
                                        </div>
                                    </div>
                                    <div class="form-field-group">
                                        <label class="form-label">"Tentang (Judul SK)"</label>
                                        <span class="form-helper">"Otomatis kapital pada pratinjau & dokumen ekspor"</span>
                                        <input type="text" class="qlw-search-input" prop:value=move || f_tentang.get() on:input=move |ev| set_f_tentang.set(event_target_value(&ev)) />
                                    </div>
                                    <label style="display:flex;align-items:center;gap:6px;font-size:12px">
                                        <input type="checkbox" prop:checked=move || f_tahunan.get() on:change=move |ev| set_f_tahunan.set(event_target_checked(&ev)) />
                                        "Berlaku Tahunan (deteksi otomatis perpanjangan)"
                                    </label>
                                    <div class="form-field-group">
                                        <label class="form-label">"Menimbang"</label>
                                        <span class="form-helper">"1 baris = 1 poin huruf a, b, c... (diawali 'bahwa...')"</span>
                                        <textarea rows="3" class="qlw-search-input" prop:value=move || f_menimbang.get() on:input=move |ev| set_f_menimbang.set(event_target_value(&ev))></textarea>
                                    </div>
                                    <div class="form-field-group">
                                        <label class="form-label">"Mengingat (Dasar Hukum)"</label>
                                        <button type="button" class="seg-pill" style="align-self:flex-start;margin-bottom:4px" on:click=move |_| set_f_mengingat.set(PUSTAKA_DASAR_HUKUM.join("\n"))>"+ Pustaka Dasar Hukum RS (12 Regulasi Baku)"</button>
                                        <textarea rows="4" class="qlw-search-input" prop:value=move || f_mengingat.get() on:input=move |ev| set_f_mengingat.set(event_target_value(&ev))></textarea>
                                    </div>
                                    <div class="form-field-group">
                                        <label class="form-label">"Diktum (MEMUTUSKAN)"</label>
                                        <span class="form-helper">"1 baris = KESATU, KEDUA, KETIGA, dst."</span>
                                        <textarea rows="4" class="qlw-search-input" prop:value=move || f_diktum.get() on:input=move |ev| set_f_diktum.set(event_target_value(&ev))></textarea>
                                    </div>
                                    <label style="display:flex;align-items:center;gap:6px;font-size:12px">
                                        <input type="checkbox" prop:checked=move || f_has_lamp.get() on:change=move |ev| set_f_has_lamp.set(event_target_checked(&ev)) />
                                        "Sertakan Lampiran (Susunan Tim / Tabel)"
                                    </label>
                                    {move || f_has_lamp.get().then(|| view! {
                                        <div class="form-field-group">
                                            <label class="form-label">"Judul Lampiran"</label>
                                            <input type="text" class="qlw-search-input" prop:value=move || f_lamp_judul.get() on:input=move |ev| set_f_lamp_judul.set(event_target_value(&ev)) />
                                        </div>
                                        <div class="form-field-group">
                                            <label class="form-label">"Daftar Lampiran (Format: Peran | Nama Pegawai)"</label>
                                            <textarea rows="3" class="qlw-search-input" prop:value=move || f_lamp_text.get() on:input=move |ev| set_f_lamp_text.set(event_target_value(&ev))></textarea>
                                        </div>
                                    })}
                                </div>
                                <div class="doc-modal-preview-pane">
                                    <div style="font-size:12px;font-weight:600;color:var(--text-2)">"Pratinjau Dokumen Resmi · Bookman Old Style (Tata Naskah Dinas BLUD)"</div>
                                    <iframe srcdoc=preview_html class="doc-preview-frame"></iframe>
                                </div>
                            </div>
                            <div class="doc-modal-footer">
                                <span style="font-size:12px;color:var(--muted)">"Penandatangan otomatis tanpa gelar (Perwali Tata Naskah Dinas) · Zero Binary di Database"</span>
                                <div style="display:flex;gap:8px;flex-wrap:wrap">
                                    <button type="button" class="seg-pill" disabled=move || saving.get() on:click=move |_| save_sk("DRAFT")>"Simpan Draft"</button>
                                    <button type="button" class="seg-pill" on:click=move |_| download_word_doc("SK-RSUD-SSMA.docx", &p_docx)>"Unduh DOCX"</button>
                                    <button type="button" class="seg-pill" on:click=move |_| open_print_pdf(&p_pdf)>"Unduh PDF"</button>
                                    <button type="button" class="qlw-btn qlw-btn-primary" disabled=move || saving.get() on:click=move |_| save_sk("BERLAKU")>"Simpan & Terbitkan"</button>
                                </div>
                            </div>
                        </div>
                    </div>
                }
            })}

            {move || show_audit.get().then(|| {
                let ad = audit_data.get();
                let obs = ad["obsolete_laws"].as_array().cloned().unwrap_or_default();
                let ann = ad["annual_renewals"].as_array().cloned().unwrap_or_default();
                view! {
                    <section class="card" style="padding:16px;margin-top:14px;border-left:3px solid var(--accent)">
                        <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px">
                            <h3 style="margin:0;font-size:15px">"Rekap & Audit Cerdas SK (NARA AI + Rule Engine)"</h3>
                            <button type="button" class="seg-pill" on:click=move |_| set_show_audit.set(false)>"Tutup"</button>
                        </div>
                        <div class="qlw-kpi-strip">
                            <article class="qlw-kpi-card"><span class="qlw-kpi-label">"Dasar Hukum Usang"</span><strong class="qlw-kpi-value is-warn">{obs.len()}</strong></article>
                            <article class="qlw-kpi-card"><span class="qlw-kpi-label">"SK Tahunan Perlu Perpanjangan"</span><strong class="qlw-kpi-value is-warn">{ann.len()}</strong></article>
                        </div>
                    </section>
                }
            })}
        </div>
    }
}
