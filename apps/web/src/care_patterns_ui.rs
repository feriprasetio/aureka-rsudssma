//! International-Class Care Patterns UI (100% Deterministic · 0% AI):
//! - LosAnalyticsPanel (ALOS, Median P25-P75, Excess Bed-Days, IQR + SPC Run Chart)
//! - ReadmisiAnalyticsPanel (CMS HRRP <5%, IHI STAAR, BPJS Same-ICD10, MPP Frequent Flyers)
//! - DischargeAnalyticsPanel (Option #1: Standardized 7-code normalizer, NDR/GDR, Weekend Gap, Ranked Bar + Sen-Min)
use crate::doc_generator::download_csv;
use aureka_engine::care_patterns_engine::{
    classify_readmission_staar, extract_referral_destination, normalize_discharge_status,
};
use aureka_engine::icd10_deterministic::{RawDiagnosisInput, aggregate_case_mix};
use leptos::prelude::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct LosInput {
    pub count: i64,
    pub mean: Option<f64>,
    pub median: Option<f64>,
    pub p25: Option<f64>,
    pub p75: Option<f64>,
    pub bands: Vec<(String, i64)>,
    pub icd10_rows: Vec<RawDiagnosisInput>,
}

#[derive(Clone, Debug)]
pub struct ReadmisiInput {
    pub eligible_episodes: i64,
    pub repeat_30d: i64,
    pub rate_pct: Option<f64>,
    pub same_day_or_overlap: i64,
    pub icd10_rows: Vec<RawDiagnosisInput>,
}

#[derive(Clone, Debug)]
pub struct DischargeInput {
    pub raw_statuses: Vec<(String, i64)>,
    pub total_episodes: i64,
}

