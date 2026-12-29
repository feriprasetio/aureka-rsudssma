//! International Case-Mix Analytics & Top 10 per SMF UI (100% Deterministic · 0% AI)
//! Uses `aureka_engine::icd10_deterministic` directly in WASM + editable Kamus Sinonim.
use crate::connected_api::api_post;
use crate::doc_generator::download_csv;
use aureka_engine::icd10_deterministic::{
    MASTER_CODES, RawDiagnosisInput, SynonymRule, aggregate_case_mix,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;

#[component]
pub fn Icd10CaseMixPanel(
    api_origin: String,
    auth_token: String,
    raw_inputs: Vec<RawDiagnosisInput>,
) -> impl IntoView {
    let (mode, set_mode) = signal("utama".to_string());
    let (granularity, set_granularity) = signal("code".to_string());
    let (selected_smf, set_selected_smf) = signal("ALL".to_string());
    let (expanded_code, set_expanded_code) = signal(Option::<String>::None);
    let (extra_rules, set_extra_rules) = signal(Vec::<SynonymRule>::new());
    let (show_dict_modal, set_show_dict_modal) = signal(false);
    let (new_pattern, set_new_pattern) = signal(String::new());
    let (new_code, set_new_code) = signal("I63.9".to_string());
    let (notice, set_notice) = signal(Option::<String>::None);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);
    let inputs_sv = StoredValue::new(raw_inputs);

    Effect::new(move |_| {
        let o = origin_sv.get_value();
        let t = token_sv.get_value();
        if t.trim().is_empty() {
            return;
        }
        spawn_local(async move {
            if let Ok(v) = api_post(&o, &t, "/api/v1/patients/icd10-synonyms/list", json!({})).await
                && let Some(arr) = v["rows"].as_array()
            {
                let loaded: Vec<SynonymRule> = arr
                    .iter()
                    .filter_map(|r| {
                        Some(SynonymRule {
                            pattern: r["pattern"].as_str()?.to_string(),
                            icd10_code: r["icd10_code"].as_str()?.to_string(),
                            priority: r["priority"].as_i64().unwrap_or(180) as i32,
                        })
                    })
                    .collect();
                if !loaded.is_empty() {
                    set_extra_rules.set(loaded);
                }
            }
        });
    });

    let save_synonym = move |pat: String, code: String| {
        let pat_clean = pat.trim().to_lowercase();
        if pat_clean.is_empty() {
            return;
        }
        set_extra_rules.update(|list| {
            list.push(SynonymRule {
                pattern: pat_clean.clone(),
                icd10_code: code.clone(),
                priority: 220,
            });
        });
        set_notice.set(Some(format!(
            "Aturan \"{pat_clean}\" → {code} aktif seketika (0% AI)."
        )));
        let o = origin_sv.get_value();
        let t = token_sv.get_value();
        if !t.trim().is_empty() {
            spawn_local(async move {
                match api_post(
                    &o,
                    &t,
                    "/api/v1/patients/icd10-synonyms/save",
                    json!({ "pattern": pat_clean, "icd10_code": code, "priority": 220 }),
                )
                .await
                {
                    Ok(_) => set_notice.set(Some(format!(
                        "Aturan \"{pat_clean}\" → {code} tersimpan ke server (0% AI)."
                    ))),
                    Err(e) => set_notice.set(Some(format!(
                        "Aturan lokal aktif, namun gagal menyimpan ke server: {e}"
                    ))),
                }
            });
        }
    };

    view! {
        <div style="display:flex;flex-direction:column;gap:14px">
            {move || notice.get().map(|m| view! { <div class="chip success">{m}</div> })}

            {move || {
                let inputs = inputs_sv.get_value();
                let rules = extra_rules.get();
                let analytics = aggregate_case_mix(&inputs, &rules);
                let top1 = analytics.rows.first().cloned();
                let unmapped_count = analytics.unmapped.len();

                let export_main_rows: Vec<Vec<String>> = analytics
                    .rows
                    .iter()
                    .map(|r| {
                        vec![
                            r.code.clone(),
                            r.name_id.clone(),
                            r.chapter_name_id.clone(),
                            r.episodes.to_string(),
                            format!("{:.1}%", r.pct),
                            r.avg_los_days
                                .map(|d| format!("{d:.1}"))
                                .unwrap_or_else(|| "—".to_string()),
                        ]
                    })
                    .collect();

                let export_smf_rows: Vec<Vec<String>> = analytics
                    .smf_groups
                    .iter()
                    .flat_map(|g| {
                        g.top10.iter().enumerate().map(move |(i, r)| {
                            vec![
                                g.smf.clone(),
                                (i + 1).to_string(),
                                r.code.clone(),
                                r.name_id.clone(),
                                r.episodes.to_string(),
                                format!("{:.1}%", r.pct),
                                r.avg_los_days
                                    .map(|d| format!("{d:.1}"))
                                    .unwrap_or_else(|| "—".to_string()),
                            ]
                        })
                    })
                    .collect();

                view! {
                    <div class="qlw-toolbar" style="flex-wrap:wrap;gap:10px;justify-content:space-between">
                        <div class="btn-group">
                            <button type="button" class=move || if mode.get() == "utama" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_mode.set("utama".to_string())>"Diagnosa Utama"</button>
                            <button type="button" class=move || if mode.get() == "smf" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_mode.set("smf".to_string())>"10 Besar per SMF"</button>
                            <button type="button" class=move || if mode.get() == "komorbid" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_mode.set("komorbid".to_string())>"Beban Komorbid"</button>
                            <button type="button" class=move || if mode.get() == "review" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_mode.set("review".to_string())>{format!("Perlu Review ({unmapped_count})")}</button>
                        </div>
                        <div class="btn-group">
                            <button type="button" class=move || if granularity.get() == "code" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_granularity.set("code".to_string())>"Kode Spesifik (I63.9)"</button>
                            <button type="button" class=move || if granularity.get() == "group" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_granularity.set("group".to_string())>"Grup 3-Digit (I63)"</button>
                            <button type="button" class=move || if granularity.get() == "chapter" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_granularity.set("chapter".to_string())>"Bab WHO"</button>
                        </div>
                        <div class="btn-group">
                            <button type="button" class="seg-pill" on:click=move |_| set_show_dict_modal.set(true)>"Kamus Sinonim"</button>
                            <button type="button" class="seg-pill" on:click=move |_| {
                                download_csv("peta-icd10-rsud-ssma.csv", &["Kode ICD-10", "Diagnosa Standar", "Bab WHO", "Episode", "Persen", "Rerata LOS"], &export_main_rows);
                            }>"Ekspor CSV"</button>
                            <button type="button" class="seg-pill" on:click=move |_| {
                                download_csv("top10-penyakit-per-smf-rsud-ssma.csv", &["SMF", "Rank", "Kode ICD-10", "Diagnosa Standar", "Episode", "Persen SMF", "Rerata LOS"], &export_smf_rows);
                            }>"Ekspor 10 Besar SMF"</button>
                        </div>
                    </div>

                    <section class="qlw-kpi-strip">
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"Cakupan Pemetaan"</span>
                            <strong class="qlw-kpi-value is-ok">{format!("{:.1}%", analytics.coverage_pct)}</strong>
                            <span class="qlw-kpi-sub">{format!("{}/{} episode · Engine Deterministik 0% AI", analytics.mapped_episodes, analytics.total_episodes)}</span>
                        </article>
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"Diagnosa Utama #1"</span>
                            <strong class="qlw-kpi-value">{top1.as_ref().map(|t| t.code.clone()).unwrap_or_else(|| "—".to_string())}</strong>
                            <span class="qlw-kpi-sub">{top1.as_ref().map(|t| format!("{} ({} ep)", t.name_id, t.episodes)).unwrap_or_else(|| "Belum ada data".to_string())}</span>
                        </article>
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"Rerata Komorbid"</span>
                            <strong class="qlw-kpi-value">{format!("{:.2}", analytics.avg_comorbidities)}</strong>
                            <span class="qlw-kpi-sub">"Rata-rata diagnosa per episode pasien"</span>
                        </article>
                        <article class="qlw-kpi-card" style="cursor:pointer" on:click=move |_| set_mode.set("review".to_string())>
                            <span class="qlw-kpi-label">"Perlu Review Koder"</span>
                            <strong class="qlw-kpi-value is-warn">{unmapped_count}</strong>
                            <span class="qlw-kpi-sub">"Klik untuk petakan ke Kamus Sinonim"</span>
                        </article>
                    </section>

                    {match mode.get().as_str() {
                        "smf" => {
                            let smf_names: Vec<String> = analytics.smf_groups.iter().map(|g| g.smf.clone()).collect();
                            let sf = selected_smf.get();
                            let groups: Vec<_> = analytics
                                .smf_groups
                                .into_iter()
                                .filter(|g| sf == "ALL" || g.smf == sf)
                                .collect();
                            view! {
                                <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px">
                                    <h3 style="margin:0;font-size:15px">"10 Besar Penyakit per Spesialisasi / SMF"</h3>
                                    <select class="qlw-select" on:change=move |ev| set_selected_smf.set(event_target_value(&ev))>
                                        <option value="ALL">"Semua SMF (Perbandingan Grid)"</option>
                                        {smf_names.into_iter().map(|s| {
                                            let sv = s.clone();
                                            view! { <option value=sv>{s}</option> }
                                        }).collect_view()}
                                    </select>
                                </div>
                                <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(380px,1fr));gap:14px">
                                    {groups.into_iter().map(|g| view! {
                                        <section class="card" style="padding:14px">
                                            <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
                                                <strong>{g.smf}</strong>
                                                <span class="chip info">{format!("{} ep · {} kode", g.total_episodes, g.unique_codes)}</span>
                                            </div>
                                            <table class="qlw-table">
                                                <thead><tr><th>"#"</th><th>"Kode"</th><th>"Diagnosa Standar"</th><th class="qlw-num">"Ep (%)"</th><th class="qlw-num">"LOS"</th></tr></thead>
                                                <tbody>
                                                    {g.top10.into_iter().enumerate().map(|(i, r)| view! {
                                                        <tr>
                                                            <td class="qlw-num">{i + 1}</td>
                                                            <td class="qlw-num"><strong>{r.code}</strong></td>
                                                            <td>{r.name_id}</td>
                                                            <td class="qlw-num">{format!("{} ({:.0}%)", r.episodes, r.pct)}</td>
                                                            <td class="qlw-num">{r.avg_los_days.map(|d| format!("{d:.1} hr")).unwrap_or_else(|| "—".to_string())}</td>
                                                        </tr>
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        </section>
                                    }).collect_view()}
                                </div>
                            }.into_any()
                        }
                        "komorbid" => {
                            let coms = analytics.comorbidities;
                            view! {
                                <section class="card" style="padding:16px">
                                    <h3 style="margin:0 0 10px;font-size:15px">"Beban Komorbid & Diagnosa Sekunder (0% AI)"</h3>
                                    {if coms.is_empty() {
                                        view! { <p class="hint">"Belum ada diagnosa sekunder/komorbid terdeteksi pada filter ini."</p> }.into_any()
                                    } else {
                                        view! {
                                            <table class="qlw-table">
                                                <thead><tr><th>"Kode ICD-10"</th><th>"Komorbid / Riwayat"</th><th class="qlw-num">"Jumlah Episode"</th></tr></thead>
                                                <tbody>
                                                    {coms.into_iter().map(|(c, n, ep)| view! {
                                                        <tr>
                                                            <td class="qlw-num"><strong>{c}</strong></td>
                                                            <td>{n}</td>
                                                            <td class="qlw-num">{ep}</td>
                                                        </tr>
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        }.into_any()
                                    }}
                                </section>
                            }.into_any()
                        }
                        "review" => {
                            let unm = analytics.unmapped;
                            view! {
                                <section class="card" style="padding:16px">
                                    <h3 style="margin:0 0 10px;font-size:15px">"Antrean Review Koder (Teks Mentah Belum Terpetakan)"</h3>
                                    {if unm.is_empty() {
                                        view! { <div class="chip success">"Seluruh teks diagnosa sudah terpetakan 100% ke ICD-10 standar."</div> }.into_any()
                                    } else {
                                        view! {
                                            <table class="qlw-table">
                                                <thead><tr><th>"Teks Diagnosa Mentah"</th><th class="qlw-num">"Kemunculan"</th><th>"Aksi Cepat"</th></tr></thead>
                                                <tbody>
                                                    {unm.into_iter().map(|(txt, cnt)| {
                                                        let t_click = txt.clone();
                                                        view! {
                                                            <tr>
                                                                <td><strong>{txt}</strong></td>
                                                                <td class="qlw-num">{cnt}</td>
                                                                <td>
                                                                    <button type="button" class="seg-pill" on:click=move |_| {
                                                                        set_new_pattern.set(t_click.clone());
                                                                        set_show_dict_modal.set(true);
                                                                    }>"Petakan ke ICD-10 →"</button>
                                                                </td>
                                                            </tr>
                                                        }
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        }.into_any()
                                    }}
                                </section>
                            }.into_any()
                        }
                        _ => {
                            let top10: Vec<_> = analytics.rows.iter().take(10).cloned().collect();
                            let max_ep = top10.first().map(|r| r.episodes).unwrap_or(1).max(1) as f64;
                            let chapters = analytics.chapters;
                            let all_rows = analytics.rows;
                            view! {
                                <div style="display:grid;grid-template-columns:minmax(340px,60%) minmax(260px,40%);gap:14px">
                                    <section class="card" style="padding:16px">
                                        <h3 style="margin:0 0 12px;font-size:14px">"Top 10 Diagnosa Utama ICD-10 (Volume & Rerata LOS)"</h3>
                                        <div style="display:flex;flex-direction:column;gap:8px">
                                            {top10.into_iter().map(|r| {
                                                let w = ((r.episodes as f64 / max_ep) * 100.0).max(6.0);
                                                let c_click = r.code.clone();
                                                view! {
                                                    <div style="cursor:pointer" on:click=move |_| set_expanded_code.set(Some(c_click.clone()))>
                                                        <div style="display:flex;justify-content:space-between;font-size:12px;margin-bottom:3px">
                                                            <span><strong>{r.code}</strong>" · "{r.name_id}</span>
                                                            <span style="display:flex;gap:6px;align-items:center">
                                                                <strong>{format!("{} ({:.1}%)", r.episodes, r.pct)}</strong>
                                                                <span class="chip info">{r.avg_los_days.map(|d| format!("LOS {d:.1} hr")).unwrap_or_else(|| "LOS —".to_string())}</span>
                                                            </span>
                                                        </div>
                                                        <div style="height:8px;background:var(--surface-2);border-radius:4px;overflow:hidden">
                                                            <div style=format!("width:{w:.0}%;height:100%;background:var(--accent)")></div>
                                                        </div>
                                                    </div>
                                                }
                                            }).collect_view()}
                                        </div>
                                    </section>
                                    <section class="card" style="padding:16px">
                                        <h3 style="margin:0 0 12px;font-size:14px">"Distribusi Bab ICD-10 (WHO Case-Mix)"</h3>
                                        <div style="display:grid;grid-template-columns:repeat(2,1fr);gap:8px">
                                            {chapters.into_iter().enumerate().map(|(i, (ch, ep, pct))| {
                                                let bg = match i % 5 {
                                                    0 => "rgba(30,107,99,0.14)",
                                                    1 => "rgba(30,86,160,0.14)",
                                                    2 => "rgba(180,83,9,0.12)",
                                                    3 => "rgba(100,116,139,0.14)",
                                                    _ => "rgba(15,118,110,0.10)",
                                                };
                                                view! {
                                                    <div style=format!("padding:10px;border-radius:8px;background:{bg};border:1px solid var(--border)")>
                                                        <div style="font-size:11px;font-weight:600;color:var(--text)">{ch}</div>
                                                        <div style="font-size:16px;font-weight:700;margin-top:4px">{format!("{pct:.1}%")}</div>
                                                        <div style="font-size:11px;color:var(--muted)">{format!("{ep} episode")}</div>
                                                    </div>
                                                }
                                            }).collect_view()}
                                        </div>
                                    </section>
                                </div>

                                <section class="card" style="padding:16px">
                                    <h3 style="margin:0 0 10px;font-size:15px">"Peta ICD-10 Terstandar (Klik Baris untuk Drill-Down Variasi Mentah)"</h3>
                                    <div class="qlw-table-wrap">
                                        <table class="qlw-table">
                                            <thead>
                                                <tr>
                                                    <th>"KODE"</th>
                                                    <th>"DIAGNOSA STANDAR (WHO / ID)"</th>
                                                    <th>"BAB"</th>
                                                    <th class="qlw-num">"EPISODE & %"</th>
                                                    <th class="qlw-num">"RERATA LOS"</th>
                                                    <th>"VARIASI MENTAH"</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {all_rows.into_iter().map(|r| {
                                                    let code_key = r.code.clone();
                                                    let code_toggle = code_key.clone();
                                                    let code_check = code_key.clone();
                                                    let variants = r.raw_variants.clone();
                                                    let var_cnt = variants.len();
                                                    let disp_code = match granularity.get().as_str() {
                                                        "group" => r.group_3digit.clone(),
                                                        "chapter" => r.chapter_code.clone(),
                                                        _ => r.code.clone(),
                                                    };
                                                    view! {
                                                        <tr style="cursor:pointer" on:click=move |_| {
                                                            set_expanded_code.update(|cur| {
                                                                if cur.as_deref() == Some(code_toggle.as_str()) {
                                                                    *cur = None;
                                                                } else {
                                                                    *cur = Some(code_toggle.clone());
                                                                }
                                                            });
                                                        }>
                                                            <td class="qlw-num"><strong>{disp_code}</strong></td>
                                                            <td><strong>{r.name_id}</strong></td>
                                                            <td style="font-size:12px;color:var(--muted)">{r.chapter_name_id}</td>
                                                            <td class="qlw-num">{format!("{} ({:.1}%)", r.episodes, r.pct)}</td>
                                                            <td class="qlw-num">{r.avg_los_days.map(|d| format!("{d:.1} hr")).unwrap_or_else(|| "—".to_string())}</td>
                                                            <td><span class="chip info">{format!("{var_cnt} variasi ▾")}</span></td>
                                                        </tr>
                                                        {move || (expanded_code.get().as_deref() == Some(code_check.as_str())).then(|| {
                                                            let vlist = variants.clone();
                                                            view! {
                                                                <tr>
                                                                    <td colspan="6" style="background:var(--surface-2);padding:10px 14px">
                                                                        <div style="font-size:12px;color:var(--text)">
                                                                            <strong>"Variasi Teks Mentah (0% AI · Deterministik): "</strong>
                                                                            {vlist.into_iter().map(|(raw, ep, method)| {
                                                                                format!("\"{raw}\" ({ep} · {method})")
                                                                            }).collect::<Vec<_>>().join(" · ")}
                                                                        </div>
                                                                    </td>
                                                                </tr>
                                                            }
                                                        })}
                                                    }
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                </section>
                            }.into_any()
                        }
                    }}
                }
            }}

            {move || show_dict_modal.get().then(|| view! {
                <div class="doc-modal-backdrop" role="dialog" aria-modal="true">
                    <div class="card" style="width:92vw;max-width:560px;padding:20px;display:flex;flex-direction:column;gap:12px">
                        <div style="display:flex;justify-content:space-between;align-items:center">
                            <h3 style="margin:0;font-size:16px">"Kamus Sinonim ICD-10 (0% AI)"</h3>
                            <button type="button" class="seg-pill" on:click=move |_| set_show_dict_modal.set(false)>"× Tutup"</button>
                        </div>
                        <div class="form-field-group">
                            <label class="form-label">"Teks Singkatan / Typo Mentah"</label>
                            <input type="text" class="qlw-search-input" placeholder="Mis. snh hemiparese" prop:value=move || new_pattern.get() on:input=move |ev| set_new_pattern.set(event_target_value(&ev)) />
                        </div>
                        <div class="form-field-group">
                            <label class="form-label">"Kode ICD-10 Standar"</label>
                            <select class="qlw-select" on:change=move |ev| set_new_code.set(event_target_value(&ev))>
                                {MASTER_CODES.iter().map(|m| view! {
                                    <option value=m.code selected=move || new_code.get() == m.code>{format!("{} — {}", m.code, m.name_id)}</option>
                                }).collect_view()}
                            </select>
                        </div>
                        <div style="display:flex;justify-content:flex-end;gap:8px">
                            <button type="button" class="seg-pill" on:click=move |_| set_show_dict_modal.set(false)>"Batal"</button>
                            <button type="button" class="qlw-btn qlw-btn-primary" on:click=move |_| {
                                save_synonym(new_pattern.get_untracked(), new_code.get_untracked());
                                set_show_dict_modal.set(false);
                            }>"Simpan ke Kamus"</button>
                        </div>
                    </div>
                </div>
            })}
        </div>
    }
}
