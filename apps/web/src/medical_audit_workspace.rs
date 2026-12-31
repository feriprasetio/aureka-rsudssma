#![forbid(unsafe_code)]

use crate::connected_api::{api_post, parse_year_num, resolve_room_id};
use aureka_engine::medical_audit::{
    CriterionInput, MedicalAuditSummary, ReasonCount, ReportingWindow, TopicAggregate,
    aggregate_medical_audit, build_nara_structured_brief,
};
use aureka_engine::medical_audit_xlsx::{
    TopicReviewText, build_kemenkes_audit_xlsx, xlsx_filename,
};
use js_sys::{Array, Uint8Array};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use web_sys::wasm_bindgen::JsCast;

#[derive(Debug, Clone, Default)]
struct SavedReview {
    analysis_text: String,
    recommendation_text: String,
    kemenkes_feedback_text: String,
    review_status: String,
    nara_source_hash: Option<String>,
    generated_by_nara_at: Option<String>,
    updated_at: Option<String>,
}

#[derive(Debug, Clone)]
struct DrawerRequest {
    indicator_id: String,
    criterion_code: String,
    criterion_title: String,
    bucket: String,
}

fn trigger_xlsx_download(filename: &str, bytes: &[u8]) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else {
        return;
    };
    let arr = Uint8Array::from(bytes);
    let parts = Array::new();
    parts.push(&arr.buffer());
    let Ok(blob) = web_sys::Blob::new_with_u8_array_sequence(&parts) else {
        return;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return;
    };
    if let Ok(el) = doc.create_element("a")
        && let Ok(anchor) = el.dyn_into::<web_sys::HtmlAnchorElement>()
    {
        anchor.set_href(&url);
        anchor.set_download(filename);
        anchor.click();
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

fn parse_criteria_from_json(val: &Value) -> Vec<CriterionInput> {
    val["criteria"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|row| {
                    let parse_reasons = |key: &str| -> Vec<ReasonCount> {
                        row[key]
                            .as_array()
                            .map(|items| {
                                items
                                    .iter()
                                    .map(|r| ReasonCount {
                                        reason: r["reason"].as_str().unwrap_or("").to_string(),
                                        count: r["count"].as_u64().unwrap_or(0),
                                    })
                                    .collect()
                            })
                            .unwrap_or_default()
                    };
                    CriterionInput {
                        indicator_id: row["indicator_id"].as_str().unwrap_or("").to_string(),
                        code: row["code"].as_str().unwrap_or("").to_string(),
                        title: row["title"].as_str().unwrap_or("").to_string(),
                        indicator_type: row["indicator_type"].as_str().unwrap_or("").to_string(),
                        unit_name: row["unit_name"].as_str().unwrap_or("").to_string(),
                        code1: row["code1"].as_u64().unwrap_or(0),
                        code2: row["code2"].as_u64().unwrap_or(0),
                        code3: row["code3"].as_u64().unwrap_or(0),
                        uncoded: row["uncoded"].as_u64().unwrap_or(0),
                        pending: row["pending"].as_u64().unwrap_or(0),
                        last_data_date: row["last_data_date"].as_str().map(ToOwned::to_owned),
                        code2_reasons: parse_reasons("code2_reasons"),
                        code3_reasons: parse_reasons("code3_reasons"),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_reviews_from_json(val: &Value) -> BTreeMap<String, SavedReview> {
    let mut map = BTreeMap::new();
    if let Some(arr) = val["reviews"].as_array() {
        for row in arr {
            let tid = row["topic_id"].as_str().unwrap_or("").to_string();
            if tid.is_empty() {
                continue;
            }
            map.insert(
                tid,
                SavedReview {
                    analysis_text: row["analysis_text"].as_str().unwrap_or("").to_string(),
                    recommendation_text: row["recommendation_text"]
                        .as_str()
                        .unwrap_or("")
                        .to_string(),
                    kemenkes_feedback_text: row["kemenkes_feedback_text"]
                        .as_str()
                        .unwrap_or("")
                        .to_string(),
                    review_status: row["review_status"].as_str().unwrap_or("draft").to_string(),
                    nara_source_hash: row["nara_source_hash"].as_str().map(ToOwned::to_owned),
                    generated_by_nara_at: row["generated_by_nara_at"]
                        .as_str()
                        .map(ToOwned::to_owned),
                    updated_at: row["updated_at"].as_str().map(ToOwned::to_owned),
                },
            );
        }
    }
    map
}

fn parse_nara_sections(reply: &str) -> (String, String) {
    let upper = reply.to_ascii_uppercase();
    if let Some(rec_idx) = upper.find("REKOMENDASI:") {
        let before = reply[..rec_idx].trim();
        let analysis = before
            .strip_prefix("ANALISIS:")
            .or_else(|| before.strip_prefix("Analisis:"))
            .unwrap_or(before)
            .trim()
            .to_string();
        let rec = reply[rec_idx + "REKOMENDASI:".len()..].trim().to_string();
        (analysis, rec)
    } else {
        (reply.trim().to_string(), String::new())
    }
}

fn review_status_label(status: &str) -> &'static str {
    match status {
        "draft" => "DRAFT",
        "reviewed_pmkp" => "VALIDASI_PMKP",
        "final_ready" => "FINAL_SIAP_LAPOR",
        "submitted_kemenkes" => "SUDAH_DILAPORKAN",
        _ => "BELUM_DIISI",
    }
}

#[component]
pub fn MedicalAuditRedesignWorkspace(
    api_origin: String,
    auth_token: String,
    rooms: Signal<Vec<(i64, String)>>,
    is_superadmin: bool,
    default_room_id: Option<i64>,
    selected_year: ReadSignal<String>,
    selected_unit: ReadSignal<String>,
    refresh_tick: ReadSignal<u64>,
) -> impl IntoView {
    let (window_mode, set_window_mode) = signal(ReportingWindow::KemenkesJanNov);
    let (include_ready, set_include_ready) = signal(false);
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (notice_msg, set_notice_msg) = signal(Option::<String>::None);
    let (local_tick, set_local_tick) = signal(0u64);

    let (summary, set_summary) = signal(aggregate_medical_audit(
        2026,
        ReportingWindow::KemenkesJanNov,
        &[],
    ));
    let (reviews_map, set_reviews_map) = signal(BTreeMap::<String, SavedReview>::new());

    // View mode: None = Level 1 (9 topics), Some("monitor") = Validation Monitor, Some(topic_id) = Level 2
    let (active_view, set_active_view) = signal(Option::<String>::None);
    let (show_info_modal, set_show_info_modal) = signal(false);
    let (search_query, set_search_query) = signal(String::new());
    let (validation_filter, set_validation_filter) = signal("ALL".to_string());

    // Level 2 editor signals
    let (edit_analysis, set_edit_analysis) = signal(String::new());
    let (edit_recommendation, set_edit_recommendation) = signal(String::new());
    let (edit_feedback, set_edit_feedback) = signal(String::new());
    let (edit_status, set_edit_status) = signal("draft".to_string());
    let (saving_review, set_saving_review) = signal(false);
    let (generating_nara, set_generating_nara) = signal(false);

    // Level 3 Case Investigation Drawer
    let (drawer_req, set_drawer_req) = signal(Option::<DrawerRequest>::None);
    let (drawer_loading, set_drawer_loading) = signal(false);
    let (drawer_rows, set_drawer_rows) = signal(Vec::<Value>::new());
    let (drawer_total, set_drawer_total) = signal(0u64);
    let (drawer_page, set_drawer_page) = signal(1u32);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let yr = parse_year_num(&selected_year.get());
        let unit = selected_unit.get();
        let rm_list = rooms.get();
        let room_id = resolve_room_id(&rm_list, &unit, is_superadmin, default_room_id);
        let win = window_mode.get();
        let inc_ready = include_ready.get();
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
                "/api/v1/clinical/medical-audit/summary",
                json!({
                    "profile_year": yr,
                    "reporting_window": win.as_str(),
                    "include_ready": inc_ready,
                    "room_id": room_id
                }),
            )
            .await
            {
                Ok(val) => {
                    let criteria = parse_criteria_from_json(&val);
                    let agg = aggregate_medical_audit(yr, win, &criteria);
                    let rev_map = parse_reviews_from_json(&val);
                    set_summary.set(agg);
                    set_reviews_map.set(rev_map);
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    let open_topic = move |topic_id: String| {
        let rev = reviews_map
            .get_untracked()
            .get(&topic_id)
            .cloned()
            .unwrap_or_default();
        set_edit_analysis.set(rev.analysis_text);
        set_edit_recommendation.set(rev.recommendation_text);
        set_edit_feedback.set(rev.kemenkes_feedback_text);
        set_edit_status.set(if rev.review_status.is_empty() {
            "draft".to_string()
        } else {
            rev.review_status
        });
        set_notice_msg.set(None);
        set_active_view.set(Some(topic_id));
    };

    let load_drawer_cases = move |req: DrawerRequest, page: u32| {
        let yr = parse_year_num(&selected_year.get_untracked());
        let win = window_mode.get_untracked();
        let inc_ready = include_ready.get_untracked();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_drawer_req.set(Some(req.clone()));
        set_drawer_page.set(page);
        set_drawer_loading.set(true);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/clinical/medical-audit/cases",
                json!({
                    "profile_year": yr,
                    "reporting_window": win.as_str(),
                    "include_ready": inc_ready,
                    "indicator_id": req.indicator_id,
                    "bucket": req.bucket,
                    "page": page,
                    "page_size": 20
                }),
            )
            .await
            {
                Ok(val) => {
                    set_drawer_rows.set(val["rows"].as_array().cloned().unwrap_or_default());
                    set_drawer_total.set(val["total"].as_u64().unwrap_or(0));
                    set_drawer_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_drawer_loading.set(false);
                }
            }
        });
    };

    let export_xlsx = move |_| {
        let sum = summary.get_untracked();
        let rev_map = reviews_map.get_untracked();
        let mut xlsx_reviews = BTreeMap::new();
        for (k, v) in rev_map {
            xlsx_reviews.insert(
                k,
                TopicReviewText {
                    analysis_text: v.analysis_text,
                    recommendation_text: v.recommendation_text,
                    kemenkes_feedback_text: v.kemenkes_feedback_text,
                    review_status: v.review_status,
                },
            );
        }
        let bytes = build_kemenkes_audit_xlsx(&sum, &xlsx_reviews);
        let fname = xlsx_filename(sum.year, sum.reporting_window);
        trigger_xlsx_download(&fname, &bytes);
        set_notice_msg.set(Some(format!("Berhasil mengunduh {fname} (11 sheet).")));
    };

    let total_guardrails = move || {
        summary
            .get()
            .topics
            .iter()
            .map(|t| t.guardrails.len())
            .sum::<usize>()
    };

    let final_reviews_count = move || {
        reviews_map
            .get()
            .values()
            .filter(|r| {
                matches!(
                    r.review_status.as_str(),
                    "final_ready" | "submitted_kemenkes"
                )
            })
            .count()
    };

    view! {
        <div class="qlw-root">
            // Top Control Bar
            <div class="card" style="padding:12px 16px;display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:10px">
                <div style="display:flex;flex-wrap:wrap;gap:6px;align-items:center">
                    <button
                        type="button"
                        class=move || if window_mode.get() == ReportingWindow::KemenkesJanNov { "seg-pill is-active" } else { "seg-pill" }
                        on:click=move |_| set_window_mode.set(ReportingWindow::KemenkesJanNov)
                    >
                        "Pelaporan Kemenkes (1 Jan – 30 Nov)"
                    </button>
                    <button
                        type="button"
                        class=move || if window_mode.get() == ReportingWindow::InternalJanDes { "seg-pill is-active" } else { "seg-pill" }
                        on:click=move |_| set_window_mode.set(ReportingWindow::InternalJanDes)
                    >
                        "Laporan Tahunan RS (1 Jan – 31 Des)"
                    </button>
                </div>

                <div style="display:flex;flex-wrap:wrap;gap:8px;align-items:center">
                    <label style="display:inline-flex;align-items:center;gap:6px;font-size:12px;cursor:pointer">
                        <input
                            type="checkbox"
                            prop:checked=move || include_ready.get()
                            on:change=move |ev| set_include_ready.set(event_target_checked(&ev))
                        />
                        <span>"Sertakan data Ready (Pratinjau)"</span>
                    </label>
                    <button
                        type="button"
                        class="qlw-btn qlw-btn-outline"
                        on:click=move |_| set_active_view.set(Some("monitor".to_string()))
                    >
                        {move || format!("Monitor Validasi ({})", total_guardrails())}
                    </button>
                    <button
                        type="button"
                        class="qlw-btn qlw-btn-outline"
                        on:click=move |_| set_show_info_modal.set(true)
                    >
                        "50 Kriteria · 5 Non-Audit Dikecualikan"
                    </button>
                    <button
                        type="button"
                        class="qlw-btn qlw-btn-primary"
                        on:click=export_xlsx
                    >
                        "Export Rekap Kemenkes"
                    </button>
                </div>
            </div>

            {move || include_ready.get().then(|| view! {
                <div class="card" style="padding:10px 14px;border-left:3px solid #d97706;background:#fffbeb;font-size:12.5px">
                    <strong>"Mode Pratinjau Aktif: "</strong>
                    <span>"Data berstatus Ready ikut dihitung dalam agregasi. Matikan opsi ini sebelum export final ke Kemenkes."</span>
                </div>
            })}

            // Header Card
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">"Audit Medis (Auto-pull 50 Kriteria · 9 Topik Kemenkes)"</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || {
                                let s = summary.get();
                                format!("Data Aktif · Sumber: Indikator Mutu (Code 1 / Code 2 / Code 3) · {} s.d. {}", s.cutoff_start, s.cutoff_end)
                            }}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    {move || active_view.get().is_some().then(|| view! {
                        <button
                            type="button"
                            class="qlw-btn qlw-btn-outline"
                            on:click=move |_| set_active_view.set(None)
                        >
                            "Kembali ke Ringkasan 9 Topik"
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

            // 4-Column Metric Strip
            <section class="qlw-kpi-strip">
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Total Sampel Teragregasi"</span>
                    <strong class="qlw-kpi-value">{move || summary.get().total_max_sample}</strong>
                    <span class="qlw-kpi-sub">"SUM Maks N lintas 9 topik"</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Rata-rata Kesesuaian"</span>
                    <strong class="qlw-kpi-value is-ok">{move || format!("{:.1}%", summary.get().overall_avg_kesesuaian)}</strong>
                    <span class="qlw-kpi-sub">{move || format!("Ketidaksesuaian {:.1}%", summary.get().overall_avg_ketidaksesuaian)}</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Validasi Data"</span>
                    <strong class="qlw-kpi-value">{move || format!("{} Perlu Cek", summary.get().count_perlu_cek)}</strong>
                    <span class="qlw-kpi-sub">{move || {
                        let s = summary.get();
                        format!("{} Tertinggal · {} Lengkap", s.count_tertinggal, s.count_lengkap)
                    }}</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Telaah NARA AI & PMKP"</span>
                    <strong class="qlw-kpi-value is-ok">{move || format!("{} / 9 Final", final_reviews_count())}</strong>
                    <span class="qlw-kpi-sub">"Tersimpan permanen per periode"</span>
                </article>
            </section>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice_msg.get().map(|m| view! { <div class="chip success">{m}</div> })}

            // Info Modal: 50 Kriteria & 5 Non-Audit Excluded
            {move || show_info_modal.get().then(|| view! {
                <section class="card" style="padding:16px;border:1px solid #15803d">
                    <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px">
                        <h3 style="margin:0;font-size:14px">"Filter Ketat Audit Medis: 50 Kriteria (9 Topik Resmi)"</h3>
                        <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_show_info_modal.set(false)>"Tutup"</button>
                    </div>
                    <p style="font-size:12.5px;margin:0 0 8px">
                        "Hanya indikator aktif berkategori IMP-Unit Audit Medis yang ditarik. 5 indikator non-Audit Medis berikut dikecualikan agar tidak mencemari agregasi Kemenkes:"
                    </p>
                    <ul style="margin:0;padding-left:18px;font-size:12.5px">
                        <li>"6.5 — IGD (IMP-Unit Audit OPPE)"</li>
                        <li>"7.1 — Instalasi Gizi (IMP-Unit Audit OPPE)"</li>
                        <li>"25.13 — Rawat Inap Penyakit Dalam (INM Clinical Pathway)"</li>
                        <li>"28.1 — SPI (IMP-RS Perbaikan Sistem Temuan Audit)"</li>
                        <li>"37.9 — Verlos Kamer (INM SC Emergency)"</li>
                    </ul>
                </section>
            })}

            // Main Body: Level 1 / Monitor Validasi / Level 2
            {move || {
                if loading.get() {
                    return view! {
                        <section class="card" style="padding:24px;text-align:center">
                            <p>"Memuat agregasi 50 kriteria Audit Medis..."</p>
                        </section>
                    }.into_any();
                }

                let view_state = active_view.get();
                let sum: MedicalAuditSummary = summary.get();
                let rev_map = reviews_map.get();

                match view_state.as_deref() {
                    Some("monitor") => {
                        view! {
                            <section class="card" style="padding:16px">
                                <h3 style="margin:0 0 12px;font-size:15px">"Monitor Validasi Otomatis (5 Guardrails Pre-Submit)"</h3>
                                {sum.topics.into_iter().map(|t| {
                                    let tid = t.topic_id.clone();
                                    let has_g = !t.guardrails.is_empty();
                                    view! {
                                        <div style="border-top:1px solid #e5e7eb;padding:10px 0;display:flex;justify-content:space-between;align-items:flex-start;gap:12px">
                                            <div>
                                                <strong>{t.topic_name}</strong>
                                                <span style="margin-left:8px;font-size:12px;color:#64748b">{t.unit_name}</span>
                                                {if has_g {
                                                    view! {
                                                        <ul style="margin:6px 0 0;padding-left:18px;font-size:12.5px">
                                                            {t.guardrails.into_iter().map(|g| view! {
                                                                <li><strong>{g.title}</strong>{format!(": {}", g.detail)}</li>
                                                            }).collect_view()}
                                                        </ul>
                                                    }.into_any()
                                                } else {
                                                    view! { <div style="font-size:12px;color:#15803d;margin-top:4px">"Semua 5 guardrails lulus (LENGKAP)."</div> }.into_any()
                                                }}
                                            </div>
                                            <button type="button" class="qlw-btn qlw-btn-primary" on:click=move |_| open_topic(tid.clone())>"Telaah"</button>
                                        </div>
                                    }
                                }).collect_view()}
                            </section>
                        }.into_any()
                    }
                    Some(tid) => {
                        let Some(topic) = sum.topics.iter().find(|t| t.topic_id == tid).cloned() else {
                            return view! { <section class="card" style="padding:16px"><p>"Topik tidak ditemukan."</p></section> }.into_any();
                        };
                        let saved = rev_map.get(&topic.topic_id).cloned().unwrap_or_default();
                        let is_stale = saved
                            .nara_source_hash
                            .as_deref()
                            .is_some_and(|h| !h.is_empty() && h != topic.nara_source_hash);

                        let topic_for_save = topic.clone();
                        let on_save_review = move |_| {
                            let origin = origin_sv.get_value();
                            let token = token_sv.get_value();
                            let yr = parse_year_num(&selected_year.get_untracked());
                            let win = window_mode.get_untracked();
                            let t = topic_for_save.clone();
                            let analysis = edit_analysis.get_untracked();
                            let rec = edit_recommendation.get_untracked();
                            let fb = edit_feedback.get_untracked();
                            let st = edit_status.get_untracked();
                            set_saving_review.set(true);
                            set_err_msg.set(None);
                            spawn_local(async move {
                                match api_post(
                                    &origin,
                                    &token,
                                    "/api/v1/clinical/medical-audit/review/save",
                                    json!({
                                        "review_year": yr,
                                        "reporting_window": win.as_str(),
                                        "topic_id": t.topic_id,
                                        "topic_name": t.topic_name,
                                        "analysis_text": analysis,
                                        "recommendation_text": rec,
                                        "kemenkes_feedback_text": fb,
                                        "review_status": st,
                                        "nara_source_hash": t.nara_source_hash
                                    }),
                                )
                                .await
                                {
                                    Ok(_) => {
                                        set_saving_review.set(false);
                                        set_notice_msg.set(Some("Telaah Audit Medis tersimpan permanen.".to_string()));
                                        set_local_tick.update(|x| *x += 1);
                                    }
                                    Err(e) => {
                                        set_saving_review.set(false);
                                        set_err_msg.set(Some(e));
                                    }
                                }
                            });
                        };

                        let topic_for_nara = topic.clone();
                        let on_generate_nara = move |_| {
                            let origin = origin_sv.get_value();
                            let token = token_sv.get_value();
                            let yr = parse_year_num(&selected_year.get_untracked());
                            let win = window_mode.get_untracked();
                            let t = topic_for_nara.clone();
                            let prompt = build_nara_structured_brief(&t, yr, win);
                            set_generating_nara.set(true);
                            set_err_msg.set(None);
                            spawn_local(async move {
                                match api_post(
                                    &origin,
                                    &token,
                                    "/api/v1/nara/chat",
                                    json!({
                                        "question": prompt,
                                        "module_slug": "clinical-audit",
                                        "profile_year": yr,
                                        "use_operational_context": false
                                    }),
                                )
                                .await
                                {
                                    Ok(resp) => {
                                        let reply = resp["answer"]
                                            .as_str()
                                            .or_else(|| resp["reply"].as_str())
                                            .or_else(|| resp["text"].as_str())
                                            .unwrap_or("")
                                            .to_string();
                                        let (analysis, rec) = parse_nara_sections(&reply);
                                        set_edit_analysis.set(analysis.clone());
                                        set_edit_recommendation.set(rec.clone());

                                        // Auto-persist to medical_audit_topic_reviews
                                        let _ = api_post(
                                            &origin,
                                            &token,
                                            "/api/v1/clinical/medical-audit/review/save",
                                            json!({
                                                "review_year": yr,
                                                "reporting_window": win.as_str(),
                                                "topic_id": t.topic_id,
                                                "topic_name": t.topic_name,
                                                "analysis_text": analysis,
                                                "recommendation_text": rec,
                                                "kemenkes_feedback_text": edit_feedback.get_untracked(),
                                                "review_status": edit_status.get_untracked(),
                                                "is_nara_generated": true,
                                                "nara_source_hash": t.nara_source_hash,
                                                "nara_snapshot_json": serde_json::to_value(&t).unwrap_or(Value::Null)
                                            }),
                                        )
                                        .await;

                                        set_generating_nara.set(false);
                                        set_notice_msg.set(Some("Analisis NARA AI berhasil dibuat & disimpan permanen.".to_string()));
                                        set_local_tick.update(|x| *x += 1);
                                    }
                                    Err(e) => {
                                        set_generating_nara.set(false);
                                        set_err_msg.set(Some(e));
                                    }
                                }
                            });
                        };

                        let tid_copy = topic.topic_id.clone();
                        let on_copy_kemenkes = move |_| {
                            let origin = origin_sv.get_value();
                            let token = token_sv.get_value();
                            let yr = parse_year_num(&selected_year.get_untracked());
                            let tid_c = tid_copy.clone();
                            spawn_local(async move {
                                match api_post(
                                    &origin,
                                    &token,
                                    "/api/v1/clinical/medical-audit/review/copy-kemenkes",
                                    json!({ "review_year": yr, "topic_id": tid_c }),
                                )
                                .await
                                {
                                    Ok(resp) => {
                                        set_edit_analysis.set(resp["analysis_text"].as_str().unwrap_or("").to_string());
                                        set_edit_recommendation.set(resp["recommendation_text"].as_str().unwrap_or("").to_string());
                                        set_notice_msg.set(Some("Draft Kemenkes (Jan-Nov) berhasil disalin.".to_string()));
                                        set_local_tick.update(|x| *x += 1);
                                    }
                                    Err(e) => set_err_msg.set(Some(e)),
                                }
                            });
                        };

                        let nav_topics = sum.topics.clone();
                        let active_tid = topic.topic_id.clone();
                        view! {
                            <div style="display:flex;flex-direction:column;gap:12px">
                                // Quick-nav 9 topics pill bar
                                <div style="display:flex;flex-wrap:wrap;gap:6px">
                                    {nav_topics.into_iter().map(|nt| {
                                        let id_c = nt.topic_id.clone();
                                        let is_cur = nt.topic_id == active_tid;
                                        view! {
                                            <button
                                                type="button"
                                                class=if is_cur { "seg-pill is-active" } else { "seg-pill" }
                                                on:click=move |_| open_topic(id_c.clone())
                                            >
                                                {nt.sheet_name}
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>

                                // Topic Header & Guardrails Banner
                                <section class="card" style="padding:16px">
                                    <div style="display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:10px;margin-bottom:12px">
                                        <div>
                                            <h3 style="margin:0;font-size:16px">{topic.topic_name.clone()}</h3>
                                            <div style="font-size:12.5px;color:#64748b">
                                                {format!("{} · {} Kriteria · Maks N: {} · Kesesuaian: {:.1}%", topic.unit_name, topic.criteria_count, topic.max_sample_n, topic.avg_kesesuaian_pct)}
                                            </div>
                                        </div>
                                        <div style="display:flex;align-items:center;gap:8px">
                                            <label style="font-size:12px">"Status Telaah:"</label>
                                            <select
                                                prop:value=move || edit_status.get()
                                                on:change=move |ev| set_edit_status.set(event_target_value(&ev))
                                            >
                                                <option value="draft">"Draft"</option>
                                                <option value="reviewed_pmkp">"Validasi PMKP"</option>
                                                <option value="final_ready">"Final Siap Lapor"</option>
                                                <option value="submitted_kemenkes">"Sudah Dilaporkan Kemenkes"</option>
                                            </select>
                                        </div>
                                    </div>

                                    {(!topic.guardrails.is_empty()).then(|| view! {
                                        <div style="padding:10px 12px;border-left:3px solid #d97706;background:#fffbeb;margin-bottom:12px;font-size:12.5px">
                                            <strong>"Catatan Validasi Otomatis:"</strong>
                                            <ul style="margin:4px 0 0;padding-left:18px">
                                                {topic.guardrails.iter().map(|g| view! {
                                                    <li><strong>{g.title.clone()}</strong>{format!(": {}", g.detail)}</li>
                                                }).collect_view()}
                                            </ul>
                                        </div>
                                    })}

                                    // Criteria Table
                                    <div style="overflow-x:auto">
                                        <table class="qlw-table">
                                            <thead>
                                                <tr>
                                                    <th>"Kriteria Audit"</th>
                                                    <th>"Sample (N)"</th>
                                                    <th>"Code 1"</th>
                                                    <th>"Code 2"</th>
                                                    <th>"Code 3"</th>
                                                    <th>"Tanpa Code"</th>
                                                    <th>"Kesesuaian (%)"</th>
                                                    <th>"Ketidaksesuaian (%)"</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {topic.criteria.into_iter().map(|c| {
                                                    let ind_id_3 = c.indicator_id.clone();
                                                    let code_3 = c.code.clone();
                                                    let title_3 = c.title.clone();
                                                    let ind_id_t = c.indicator_id.clone();
                                                    let code_t = c.code.clone();
                                                    let title_t = c.title.clone();
                                                    view! {
                                                        <tr>
                                                            <td><strong>{c.code.clone()}</strong>{format!(" — {}", c.title)}</td>
                                                            <td>{c.sample_count}</td>
                                                            <td>{c.code1}</td>
                                                            <td>{c.code2}</td>
                                                            <td>
                                                                {if c.code3 > 0 {
                                                                    view! {
                                                                        <button
                                                                            type="button"
                                                                            class="chip danger"
                                                                            style="cursor:pointer"
                                                                            on:click=move |_| load_drawer_cases(DrawerRequest {
                                                                                indicator_id: ind_id_3.clone(),
                                                                                criterion_code: code_3.clone(),
                                                                                criterion_title: title_3.clone(),
                                                                                bucket: "code3".to_string(),
                                                                            }, 1)
                                                                        >
                                                                            {c.code3}
                                                                        </button>
                                                                    }.into_any()
                                                                } else {
                                                                    view! { <span>"0"</span> }.into_any()
                                                                }}
                                                            </td>
                                                            <td>
                                                                {if c.tanpa_code > 0 {
                                                                    view! {
                                                                        <button
                                                                            type="button"
                                                                            class="chip warn"
                                                                            style="cursor:pointer"
                                                                            on:click=move |_| load_drawer_cases(DrawerRequest {
                                                                                indicator_id: ind_id_t.clone(),
                                                                                criterion_code: code_t.clone(),
                                                                                criterion_title: title_t.clone(),
                                                                                bucket: "tanpa_code".to_string(),
                                                                            }, 1)
                                                                        >
                                                                            {c.tanpa_code}
                                                                        </button>
                                                                    }.into_any()
                                                                } else {
                                                                    view! { <span>"0"</span> }.into_any()
                                                                }}
                                                            </td>
                                                            <td>{format!("{:.1}%", c.kesesuaian_pct)}</td>
                                                            <td>{format!("{:.1}%", c.ketidaksesuaian_pct)}</td>
                                                        </tr>
                                                    }
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                </section>

                                // Panel Telaah NARA AI Permanen
                                <section class="card" style="padding:16px">
                                    <div style="display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:8px;margin-bottom:10px">
                                        <h3 style="margin:0;font-size:15px">"Panel Telaah NARA AI & PMKP (Permanen)"</h3>
                                        <div style="display:flex;flex-wrap:wrap;gap:8px">
                                            {(window_mode.get() == ReportingWindow::InternalJanDes).then(|| view! {
                                                <button type="button" class="qlw-btn qlw-btn-outline" on:click=on_copy_kemenkes>
                                                    "Salin Draft Kemenkes (Jan–Nov)"
                                                </button>
                                            })}
                                            <button
                                                type="button"
                                                class="qlw-btn qlw-btn-outline"
                                                disabled=move || generating_nara.get()
                                                on:click=on_generate_nara
                                            >
                                                {move || if generating_nara.get() { "Menyusun NARA AI..." } else { "Generate NARA AI" }}
                                            </button>
                                            <button
                                                type="button"
                                                class="qlw-btn qlw-btn-primary"
                                                disabled=move || saving_review.get()
                                                on:click=on_save_review
                                            >
                                                {move || if saving_review.get() { "Menyimpan..." } else { "Simpan Permanen" }}
                                            </button>
                                        </div>
                                    </div>

                                    {is_stale.then(|| view! {
                                        <div style="padding:8px 12px;background:#fef3c7;border-left:3px solid #d97706;margin-bottom:10px;font-size:12.5px">
                                            "Data logbook berubah sejak analisis terakhir dibuat — klik Generate NARA AI untuk memperbarui."
                                        </div>
                                    })}

                                    <div style="display:grid;gap:12px">
                                        <label class="aureka-field">
                                            <span>"Analisis"</span>
                                            <textarea
                                                rows="4"
                                                prop:value=move || edit_analysis.get()
                                                on:input=move |ev| set_edit_analysis.set(event_target_value(&ev))
                                            />
                                        </label>
                                        <label class="aureka-field">
                                            <span>"Rekomendasi"</span>
                                            <textarea
                                                rows="4"
                                                prop:value=move || edit_recommendation.get()
                                                on:input=move |ev| set_edit_recommendation.set(event_target_value(&ev))
                                            />
                                        </label>
                                        {(window_mode.get() == ReportingWindow::KemenkesJanNov).then(|| view! {
                                            <label class="aureka-field">
                                                <span>"Tanggapan Tim Audit Klinis Kemenkes"</span>
                                                <textarea
                                                    rows="3"
                                                    prop:value=move || edit_feedback.get()
                                                    on:input=move |ev| set_edit_feedback.set(event_target_value(&ev))
                                                />
                                            </label>
                                        })}
                                    </div>
                                </section>
                            </div>
                        }.into_any()
                    }
                    None => {
                        // Level 1: Ringkasan 9 Topik
                        let q = search_query.get().trim().to_ascii_lowercase();
                        let vf = validation_filter.get();
                        let filtered_topics: Vec<TopicAggregate> = sum
                            .topics
                            .iter()
                            .filter(|t| {
                                let match_q = q.is_empty()
                                    || t.topic_name.to_ascii_lowercase().contains(&q)
                                    || t.unit_name.to_ascii_lowercase().contains(&q)
                                    || t.sheet_name.to_ascii_lowercase().contains(&q);
                                let match_v = vf == "ALL" || t.validation_status == vf;
                                match_q && match_v
                            })
                            .cloned()
                            .collect();

                        view! {
                            <section class="card" style="padding:16px">
                                <div style="display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:10px;margin-bottom:12px">
                                    <input
                                        type="search"
                                        placeholder="Cari topik audit medis, unit, atau SMF..."
                                        style="min-width:260px"
                                        prop:value=move || search_query.get()
                                        on:input=move |ev| set_search_query.set(event_target_value(&ev))
                                    />
                                    <div style="display:flex;gap:6px;flex-wrap:wrap">
                                        {["ALL", "PERLU_CEK", "TERTINGGAL", "LENGKAP"].into_iter().map(|st| {
                                            let label = match st {
                                                "PERLU_CEK" => "Perlu Cek",
                                                "TERTINGGAL" => "Tertinggal",
                                                "LENGKAP" => "Lengkap",
                                                _ => "Semua",
                                            };
                                            view! {
                                                <button
                                                    type="button"
                                                    class=move || if validation_filter.get() == st { "seg-pill is-active" } else { "seg-pill" }
                                                    on:click=move |_| set_validation_filter.set(st.to_string())
                                                >
                                                    {label}
                                                </button>
                                            }
                                        }).collect_view()}
                                    </div>
                                </div>

                                <div style="overflow-x:auto">
                                    <table class="qlw-table">
                                        <thead>
                                            <tr>
                                                <th>"No"</th>
                                                <th>"Topik Audit Medis & Unit Sumber"</th>
                                                <th>"Kriteria"</th>
                                                <th>"Data Terakhir"</th>
                                                <th>"Maks N"</th>
                                                <th>"Kesesuaian (%)"</th>
                                                <th>"Ketidaksesuaian (%)"</th>
                                                <th>"Validasi"</th>
                                                <th>"Status Telaah"</th>
                                                <th>"Aksi"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {filtered_topics.into_iter().enumerate().map(|(idx, t)| {
                                                let tid = t.topic_id.clone();
                                                let rev_st = rev_map
                                                    .get(&t.topic_id)
                                                    .map(|r| review_status_label(&r.review_status))
                                                    .unwrap_or("BELUM_DIISI");
                                                let val_chip = match t.validation_status.as_str() {
                                                    "PERLU_CEK" => "chip danger",
                                                    "TERTINGGAL" => "chip warn",
                                                    _ => "chip success",
                                                };
                                                let pct_width = format!("width:{:.1}%;height:5px;background:#15803d;border-radius:3px", t.avg_kesesuaian_pct.clamp(0.0, 100.0));
                                                view! {
                                                    <tr>
                                                        <td>{idx + 1}</td>
                                                        <td>
                                                            <strong>{t.topic_name}</strong>
                                                            <div style="font-size:11.5px;color:#64748b">{t.unit_name}</div>
                                                        </td>
                                                        <td>{t.criteria_count}</td>
                                                        <td>{t.last_data_date.unwrap_or_else(|| "—".to_string())}</td>
                                                        <td>{t.max_sample_n}</td>
                                                        <td>
                                                            <div>{format!("{:.1}%", t.avg_kesesuaian_pct)}</div>
                                                            <div style="width:84px;height:5px;background:#eaf5ee;border-radius:3px;margin-top:3px">
                                                                <div style=pct_width></div>
                                                            </div>
                                                        </td>
                                                        <td>{format!("{:.1}%", t.avg_ketidaksesuaian_pct)}</td>
                                                        <td><span class=val_chip>{t.validation_status}</span></td>
                                                        <td><span class="chip info">{rev_st}</span></td>
                                                        <td>
                                                            <button
                                                                type="button"
                                                                class="qlw-btn qlw-btn-primary"
                                                                on:click=move |_| open_topic(tid.clone())
                                                            >
                                                                "Telaah"
                                                            </button>
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                        <tfoot>
                                            <tr>
                                                <td></td>
                                                <td><strong>"Total / Rata-rata 9 Topik Resmi"</strong></td>
                                                <td><strong>{sum.total_criteria}</strong></td>
                                                <td>"—"</td>
                                                <td><strong>{sum.total_max_sample}</strong></td>
                                                <td><strong>{format!("{:.1}%", sum.overall_avg_kesesuaian)}</strong></td>
                                                <td><strong>{format!("{:.1}%", sum.overall_avg_ketidaksesuaian)}</strong></td>
                                                <td colspan="3"></td>
                                            </tr>
                                        </tfoot>
                                    </table>
                                </div>
                            </section>
                        }.into_any()
                    }
                }
            }}

            // Level 3: On-Demand Side Drawer Case Investigation
            {move || drawer_req.get().map(|req| {
                let req_prev = req.clone();
                let _req_next = req.clone();
                let page_now = drawer_page.get();
                let total_now = drawer_total.get();
                view! {
                    <section class="card" style="padding:16px;border:1px solid #15803d">
                        <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
                            <div>
                                <h3 style="margin:0;font-size:15px">
                                    {format!("Investigasi Kasus · [{}] {} ({})", req.criterion_code, req.criterion_title, req.bucket.to_uppercase())}
                                </h3>
                                <div style="font-size:12px;color:#64748b">{format!("Total {total_now} kasus ditemukan (Halaman {page_now})")}</div>
                            </div>
                            <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_drawer_req.set(None)>"Tutup Drawer"</button>
                        </div>

                        {if drawer_loading.get() {
                            view! { <p>"Memuat daftar kasus..."</p> }.into_any()
                        } else {
                            view! {
                                <div style="overflow-x:auto">
                                    <table class="qlw-table">
                                        <thead>
                                            <tr>
                                                <th>"Tanggal"</th>
                                                <th>"No. RM"</th>
                                                <th>"Pasien"</th>
                                                <th>"DPJP"</th>
                                                <th>"Nilai Mentah Logbook"</th>
                                                <th>"Koreksi"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {drawer_rows.get().into_iter().map(|r| {
                                                view! {
                                                    <tr>
                                                        <td>{r["record_date"].as_str().unwrap_or("—").to_string()}</td>
                                                        <td>{r["mrn"].as_str().unwrap_or("—").to_string()}</td>
                                                        <td>{r["patient_name"].as_str().unwrap_or("—").to_string()}</td>
                                                        <td>{r["dpjp"].as_str().unwrap_or("—").to_string()}</td>
                                                        <td>{r["raw_answer"].as_str().unwrap_or("—").to_string()}</td>
                                                        <td>
                                                            <a href="#quality-logbook" class="qlw-btn qlw-btn-outline">"Buka Logbook"</a>
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                                <div style="display:flex;justify-content:flex-end;gap:8px;margin-top:10px">
                                    <button
                                        type="button"
                                        class="qlw-btn qlw-btn-outline"
                                        disabled=page_now <= 1
                                        on:click=move |_| load_drawer_cases(req_prev.clone(), page_now.saturating_sub(1))
                                    >
                                        "Sebelumnya"
                                    </button>
                                    <button
                                        type="button"
                                        class="qlw-btn qlw-btn-outline"
                                        disabled=u64::from(page_now) * 20 >= total_now
                                        on:click=move |_| load_drawer_cases(_req_next.clone(), page_now + 1)
                                    >
                                        "Berikutnya"
                                    </button>
                                </div>
                            }.into_any()
                        }}
                    </section>
                }
            })}
        </div>
    }
}
