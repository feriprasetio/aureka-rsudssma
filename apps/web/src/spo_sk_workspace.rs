//! Tata Kelola & Regulasi Workspaces:
//! - Modul 2: Dokumen SPO Terkendali (A4 Aptos 12pt, repeating R0-R1 kop, client-side OOXML DOCX/PDF)
//! - Modul 3: Surat Keputusan (SK) Pemimpin BLUD (F4 Bookman Old Style, live preview, OOXML DOCX/PDF, atomic numbering)
use crate::connected_api::{api_post, num_field, parse_year_num, str_field, str_raw};
use crate::doc_generator::{
    build_sk_docx_bytes, build_spo_docx_bytes, download_csv, download_docx_bytes,
    extract_sk_from_docx, extract_spo_from_docx, extract_year_from_date, format_tanggal_id,
    normalize_sk_number_body, open_print_pdf, parse_nara_sk_draft, render_sk_preview_body_html,
    render_sk_print_document, render_spo_preview_body_html, render_spo_print_document,
    sk_number_dedup_key,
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

fn json_lines(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        Some(Value::String(s)) => s.trim().to_string(),
        _ => String::new(),
    }
}

fn json_csv_line(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        Some(Value::String(s)) => s.trim().to_string(),
        _ => String::new(),
    }
}

