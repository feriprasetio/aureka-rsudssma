//! Live Neon-backed Kinerja Klinis Workspaces:
//! - ClinicalPathwayLiveHost (SOAP parser + Register Pasien picker + Save to Neon + Saved CP Table)
//! - PpkWorkspace (Pustaka PPK + ICD-10 related case count)
//! - ClinicalAuditLiveWorkspace (Audit Medis 55-indikator auto-pull, Audit Klinis, Audit Mortalitas auto-pull)
//! - OppeFppeWorkspace (OPPE + auto-derived logbook staff observations, FPPE + triggers)
use crate::connected_api::{
    api_post, f64_opt, num_field, parse_year_num, resolve_room_id, str_field, str_raw,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};

#[component]
pub fn ClinicalPathwayLiveHost(
    slug: Option<String>,
    search: RwSignal<String>,
    api_origin: String,
    auth_token: String,
    rooms: Signal<Vec<(i64, String)>>,
    is_superadmin: bool,
    default_room_id: Option<i64>,
    selected_year: ReadSignal<String>,
    selected_unit: ReadSignal<String>,
    refresh_tick: ReadSignal<u64>,
) -> impl IntoView {
    let (saved_rows, set_saved_rows) = signal(Vec::<Value>::new());
    let (summary, set_summary) = signal(Vec::<Value>::new());
    let (candidates, set_candidates) = signal(Vec::<Value>::new());
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (local_tick, set_local_tick) = signal(0u64);

    // Inline Save to Neon form state
    let (patient_name, set_patient_name) = signal(String::new());
    let (mrn, set_mrn) = signal(String::new());
    let (dpjp, set_dpjp) = signal(String::new());
    let (template_name, set_template_name) = signal("Stroke Iskemik (I63)".to_string());
    let (compliance_pct, set_compliance_pct) = signal("85".to_string());
    let (selected_src_id, set_selected_src_id) = signal(String::new());
    let (saving, set_saving) = signal(false);
    let (save_notice, set_save_notice) = signal(Option::<String>::None);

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
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/clinical/pathways/list",
                json!({ "profile_year": yr, "room_id": room_id }),
            )
            .await
            {
                Ok(val) => {
                    set_saved_rows.set(val["rows"].as_array().cloned().unwrap_or_default());
                    set_summary.set(val["summary"].as_array().cloned().unwrap_or_default());
                    set_candidates.set(val["candidates"].as_array().cloned().unwrap_or_default());
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    let save_cp = move |_| {
        let pname = patient_name.get_untracked().trim().to_string();
        if pname.is_empty() {
            set_err_msg.set(Some(
                "Pilih pasien dari Register Pasien atau isi nama pasien terlebih dahulu."
                    .to_string(),
            ));
            return;
        }
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let mrn_v = mrn.get_untracked();
        let dpjp_v = dpjp.get_untracked();
        let tname = template_name.get_untracked();
        let pct = compliance_pct.get_untracked();
        let src_id = selected_src_id.get_untracked();
        let unit = selected_unit.get_untracked();
        set_saving.set(true);
        set_err_msg.set(None);
        set_save_notice.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/clinical/pathways/save",
                json!({
                    "patient_name": pname,
                    "medical_record_no": mrn_v,
                    "dpjp": dpjp_v,
                    "template_code": tname.chars().take(18).collect::<String>(),
                    "template_name": tname,
                    "compliance_pct": pct,
                    "unit_name": unit,
                    "source_quality_record_id": src_id,
                    "status": "submitted"
                }),
            )
            .await
            {
                Ok(_) => {
                    set_saving.set(false);
                    set_save_notice.set(Some(
                        "Evaluasi Clinical Pathway berhasil disimpan .".to_string(),
                    ));
                    set_patient_name.set(String::new());
                    set_mrn.set(String::new());
                    set_dpjp.set(String::new());
                    set_selected_src_id.set(String::new());
                    set_local_tick.update(|t| *t += 1);
                }
                Err(e) => {
                    set_saving.set(false);
                    set_err_msg.set(Some(e));
                }
            }
        });
    };

    let origin_soap = origin_sv.get_value();
    let token_soap = token_sv.get_value();
    let origin_emesys = origin_sv.get_value();
    let token_emesys = token_sv.get_value();

    view! {
        <div class="qlw-root">
            <crate::platform_engines_ui::SoapCpMapperPanel
                api_origin=origin_soap
                auth_token=token_soap
                selected_unit=selected_unit
                on_saved=Callback::new(move |_| set_local_tick.update(|t| *t += 1))
            />
            <crate::enterprise_wave3_ui::EmesysPastePanel
                api_origin=origin_emesys
                auth_token=token_emesys
            />
            <section class="card" style="padding:16px">
                <div style="display:flex;justify-content:space-between;align-items:center;gap:12px;flex-wrap:wrap;margin-bottom:10px">
                    <div>
                        <h3 style="margin:0;font-size:15px">"Simpan Evaluasi Clinical Pathway "</h3>
                        <p class="hint" style="margin:4px 0 0">"Pilih kandidat pasien rawat inap dari Register Pasien atau lengkapi identitas lalu simpan hasil evaluasi CP."</p>
                    </div>
                    <span class="chip info">{move || format!("{} tersimpan · {} kandidat pasien", saved_rows.get().len(), candidates.get().len())}</span>
                </div>

                {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
                {move || save_notice.get().map(|m| view! { <div class="chip success" style="margin-bottom:10px">{m}</div> })}

                <div class="aureka-form-grid">
                    <label class="aureka-field" style="grid-column:1 / -1">
                        <span>"Pemilih Pasien dari Register Pasien (Rawat Inap)"</span>
                        <select
                            prop:value=move || selected_src_id.get()
                            on:change=move |ev| {
                                let chosen = event_target_value(&ev);
                                set_selected_src_id.set(chosen.clone());
                                if let Some(c) = candidates.get_untracked().into_iter().find(|x| str_raw(x, "record_id") == chosen) {
                                    set_patient_name.set(str_raw(&c, "patient_name"));
                                    set_mrn.set(str_raw(&c, "mrn"));
                                    set_dpjp.set(str_raw(&c, "dpjp"));
                                }
                            }
                        >
                            <option value="">"— Pilih episode pasien dari Register Pasien (opsional) —"</option>
                            {move || candidates.get().into_iter().map(|c| {
                                let rid = str_raw(&c, "record_id");
                                let lbl = format!("{} · RM {} · {} · {}", str_field(&c, "patient_name"), str_field(&c, "mrn"), str_field(&c, "room_name"), str_field(&c, "diagnosis"));
                                view! { <option value=rid>{lbl}</option> }
                            }).collect_view()}
                        </select>
                    </label>
                    <label class="aureka-field">
                        <span>"Nama Pasien"</span>
                        <input type="text" placeholder="Nama pasien" prop:value=move || patient_name.get() on:input=move |ev| set_patient_name.set(event_target_value(&ev)) />
                    </label>
                    <label class="aureka-field">
                        <span>"No. Rekam Medis"</span>
                        <input type="text" placeholder="No. RM" prop:value=move || mrn.get() on:input=move |ev| set_mrn.set(event_target_value(&ev)) />
                    </label>
                    <label class="aureka-field">
                        <span>"DPJP"</span>
                        <input type="text" placeholder="Nama DPJP" prop:value=move || dpjp.get() on:input=move |ev| set_dpjp.set(event_target_value(&ev)) />
                    </label>
                    <label class="aureka-field">
                        <span>"Template Clinical Pathway"</span>
                        <select prop:value=move || template_name.get() on:change=move |ev| set_template_name.set(event_target_value(&ev))>
                            <option value="Stroke Iskemik (I63)">"Stroke Iskemik (I63)"</option>
                            <option value="Stroke Hemoragik (I61.9)">"Stroke Hemoragik (I61.9)"</option>
                            <option value="Demam Berdarah Dengue (A91)">"Demam Berdarah Dengue (A91)"</option>
                            <option value="Sectio Caesarea Elektif (O82.0)">"Sectio Caesarea Elektif (O82.0)"</option>
                            <option value="Mastektomi Ca Mammae (C50.9)">"Mastektomi Ca Mammae (C50.9)"</option>
                            <option value="Histerektomi (Z90.710)">"Histerektomi (Z90.710)"</option>
                            <option value="Soft Tissue Tumor (D21.9)">"Soft Tissue Tumor (D21.9)"</option>
                            <option value="Asfiksia Neonatorum (P21.9)">"Asfiksia Neonatorum (P21.9)"</option>
                        </select>
                    </label>
                    <label class="aureka-field">
                        <span>"Skor Kepatuhan CP (%)"</span>
                        <input type="number" min="0" max="100" prop:value=move || compliance_pct.get() on:input=move |ev| set_compliance_pct.set(event_target_value(&ev)) />
                    </label>
                </div>
                <div class="actions" style="margin-top:12px">
                    <button type="button" class="btn primary" disabled=move || saving.get() on:click=save_cp>
                        {move || if saving.get() { "Menyimpan ke server…" } else { "Simpan Evaluasi CP " }}
                    </button>
                </div>
            </section>

            <section class="card" style="padding:16px">
                <h3 style="margin:0 0 10px;font-size:15px">"Daftar Hasil Evaluasi Clinical Pathway Tersimpan"</h3>
                {move || {
                    let sum = summary.get();
                    (!sum.is_empty()).then(|| view! {
                        <section class="qlw-kpi-strip" style="margin-bottom:12px">
                            {sum.into_iter().map(|s| view! {
                                <article class="qlw-kpi-card">
                                    <span class="qlw-kpi-label">{str_field(&s, "template_name")}</span>
                                    <strong class="qlw-kpi-value is-ok">{f64_opt(&s, "avg_compliance").map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string())}</strong>
                                    <span class="qlw-kpi-sub">{format!("{} evaluasi tersimpan", num_field(&s, "count"))}</span>
                                </article>
                            }).collect_view()}
                        </section>
                    })
                }}
                {move || {
                    if loading.get() {
                        view! { <div class="empty-state"><p>"Memuat riwayat evaluasi CP dari server…"</p></div> }.into_any()
                    } else {
                        let list = saved_rows.get();
                        if list.is_empty() {
                            view! { <div class="empty-state"><p>"Belum ada evaluasi Clinical Pathway tersimpan . Gunakan formulir di atas atau parser SOAP di bawah."</p></div> }.into_any()
                        } else {
                            view! {
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead>
                                            <tr>
                                                <th>"No. RM"</th>
                                                <th>"Pasien"</th>
                                                <th>"Template CP"</th>
                                                <th>"Unit"</th>
                                                <th>"DPJP"</th>
                                                <th>"Kepatuhan"</th>
                                                <th>"Status"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {list.into_iter().map(|r| view! {
                                                <tr>
                                                    <td class="qlw-num privacy-mask">{str_field(&r, "medical_record_no")}</td>
                                                    <td class="privacy-mask"><strong>{str_field(&r, "patient_name")}</strong></td>
                                                    <td>{str_field(&r, "template_name")}</td>
                                                    <td>{str_field(&r, "unit_name")}</td>
                                                    <td>{str_field(&r, "dpjp")}</td>
                                                    <td class="qlw-num">{f64_opt(&r, "compliance_pct").map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string())}</td>
                                                    <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
                                                </tr>
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            }.into_any()
                        }
                    }
                }}
            </section>

            <crate::clinical_workspace::ClinicalWorkspace slug=slug search=search/>
        </div>
    }
}

#[component]
pub fn PpkWorkspace(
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
                "/api/v1/clinical/ppk/list",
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

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">"Pustaka Panduan Praktik Klinis (PPK)"</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("Data Aktif · {} dokumen PPK · keterkaitan ICD-10 tahun {}", rows.get().len(), selected_year.get())}</span>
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
                    <input type="search" class="qlw-search-input" placeholder="Cari kode PPK, judul, KSM, atau kode ICD-10..." prop:value=move || search.get() on:input=move |ev| set_search.set(event_target_value(&ev)) />
                </div>
                <span class="qlw-row-counter">{move || format!("{} PPK", rows.get().len())}</span>
            </div>

            <div class="qlw-table-wrap">
                {move || {
                    if loading.get() {
                        view! { <div class="empty-state"><p>"Memuat pustaka PPK dari server…"</p></div> }.into_any()
                    } else {
                        let q = search.get().trim().to_lowercase();
                        let list: Vec<Value> = rows.get().into_iter().filter(|r| {
                            q.is_empty()
                                || str_field(r, "title").to_lowercase().contains(&q)
                                || str_field(r, "code").to_lowercase().contains(&q)
                                || str_field(r, "specialty").to_lowercase().contains(&q)
                        }).collect();
                        if list.is_empty() {
                            view! { <div class="empty-state"><p>"Belum ada dokumen PPK tersimpan . Klik tombol '+ Input PPK' di kanan atas untuk menambahkan."</p></div> }.into_any()
                        } else {
                            view! {
                                <table class="qlw-table">
                                    <thead>
                                        <tr>
                                            <th>"Kode"</th>
                                            <th>"Judul PPK"</th>
                                            <th>"KSM / Spesialisasi"</th>
                                            <th>"Kode ICD-10"</th>
                                            <th>"Versi"</th>
                                            <th>"Berlaku"</th>
                                            <th>"Kasus Terkait"</th>
                                            <th>"Status"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {list.into_iter().map(|r| {
                                            let icds = r["icd10_codes"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).filter(|s| !s.is_empty()).unwrap_or_else(|| "—".to_string());
                                            view! {
                                                <tr>
                                                    <td class="qlw-num">{str_field(&r, "code")}</td>
                                                    <td><strong>{str_field(&r, "title")}</strong></td>
                                                    <td>{str_field(&r, "specialty")}</td>
                                                    <td class="qlw-num">{icds}</td>
                                                    <td class="qlw-num">{str_field(&r, "version")}</td>
                                                    <td class="qlw-num">{str_field(&r, "effective_date")}</td>
                                                    <td class="qlw-num">{num_field(&r, "related_cases")}</td>
                                                    <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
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

#[component]
pub fn ClinicalAuditLiveWorkspace(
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
    let audit_type = match tab.as_str() {
        "clinical" => "clinical".to_string(),
        "death" => "death".to_string(),
        _ => "medical".to_string(),
    };
    if audit_type == "medical" {
        return view! {
            <crate::medical_audit_workspace::MedicalAuditRedesignWorkspace
                api_origin=api_origin
                auth_token=auth_token
                rooms=rooms
                is_superadmin=is_superadmin
                default_room_id=default_room_id
                selected_year=selected_year
                selected_unit=selected_unit
                refresh_tick=refresh_tick
            />
        }
        .into_any();
    }
    let (rows, set_rows) = signal(Vec::<Value>::new());
    let (summary, set_summary) = signal(Value::Null);
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (search, set_search) = signal(String::new());
    let (applied_search, set_applied_search) = signal(String::new());
    let (local_tick, set_local_tick) = signal(0u64);

    // Selected case review panel (Medical / Death)
    let (selected_row, set_selected_row) = signal(Option::<Value>::None);
    let (review_note, set_review_note) = signal(String::new());
    let (review_rec, set_review_rec) = signal(String::new());
    let (avoid_score, set_avoid_score) = signal("3".to_string());
    let (escalate_rtl, set_escalate_rtl) = signal(false);
    let (saving, set_saving) = signal(false);
    let (save_ok, set_save_ok) = signal(Option::<String>::None);

    let type_sv = StoredValue::new(audit_type.clone());
    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let yr = parse_year_num(&selected_year.get());
        let unit = selected_unit.get();
        let rm_list = rooms.get();
        let room_id = resolve_room_id(&rm_list, &unit, is_superadmin, default_room_id);
        let q = applied_search.get();
        let _r1 = refresh_tick.get();
        let _r2 = local_tick.get();

        let tp = type_sv.get_value();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/clinical/audits/list",
                json!({ "type": tp, "profile_year": yr, "room_id": room_id, "search": q, "limit": 80 }),
            )
            .await
            {
                Ok(val) => {
                    set_summary.set(val["summary"].clone());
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

    let save_review = move |_| {
        let Some(sel) = selected_row.get_untracked() else {
            return;
        };
        let tp = type_sv.get_value();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let note = review_note.get_untracked();
        let rec = review_rec.get_untracked();
        let av = avoid_score.get_untracked();
        let esc = escalate_rtl.get_untracked();
        let yr = parse_year_num(&selected_year.get_untracked());
        set_saving.set(true);
        set_err_msg.set(None);
        set_save_ok.set(None);

        let payload = if tp == "medical" {
            json!({
                "type": "medical",
                "quality_record_id": str_raw(&sel, "quality_record_id"),
                "status_telaah": "TERTELAAH",
                "catatan_komite_medik": note,
                "rekomendasi": rec,
                "hasil_audit": "Selesai Ditelaah",
                "escalate_rtl": esc
            })
        } else {
            json!({
                "type": "death",
                "source_record_id": str_raw(&sel, "source_record_id"),
                "room_id": num_field(&sel, "room_id"),
                "review_period": yr.to_string(),
                "topic": str_field(&sel, "diagnosis"),
                "mrn": str_raw(&sel, "mrn"),
                "avoidability_score": av,
                "notes": note,
                "rekomendasi": rec,
                "status": "validated"
            })
        };

        spawn_local(async move {
            match api_post(&origin, &token, "/api/v1/clinical/audits/save", payload).await {
                Ok(resp) => {
                    set_saving.set(false);
                    set_save_ok.set(Some(
                        resp["message"]
                            .as_str()
                            .unwrap_or("Telaah audit tersimpan .")
                            .to_string(),
                    ));
                    set_selected_row.set(None);
                    set_local_tick.update(|t| *t += 1);
                }
                Err(e) => {
                    set_saving.set(false);
                    set_err_msg.set(Some(e));
                }
            }
        });
    };

    let title = match audit_type.as_str() {
        "clinical" => "Audit Klinis Lintas Unit",
        "death" => "Audit Mortalitas (Auto-pull Status Pulang Meninggal)",
        _ => "Audit Medis (Auto-pull 55 Indikator Audit Medis)",
    };

    view! {
        <div class="qlw-root">
            <header class="qlw-cmd-header">
                <div class="qlw-cmd-title">
                    <div class="qlw-cmd-copy">
                        <h2 class="qlw-h2">{title}</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("Data Aktif · Tahun {} · {} total kasus", selected_year.get(), num_field(&summary.get(), "total"))}</span>
                        </div>
                    </div>
                </div>
                <div class="qlw-cmd-actions">
                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_local_tick.update(|t| *t += 1)>"Muat Ulang"</button>
                </div>
            </header>

            <section class="qlw-kpi-strip">
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Total Kasus Terdeteksi"</span>
                    <strong class="qlw-kpi-value">{move || num_field(&summary.get(), "total")}</strong>
                    <span class="qlw-kpi-sub">"Tersinkron otomatis dari Logbook"</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Sudah Ditelaah"</span>
                    <strong class="qlw-kpi-value is-ok">{move || {
                        let s = summary.get();
                        num_field(&s, "reviewed") + num_field(&s, "audited") + num_field(&s, "validated")
                    }}</strong>
                    <span class="qlw-kpi-sub">"Tercatat di Komite Medik / PMKP"</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Menunggu Telaah"</span>
                    <strong class="qlw-kpi-value is-warn">{move || {
                        let s = summary.get();
                        num_field(&s, "pending") + num_field(&s, "draft")
                    }}</strong>
                    <span class="qlw-kpi-sub">"Klik baris untuk mengisi telaah"</span>
                </article>
            </section>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || save_ok.get().map(|m| view! { <div class="chip success">{m}</div> })}

            {move || selected_row.get().map(|sel| {
                let is_death = type_sv.get_value() == "death";
                let header_label = if is_death {
                    format!("Telaah Mortalitas · {} (RM {})", str_field(&sel, "patient_name"), str_field(&sel, "mrn"))
                } else {
                    format!("Telaah Audit Medis · {} · {}", str_field(&sel, "topic"), str_field(&sel, "patient_name"))
                };
                view! {
                    <section class="card" style="padding:16px">
                        <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
                            <h3 style="margin:0;font-size:15px">{header_label}</h3>
                            <button type="button" class="btn" on:click=move |_| set_selected_row.set(None)>"Tutup"</button>
                        </div>
                        <div class="aureka-form-grid">
                            {is_death.then(|| view! {
                                <label class="aureka-field">
                                    <span>"Skor Avoidability (1 = Tidak Dapat Dicegah · 6 = Sangat Dapat Dicegah)"</span>
                                    <select prop:value=move || avoid_score.get() on:change=move |ev| set_avoid_score.set(event_target_value(&ev))>
                                        <option value="1">"1 — Tidak dapat dicegah"</option>
                                        <option value="2">"2 — Kemungkinan kecil dapat dicegah"</option>
                                        <option value="3">"3 — Mungkin dapat dicegah"</option>
                                        <option value="4">"4 — Kemungkinan besar dapat dicegah"</option>
                                        <option value="5">"5 — Sangat mungkin dapat dicegah"</option>
                                        <option value="6">"6 — Pasti dapat dicegah"</option>
                                    </select>
                                </label>
                            })}
                            <label class="aureka-field" style="grid-column:1 / -1">
                                <span>"Catatan Telaah Komite Medik / Tim Audit"</span>
                                <textarea rows=3 placeholder="Tuliskan hasil telaah klinis..." prop:value=move || review_note.get() on:input=move |ev| set_review_note.set(event_target_value(&ev)) />
                            </label>
                            <label class="aureka-field" style="grid-column:1 / -1">
                                <span>"Rekomendasi Tindak Lanjut"</span>
                                <input type="text" placeholder="Rekomendasi perbaikan klinis..." prop:value=move || review_rec.get() on:input=move |ev| set_review_rec.set(event_target_value(&ev)) />
                            </label>
                            {(!is_death).then(|| view! {
                                <label class="form-check" style="grid-column:1 / -1;display:flex;align-items:center;gap:8px">
                                    <input type="checkbox" prop:checked=move || escalate_rtl.get() on:change=move |ev| set_escalate_rtl.set(event_target_checked(&ev)) />
                                    <span>"Eskalasi rekomendasi otomatis ke Tindak Lanjut (RTL) Direksi/PMKP"</span>
                                </label>
                            })}
                        </div>
                        <div class="actions" style="margin-top:10px">
                            <button type="button" class="btn primary" disabled=move || saving.get() on:click=save_review>
                                {move || if saving.get() { "Menyimpan..." } else { "Simpan Telaah " }}
                            </button>
                        </div>
                    </section>
                }
            })}

            <div class="qlw-toolbar">
                <div class="qlw-search-wrap">
                    <input
                        type="search"
                        class="qlw-search-input"
                        placeholder="Cari No. RM, pasien, DPJP, topik penyakit, atau unit (Enter)..."
                        prop:value=move || search.get()
                        on:input=move |ev| set_search.set(event_target_value(&ev))
                        on:keydown=move |ev: web_sys::KeyboardEvent| {
                            if ev.key() == "Enter" {
                                set_applied_search.set(search.get_untracked());
                            }
                        }
                    />
                </div>
                <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_applied_search.set(search.get_untracked())>"Cari"</button>
            </div>

            <div class="qlw-table-wrap">
                {move || {
                    if loading.get() {
                        view! { <div class="empty-state"><p>"Memuat kasus audit live dari server…"</p></div> }.into_any()
                    } else {
                        let list = rows.get();
                        if list.is_empty() {
                            view! { <div class="empty-state"><p>"Belum ada data audit untuk filter yang dipilih."</p></div> }.into_any()
                        } else if type_sv.get_value() == "medical" {
                            view! {
                                <table class="qlw-table">
                                    <thead>
                                        <tr>
                                            <th>"Tanggal"</th><th>"No. RM"</th><th>"Pasien"</th>
                                            <th>"Unit"</th><th>"DPJP"</th><th>"Topik Audit Medis"</th>
                                            <th>"Kepatuhan"</th><th>"Status"</th><th>"Aksi"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {list.into_iter().map(|r| {
                                            let r_click = r.clone();
                                            let st = str_field(&r, "status_telaah");
                                            let cls = if st == "BELUM_DITELAAH" { "qlw-badge is-warn" } else { "qlw-badge is-ok" };
                                            view! {
                                                <tr>
                                                    <td class="qlw-num">{str_field(&r, "record_date")}</td>
                                                    <td class="qlw-num privacy-mask">{str_field(&r, "mrn")}</td>
                                                    <td class="privacy-mask"><strong>{str_field(&r, "patient_name")}</strong></td>
                                                    <td>{str_field(&r, "room_name")}</td>
                                                    <td>{str_field(&r, "dpjp")}</td>
                                                    <td>{str_field(&r, "topic")}</td>
                                                    <td class="qlw-num">{f64_opt(&r, "compliance_pct").map(|v| format!("{v:.0}%")).unwrap_or_else(|| "—".to_string())}</td>
                                                    <td><span class=cls>{st}</span></td>
                                                    <td>
                                                        <button type="button" class="aureka-link-btn" on:click=move |_| {
                                                            set_review_note.set(str_raw(&r_click, "catatan_komite_medik"));
                                                            set_review_rec.set(str_raw(&r_click, "rekomendasi"));
                                                            set_selected_row.set(Some(r_click.clone()));
                                                        }>"Telaah"</button>
                                                    </td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            }.into_any()
                        } else if type_sv.get_value() == "death" {
                            view! {
                                <table class="qlw-table">
                                    <thead>
                                        <tr>
                                            <th>"Tanggal"</th><th>"No. RM"</th><th>"Pasien"</th>
                                            <th>"Unit"</th><th>"Diagnosis"</th><th>"DPJP"</th>
                                            <th>"Avoidability"</th><th>"Status Audit"</th><th>"Aksi"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {list.into_iter().map(|r| {
                                            let r_click = r.clone();
                                            let st = str_field(&r, "audit_status");
                                            let cls = if st == "belum_ditelaah" { "qlw-badge is-warn" } else { "qlw-badge is-ok" };
                                            let av = r["avoidability_score"].as_i64().map(|n| n.to_string()).unwrap_or_else(|| "—".to_string());
                                            view! {
                                                <tr>
                                                    <td class="qlw-num">{str_field(&r, "record_date")}</td>
                                                    <td class="qlw-num privacy-mask">{str_field(&r, "mrn")}</td>
                                                    <td class="privacy-mask"><strong>{str_field(&r, "patient_name")}</strong></td>
                                                    <td>{str_field(&r, "room_name")}</td>
                                                    <td>{str_field(&r, "diagnosis")}</td>
                                                    <td>{str_field(&r, "dpjp")}</td>
                                                    <td class="qlw-num">{av}</td>
                                                    <td><span class=cls>{st}</span></td>
                                                    <td>
                                                        <button type="button" class="aureka-link-btn" on:click=move |_| {
                                                            set_review_note.set(str_raw(&r_click, "review_notes"));
                                                            set_selected_row.set(Some(r_click.clone()));
                                                        }>"Audit"</button>
                                                    </td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            }.into_any()
                        } else {
                            view! {
                                <table class="qlw-table">
                                    <thead>
                                        <tr>
                                            <th>"Periode"</th><th>"Unit"</th><th>"Topik Audit Klinis"</th>
                                            <th>"Skor Asuhan"</th><th>"Isu Klinis"</th><th>"Status"</th><th>"Catatan"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {list.into_iter().map(|r| view! {
                                            <tr>
                                                <td class="qlw-num">{str_field(&r, "review_period")}</td>
                                                <td>{str_field(&r, "room_name")}</td>
                                                <td><strong>{str_field(&r, "topic")}</strong></td>
                                                <td class="qlw-num">{num_field(&r, "overall_care_score")}</td>
                                                <td>{str_field(&r, "care_issue_identified")}</td>
                                                <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
                                                <td>{str_field(&r, "notes")}</td>
                                            </tr>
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
    .into_any()
}

#[component]
pub fn OppeFppeWorkspace(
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
    let is_fppe = tab == "fppe";
    let (rows, set_rows) = signal(Vec::<Value>::new());
    let (secondary, set_secondary) = signal(Vec::<Value>::new());
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (search, set_search) = signal(String::new());
    let (local_tick, set_local_tick) = signal(0u64);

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
        let endpoint = if is_fppe {
            "/api/v1/clinical/fppe/list"
        } else {
            "/api/v1/clinical/oppe/list"
        };
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                endpoint,
                json!({ "profile_year": yr, "room_id": room_id }),
            )
            .await
            {
                Ok(val) => {
                    set_rows.set(val["rows"].as_array().cloned().unwrap_or_default());
                    let sec_key = if is_fppe { "triggers" } else { "derived_staff" };
                    set_secondary.set(val[sec_key].as_array().cloned().unwrap_or_default());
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
                        <h2 class="qlw-h2">{if is_fppe { "Evaluasi Kinerja Klinis Terfokus (FPPE)" } else { "Evaluasi Kinerja Klinis Berkelanjutan (OPPE)" }}</h2>
                        <div class="qlw-sync-meta">
                            <span class="qlw-live-dot" aria-hidden="true"></span>
                            <span>{move || format!("Data Aktif · Tahun {} · {} evaluasi tersimpan", selected_year.get(), rows.get().len())}</span>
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
                    <input type="search" class="qlw-search-input" placeholder="Cari nama DPJP, dokter, perawat, PPA, atau unit..." prop:value=move || search.get() on:input=move |ev| set_search.set(event_target_value(&ev)) />
                </div>
                <span class="qlw-row-counter">{move || format!("{} tercatat · {} deteksi otomatis", rows.get().len(), secondary.get().len())}</span>
            </div>

            {move || {
                if loading.get() {
                    return view! { <div class="empty-state"><p>"Memuat data evaluasi kinerja klinis dari server…"</p></div> }.into_any();
                }
                let q = search.get().trim().to_lowercase();
                let saved: Vec<Value> = rows.get().into_iter().filter(|r| q.is_empty() || str_field(r, "staff_name").to_lowercase().contains(&q) || str_field(r, "room_name").to_lowercase().contains(&q)).collect();
                let sec: Vec<Value> = secondary.get().into_iter().filter(|r| q.is_empty() || str_field(r, "staff_name").to_lowercase().contains(&q) || str_field(r, "room_name").to_lowercase().contains(&q)).collect();

                view! {
                    <section class="card" style="padding:16px">
                        <h3 style="margin:0 0 10px;font-size:15px">{if is_fppe { "Register Evaluasi FPPE Tersimpan" } else { "Evaluasi OPPE Tersimpan" }}</h3>
                        {if saved.is_empty() {
                            view! { <div class="empty-state"><p>"Belum ada evaluasi tersimpan. Klik tombol '+ Input OPPE / + Input FPPE' di kanan atas untuk mencatat."</p></div> }.into_any()
                        } else if is_fppe {
                            view! {
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead><tr><th>"Staf"</th><th>"Profesi"</th><th>"Unit"</th><th>"Alasan Pemicu"</th><th>"Periode"</th><th>"Status"</th></tr></thead>
                                        <tbody>
                                            {saved.into_iter().map(|r| view! {
                                                <tr>
                                                    <td><strong>{str_field(&r, "staff_name")}</strong></td>
                                                    <td>{str_field(&r, "profession")}</td>
                                                    <td>{str_field(&r, "room_name")}</td>
                                                    <td>{str_field(&r, "trigger_reason")}</td>
                                                    <td class="qlw-num">{format!("{} s.d. {}", str_field(&r, "period_start"), str_field(&r, "period_end"))}</td>
                                                    <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
                                                </tr>
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead><tr><th>"Nama Staf"</th><th>"Profesi"</th><th>"Unit"</th><th>"Periode"</th><th>"Skor Klinis"</th><th>"Perilaku"</th><th>"Status"</th></tr></thead>
                                        <tbody>
                                            {saved.into_iter().map(|r| view! {
                                                <tr>
                                                    <td><strong>{str_field(&r, "staff_name")}</strong></td>
                                                    <td>{str_field(&r, "profession")}</td>
                                                    <td>{str_field(&r, "room_name")}</td>
                                                    <td class="qlw-num">{format!("{} Q{}", num_field(&r, "period_year"), num_field(&r, "period_quarter"))}</td>
                                                    <td class="qlw-num">{f64_opt(&r, "clinical_score").map(|v| format!("{v:.0}")).unwrap_or_else(|| "—".to_string())}</td>
                                                    <td class="qlw-num">{f64_opt(&r, "behavior_score").map(|v| format!("{v:.0}")).unwrap_or_else(|| "—".to_string())}</td>
                                                    <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
                                                </tr>
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            }.into_any()
                        }}
                    </section>

                    <section class="card" style="padding:16px">
                        <h3 style="margin:0 0 10px;font-size:15px">
                            {if is_fppe { "Deteksi Pemicu FPPE Otomatis" } else { "Observasi Otomatis Staf Medis & PPA dari Logbook (26 Unit)" }}
                        </h3>
                        {if sec.is_empty() {
                            view! { <div class="empty-state"><p>{if is_fppe { "Tidak ada pemicu FPPE otomatis yang aktif saat ini." } else { "Belum ada nama DPJP/Perawat/PPA terdeteksi pada filter ini." }}</p></div> }.into_any()
                        } else if is_fppe {
                            view! {
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead><tr><th>"Nama Staf"</th><th>"Alasan Pemicu Otomatis"</th></tr></thead>
                                        <tbody>
                                            {sec.into_iter().map(|r| view! {
                                                <tr>
                                                    <td><strong>{str_field(&r, "staff_name")}</strong></td>
                                                    <td><span class="qlw-badge is-warn">{str_field(&r, "reason")}</span></td>
                                                </tr>
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="qlw-table-wrap">
                                    <table class="qlw-table">
                                        <thead><tr><th>"Nama DPJP / Perawat / PPA"</th><th>"Peran Logbook"</th><th>"Unit Dominan"</th><th>"Jumlah Observasi"</th></tr></thead>
                                        <tbody>
                                            {sec.into_iter().map(|r| view! {
                                                <tr>
                                                    <td><strong>{str_field(&r, "staff_name")}</strong></td>
                                                    <td><span class="chip info">{str_field(&r, "role_field")}</span></td>
                                                    <td>{str_field(&r, "room_name")}</td>
                                                    <td class="qlw-num">{num_field(&r, "observations")}</td>
                                                </tr>
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            }.into_any()
                        }}
                    </section>
                }.into_any()
            }}
        </div>
    }
}
