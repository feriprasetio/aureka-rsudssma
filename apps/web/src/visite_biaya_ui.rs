use crate::connected_api::api_post;
use js_sys::wasm_bindgen::{JsCast, JsValue};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen_futures::JsFuture;

const MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

#[derive(Clone, Debug, Default)]
pub struct VisiteUnitRow {
    pub room_name: String,
    pub observations: i64,
}

#[derive(Clone, Debug, Default)]
pub struct VisiteOppeInput {
    pub total_observations: i64,
    pub dpjp_count: i64,
    pub by_unit: Vec<VisiteUnitRow>,
}

#[derive(Clone, Debug, Default)]
pub struct RealCostUnitRow {
    pub room_name: String,
    pub episodes: i64,
    pub total_tarif_rs: f64,
    pub total_tariff_inacbg: f64,
    pub total_selisih: f64,
}

#[derive(Clone, Debug, Default)]
pub struct RealCostInacbgRow {
    pub code: String,
    pub episodes: i64,
    pub total_tarif_rs: f64,
    pub total_tariff_inacbg: f64,
    pub total_selisih: f64,
}

#[derive(Clone, Debug, Default)]
pub struct BiayaRiilInput {
    pub matched_episodes: i64,
    pub total_tarif_rs: f64,
    pub total_tariff_inacbg: f64,
    pub total_selisih: f64,
    pub by_unit: Vec<RealCostUnitRow>,
    pub top_inacbg: Vec<RealCostInacbgRow>,
}

fn fmt_idr(val: f64) -> String {
    let sign = if val < 0.0 { "-" } else { "" };
    let abs = val.abs();
    if abs >= 1_000_000_000.0 {
        format!("{sign}Rp {:.2} M", abs / 1_000_000_000.0)
    } else if abs >= 1_000_000.0 {
        format!("{sign}Rp {:.1} Jt", abs / 1_000_000.0)
    } else {
        format!("{sign}Rp {:.0}", abs)
    }
}

fn parse_i64_cell(s: &str) -> i64 {
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    cleaned.parse::<i64>().unwrap_or(0)
}

