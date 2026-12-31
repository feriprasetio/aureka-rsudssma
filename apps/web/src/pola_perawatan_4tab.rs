use crate::care_patterns_ui::{
    DischargeAnalyticsPanel, DischargeInput, LosAnalyticsPanel, LosInput, ReadmisiAnalyticsPanel,
    ReadmisiInput,
};
use crate::icd10_case_mix_ui::Icd10CaseMixPanel;
use crate::patient_register_workspace::{MONTHS_ID, SummaryResponse, format_int, format_opt_days};
use aureka_engine::icd10_deterministic::RawDiagnosisInput;
use leptos::prelude::*;

fn is_outpatient_unit_name(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    low.contains("poli")
        || low.contains("rawat jalan")
        || low.contains("rajal")
        || low.contains("igd")
        || low.contains("gawat darurat")
        || low.contains("farmasi")
        || low.contains("lab")
        || low.contains("radiologi")
        || low.contains("gizi")
        || low.contains("rehab")
        || low.contains("hemodialisis")
}

fn classify_flow_stage(room_name: &str) -> &'static str {
    let low = room_name.to_ascii_lowercase();
    if low.contains("igd") || low.contains("gawat darurat") {
        "IGD"
    } else if low.contains("icu")
        || low.contains("hcu")
        || low.contains("nicu")
        || low.contains("picu")
        || low.contains("iccu")
        || low.contains("intensif")
    {
        "ICU / Intensif"
    } else if is_outpatient_unit_name(&low)
        || low.contains("ambulance")
        || low.contains("rekam medis")
        || low.contains("informasi")
        || low.contains("informatika")
        || low.contains("manajemen")
        || low.contains("komite")
        || low.contains("satuan")
        || low.contains("promosi")
    {
        "Rawat Jalan / Penunjang"
    } else {
        "Rawat Inap"
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_pola_perawatan_4tab(
    tab: &'static str,
    data: SummaryResponse,
    api_origin: String,
    auth_token: String,
    year: ReadSignal<i32>,
    room_id: ReadSignal<Option<i64>>,
    month: ReadSignal<Option<i32>>,
    reload_tick: ReadSignal<u32>,
    selected_room_name: Option<String>,
) -> AnyView {
    let ov = data.overview.clone();
    let total_ep = ov.total_episodes.max(1);
    let diag_readiness = (ov.diagnosis_available as f64 / total_ep as f64) * 100.0;
    let icd_readiness = (ov.icd10_coded as f64 / total_ep as f64) * 100.0;
    let is_outpatient_selected = selected_room_name
        .as_deref()
        .is_some_and(is_outpatient_unit_name);

    let raw_inputs: Vec<RawDiagnosisInput> = data
        .icd10
        .iter()
        .map(|r| RawDiagnosisInput {
            raw_text: if r.diagnosis.trim().is_empty() {
                r.code.clone()
            } else {
                r.diagnosis.clone()
            },
            episodes: r.count.unwrap_or(1).max(1),
            avg_los_days: r.los_mean,
            unit_name: None,
            dpjp: None,
        })
        .collect();

    match tab {
        "diagnosa" => view! {
            <div style="display:flex;flex-direction:column;gap:14px">
                <Icd10CaseMixPanel
                    api_origin=api_origin
                    auth_token=auth_token
                    year=year
                    room_id=room_id
                    month=month
                    reload_tick=reload_tick
                    raw_inputs=raw_inputs
                />
            </div>
        }
        .into_any(),
        "los-readmisi" => {
            let los = data.los;
            let rd = data.readmission;
            let los_input = LosInput {
                count: los.count,
                mean: los.mean,
                median: los.median,
                p25: los.p25,
                p75: los.p75,
                bands: los.bands.into_iter().map(|b| (b.label, b.count)).collect(),
                icd10_rows: raw_inputs.clone(),
            };
            let rd_input = ReadmisiInput {
                eligible_episodes: rd.eligible_episodes,
                repeat_30d: rd.repeat_30d,
                rate_pct: rd.rate_pct,
                same_day_or_overlap: rd.same_day_or_overlap,
                icd10_rows: raw_inputs,
            };
            let origin_rd = api_origin.clone();
            let token_rd = auth_token.clone();

            view! {
                <div style="display:flex;flex-direction:column;gap:18px">
                    <section class="card" style="padding:16px;display:flex;flex-direction:column;gap:12px">
                        <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px">
                            <h3 style="margin:0;font-size:15px">"Analisis Length of Stay (LOS) — Khusus Rawat Inap"</h3>
                            <span style="font-size:12px;color:var(--muted)">"Distribusi 1–3 hr, 4–7 hr, >7 hr (Prolonged LOS) & perbandingan antar ruang"</span>
                        </div>
                        {if is_outpatient_selected {
                            view! {
                                <div style="padding:14px;border:1px solid var(--border);border-radius:8px;font-size:13px;color:var(--muted)">
                                    "LOS hanya berlaku untuk Rawat Inap. Pilih unit Rawat Inap atau Semua Unit untuk melihat analisis lama rawat."
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <LosAnalyticsPanel
                                    api_origin=api_origin
                                    auth_token=auth_token
                                    year=year
                                    room_id=room_id
                                    month=month
                                    reload_tick=reload_tick
                                    input=los_input
                                />
                            }.into_any()
                        }}
                    </section>

                    <section class="card" style="padding:16px;display:flex;flex-direction:column;gap:12px">
                        <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px">
                            <h3 style="margin:0;font-size:15px">"Analisis Readmisi <30 Hari & Kunjungan Berulang"</h3>
                            <a href="#/patient-directory" class="btn" style="text-decoration:none;font-size:12px">
                                "Buka Indeks Pasien 360° →"
                            </a>
                        </div>
                        <ReadmisiAnalyticsPanel
                            api_origin=origin_rd
                            auth_token=token_rd
                            year=year
                            room_id=room_id
                            month=month
                            reload_tick=reload_tick
                            input=rd_input
                        />
                    </section>
                </div>
            }
            .into_any()
        }
        "alur" => {
            let mut igd_ep = 0i64;
            let mut ri_ep = 0i64;
            let mut icu_ep = 0i64;
            let mut rj_ep = 0i64;
            for u in &ov.by_unit {
                match classify_flow_stage(&u.room_name) {
                    "IGD" => igd_ep += u.episodes,
                    "ICU / Intensif" => icu_ep += u.episodes,
                    "Rawat Jalan / Penunjang" => rj_ep += u.episodes,
                    _ => ri_ep += u.episodes,
                }
            }
            let max_unit = ov
                .by_unit
                .iter()
                .map(|u| u.episodes)
                .max()
                .unwrap_or(1)
                .max(1);
            let dc = data.discharge;
            let discharge_input = DischargeInput {
                raw_statuses: dc
                    .distribution
                    .into_iter()
                    .map(|d| (d.status, d.count.unwrap_or(0)))
                    .collect(),
                total_episodes: dc.total_observations,
            };

            view! {
                <div style="display:flex;flex-direction:column;gap:16px">
                    <section class="card" style="padding:16px;display:flex;flex-direction:column;gap:14px">
                        <h3 style="margin:0;font-size:15px">"Alur Perpindahan Pasien Lintas Ruangan"</h3>
                        <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(160px,1fr));gap:10px;align-items:center">
                            <div class="card" style="padding:12px;text-align:center">
                                <div style="font-size:11px;color:var(--muted)">"1. IGD"</div>
                                <strong class="tabular-nums" style="font-size:18px">{format_int(igd_ep)}</strong>
                                <div style="font-size:11px;color:var(--muted)">"episode"</div>
                            </div>
                            <div class="card" style="padding:12px;text-align:center">
                                <div style="font-size:11px;color:var(--muted)">"2. Rawat Inap →"</div>
                                <strong class="tabular-nums" style="font-size:18px">{format_int(ri_ep)}</strong>
                                <div style="font-size:11px;color:var(--muted)">"episode"</div>
                            </div>
                            <div class="card" style="padding:12px;text-align:center">
                                <div style="font-size:11px;color:var(--muted)">"3. ICU / Intensif →"</div>
                                <strong class="tabular-nums" style="font-size:18px">{format_int(icu_ep)}</strong>
                                <div style="font-size:11px;color:var(--muted)">"episode"</div>
                            </div>
                            <div class="card" style="padding:12px;text-align:center">
                                <div style="font-size:11px;color:var(--muted)">"4. Rawat Jalan / Penunjang"</div>
                                <strong class="tabular-nums" style="font-size:18px">{format_int(rj_ep)}</strong>
                                <div style="font-size:11px;color:var(--muted)">"episode"</div>
                            </div>
                        </div>

                        <div style="display:flex;flex-direction:column;gap:6px">
                            <div style="font-size:12.5px;font-weight:600;color:var(--muted)">"Beban Layanan Antar Ruangan (Top 10)"</div>
                            {if ov.by_unit.is_empty() {
                                view! { <p style="margin:0;font-size:12.5px;color:var(--muted)">"Belum ada data distribusi ruangan pada filter aktif."</p> }.into_any()
                            } else {
                                ov.by_unit.into_iter().take(10).map(|u| {
                                    let w = ((u.episodes as f64 / max_unit as f64) * 100.0).clamp(0.0, 100.0);
                                    view! {
                                        <div style="display:grid;grid-template-columns:minmax(140px,220px) 1fr 120px;gap:8px;align-items:center;font-size:12px">
                                            <span>{u.room_name}</span>
                                            <div style="height:8px;background:var(--border);border-radius:4px;overflow:hidden">
                                                <div style=format!("height:100%;width:{w:.1}%;background:var(--accent)")></div>
                                            </div>
                                            <span class="tabular-nums" style="text-align:right">{format!("{} ep · {} ps", format_int(u.episodes), format_int(u.unique_patients))}</span>
                                        </div>
                                    }
                                }).collect_view().into_any()
                            }}
                        </div>
                    </section>

                    <DischargeAnalyticsPanel
                        api_origin=api_origin
                        auth_token=auth_token
                        year=year
                        room_id=room_id
                        month=month
                        reload_tick=reload_tick
                        input=discharge_input
                    />
                </div>
            }
            .into_any()
        }
        _ => {
            let readm = data.readmission;
            let los = data.los;
            let max_month = ov
                .monthly
                .iter()
                .map(|p| p.episodes)
                .max()
                .unwrap_or(1)
                .max(1);
            let max_unit = ov
                .by_unit
                .iter()
                .map(|u| u.episodes)
                .max()
                .unwrap_or(1)
                .max(1);

            view! {
                <div style="display:flex;flex-direction:column;gap:14px">
                    <div class="aureka-kpi-strip">
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Total Episode"</span>
                            <span class="aureka-kpi-value tabular-nums">{format_int(ov.total_episodes)}</span>
                            <span style="font-size:11px;color:var(--muted)">{format!("{} pasien unik", format_int(ov.unique_patients))}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Rerata LOS (Rawat Inap)"</span>
                            <span class="aureka-kpi-value tabular-nums">
                                {if is_outpatient_selected {
                                    "Khusus RI".to_string()
                                } else {
                                    format_opt_days(los.mean)
                                }}
                            </span>
                            <span style="font-size:11px;color:var(--muted)">{format!("Median {}", format_opt_days(los.median))}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Readmisi <30 Hari"</span>
                            <span class="aureka-kpi-value tabular-nums">{readm.rate_pct.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "0.0%".to_string())}</span>
                            <span style="font-size:11px;color:var(--muted)">{format!("{} dari {} ep", format_int(readm.repeat_30d), format_int(readm.eligible_episodes))}</span>
                        </div>
                        <div class="aureka-kpi-card">
                            <span class="aureka-kpi-label">"Kelengkapan ICD-10"</span>
                            <span class="aureka-kpi-value tabular-nums">{format!("{icd_readiness:.1}%")}</span>
                            <span style="font-size:11px;color:var(--muted)">{format!("Diagnosa teks {diag_readiness:.1}%")}</span>
                        </div>
                    </div>

                    <section class="card" style="padding:16px;display:flex;flex-direction:column;gap:10px">
                        <h3 style="margin:0;font-size:15px">"Distribusi Unit & Tren Episode Bulanan"</h3>
                        <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(280px,1fr));gap:18px">
                            <div style="display:flex;flex-direction:column;gap:7px">
                                <div style="font-size:12.5px;font-weight:600;color:var(--muted)">"Distribusi Unit (Top 10)"</div>
                                {if ov.by_unit.is_empty() {
                                    view! { <p style="margin:0;font-size:12.5px;color:var(--muted)">"Belum ada data unit pada filter aktif."</p> }.into_any()
                                } else {
                                    ov.by_unit.into_iter().take(10).map(|u| {
                                        let w = ((u.episodes as f64 / max_unit as f64) * 100.0).clamp(0.0, 100.0);
                                        view! {
                                            <div style="display:grid;grid-template-columns:minmax(130px,190px) 1fr 110px;gap:8px;align-items:center;font-size:12px">
                                                <span>{u.room_name}</span>
                                                <div style="height:8px;background:var(--border);border-radius:4px;overflow:hidden">
                                                    <div style=format!("height:100%;width:{w:.1}%;background:var(--accent)")></div>
                                                </div>
                                                <span class="tabular-nums" style="text-align:right">{format!("{} ep · {} ps", format_int(u.episodes), format_int(u.unique_patients))}</span>
                                            </div>
                                        }
                                    }).collect_view().into_any()
                                }}
                            </div>
                            <div style="display:flex;flex-direction:column;gap:7px">
                                <div style="font-size:12.5px;font-weight:600;color:var(--muted)">"Tren Episode Bulanan"</div>
                                {ov.monthly.into_iter().map(|m| {
                                    let w = ((m.episodes as f64 / max_month as f64) * 100.0).clamp(0.0, 100.0);
                                    let m_name = MONTHS_ID.iter().find(|(id, _)| *id == m.month).map(|(_, n)| *n).unwrap_or("Bulan");
                                    view! {
                                        <div style="display:flex;align-items:center;gap:8px;font-size:12px">
                                            <span style="width:76px;color:var(--muted)">{m_name}</span>
                                            <div style="flex:1;height:8px;background:var(--border);border-radius:4px;overflow:hidden">
                                                <div style=format!("height:100%;width:{w:.1}%;background:var(--accent)")></div>
                                            </div>
                                            <span class="tabular-nums" style="width:52px;text-align:right">{format_int(m.episodes)}</span>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        </div>
                    </section>
                </div>
            }
            .into_any()
        }
    }
}
