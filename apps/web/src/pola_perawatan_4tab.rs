use crate::patient_register_workspace::{MONTHS_ID, SummaryResponse, format_int, format_opt_days};
use leptos::prelude::*;

pub fn render_pola_perawatan_4tab(tab: &'static str, data: SummaryResponse) -> AnyView {
    let ov = data.overview.clone();
    let total_ep = ov.total_episodes.max(1);
    let diag_readiness = (ov.diagnosis_available as f64 / total_ep as f64) * 100.0;
    let icd_readiness = (ov.icd10_coded as f64 / total_ep as f64) * 100.0;
    let mrn_readiness = (ov.valid_mrn as f64 / total_ep as f64) * 100.0;

    match tab {
        "casemix" => {
            let los = data.los;
            let icd_rows = data.icd10;
            let has_los = los.count > 0;
            view! {
                <div style="display:flex;flex-direction:column;gap:14px">
                    <section class="card" style="padding:16px;display:flex;flex-direction:column;gap:10px">
                        <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px">
                            <h3 style="margin:0;font-size:15px">"Analisis Length of Stay (Khusus Rawat Inap)"</h3>
                            <span style="font-size:12px;color:var(--muted)">
                                {if has_los {
                                    format!("{} episode rawat inap terhitung", format_int(los.count))
                                } else {
                                    "Tidak berlaku untuk unit Rawat Jalan (N/A) atau belum terisi di sumber data".to_string()
                                }}
                            </span>
                        </div>
                        {if has_los {
                            view! {
                                <div class="aureka-kpi-strip">
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Rerata LOS (Rawat Inap)"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_opt_days(los.mean)}</span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"Median LOS"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format_opt_days(los.median)}</span>
                                    </div>
                                    <div class="aureka-kpi-card">
                                        <span class="aureka-kpi-label">"P25 / P75"</span>
                                        <span class="aureka-kpi-value tabular-nums">{format!("{} / {}", format_opt_days(los.p25), format_opt_days(los.p75))}</span>
                                    </div>
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <p style="margin:0;font-size:13px;color:var(--muted)">
                                    "Tidak berlaku untuk unit ini (N/A) pada layanan non-rawat inap. Pilih unit Rawat Inap atau Semua Unit untuk melihat distribusi LOS."
                                </p>
                            }.into_any()
                        }}
                    </section>

                    <section class="card" style="padding:16px;display:flex;flex-direction:column;gap:10px">
                        <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px">
                            <h3 style="margin:0;font-size:15px">"Top 10 Diagnosa (ICD-10) & Casemix"</h3>
                            <span style="font-size:12px;color:var(--muted)">
                                {format!("Kelengkapan Data (Data Readiness): Diagnosa {diag_readiness:.1}% · ICD-10 {icd_readiness:.1}%")}
                            </span>
                        </div>
                        {if icd_rows.is_empty() {
                            view! {
                                <p style="margin:0;font-size:13px;color:var(--muted)">
                                    "Belum terisi di sumber data untuk filter periode/unit saat ini."
                                </p>
                            }.into_any()
                        } else {
                            view! {
                                <table style="width:100%;border-collapse:collapse;font-size:13px">
                                    <thead>
                                        <tr style="border-bottom:1px solid var(--border);text-align:left;color:var(--muted)">
                                            <th style="padding:8px">"Kode ICD-10"</th>
                                            <th style="padding:8px">"Diagnosa"</th>
                                            <th style="padding:8px;text-align:right">"Episode"</th>
                                            <th style="padding:8px;text-align:right">"Rerata LOS (RI)"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {icd_rows.into_iter().take(10).map(|r| view! {
                                            <tr style="border-bottom:1px solid var(--border)">
                                                <td class="tabular-nums" style="padding:8px;font-weight:600">{if r.code.is_empty() { "Belum terisi".to_string() } else { r.code }}</td>
                                                <td style="padding:8px">{if r.diagnosis.is_empty() { "Belum terisi".to_string() } else { r.diagnosis }}</td>
                                                <td class="tabular-nums" style="padding:8px;text-align:right">{r.count.map(format_int).unwrap_or_else(|| "N/A".to_string())}</td>
                                                <td class="tabular-nums" style="padding:8px;text-align:right">{r.los_mean.map(|v| format!("{v:.1} hr")).unwrap_or_else(|| "N/A".to_string())}</td>
                                            </tr>
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            }.into_any()
                        }}
                    </section>
                </div>
            }.into_any()
        }
        "risiko" => {
            let visite = data.visite;
            let disch = data.discharge;
            view! {
                <div style="display:flex;flex-direction:column;gap:14px">
                    <section class="card" style="padding:14px 16px;border-left:3px solid var(--accent);display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:10px">
                        <div>
                            <strong style="font-size:13.5px">"Analisis Lintas-Unit Visite Dokter Dipusatkan di Indikator Mutu"</strong>
                            <p style="margin:2px 0 0;font-size:12.5px;color:var(--muted)">
                                "Untuk perbandingan kepatuhan Visite Dokter antar ruangan, gunakan sub-tab Komparasi Lintas Unit."
                            </p>
                        </div>
                        <a href="#/quality?tab=komparasi" class="btn primary" style="text-decoration:none">
                            "Buka Komparasi Lintas Unit →"
                        </a>
                    </section>

                    <div class="aureka-kpi-strip">
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"DPJP Terlibat"</span>
                            <span class="aureka-kpi-value tabular-nums">{format_int(visite.dpjp_count)}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Observasi Klinis Tercatat"</span>
                            <span class="aureka-kpi-value tabular-nums">{format_int(visite.total_observations)}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Kelengkapan Identitas (RM)"</span>
                            <span class="aureka-kpi-value tabular-nums">{format!("{mrn_readiness:.1}%")}</span>
                        </div>
                    </div>

                    <section class="card" style="padding:16px;display:flex;flex-direction:column;gap:10px">
                        <h3 style="margin:0;font-size:15px">"Sebaran Status Pemulangan & Kompleksitas Risiko Klinis"</h3>
                        {if disch.distribution.is_empty() {
                            view! { <p style="margin:0;font-size:13px;color:var(--muted)">"Belum terisi di sumber data untuk periode/unit ini."</p> }.into_any()
                        } else {
                            view! {
                                <table style="width:100%;border-collapse:collapse;font-size:13px">
                                    <thead>
                                        <tr style="border-bottom:1px solid var(--border);text-align:left;color:var(--muted)">
                                            <th style="padding:8px">"Status Pemulangan / Risiko"</th>
                                            <th style="padding:8px;text-align:right">"Jumlah Episode"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {disch.distribution.into_iter().map(|d| view! {
                                            <tr style="border-bottom:1px solid var(--border)">
                                                <td style="padding:8px">{d.status}</td>
                                                <td class="tabular-nums" style="padding:8px;text-align:right">{d.count.map(format_int).unwrap_or_else(|| "N/A".to_string())}</td>
                                            </tr>
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            }.into_any()
                        }}
                    </section>
                </div>
            }.into_any()
        }
        "korelasi" => {
            let readm = data.readmission;
            let los = data.los;
            view! {
                <div style="display:flex;flex-direction:column;gap:14px">
                    <div class="aureka-kpi-strip">
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Readmisi ≤30 Hari"</span>
                            <span class="aureka-kpi-value tabular-nums">{format_int(readm.repeat_30d)}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Rasio Readmisi ≤30 Hari"</span>
                            <span class="aureka-kpi-value tabular-nums">{readm.rate_pct.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "N/A".to_string())}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Episode Eligible Readmisi"</span>
                            <span class="aureka-kpi-value tabular-nums">{format_int(readm.eligible_episodes)}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Rerata LOS (RI)"</span>
                            <span class="aureka-kpi-value tabular-nums">{los.mean.map(|v| format!("{v:.1} hr")).unwrap_or_else(|| "N/A".to_string())}</span>
                        </div>
                    </div>

                    <section class="card" style="padding:16px;display:flex;flex-direction:column;gap:8px">
                        <h3 style="margin:0;font-size:15px">"Korelasi LOS Panjang, Readmisi & Keselamatan Pasien (IKP)"</h3>
                        <p style="margin:0;font-size:13px;color:var(--muted)">
                            "Ringkasan korelasi klinis untuk menandai unit/kasus berisiko readmisi atau LOS memanjang. Untuk rincian per pasien (Care Timeline & Riwayat IKP), buka "
                            <a href="#/patient-directory" style="color:var(--accent)">"Indeks Pasien 360°"</a>
                            "."
                        </p>
                    </section>
                </div>
            }.into_any()
        }
        _ => {
            let readm = data.readmission;
            let max_month = ov
                .monthly
                .iter()
                .map(|p| p.episodes)
                .max()
                .unwrap_or(1)
                .max(1);
            view! {
                <div style="display:flex;flex-direction:column;gap:14px">
                    <div class="aureka-kpi-strip">
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Volume Episode"</span>
                            <span class="aureka-kpi-value tabular-nums">{format_int(ov.total_episodes)}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Pasien Unik"</span>
                            <span class="aureka-kpi-value tabular-nums">{format_int(ov.unique_patients)}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Unit Terdata"</span>
                            <span class="aureka-kpi-value tabular-nums">{format_int(ov.units_with_data)}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Readmisi ≤30 Hari"</span>
                            <span class="aureka-kpi-value tabular-nums">{format_int(readm.repeat_30d)}</span>
                        </div>
                    </div>

                    <section class="card" style="padding:14px 16px;display:flex;flex-wrap:wrap;justify-content:space-between;gap:10px;font-size:12.5px">
                        <strong>"Kelengkapan Data (Data Readiness):"</strong>
                        <span class="tabular-nums">{format!("No. RM Valid {mrn_readiness:.1}% · Diagnosa {diag_readiness:.1}% · Kode ICD-10 {icd_readiness:.1}%")}</span>
                    </section>

                    <section class="card" style="padding:16px;display:flex;flex-direction:column;gap:10px">
                        <h3 style="margin:0;font-size:15px">"Tren Bulanan & Distribusi Alur Unit"</h3>
                        <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:16px">
                            <div style="display:flex;flex-direction:column;gap:6px">
                                <div style="font-size:12.5px;font-weight:600;color:var(--muted)">"Volume Episode per Bulan"</div>
                                {ov.monthly.into_iter().map(|m| {
                                    let w = ((m.episodes as f64 / max_month as f64) * 100.0).clamp(0.0, 100.0);
                                    let m_name = MONTHS_ID.iter().find(|(id, _)| *id == m.month).map(|(_, n)| *n).unwrap_or("Bulan");
                                    view! {
                                        <div style="display:flex;align-items:center;gap:8px;font-size:12px">
                                            <span style="width:76px;color:var(--muted)">{m_name}</span>
                                            <div style="flex:1;height:8px;background:var(--border);border-radius:4px;overflow:hidden">
                                                <div style=format!("height:100%;width:{w:.1}%;background:var(--accent)")></div>
                                            </div>
                                            <span class="tabular-nums" style="width:44px;text-align:right">{format_int(m.episodes)}</span>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                            <div style="display:flex;flex-direction:column;gap:6px">
                                <div style="font-size:12.5px;font-weight:600;color:var(--muted)">"Distribusi Unit Teratas"</div>
                                {ov.by_unit.into_iter().take(10).map(|u| view! {
                                    <div style="display:flex;justify-content:space-between;font-size:12.5px;padding:4px 0;border-bottom:1px solid var(--border)">
                                        <span>{u.room_name}</span>
                                        <span class="tabular-nums">{format!("{} ep · {} pasien", format_int(u.episodes), format_int(u.unique_patients))}</span>
                                    </div>
                                }).collect_view()}
                            </div>
                        </div>
                    </section>
                </div>
            }.into_any()
        }
    }
}