fn hash_fnv1a(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn parse_eklaim_tsv_zero_phi(text: &str) -> Result<Vec<Value>, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header_line = lines.next().ok_or("File kosong.")?;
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
    let idx = |names: &[&str]| -> Option<usize> {
        headers
            .iter()
            .position(|h| names.iter().any(|n| h == n || h.contains(n)))
    };

    let i_sep = idx(&["SEP", "NO_SEP"]);
    let i_mrn = idx(&["MRN", "NO_RM", "NORM"]);
    let i_dis = idx(&["DISCHARGE_DATE", "TGL_PULANG"]);
    let i_kls = idx(&["KELAS_RAWAT", "KELAS"]);
    let i_los = idx(&["LOS"]);
    let i_icu = idx(&["ICU_INDIKATOR", "ICU"]);
    let i_cbg = idx(&["INACBG", "KODE_INACBG", "CBG"]);
    let i_desc = idx(&["DESKRIPSI", "INACBG_DESC"]);
    let i_sev = idx(&["SEVERITY", "SEV"]);
    let i_icd = idx(&["DIAGLIST", "ICD10", "PRIMARY_ICD10"]);
    let i_dpjp = idx(&["DPJP"]);
    let i_smf = idx(&["SMF"]);
    let i_tot = idx(&["TOTAL_TARIF", "TARIF_INACBG"]);
    let i_rs = idx(&["TARIF_RS", "BIAYA_RS"]);
    let i_sp = idx(&["TARIF_SP"]);
    let i_sr = idx(&["TARIF_SR"]);
    let i_si = idx(&["TARIF_SI"]);
    let i_sd = idx(&["TARIF_SD"]);
    let i_sub = idx(&["TARIF_SUBACUTE"]);
    let i_chr = idx(&["TARIF_CHRONIC"]);
    let i_pnb = idx(&["PROSEDUR_NON_BEDAH"]);
    let i_pb = idx(&["PROSEDUR_BEDAH"]);
    let i_kon = idx(&["KONSULTASI"]);
    let i_ta = idx(&["TENAGA_AHLI"]);
    let i_kep = idx(&["KEPERAWATAN"]);
    let i_pnj = idx(&["PENUNJANG"]);
    let i_rad = idx(&["RADIOLOGI"]);
    let i_lab = idx(&["LABORATORIUM"]);
    let i_drh = idx(&["PELAYANAN_DARAH"]);
    let i_reh = idx(&["REHABILITASI"]);
    let i_kmr = idx(&["KAMAR", "AKOMODASI"]);
    let i_int = idx(&["RAWAT_INTENSIF"]);
    let i_obt = idx(&["OBAT"]);
    let i_alk = idx(&["ALKES"]);
    let i_bmh = idx(&["BMHP"]);
    let i_swa = idx(&["SEWA_ALAT"]);
    let i_okr = idx(&["OBAT_KRONIS"]);
    let i_okm = idx(&["OBAT_KEMO"]);

    let mut out = Vec::new();
    for (row_i, line) in lines.enumerate() {
        let cols: Vec<&str> = line
            .split(sep)
            .map(|c| c.trim().trim_matches('"'))
            .collect();
        let get =
            |opt: Option<usize>| -> &str { opt.and_then(|i| cols.get(i)).copied().unwrap_or("") };
        let inacbg = get(i_cbg);
        let tarif_rs = parse_i64_cell(get(i_rs));
        let total_tarif = parse_i64_cell(get(i_tot));
        if inacbg.is_empty() && tarif_rs == 0 && total_tarif == 0 {
            continue;
        }
        let raw_sep = get(i_sep);
        let raw_mrn = get(i_mrn);
        let dis_date = get(i_dis);
        let ep_seed = if !raw_sep.is_empty() {
            raw_sep.to_string()
        } else {
            format!("{raw_mrn}|{dis_date}|{inacbg}|{row_i}")
        };
        let ep_key = format!("ek-{}", hash_fnv1a(&ep_seed));
        let mrn_hash = if raw_mrn.is_empty() {
            Value::Null
        } else {
            Value::String(hash_fnv1a(raw_mrn))
        };
        let sev_raw = get(i_sev).to_uppercase();
        let sev = if sev_raw.contains("III") || sev_raw == "3" || inacbg.ends_with("-III") {
            "III"
        } else if sev_raw.contains("II") || sev_raw == "2" || inacbg.ends_with("-II") {
            "II"
        } else {
            "I"
        };
        out.push(json!({
            "episode_key": ep_key,
            "mrn_hash": mrn_hash,
            "discharge_date": dis_date,
            "kelas_rawat": parse_i64_cell(get(i_kls)).clamp(1, 3),
            "los": parse_i64_cell(get(i_los)).max(1),
            "icu_indikator": parse_i64_cell(get(i_icu)),
            "inacbg_code": inacbg,
            "inacbg_desc": get(i_desc),
            "severity_level": sev,
            "primary_icd10": get(i_icd).split(';').next().unwrap_or("").trim(),
            "dpjp_nama_baku": get(i_dpjp),
            "smf": if get(i_smf).is_empty() { "Umum / Lintas SMF" } else { get(i_smf) },
            "tarif_inacbg": total_tarif,
            "tarif_sp": parse_i64_cell(get(i_sp)),
            "tarif_sr": parse_i64_cell(get(i_sr)),
            "tarif_si": parse_i64_cell(get(i_si)),
            "tarif_sd": parse_i64_cell(get(i_sd)),
            "tarif_subacute": parse_i64_cell(get(i_sub)),
            "tarif_chronic": parse_i64_cell(get(i_chr)),
            "total_tarif": total_tarif,
            "tarif_rs": tarif_rs,
            "prosedur_non_bedah": parse_i64_cell(get(i_pnb)),
            "prosedur_bedah": parse_i64_cell(get(i_pb)),
            "konsultasi": parse_i64_cell(get(i_kon)),
            "tenaga_ahli": parse_i64_cell(get(i_ta)),
            "keperawatan": parse_i64_cell(get(i_kep)),
            "penunjang": parse_i64_cell(get(i_pnj)),
            "radiologi": parse_i64_cell(get(i_rad)),
            "laboratorium": parse_i64_cell(get(i_lab)),
            "pelayanan_darah": parse_i64_cell(get(i_drh)),
            "rehabilitasi": parse_i64_cell(get(i_reh)),
            "kamar_akomodasi": parse_i64_cell(get(i_kmr)),
            "rawat_intensif": parse_i64_cell(get(i_int)),
            "obat": parse_i64_cell(get(i_obt)),
            "alkes": parse_i64_cell(get(i_alk)),
            "bmhp": parse_i64_cell(get(i_bmh)),
            "sewa_alat": parse_i64_cell(get(i_swa)),
            "obat_kronis": parse_i64_cell(get(i_okr)),
            "obat_kemo": parse_i64_cell(get(i_okm))
        }));
    }
    if out.is_empty() {
        return Err("Tidak ada baris episode E-Klaim valid yang ditemukan.".to_string());
    }
    Ok(out)
}