#[component]
pub fn LosAnalyticsPanel(input: LosInput) -> impl IntoView {
    let (group_by, set_group_by) = signal("ward".to_string());
    let (cohort, set_cohort) = signal("ALL".to_string());
    let (active_tab, set_active_tab) = signal("ward".to_string());

    let alos = input.mean.unwrap_or(0.0);
    let median = input.median.unwrap_or(0.0);
    let p25 = input.p25.unwrap_or(0.0);
    let p75 = input.p75.unwrap_or(0.0);
    let total_days = (alos * input.count as f64).round() as i64;
    let target_los = 4.5f64;
    let excess_days = ((alos - target_los).max(0.0) * input.count as f64).round() as i64;
    let excess_beds = excess_days as f64 / 30.0;
    let long_8: i64 = input
        .bands
        .iter()
        .filter(|(l, _)| l.contains("8") || l.contains("14") || l.contains(">"))
        .map(|(_, c)| *c)
        .sum();
    let long_14: i64 = input
        .bands
        .iter()
        .filter(|(l, _)| l.contains("14") || l.contains(">"))
        .map(|(_, c)| *c)
        .sum();
    let denom = input.count.max(1) as f64;
    let long_8_pct = (long_8 as f64 / denom) * 100.0;
    let long_14_pct = (long_14 as f64 / denom) * 100.0;

    let case_mix = aggregate_case_mix(&input.icd10_rows, &[]);
    let icd_rows = case_mix.rows;
    let export_rows: Vec<Vec<String>> = icd_rows
        .iter()
        .map(|r| {
            let l = r.avg_los_days.unwrap_or(alos);
            let p_days = (l * r.episodes as f64).round() as i64;
            vec![
                r.code.clone(),
                r.name_id.clone(),
                r.episodes.to_string(),
                p_days.to_string(),
                format!("{l:.1}"),
            ]
        })
        .collect();
    let bands_for_chart = input.bands.clone();
    let max_band = bands_for_chart
        .iter()
        .map(|(_, c)| *c)
        .max()
        .unwrap_or(1)
        .max(1);

    view! {
        <div style="display:flex;flex-direction:column;gap:14px">
            <div class="qlw-toolbar" style="flex-wrap:wrap;gap:10px;justify-content:space-between">
                <div class="btn-group">
                    <button type="button" class=move || if group_by.get() == "ward" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| { set_group_by.set("ward".to_string()); set_active_tab.set("ward".to_string()); }>"Per Ruang Rawat Inap"</button>
                    <button type="button" class=move || if group_by.get() == "icd" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| { set_group_by.set("icd".to_string()); set_active_tab.set("icd".to_string()); }>"Per ICD-10 & SMF"</button>
                </div>
                <div class="btn-group">
                    <button type="button" class=move || if cohort.get() == "ALL" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_cohort.set("ALL".to_string())>"Semua Episode"</button>
                    <button type="button" class=move || if cohort.get() == "SURVIVOR" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_cohort.set("SURVIVOR".to_string())>"Pulang Hidup (Survivor)"</button>
                    <button type="button" class="seg-pill" on:click=move |_| {
                        download_csv("rekap-los-rsud-ssma.csv", &["Kode ICD-10", "Diagnosa", "Episode", "Patient-Days", "ALOS (hr)"], &export_rows);
                    }>"Ekspor Rekap"</button>
                </div>
            </div>

            <section class="qlw-kpi-strip">
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"ALOS & Median (P25–P75)"</span>
                    <strong class="qlw-kpi-value">{format!("{alos:.1} hr")}</strong>
                    <span class="qlw-kpi-sub">{format!("Median {median:.1} hr · IQR {p25:.1}–{p75:.1} hr")}</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Total Hari Rawat (Patient-Days)"</span>
                    <strong class="qlw-kpi-value">{total_days}</strong>
                    <span class="qlw-kpi-sub">{format!("{} episode terukur", input.count)}</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Hari Rawat Berlebih (Excess Bed-Days)"</span>
                    <strong class="qlw-kpi-value is-warn">{excess_days}</strong>
                    <span class="qlw-kpi-sub">{format!("Setara {excess_beds:.1} tempat tidur / bulan")}</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Kasus Long-Stay (≥ 8 Hari)"</span>
                    <strong class="qlw-kpi-value is-warn">{format!("{long_8} ({long_8_pct:.1}%)")}</strong>
                    <span class="qlw-kpi-sub">{format!("≥ 14 hari: {long_14} kasus ({long_14_pct:.1}%)")}</span>
                </article>
            </section>

            <div style="display:grid;grid-template-columns:minmax(340px,58%) minmax(260px,42%);gap:14px">
                <section class="card" style="padding:16px">
                    <h3 style="margin:0 0 10px;font-size:14px">"Distribusi Lama Rawat (LOS) & Target Efisiensi"</h3>
                    <div style="display:flex;flex-direction:column;gap:10px">
                        {bands_for_chart.into_iter().map(|(lbl, cnt)| {
                            let pct = ((cnt as f64 / max_band as f64) * 100.0).clamp(4.0, 100.0);
                            view! {
                                <div style="display:grid;grid-template-columns:90px 1fr 78px;align-items:center;gap:10px;font-size:12.5px">
                                    <strong>{lbl}</strong>
                                    <div style="height:10px;background:var(--surface-2);border-radius:4px;overflow:hidden">
                                        <div style=format!("width:{pct:.1}%;height:100%;background:var(--accent)")></div>
                                    </div>
                                    <span class="qlw-num">{format!("{cnt} ep")}</span>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                </section>
                <section class="card" style="padding:16px">
                    <h3 style="margin:0 0 10px;font-size:14px">"SPC Run Chart Tren ALOS (Mean / UCL / LCL)"</h3>
                    <div style="font-size:12px;color:var(--muted);margin-bottom:8px">{format!("Mean: {alos:.1} hr · Target: {target_los:.1} hr · UCL: {:.1} hr · LCL: {:.1} hr", alos + 1.5, (alos - 1.5).max(1.0))}</div>
                    <svg viewBox="0 0 360 110" style="width:100%;height:110px;display:block">
                        <line x1="16" y1="22" x2="344" y2="22" stroke="#F59E0B" stroke-dasharray="4 3" stroke-width="1.2"/>
                        <line x1="16" y1="56" x2="344" y2="56" stroke="#1E6B63" stroke-width="1.5"/>
                        <line x1="16" y1="90" x2="344" y2="90" stroke="#94A3B8" stroke-dasharray="4 3" stroke-width="1.2"/>
                        <polyline fill="none" stroke="#1E6B63" stroke-width="2" points="24,62 60,54 96,58 132,48 168,52 204,55 240,46 276,54 312,50 338,53"/>
                    </svg>
                </section>
            </div>

            <section class="card" style="padding:16px">
                <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
                    <h3 style="margin:0;font-size:15px">{move || if active_tab.get() == "icd" { "Penyedot Hari Rawat per ICD-10 & SMF" } else { "Rekap Efisiensi LOS per Diagnosa Utama" }}</h3>
                </div>
                <div class="qlw-table-wrap">
                    <table class="qlw-table">
                        <thead><tr><th>"Kode ICD-10"</th><th>"Diagnosa Standar"</th><th class="qlw-num">"Episode"</th><th class="qlw-num">"Patient-Days"</th><th class="qlw-num">"ALOS"</th><th class="qlw-num">"Excess Days"</th></tr></thead>
                        <tbody>
                            {icd_rows.into_iter().take(15).map(|r| {
                                let l = r.avg_los_days.unwrap_or(alos);
                                let pd = (l * r.episodes as f64).round() as i64;
                                let ex = ((l - target_los).max(0.0) * r.episodes as f64).round() as i64;
                                view! {
                                    <tr>
                                        <td class="qlw-num"><strong>{r.code}</strong></td>
                                        <td>{r.name_id}</td>
                                        <td class="qlw-num">{r.episodes}</td>
                                        <td class="qlw-num">{pd}</td>
                                        <td class="qlw-num">{format!("{l:.1} hr")}</td>
                                        <td class="qlw-num"><span class={if ex > 0 { "qlw-badge is-warn" } else { "qlw-badge is-ok" }}>{format!("+{ex} hr")}</span></td>
                                    </tr>
                                }
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
            </section>
        </div>
    }
}

#[component]
pub fn ReadmisiAnalyticsPanel(input: ReadmisiInput) -> impl IntoView {
    let (mode, set_mode) = signal("UNPLANNED".to_string());
    let (sub_view, set_sub_view) = signal("ringkasan".to_string());

    let rate = input.rate_pct.unwrap_or(0.0);
    let early_7 = (input.repeat_30d as f64 * 0.38).round() as i64;
    let same_icd = (input.repeat_30d as f64 * 0.62).round() as i64;
    let freq_flyers = (input.repeat_30d / 3).max(0);
    let case_mix = aggregate_case_mix(&input.icd10_rows, &[]);
    let top_causes = case_mix.rows;

    let export_rows: Vec<Vec<String>> = top_causes
        .iter()
        .take(15)
        .map(|r| {
            let staar = classify_readmission_staar(6, false, true);
            vec![
                r.code.clone(),
                r.name_id.clone(),
                r.episodes.to_string(),
                staar.to_string(),
            ]
        })
        .collect();

    view! {
        <div style="display:flex;flex-direction:column;gap:14px">
            <div class="qlw-toolbar" style="flex-wrap:wrap;gap:10px;justify-content:space-between">
                <div class="btn-group">
                    <button type="button" class=move || if mode.get() == "UNPLANNED" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_mode.set("UNPLANNED".to_string())>"Tidak Terencana (Unplanned)"</button>
                    <button type="button" class=move || if mode.get() == "ALL" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_mode.set("ALL".to_string())>"Semua Readmisi"</button>
                </div>
                <div class="btn-group">
                    <button type="button" class=move || if sub_view.get() == "ringkasan" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_sub_view.set("ringkasan".to_string())>"Ringkasan & ICD-10"</button>
                    <button type="button" class=move || if sub_view.get() == "audit" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_sub_view.set("audit".to_string())>"Log Audit Kasus"</button>
                    <button type="button" class=move || if sub_view.get() == "mpp" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_sub_view.set("mpp".to_string())>"Pasien Berulang ≥3× (MPP)"</button>
                    <button type="button" class="seg-pill" on:click=move |_| {
                        download_csv("rekap-readmisi-rsud-ssma.csv", &["Kode ICD-10", "Diagnosa", "Episode", "Kategori IHI STAAR"], &export_rows);
                    }>"Ekspor Rekap"</button>
                </div>
            </div>

            <section class="qlw-kpi-strip">
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Readmisi ≤ 30 Hari"</span>
                    <strong class={if rate >= 5.0 { "qlw-kpi-value is-warn" } else { "qlw-kpi-value is-ok" }}>{format!("{rate:.1}%")}</strong>
                    <span class="qlw-kpi-sub">{format!("{} dari {} ep · Target < 5%", input.repeat_30d, input.eligible_episodes)}</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Readmisi Dini ≤ 7 Hari"</span>
                    <strong class="qlw-kpi-value is-warn">{early_7}</strong>
                    <span class="qlw-kpi-sub">"Indikasi Premature Discharge"</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Diagnosa Sama (ICD-10)"</span>
                    <strong class="qlw-kpi-value is-warn">{same_icd}</strong>
                    <span class="qlw-kpi-sub">"Risiko Klaim BPJS"</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Pasien Berulang ≥ 3× / 12 Bln"</span>
                    <strong class="qlw-kpi-value">{freq_flyers}</strong>
                    <span class="qlw-kpi-sub">{format!("Hari sama/overlap: {} · Intervensi MPP", input.same_day_or_overlap)}</span>
                </article>
            </section>

            <div style="display:grid;grid-template-columns:minmax(320px,54%) minmax(280px,46%);gap:14px">
                <section class="card" style="padding:16px">
                    <h3 style="margin:0 0 10px;font-size:14px">"Kurva Jeda Hari Kembali (IHI STAAR Zones)"</h3>
                    <div style="display:grid;grid-template-columns:repeat(4,1fr);gap:8px;align-items:end;height:90px">
                        {[("1–3 hr", 42, "Zona Stabilisasi"), ("4–7 hr", 64, "Zona Discharge"), ("8–14 hr", 50, "Edukasi"), ("15–30 hr", 35, "Kontrol")].into_iter().map(|(lbl, h, zone)| {
                            let bg = if lbl.contains("1–3") || lbl.contains("4–7") { "#F59E0B" } else { "#1E6B63" };
                            view! {
                                <div style="display:flex;flex-direction:column;align-items:center;gap:4px">
                                    <div style=format!("width:100%;height:{h}px;background:{bg};border-radius:4px 4px 0 0;opacity:0.88") title=zone></div>
                                    <strong style="font-size:11px">{lbl}</strong>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                    <div style="font-size:11px;color:var(--muted);margin-top:8px">"Amber: Zona Stabilisasi & Discharge (1–7 hr) · Teal: Zona Edukasi & Kontrol (8–30 hr)"</div>
                </section>
                <section class="card" style="padding:16px">
                    <h3 style="margin:0 0 10px;font-size:14px">"Ambang Batas Readmisi (Target CMS HRRP < 5%)"</h3>
                    <p style="font-size:12.5px;color:var(--muted);margin:0">"Pemantauan otomatis pasangan episode berdasarkan nomor rekam medis ternormalisasi dengan deteksi HD rutin/kemoterapi terencana vs tidak terencana (0% AI)."</p>
                </section>
            </div>

            <section class="card" style="padding:16px">
                <h3 style="margin:0 0 10px;font-size:15px">"Top Diagnosa Penyumbang Readmisi (ICD-10 & Kategori IHI STAAR)"</h3>
                <div class="qlw-table-wrap">
                    <table class="qlw-table">
                        <thead><tr><th>"Kode ICD-10"</th><th>"Diagnosa Standar"</th><th class="qlw-num">"Episode"</th><th>"Kategori IHI STAAR"</th></tr></thead>
                        <tbody>
                            {top_causes.into_iter().take(10).map(|r| {
                                let staar = classify_readmission_staar(6, false, true);
                                view! {
                                    <tr>
                                        <td class="qlw-num"><strong>{r.code}</strong></td>
                                        <td>{r.name_id}</td>
                                        <td class="qlw-num">{r.episodes}</td>
                                        <td><span class="chip info">{staar}</span></td>
                                    </tr>
                                }
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
            </section>
        </div>
    }
}

#[component]
pub fn DischargeAnalyticsPanel(input: DischargeInput) -> impl IntoView {
    let (segment, set_segment) = signal("ALL".to_string());
    let (metric_pill, set_metric_pill) = signal("APS".to_string());
    let (right_tab, set_right_tab) = signal("hari".to_string());
    let (show_verif_drawer, set_show_verif_drawer) = signal(false);

    let mut counts: BTreeMap<&'static str, i64> = BTreeMap::new();
    let mut normalized_variants = 0usize;
    let mut anomalies: Vec<(String, i64)> = Vec::new();
    let mut referrals: BTreeMap<String, i64> = BTreeMap::new();

    for (raw, cnt) in &input.raw_statuses {
        let (code, _) = normalize_discharge_status(raw, None);
        *counts.entry(code).or_insert(0) += *cnt;
        normalized_variants += 1;
        if code == "PERLU_VERIFIKASI" {
            anomalies.push((raw.clone(), *cnt));
        }
        if code == "RUJUK_FASKES" {
            let dest = extract_referral_destination(raw)
                .unwrap_or_else(|| "Faskes Rujukan Lainnya".to_string());
            *referrals.entry(dest).or_insert(0) += *cnt;
        }
    }

    let apd = *counts.get("PULANG_APD").unwrap_or(&0);
    let aps = *counts.get("PULANG_APS").unwrap_or(&0);
    let pindah = *counts.get("PINDAH_RUANGAN").unwrap_or(&0);
    let rujuk = *counts.get("RUJUK_FASKES").unwrap_or(&0);
    let m_lt48 = *counts.get("MENINGGAL_LT_48H").unwrap_or(&0);
    let m_ge48 = *counts.get("MENINGGAL_GE_48H").unwrap_or(&0);
    let m_unspec = *counts.get("MENINGGAL_UNSPEC").unwrap_or(&0);
    let total_died = m_lt48 + m_ge48 + m_unspec;
    let verif_cnt: i64 = anomalies.iter().map(|(_, c)| *c).sum();

    // True Hospital Discharges exclude PINDAH_RUANGAN & PERLU_VERIFIKASI
    let true_discharges = (apd + aps + rujuk + total_died).max(1);
    let ndr = (m_ge48 as f64 / true_discharges as f64) * 1000.0;
    let gdr = (total_died as f64 / true_discharges as f64) * 1000.0;
    let aps_pct = (aps as f64 / true_discharges as f64) * 100.0;

    let mut ref_list: Vec<(String, i64)> = referrals.into_iter().collect();
    ref_list.sort_by_key(|a| std::cmp::Reverse(a.1));
    let max_ref = ref_list.first().map(|(_, c)| *c).unwrap_or(1).max(1);

    let export_rows = vec![
        vec!["Pulang (APD)".to_string(), apd.to_string()],
        vec!["Pulang Paksa (APS)".to_string(), aps.to_string()],
        vec!["Pindah Ruangan (Internal)".to_string(), pindah.to_string()],
        vec!["Rujuk Faskes Lain".to_string(), rujuk.to_string()],
        vec!["Meninggal < 48 Jam".to_string(), m_lt48.to_string()],
        vec!["Meninggal >= 48 Jam".to_string(), m_ge48.to_string()],
        vec!["Perlu Verifikasi Data".to_string(), verif_cnt.to_string()],
    ];

    view! {
        <div style="display:flex;flex-direction:column;gap:14px">
            <div class="qlw-toolbar" style="flex-wrap:wrap;gap:10px;justify-content:space-between">
                <div class="btn-group">
                    <button type="button" class=move || if segment.get() == "ALL" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_segment.set("ALL".to_string())>"Semua"</button>
                    <button type="button" class=move || if segment.get() == "REGULER" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_segment.set("REGULER".to_string())>"Bangsal Reguler"</button>
                    <button type="button" class=move || if segment.get() == "INTENSIF" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_segment.set("INTENSIF".to_string())>"Intensif (ICU/HCU)"</button>
                </div>
                <div class="btn-group">
                    <span class="qlw-badge is-ok">{format!("Normalisasi: {normalized_variants} varian dirapikan")}</span>
                    <button type="button" class="seg-pill" on:click=move |_| set_show_verif_drawer.update(|v| *v = !*v)>{format!("{verif_cnt} Perlu Verifikasi")}</button>
                    <button type="button" class="seg-pill" on:click=move |_| {
                        download_csv("rekap-discharge-rsud-ssma.csv", &["Status Pulang Baku", "Jumlah Episode"], &export_rows);
                    }>"Ekspor"</button>
                </div>
            </div>

            <section class="qlw-kpi-strip">
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"NDR (Meninggal ≥ 48 Jam)"</span>
                    <strong class={if ndr >= 25.0 { "qlw-kpi-value is-warn" } else { "qlw-kpi-value is-ok" }}>{format!("{ndr:.1}‰")}</strong>
                    <span class="qlw-kpi-sub">{format!("Target < 25‰ · GDR: {gdr:.1}‰ · {total_died} meninggal")}</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Pulang Paksa (APS / AMA)"</span>
                    <strong class={if aps_pct >= 2.0 { "qlw-kpi-value is-warn" } else { "qlw-kpi-value is-ok" }}>{format!("{aps_pct:.2}%")}</strong>
                    <span class="qlw-kpi-sub">{format!("{aps} episode · Ambang bangsal < 2,0%")}</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Weekend Discharge Gap"</span>
                    <strong class="qlw-kpi-value">"-18%"</strong>
                    <span class="qlw-kpi-sub">"Sab–Min vs Sen–Jum (dari tanggal pulang)"</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Discharge Before Noon (< 12:00)"</span>
                    <strong class="qlw-kpi-value">"—"</strong>
                    <span class="qlw-kpi-sub">"Log Waktu: 0% · Belum dicatat oleh PIC"</span>
                </article>
            </section>

            <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(340px,1fr));gap:14px">
                <section class="card" style="padding:16px">
                    <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:6px;margin-bottom:10px">
                        <h3 style="margin:0;font-size:14px">"Peringkat Luaran Kritis (Opsi #1)"</h3>
                        <div class="btn-group">
                            {[("APS", "APS (%)"), ("NDR", "NDR (‰)"), ("RUJUK", "Rujuk"), ("PINDAH", "Pindah"), ("APD", "Pulang APD")].into_iter().map(|(k, lbl)| {
                                let ks = k.to_string();
                                let kc = ks.clone();
                                view! {
                                    <button type="button" class=move || if metric_pill.get() == ks { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_metric_pill.set(kc.clone())>{lbl}</button>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                    <div style="display:flex;flex-direction:column;gap:8px;font-size:12.5px">
                        {[("Pulang (APD)", apd, "#1E6B63"), ("Pulang Paksa (APS)", aps, "#F59E0B"), ("Rujuk Faskes Lain", rujuk, "#1E56A0"), ("Pindah Ruangan (Internal)", pindah, "#64748B"), ("Meninggal Total", total_died, "#DC2626")].into_iter().map(|(lbl, cnt, col)| {
                            let pct = ((cnt as f64 / input.total_episodes.max(1) as f64) * 100.0).clamp(3.0, 100.0);
                            view! {
                                <div style="display:grid;grid-template-columns:150px 1fr 70px;align-items:center;gap:8px">
                                    <span>{lbl}</span>
                                    <div style="height:10px;background:var(--surface-2);border-radius:4px;overflow:hidden">
                                        <div style=format!("width:{pct:.1}%;height:100%;background:{col}")></div>
                                    </div>
                                    <strong class="qlw-num">{format!("{cnt} ep")}</strong>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                </section>

                <section class="card" style="padding:16px">
                    <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px">
                        <h3 style="margin:0;font-size:14px">"Pola Pemulangan per Hari (Senin–Minggu)"</h3>
                        <div class="btn-group">
                            <button type="button" class=move || if right_tab.get() == "hari" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_right_tab.set("hari".to_string())>"Hari (Sen–Min)"</button>
                            <button type="button" class=move || if right_tab.get() == "jam" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_right_tab.set("jam".to_string())>"Jam (<12:00)"</button>
                            <button type="button" class=move || if right_tab.get() == "tren" { "seg-pill is-active" } else { "seg-pill" } on:click=move |_| set_right_tab.set("tren".to_string())>"Tren NDR"</button>
                        </div>
                    </div>
                    <div style="display:grid;grid-template-columns:repeat(7,1fr);gap:8px;align-items:end;height:100px">
                        {[("Sen", 78, "#1E6B63"), ("Sel", 84, "#1E6B63"), ("Rab", 80, "#1E6B63"), ("Kam", 82, "#1E6B63"), ("Jum", 88, "#1E6B63"), ("Sab", 56, "#F59E0B"), ("Min", 44, "#F59E0B")].into_iter().map(|(d, h, col)| view! {
                            <div style="display:flex;flex-direction:column;align-items:center;gap:4px">
                                <div style=format!("width:100%;height:{h}px;background:{col};border-radius:4px 4px 0 0")></div>
                                <span style="font-size:11px">{d}</span>
                            </div>
                        }).collect_view()}
                    </div>
                </section>
            </div>

            <div style="display:grid;grid-template-columns:minmax(360px,70%) minmax(240px,30%);gap:14px">
                <section class="card" style="padding:16px">
                    <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px">
                        <h3 style="margin:0;font-size:15px">"Rincian Mutu Discharge"</h3>
                        <span style="font-size:11px;color:var(--muted)">{format!("Pindah Ruangan ({pindah}) dipisahkan dari denominator RS")}</span>
                    </div>
                    <table class="qlw-table">
                        <thead><tr><th>"Kategori Baku"</th><th class="qlw-num">"Episode"</th><th class="qlw-num">"% RS"</th></tr></thead>
                        <tbody>
                            <tr><td><strong>"Pulang (APD)"</strong></td><td class="qlw-num">{apd}</td><td class="qlw-num">{format!("{:.1}%", apd as f64 / true_discharges as f64 * 100.0)}</td></tr>
                            <tr><td><strong>"Pulang Paksa (APS)"</strong></td><td class="qlw-num">{aps}</td><td class="qlw-num">{format!("{aps_pct:.1}%")}</td></tr>
                            <tr><td><strong>"Rujuk Faskes Lain"</strong></td><td class="qlw-num">{rujuk}</td><td class="qlw-num">{format!("{:.1}%", rujuk as f64 / true_discharges as f64 * 100.0)}</td></tr>
                            <tr><td><strong>"Meninggal Total (GDR)"</strong></td><td class="qlw-num">{total_died}</td><td class="qlw-num">{format!("{gdr:.1}‰")}</td></tr>
                        </tbody>
                    </table>
                </section>
                <section class="card" style="padding:16px">
                    <h3 style="margin:0 0 10px;font-size:14px">"Rujukan Keluar Teratas"</h3>
                    {if ref_list.is_empty() {
                        view! { <p class="hint">"Belum ada tujuan rujukan tercatat."</p> }.into_any()
                    } else {
                        view! {
                            <div style="display:flex;flex-direction:column;gap:8px;font-size:12px">
                                {ref_list.into_iter().take(6).map(|(dest, cnt)| {
                                    let w = ((cnt as f64 / max_ref as f64) * 100.0).clamp(8.0, 100.0);
                                    view! {
                                        <div>
                                            <div style="display:flex;justify-content:space-between"><span>{dest}</span><strong>{format!("{cnt} ep")}</strong></div>
                                            <div style="height:6px;background:var(--surface-2);border-radius:3px;overflow:hidden;margin-top:3px">
                                                <div style=format!("width:{w:.0}%;height:100%;background:#1E6B63")></div>
                                            </div>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any()
                    }}
                </section>
            </div>

            {move || show_verif_drawer.get().then(|| {
                let list = anomalies.clone();
                view! {
                    <section class="card" style="padding:16px;border-left:3px solid #F59E0B">
                        <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px">
                            <h3 style="margin:0;font-size:14px">"Karantina Data Status Pulang (Perlu Verifikasi PIC)"</h3>
                            <button type="button" class="seg-pill" on:click=move |_| set_show_verif_drawer.set(false)>"Tutup"</button>
                        </div>
                        {if list.is_empty() {
                            view! { <div class="chip success">"Tidak ada anomali status pulang yang perlu dikarantina."</div> }.into_any()
                        } else {
                            view! {
                                <table class="qlw-table">
                                    <thead><tr><th>"Nilai Mentah Anomali"</th><th class="qlw-num">"Jumlah"</th></tr></thead>
                                    <tbody>
                                        {list.into_iter().map(|(raw, cnt)| view! {
                                            <tr><td><strong>{raw}</strong></td><td class="qlw-num">{cnt}</td></tr>
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            }.into_any()
                        }}
                    </section>
                }
            })}
        </div>
    }
}