fn lampiran_rows_to_text(v: &Value) -> String {
    v.get("lampiran_rows")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|r| {
                    format!(
                        "{} | {}",
                        r["peran"].as_str().unwrap_or("").trim(),
                        r["nama"].as_str().unwrap_or("").trim()
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

fn sanitize_filename_token(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn find_sk_duplicate(
    rows: &[Value],
    edit_id: Option<&str>,
    target_year: i32,
    parsed_seq: Option<i32>,
    normalized_body: &str,
) -> Option<String> {
    let target_key = sk_number_dedup_key(normalized_body);
    if target_key.is_empty() || target_key.starts_with("xx/") {
        return None;
    }
    for row in rows {
        let rid = row["id"].as_str().unwrap_or("");
        if let Some(eid) = edit_id
            && !eid.is_empty()
            && rid == eid
        {
            continue;
        }
        let row_year = row["tahun"].as_i64().map(|y| y as i32).unwrap_or_else(|| {
            extract_year_from_date(row["tanggal_penetapan"].as_str().unwrap_or(""), target_year)
        });
        if row_year != target_year {
            continue;
        }
        let row_nomor = row["nomor_sk"].as_str().unwrap_or("");
        let row_seq = row["nomor_urut"].as_i64().map(|n| n as i32);
        let key_match = !row_nomor.is_empty() && sk_number_dedup_key(row_nomor) == target_key;
        let seq_match = matches!((parsed_seq, row_seq), (Some(a), Some(b)) if a == b);
        if key_match || seq_match {
            let tentang = row["tentang"].as_str().unwrap_or("—");
            return Some(format!(
                "Nomor SK {normalized_body} sudah terdaftar pada tahun {target_year} ({tentang}). Gunakan nomor lain."
            ));
        }
    }
    None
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
    let (modal_err, set_modal_err) = signal(Option::<String>::None);
    let (modal_notice, set_modal_notice) = signal(Option::<String>::None);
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
        let yr = parse_year_num(&selected_year.get_untracked());
        set_edit_id.set(None);
        set_create_rev.set(false);
        set_modal_err.set(None);
        set_modal_notice.set(None);
        set_f_source.set("AUREKA".to_string());
        set_f_kategori.set("PELAYANAN".to_string());
        set_f_nomor_urut.set(String::new());
        set_f_revisi.set("00".to_string());
        set_f_judul.set(String::new());
        set_f_unit.set("RSUD SSMA".to_string());
        set_f_terbit.set(format!("{yr}-01-05"));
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
                    set_modal_err.set(None);
                    set_modal_notice.set(Some(
                        "Teks SPO berhasil diekstrak dari file .docx di browser. Verifikasi lalu simpan.".to_string(),
                    ));
                    set_f_source.set("MANUAL".to_string());
                    set_f_judul.set(str_field(&parsed, "judul"));
                    set_f_pengertian.set(str_field(&parsed, "pengertian"));
                    set_f_tujuan.set(str_field(&parsed, "tujuan"));
                    set_f_kebijakan.set(str_field(&parsed, "kebijakan"));
                    set_f_prosedur.set(str_field(&parsed, "prosedur"));
                    set_f_unit_terkait.set(str_field(&parsed, "unit_terkait"));
                    set_show_modal.set(true);
                }
                Err(e) => set_err_msg.set(Some(e)),
            }
        });
    };

    let run_nara_generate = move |_| {
        let topic = nara_topic.get_untracked().trim().to_string();
        if topic.is_empty() {
            set_modal_err.set(Some(
                "Isi topik SPO terlebih dahulu sebelum menekan Generate NARA AI.".to_string(),
            ));
            return;
        }
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_nara_busy.set(true);
        set_modal_err.set(None);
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
                        set_modal_err.set(Some(
                            "NARA AI tidak mengembalikan draf. Silakan coba lagi.".to_string(),
                        ));
                    } else {
                        set_f_judul.set(topic);
                        set_f_prosedur.set(reply.trim().to_string());
                        set_modal_notice
                            .set(Some("Draf SPO berhasil disusun oleh NARA AI.".to_string()));
                    }
                }
                Err(e) => {
                    set_nara_busy.set(false);
                    set_modal_err.set(Some(format!("Gagal menghubungi NARA AI: {e}")));
                }
            }
        });
    };

    let save_spo = move |target_status: &'static str| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let yr = extract_year_from_date(
            &f_terbit.get_untracked(),
            parse_year_num(&selected_year.get_untracked()),
        );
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
        set_modal_err.set(None);
        spawn_local(async move {
            match api_post(&origin, &token, "/api/v1/gov/spo-v2/save", body).await {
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
                    set_modal_err.set(Some(e));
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
                                                            let (r_docx, dn1, dp1) = (r_docx.clone(), dn1.clone(), dp1.clone());
                                                            spawn_local(async move {
                                                                let bytes = build_spo_docx_bytes(&r_docx, &dn1, &dp1).await;
                                                                let tok = sanitize_filename_token(&str_field(&r_docx, "nomor_urut"), "RSUD-SSMA");
                                                                download_docx_bytes(&format!("SPO-{tok}.docx"), &bytes);
                                                            });
                                                        }>"Unduh DOCX"</button>
                                                        <button type="button" class="seg-pill" on:click=move |_| {
                                                            let html = render_spo_print_document(&r_pdf, &dn2, &dp2);
                                                            if !open_print_pdf(&html) {
                                                                set_err_msg.set(Some("Jendela cetak diblokir browser. Izinkan pop-up untuk mencetak PDF.".to_string()));
                                                            }
                                                        }>"Unduh PDF"</button>
                                                        <button type="button" class="seg-pill" on:click=move |_| {
                                                            set_edit_id.set(Some(str_raw(&r_rev, "id")));
                                                            set_create_rev.set(true);
                                                            set_modal_err.set(None);
                                                            set_modal_notice.set(None);
                                                            set_f_source.set(str_field(&r_rev, "source"));
                                                            set_f_judul.set(str_field(&r_rev, "judul"));
                                                            set_f_kategori.set(str_field(&r_rev, "kategori"));
                                                            set_f_unit.set(str_field(&r_rev, "unit_pemilik"));
                                                            set_f_revisi.set(str_field(&r_rev, "no_revisi"));
                                                            set_f_terbit.set(str_raw(&r_rev, "tanggal_terbit"));
                                                            set_f_pengertian.set(str_raw(&r_rev, "pengertian"));
                                                            set_f_tujuan.set(str_raw(&r_rev, "tujuan"));
                                                            set_f_kebijakan.set(str_raw(&r_rev, "kebijakan"));
                                                            set_f_prosedur.set(json_lines(&r_rev, "prosedur_steps"));
                                                            set_f_unit_terkait.set(json_csv_line(&r_rev, "unit_terkait"));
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
                let spo_live_doc = Memo::new(move |_| {
                    let yr = extract_year_from_date(&f_terbit.get(), parse_year_num(&selected_year.get()));
                    let seq_raw = f_nomor_urut.get();
                    let nomor_dokumen = if seq_raw.trim().is_empty() {
                        format!("XX / UPT RSUD-SSMA / SPO / {yr}")
                    } else {
                        format!("{:0>3} / UPT RSUD-SSMA / SPO / {yr}", seq_raw.trim())
                    };
                    json!({
                        "judul": f_judul.get(),
                        "nomor_dokumen": nomor_dokumen,
                        "no_revisi": f_revisi.get(),
                        "tanggal_terbit": f_terbit.get(),
                        "pengertian": f_pengertian.get(),
                        "tujuan": f_tujuan.get(),
                        "kebijakan": f_kebijakan.get(),
                        "prosedur_steps": f_prosedur.get().lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>(),
                        "unit_terkait": f_unit_terkait.get().split(',').map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>(),
                    })
                });
                let spo_dir = Memo::new(move |_| {
                    let p = payload.get();
                    let dn = p["director_profile"]["name"].as_str().unwrap_or("dr. Eva Nurfarihah, Sp.THT-KL, M.Kes").to_string();
                    let nip = p["director_profile"]["nip"].as_str().unwrap_or("197405272002122001").to_string();
                    (dn, nip)
                });
                let spo_preview_html = Memo::new(move |_| {
                    let (dn, nip) = spo_dir.get();
                    render_spo_preview_body_html(&spo_live_doc.get(), &dn, &nip)
                });

                view! {
                    <div class="doc-modal-backdrop" role="dialog" aria-modal="true">
                        <div class="doc-modal-shell">
                            <div class="doc-modal-header">
                                <h3 style="margin:0;font-size:16px">{move || if create_rev.get() { "Buat Revisi Dokumen SPO" } else { "Editor Dokumen SPO Terkendali" }}</h3>
                                <button type="button" class="seg-pill" on:click=move |_| set_show_modal.set(false)>"× Tutup"</button>
                            </div>
                            <div class="doc-modal-body">
                                <div class="doc-modal-editor">
                                    {move || modal_err.get().map(|e| view! { <div class="doc-modal-alert" role="alert">{e}</div> })}
                                    {move || modal_notice.get().map(|m| view! { <div class="doc-modal-notice">{m}</div> })}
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
                                        {move || (f_source.get() == "MANUAL").then(|| view! {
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
                                    <div class="doc-preview-header">
                                        <span class="doc-preview-title">"Pratinjau Dokumen Resmi · A4 (210×297mm) · Aptos 12pt"</span>
                                        <span class="doc-locked-badge">"Kop R0–R1 berulang di hal. 2+ · Logo RSUD SSMA"</span>
                                    </div>
                                    <div class="doc-preview-stage">
                                        <div class="doc-preview-paper spo-paper" inner_html=move || spo_preview_html.get()></div>
                                    </div>
                                </div>
                            </div>
                            <div class="doc-modal-footer">
                                <span style="font-size:12px;color:var(--muted)">"Penandatangan otomatis dari Profil RS · Zero Binary di Database"</span>
                                <div style="display:flex;gap:8px;flex-wrap:wrap">
                                    <button type="button" class="seg-pill" disabled=move || saving.get() on:click=move |_| save_spo("DRAFT")>"Simpan Draft"</button>
                                    <button type="button" class="seg-pill" on:click=move |_| {
                                        let (dn, nip) = spo_dir.get_untracked();
                                        let doc = spo_live_doc.get_untracked();
                                        let tok = sanitize_filename_token(&f_nomor_urut.get_untracked(), "RSUD-SSMA");
                                        spawn_local(async move {
                                            let bytes = build_spo_docx_bytes(&doc, &dn, &nip).await;
                                            download_docx_bytes(&format!("SPO-{tok}.docx"), &bytes);
                                        });
                                    }>"Unduh DOCX"</button>
                                    <button type="button" class="seg-pill" on:click=move |_| {
                                        let (dn, nip) = spo_dir.get_untracked();
                                        let html = render_spo_print_document(&spo_live_doc.get_untracked(), &dn, &nip);
                                        if !open_print_pdf(&html) {
                                            set_modal_err.set(Some("Jendela cetak diblokir browser. Izinkan pop-up untuk mencetak PDF.".to_string()));
                                        }
                                    }>"Unduh PDF"</button>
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
    let (modal_err, set_modal_err) = signal(Option::<String>::None);
    let (modal_notice, set_modal_notice) = signal(Option::<String>::None);
    let (local_tick, set_local_tick) = signal(0u32);

    let (kat_filter, set_kat_filter) = signal("ALL".to_string());
    let (jenis_filter, set_jenis_filter) = signal("ALL".to_string());
    let (src_filter, set_src_filter) = signal("ALL".to_string());
    let (status_filter, set_status_filter) = signal("ALL".to_string());
    let (search, set_search) = signal(String::new());

    let (show_modal, set_show_modal) = signal(false);
    let (edit_id, set_edit_id) = signal(Option::<String>::None);
    let (f_locked_nomor_sk, set_f_locked_nomor_sk) = signal(Option::<String>::None);
    let (f_source, set_f_source) = signal("AUREKA".to_string());
    let (f_kategori, set_f_kategori) = signal("MANAJEMEN".to_string());
    let (f_jenis, set_f_jenis) = signal("Kebijakan & Penetapan".to_string());
    let (f_nomor_manual, set_f_nomor_manual) = signal(String::new());
    let (f_tentang, set_f_tentang) = signal(String::new());
    let (f_penetapan, set_f_penetapan) = signal("2026-01-05".to_string());
    let (f_tahunan, set_f_tahunan) = signal(false);
    let (f_revokes_id, set_f_revokes_id) = signal(String::new());
    let (f_menimbang, set_f_menimbang) = signal(String::new());
    let (f_mengingat, set_f_mengingat) = signal(String::new());
    let (f_menetapkan, set_f_menetapkan) = signal(String::new());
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
        let yr = parse_year_num(&selected_year.get_untracked());
        set_edit_id.set(None);
        set_f_locked_nomor_sk.set(None);
        set_modal_err.set(None);
        set_modal_notice.set(None);
        set_f_source.set("AUREKA".to_string());
        set_f_kategori.set("MANAJEMEN".to_string());
        set_f_jenis.set("Kebijakan & Penetapan".to_string());
        set_f_nomor_manual.set(String::new());
        set_f_tentang.set(String::new());
        set_f_penetapan.set(format!("{yr}-01-05"));
        set_f_tahunan.set(false);
        set_f_revokes_id.set(String::new());
        set_f_menimbang.set(String::new());
        set_f_mengingat.set(PUSTAKA_DASAR_HUKUM[..4].join("\n"));
        set_f_menetapkan.set(String::new());
        set_f_diktum.set(String::new());
        set_f_has_lamp.set(false);
        set_f_lamp_judul.set("SUSUNAN TIM".to_string());
        set_f_lamp_text.set(String::new());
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
                    set_edit_id.set(None);
                    set_f_locked_nomor_sk.set(None);
                    set_modal_err.set(None);
                    set_modal_notice.set(Some(
                        "Teks SK berhasil diekstrak dari file .docx di browser. Verifikasi nomor lalu simpan.".to_string(),
                    ));
                    set_f_source.set("MANUAL".to_string());
                    set_f_tentang.set(str_field(&parsed, "tentang"));
                    set_f_menimbang.set(str_field(&parsed, "menimbang"));
                    set_f_mengingat.set(str_field(&parsed, "mengingat"));
                    set_f_menetapkan.set(String::new());
                    set_f_diktum.set(str_field(&parsed, "diktum"));
                    set_show_modal.set(true);
                }
                Err(e) => set_err_msg.set(Some(e)),
            }
        });
    };

    let run_nara_generate = move |_| {
        let topic = nara_topic.get_untracked().trim().to_string();
        if topic.is_empty() {
            set_modal_err.set(Some(
                "Isi topik SK terlebih dahulu sebelum menekan Generate NARA AI.".to_string(),
            ));
            return;
        }
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_nara_busy.set(true);
        set_modal_err.set(None);
        spawn_local(async move {
            let prompt = format!(
                "Susun draf Surat Keputusan Pemimpin BLUD UPT RSUD Sultan Syarif Mohamad Alkadrie tentang: {topic}. Sertakan bagian TENTANG:, MENIMBANG: (diawali bahwa...), MENGINGAT: (regulasi terbaru UU 17/2023), MEMUTUSKAN:, KESATU:, KEDUA:, KETIGA:."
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
                        set_modal_err.set(Some(
                            "NARA AI tidak mengembalikan draf. Silakan coba lagi.".to_string(),
                        ));
                    } else {
                        let parsed = parse_nara_sk_draft(&topic, reply);
                        let t_str = parsed["tentang"].as_str().unwrap_or("").trim();
                        if !t_str.is_empty() {
                            set_f_tentang.set(t_str.to_string());
                        } else {
                            set_f_tentang.set(topic.to_uppercase());
                        }
                        let m1 = json_lines(&parsed, "menimbang");
                        if !m1.is_empty() {
                            set_f_menimbang.set(m1);
                        }
                        let m2 = json_lines(&parsed, "mengingat");
                        if !m2.is_empty() {
                            set_f_mengingat.set(m2);
                        }
                        let dk = json_lines(&parsed, "diktum");
                        if !dk.is_empty() {
                            set_f_diktum.set(dk);
                        }
                        set_modal_notice.set(Some(
                            "Draf SK BLUD berhasil disusun oleh NARA AI dan langsung tampil di pratinjau.".to_string(),
                        ));
                    }
                }
                Err(e) => {
                    set_nara_busy.set(false);
                    set_modal_err.set(Some(format!("Gagal menghubungi NARA AI: {e}")));
                }
            }
        });
    };

    let save_sk = move |target_status: &'static str| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let tgl = f_penetapan.get_untracked();
        let yr = extract_year_from_date(&tgl, parse_year_num(&selected_year.get_untracked()));
        let src = f_source.get_untracked();
        let raw_manual = f_nomor_manual.get_untracked();
        let locked = f_locked_nomor_sk.get_untracked();
        let current_edit = edit_id.get_untracked();

        let (parsed_seq, normalized_body) =
            normalize_sk_number_body(&src, &raw_manual, locked.as_deref(), yr);

        if src == "MANUAL" {
            if raw_manual.trim().is_empty() {
                set_modal_err.set(Some(
                    "Nomor SK Eksisting wajib diisi pada mode Catat Manual.".to_string(),
                ));
                return;
            }
            let existing = payload.get_untracked()["rows"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            if let Some(dup_msg) = find_sk_duplicate(
                &existing,
                current_edit.as_deref(),
                yr,
                parsed_seq,
                &normalized_body,
            ) {
                set_modal_err.set(Some(dup_msg));
                return;
            }
        }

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
            "id": current_edit,
            "tahun": yr,
            "source": src,
            "kategori": f_kategori.get_untracked(),
            "jenis_sk": f_jenis.get_untracked(),
            "nomor_manual": if src == "MANUAL" { normalized_body } else { String::new() },
            "nomor_urut": parsed_seq,
            "tentang": f_tentang.get_untracked(),
            "tanggal_penetapan": tgl,
            "berlaku_tahunan": f_tahunan.get_untracked(),
            "revokes_sk_id": f_revokes_id.get_untracked(),
            "menimbang": menimbang,
            "mengingat": mengingat,
            "menetapkan": f_menetapkan.get_untracked(),
            "diktum": diktum,
            "has_lampiran": f_has_lamp.get_untracked(),
            "lampiran_judul": f_lamp_judul.get_untracked(),
            "lampiran_rows": lamp_rows,
            "status": target_status
        });

        set_saving.set(true);
        set_modal_err.set(None);
        set_modal_notice.set(None);
        spawn_local(async move {
            match api_post(&origin, &token, "/api/v1/gov/sk-v2/save", body).await {
                Ok(v) => {
                    set_saving.set(false);
                    let saved_id = str_raw(&v, "id");
                    if !saved_id.is_empty() {
                        set_edit_id.set(Some(saved_id));
                    }
                    let saved_nomor = str_field(&v, "nomor_sk");
                    if target_status == "BERLAKU" || src == "MANUAL" {
                        set_f_locked_nomor_sk.set(Some(saved_nomor.clone()));
                        if src == "MANUAL" {
                            set_f_nomor_manual.set(saved_nomor.clone());
                        }
                    }
                    let casc = num_field(&v, "cascaded_spo_count");
                    let msg = if target_status == "DRAFT" && src == "AUREKA" {
                        format!(
                            "Draft SK tersimpan ({saved_nomor}). Nomor urut final belum dikonsumsi."
                        )
                    } else if casc > 0 {
                        format!(
                            "SK terbit dengan nomor resmi {saved_nomor}. {casc} SPO terkait otomatis ditandai Perlu Revisi."
                        )
                    } else {
                        format!(
                            "SK tersimpan dengan nomor resmi {saved_nomor}. Pratinjau & ekspor sudah memakai nomor terkunci."
                        )
                    };
                    set_modal_notice.set(Some(msg.clone()));
                    set_notice.set(Some(msg));
                    set_local_tick.update(|t| *t += 1);
                }
                Err(e) => {
                    set_saving.set(false);
                    set_modal_err.set(Some(e));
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
                let dir_raw = val["director_profile"]["name"]
                    .as_str()
                    .or_else(|| val["director_profile"]["name_plain"].as_str())
                    .unwrap_or("EVA NURFARIHAH")
                    .to_string();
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
                                            let r_edit = r.clone();
                                            let r_docx = r.clone();
                                            let r_pdf = r.clone();
                                            let sk_id = str_raw(&r, "id");
                                            let dp1 = dir_raw.clone();
                                            let dp2 = dir_raw.clone();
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
                                                            let id = str_raw(&r_edit, "id");
                                                            let src = str_field(&r_edit, "source");
                                                            let nomor = str_raw(&r_edit, "nomor_sk");
                                                            let is_draft_xx = nomor.trim().to_ascii_uppercase().starts_with("XX");
                                                            set_edit_id.set(if id.is_empty() { None } else { Some(id) });
                                                            set_f_source.set(if src == "MANUAL" { "MANUAL".to_string() } else { "AUREKA".to_string() });
                                                            set_f_locked_nomor_sk.set(if is_draft_xx || nomor.is_empty() { None } else { Some(nomor.clone()) });
                                                            set_f_nomor_manual.set(if src == "MANUAL" { nomor } else { String::new() });
                                                            set_f_kategori.set(str_field(&r_edit, "kategori"));
                                                            set_f_jenis.set(str_field(&r_edit, "jenis_sk"));
                                                            set_f_tentang.set(str_raw(&r_edit, "tentang"));
                                                            set_f_penetapan.set(str_raw(&r_edit, "tanggal_penetapan"));
                                                            set_f_tahunan.set(r_edit["berlaku_tahunan"].as_bool().unwrap_or(false));
                                                            set_f_revokes_id.set(str_raw(&r_edit, "revokes_sk_id"));
                                                            set_f_menimbang.set(json_lines(&r_edit, "menimbang"));
                                                            set_f_mengingat.set(json_lines(&r_edit, "mengingat"));
                                                            set_f_menetapkan.set(str_raw(&r_edit, "menetapkan"));
                                                            set_f_diktum.set(json_lines(&r_edit, "diktum"));
                                                            set_f_has_lamp.set(r_edit["has_lampiran"].as_bool().unwrap_or(false));
                                                            let lj = str_raw(&r_edit, "lampiran_judul");
                                                            set_f_lamp_judul.set(if lj.is_empty() { "SUSUNAN TIM".to_string() } else { lj });
                                                            set_f_lamp_text.set(lampiran_rows_to_text(&r_edit));
                                                            set_modal_err.set(None);
                                                            set_modal_notice.set(None);
                                                            set_show_modal.set(true);
                                                        }>"Edit"</button>
                                                        <button type="button" class="seg-pill" on:click=move |_| {
                                                            let (r_docx, dp1) = (r_docx.clone(), dp1.clone());
                                                            spawn_local(async move {
                                                                let bytes = build_sk_docx_bytes(&r_docx, &dp1).await;
                                                                let tok = sanitize_filename_token(&str_field(&r_docx, "nomor_urut"), "DRAFT");
                                                                download_docx_bytes(&format!("SK-{tok}.docx"), &bytes);
                                                            });
                                                        }>"Unduh DOCX"</button>
                                                        <button type="button" class="seg-pill" on:click=move |_| {
                                                            let html = render_sk_print_document(&r_pdf, &dp2);
                                                            if !open_print_pdf(&html) {
                                                                set_err_msg.set(Some("Jendela cetak diblokir browser. Izinkan pop-up untuk mencetak PDF.".to_string()));
                                                            }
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
                let penetapan_year = Memo::new(move |_| {
                    extract_year_from_date(&f_penetapan.get(), parse_year_num(&selected_year.get()))
                });
                let resolved_number = Memo::new(move |_| {
                    normalize_sk_number_body(
                        &f_source.get(),
                        &f_nomor_manual.get(),
                        f_locked_nomor_sk.get().as_deref(),
                        penetapan_year.get(),
                    )
                });
                let duplicate_warning = Memo::new(move |_| {
                    if f_source.get() != "MANUAL" {
                        return None;
                    }
                    let raw = f_nomor_manual.get();
                    if raw.trim().is_empty() {
                        return None;
                    }
                    let (parsed_seq, normalized_body) = resolved_number.get();
                    let yr = penetapan_year.get();
                    let eid = edit_id.get();
                    let rows = payload.get()["rows"].as_array().cloned().unwrap_or_default();
                    find_sk_duplicate(&rows, eid.as_deref(), yr, parsed_seq, &normalized_body)
                });
                let live_doc = Memo::new(move |_| {
                    let (_, nomor_body) = resolved_number.get();
                    let lamp_rows: Vec<Value> = f_lamp_text
                        .get()
                        .lines()
                        .filter_map(|l| {
                            let mut p = l.splitn(2, '|');
                            let peran = p.next()?.trim();
                            let nama = p.next().unwrap_or("").trim();
                            if peran.is_empty() && nama.is_empty() {
                                None
                            } else {
                                Some(json!({ "peran": peran, "nama": nama }))
                            }
                        })
                        .collect();
                    json!({
                        "source": f_source.get(),
                        "tahun": penetapan_year.get(),
                        "nomor_sk": nomor_body,
                        "nomor_manual": f_nomor_manual.get(),
                        "tentang": f_tentang.get(),
                        "tanggal_penetapan": f_penetapan.get(),
                        "menimbang": f_menimbang.get().lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>(),
                        "mengingat": f_mengingat.get().lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>(),
                        "menetapkan": f_menetapkan.get(),
                        "diktum": f_diktum.get().lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>(),
                        "has_lampiran": f_has_lamp.get(),
                        "lampiran_judul": f_lamp_judul.get(),
                        "lampiran_rows": lamp_rows,
                    })
                });
                let dir_raw_memo = Memo::new(move |_| {
                    let p = payload.get();
                    p["director_profile"]["name"]
                        .as_str()
                        .or_else(|| p["director_profile"]["name_plain"].as_str())
                        .unwrap_or("EVA NURFARIHAH")
                        .to_string()
                });
                let preview_body_html = Memo::new(move |_| {
                    render_sk_preview_body_html(&live_doc.get(), &dir_raw_memo.get())
                });

                view! {
                    <div class="doc-modal-backdrop" role="dialog" aria-modal="true">
                        <div class="doc-modal-shell">
                            <div class="doc-modal-header">
                                <h3 style="margin:0;font-size:16px">"Editor Surat Keputusan (SK) Pemimpin BLUD"</h3>
                                <button type="button" class="seg-pill" on:click=move |_| set_show_modal.set(false)>"× Tutup"</button>
                            </div>
                            <div class="doc-modal-body">
                                <div class="doc-modal-editor">
                                    {move || modal_err.get().map(|e| view! { <div class="doc-modal-alert" role="alert">{e}</div> })}
                                    {move || modal_notice.get().map(|m| view! { <div class="doc-modal-notice">{m}</div> })}
                                    <div class="form-field-group">
                                        <label class="form-label">"Mode Penomoran"</label>
                                        <div class="btn-group">
                                            <button type="button" class=move || if f_source.get() == "AUREKA" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| {
                                                set_modal_err.set(None);
                                                set_f_source.set("AUREKA".to_string());
                                            }>"Terbitan AUREKA (Nomor Otomatis)"</button>
                                            <button type="button" class=move || if f_source.get() == "MANUAL" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| {
                                                set_modal_err.set(None);
                                                set_f_source.set("MANUAL".to_string());
                                            }>"Catat Manual (Nomor Eksisting)"</button>
                                        </div>
                                    </div>
                                    {move || (f_source.get() == "MANUAL").then(|| view! {
                                        <div class="form-field-group">
                                            <label class="form-label">"Nomor SK Eksisting"</label>
                                            <input
                                                type="text"
                                                class="qlw-search-input"
                                                placeholder="Contoh: 15 / UPT RSUD-SSMA / TAHUN 2026"
                                                prop:value=move || f_nomor_manual.get()
                                                on:input=move |ev| {
                                                    set_modal_err.set(None);
                                                    set_f_nomor_manual.set(event_target_value(&ev));
                                                }
                                            />
                                            <span class="form-helper">{move || format!("Pratinjau: NOMOR {}", resolved_number.get().1)}</span>
                                            {move || duplicate_warning.get().map(|w| view! {
                                                <div class="doc-modal-alert" role="alert">{w}</div>
                                            })}
                                        </div>
                                    })}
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
                                                <option value="MANAJEMEN" selected=move || f_kategori.get() == "MANAJEMEN">"SK Manajemen"</option>
                                                <option value="PELAYANAN" selected=move || f_kategori.get() == "PELAYANAN">"SK Pelayanan"</option>
                                            </select>
                                        </div>
                                        <div class="form-field-group">
                                            <label class="form-label">"Jenis SK"</label>
                                            <select class="qlw-select" on:change=move |ev| set_f_jenis.set(event_target_value(&ev))>
                                                <option value="Kebijakan & Penetapan" selected=move || f_jenis.get() == "Kebijakan & Penetapan">"Kebijakan & Penetapan"</option>
                                                <option value="Tim & Komite" selected=move || f_jenis.get() == "Tim & Komite">"Tim & Komite"</option>
                                                <option value="Penugasan & Operasional" selected=move || f_jenis.get() == "Penugasan & Operasional">"Penugasan & Operasional"</option>
                                            </select>
                                        </div>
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
                                        <label class="form-label">"Menetapkan (Opsional)"</label>
                                        <span class="form-helper">"Kosongkan untuk kalimat baku otomatis sesuai judul SK"</span>
                                        <textarea rows="2" class="qlw-search-input" prop:value=move || f_menetapkan.get() on:input=move |ev| set_f_menetapkan.set(event_target_value(&ev))></textarea>
                                    </div>
                                    <div class="form-field-group">
                                        <label class="form-label">"Diktum (MEMUTUSKAN:)"</label>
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
                                    <div class="doc-preview-header">
                                        <span class="doc-preview-title">"Pratinjau Dokumen Resmi · F4 (215×330mm) · Bookman Old Style"</span>
                                        {move || {
                                            if let Some(_w) = duplicate_warning.get() {
                                                view! { <span class="doc-warn-badge">"Nomor duplikat terdeteksi"</span> }.into_any()
                                            } else if f_source.get() == "AUREKA" && f_locked_nomor_sk.get().is_some() {
                                                let num = resolved_number.get().1;
                                                view! { <span class="doc-locked-badge">{format!("Nomor Resmi Terkunci · NOMOR {num}")}</span> }.into_any()
                                            } else if f_source.get() == "AUREKA" {
                                                view! { <span class="doc-draft-badge">"Draft · Nomor urut final diterbitkan otomatis saat klik Simpan & Terbitkan"</span> }.into_any()
                                            } else {
                                                let num = resolved_number.get().1;
                                                view! { <span class="doc-locked-badge">{format!("Mode Manual · NOMOR {num}")}</span> }.into_any()
                                            }
                                        }}
                                    </div>
                                    <div class="doc-preview-stage">
                                        <div class="doc-preview-paper sk-paper" inner_html=move || preview_body_html.get()></div>
                                    </div>
                                </div>
                            </div>
                            <div class="doc-modal-footer">
                                <span style="font-size:12px;color:var(--muted)">"Penandatangan otomatis tanpa gelar/NIP (Perwali Tata Naskah Dinas) · Zero Binary di Database"</span>
                                <div style="display:flex;gap:8px;flex-wrap:wrap">
                                    <button type="button" class="seg-pill" disabled=move || saving.get() on:click=move |_| save_sk("DRAFT")>"Simpan Draft"</button>
                                    <button type="button" class="seg-pill" on:click=move |_| {
                                        let doc = live_doc.get_untracked();
                                        let dir = dir_raw_memo.get_untracked();
                                        let tok = resolved_number
                                            .get_untracked()
                                            .0
                                            .map(|n| format!("{n:02}"))
                                            .unwrap_or_else(|| "DRAFT".to_string());
                                        spawn_local(async move {
                                            let bytes = build_sk_docx_bytes(&doc, &dir).await;
                                            download_docx_bytes(&format!("SK-{tok}.docx"), &bytes);
                                        });
                                    }>"Unduh DOCX"</button>
                                    <button type="button" class="seg-pill" on:click=move |_| {
                                        let html = render_sk_print_document(&live_doc.get_untracked(), &dir_raw_memo.get_untracked());
                                        if !open_print_pdf(&html) {
                                            set_modal_err.set(Some("Jendela cetak diblokir browser. Izinkan pop-up untuk mencetak PDF.".to_string()));
                                        }
                                    }>"Unduh PDF"</button>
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
