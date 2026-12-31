use crate::connected_api::api_post;
use crate::doc_generator::download_csv;
use aureka_engine::icd10_deterministic::{
    MASTER_CODES, RawDiagnosisInput, SynonymRule, aggregate_case_mix,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
struct AggRow {
    key: String,
    label: String,
    chapter_name: String,
    smf: String,
    episodes: usize,
    pct: f64,
    avg_los: Option<f64>,
    raw_variants: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct UnmappedRow {
    raw_text: String,
    room_name: String,
    dpjp: String,
    episodes: usize,
    avg_los: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
struct NaraSuggestion {
    suggested_icd10: String,
    standard_name_id: String,
    confidence: u32,
    rationale: String,
}

fn scrub_phi_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut digit_run = 0usize;
    for ch in raw.chars() {
        if ch.is_ascii_digit() {
            digit_run += 1;
            if digit_run <= 3 {
                out.push(ch);
            }
        } else {
            digit_run = 0;
            out.push(ch);
        }
    }
    out.trim().to_string()
}

fn reaggregate_rows(mapped: &[Value], total_episodes: usize, granularity: &str) -> Vec<AggRow> {
    type GroupAcc = (String, String, String, usize, f64, usize, Vec<String>);
    let mut groups: BTreeMap<String, GroupAcc> = BTreeMap::new();
    for item in mapped {
        let code = item["code"].as_str().unwrap_or("—").to_string();
        let g3 = item["group_3digit"].as_str().unwrap_or(&code).to_string();
        let ch_code = item["chapter_code"].as_str().unwrap_or("—").to_string();
        let ch_name = item["chapter_name_id"].as_str().unwrap_or("—").to_string();
        let name_id = item["name_id"].as_str().unwrap_or(&code).to_string();
        let smf = item["smf"]
            .as_str()
            .unwrap_or("Umum / Lintas SMF")
            .to_string();
        let ep = item["episodes"].as_u64().unwrap_or(0) as usize;
        let los = item["avg_los_days"].as_f64().unwrap_or(0.0);
        let variants: Vec<String> = item["raw_variants"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        let (key, label) = match granularity {
            "group" => (g3.clone(), format!("Grup {g3} · {name_id}")),
            "chapter" => (format!("Bab {ch_code}"), ch_name.clone()),
            _ => (code.clone(), name_id.clone()),
        };

        let entry = groups
            .entry(key)
            .or_insert((label, ch_name, smf, 0, 0.0, 0, Vec::new()));
        entry.3 += ep;
        if los > 0.0 {
            entry.4 += los * (ep as f64);
            entry.5 += ep;
        }
        for v in variants {
            if entry.6.len() < 8 && !entry.6.contains(&v) {
                entry.6.push(v);
            }
        }
    }

    let denom = total_episodes.max(1) as f64;
    let mut rows: Vec<AggRow> = groups
        .into_iter()
        .map(
            |(key, (label, chapter_name, smf, episodes, los_sum, los_ep, raw_variants))| AggRow {
                key,
                label,
                chapter_name,
                smf,
                episodes,
                pct: (episodes as f64 / denom) * 100.0,
                avg_los: if los_ep > 0 {
                    Some(los_sum / (los_ep as f64))
                } else {
                    None
                },
                raw_variants,
            },
        )
        .collect();
    rows.sort_by(|a, b| b.episodes.cmp(&a.episodes).then_with(|| a.key.cmp(&b.key)));
    rows
}

#[component]
pub fn Icd10CaseMixPanel(
    api_origin: String,
    auth_token: String,
    year: ReadSignal<i32>,
    room_id: ReadSignal<Option<i64>>,
    month: ReadSignal<Option<i32>>,
    reload_tick: ReadSignal<u32>,
    raw_inputs: Vec<RawDiagnosisInput>,
) -> impl IntoView {
    let (mode, set_mode) = signal("utama".to_string());
    let (granularity, set_granularity) = signal("code".to_string());
    let (selected_smf, set_selected_smf) = signal("ALL".to_string());
    let (show_prefs, set_show_prefs) = signal(false);
    let (show_dict_modal, set_show_dict_modal) = signal(false);
    let (extra_rules, set_extra_rules) = signal(Vec::<SynonymRule>::new());
    let (synonym_tick, set_synonym_tick) = signal(0u32);
    let (new_pattern, set_new_pattern) = signal(String::new());
    let (new_code, set_new_code) = signal("I63.9".to_string());
    let (notice, set_notice) = signal(Option::<String>::None);
    let (rpc_data, set_rpc_data) = signal(Option::<Value>::None);
    let (rpc_err, set_rpc_err) = signal(Option::<String>::None);
    let (loading_rpc, set_loading_rpc) = signal(false);
    let (nara_loading, set_nara_loading) = signal(false);
    let (nara_suggestions, set_nara_suggestions) =
        signal(BTreeMap::<String, NaraSuggestion>::new());

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);
    let inputs_sv = StoredValue::new(raw_inputs);

    Effect::new(move |_| {
        let o = origin_sv.get_value();
        let t = token_sv.get_value();
        let _st = synonym_tick.get();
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

    Effect::new(move |_| {
        let y = year.get();
        let r = room_id.get();
        let m = month.get();
        let _rt = reload_tick.get();
        let _st = synonym_tick.get();
        let o = origin_sv.get_value();
        let t = token_sv.get_value();
        if t.trim().is_empty() {
            return;
        }
        set_loading_rpc.set(true);
        set_rpc_err.set(None);
        spawn_local(async move {
            let payload = json!({
                "profile_year": y,
                "room_id": r,
                "month": m
            });
            match api_post(&o, &t, "/api/v1/patients/pola-perawatan/diagnosis", payload).await {
                Ok(v) if v["status"].as_i64() == Some(200) => {
                    set_rpc_data.set(Some(v));
                    set_rpc_err.set(None);
                }
                Ok(v) => {
                    let st = v["status"].as_i64().unwrap_or(500);
                    let err_txt = v["error"].as_str().unwrap_or("gagal memuat diagnosa");
                    set_rpc_err.set(Some(format!(
                        "Layanan diagnosa mengembalikan status {st}: {err_txt}"
                    )));
                }
                Err(e) => {
                    set_rpc_err.set(Some(format!("Gagal memuat data diagnosa ICD-10: {e}")));
                }
            }
            set_loading_rpc.set(false);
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
            "Aturan \"{pat_clean}\" → {code} disimpan ke Kamus Sinonim."
        )));
        let o = origin_sv.get_value();
        let t = token_sv.get_value();
        if !t.trim().is_empty() {
            spawn_local(async move {
                let _ = api_post(
                    &o,
                    &t,
                    "/api/v1/patients/icd10-synonyms/save",
                    json!({ "pattern": pat_clean, "icd10_code": code, "priority": 220 }),
                )
                .await;
                set_synonym_tick.update(|n| *n += 1);
            });
        }
    };

    let ask_nara_batch = move |raw_texts: Vec<String>| {
        let cleaned: Vec<String> = raw_texts
            .into_iter()
            .take(20)
            .map(|s| scrub_phi_text(&s))
            .filter(|s| !s.is_empty())
            .collect();
        if cleaned.is_empty() {
            return;
        }
        let o = origin_sv.get_value();
        let t = token_sv.get_value();
        set_nara_loading.set(true);
        set_notice.set(Some(format!(
            "Meminta usulan pemetaan ICD-10 ke NARA AI untuk {} teks diagnosa anonim (Zero-PHI)...",
            cleaned.len()
        )));
        spawn_local(async move {
            let list_json = serde_json::to_string(&cleaned).unwrap_or_else(|_| "[]".to_string());
            let prompt = format!(
                "Anda koder medis ICD-10 RSUD. Petakan daftar teks diagnosa anonim berikut ke kode ICD-10 WHO. \
                 Balas HANYA JSON array valid tanpa markdown: \
                 [{{\"raw_text\":\"...\",\"suggested_icd10\":\"...\",\"standard_name_id\":\"...\",\"confidence\":90,\"rationale\":\"...\"}}]. \
                 Daftar: {list_json}"
            );
            match api_post(
                &o,
                &t,
                "/api/v1/nara/chat",
                json!({ "message": prompt, "mode": "icd10_coder_review" }),
            )
            .await
            {
                Ok(resp) => {
                    let reply = resp["reply"]
                        .as_str()
                        .or_else(|| resp["data"]["reply"].as_str())
                        .or_else(|| resp["answer"].as_str())
                        .unwrap_or("");
                    let start = reply.find('[');
                    let end = reply.rfind(']');
                    let mut parsed_count = 0usize;
                    if let (Some(s), Some(e)) = (start, end)
                        && e > s
                        && let Ok(arr) = serde_json::from_str::<Vec<Value>>(&reply[s..=e])
                    {
                        set_nara_suggestions.update(|map| {
                            for item in arr {
                                if let (Some(rt), Some(code)) =
                                    (item["raw_text"].as_str(), item["suggested_icd10"].as_str())
                                {
                                    map.insert(
                                        rt.to_string(),
                                        NaraSuggestion {
                                            suggested_icd10: code.to_uppercase(),
                                            standard_name_id: item["standard_name_id"]
                                                .as_str()
                                                .unwrap_or(code)
                                                .to_string(),
                                            confidence: item["confidence"].as_u64().unwrap_or(80)
                                                as u32,
                                            rationale: item["rationale"]
                                                .as_str()
                                                .unwrap_or("")
                                                .to_string(),
                                        },
                                    );
                                    parsed_count += 1;
                                }
                            }
                        });
                    }
                    set_notice.set(Some(if parsed_count > 0 {
                        format!("NARA AI mengusulkan {parsed_count} pemetaan ICD-10. Tinjau lalu klik Setujui.")
                    } else {
                        "NARA AI merespons tanpa format JSON terstruktur. Silakan petakan manual lewat Kamus Sinonim.".to_string()
                    }));
                }
                Err(e) => {
                    set_notice.set(Some(format!("Gagal menghubungi NARA AI: {e}")));
                }
            }
            set_nara_loading.set(false);
        });
    };

    view! {
        <div style="display:flex;flex-direction:column;gap:14px">
            {move || rpc_err.get().map(|m| view! { <div class="chip">{m}</div> })}
            {move || notice.get().map(|m| view! { <div class="chip success">{m}</div> })}

            {move || {
                let gran = granularity.get();
                let rpc_opt = rpc_data.get();
                let demographics = rpc_opt
                    .as_ref()
                    .and_then(|v| v.get("demographics"))
                    .cloned()
                    .unwrap_or(Value::Null);

                let (total_ep, mapped_ep, coverage_pct, agg_rows, smf_list, unmapped_rows) =
                    if let Some(v) = rpc_opt {
                        let tot = v["total_episodes"].as_u64().unwrap_or(0) as usize;
                        let map_cnt = v["mapped_episodes"].as_u64().unwrap_or(0) as usize;
                        let cov = v["coverage_pct"].as_f64().unwrap_or(0.0);
                        let mapped_arr = v["mapped"].as_array().cloned().unwrap_or_default();
                        let rows = reaggregate_rows(&mapped_arr, tot, &gran);
                        let smfs = v["by_smf"].as_array().cloned().unwrap_or_default();
                        let unm: Vec<UnmappedRow> = v["unmapped"]
                            .as_array()
                            .cloned()
                            .unwrap_or_default()
                            .into_iter()
                            .map(|u| UnmappedRow {
                                raw_text: u["raw_text"].as_str().unwrap_or("—").to_string(),
                                room_name: u["room_name"].as_str().unwrap_or("—").to_string(),
                                dpjp: u["dpjp"].as_str().unwrap_or("—").to_string(),
                                episodes: u["episodes"].as_u64().unwrap_or(0) as usize,
                                avg_los: u["avg_los_days"].as_f64(),
                            })
                            .collect();
                        (tot, map_cnt, cov, rows, smfs, unm)
                    } else {
                        let inputs = inputs_sv.get_value();
                        let rules = extra_rules.get();
                        let analytics = aggregate_case_mix(&inputs, &rules);
                        let mapped_json: Vec<Value> = analytics
                            .rows
                            .iter()
                            .map(|r| {
                                json!({
                                    "code": r.code,
                                    "group_3digit": r.group_3digit,
                                    "chapter_code": r.chapter_code,
                                    "chapter_name_id": r.chapter_name_id,
                                    "name_id": r.name_id,
                                    "smf": "Umum / Lintas SMF",
                                    "episodes": r.episodes,
                                    "avg_los_days": r.avg_los_days.unwrap_or(0.0),
                                    "raw_variants": r.raw_variants
                                })
                            })
                            .collect();
                        let rows = reaggregate_rows(&mapped_json, analytics.total_episodes as usize, &gran);
                        let smfs: Vec<Value> = analytics
                            .smf_groups
                            .iter()
                            .map(|g| {
                                json!({
                                    "smf": g.smf,
                                    "total_episodes": g.total_episodes,
                                    "top_codes": g.top10.iter().map(|c| json!({
                                        "code": c.code,
                                        "name_id": c.name_id,
                                        "episodes": c.episodes,
                                        "avg_los_days": c.avg_los_days.unwrap_or(0.0)
                                    })).collect::<Vec<_>>()
                                })
                            })
                            .collect();
                        let unm: Vec<UnmappedRow> = analytics
                            .unmapped
                            .into_iter()
                            .map(|(raw_text, episodes)| UnmappedRow {
                                raw_text,
                                room_name: "—".to_string(),
                                dpjp: "—".to_string(),
                                episodes: episodes.max(0) as usize,
                                avg_los: None,
                            })
                            .collect();
                        let cov = if analytics.total_episodes > 0 {
                            (analytics.mapped_episodes as f64 / analytics.total_episodes as f64)
                                * 100.0
                        } else {
                            0.0
                        };
                        (
                            analytics.total_episodes.max(0) as usize,
                            analytics.mapped_episodes.max(0) as usize,
                            cov,
                            rows,
                            smfs,
                            unm,
                        )
                    };

                let unmapped_count = unmapped_rows.len();
                let top1 = agg_rows.first().cloned();

                let export_main_rows: Vec<Vec<String>> = agg_rows
                    .iter()
                    .map(|r| {
                        vec![
                            r.key.clone(),
                            r.label.clone(),
                            r.chapter_name.clone(),
                            r.episodes.to_string(),
                            format!("{:.1}%", r.pct),
                            r.avg_los
                                .map(|d| format!("{d:.1}"))
                                .unwrap_or_else(|| "—".to_string()),
                        ]
                    })
                    .collect();

                let export_smf_rows: Vec<Vec<String>> = smf_list
                    .iter()
                    .flat_map(|g| {
                        let smf_name = g["smf"].as_str().unwrap_or("—").to_string();
                        g["top_codes"]
                            .as_array()
                            .cloned()
                            .unwrap_or_default()
                            .into_iter()
                            .enumerate()
                            .map(move |(i, c)| {
                                vec![
                                    smf_name.clone(),
                                    (i + 1).to_string(),
                                    c["code"].as_str().unwrap_or("—").to_string(),
                                    c["name_id"].as_str().unwrap_or("—").to_string(),
                                    c["episodes"].as_u64().unwrap_or(0).to_string(),
                                ]
                            })
                    })
                    .collect();

                let top_unmapped_texts: Vec<String> = unmapped_rows
                    .iter()
                    .take(20)
                    .map(|u| u.raw_text.clone())
                    .collect();

                view! {
                    <div style="display:grid;gap:12px;grid-template-columns:repeat(auto-fit,minmax(200px,1fr))">
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                            <span style="font-size:11px;color:var(--muted)">"Total Episode Diagnosa"</span>
                            <strong style="font-size:20px;line-height:1.2">{total_ep}</strong>
                            <span style="font-size:11px;color:var(--muted)">{if loading_rpc.get() { "Memuat seluruh episode..." } else { "100% episode aktual (tanpa batas)" }}</span>
                        </div>
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                            <span style="font-size:11px;color:var(--muted)">"Terpetakan ICD-10"</span>
                            <strong style="font-size:20px;line-height:1.2">{format!("{coverage_pct:.1}%")}</strong>
                            <span style="font-size:11px;color:var(--muted)">{format!("{mapped_ep} dari {total_ep} episode")}</span>
                        </div>
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                            <span style="font-size:11px;color:var(--muted)">"Diagnosa Terbanyak"</span>
                            <strong style="font-size:16px;line-height:1.2">
                                {top1.as_ref().map(|r| r.key.clone()).unwrap_or_else(|| "—".to_string())}
                            </strong>
                            <span style="font-size:11px;color:var(--muted)">
                                {top1.as_ref().map(|r| format!("{} ({} ep)", r.label, r.episodes)).unwrap_or_else(|| "Belum ada data".to_string())}
                            </span>
                        </div>
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                            <span style="font-size:11px;color:var(--muted)">"Perlu Review Koder"</span>
                            <strong style="font-size:20px;line-height:1.2">{unmapped_count}</strong>
                            <span style="font-size:11px;color:var(--muted)">"Teks mentah belum terpetakan"</span>
                        </div>
                    </div>

                    <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;flex-wrap:wrap;position:relative">
                        <div style="display:flex;gap:6px;flex-wrap:wrap">
                            <button type="button" class=move || if mode.get() == "utama" { "btn primary" } else { "btn" } on:click=move |_| set_mode.set("utama".to_string())>"Diagnosa Utama"</button>
                            <button type="button" class=move || if mode.get() == "smf" { "btn primary" } else { "btn" } on:click=move |_| set_mode.set("smf".to_string())>"10 Besar per SMF"</button>
                            <button type="button" class=move || if mode.get() == "komorbid" { "btn primary" } else { "btn" } on:click=move |_| set_mode.set("komorbid".to_string())>"Beban Komorbid"</button>
                            <button type="button" class=move || if mode.get() == "review" { "btn primary" } else { "btn" } on:click=move |_| set_mode.set("review".to_string())>{format!("Perlu Review ({unmapped_count})")}</button>
                        </div>

                        <div style="position:relative">
                            <button type="button" class="btn" on:click=move |_| set_show_prefs.update(|v| *v = !*v)>
                                "Preferensi Halaman ▾"
                            </button>
                            {move || show_prefs.get().then(|| {
                                let em = export_main_rows.clone();
                                let es = export_smf_rows.clone();
                                view! {
                                    <div class="card" style="position:absolute;right:0;top:calc(100% + 6px);z-index:40;min-width:250px;padding:12px;display:flex;flex-direction:column;gap:10px">
                                        <div>
                                            <label style="display:block;font-size:11px;color:var(--muted);margin-bottom:4px">"Tingkat Pengelompokan"</label>
                                            <select
                                                class="input"
                                                style="width:100%"
                                                prop:value=move || granularity.get()
                                                on:change=move |ev| set_granularity.set(event_target_value(&ev))
                                            >
                                                <option value="code">"Kode Spesifik"</option>
                                                <option value="group">"Grup 3-Digit"</option>
                                                <option value="chapter">"Bab WHO"</option>
                                            </select>
                                        </div>
                                        <button type="button" class="btn" style="text-align:left" on:click=move |_| {
                                            set_show_prefs.set(false);
                                            set_show_dict_modal.set(true);
                                        }>"Kamus Sinonim"</button>
                                        <button type="button" class="btn" style="text-align:left" on:click=move |_| {
                                            set_show_prefs.set(false);
                                            download_csv("peta_icd10_rsud_ssma.csv", &["Kode/Grup", "Nama Diagnosa", "Bab WHO", "Episode", "Persen", "Rata LOS"], &em);
                                        }>"Ekspor CSV (Peta ICD-10)"</button>
                                        <button type="button" class="btn" style="text-align:left" on:click=move |_| {
                                            set_show_prefs.set(false);
                                            download_csv("top10_smf_rsud_ssma.csv", &["SMF", "Peringkat", "Kode ICD-10", "Nama Diagnosa", "Episode"], &es);
                                        }>"Ekspor 10 Besar SMF"</button>
                                    </div>
                                }
                            })}
                        </div>
                    </div>

                    {move || match mode.get().as_str() {
                        "utama" => {
                            let rows_view = agg_rows.clone();
                            let top10_bars: Vec<AggRow> = rows_view.iter().take(10).cloned().collect();
                            let max_ep = top10_bars.iter().map(|r| r.episodes).max().unwrap_or(1).max(1);
                            view! {
                                <div style="display:flex;flex-direction:column;gap:14px">
                                    <section class="card" style="padding:14px;display:flex;flex-direction:column;gap:8px">
                                        <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:6px">
                                            <h4 style="margin:0;font-size:14px">"Grafik Top 10 Diagnosa / ICD-10"</h4>
                                            <span style="font-size:11px;color:var(--muted)">"Berdasarkan jumlah episode aktual"</span>
                                        </div>
                                        {if top10_bars.is_empty() {
                                            view! { <div style="padding:14px;text-align:center;color:var(--muted);font-size:12px">"Belum ada data diagnosa pada filter aktif."</div> }.into_any()
                                        } else {
                                            view! {
                                                <div style="display:flex;flex-direction:column;gap:7px">
                                                    {top10_bars.into_iter().map(|r| {
                                                        let w = ((r.episodes as f64 / max_ep as f64) * 100.0).clamp(0.0, 100.0);
                                                        let los_txt = r.avg_los.map(|d| format!(" · {d:.1} hr")).unwrap_or_default();
                                                        let title_txt = format!("{} · {}", r.key, r.label);
                                                        view! {
                                                            <div style="display:grid;grid-template-columns:minmax(140px,260px) 1fr 140px;gap:8px;align-items:center;font-size:12px">
                                                                <span style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis" title=title_txt>
                                                                    <strong>{r.key}</strong>
                                                                    {format!(" · {}", r.label)}
                                                                </span>
                                                                <div style="height:10px;background:var(--border);border-radius:4px;overflow:hidden">
                                                                    <div style=format!("height:100%;width:{w:.1}%;background:var(--accent)")></div>
                                                                </div>
                                                                <span class="qlw-num" style="font-size:11px">
                                                                    <strong>{r.episodes}</strong>
                                                                    {format!(" ({:.1}%){los_txt}", r.pct)}
                                                                </span>
                                                            </div>
                                                        }
                                                    }).collect_view()}
                                                </div>
                                            }.into_any()
                                        }}
                                    </section>

                                    <div class="qlw-table-wrap">
                                        <table class="qlw-table">
                                            <thead>
                                                <tr>
                                                    <th>"Kode / Grup"</th>
                                                    <th>"Nama Diagnosa Standar"</th>
                                                    <th>"Bab WHO"</th>
                                                    <th class="qlw-num">"Episode"</th>
                                                    <th class="qlw-num">"Proporsi"</th>
                                                    <th class="qlw-num">"Rata LOS"</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {if rows_view.is_empty() {
                                                    view! { <tr><td colspan="6" style="text-align:center;color:var(--muted)">"Belum ada data diagnosa pada filter aktif."</td></tr> }.into_any()
                                                } else {
                                                    rows_view.into_iter().map(|r| view! {
                                                        <tr>
                                                            <td><strong>{r.key}</strong></td>
                                                            <td>
                                                                <div>{r.label}</div>
                                                                {(!r.raw_variants.is_empty()).then(|| view! {
                                                                    <div style="font-size:11px;color:var(--muted)">{format!("Varian: {}", r.raw_variants.join(", "))}</div>
                                                                })}
                                                            </td>
                                                            <td style="font-size:12px;color:var(--muted)">{r.chapter_name}</td>
                                                            <td class="qlw-num"><strong>{r.episodes}</strong></td>
                                                            <td class="qlw-num">{format!("{:.1}%", r.pct)}</td>
                                                            <td class="qlw-num">{r.avg_los.map(|d| format!("{d:.1} hr")).unwrap_or_else(|| "—".to_string())}</td>
                                                        </tr>
                                                    }).collect_view().into_any()
                                                }}
                                            </tbody>
                                        </table>
                                    </div>
                                </div>
                            }.into_any()
                        }
                        "smf" => {
                            let smfs_view = smf_list.clone();
                            let active_smf = selected_smf.get();
                            let smf_names: Vec<String> = smfs_view
                                .iter()
                                .filter_map(|g| g["smf"].as_str().map(|s| s.to_string()))
                                .collect();
                            let filtered_smfs: Vec<Value> = smfs_view
                                .into_iter()
                                .filter(|g| active_smf == "ALL" || g["smf"].as_str() == Some(active_smf.as_str()))
                                .collect();
                            view! {
                                <div style="display:flex;flex-direction:column;gap:12px">
                                    <div style="display:flex;gap:8px;align-items:center;flex-wrap:wrap">
                                        <span style="font-size:12px;color:var(--muted)">"Filter SMF:"</span>
                                        <select class="input" prop:value=move || selected_smf.get() on:change=move |ev| set_selected_smf.set(event_target_value(&ev))>
                                            <option value="ALL">"Semua SMF"</option>
                                            {smf_names.into_iter().map(|n| {
                                                let n_val = n.clone();
                                                view! { <option value=n_val>{n}</option> }
                                            }).collect_view()}
                                        </select>
                                    </div>
                                    <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(320px,1fr));gap:12px">
                                        {if filtered_smfs.is_empty() {
                                            view! { <div class="card" style="padding:14px;color:var(--muted)">"Belum ada data SMF pada filter aktif."</div> }.into_any()
                                        } else {
                                            filtered_smfs.into_iter().map(|g| {
                                                let smf_title = g["smf"].as_str().unwrap_or("—").to_string();
                                                let smf_ep = g["total_episodes"].as_u64().unwrap_or(0);
                                                let top_codes = g["top_codes"].as_array().cloned().unwrap_or_default();
                                                view! {
                                                    <section class="card" style="padding:12px">
                                                        <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px">
                                                            <strong style="font-size:13px">{smf_title}</strong>
                                                            <span style="font-size:12px;color:var(--muted)">{format!("{smf_ep} episode")}</span>
                                                        </div>
                                                        <table class="qlw-table">
                                                            <thead><tr><th>"#"</th><th>"ICD-10"</th><th>"Diagnosa"</th><th class="qlw-num">"Ep"</th></tr></thead>
                                                            <tbody>
                                                                {top_codes.into_iter().enumerate().map(|(i, c)| view! {
                                                                    <tr>
                                                                        <td>{i + 1}</td>
                                                                        <td><strong>{c["code"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                                        <td>{c["name_id"].as_str().unwrap_or("—").to_string()}</td>
                                                                        <td class="qlw-num">{c["episodes"].as_u64().unwrap_or(0)}</td>
                                                                    </tr>
                                                                }).collect_view()}
                                                            </tbody>
                                                        </table>
                                                    </section>
                                                }
                                            }).collect_view().into_any()
                                        }}
                                    </div>
                                </div>
                            }.into_any()
                        }
                        "komorbid" => {
                            let rows_view: Vec<AggRow> = agg_rows.iter().take(15).cloned().collect();
                            view! {
                                <section class="card" style="padding:14px">
                                    <h4 style="margin:0 0 8px">"Distribusi Beban Kasus & Kompleksitas (Top 15)"</h4>
                                    <div class="qlw-table-wrap">
                                        <table class="qlw-table">
                                            <thead><tr><th>"Kode"</th><th>"Diagnosa"</th><th>"SMF Dominan"</th><th class="qlw-num">"Episode"</th><th class="qlw-num">"Rata LOS"</th></tr></thead>
                                            <tbody>
                                                {rows_view.into_iter().map(|r| view! {
                                                    <tr>
                                                        <td><strong>{r.key}</strong></td>
                                                        <td>{r.label}</td>
                                                        <td>{r.smf}</td>
                                                        <td class="qlw-num">{r.episodes}</td>
                                                        <td class="qlw-num">{r.avg_los.map(|d| format!("{d:.1} hr")).unwrap_or_else(|| "—".to_string())}</td>
                                                    </tr>
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                </section>
                            }.into_any()
                        }
                        _ => {
                            let unm_view = unmapped_rows.clone();
                            let batch_texts = top_unmapped_texts.clone();
                            let batch_empty = batch_texts.is_empty();
                            let sugg_map = nara_suggestions.get();
                            let high_conf_pairs: Vec<(String, String)> = sugg_map
                                .iter()
                                .filter(|(_, s)| s.confidence >= 85)
                                .map(|(k, s)| (k.clone(), s.suggested_icd10.clone()))
                                .collect();
                            let high_conf_len = high_conf_pairs.len();

                            view! {
                                <div style="display:flex;flex-direction:column;gap:10px">
                                    <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;flex-wrap:wrap">
                                        <span style="font-size:12px;color:var(--muted)">"Teks diagnosa anonim yang belum cocok dengan kamus deterministik / pg_trgm."</span>
                                        <div style="display:flex;gap:8px;flex-wrap:wrap">
                                            <button
                                                type="button"
                                                class="btn primary"
                                                disabled=move || nara_loading.get() || batch_empty
                                                on:click=move |_| ask_nara_batch(batch_texts.clone())
                                            >
                                                {move || if nara_loading.get() { "Memproses NARA AI..." } else { "Bantu Petakan dengan NARA AI" }}
                                            </button>
                                            {(high_conf_len > 0).then(move || {
                                                let pairs = high_conf_pairs.clone();
                                                view! {
                                                    <button
                                                        type="button"
                                                        class="btn"
                                                        on:click=move |_| {
                                                            for (pat, code) in pairs.clone() {
                                                                save_synonym(pat, code);
                                                            }
                                                        }
                                                    >
                                                        {format!("Setujui Semua Keyakinan Tinggi ≥ 85% ({high_conf_len})")}
                                                    </button>
                                                }
                                            })}
                                        </div>
                                    </div>

                                    <div class="qlw-table-wrap">
                                        <table class="qlw-table">
                                            <thead>
                                                <tr>
                                                    <th>"Teks Diagnosa Mentah"</th>
                                                    <th>"Unit"</th>
                                                    <th class="qlw-num">"Episode"</th>
                                                    <th>"Usulan NARA AI"</th>
                                                    <th>"Aksi"</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {if unm_view.is_empty() {
                                                    view! { <tr><td colspan="5" style="text-align:center;color:var(--muted)">"Semua diagnosa pada filter aktif telah terpetakan."</td></tr> }.into_any()
                                                } else {
                                                    unm_view.into_iter().map(|u| {
                                                        let raw = u.raw_text.clone();
                                                        let raw_ask = raw.clone();
                                                        let sugg = sugg_map.get(&scrub_phi_text(&raw)).or_else(|| sugg_map.get(&raw)).cloned();
                                                        view! {
                                                            <tr>
                                                                <td><strong>{raw.clone()}</strong></td>
                                                                <td style="font-size:12px;color:var(--muted)">{u.room_name}</td>
                                                                <td class="qlw-num">{u.episodes}</td>
                                                                <td>
                                                                    {match sugg.clone() {
                                                                        Some(s) => view! {
                                                                            <div>
                                                                                <strong>{format!("{} · {}", s.suggested_icd10, s.standard_name_id)}</strong>
                                                                                <div style="font-size:11px;color:var(--muted)">{format!("Keyakinan {}% · {}", s.confidence, s.rationale)}</div>
                                                                            </div>
                                                                        }.into_any(),
                                                                        None => view! { <span style="color:var(--muted)">"—"</span> }.into_any(),
                                                                    }}
                                                                </td>
                                                                <td>
                                                                    <div style="display:flex;gap:6px;flex-wrap:wrap">
                                                                        {match sugg {
                                                                            Some(s) => {
                                                                                let pat = raw.clone();
                                                                                let code = s.suggested_icd10.clone();
                                                                                view! {
                                                                                    <button type="button" class="btn primary" on:click=move |_| save_synonym(pat.clone(), code.clone())>
                                                                                        "Setujui & Simpan ke Kamus"
                                                                                    </button>
                                                                                }.into_any()
                                                                            }
                                                                            None => view! {
                                                                                <button type="button" class="btn" on:click=move |_| ask_nara_batch(vec![raw_ask.clone()])>
                                                                                    "Tanya NARA AI"
                                                                                </button>
                                                                            }.into_any(),
                                                                        }}
                                                                    </div>
                                                                </td>
                                                            </tr>
                                                        }
                                                    }).collect_view().into_any()
                                                }}
                                            </tbody>
                                        </table>
                                    </div>
                                </div>
                            }.into_any()
                        }
                    }}

                    {
                        let age_rec = demographics["age_recorded"].as_u64().unwrap_or(0);
                        let age_unrec = demographics["age_unrecorded"].as_u64().unwrap_or(0);
                        let gen_rec = demographics["gender_recorded"].as_u64().unwrap_or(0);
                        let gen_unrec = demographics["gender_unrecorded"].as_u64().unwrap_or(0);
                        let age_groups = demographics["age_groups"].as_array().cloned().unwrap_or_default();
                        let max_age = age_groups.iter().map(|g| g["count"].as_u64().unwrap_or(0)).max().unwrap_or(1).max(1);
                        let gender_rows = demographics["gender"].as_array().cloned().unwrap_or_default();
                        let max_gen = gender_rows.iter().map(|g| g["count"].as_u64().unwrap_or(0)).max().unwrap_or(1).max(1);
                        view! {
                            <section class="card" style="padding:16px;display:flex;flex-direction:column;gap:12px">
                                <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px">
                                    <h4 style="margin:0;font-size:15px">"Sebaran Demografi Pasien (Kelompok Usia & Jenis Kelamin)"</h4>
                                    <span style="font-size:11px;color:var(--muted)">"Data aktual episode Indikator Mutu (tanpa angka dummy)"</span>
                                </div>
                                <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:16px">
                                    <div style="display:flex;flex-direction:column;gap:7px">
                                        <div style="display:flex;justify-content:space-between;font-size:12px;color:var(--muted)">
                                            <strong>"Kelompok Usia"</strong>
                                            <span>{format!("Tercatat {age_rec} · Belum terisi {age_unrec}")}</span>
                                        </div>
                                        {if age_rec == 0 {
                                            view! { <div style="padding:12px;text-align:center;color:var(--muted);font-size:12px">"Belum ada data usia pada filter aktif."</div> }.into_any()
                                        } else {
                                            view! {
                                                <div style="display:flex;flex-direction:column;gap:6px">
                                                    {age_groups.into_iter().map(|g| {
                                                        let lbl = g["label"].as_str().unwrap_or("—").to_string();
                                                        let cnt = g["count"].as_u64().unwrap_or(0);
                                                        let w = ((cnt as f64 / max_age as f64) * 100.0).clamp(0.0, 100.0);
                                                        let pct = (cnt as f64 / age_rec.max(1) as f64) * 100.0;
                                                        view! {
                                                            <div style="display:grid;grid-template-columns:138px 1fr 84px;gap:8px;align-items:center;font-size:12px">
                                                                <span>{lbl}</span>
                                                                <div style="height:8px;background:var(--border);border-radius:4px;overflow:hidden">
                                                                    <div style=format!("height:100%;width:{w:.1}%;background:var(--accent)")></div>
                                                                </div>
                                                                <span class="qlw-num">{format!("{cnt} ({pct:.0}%)")}</span>
                                                            </div>
                                                        }
                                                    }).collect_view()}
                                                </div>
                                            }.into_any()
                                        }}
                                    </div>

                                    <div style="display:flex;flex-direction:column;gap:7px">
                                        <div style="display:flex;justify-content:space-between;font-size:12px;color:var(--muted)">
                                            <strong>"Jenis Kelamin"</strong>
                                            <span>{format!("Tercatat {gen_rec} · Belum terisi {gen_unrec}")}</span>
                                        </div>
                                        {if gen_rec == 0 {
                                            view! { <div style="padding:12px;text-align:center;color:var(--muted);font-size:12px">"Belum ada data jenis kelamin pada filter aktif."</div> }.into_any()
                                        } else {
                                            view! {
                                                <div style="display:flex;flex-direction:column;gap:6px">
                                                    {gender_rows.into_iter().map(|g| {
                                                        let lbl = g["label"].as_str().unwrap_or("—").to_string();
                                                        let cnt = g["count"].as_u64().unwrap_or(0);
                                                        let w = ((cnt as f64 / max_gen as f64) * 100.0).clamp(0.0, 100.0);
                                                        let pct = (cnt as f64 / gen_rec.max(1) as f64) * 100.0;
                                                        view! {
                                                            <div style="display:grid;grid-template-columns:100px 1fr 84px;gap:8px;align-items:center;font-size:12px">
                                                                <span>{lbl}</span>
                                                                <div style="height:8px;background:var(--border);border-radius:4px;overflow:hidden">
                                                                    <div style=format!("height:100%;width:{w:.1}%;background:var(--accent)")></div>
                                                                </div>
                                                                <span class="qlw-num">{format!("{cnt} ({pct:.0}%)")}</span>
                                                            </div>
                                                        }
                                                    }).collect_view()}
                                                </div>
                                            }.into_any()
                                        }}
                                    </div>
                                </div>
                            </section>
                        }
                    }
                }
            }}

            {move || show_dict_modal.get().then(|| view! {
                <div class="modal-backdrop" on:click=move |_| set_show_dict_modal.set(false)>
                    <div class="card" style="max-width:540px;width:94%" on:click=move |ev| ev.stop_propagation()>
                        <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:12px">
                            <h3 style="margin:0">"Kamus Sinonim ICD-10"</h3>
                            <button type="button" class="btn" on:click=move |_| set_show_dict_modal.set(false)>"Tutup"</button>
                        </div>
                        <div style="display:flex;flex-direction:column;gap:10px">
                            <input
                                type="text"
                                class="input"
                                placeholder="Pola teks diagnosa (mis. snh, stemi anterior)"
                                prop:value=move || new_pattern.get()
                                on:input=move |ev| set_new_pattern.set(event_target_value(&ev))
                            />
                            <select
                                class="input"
                                prop:value=move || new_code.get()
                                on:change=move |ev| set_new_code.set(event_target_value(&ev))
                            >
                                {MASTER_CODES.iter().map(|m| view! {
                                    <option value=m.code>{format!("{} — {}", m.code, m.name_id)}</option>
                                }).collect_view()}
                            </select>
                            <button
                                type="button"
                                class="btn primary"
                                on:click=move |_| {
                                    let p = new_pattern.get();
                                    let c = new_code.get();
                                    save_synonym(p, c);
                                    set_new_pattern.set(String::new());
                                }
                            >"Simpan Aturan Sinonim"</button>
                        </div>
                    </div>
                </div>
            })}
        </div>
    }
}
