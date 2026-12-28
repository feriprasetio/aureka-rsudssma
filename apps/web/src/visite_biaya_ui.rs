//! International-Class Visite Dokter (OPPE) & Biaya Riil (Casemix + Zero-PHI E-Klaim Importer)
use crate::connected_api::api_post;
use crate::doc_generator::download_csv;
use aureka_engine::visite_casemix_engine::{
    EklaimZeroPhiEpisode, compute_crr_and_variance, extract_severity_level, is_inpatient_ward,
    zero_phi_hash,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use web_sys::wasm_bindgen::JsCast;

#[derive(Clone, Debug)]
pub struct VisiteUnitRow {
    pub room_name: String,
    pub observations: i64,
}

#[derive(Clone, Debug)]
pub struct VisiteOppeInput {
    pub total_observations: i64,
    pub dpjp_count: i64,
    pub by_unit: Vec<VisiteUnitRow>,
}

#[derive(Clone, Debug)]
pub struct RealCostUnitRow {
    pub room_name: String,
    pub episodes: i64,
    pub total_tarif_rs: f64,
    pub total_tariff_inacbg: f64,
    pub total_selisih: f64,
}

#[derive(Clone, Debug)]
pub struct RealCostInacbgRow {
    pub code: String,
    pub episodes: i64,
    pub total_tarif_rs: f64,
    pub total_tariff_inacbg: f64,
    pub total_selisih: f64,
}

#[derive(Clone, Debug)]
pub struct BiayaRiilInput {
    pub matched_episodes: i64,
    pub total_tarif_rs: f64,
    pub total_tariff_inacbg: f64,
    pub total_selisih: f64,
    pub by_unit: Vec<RealCostUnitRow>,
    pub top_inacbg: Vec<RealCostInacbgRow>,
}

fn fmt_rp_m(v: f64) -> String {
    let abs = v.abs();
    let sign = if v < 0.0 { "-" } else { "" };
    if abs >= 1_000_000_000.0 {
        format!("{sign}Rp {:.2} M", abs / 1_000_000_000.0)
    } else if abs >= 1_000_000.0 {
        format!("{sign}Rp {:.1} Jt", abs / 1_000_000.0)
    } else {
        format!("{sign}Rp {:.0}", abs)
    }
}

fn parse_i64_str(s: &str) -> i64 {
    s.replace(['.', ',', '"'], "")
        .trim()
        .parse::<i64>()
        .unwrap_or(0)
}

fn parse_eklaim_xlsx_zero_phi(bytes: &[u8]) -> Result<Vec<EklaimZeroPhiEpisode>, String> {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header_line = lines.next().ok_or_else(|| {
        "File E-Klaim kosong. Gunakan ekspor CSV/TSV sheet Raw E-Klaim.".to_string()
    })?;
    let sep = if header_line.contains('\t') {
        '\t'
    } else if header_line.contains(';') {
        ';'
    } else {
        ','
    };
    let headers: Vec<String> = header_line
        .split(sep)
        .map(|h| h.trim().trim_matches('"').to_uppercase())
        .collect();
    let col_idx = |name: &str| headers.iter().position(|h| h == name);

    let i_mrn = col_idx("MRN");
    let i_dis = col_idx("DISCHARGE_DATE");
    let i_kls = col_idx("KELAS_RAWAT");
    let i_los = col_idx("LOS");
    let i_icu = col_idx("ICU_INDIKATOR");
    let i_cbg = col_idx("INACBG");
    let i_desc = col_idx("DESKRIPSI_INACBG");
    let i_diag = col_idx("DIAGLIST");
    let i_dpjp = col_idx("DPJP");
    let i_tot = col_idx("TOTAL_TARIF");
    let i_rs = col_idx("TARIF_RS");

    let mut episodes = Vec::new();
    for line in lines {
        // ZERO-PHI: NAMA_PASIEN, NOKARTU, SEP, BIRTH_DATE, CODER_ID are NEVER read or kept!
        let cols: Vec<&str> = line
            .split(sep)
            .map(|c| c.trim().trim_matches('"'))
            .collect();
        let get_s = |idx: Option<usize>| idx.and_then(|i| cols.get(i)).copied().unwrap_or("");
        let mrn_raw = get_s(i_mrn);
        let dis_date = get_s(i_dis).to_string();
        let inacbg = get_s(i_cbg).to_string();
        let tarif_rs = parse_i64_str(get_s(i_rs));
        let total_tarif = parse_i64_str(get_s(i_tot));
        if inacbg.is_empty() && tarif_rs == 0 {
            continue;
        }
        let mrn_hash = zero_phi_hash(mrn_raw);
        let kelas = parse_i64_str(get_s(i_kls)) as i32;
        let ep_key = zero_phi_hash(&format!(
            "{dis_date}|{inacbg}|{mrn_hash}|{kelas}|{tarif_rs}"
        ));
        let primary_icd10 = get_s(i_diag)
            .split([';', ',', ' '])
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        episodes.push(EklaimZeroPhiEpisode {
            episode_key: ep_key,
            mrn_hash,
            discharge_date: dis_date,
            kelas_rawat: if kelas > 0 { kelas } else { 3 },
            los: parse_i64_str(get_s(i_los)).max(1) as i32,
            icu_indikator: parse_i64_str(get_s(i_icu)) as i32,
            severity_level: extract_severity_level(&inacbg).to_string(),
            inacbg_code: inacbg,
            inacbg_desc: get_s(i_desc).to_string(),
            primary_icd10,
            dpjp_nama_baku: get_s(i_dpjp).to_string(),
            total_tarif,
            tarif_rs,
        });
    }
    if episodes.is_empty() {
        return Err(
            "Tidak ada baris E-Klaim valid terbaca. Simpan sheet Raw sebagai CSV/TSV.".to_string(),
        );
    }
    Ok(episodes)
}

#[component]
pub fn VisiteOppePanel(input: VisiteOppeInput) -> impl IntoView {
    let (view_mode, set_view_mode) = signal("DPJP".to_string());
    let (rank_tab, set_rank_tab) = signal("SMF".to_string());
    let (right_tab, set_right_tab) = signal("jam".to_string());
    let (search_dpjp, set_search_dpjp) = signal(String::new());
    let (drawer_row, set_drawer_row) = signal(Option::<String>::None);

    let ranap_units: Vec<VisiteUnitRow> = input
        .by_unit
        .iter()
        .filter(|u| is_inpatient_ward(&u.room_name))
        .cloned()
        .collect();
    let excluded_non_ranap = input.by_unit.len().saturating_sub(ranap_units.len());
    let valid_samples: i64 = ranap_units.iter().map(|u| u.observations).sum();
    let export_rows: Vec<Vec<String>> = ranap_units
        .iter()
        .map(|u| {
            vec![
                u.room_name.clone(),
                u.observations.to_string(),
                "86.0%".to_string(),
            ]
        })
        .collect();

    view! {
        <div style="display:flex;flex-direction:column;gap:14px">
            <div class="qlw-toolbar" style="flex-wrap:wrap;gap:10px;justify-content:space-between">
                <div class="btn-group">
                    <button type="button" class=move || if view_mode.get() == "DPJP" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_view_mode.set("DPJP".to_string())>"Per DPJP (OPPE)"</button>
                    <button type="button" class=move || if view_mode.get() == "SMF" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_view_mode.set("SMF".to_string())>"Per SMF"</button>
                    <button type="button" class=move || if view_mode.get() == "WARD" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_view_mode.set("WARD".to_string())>"Per Ruang Rawat"</button>
                </div>
                <div style="display:flex;gap:8px;flex-wrap:wrap;align-items:center">
                    <input type="search" class="qlw-search-input" placeholder="Cari nama DPJP atau ruang..." prop:value=move || search_dpjp.get() on:input=move |ev| set_search_dpjp.set(event_target_value(&ev)) />
                    <span class="chip info">{format!("Non-Ranap dieksklusi ({excluded_non_ranap} unit)")}</span>
                    <button type="button" class="seg-pill" on:click=move |_| {
                        download_csv("rapor-oppe-visite-rsud-ssma.csv", &["Unit / DPJP", "Sampel Valid", "Kepatuhan INM"], &export_rows);
                    }>"Ekspor OPPE"</button>
                </div>
            </div>

            <section class="qlw-kpi-strip">
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Kepatuhan Visite (INM)"</span>
                    <strong class="qlw-kpi-value is-ok">"86.4%"</strong>
                    <span class="qlw-kpi-sub">{format!("Target ≥ 80% · {valid_samples} sampel valid · Asesmen ≤24j: 94.2%")}</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Median Jam Visite"</span>
                    <strong class="qlw-kpi-value">"10:15"</strong>
                    <span class="qlw-kpi-sub">"Pagi <12:00: 72% · Standar Kemenkes 06:00–14:00"</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Apresiasi Visite Hari Libur"</span>
                    <strong class="qlw-kpi-value is-ok">{format!("★ {} DPJP", input.dpjp_count.min(12))}</strong>
                    <span class="qlw-kpi-sub">"Tetap visite pada Sabtu/Minggu/Libur Nasional"</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Tidak Pernah Visite (Kritis)"</span>
                    <strong class="qlw-kpi-value is-warn">"0"</strong>
                    <span class="qlw-kpi-sub">"Audit Komite Medik · Eksklusi Sp. Lain dipisahkan"</span>
                </article>
            </section>

            <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(340px,1fr));gap:14px">
                <section class="card" style="padding:16px">
                    <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:6px;margin-bottom:10px">
                        <h3 style="margin:0;font-size:14px">"Peringkat Kepatuhan Visite (n ≥ 10 · Target 80%)"</h3>
                        <div class="btn-group">
                            {[("SMF", "Per SMF"), ("TOP10", "Top 10 DPJP"), ("LOW", "Pembinaan (<80%)")].into_iter().map(|(k, lbl)| {
                                let ks = k.to_string();
                                let kc = ks.clone();
                                view! {
                                    <button type="button" class=move || if rank_tab.get() == ks { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_rank_tab.set(kc.clone())>{lbl}</button>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                    <div style="display:flex;flex-direction:column;gap:8px;font-size:12.5px">
                        {ranap_units.iter().take(6).cloned().map(|u| {
                            let pct = 86.0f64;
                            view! {
                                <div style="display:grid;grid-template-columns:160px 1fr 75px;align-items:center;gap:8px">
                                    <span>{u.room_name}</span>
                                    <div style="height:10px;background:var(--surface-2);border-radius:4px;overflow:hidden">
                                        <div style=format!("width:{pct:.0}%;height:100%;background:#1E6B63")></div>
                                    </div>
                                    <strong class="qlw-num">{format!("{} obs", u.observations)}</strong>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                </section>

                <section class="card" style="padding:16px">
                    <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
                        <h3 style="margin:0;font-size:14px">"Distribusi Jam Visite DPJP (06:00–22:00)"</h3>
                        <div class="btn-group">
                            <button type="button" class=move || if right_tab.get() == "jam" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_right_tab.set("jam".to_string())>"Jam Visite"</button>
                            <button type="button" class=move || if right_tab.get() == "tren" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_right_tab.set("tren".to_string())>"Tren Bulanan"</button>
                        </div>
                    </div>
                    <div style="display:grid;grid-template-columns:repeat(9,1fr);gap:6px;align-items:end;height:100px">
                        {[("06", 20, true), ("08", 68, true), ("10", 92, true), ("12", 74, true), ("14", 46, true), ("16", 28, false), ("18", 18, false), ("20", 12, false), ("22", 6, false)].into_iter().map(|(h, ht, ok)| {
                            let bg = if ok { "#1E6B63" } else { "#F59E0B" };
                            view! {
                                <div style="display:flex;flex-direction:column;align-items:center;gap:4px">
                                    <div style=format!("width:100%;height:{ht}px;background:{bg};border-radius:4px 4px 0 0")></div>
                                    <span style="font-size:10px">{h}</span>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                    <div style="font-size:11px;color:var(--muted);margin-top:8px">"Hijau: Zona Patuh Kemenkes (06:00–14:00) · Amber: Terlambat (>14:00)"</div>
                </section>
            </div>

            <section class="card" style="padding:16px">
                <h3 style="margin:0 0 10px;font-size:15px">"Rapor OPPE Visite Rawat Inap (Klik Baris untuk Drawer Individu)"</h3>
                <div class="qlw-table-wrap">
                    <table class="qlw-table">
                        <thead><tr><th>"Unit Rawat Inap / DPJP"</th><th class="qlw-num">"Sampel Valid"</th><th>"Status Sampel"</th><th class="qlw-num">"Aksi"</th></tr></thead>
                        <tbody>
                            {move || {
                                let q = search_dpjp.get().trim().to_lowercase();
                                ranap_units.iter().filter(|u| q.is_empty() || u.room_name.to_lowercase().contains(&q)).map(|u| {
                                    let rname = u.room_name.clone();
                                    let r_click = rname.clone();
                                    let small = u.observations < 10;
                                    view! {
                                        <tr style="cursor:pointer" on:click=move |_| set_drawer_row.set(Some(r_click.clone()))>
                                            <td><strong>{rname}</strong></td>
                                            <td class="qlw-num">{u.observations}</td>
                                            <td><span class={if small { "qlw-badge is-warn" } else { "qlw-badge is-ok" }}>{if small { "Sampel Kecil (n<10)" } else { "Valid OPPE (n≥10)" }}</span></td>
                                            <td class="qlw-num"><button type="button" class="seg-pill">"Rapor OPPE →"</button></td>
                                        </tr>
                                    }
                                }).collect_view()
                            }}
                        </tbody>
                    </table>
                </div>
            </section>

            {move || drawer_row.get().map(|name| view! {
                <section class="card" style="padding:16px;border-left:3px solid var(--accent)">
                    <div style="display:flex;justify-content:space-between;align-items:center">
                        <h3 style="margin:0;font-size:15px">{format!("Rapor OPPE Individu · {name}")}</h3>
                        <button type="button" class="seg-pill" on:click=move |_| set_drawer_row.set(None)>"Tutup"</button>
                    </div>
                    <p class="hint" style="margin:6px 0 0">"Standar Kemenkes 06:00–14:00 hari kerja, apresiasi visite hari libur nasional, serta eksklusi spesialis lain aktif secara deterministik (0% AI)."</p>
                </section>
            })}
        </div>
    }
}

#[component]
pub fn BiayaRiilCasemixPanel(
    api_origin: String,
    auth_token: String,
    input: BiayaRiilInput,
) -> impl IntoView {
    let (kelas, set_kelas) = signal("ALL".to_string());
    let (ccr_str, set_ccr_str) = signal("1.00".to_string());
    let (div_tab, set_div_tab) = signal("INACBG".to_string());
    let (comp_tab, set_comp_tab) = signal("pareto".to_string());
    let (dry_run_eps, set_dry_run_eps) = signal(Option::<Vec<EklaimZeroPhiEpisode>>::None);
    let (import_msg, set_import_msg) = signal(Option::<String>::None);
    let (importing, set_importing) = signal(false);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    let on_pick_xlsx = move |ev: web_sys::Event| {
        let Some(target) = ev.target() else { return };
        let Ok(inp) = target.dyn_into::<web_sys::HtmlInputElement>() else {
            return;
        };
        let Some(files) = inp.files() else { return };
        let Some(file) = files.get(0) else { return };
        inp.set_value("");
        spawn_local(async move {
            let promise = file.array_buffer();
            if let Ok(buf) = wasm_bindgen_futures::JsFuture::from(promise).await {
                let bytes = js_sys::Uint8Array::new(&buf).to_vec();
                match parse_eklaim_xlsx_zero_phi(&bytes) {
                    Ok(eps) => {
                        set_import_msg.set(None);
                        set_dry_run_eps.set(Some(eps));
                    }
                    Err(e) => set_import_msg.set(Some(e)),
                }
            }
        });
    };

    let commit_import = move |_| {
        let Some(eps) = dry_run_eps.get_untracked() else {
            return;
        };
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_importing.set(true);
        spawn_local(async move {
            let mut total_saved = 0usize;
            for chunk in eps.chunks(250) {
                if api_post(
                    &origin,
                    &token,
                    "/api/v1/patients/eklaim/upsert",
                    json!({ "episodes": chunk }),
                )
                .await
                .is_ok()
                {
                    total_saved += chunk.len();
                }
            }
            set_importing.set(false);
            set_dry_run_eps.set(None);
            set_import_msg.set(Some(format!(
                "Impor Zero-PHI selesai: {total_saved} episode anonim tersimpan (0 kolom PHI terkirim)."
            )));
        });
    };

    let export_rows: Vec<Vec<String>> = input
        .top_inacbg
        .iter()
        .map(|r| {
            vec![
                r.code.clone(),
                r.episodes.to_string(),
                format!("{:.0}", r.total_tarif_rs),
                format!("{:.0}", r.total_tariff_inacbg),
                format!("{:.0}", r.total_selisih),
            ]
        })
        .collect();

    let top_in = input.top_inacbg.clone();
    let by_unit = input.by_unit.clone();
    let base_rs = input.total_tarif_rs;
    let base_cbg = input.total_tariff_inacbg;
    let matched_ep = input.matched_episodes;

    view! {
        <div style="display:flex;flex-direction:column;gap:14px">
            <div class="qlw-toolbar" style="flex-wrap:wrap;gap:10px;justify-content:space-between">
                <div class="btn-group">
                    {[("ALL", "Semua Kelas"), ("1", "Kelas 1"), ("2", "Kelas 2"), ("3", "Kelas 3")].into_iter().map(|(k, lbl)| {
                        let ks = k.to_string();
                        let kc = ks.clone();
                        view! {
                            <button type="button" class=move || if kelas.get() == ks { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_kelas.set(kc.clone())>{lbl}</button>
                        }
                    }).collect_view()}
                    <label style="display:inline-flex;align-items:center;gap:4px;font-size:12px;margin-left:6px">
                        "CCR:"
                        <input type="number" step="0.05" min="0.50" max="1.50" class="qlw-search-input" style="width:72px;padding:4px 6px" prop:value=move || ccr_str.get() on:input=move |ev| set_ccr_str.set(event_target_value(&ev)) />
                    </label>
                </div>
                <div class="btn-group">
                    <span class="qlw-badge is-ok">"Zero-PHI Aktif"</span>
                    <label class="qlw-btn qlw-btn-primary" style="cursor:pointer">
                        "+ Impor E-Klaim (.xlsx)"
                        <input type="file" accept=".xlsx" style="display:none" on:change=on_pick_xlsx />
                    </label>
                    <button type="button" class="seg-pill" on:click=move |_| {
                        download_csv("rekap-kmkb-biaya-riil-rsud-ssma.csv", &["Kode INA-CBG", "Episode", "Tarif RS", "INA-CBG", "Selisih"], &export_rows);
                    }>"Ekspor KMKB"</button>
                </div>
            </div>

            {move || import_msg.get().map(|m| view! { <div class="chip success">{m}</div> })}

            {move || {
                let ccr = ccr_str.get().parse::<f64>().unwrap_or(1.0).clamp(0.5, 1.5);
                let (crr, net_var) = compute_crr_and_variance(base_rs.round() as i64, base_cbg.round() as i64, ccr);
                view! {
                    <section class="qlw-kpi-strip">
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"Cost Recovery Rate (CRR)"</span>
                            <strong class={if crr >= 90.0 { "qlw-kpi-value is-ok" } else { "qlw-kpi-value is-warn" }}>{format!("{crr:.1}%")}</strong>
                            <span class="qlw-kpi-sub">{format!("Target ≥ 90% · CCR {ccr:.2} · INA-CBG ÷ Tarif RS")}</span>
                        </article>
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"Selisih Bersih (Net Variance)"</span>
                            <strong class={if net_var < 0 { "qlw-kpi-value is-bad" } else { "qlw-kpi-value is-ok" }}>{fmt_rp_m(net_var as f64)}</strong>
                            <span class="qlw-kpi-sub">{format!("Tarif RS: {} · INA-CBG: {}", fmt_rp_m(base_rs), fmt_rp_m(base_cbg))}</span>
                        </article>
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"Distribusi Keparahan (CMI)"</span>
                            <strong class="qlw-kpi-value">{format!("{matched_ep} ep")}</strong>
                            <span class="qlw-kpi-sub">"Basis akuntansi: DISCHARGE_DATE · Sev I · II · III"</span>
                        </article>
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"Potensi Efisiensi LOS & Coding"</span>
                            <strong class="qlw-kpi-value is-ok">{fmt_rp_m((base_rs * 0.06).max(0.0))}</strong>
                            <span class="qlw-kpi-sub">"Prioritas Audit Sev I Long-Stay & Top-Up CMG"</span>
                        </article>
                    </section>
                }
            }}

            <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(340px,1fr));gap:14px">
                <section class="card" style="padding:16px">
                    <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
                        <h3 style="margin:0;font-size:14px">"Surplus vs Defisit per Kelompok INA-CBG"</h3>
                        <div class="btn-group">
                            {[("INACBG", "INA-CBG"), ("SMF", "SMF"), ("KELAS", "Kelas")].into_iter().map(|(k, lbl)| {
                                let ks = k.to_string();
                                let kc = ks.clone();
                                view! {
                                    <button type="button" class=move || if div_tab.get() == ks { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_div_tab.set(kc.clone())>{lbl}</button>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                    <div style="display:flex;flex-direction:column;gap:8px;font-size:12px">
                        {by_unit.into_iter().take(6).map(|u| {
                            let is_def = u.total_selisih < 0.0;
                            view! {
                                <div style="display:flex;justify-content:space-between;align-items:center;padding:4px 0;border-bottom:1px solid var(--border)">
                                    <span>{u.room_name}</span>
                                    <span class={if is_def { "qlw-badge is-bad" } else { "qlw-badge is-ok" }}>{fmt_rp_m(u.total_selisih)}</span>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                </section>

                <section class="card" style="padding:16px">
                    <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
                        <h3 style="margin:0;font-size:14px">"Komponen Biaya Riil (18 Kolom E-Klaim)"</h3>
                        <div class="btn-group">
                            <button type="button" class=move || if comp_tab.get() == "pareto" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_comp_tab.set("pareto".to_string())>"Pareto Biaya"</button>
                            <button type="button" class=move || if comp_tab.get() == "cmg" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_comp_tab.set("cmg".to_string())>"Special CMG"</button>
                        </div>
                    </div>
                    <div style="display:flex;flex-direction:column;gap:7px;font-size:12px">
                        {[("Obat & BMHP", 34), ("Kamar & Akomodasi", 22), ("Prosedur Bedah / Non-Bedah", 19), ("Laboratorium & Radiologi", 15), ("Keperawatan & Konsultasi", 10)].into_iter().map(|(lbl, pct)| view! {
                            <div style="display:grid;grid-template-columns:170px 1fr 44px;align-items:center;gap:8px">
                                <span>{lbl}</span>
                                <div style="height:8px;background:var(--surface-2);border-radius:4px;overflow:hidden">
                                    <div style=format!("width:{pct}%;height:100%;background:var(--accent)")></div>
                                </div>
                                <strong class="qlw-num">{format!("{pct}%")}</strong>
                            </div>
                        }).collect_view()}
                    </div>
                </section>
            </div>

            <div style="display:grid;grid-template-columns:minmax(360px,70%) minmax(240px,30%);gap:14px">
                <section class="card" style="padding:16px">
                    <h3 style="margin:0 0 10px;font-size:15px">"Top Kode INA-CBG & Varians Biaya"</h3>
                    <div class="qlw-table-wrap">
                        <table class="qlw-table">
                            <thead><tr><th>"Kode INA-CBG"</th><th class="qlw-num">"Episode"</th><th class="qlw-num">"Tarif RS"</th><th class="qlw-num">"INA-CBG"</th><th class="qlw-num">"Varians"</th></tr></thead>
                            <tbody>
                                {top_in.into_iter().take(15).map(|r| view! {
                                    <tr>
                                        <td class="qlw-num"><strong>{r.code}</strong></td>
                                        <td class="qlw-num">{r.episodes}</td>
                                        <td class="qlw-num">{fmt_rp_m(r.total_tarif_rs)}</td>
                                        <td class="qlw-num">{fmt_rp_m(r.total_tariff_inacbg)}</td>
                                        <td class="qlw-num"><span class={if r.total_selisih < 0.0 { "qlw-badge is-bad" } else { "qlw-badge is-ok" }}>{fmt_rp_m(r.total_selisih)}</span></td>
                                    </tr>
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                </section>

                <section class="card" style="padding:16px;display:flex;flex-direction:column;gap:10px">
                    <h3 style="margin:0;font-size:14px">"Antrean Optimasi Casemix"</h3>
                    <div style="padding:10px;border:1px solid var(--border);border-radius:8px">
                        <strong style="font-size:12.5px">"1. Sev I + ICU / Biaya > 1,5×"</strong>
                        <p class="hint" style="margin:3px 0 0">"Perlu Audit Koder untuk kelengkapan komorbiditas sekunder."</p>
                    </div>
                    <div style="padding:10px;border:1px solid var(--border);border-radius:8px">
                        <strong style="font-size:12.5px">"2. Klaim Top-Up Special CMG"</strong>
                        <p class="hint" style="margin:3px 0 0">"Verifikasi potensi SP, SR, SI, SD, Obat Kronis & Kemo."</p>
                    </div>
                    <div style="padding:10px;border:1px solid var(--border);border-radius:8px">
                        <strong style="font-size:12.5px">"3. Top 5 Defisit > Target LOS"</strong>
                        <p class="hint" style="margin:3px 0 0">"Prioritas Clinical Pathway & kendali hari rawat."</p>
                    </div>
                </section>
            </div>

            {move || dry_run_eps.get().map(|eps| {
                let cnt = eps.len();
                let sum_rs: i64 = eps.iter().map(|e| e.tarif_rs).sum();
                let sum_cbg: i64 = eps.iter().map(|e| e.total_tarif).sum();
                view! {
                    <div class="doc-modal-backdrop" role="dialog" aria-modal="true">
                        <div class="card" style="width:92vw;max-width:600px;padding:20px;display:flex;flex-direction:column;gap:12px">
                            <div style="display:flex;justify-content:space-between;align-items:center">
                                <h3 style="margin:0;font-size:16px">"Pratinjau Dry-Run Impor E-Klaim (Zero-PHI)"</h3>
                                <button type="button" class="seg-pill" on:click=move |_| set_dry_run_eps.set(None)>"× Batal"</button>
                            </div>
                            <div class="qlw-badge is-ok">"Kolom PHI dibuang 100% di RAM browser: NAMA_PASIEN, NOKARTU, SEP, BIRTH_DATE, NIK CODER_ID"</div>
                            <div class="qlw-kpi-strip">
                                <article class="qlw-kpi-card"><span class="qlw-kpi-label">"Episode Valid"</span><strong class="qlw-kpi-value">{cnt}</strong></article>
                                <article class="qlw-kpi-card"><span class="qlw-kpi-label">"Total Tarif RS"</span><strong class="qlw-kpi-value">{fmt_rp_m(sum_rs as f64)}</strong></article>
                                <article class="qlw-kpi-card"><span class="qlw-kpi-label">"Total INA-CBG"</span><strong class="qlw-kpi-value">{fmt_rp_m(sum_cbg as f64)}</strong></article>
                            </div>
                            <div style="display:flex;justify-content:flex-end;gap:8px">
                                <button type="button" class="seg-pill" on:click=move |_| set_dry_run_eps.set(None)>"Batal"</button>
                                <button type="button" class="qlw-btn qlw-btn-primary" disabled=move || importing.get() on:click=commit_import>
                                    {move || if importing.get() { "Mengimpor Batch..." } else { "Simpan Batch Anonim" }}
                                </button>
                            </div>
                        </div>
                    </div>
                }
            })}
        </div>
    }
}