#[component]
pub fn VisiteOppePanel(
    api_origin: String,
    auth_token: String,
    year: ReadSignal<i32>,
    room_id: ReadSignal<Option<i64>>,
    month: ReadSignal<Option<i32>>,
    reload_tick: ReadSignal<u32>,
    input: VisiteOppeInput,
) -> impl IntoView {
    let (view_mode, set_view_mode) = signal("dpjp".to_string());
    let (rank_tab, set_rank_tab) = signal("smf".to_string());
    let (right_tab, set_right_tab) = signal("hour".to_string());
    let (rpc_data, set_rpc_data) = signal(Option::<Value>::None);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);
    let fb_sv = StoredValue::new(input);

    Effect::new(move |_| {
        let y = year.get();
        let r = room_id.get();
        let m = month.get();
        let _rt = reload_tick.get();
        let o = origin_sv.get_value();
        let t = token_sv.get_value();
        if t.trim().is_empty() {
            return;
        }
        spawn_local(async move {
            let payload = json!({ "profile_year": y, "room_id": r, "month": m });
            if let Ok(v) = api_post(
                &o,
                &t,
                "/api/v1/patients/pola-perawatan/visite-oppe",
                payload,
            )
            .await
                && v["status"].as_i64() == Some(200)
            {
                set_rpc_data.set(Some(v));
            }
        });
    });

    view! {
        <div style="display:flex;flex-direction:column;gap:14px">
            {move || {
                let d = rpc_data.get();
                let fb = fb_sv.get_value();
                let has_time = d.as_ref().and_then(|v| v["has_time_data"].as_bool()).unwrap_or(false);
                let total_obs = d.as_ref().and_then(|v| v["total_observations"].as_u64()).unwrap_or(fb.total_observations as u64);
                let inm_pct = d.as_ref().and_then(|v| v["inm_compliance_pct"].as_f64());
                let med_time = d.as_ref().and_then(|v| v["median_visite_time"].as_str()).map(|s| s.to_string());
                let hol_dpjp = d.as_ref().and_then(|v| v["holiday_dpjp_count"].as_u64()).unwrap_or(0);
                let no_visit = d.as_ref().and_then(|v| v["never_visited_count"].as_u64()).unwrap_or(0);

                let by_dpjp = d.as_ref().and_then(|v| v["by_dpjp"].as_array()).cloned().unwrap_or_default();
                let by_smf = d.as_ref().and_then(|v| v["by_smf"].as_array()).cloned().unwrap_or_default();
                let by_dpjp_rank = by_dpjp.clone();
                let by_smf_rank = by_smf.clone();
                let by_ward = d.as_ref().and_then(|v| v["by_ward"].as_array()).cloned().unwrap_or_default();
                let by_hour = d.as_ref().and_then(|v| v["by_hour"].as_array()).cloned().unwrap_or_default();
                let max_h = by_hour.iter().map(|h| h["count"].as_u64().unwrap_or(0)).max().unwrap_or(1).max(1);
                let monthly = d.as_ref().and_then(|v| v["monthly_trend"].as_array()).cloned().unwrap_or_default();

                view! {
                    <div style="display:grid;gap:12px;grid-template-columns:repeat(auto-fit,minmax(170px,1fr))">
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                            <span style="font-size:11px;color:var(--muted)">"Kepatuhan Visite INM"</span>
                            <strong style="font-size:20px;line-height:1.2">{inm_pct.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "Belum ada data".to_string())}</strong>
                            <span style="font-size:11px;color:var(--muted)">{format!("{total_obs} observasi rawat inap")}</span>
                        </div>
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                            <span style="font-size:11px;color:var(--muted)">"Median Jam Visite"</span>
                            <strong style="font-size:20px;line-height:1.2">{med_time.unwrap_or_else(|| "Belum ada data".to_string())}</strong>
                            <span style="font-size:11px;color:var(--muted)">"Target INM 06:00–14:00 WIB"</span>
                        </div>
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                            <span style="font-size:11px;color:var(--muted)">"DPJP Visite Hari Libur"</span>
                            <strong style="font-size:20px;line-height:1.2">{hol_dpjp}</strong>
                            <span style="font-size:11px;color:var(--muted)">"Sabtu, Minggu & libur nasional"</span>
                        </div>
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px">
                            <span style="font-size:11px;color:var(--muted)">"Tidak Pernah Visite"</span>
                            <strong style="font-size:20px;line-height:1.2">{no_visit}</strong>
                            <span style="font-size:11px;color:var(--muted)">"Episode tanpa catatan visite"</span>
                        </div>
                    </div>

                    <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(320px,1fr));gap:14px">
                        <section class="card" style="padding:14px">
                            <div style="display:flex;justify-content:space-between;align-items:center;gap:6px;flex-wrap:wrap;margin-bottom:10px">
                                <h4 style="margin:0">"Peringkat Kepatuhan"</h4>
                                <div style="display:flex;gap:4px;flex-wrap:wrap">
                                    <button type="button" class=move || if rank_tab.get() == "smf" { "btn primary" } else { "btn" } on:click=move |_| set_rank_tab.set("smf".to_string())>"Per SMF"</button>
                                    <button type="button" class=move || if rank_tab.get() == "top10" { "btn primary" } else { "btn" } on:click=move |_| set_rank_tab.set("top10".to_string())>"Top 10 DPJP"</button>
                                    <button type="button" class=move || if rank_tab.get() == "coach" { "btn primary" } else { "btn" } on:click=move |_| set_rank_tab.set("coach".to_string())>"Pembinaan (<80%)"</button>
                                </div>
                            </div>
                            {move || match rank_tab.get().as_str() {
                                "smf" => {
                                    let rows = by_smf_rank.clone();
                                    view! {
                                        <div class="qlw-table-wrap"><table class="qlw-table">
                                            <thead><tr><th>"SMF"</th><th class="qlw-num">"Episode"</th><th class="qlw-num">"Patuh"</th></tr></thead>
                                            <tbody>
                                                {if rows.is_empty() {
                                                    view! { <tr><td colspan="3" style="text-align:center;color:var(--muted)">"Belum ada data SMF."</td></tr> }.into_any()
                                                } else {
                                                    rows.into_iter().map(|r| view! {
                                                        <tr>
                                                            <td><strong>{r["smf"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                            <td class="qlw-num">{r["total_episodes"].as_i64().unwrap_or(0)}</td>
                                                            <td class="qlw-num">{r["compliance_pct"].as_f64().map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string())}</td>
                                                        </tr>
                                                    }).collect_view().into_any()
                                                }}
                                            </tbody>
                                        </table></div>
                                    }.into_any()
                                }
                                "top10" => {
                                    let mut rows = by_dpjp_rank.clone();
                                    rows.sort_by(|a, b| b["compliance_pct"].as_f64().unwrap_or(-1.0).partial_cmp(&a["compliance_pct"].as_f64().unwrap_or(-1.0)).unwrap_or(std::cmp::Ordering::Equal));
                                    rows.truncate(10);
                                    view! {
                                        <div class="qlw-table-wrap"><table class="qlw-table">
                                            <thead><tr><th>"DPJP"</th><th class="qlw-num">"Ep"</th><th class="qlw-num">"Patuh"</th></tr></thead>
                                            <tbody>
                                                {if rows.is_empty() {
                                                    view! { <tr><td colspan="3" style="text-align:center;color:var(--muted)">"Belum ada data DPJP."</td></tr> }.into_any()
                                                } else {
                                                    rows.into_iter().map(|r| view! {
                                                        <tr>
                                                            <td><strong>{r["dpjp"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                            <td class="qlw-num">{r["total_episodes"].as_i64().unwrap_or(0)}</td>
                                                            <td class="qlw-num">{r["compliance_pct"].as_f64().map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string())}</td>
                                                        </tr>
                                                    }).collect_view().into_any()
                                                }}
                                            </tbody>
                                        </table></div>
                                    }.into_any()
                                }
                                _ => {
                                    let rows: Vec<Value> = by_dpjp_rank.iter().filter(|r| r["compliance_pct"].as_f64().is_some_and(|v| v < 80.0)).cloned().collect();
                                    view! {
                                        <div class="qlw-table-wrap"><table class="qlw-table">
                                            <thead><tr><th>"DPJP (<80%)"</th><th class="qlw-num">"Ep"</th><th class="qlw-num">"Patuh"</th></tr></thead>
                                            <tbody>
                                                {if rows.is_empty() {
                                                    view! { <tr><td colspan="3" style="text-align:center;color:var(--muted)">"Tidak ada DPJP di bawah ambang 80% pada data tercatat."</td></tr> }.into_any()
                                                } else {
                                                    rows.into_iter().map(|r| view! {
                                                        <tr>
                                                            <td><strong>{r["dpjp"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                            <td class="qlw-num">{r["total_episodes"].as_i64().unwrap_or(0)}</td>
                                                            <td class="qlw-num">{r["compliance_pct"].as_f64().map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string())}</td>
                                                        </tr>
                                                    }).collect_view().into_any()
                                                }}
                                            </tbody>
                                        </table></div>
                                    }.into_any()
                                }
                            }}
                        </section>

                        <section class="card" style="padding:14px">
                            <div style="display:flex;justify-content:space-between;align-items:center;gap:6px;flex-wrap:wrap;margin-bottom:10px">
                                <h4 style="margin:0">"Distribusi & Tren Visite"</h4>
                                <div style="display:flex;gap:4px;flex-wrap:wrap">
                                    <button type="button" class=move || if right_tab.get() == "hour" { "btn primary" } else { "btn" } on:click=move |_| set_right_tab.set("hour".to_string())>"Jam Visite"</button>
                                    <button type="button" class=move || if right_tab.get() == "trend" { "btn primary" } else { "btn" } on:click=move |_| set_right_tab.set("trend".to_string())>"Tren Bulanan"</button>
                                </div>
                            </div>
                            {move || if right_tab.get() == "hour" {
                                if !has_time {
                                    view! { <div style="padding:24px;text-align:center;color:var(--muted);font-size:12px">"Belum ada data jam visite tercatat pada periode ini."</div> }.into_any()
                                } else {
                                    let hrs = by_hour.clone();
                                    view! {
                                        <div style="display:flex;align-items:flex-end;gap:4px;height:130px;padding-top:10px">
                                            {hrs.into_iter().map(|h| {
                                                let hr = h["hour"].as_u64().unwrap_or(6);
                                                let cnt = h["count"].as_u64().unwrap_or(0);
                                                let pct = ((cnt as f64 / max_h as f64) * 100.0).min(100.0);
                                                view! {
                                                    <div style="flex:1;display:flex;flex-direction:column;align-items:center;gap:4px;height:100%;justify-content:flex-end" title=format!("{hr:02}:00 · {cnt} visite")>
                                                        <div style=format!("width:100%;height:{pct:.1}%;min-height:2px;background:var(--accent);border-radius:3px 3px 0 0")></div>
                                                        <span style="font-size:9px;color:var(--muted)">{format!("{hr:02}")}</span>
                                                    </div>
                                                }
                                            }).collect_view()}
                                        </div>
                                    }.into_any()
                                }
                            } else {
                                let m_view = monthly.clone();
                                view! {
                                    <div class="qlw-table-wrap"><table class="qlw-table">
                                        <thead><tr><th>"Bulan"</th><th class="qlw-num">"Observasi"</th><th class="qlw-num">"Kepatuhan"</th></tr></thead>
                                        <tbody>
                                            {m_view.into_iter().map(|r| {
                                                let m = r["month"].as_u64().unwrap_or(1) as usize;
                                                let mlbl = MONTHS_SHORT.get(m.saturating_sub(1)).copied().unwrap_or("—");
                                                view! {
                                                    <tr>
                                                        <td>{mlbl}</td>
                                                        <td class="qlw-num">{r["obs"].as_i64().unwrap_or(0)}</td>
                                                        <td class="qlw-num"><strong>{format!("{:.1}%", r["compliance_pct"].as_f64().unwrap_or(0.0))}</strong></td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table></div>
                                }.into_any()
                            }}
                        </section>
                    </div>

                    <div style="display:flex;gap:6px;flex-wrap:wrap">
                        <button type="button" class=move || if view_mode.get() == "dpjp" { "btn primary" } else { "btn" } on:click=move |_| set_view_mode.set("dpjp".to_string())>"Per DPJP (OPPE)"</button>
                        <button type="button" class=move || if view_mode.get() == "smf" { "btn primary" } else { "btn" } on:click=move |_| set_view_mode.set("smf".to_string())>"Per SMF"</button>
                        <button type="button" class=move || if view_mode.get() == "ward" { "btn primary" } else { "btn" } on:click=move |_| set_view_mode.set("ward".to_string())>"Per Ruang Rawat"</button>
                    </div>

                    {move || match view_mode.get().as_str() {
                        "dpjp" => {
                            let rows = by_dpjp.clone();
                            view! {
                                <div class="qlw-table-wrap"><table class="qlw-table">
                                    <thead><tr><th>"DPJP"</th><th>"SMF"</th><th class="qlw-num">"Episode"</th><th class="qlw-num">"Median Jam"</th><th class="qlw-num">"Kepatuhan INM"</th></tr></thead>
                                    <tbody>
                                        {if rows.is_empty() {
                                            view! { <tr><td colspan="5" style="text-align:center;color:var(--muted)">"Belum ada data OPPE DPJP."</td></tr> }.into_any()
                                        } else {
                                            rows.into_iter().map(|r| view! {
                                                <tr>
                                                    <td><strong>{r["dpjp"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                    <td>{r["smf"].as_str().unwrap_or("—").to_string()}</td>
                                                    <td class="qlw-num">{r["total_episodes"].as_i64().unwrap_or(0)}</td>
                                                    <td class="qlw-num">{r["median_time"].as_str().unwrap_or("—").to_string()}</td>
                                                    <td class="qlw-num"><strong>{r["compliance_pct"].as_f64().map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string())}</strong></td>
                                                </tr>
                                            }).collect_view().into_any()
                                        }}
                                    </tbody>
                                </table></div>
                            }.into_any()
                        }
                        "smf" => {
                            let rows = by_smf.clone();
                            view! {
                                <div class="qlw-table-wrap"><table class="qlw-table">
                                    <thead><tr><th>"SMF"</th><th class="qlw-num">"Jumlah DPJP"</th><th class="qlw-num">"Total Episode"</th><th class="qlw-num">"Kepatuhan INM"</th></tr></thead>
                                    <tbody>
                                        {rows.into_iter().map(|r| view! {
                                            <tr>
                                                <td><strong>{r["smf"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                <td class="qlw-num">{r["dpjp_count"].as_i64().unwrap_or(0)}</td>
                                                <td class="qlw-num">{r["total_episodes"].as_i64().unwrap_or(0)}</td>
                                                <td class="qlw-num"><strong>{r["compliance_pct"].as_f64().map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string())}</strong></td>
                                            </tr>
                                        }).collect_view()}
                                    </tbody>
                                </table></div>
                            }.into_any()
                        }
                        _ => {
                            let rows = by_ward.clone();
                            view! {
                                <div class="qlw-table-wrap"><table class="qlw-table">
                                    <thead><tr><th>"Ruang Rawat Inap"</th><th class="qlw-num">"Total Episode"</th><th class="qlw-num">"Kepatuhan INM"</th></tr></thead>
                                    <tbody>
                                        {rows.into_iter().map(|r| view! {
                                            <tr>
                                                <td><strong>{r["room_name"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                <td class="qlw-num">{r["total_episodes"].as_i64().unwrap_or(0)}</td>
                                                <td class="qlw-num"><strong>{r["compliance_pct"].as_f64().map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".to_string())}</strong></td>
                                            </tr>
                                        }).collect_view()}
                                    </tbody>
                                </table></div>
                            }.into_any()
                        }
                    }}
                }
            }}
        </div>
    }
}

#[component]
pub fn BiayaRiilCasemixPanel(
    api_origin: String,
    auth_token: String,
    year: ReadSignal<i32>,
    room_id: ReadSignal<Option<i64>>,
    month: ReadSignal<Option<i32>>,
    reload_tick: ReadSignal<u32>,
    input: BiayaRiilInput,
) -> impl IntoView {
    let (kelas, set_kelas) = signal("ALL".to_string());
    let (div_tab, set_div_tab) = signal("inacbg".to_string());
    let (comp_tab, set_comp_tab) = signal("pareto".to_string());
    let (local_tick, set_local_tick) = signal(0u32);
    let (rpc_data, set_rpc_data) = signal(Option::<Value>::None);
    let (import_msg, set_import_msg) = signal(Option::<String>::None);
    let (importing, set_importing) = signal(false);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);
    let fb_sv = StoredValue::new(input);

    Effect::new(move |_| {
        let y = year.get();
        let _r = room_id.get();
        let m = month.get();
        let k = kelas.get();
        let _rt = reload_tick.get();
        let _lt = local_tick.get();
        let o = origin_sv.get_value();
        let t = token_sv.get_value();
        if t.trim().is_empty() {
            return;
        }
        spawn_local(async move {
            let payload = json!({ "profile_year": y, "month": m, "kelas": k });
            if let Ok(v) = api_post(
                &o,
                &t,
                "/api/v1/patients/pola-perawatan/biaya-riil",
                payload,
            )
            .await
                && v["status"].as_i64() == Some(200)
            {
                set_rpc_data.set(Some(v));
            }
        });
    });

    let on_pick_file = move |ev: web_sys::Event| {
        let Some(input_el) = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(file) = input_el.files().and_then(|fl| fl.get(0)) else {
            return;
        };
        let o = origin_sv.get_value();
        let t = token_sv.get_value();
        set_importing.set(true);
        set_import_msg.set(Some(
            "Memproses file E-Klaim di RAM browser (Zero-PHI)...".to_string(),
        ));
        spawn_local(async move {
            let tsv_res: Result<String, String> = async {
                let win = web_sys::window().ok_or("Window tidak tersedia")?;
                let imp = js_sys::Reflect::get(&win, &JsValue::from_str("AurekaStaffImporter"))
                    .map_err(|_| "Parser XLSX browser tidak ditemukan")?;
                let func = js_sys::Reflect::get(&imp, &JsValue::from_str("parseRawSheetToTsv"))
                    .map_err(|_| "parseRawSheetToTsv tidak tersedia")?
                    .dyn_into::<js_sys::Function>()
                    .map_err(|_| "parseRawSheetToTsv bukan fungsi")?;
                let promise_val = func
                    .call1(&imp, &file)
                    .map_err(|_| "Gagal membaca file .xlsx/.csv/.tsv")?;
                let promise: js_sys::Promise = promise_val
                    .dyn_into()
                    .map_err(|_| "Hasil parser bukan Promise")?;
                let resolved = JsFuture::from(promise)
                    .await
                    .map_err(|e| format!("Gagal ekstrak sheet: {:?}", e))?;
                resolved
                    .as_string()
                    .ok_or_else(|| "Output sheet kosong".to_string())
            }
            .await;

            match tsv_res.and_then(|tsv| parse_eklaim_tsv_zero_phi(&tsv)) {
                Ok(episodes) => {
                    let count = episodes.len();
                    match api_post(
                        &o,
                        &t,
                        "/api/v1/patients/eklaim/upsert",
                        json!({ "episodes": episodes }),
                    )
                    .await
                    {
                        Ok(_) => {
                            set_import_msg.set(Some(format!(
                                "Berhasil mengimpor {count} episode E-Klaim (Zero-PHI)."
                            )));
                            set_local_tick.update(|n| *n += 1);
                        }
                        Err(e) => {
                            set_import_msg.set(Some(format!("Gagal menyimpan ke database: {e}")));
                        }
                    }
                }
                Err(e) => {
                    set_import_msg.set(Some(format!("Impor dibatalkan: {e}")));
                }
            }
            set_importing.set(false);
        });
    };

    view! {
        <div style="display:flex;flex-direction:column;gap:14px">
            <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;flex-wrap:wrap">
                <div style="display:flex;gap:6px;flex-wrap:wrap">
                    <button type="button" class=move || if kelas.get() == "ALL" { "btn primary" } else { "btn" } on:click=move |_| set_kelas.set("ALL".to_string())>"Semua Kelas"</button>
                    <button type="button" class=move || if kelas.get() == "1" { "btn primary" } else { "btn" } on:click=move |_| set_kelas.set("1".to_string())>"Kelas 1"</button>
                    <button type="button" class=move || if kelas.get() == "2" { "btn primary" } else { "btn" } on:click=move |_| set_kelas.set("2".to_string())>"Kelas 2"</button>
                    <button type="button" class=move || if kelas.get() == "3" { "btn primary" } else { "btn" } on:click=move |_| set_kelas.set("3".to_string())>"Kelas 3"</button>
                </div>
                <label class="btn primary" style="cursor:pointer">
                    {move || if importing.get() { "Mengimpor..." } else { "+ Impor E-Klaim (.xlsx/.csv/.tsv)" }}
                    <input type="file" accept=".xlsx,.csv,.tsv" style="display:none" on:change=on_pick_file />
                </label>
            </div>

            {move || import_msg.get().map(|m| view! { <div class="chip info">{m}</div> })}

            {move || {
                let d = rpc_data.get();
                let fb = fb_sv.get_value();
                let matched = d.as_ref().and_then(|v| v["matched_episodes"].as_u64()).unwrap_or(fb.matched_episodes as u64);
                let tarif_rs = d.as_ref().and_then(|v| v["total_tarif_rs"].as_f64()).unwrap_or(fb.total_tarif_rs);
                let tarif_cbg = d.as_ref().and_then(|v| v["total_tariff_inacbg"].as_f64()).unwrap_or(fb.total_tariff_inacbg);
                let selisih = d.as_ref().and_then(|v| v["total_selisih"].as_f64()).unwrap_or(fb.total_selisih);
                let eff_pot = d.as_ref().and_then(|v| v["efficiency_potential"].as_f64()).unwrap_or(0.0);
                let sev1 = d.as_ref().and_then(|v| v["severity_i"].as_u64()).unwrap_or(0);
                let sev2 = d.as_ref().and_then(|v| v["severity_ii"].as_u64()).unwrap_or(0);
                let sev3 = d.as_ref().and_then(|v| v["severity_iii"].as_u64()).unwrap_or(0);

                let by_inacbg = d.as_ref().and_then(|v| v["by_inacbg"].as_array()).cloned().unwrap_or_default();
                let by_smf = d.as_ref().and_then(|v| v["by_smf"].as_array()).cloned().unwrap_or_default();
                let by_kelas = d.as_ref().and_then(|v| v["by_kelas"].as_array()).cloned().unwrap_or_default();
                let pareto = d.as_ref().and_then(|v| v["pareto_18_components"].as_array()).cloned().unwrap_or_default();
                let scmg = d.as_ref().and_then(|v| v["special_cmg_breakdown"].as_array()).cloned().unwrap_or_default();
                let opt_sev1 = d.as_ref().and_then(|v| v["optimization_queue"]["sev1_high_cost"].as_u64()).unwrap_or(0);
                let opt_scmg = d.as_ref().and_then(|v| v["optimization_queue"]["special_cmg_candidate"].as_u64()).unwrap_or(0);
                let opt_los = d.as_ref().and_then(|v| v["optimization_queue"]["deficit_over_los"].as_u64()).unwrap_or(0);

                view! {
                    <div style="display:grid;gap:12px;grid-template-columns:repeat(auto-fit,minmax(170px,1fr))">
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px"><span style="font-size:11px;color:var(--muted)">"Total Biaya Riil RS"</span><strong style="font-size:20px;line-height:1.2">{fmt_idr(tarif_rs)}</strong><span style="font-size:11px;color:var(--muted)">{format!("{matched} episode")}</span></div>
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px"><span style="font-size:11px;color:var(--muted)">"Total Tarif INA-CBG"</span><strong style="font-size:20px;line-height:1.2">{fmt_idr(tarif_cbg)}</strong><span style="font-size:11px;color:var(--muted)">{format!("Sev I:{sev1} · II:{sev2} · III:{sev3}")}</span></div>
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px"><span style="font-size:11px;color:var(--muted)">"Selisih (Surplus/Defisit)"</span><strong style="font-size:20px;line-height:1.2">{fmt_idr(selisih)}</strong><span style="font-size:11px;color:var(--muted)">{if selisih >= 0.0 { "Surplus klaim" } else { "Defisit klaim" }}</span></div>
                        <div class="card" style="padding:12px;display:flex;flex-direction:column;gap:4px"><span style="font-size:11px;color:var(--muted)">"Potensi Efisiensi"</span><strong style="font-size:20px;line-height:1.2">{fmt_idr(eff_pot)}</strong><span style="font-size:11px;color:var(--muted)">{format!("Sev I tinggi: {opt_sev1} · CMG: {opt_scmg} · >LOS: {opt_los}")}</span></div>
                    </div>

                    <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(320px,1fr));gap:14px">
                        <section class="card" style="padding:14px">
                            <div style="display:flex;justify-content:space-between;align-items:center;gap:6px;flex-wrap:wrap;margin-bottom:10px">
                                <h4 style="margin:0">"Surplus vs Defisit"</h4>
                                <div style="display:flex;gap:4px;flex-wrap:wrap">
                                    <button type="button" class=move || if div_tab.get() == "inacbg" { "btn primary" } else { "btn" } on:click=move |_| set_div_tab.set("inacbg".to_string())>"INA-CBG"</button>
                                    <button type="button" class=move || if div_tab.get() == "smf" { "btn primary" } else { "btn" } on:click=move |_| set_div_tab.set("smf".to_string())>"SMF"</button>
                                    <button type="button" class=move || if div_tab.get() == "kelas" { "btn primary" } else { "btn" } on:click=move |_| set_div_tab.set("kelas".to_string())>"Kelas"</button>
                                </div>
                            </div>
                            {move || {
                                let rows = match div_tab.get().as_str() {
                                    "smf" => by_smf.clone(),
                                    "kelas" => by_kelas.clone(),
                                    _ => by_inacbg.clone(),
                                };
                                view! {
                                    <div class="qlw-table-wrap"><table class="qlw-table">
                                        <thead><tr><th>"Kelompok"</th><th class="qlw-num">"Ep"</th><th class="qlw-num">"Biaya RS"</th><th class="qlw-num">"Selisih"</th></tr></thead>
                                        <tbody>
                                            {if rows.is_empty() {
                                                view! { <tr><td colspan="4" style="text-align:center;color:var(--muted)">"Belum ada data E-Klaim pada filter aktif."</td></tr> }.into_any()
                                            } else {
                                                rows.into_iter().map(|r| view! {
                                                    <tr>
                                                        <td><strong>{r["label"].as_str().unwrap_or("—").to_string()}</strong></td>
                                                        <td class="qlw-num">{r["episodes"].as_i64().unwrap_or(0)}</td>
                                                        <td class="qlw-num">{fmt_idr(r["tarif_rs"].as_f64().unwrap_or(0.0))}</td>
                                                        <td class="qlw-num"><strong>{fmt_idr(r["selisih"].as_f64().unwrap_or(0.0))}</strong></td>
                                                    </tr>
                                                }).collect_view().into_any()
                                            }}
                                        </tbody>
                                    </table></div>
                                }
                            }}
                        </section>

                        <section class="card" style="padding:14px">
                            <div style="display:flex;justify-content:space-between;align-items:center;gap:6px;flex-wrap:wrap;margin-bottom:10px">
                                <h4 style="margin:0">"Komponen Biaya Riil"</h4>
                                <div style="display:flex;gap:4px;flex-wrap:wrap">
                                    <button type="button" class=move || if comp_tab.get() == "pareto" { "btn primary" } else { "btn" } on:click=move |_| set_comp_tab.set("pareto".to_string())>"Pareto Biaya"</button>
                                    <button type="button" class=move || if comp_tab.get() == "scmg" { "btn primary" } else { "btn" } on:click=move |_| set_comp_tab.set("scmg".to_string())>"Special CMG"</button>
                                </div>
                            </div>
                            {move || {
                                let rows = if comp_tab.get() == "scmg" { scmg.clone() } else { pareto.clone() };
                                let total_amt: f64 = rows.iter().map(|r| r["amount"].as_f64().unwrap_or(0.0)).sum::<f64>().max(1.0);
                                if rows.is_empty() || rows.iter().all(|r| r["amount"].as_f64().unwrap_or(0.0) <= 0.0) {
                                    view! { <div style="padding:24px;text-align:center;color:var(--muted);font-size:12px">"Belum ada rincian komponen biaya pada filter aktif."</div> }.into_any()
                                } else {
                                    view! {
                                        <div style="display:flex;flex-direction:column;gap:8px">
                                            {rows.into_iter().take(10).map(|r| {
                                                let lbl = r["label"].as_str().unwrap_or("—").to_string();
                                                let amt = r["amount"].as_f64().unwrap_or(0.0);
                                                let pct = ((amt / total_amt) * 100.0).min(100.0);
                                                view! {
                                                    <div style="display:grid;grid-template-columns:130px 1fr 96px;gap:8px;align-items:center;font-size:12px">
                                                        <span>{lbl}</span>
                                                        <div style="height:10px;background:var(--surface-2);border-radius:4px;overflow:hidden">
                                                            <div style=format!("height:100%;width:{pct:.1}%;background:var(--accent)")></div>
                                                        </div>
                                                        <strong class="qlw-num">{format!("{:.1}%", pct)}</strong>
                                                    </div>
                                                }
                                            }).collect_view()}
                                        </div>
                                    }.into_any()
                                }
                            }}
                        </section>
                    </div>
                }
            }}
        </div>
    }
}
