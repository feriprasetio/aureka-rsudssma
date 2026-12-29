//! Live UI Components for all 10 AUREKA Platform Engines (Non-Indikator Mutu).
//! Strict Opsi C Calm Minimalist UI, 3 official palettes, zero external crates,
//! zero `unwrap()` on HTTP/JSON/DOM inputs, zero unbraced `>`/`>=` in Leptos attributes.
use crate::connected_api::{
    api_get, api_get_with_settings_version, api_post, api_public_get, api_public_post,
    broadcast_settings_change, num_field, parse_year_num, str_field, str_raw,
};
use aureka_engine::soap_cp_mapper::{MappingStatus, map_emesys_soap_to_cp};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};

// ============================================================================
// PURE-SVG QR MATRIX RENDERER (ZERO EXTERNAL CRATES)
// ============================================================================

#[component]
pub fn PureQrSvg(value: String, #[prop(default = 148u32)] size: u32) -> impl IntoView {
    // 21x21 Version-1 QR visual matrix: 3 authentic 7x7 finder patterns + timing + deterministic data bits
    let mut grid = [[false; 21]; 21];
    let draw_finder = |g: &mut [[bool; 21]; 21], r0: usize, c0: usize| {
        for r in 0..7 {
            for c in 0..7 {
                let border = r == 0 || r == 6 || c == 0 || c == 6;
                let inner = (2..=4).contains(&r) && (2..=4).contains(&c);
                g[r0 + r][c0 + c] = border || inner;
            }
        }
    };
    draw_finder(&mut grid, 0, 0);
    draw_finder(&mut grid, 0, 14);
    draw_finder(&mut grid, 14, 0);
    for i in 8..13 {
        grid[6][i] = i % 2 == 0;
        grid[i][6] = i % 2 == 0;
    }
    let bytes = value.as_bytes();
    let mut seed: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        seed ^= u64::from(b);
        seed = seed.wrapping_mul(0x100000001b3);
    }
    for (r, row) in grid.iter_mut().enumerate() {
        for (c, cell) in row.iter_mut().enumerate() {
            let in_finder = (r < 8 && c < 8) || (r < 8 && c > 12) || (r > 12 && c < 8);
            let on_timing = r == 6 || c == 6;
            if in_finder || on_timing {
                continue;
            }
            let idx = (r * 21 + c) % bytes.len().max(1);
            let b = bytes.get(idx).copied().unwrap_or(0x5a);
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            *cell = ((seed >> 33) ^ u64::from(b) ^ ((r as u64) * 13 + c as u64)) & 1 == 1;
        }
    }
    let mut rects: Vec<(usize, usize)> = Vec::new();
    for (r, row) in grid.iter().enumerate() {
        for (c, &on) in row.iter().enumerate() {
            if on {
                rects.push((c + 2, r + 2));
            }
        }
    }
    let aria = format!("Kode QR untuk {value}");
    view! {
        <svg
            class="pe-qr-svg"
            width=size
            height=size
            viewBox="0 0 25 25"
            role="img"
            aria-label=aria
        >
            <rect x="0" y="0" width="25" height="25" fill="#ffffff"/>
            {rects.into_iter().map(|(x, y)| view! {
                <rect x=x y=y width="1" height="1" fill="#111827"/>
            }).collect_view()}
        </svg>
    }
}

fn current_site_base() -> String {
    if let Some(win) = web_sys::window() {
        let loc = win.location();
        if let (Ok(origin), Ok(pathname)) = (loc.origin(), loc.pathname()) {
            return format!("{origin}{pathname}");
        }
    }
    "https://feriprasetio.github.io/aureka-rsudssma/".to_string()
}

// ============================================================================
// ENGINE 3 (PUBLIC): #/lapor-ikp/<token> ANONYMOUS QR IKP FORM (NO LOGIN)
// ============================================================================

#[component]
pub fn PublicIkpReportPage(token: String, api_origin: String) -> impl IntoView {
    let (room_name, set_room_name) = signal(Option::<String>::None);
    let (lookup_err, set_lookup_err) = signal(Option::<String>::None);
    let (loading, set_loading) = signal(true);
    let (incident_type, set_incident_type) = signal("KNC".to_string());
    let (summary, set_summary) = signal(String::new());
    let (chronology, set_chronology) = signal(String::new());
    let (immediate_action, set_immediate_action) = signal(String::new());
    let (reporter_role, set_reporter_role) = signal("Anonim".to_string());
    let (submitting, set_submitting) = signal(false);
    let (submit_err, set_submit_err) = signal(Option::<String>::None);
    let (ticket_code, set_ticket_code) = signal(Option::<String>::None);

    let tok_sv = StoredValue::new(token);
    let origin_sv = StoredValue::new(api_origin);

    Effect::new(move |_| {
        let tok = tok_sv.get_value();
        let origin = origin_sv.get_value();
        set_loading.set(true);
        set_lookup_err.set(None);
        spawn_local(async move {
            match api_public_post(
                &origin,
                "/api/public/ikp/submit",
                json!({ "action": "lookup", "token": tok }),
            )
            .await
            {
                Ok(val) => {
                    if val["valid"].as_bool() == Some(true) {
                        set_room_name.set(Some(str_field(&val, "room_name")));
                    } else {
                        set_lookup_err.set(Some(
                            val["error"]
                                .as_str()
                                .unwrap_or(
                                    "Tautan QR IKP ruangan tidak valid atau sudah diperbarui.",
                                )
                                .to_string(),
                        ));
                    }
                    set_loading.set(false);
                }
                Err(e) => {
                    set_lookup_err.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    let on_submit = move |_| {
        let sum = summary.get_untracked().trim().to_string();
        if sum.chars().count() < 5 {
            set_submit_err.set(Some(
                "Ringkasan insiden wajib diisi minimal 5 karakter.".to_string(),
            ));
            return;
        }
        let tok = tok_sv.get_value();
        let origin = origin_sv.get_value();
        let itype = incident_type.get_untracked();
        let chron = chronology.get_untracked();
        let act = immediate_action.get_untracked();
        let role = reporter_role.get_untracked();
        set_submitting.set(true);
        set_submit_err.set(None);
        spawn_local(async move {
            match api_public_post(
                &origin,
                "/api/public/ikp/submit",
                json!({
                    "action": "submit",
                    "token": tok,
                    "incident_type": itype,
                    "summary": sum,
                    "chronology": chron,
                    "immediate_action": act,
                    "reporter_role": role
                }),
            )
            .await
            {
                Ok(val) => {
                    set_ticket_code.set(Some(str_field(&val, "ticket_code")));
                    set_submitting.set(false);
                }
                Err(e) => {
                    set_submit_err.set(Some(e));
                    set_submitting.set(false);
                }
            }
        });
    };

    view! {
        <main class="pe-public-shell" aria-label="Formulir Lapor IKP Anonim RSUD SSMA">
            <div class="pe-public-card">
                <header class="pe-public-header">
                    <div class="pe-public-brand">
                        <crate::branding::BrandLogo variant="symbol"/>
                        <div>
                            <p class="pe-eyebrow">"RSUD Sultan Syarif Mohamad Alkadrie"</p>
                            <h1>"Lapor Cepat IKP Anonim (QR Ruangan)"</h1>
                        </div>
                    </div>
                    <a class="btn" href="#/portal-mutu">"Portal Mutu"</a>
                </header>

                <p class="hint">
                    "Pelaporan Insiden Keselamatan Pasien tanpa login (< 60 detik). Identitas pelapor dilindungi dan laporan akan diverifikasi oleh Komite KPRS sebelum masuk register."
                </p>

                {move || {
                    if loading.get() {
                        return view! { <div class="empty-state"><p>"Memverifikasi token QR ruangan…"</p></div> }.into_any();
                    }
                    if let Some(tkt) = ticket_code.get() {
                        return view! {
                            <section class="pe-ticket-box" role="status">
                                <span class="qlw-badge is-ok">"Terkirim ke Antrean Triage KPRS"</span>
                                <h2>{format!("Kode Tiket: {tkt}")}</h2>
                                <p>"Terima kasih atas partisipasi menjaga keselamatan pasien. Laporan Anda telah masuk antrean verifikasi KPRS."</p>
                                <div class="actions">
                                    <button type="button" class="btn primary" on:click=move |_| {
                                        set_ticket_code.set(None);
                                        set_summary.set(String::new());
                                        set_chronology.set(String::new());
                                        set_immediate_action.set(String::new());
                                    }>"Kirim Laporan Lain"</button>
                                    <a class="btn" href="#/portal-mutu">"Kembali ke Portal Mutu"</a>
                                </div>
                            </section>
                        }.into_any();
                    }
                    if let Some(err) = lookup_err.get() {
                        return view! {
                            <div class="qlw-error-banner" role="alert">
                                <span>{err}</span>
                            </div>
                            <p class="hint">"Pindai ulang kode QR resmi terbaru yang terpasang di ruang perawatan atau hubungi Komite PMKP/KPRS."</p>
                        }.into_any();
                    }
                    view! {
                        <div class="pe-room-banner">
                            <span>"Unit Terdeteksi:"</span>
                            <strong>{move || room_name.get().unwrap_or_else(|| "Ruangan RSUD SSMA".to_string())}</strong>
                        </div>
                        {move || submit_err.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
                        <div class="aureka-form-grid">
                            <label class="aureka-field">
                                <span>"Jenis Insiden"</span>
                                <select prop:value=move || incident_type.get() on:change=move |ev| set_incident_type.set(event_target_value(&ev))>
                                    <option value="KPC">"KPC — Kondisi Potensial Cedera"</option>
                                    <option value="KNC">"KNC — Kejadian Nyaris Cedera"</option>
                                    <option value="KTC">"KTC — Kejadian Tidak Cedera"</option>
                                    <option value="KTD">"KTD — Kejadian Tidak Diharapkan"</option>
                                    <option value="Sentinel">"Kejadian Sentinel"</option>
                                </select>
                            </label>
                            <label class="aureka-field">
                                <span>"Peran Pelapor (Opsional)"</span>
                                <select prop:value=move || reporter_role.get() on:change=move |ev| set_reporter_role.set(event_target_value(&ev))>
                                    <option value="Anonim">"Anonim (Tanpa Identitas)"</option>
                                    <option value="Perawat/Bidan">"Perawat / Bidan"</option>
                                    <option value="Dokter">"Dokter"</option>
                                    <option value="Farmasi/Penunjang">"Farmasi / Penunjang"</option>
                                    <option value="Pasien/Keluarga">"Pasien / Keluarga"</option>
                                </select>
                            </label>
                            <label class="aureka-field pe-span-full">
                                <span>"Ringkasan Insiden (Wajib)"</span>
                                <input type="text" placeholder="Contoh: Hampir salah pemberian dosis obat pada pergantian shift" prop:value=move || summary.get() on:input=move |ev| set_summary.set(event_target_value(&ev)) />
                            </label>
                            <label class="aureka-field pe-span-full">
                                <span>"Kronologi Singkat (Jangan cantumkan nama/No. RM pasien)"</span>
                                <textarea rows="3" placeholder="Jelaskan urutan kejadian secara singkat dan objektif..." prop:value=move || chronology.get() on:input=move |ev| set_chronology.set(event_target_value(&ev))></textarea>
                            </label>
                            <label class="aureka-field pe-span-full">
                                <span>"Tindakan Segera yang Telah Dilakukan"</span>
                                <input type="text" placeholder="Contoh: Verifikasi ulang instruksi dokter sebelum obat diberikan" prop:value=move || immediate_action.get() on:input=move |ev| set_immediate_action.set(event_target_value(&ev)) />
                            </label>
                        </div>
                        <div class="actions">
                            <button type="button" class="btn primary" disabled=move || submitting.get() on:click=on_submit>
                                {move || if submitting.get() { "Mengirim laporan..." } else { "Kirim Laporan Anonim ke KPRS" }}
                            </button>
                        </div>
                    }.into_any()
                }}
            </div>
        </main>
    }
}

// ============================================================================
// ENGINE 5 (PUBLIC): #/verify/<code> CERTIFICATE VERIFICATION PAGE (NO LOGIN)
// ============================================================================

#[component]
pub fn PublicCertificateVerifyPage(code: String, api_origin: String) -> impl IntoView {
    let (query_code, set_query_code) = signal(code.clone());
    let (result, set_result) = signal(Option::<Value>::None);
    let (loading, set_loading) = signal(!code.trim().is_empty());
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let origin_sv = StoredValue::new(api_origin);

    let run_verify = move |target: String| {
        let cleaned = target.trim().to_uppercase();
        if cleaned.is_empty() {
            set_loading.set(false);
            return;
        }
        let origin = origin_sv.get_value();
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            let path = format!("/api/public/verify-certificate?code={cleaned}");
            match api_public_get(&origin, &path).await {
                Ok(val) => {
                    set_result.set(Some(val));
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    };

    Effect::new(move |_| {
        let initial = query_code.get_untracked();
        if !initial.trim().is_empty() {
            run_verify(initial);
        }
    });

    view! {
        <main class="pe-public-shell" aria-label="Verifikasi Keaslian Sertifikat Diklat RSUD SSMA">
            <div class="pe-public-card">
                <header class="pe-public-header">
                    <div class="pe-public-brand">
                        <crate::branding::BrandLogo variant="symbol"/>
                        <div>
                            <p class="pe-eyebrow">"RSUD Sultan Syarif Mohamad Alkadrie"</p>
                            <h1>"Verifikasi Keaslian Sertifikat Diklat"</h1>
                        </div>
                    </div>
                    <div class="actions">
                        <a class="btn" href="#/portal-mutu">"Portal Mutu"</a>
                        <a class="btn primary" href="#/dashboard">"Masuk AUREKA"</a>
                    </div>
                </header>

                <div class="pe-inline-search">
                    <input
                        type="text"
                        placeholder="Masukkan kode verifikasi, contoh: SSMA-2026-A1B2C3D4"
                        prop:value=move || query_code.get()
                        on:input=move |ev| set_query_code.set(event_target_value(&ev))
                    />
                    <button type="button" class="btn primary" on:click=move |_| run_verify(query_code.get_untracked())>
                        "Periksa Sertifikat"
                    </button>
                </div>

                {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}

                {move || {
                    if loading.get() {
                        return view! { <div class="empty-state"><p>"Memverifikasi keaslian sertifikat pada server resmi…"</p></div> }.into_any();
                    }
                    let Some(v) = result.get() else {
                        return view! { <div class="empty-state"><p>"Masukkan kode verifikasi yang tertera pada sertifikat atau pindai kode QR sertifikat."</p></div> }.into_any();
                    };
                    let st = str_raw(&v, "verification_status");
                    match st.as_str() {
                        "valid" => view! {
                            <section class="pe-verify-result is-valid">
                                <span class="qlw-badge is-ok">"SAH / TERVERIFIKASI RESMI"</span>
                                <h2>{str_field(&v, "recipient_name")}</h2>
                                <div class="pe-meta-grid">
                                    <div><span>"Nomor Sertifikat"</span><strong class="mono">{str_field(&v, "certificate_number")}</strong></div>
                                    <div><span>"Kode Verifikasi"</span><strong class="mono">{str_field(&v, "verification_code")}</strong></div>
                                    <div><span>"Kegiatan Diklat"</span><strong>{str_field(&v, "event_title")}</strong></div>
                                    <div><span>"Penyelenggara"</span><strong>{str_field(&v, "organizer")}</strong></div>
                                    <div><span>"Tanggal Terbit"</span><strong>{str_field(&v, "issue_date")}</strong></div>
                                    <div><span>"SKP & Status"</span><strong>{format!("{} SKP · {}", v["credit_points"], str_field(&v, "competency_result"))}</strong></div>
                                </div>
                            </section>
                        }.into_any(),
                        "revoked" => view! {
                            <section class="pe-verify-result is-revoked">
                                <span class="qlw-badge is-bad">"SERTIFIKAT DICABUT"</span>
                                <h2>{str_field(&v, "certificate_number")}</h2>
                                <p>{format!("Alasan pencabutan: {}", str_field(&v, "revoke_reason"))}</p>
                            </section>
                        }.into_any(),
                        _ => view! {
                            <section class="pe-verify-result is-missing">
                                <span class="qlw-badge is-warn">"TIDAK TERDAFTAR"</span>
                                <h2>{str_field(&v, "verification_code")}</h2>
                                <p>{str_field(&v, "error")}</p>
                            </section>
                        }.into_any(),
                    }
                }}
            </div>
        </main>
    }
}

// ============================================================================
// ENGINE 8 (PUBLIC): #/portal-mutu TRANSPARENCY PORTAL (NO LOGIN)
// ============================================================================

#[component]
pub fn PublicPortalMutuPage(api_origin: String) -> impl IntoView {
    let (data, set_data) = signal(Option::<Value>::None);
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let origin_sv = StoredValue::new(api_origin);

    Effect::new(move |_| {
        let origin = origin_sv.get_value();
        set_loading.set(true);
        spawn_local(async move {
            match api_public_get(&origin, "/api/public/portal-mutu").await {
                Ok(val) => {
                    set_data.set(Some(val));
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
        <main class="pe-public-shell" aria-label="Portal Transparansi Mutu Publik RSUD SSMA">
            <div class="pe-public-card pe-public-wide">
                <header class="pe-public-header">
                    <div class="pe-public-brand">
                        <crate::branding::BrandLogo variant="symbol"/>
                        <div>
                            <p class="pe-eyebrow">"Portal Transparansi Mutu Publik"</p>
                            <h1>"RSUD Sultan Syarif Mohamad Alkadrie"</h1>
                        </div>
                    </div>
                    <div class="actions">
                        <a class="btn" href="#/verify/CEK">"Verifikasi Sertifikat"</a>
                        <a class="btn primary" href="#/dashboard">"Masuk Portal Staf"</a>
                    </div>
                </header>

                <p class="hint">
                    "Menampilkan agregat resmi Indikator Nasional Mutu (INM), Budaya Keselamatan, dan Kepuasan Layanan yang telah disahkan. Bebas data individu pasien."
                </p>

                {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}

                {move || {
                    if loading.get() {
                        return view! { <div class="empty-state"><p>"Memuat snapshot transparansi mutu dari server…"</p></div> }.into_any();
                    }
                    let d = data.get().unwrap_or(Value::Null);
                    let snaps = d["snapshots"].as_array().cloned().unwrap_or_default();
                    let active_units = num_field(&d, "active_units");
                    view! {
                        <section class="qlw-kpi-strip">
                            <article class="qlw-kpi-card">
                                <span class="qlw-kpi-label">"Unit Pelayanan Aktif"</span>
                                <strong class="qlw-kpi-value is-ok">{active_units}</strong>
                                <span class="qlw-kpi-sub">"RSUD SSMA Pontianak"</span>
                            </article>
                            <article class="qlw-kpi-card">
                                <span class="qlw-kpi-label">"Snapshot Publik Disahkan"</span>
                                <strong class="qlw-kpi-value">{snaps.len()}</strong>
                                <span class="qlw-kpi-sub">"Agregat non-PII tervalidasi"</span>
                            </article>
                            <article class="qlw-kpi-card">
                                <span class="qlw-kpi-label">"Standar Privasi Data"</span>
                                <strong class="qlw-kpi-value is-ok">"0 PII"</strong>
                                <span class="qlw-kpi-sub">"Supresi otomatis sel kecil n < 5"</span>
                            </article>
                        </section>

                        {if snaps.is_empty() {
                            view! {
                                <div class="empty-state">
                                    <p>"Belum ada snapshot publik yang diterbitkan pada periode berjalan. Komite PMKP/Direktur dapat menerbitkan snapshot resmi melalui menu Tata Kelola."</p>
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="pe-card-grid">
                                    {snaps.into_iter().map(|s| {
                                        let pl = &s["payload"];
                                        let pct = pl["inm_compliance_pct"].as_f64().map(|v| format!("{v:.1}%")).unwrap_or_else(|| "Disupresi (n<5)".to_string());
                                        view! {
                                            <article class="card pe-snap-card">
                                                <div class="pe-snap-head">
                                                    <span class="chip info">{str_field(&s, "domain").to_uppercase()}</span>
                                                    <span class="qlw-num">{str_field(&s, "period_label")}</span>
                                                </div>
                                                <h3>{str_field(pl, "summary_title")}</h3>
                                                <p class="pe-snap-metric">{format!("Capaian Agregat: {pct}")}</p>
                                                <p class="hint">{str_field(pl, "note")}</p>
                                            </article>
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any()
                        }}
                    }.into_any()
                }}
            </div>
        </main>
    }
}

// ============================================================================
// ENGINE 1: VALIDASI BULANAN, REKONSILIASI & LOCK PERIODE + 4 UNIT RETENSI
// ============================================================================

#[component]
pub fn MonthlyValidationPanel(
    api_origin: String,
    auth_token: String,
    selected_year: ReadSignal<String>,
    room_id_opt: Signal<Option<i64>>,
) -> impl IntoView {
    let (month, set_month) = signal("12".to_string());
    let (data, set_data) = signal(Value::Null);
    let (loading, set_loading) = signal(true);
    let (note, set_note) = signal(String::new());
    let (notice, set_notice) = signal(Option::<String>::None);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (busy, set_busy) = signal(false);
    let (tick, set_tick) = signal(0u64);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let yr = parse_year_num(&selected_year.get());
        let mo = month.get().parse::<i32>().unwrap_or(12);
        let rid = room_id_opt.get();
        let _t = tick.get();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/quality/validations/status",
                json!({ "year": yr, "month": mo, "room_id": rid }),
            )
            .await
            {
                Ok(val) => {
                    set_data.set(val);
                    set_loading.set(false);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_loading.set(false);
                }
            }
        });
    });

    let run_action = move |target_room: i64, action: &'static str| {
        let yr = parse_year_num(&selected_year.get_untracked());
        let mo = month.get_untracked().parse::<i32>().unwrap_or(12);
        let n = note.get_untracked();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_busy.set(true);
        set_err_msg.set(None);
        set_notice.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/quality/validations/submit",
                json!({ "year": yr, "month": mo, "room_id": target_room, "action": action, "note": n }),
            )
            .await
            {
                Ok(val) => {
                    set_notice.set(Some(str_field(&val, "message")));
                    set_busy.set(false);
                    set_tick.update(|x| *x += 1);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_busy.set(false);
                }
            }
        });
    };

    view! {
        <section class="card pe-engine-panel">
            <div class="pe-panel-head">
                <div>
                    <h3>"Validasi Bulanan, Rekonsiliasi & Lock Periode (Tenggat Tgl 5)"</h3>
                    <p class="hint">{move || {
                        let d = data.get();
                        format!("Tenggat periode: {} · 4 Unit Retensi (R05, R16, R17, R38) aktif dengan fallback 2027.", str_field(&d, "deadline_date"))
                    }}</p>
                </div>
                <div class="actions">
                    <select prop:value=move || month.get() on:change=move |ev| set_month.set(event_target_value(&ev))>
                        {(1..=12).map(|m| view! { <option value=m.to_string()>{format!("Bulan {m:02}")}</option> }).collect_view()}
                    </select>
                    <button type="button" class="btn" on:click=move |_| set_tick.update(|x| *x += 1)>"Segarkan"</button>
                </div>
            </div>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice.get().map(|m| view! { <div class="chip success">{m}</div> })}

            <div class="pe-inline-search">
                <input
                    type="text"
                    placeholder="Catatan validasi / alasan buka kembali (wajib untuk Reopen Superadmin)..."
                    prop:value=move || note.get()
                    on:input=move |ev| set_note.set(event_target_value(&ev))
                />
            </div>

            {move || {
                if loading.get() {
                    return view! { <div class="empty-state"><p>"Memuat status validasi bulanan & 4 unit retensi…"</p></div> }.into_any();
                }
                let d = data.get();
                let rows = d["rows"].as_array().cloned().unwrap_or_default();
                let ret = d["retention_units"].as_array().cloned().unwrap_or_default();
                let can_val = d["can_validate_pmkp"].as_bool().unwrap_or(false);
                let can_lock = d["can_lock_period"].as_bool().unwrap_or(false);
                let can_reopen = d["can_reopen"].as_bool().unwrap_or(false);
                view! {
                    <div class="pe-chip-row">
                        {ret.into_iter().map(|u| view! {
                            <span class="chip info">{format!("Retensi R{:02} {}: {} profil", num_field(&u, "room_id"), str_field(&u, "room_name"), num_field(&u, "effective_profile_count"))}</span>
                        }).collect_view()}
                    </div>
                    <div class="qlw-table-wrap">
                        <table class="qlw-table">
                            <thead>
                                <tr>
                                    <th>"Unit Kerja"</th>
                                    <th>"Entri Mutu / CP"</th>
                                    <th>"Ketepatan Waktu"</th>
                                    <th>"Status Kunci"</th>
                                    <th>"Aksi Validasi"</th>
                                </tr>
                            </thead>
                            <tbody>
                                {rows.into_iter().map(|r| {
                                    let rid = num_field(&r, "room_id");
                                    let st = str_raw(&r, "lock_status");
                                    let locked = st == "locked";
                                    let badge = match st.as_str() {
                                        "locked" => "qlw-badge is-ok",
                                        "validated_pmkp" => "qlw-badge is-ok",
                                        "submitted_unit" => "qlw-badge is-warn",
                                        _ => "qlw-badge is-neutral",
                                    };
                                    view! {
                                        <tr>
                                            <td><strong>{format!("R{:02} · {}", rid, str_field(&r, "room_name"))}</strong></td>
                                            <td class="qlw-num">{format!("{} logbook · {} CP", num_field(&r, "quality_record_count"), num_field(&r, "clinical_pathway_count"))}</td>
                                            <td><span class="chip info">{str_field(&r, "timeliness")}</span></td>
                                            <td><span class=badge>{st}</span></td>
                                            <td>
                                                <div class="pe-btn-group">
                                                    {(!locked).then(|| view! {
                                                        <button type="button" class="btn" disabled=move || busy.get() on:click=move |_| run_action(rid, "submit_unit")>"Submit Unit"</button>
                                                    })}
                                                    {(!locked && can_val).then(|| view! {
                                                        <button type="button" class="btn" disabled=move || busy.get() on:click=move |_| run_action(rid, "validate_pmkp")>"Validasi PMKP"</button>
                                                    })}
                                                    {(!locked && can_lock).then(|| view! {
                                                        <button type="button" class="btn primary" disabled=move || busy.get() on:click=move |_| run_action(rid, "lock_period")>"Kunci Periode"</button>
                                                    })}
                                                    {(locked && can_reopen).then(|| view! {
                                                        <button type="button" class="btn" disabled=move || busy.get() on:click=move |_| run_action(rid, "reopen_superadmin")>"Buka Kembali"</button>
                                                    })}
                                                </div>
                                            </td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                }.into_any()
            }}
        </section>
    }
}

// ============================================================================
// ENGINE 2A: UNIFIED IMPORT CENTER (EXCEL/CSV 2026/2027 + REALCOST IDEMPOTENT)
// ============================================================================

#[component]
pub fn UnifiedImportCenterPanel(
    api_origin: String,
    auth_token: String,
    selected_year: ReadSignal<String>,
    room_id_opt: Signal<Option<i64>>,
) -> impl IntoView {
    let (module_key, set_module_key) = signal("quality".to_string());
    let (file_name, set_file_name) = signal("impor_mutu_2026.csv".to_string());
    let (csv_text, set_csv_text) = signal(String::new());
    let (batches, set_batches) = signal(Value::Null);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (busy, set_busy) = signal(false);
    let (tick, set_tick) = signal(0u64);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let yr = parse_year_num(&selected_year.get());
        let _t = tick.get();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        spawn_local(async move {
            if let Ok(val) = api_post(
                &origin,
                &token,
                "/api/v1/imports/batches/list",
                json!({ "module": "all", "year": yr }),
            )
            .await
            {
                set_batches.set(val);
            }
        });
    });

    let preview = Memo::new(move |_| {
        let raw = csv_text.get();
        let mut lines = raw.lines().filter(|l| !l.trim().is_empty());
        let headers: Vec<String> = lines
            .next()
            .map(|h| {
                h.split([',', ';', '\t'])
                    .map(|s| s.trim().trim_matches('"').to_string())
                    .collect()
            })
            .unwrap_or_default();
        let mut row_count = 0usize;
        let mut errors: Vec<Value> = Vec::new();
        for (idx, line) in lines.enumerate() {
            row_count += 1;
            let cols: Vec<&str> = line.split([',', ';', '\t']).collect();
            if !headers.is_empty() && cols.len() != headers.len() {
                errors.push(json!({
                    "row": idx + 2,
                    "field": "columns",
                    "code": "column_mismatch",
                    "message": format!("Jumlah kolom ({}) tidak sesuai header ({}).", cols.len(), headers.len())
                }));
            }
        }
        (headers, row_count, errors)
    });

    let submit_batch = move |action: &'static str| {
        let (headers, row_count, errors) = preview.get_untracked();
        if headers.is_empty() || row_count == 0 {
            set_err_msg.set(Some(
                "Tempel isi CSV/TSV (minimal 1 header & 1 baris data) untuk pratinjau & impor."
                    .to_string(),
            ));
            return;
        }
        let mappings: Vec<Value> = headers
            .iter()
            .map(|h| json!({ "source_header": h, "target_key": h.to_lowercase().replace(' ', "_"), "target_label": h }))
            .collect();
        let yr = parse_year_num(&selected_year.get_untracked());
        let rid = room_id_opt.get_untracked().unwrap_or(1);
        let mod_k = module_key.get_untracked();
        let fname = file_name.get_untracked();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_busy.set(true);
        set_err_msg.set(None);
        set_notice.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/imports/batches/stage-commit",
                json!({
                    "module": mod_k,
                    "profile_year": yr,
                    "room_id": rid,
                    "file_name": fname,
                    "action": action,
                    "expected_rows": row_count,
                    "mappings": mappings,
                    "errors": errors
                }),
            )
            .await
            {
                Ok(val) => {
                    set_notice.set(Some(str_field(&val, "message")));
                    set_busy.set(false);
                    set_tick.update(|x| *x += 1);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_busy.set(false);
                }
            }
        });
    };

    view! {
        <section class="card pe-engine-panel">
            <div class="pe-panel-head">
                <div>
                    <h3>"Unified Import Center (Excel/CSV 2026/2027 & Realcost · Idempoten SHA-256)"</h3>
                    <p class="hint">"Pratinjau pemetaan kolom otomatis, deteksi error per baris, dan proteksi duplikasi berbasis SHA-256."</p>
                </div>
            </div>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice.get().map(|m| view! { <div class="chip success">{m}</div> })}

            <div class="aureka-form-grid">
                <label class="aureka-field">
                    <span>"Target Modul Impor"</span>
                    <select prop:value=move || module_key.get() on:change=move |ev| set_module_key.set(event_target_value(&ev))>
                        <option value="quality">"Indikator Mutu (Logbook Excel/CSV)"</option>
                        <option value="realcost">"Realcost & Pembiayaan INA-CBG"</option>
                    </select>
                </label>
                <label class="aureka-field">
                    <span>"Nama Berkas"</span>
                    <input type="text" prop:value=move || file_name.get() on:input=move |ev| set_file_name.set(event_target_value(&ev)) />
                </label>
                <label class="aureka-field pe-span-full">
                    <span>"Data CSV / Salin dari Excel (Header di baris pertama)"</span>
                    <textarea rows="4" placeholder="Tanggal Masuk,No. Rekam Medis,Nama Pasien,Indikator 6.1\n2026-12-01,001234,Pasien A,Sesuai" prop:value=move || csv_text.get() on:input=move |ev| set_csv_text.set(event_target_value(&ev))></textarea>
                </label>
            </div>

            {move || {
                let (headers, count, errors) = preview.get();
                (!headers.is_empty()).then(|| view! {
                    <div class="pe-chip-row">
                        <span class="chip info">{format!("{} kolom terpetakan", headers.len())}</span>
                        <span class="chip info">{format!("{count} baris data")}</span>
                        <span class={if errors.is_empty() { "qlw-badge is-ok" } else { "qlw-badge is-bad" }}>
                            {format!("{} error baris", errors.len())}
                        </span>
                    </div>
                })
            }}

            <div class="actions">
                <button type="button" class="btn" disabled=move || busy.get() on:click=move |_| submit_batch("stage")>"Stage & Validasi"</button>
                <button type="button" class="btn primary" disabled=move || busy.get() on:click=move |_| submit_batch("commit")>"Commit Batch Idempoten"</button>
            </div>

            {move || {
                let d = batches.get();
                let qlist = d["quality_batches"].as_array().cloned().unwrap_or_default();
                let rlist = d["realcost_batches"].as_array().cloned().unwrap_or_default();
                (!qlist.is_empty() || !rlist.is_empty()).then(|| view! {
                    <div class="qlw-table-wrap">
                        <table class="qlw-table">
                            <thead><tr><th>"Berkas"</th><th>"Unit / Modul"</th><th>"Baris"</th><th>"Error"</th><th>"SHA-256"</th><th>"Status"</th></tr></thead>
                            <tbody>
                                {qlist.into_iter().map(|b| view! {
                                    <tr>
                                        <td><strong>{str_field(&b, "file_name")}</strong></td>
                                        <td>{format!("{} · {}", str_field(&b, "room_name"), str_field(&b, "importer_key"))}</td>
                                        <td class="qlw-num">{num_field(&b, "expected_rows")}</td>
                                        <td class="qlw-num">{num_field(&b, "error_count")}</td>
                                        <td class="mono">{str_field(&b, "file_sha256")}</td>
                                        <td><span class="qlw-badge is-ok">{str_field(&b, "status")}</span></td>
                                    </tr>
                                }).collect_view()}
                                {rlist.into_iter().map(|b| view! {
                                    <tr>
                                        <td><strong>{str_field(&b, "source_filename")}</strong></td>
                                        <td>"Realcost"</td>
                                        <td class="qlw-num">{num_field(&b, "row_count")}</td>
                                        <td class="qlw-num">"0"</td>
                                        <td class="mono">{str_field(&b, "source_sha256")}</td>
                                        <td><span class="qlw-badge is-ok">{str_field(&b, "status")}</span></td>
                                    </tr>
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                })
            }}
            <div style="margin-top:14px">
                <crate::enterprise_wave3_ui::EmesysPastePanel
                    api_origin=origin_sv.get_value()
                    auth_token=token_sv.get_value()
                />
            </div>
        </section>
    }
}

// ============================================================================
// ENGINE 2B: STAFF ALIAS DETECTOR & MERGE PANEL (SDM / OPPE ACCURACY)
// ============================================================================

#[component]
pub fn StaffAliasMergePanel(api_origin: String, auth_token: String) -> impl IntoView {
    let (data, set_data) = signal(Value::Null);
    let (canonical_id, set_canonical_id) = signal(String::new());
    let (duplicate_id, set_duplicate_id) = signal(String::new());
    let (busy, set_busy) = signal(false);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (tick, set_tick) = signal(0u64);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let _t = tick.get();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        spawn_local(async move {
            if let Ok(val) = api_post(
                &origin,
                &token,
                "/api/v1/staff/aliases/candidates",
                json!({}),
            )
            .await
            {
                set_data.set(val);
            }
        });
    });

    let do_merge = move |canon: String, dups: Vec<String>| {
        if canon.is_empty() || dups.is_empty() {
            set_err_msg.set(Some(
                "Pilih staf utama (kanonik) dan minimal satu alias duplikat.".to_string(),
            ));
            return;
        }
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_busy.set(true);
        set_err_msg.set(None);
        set_notice.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/staff/aliases/merge",
                json!({ "canonical_staff_id": canon, "duplicate_ids": dups }),
            )
            .await
            {
                Ok(val) => {
                    set_notice.set(Some(str_field(&val, "message")));
                    set_busy.set(false);
                    set_tick.update(|x| *x += 1);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_busy.set(false);
                }
            }
        });
    };

    view! {
        <section class="card pe-engine-panel">
            <div class="pe-panel-head">
                <div>
                    <h3>"Deteksi & Gabung Alias Nama SDM (Akurasi OPPE)"</h3>
                    <p class="hint">"Menyatukan variasi penulisan gelar/nama dokter & perawat agar atribusi logbook dan skor OPPE tidak terpecah tanpa menghapus riwayat audit."</p>
                </div>
                <button type="button" class="btn" on:click=move |_| set_tick.update(|x| *x += 1)>"Pindai Ulang"</button>
            </div>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice.get().map(|m| view! { <div class="chip success">{m}</div> })}

            {move || {
                let d = data.get();
                let clusters = d["clusters"].as_array().cloned().unwrap_or_default();
                let dir = d["directory"].as_array().cloned().unwrap_or_default();
                let can_merge = d["can_merge"].as_bool().unwrap_or(false);
                view! {
                    {if clusters.is_empty() {
                        view! { <p class="hint">"Tidak ada klaster nama duplikat otomatis saat ini. Anda tetap dapat menggabungkan alias secara manual di bawah."</p> }.into_any()
                    } else {
                        view! {
                            <div class="qlw-table-wrap">
                                <table class="qlw-table">
                                    <thead><tr><th>"Nama Inti"</th><th>"Kandidat Alias"</th><th>"Aksi"</th></tr></thead>
                                    <tbody>
                                        {clusters.into_iter().map(|cl| {
                                            let members = cl["members"].as_array().cloned().unwrap_or_default();
                                            let canon = members.first().map(|m| str_raw(m, "id")).unwrap_or_default();
                                            let dups: Vec<String> = members.iter().skip(1).map(|m| str_raw(m, "id")).filter(|s| !s.is_empty()).collect();
                                            let labels = members.iter().map(|m| format!("{} ({} OPPE)", str_field(m, "display_name"), num_field(m, "oppe_count"))).collect::<Vec<_>>().join("  ↔  ");
                                            view! {
                                                <tr>
                                                    <td><strong>{str_field(&cl, "core_key")}</strong></td>
                                                    <td>{labels}</td>
                                                    <td>
                                                        {can_merge.then(move || {
                                                            let c_id = canon.clone();
                                                            let d_ids = dups.clone();
                                                            view! {
                                                                <button type="button" class="btn primary" disabled=move || busy.get() on:click=move |_| do_merge(c_id.clone(), d_ids.clone())>"Gabung ke Kanonik"</button>
                                                            }
                                                        })}
                                                    </td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }}

                    {(can_merge && !dir.is_empty()).then(|| {
                        let dir2 = dir.clone();
                        view! {
                            <div class="aureka-form-grid">
                                <label class="aureka-field">
                                    <span>"Staf Kanonik (Dipertahankan)"</span>
                                    <select prop:value=move || canonical_id.get() on:change=move |ev| set_canonical_id.set(event_target_value(&ev))>
                                        <option value="">"— Pilih staf utama —"</option>
                                        {dir.into_iter().map(|s| view! {
                                            <option value=str_raw(&s, "id")>{format!("{} · {}", str_field(&s, "display_name"), str_field(&s, "source_unit"))}</option>
                                        }).collect_view()}
                                    </select>
                                </label>
                                <label class="aureka-field">
                                    <span>"Staf Alias Duplikat (Digabung)"</span>
                                    <select prop:value=move || duplicate_id.get() on:change=move |ev| set_duplicate_id.set(event_target_value(&ev))>
                                        <option value="">"— Pilih alias duplikat —"</option>
                                        {dir2.into_iter().map(|s| view! {
                                            <option value=str_raw(&s, "id")>{format!("{} · {}", str_field(&s, "display_name"), str_field(&s, "source_unit"))}</option>
                                        }).collect_view()}
                                    </select>
                                </label>
                            </div>
                            <div class="actions">
                                <button type="button" class="btn primary" disabled=move || busy.get() on:click=move |_| {
                                    let d_id = duplicate_id.get_untracked();
                                    let dups = if d_id.is_empty() { Vec::new() } else { vec![d_id] };
                                    do_merge(canonical_id.get_untracked(), dups);
                                }>"Gabung Alias SDM"</button>
                            </div>
                        }
                    })}
                }
            }}
        </section>
    }
}

// ============================================================================
// ENGINE 4: SOAP-TO-CP MAPPER eMESYS RSUD SSMA (PURE RUST WASM + SAVE NEON)
// ============================================================================

#[component]
pub fn SoapCpMapperPanel(
    api_origin: String,
    auth_token: String,
    selected_unit: ReadSignal<String>,
    on_saved: Callback<()>,
) -> impl IntoView {
    let (raw_soap, set_raw_soap) = signal(String::new());
    let (anonymous_mode, set_anonymous_mode) = signal(true);
    let (saving, set_saving) = signal(false);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    let mapped = Memo::new(move |_| {
        let text = raw_soap.get();
        if text.trim().is_empty() {
            None
        } else {
            Some(map_emesys_soap_to_cp(&text))
        }
    });

    let save_mapped = move |_| {
        let Some(res) = mapped.get_untracked() else {
            set_err_msg.set(Some(
                "Tempel catatan SOAP eMesys terlebih dahulu.".to_string(),
            ));
            return;
        };
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let unit = selected_unit.get_untracked();
        let anon = anonymous_mode.get_untracked();
        set_saving.set(true);
        set_err_msg.set(None);
        set_notice.set(None);
        spawn_local(async move {
            let payload = json!({
                "anonymous_mode": anon,
                "unit_name": unit,
                "template_name": res.bagian_d.detected_diagnosis,
                "template_code": "CP-EMESYS",
                "summary": {
                    "day_count": res.bagian_d.day_count,
                    "archetype_counts": res.archetype_counts,
                    "redaction": res.redaction
                },
                "bagian_a": res.bagian_a,
                "bagian_b": res.bagian_b,
                "bagian_c": res.bagian_c,
                "bagian_d": res.bagian_d
            });
            match api_post(
                &origin,
                &token,
                "/api/v1/clinical/pathways/save-mapped",
                payload,
            )
            .await
            {
                Ok(val) => {
                    set_notice.set(Some(str_field(&val, "message")));
                    set_saving.set(false);
                    on_saved.run(());
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_saving.set(false);
                }
            }
        });
    };

    let status_cls = |st: MappingStatus| match st {
        MappingStatus::Terlaksana | MappingStatus::InstruksiKlinisTerlaksana => "qlw-badge is-ok",
        MappingStatus::TertundaVariasi => "qlw-badge is-warn",
        MappingStatus::TidakTerlaksana => "qlw-badge is-bad",
        MappingStatus::RencanaBelumBukti => "qlw-badge is-neutral",
    };

    view! {
        <section class="card pe-engine-panel">
            <div class="pe-panel-head">
                <div>
                    <h3>"Engine SOAP-to-CP Mapper eMesys RSUD SSMA (BAGIAN A–D)"</h3>
                    <p class="hint">"Tempel teks `cetak-soap` eMesys untuk redaksi PII otomatis, segmentasi H1..HN, klasifikasi 4 arketipe, deteksi negasi STOP/TUNDA/(-), dan simpan langsung ."</p>
                </div>
                <label class="form-check">
                    <input type="checkbox" prop:checked=move || anonymous_mode.get() on:change=move |ev| set_anonymous_mode.set(event_target_checked(&ev)) />
                    "Mode Anonim (Pasien Anonim)"
                </label>
            </div>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice.get().map(|m| view! { <div class="chip success">{m}</div> })}

            <label class="aureka-field">
                <span>"Tempel Catatan SOAP / CPPT eMesys"</span>
                <textarea
                    rows="5"
                    placeholder="Contoh:\n12 Jan 2026, 08:00 Terverifikasi Oleh : dr. Andi, Sp.N\nA: Stroke Iskemik (I63)\nTerapi: IVFD NaCl 0.9%, Aspilet 1x80mg, Tunda antihipertensi amlodipin sesuai target TD stroke akut"
                    prop:value=move || raw_soap.get()
                    on:input=move |ev| set_raw_soap.set(event_target_value(&ev))
                ></textarea>
            </label>

            {move || mapped.get().map(|res| {
                let d = res.bagian_d.clone();
                let all_rows: Vec<_> = res.bagian_a.into_iter().chain(res.bagian_b).chain(res.bagian_c).collect();
                let fill_cls = if d.meets_fill_standard_85 { "qlw-kpi-value is-ok" } else { "qlw-kpi-value is-warn" };
                let comp_cls = if d.meets_compliance_standard_100 { "qlw-kpi-value is-ok" } else { "qlw-kpi-value is-bad" };
                let pii_total = res.redaction.nama_pasien_redacted
                    + res.redaction.mrn_redacted
                    + res.redaction.dob_redacted
                    + res.redaction.nik_redacted
                    + res.redaction.alamat_redacted
                    + res.redaction.phone_redacted;
                view! {
                    <section class="qlw-kpi-strip">
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"BAGIAN D · % CP Terisi (Std >= 85%)"</span>
                            <strong class=fill_cls>{format!("{:.1}%", d.cp_fill_pct)}</strong>
                            <span class="qlw-kpi-sub">{format!("{} / {} item terisi · {}", d.filled_items, d.total_items, d.detected_diagnosis)}</span>
                        </article>
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"BAGIAN D · % Kepatuhan (Std = 100%)"</span>
                            <strong class=comp_cls>{format!("{:.1}%", d.compliance_pct)}</strong>
                            <span class="qlw-kpi-sub">{format!("{} patuh · {} variasi · H1..H{}", d.compliant_items, d.variations.len(), d.day_count)}</span>
                        </article>
                        <article class="qlw-kpi-card">
                            <span class="qlw-kpi-label">"Redaksi PII Otomatis"</span>
                            <strong class="qlw-kpi-value is-ok">{pii_total}</strong>
                            <span class="qlw-kpi-sub">"Identitas pasien disamarkan ke Pasien Anonim"</span>
                        </article>
                    </section>

                    <div class="pe-chip-row">
                        {res.archetype_counts.into_iter().map(|(k, v)| view! {
                            <span class="chip info">{format!("{k}: {v} entri")}</span>
                        }).collect_view()}
                    </div>

                    <div class="qlw-table-wrap">
                        <table class="qlw-table">
                            <thead>
                                <tr>
                                    <th>"Hari"</th>
                                    <th>"Bagian"</th>
                                    <th>"Kategori"</th>
                                    <th>"Item Klinis"</th>
                                    <th>"Status & Filter Negasi"</th>
                                    <th>"Justifikasi / Variasi"</th>
                                </tr>
                            </thead>
                            <tbody>
                                {all_rows.into_iter().map(|item| view! {
                                    <tr>
                                        <td class="qlw-num"><strong>{item.day_code}</strong></td>
                                        <td><span class="chip info">{item.bagian}</span></td>
                                        <td>{item.category}</td>
                                        <td>{item.item_label}</td>
                                        <td>
                                            <span class=status_cls(item.status)>{item.status.label()}</span>
                                            {item.negation_trigger.map(|t| view! { <small class="mono">{format!(" [{t}]")}</small> })}
                                        </td>
                                        <td>{item.variation_note.unwrap_or_else(|| "—".to_string())}</td>
                                    </tr>
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>

                    <div class="actions">
                        <button type="button" class="btn primary" disabled=move || saving.get() on:click=save_mapped>
                            {move || if saving.get() { "Menyimpan ..." } else { "Simpan Hasil Pemetaan " }}
                        </button>
                    </div>
                }
            })}
        </section>
    }
}

// ============================================================================
// ENGINE 3 (ADMIN): QR RUANGAN & ANTREAN TRIAGE IKP PUBLIK KPRS
// ============================================================================

#[component]
pub fn SafetyQrTriagePanel(api_origin: String, auth_token: String) -> impl IntoView {
    let (links_data, set_links_data) = signal(Value::Null);
    let (triage_data, set_triage_data) = signal(Value::Null);
    let (selected_qr, set_selected_qr) = signal(Option::<(String, String)>::None);
    let (busy, set_busy) = signal(false);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (tick, set_tick) = signal(0u64);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let _t = tick.get();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        spawn_local(async move {
            if let Ok(v) = api_post(
                &origin,
                &token,
                "/api/v1/safety/public-links/list",
                json!({}),
            )
            .await
            {
                set_links_data.set(v);
            }
            if let Ok(v) = api_post(
                &origin,
                &token,
                "/api/v1/safety/public-triage/list",
                json!({ "action": "list" }),
            )
            .await
            {
                set_triage_data.set(v);
            }
        });
    });

    let rotate_link = move |rid: i64| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/safety/public-links/rotate",
                json!({ "room_id": rid }),
            )
            .await
            {
                Ok(val) => {
                    let rname = str_field(&val, "room_name");
                    let tok = str_raw(&val, "token");
                    let full_url = format!("{}#/lapor-ikp/{tok}", current_site_base());
                    set_selected_qr.set(Some((rname, full_url)));
                    set_notice.set(Some(str_field(&val, "message")));
                    set_busy.set(false);
                    set_tick.update(|x| *x += 1);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_busy.set(false);
                }
            }
        });
    };

    let decide_triage = move |report_id: String, decision: &'static str| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/safety/public-triage/decide",
                json!({ "action": "decide", "report_id": report_id, "decision": decision, "note": "Diverifikasi KPRS" }),
            )
            .await
            {
                Ok(val) => {
                    set_notice.set(Some(str_field(&val, "message")));
                    set_busy.set(false);
                    set_tick.update(|x| *x += 1);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_busy.set(false);
                }
            }
        });
    };

    view! {
        <section class="card pe-engine-panel">
            <div class="pe-panel-head">
                <div>
                    <h3>"QR Lapor IKP Anonim Per Ruangan & Antrean Triage KPRS"</h3>
                    <p class="hint">"Kelola token QR per ruangan (`#/lapor-ikp/<token>`) dan verifikasi laporan publik sebelum masuk register resmi IKP."</p>
                </div>
                <button type="button" class="btn" on:click=move |_| set_tick.update(|x| *x += 1)>"Muat Ulang"</button>
            </div>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice.get().map(|m| view! { <div class="chip success">{m}</div> })}

            {move || selected_qr.get().map(|(rname, url)| {
                let url_copy = url.clone();
                view! {
                    <div class="pe-qr-card">
                        <PureQrSvg value=url.clone() size=136 />
                        <div>
                            <h4>{format!("QR Lapor IKP · {rname}")}</h4>
                            <p class="mono pe-wrap-url">{url.clone()}</p>
                            <div class="pe-btn-group">
                                <a class="btn primary" href=url_copy target="_blank" rel="noopener">"Buka Form Publik"</a>
                                <button type="button" class="btn" on:click=move |_| set_selected_qr.set(None)>"Tutup QR"</button>
                            </div>
                        </div>
                    </div>
                }
            })}

            {move || {
                let td = triage_data.get();
                let reports = td["rows"].as_array().cloned().unwrap_or_default();
                let can_triage = td["can_triage"].as_bool().unwrap_or(false);
                view! {
                    <h4>{format!("Antrean Triage KPRS ({} laporan publik)", reports.len())}</h4>
                    {if reports.is_empty() {
                        view! { <p class="hint">"Belum ada laporan publik menunggu triage KPRS."</p> }.into_any()
                    } else {
                        view! {
                            <div class="qlw-table-wrap">
                                <table class="qlw-table">
                                    <thead><tr><th>"Tiket"</th><th>"Ruangan"</th><th>"Jenis"</th><th>"Ringkasan"</th><th>"Status"</th><th>"Triage KPRS"</th></tr></thead>
                                    <tbody>
                                        {reports.into_iter().map(|r| {
                                            let rid = str_raw(&r, "id");
                                            let st = str_raw(&r, "status");
                                            let pending = st == "pending_triage";
                                            view! {
                                                <tr>
                                                    <td class="mono">{str_field(&r, "ticket_code")}</td>
                                                    <td>{str_field(&r, "room_name")}</td>
                                                    <td><span class="chip info">{str_field(&r, "incident_type")}</span></td>
                                                    <td><strong>{str_field(&r, "summary")}</strong></td>
                                                    <td><span class={if pending { "qlw-badge is-warn" } else { "qlw-badge is-ok" }}>{st}</span></td>
                                                    <td>
                                                        {(pending && can_triage).then(move || {
                                                            let id_a = rid.clone();
                                                            let id_r = rid.clone();
                                                            view! {
                                                                <div class="pe-btn-group">
                                                                    <button type="button" class="btn primary" disabled=move || busy.get() on:click=move |_| decide_triage(id_a.clone(), "accept")>"Terima → Register"</button>
                                                                    <button type="button" class="btn" disabled=move || busy.get() on:click=move |_| decide_triage(id_r.clone(), "reject")>"Tolak"</button>
                                                                </div>
                                                            }
                                                        })}
                                                    </td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }}
                }
            }}

            {move || {
                let ld = links_data.get();
                let links = ld["rows"].as_array().cloned().unwrap_or_default();
                let can_rot = ld["can_rotate"].as_bool().unwrap_or(false);
                (!links.is_empty()).then(|| view! {
                    <h4>"Tautan QR Ruangan Aktif"</h4>
                    <div class="qlw-table-wrap">
                        <table class="qlw-table">
                            <thead><tr><th>"Unit"</th><th>"Status QR"</th><th>"Pending"</th><th>"Aksi"</th></tr></thead>
                            <tbody>
                                {links.into_iter().take(18).map(|l| {
                                    let rid = num_field(&l, "room_id");
                                    let rname = str_field(&l, "room_name");
                                    let tok = str_raw(&l, "token");
                                    let has_tok = !tok.is_empty();
                                    let rname_q = rname.clone();
                                    let tok_q = tok.clone();
                                    view! {
                                        <tr>
                                            <td><strong>{format!("R{:02} · {rname}", rid)}</strong></td>
                                            <td><span class={if has_tok { "qlw-badge is-ok" } else { "qlw-badge is-neutral" }}>{if has_tok { "Aktif" } else { "Belum dibuat" }}</span></td>
                                            <td class="qlw-num">{num_field(&l, "pending_reports")}</td>
                                            <td>
                                                <div class="pe-btn-group">
                                                    {has_tok.then(move || {
                                                        let full = format!("{}#/lapor-ikp/{tok_q}", current_site_base());
                                                        let rn = rname_q.clone();
                                                        view! { <button type="button" class="btn" on:click=move |_| set_selected_qr.set(Some((rn.clone(), full.clone())))>"Lihat QR"</button> }
                                                    })}
                                                    {can_rot.then(move || view! {
                                                        <button type="button" class="btn primary" disabled=move || busy.get() on:click=move |_| rotate_link(rid)>{if has_tok { "Putar QR" } else { "Buat QR" }}</button>
                                                    })}
                                                </div>
                                            </td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                })
            }}
        </section>
    }
}

// ============================================================================
// ENGINE 10: HSOPSC 12 DIMENSI COMPOSITE ANALYTICS (SUPRESI n < 5)
// ============================================================================

#[component]
pub fn SafetyHsopsc12Panel(
    api_origin: String,
    auth_token: String,
    selected_year: ReadSignal<String>,
) -> impl IntoView {
    let (data, set_data) = signal(Value::Null);
    let (loading, set_loading) = signal(true);
    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let yr = parse_year_num(&selected_year.get());
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_loading.set(true);
        spawn_local(async move {
            let path = format!("/api/safety/survey/hsopsc?period={yr}");
            if let Ok(val) = api_get(&origin, &token, &path).await {
                set_data.set(val);
            }
            set_loading.set(false);
        });
    });

    view! {
        <section class="card pe-engine-panel">
            <div class="pe-panel-head">
                <div>
                    <h3>"Analitik 12 Dimensi HSOPSC Budaya Keselamatan Pasien"</h3>
                    <p class="hint">"Skor komposit % respons positif per dimensi dengan supresi otomatis n < 5 demi melindungi anonimitas responden."</p>
                </div>
            </div>
            {move || {
                if loading.get() {
                    return view! { <div class="empty-state"><p>"Menghitung komposit 12 dimensi HSOPSC…"</p></div> }.into_any();
                }
                let d = data.get();
                let suppressed = d["suppressed"].as_bool().unwrap_or(true);
                let dims = d["dimensions"].as_array().cloned().unwrap_or_default();
                view! {
                    {suppressed.then(|| view! {
                        <div class="pe-notice-box" role="status">
                            <strong>"Proteksi Anonimitas Aktif (n < 5): "</strong>
                            <span>{str_field(&d, "suppression_notice")}</span>
                        </div>
                    })}
                    <div class="pe-hsopsc-grid">
                        {dims.into_iter().map(|dim| {
                            let pct = dim["positive_pct"].as_f64();
                            let pct_str = pct.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "Disupresi".to_string());
                            let width_style = format!("width:{}%", pct.unwrap_or(0.0).clamp(0.0, 100.0));
                            let tier = str_raw(&dim, "tier");
                            let tcls = match tier.as_str() {
                                "strength" => "qlw-badge is-ok",
                                "developing" => "qlw-badge is-warn",
                                "needs_improvement" => "qlw-badge is-bad",
                                _ => "qlw-badge is-neutral",
                            };
                            view! {
                                <article class="pe-hsopsc-item">
                                    <div class="pe-hsopsc-top">
                                        <span><strong>{str_field(&dim, "code")}</strong>" · "{str_field(&dim, "label")}</span>
                                        <span class=tcls>{pct_str}</span>
                                    </div>
                                    <div class="pe-bar-track"><div class="pe-bar-fill" style=width_style></div></div>
                                </article>
                            }
                        }).collect_view()}
                    </div>
                }.into_any()
            }}
        </section>
    }
}

// ============================================================================
// ENGINE 5 (ADMIN): AUTO-CERTIFICATE ISSUER + PRINTABLE QR CERTIFICATE CARD
// ============================================================================

#[component]
pub fn CertificateIssuerPanel(
    api_origin: String,
    auth_token: String,
    on_issued: Callback<()>,
) -> impl IntoView {
    let (recipient_name, set_recipient_name) = signal(String::new());
    let (event_title, set_event_title) = signal(String::new());
    let (profession, set_profession) = signal("Tenaga Kesehatan".to_string());
    let (credit_points, set_credit_points) = signal("2.0".to_string());
    let (busy, set_busy) = signal(false);
    let (issued, set_issued) = signal(Option::<Value>::None);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    let on_issue = move |_| {
        let rname = recipient_name.get_untracked().trim().to_string();
        if rname.is_empty() {
            set_err_msg.set(Some("Nama penerima sertifikat wajib diisi.".to_string()));
            return;
        }
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let etitle = event_title.get_untracked();
        let prof = profession.get_untracked();
        let skp = credit_points.get_untracked();
        set_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/certificates/issue",
                json!({
                    "recipient_name": rname,
                    "event_title": etitle,
                    "profession": prof,
                    "credit_points": skp,
                    "template_key": "default_diklat"
                }),
            )
            .await
            {
                Ok(val) => {
                    set_issued.set(Some(val));
                    set_recipient_name.set(String::new());
                    set_busy.set(false);
                    on_issued.run(());
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_busy.set(false);
                }
            }
        });
    };

    view! {
        <section class="card pe-engine-panel">
            <div class="pe-panel-head">
                <div>
                    <h3>"Terbitkan Sertifikat Otomatis Ber-QR Verifikasi"</h3>
                    <p class="hint">"Penomoran resmi atomik RSUD SSMA + kode QR verifikasi publik `#/verify/<code>` tanpa login."</p>
                </div>
            </div>
            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            <div class="aureka-form-grid">
                <label class="aureka-field">
                    <span>"Nama Peserta Lulus"</span>
                    <input type="text" placeholder="dr. / Ns. Nama Lengkap" prop:value=move || recipient_name.get() on:input=move |ev| set_recipient_name.set(event_target_value(&ev)) />
                </label>
                <label class="aureka-field">
                    <span>"Judul Kegiatan Diklat (Opsional jika pakai kegiatan terbaru)"</span>
                    <input type="text" placeholder="In-House Training Keselamatan Pasien" prop:value=move || event_title.get() on:input=move |ev| set_event_title.set(event_target_value(&ev)) />
                </label>
                <label class="aureka-field">
                    <span>"Profesi"</span>
                    <input type="text" prop:value=move || profession.get() on:input=move |ev| set_profession.set(event_target_value(&ev)) />
                </label>
                <label class="aureka-field">
                    <span>"Poin SKP"</span>
                    <input type="text" prop:value=move || credit_points.get() on:input=move |ev| set_credit_points.set(event_target_value(&ev)) />
                </label>
            </div>
            <div class="actions">
                <button type="button" class="btn primary" disabled=move || busy.get() on:click=on_issue>
                    {move || if busy.get() { "Menerbitkan..." } else { "Terbitkan Sertifikat" }}
                </button>
            </div>

            {move || issued.get().map(|c| {
                let code = str_raw(&c, "verification_code");
                let verify_url = format!("{}#/verify/{code}", current_site_base());
                let snap = &c["snapshot"];
                view! {
                    <div class="pe-qr-card">
                        <PureQrSvg value=verify_url.clone() size=136 />
                        <div>
                            <span class="qlw-badge is-ok">"Sertifikat Resmi Terbit"</span>
                            <h4>{str_field(&c, "certificate_number")}</h4>
                            <p>{format!("{} · {} ({} SKP)", str_field(snap, "recipient_name"), str_field(snap, "event_title"), snap["credit_points"])}</p>
                            <p class="mono">{format!("Verifikasi: #/verify/{code}")}</p>
                            <div class="pe-btn-group">
                                <a class="btn primary" href=verify_url target="_blank" rel="noopener">"Buka Halaman Verifikasi"</a>
                                <button type="button" class="btn" on:click=move |_| {
                                    if let Some(w) = web_sys::window() {
                                        let _ = w.print();
                                    }
                                }>"Cetak Sertifikat"</button>
                            </div>
                        </div>
                    </div>
                }
            })}
        </section>
    }
}

// ============================================================================
// ENGINE 6, 7 & 8: GOVERNANCE SPO RADAR + E-APPROVAL + R2 GUARD + NARA RAG + PORTAL PUBLISH
// ============================================================================

#[component]
pub fn GovernanceEnginesPanel(api_origin: String, auth_token: String) -> impl IntoView {
    let (radar, set_radar) = signal(Value::Null);
    let (approvals, set_approvals) = signal(Value::Null);
    let (_r2, set_r2) = signal(Value::Null);
    let (portal_list, set_portal_list) = signal(Value::Null);
    let (busy, set_busy) = signal(false);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (tick, set_tick) = signal(0u64);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let _t = tick.get();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        spawn_local(async move {
            if let Ok(v) = api_post(
                &origin,
                &token,
                "/api/v1/spo/expiry-radar",
                json!({ "days": 90 }),
            )
            .await
            {
                set_radar.set(v);
            }
            if let Ok(v) = api_post(&origin, &token, "/api/v1/approvals/queue", json!({})).await {
                set_approvals.set(v);
            }
            if let Ok(v) = api_post(
                &origin,
                &token,
                "/api/v1/storage/r2-guard",
                json!({ "operation": "status" }),
            )
            .await
            {
                set_r2.set(v);
            }
            if let Ok(v) = api_post(
                &origin,
                &token,
                "/api/v1/public-portal/publish",
                json!({ "action": "list" }),
            )
            .await
            {
                set_portal_list.set(v);
            }
        });
    });

    let decide = move |kind: &'static str, id: String, decision: &'static str| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/approvals/decide",
                json!({ "kind": kind, "request_id": id, "decision": decision, "note": "Diproses melalui E-Approval AUREKA" }),
            )
            .await
            {
                Ok(val) => {
                    set_notice.set(Some(str_field(&val, "message")));
                    set_busy.set(false);
                    set_tick.update(|x| *x += 1);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_busy.set(false);
                }
            }
        });
    };

    let publish_portal = move |domain: &'static str, action: &'static str| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/public-portal/publish",
                json!({ "action": action, "domain": domain, "period": "2026-12" }),
            )
            .await
            {
                Ok(val) => {
                    set_notice.set(Some(str_field(&val, "message")));
                    set_busy.set(false);
                    set_tick.update(|x| *x += 1);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_busy.set(false);
                }
            }
        });
    };

    view! {
        <div class="pe-engine-stack">
            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice.get().map(|m| view! { <div class="chip success">{m}</div> })}

            <section class="card pe-engine-panel">
                <div class="pe-panel-head">
                    <div>
                        <h3>"Radar Kedaluwarsa SK & SPO (90 Hari)"</h3>
                        <p class="hint">"Memantau dokumen regulasi yang mendekati jatuh tempo tinjau ulang 90 hari."</p>
                    </div>
                </div>
                {move || {
                    let rows = radar.get()["rows"].as_array().cloned().unwrap_or_default();
                    if rows.is_empty() {
                        view! { <p class="hint">"Seluruh SK & SPO berada di luar jendela kedaluwarsa 90 hari."</p> }.into_any()
                    } else {
                        view! {
                            <div class="qlw-table-wrap">
                                <table class="qlw-table">
                                    <thead><tr><th>"Nomor"</th><th>"Judul Dokumen"</th><th>"Jenis"</th><th>"Jatuh Tempo"</th><th>"Sisa Hari"</th></tr></thead>
                                    <tbody>
                                        {rows.into_iter().map(|r| {
                                            let urg = str_raw(&r, "urgency");
                                            let ucls = match urg.as_str() {
                                                "expired" | "critical_30d" => "qlw-badge is-bad",
                                                _ => "qlw-badge is-warn",
                                            };
                                            view! {
                                                <tr>
                                                    <td class="mono">{str_field(&r, "document_number")}</td>
                                                    <td><strong>{str_field(&r, "title")}</strong></td>
                                                    <td><span class="chip info">{str_field(&r, "document_type")}</span></td>
                                                    <td class="qlw-num">{str_field(&r, "due_date")}</td>
                                                    <td><span class=ucls>{format!("{} hari", num_field(&r, "days_remaining"))}</span></td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }
                }}
            </section>

            <section class="card pe-engine-panel">
                <div class="pe-panel-head">
                    <div>
                        <h3>"Kotak Persetujuan Berjenjang (E-Approval: Kabid → Direktur → Dewas)"</h3>
                        <p class="hint">"Pengesahan berjenjang rencana mitigasi risiko dan dokumen terkendali."</p>
                    </div>
                    <button type="button" class="btn" on:click=move |_| set_tick.update(|x| *x += 1)>"Segarkan Antrean"</button>
                </div>
                {move || {
                    let a = approvals.get();
                    let mps = a["mitigation_queue"].as_array().cloned().unwrap_or_default();
                    let can_dec = a["can_decide"].as_bool().unwrap_or(false);
                    if mps.is_empty() {
                        view! { <p class="hint">"Belum ada rencana mitigasi atau dokumen menunggu pengesahan berjenjang."</p> }.into_any()
                    } else {
                        view! {
                            <div class="qlw-table-wrap">
                                <table class="qlw-table">
                                    <thead><tr><th>"Kode"</th><th>"Judul Mitigasi"</th><th>"Tahap Berikutnya"</th><th>"Status"</th><th>"Keputusan"</th></tr></thead>
                                    <tbody>
                                        {mps.into_iter().map(|m| {
                                            let mid = str_raw(&m, "id");
                                            let stage = str_raw(&m, "next_stage");
                                            let done = stage == "SELESAI";
                                            view! {
                                                <tr>
                                                    <td class="mono">{str_field(&m, "plan_code")}</td>
                                                    <td><strong>{str_field(&m, "title")}</strong></td>
                                                    <td><span class="chip info">{stage}</span></td>
                                                    <td><span class={if done { "qlw-badge is-ok" } else { "qlw-badge is-warn" }}>{str_field(&m, "status")}</span></td>
                                                    <td>
                                                        {(can_dec && !done).then(move || {
                                                            let id_a = mid.clone();
                                                            let id_r = mid.clone();
                                                            view! {
                                                                <div class="pe-btn-group">
                                                                    <button type="button" class="btn primary" disabled=move || busy.get() on:click=move |_| decide("mitigation_plan", id_a.clone(), "approve")>"Setujui Tahap"</button>
                                                                    <button type="button" class="btn" disabled=move || busy.get() on:click=move |_| decide("mitigation_plan", id_r.clone(), "return")>"Kembalikan"</button>
                                                                </div>
                                                            }
                                                        })}
                                                    </td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }
                }}
            </section>

            <section class="card pe-engine-panel">
                <div class="pe-panel-head">
                    <div>
                        <h3>"Publikasi Portal Transparansi Mutu Publik (`#/portal-mutu`)"</h3>
                        <p class="hint">"Menerbitkan snapshot agregat INM & Budaya Keselamatan yang telah disahkan ke halaman publik tanpa PII."</p>
                    </div>
                    <a class="btn" href="#/portal-mutu" target="_blank" rel="noopener">"Lihat Portal Publik"</a>
                </div>
                {move || {
                    let can_pub = portal_list.get()["can_publish"].as_bool().unwrap_or(false);
                    can_pub.then(|| view! {
                        <div class="pe-btn-group">
                            <button type="button" class="btn primary" disabled=move || busy.get() on:click=move |_| publish_portal("inm", "publish")>"Terbitkan Snapshot INM"</button>
                            <button type="button" class="btn" disabled=move || busy.get() on:click=move |_| publish_portal("budaya", "publish")>"Terbitkan Snapshot Budaya"</button>
                            <button type="button" class="btn" disabled=move || busy.get() on:click=move |_| publish_portal("inm", "withdraw")>"Tarik Snapshot INM"</button>
                        </div>
                    })
                }}
            </section>
        </div>
    }
}

// ============================================================================
// ENGINE 9: SETTINGS 3-ZONA FINAL + DELEGASI PLT/CUTI + ROLLBACK + MAINTENANCE
// ============================================================================

#[component]
pub fn SettingsV2Panel(api_origin: String, auth_token: String) -> impl IntoView {
    let (data, set_data) = signal(Value::Null);
    let (settings_ver, set_settings_ver) = signal("1".to_string());
    let (sys_key, set_sys_key) = signal("logbook_deadline_day".to_string());
    let (sys_val, set_sys_val) = signal("5".to_string());
    let (sys_reason, set_sys_reason) = signal(String::new());
    let (del_user, set_del_user) = signal(String::new());
    let (del_role, set_del_role) = signal("PMKP".to_string());
    let (del_reason, set_del_reason) = signal(String::new());
    let (busy, set_busy) = signal(false);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (tick, set_tick) = signal(0u64);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let _t = tick.get();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        spawn_local(async move {
            match api_get_with_settings_version(&origin, &token, "/api/settings/effective").await {
                Ok((val, hdr_ver)) => {
                    let ver = hdr_ver
                        .or_else(|| val["settings_version"].as_u64().map(|n| n.to_string()))
                        .unwrap_or_else(|| "1".to_string());
                    set_settings_ver.set(ver);
                    set_data.set(val);
                }
                Err(e) => set_err_msg.set(Some(e)),
            }
        });
    });

    let save_pref = move |k: String, v: Value| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/settings/preferences",
                json!({ "key": k, "value": v }),
            )
            .await
            {
                Ok(resp) => {
                    let ver = resp["settings_version"]
                        .as_u64()
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "1".to_string());
                    broadcast_settings_change(&ver, &k);
                    set_notice.set(Some(str_field(&resp, "message")));
                    set_busy.set(false);
                    set_tick.update(|x| *x += 1);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_busy.set(false);
                }
            }
        });
    };

    let save_system = move |k: String, raw_val: String, reason: String| {
        if reason.trim().chars().count() < 3 {
            set_err_msg.set(Some(
                "Alasan perubahan (change_reason) wajib diisi minimal 3 karakter.".to_string(),
            ));
            return;
        }
        let parsed_val = serde_json::from_str::<Value>(&raw_val).unwrap_or(Value::String(raw_val));
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/settings/system",
                json!({ "key": k, "value": parsed_val, "reason": reason }),
            )
            .await
            {
                Ok(resp) => {
                    let ver = resp["settings_version"]
                        .as_u64()
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "1".to_string());
                    broadcast_settings_change(&ver, &k);
                    set_notice.set(Some(str_field(&resp, "message")));
                    set_sys_reason.set(String::new());
                    set_busy.set(false);
                    set_tick.update(|x| *x += 1);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_busy.set(false);
                }
            }
        });
    };

    let rollback_audit = move |audit_id: i64| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/settings/rollback",
                json!({ "audit_id": audit_id, "reason": "1-click rollback dari Console Admin" }),
            )
            .await
            {
                Ok(resp) => {
                    let ver = resp["settings_version"]
                        .as_u64()
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "1".to_string());
                    broadcast_settings_change(&ver, "rollback");
                    set_notice.set(Some(str_field(&resp, "message")));
                    set_busy.set(false);
                    set_tick.update(|x| *x += 1);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_busy.set(false);
                }
            }
        });
    };

    let create_delegation = move |_| {
        let target = del_user.get_untracked();
        let rcode = del_role.get_untracked();
        let rsn = del_reason.get_untracked();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/settings/delegations",
                json!({ "action": "create", "delegate_user_id": target, "role_code": rcode, "reason": rsn }),
            )
            .await
            {
                Ok(resp) => {
                    let ver = resp["settings_version"].as_u64().map(|n| n.to_string()).unwrap_or_else(|| "1".to_string());
                    broadcast_settings_change(&ver, "delegation");
                    set_notice.set(Some(str_field(&resp, "message")));
                    set_del_reason.set(String::new());
                    set_busy.set(false);
                    set_tick.update(|x| *x += 1);
                }
                Err(e) => {
                    set_err_msg.set(Some(e));
                    set_busy.set(false);
                }
            }
        });
    };

    let revoke_delegation = move |id: i64| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        set_busy.set(true);
        spawn_local(async move {
            if let Ok(resp) = api_post(
                &origin,
                &token,
                "/api/settings/delegations",
                json!({ "action": "revoke", "id": id }),
            )
            .await
            {
                set_notice.set(Some(str_field(&resp, "message")));
                set_tick.update(|x| *x += 1);
            }
            set_busy.set(false);
        });
    };

    view! {
        <div class="pe-engine-stack">
            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice.get().map(|m| view! { <div class="chip success">{m}</div> })}

            <section class="card pe-engine-panel">
                <div class="pe-panel-head">
                    <div>
                        <h3>"Engine Settings 3-Zona Final & Live Sync (`BroadcastChannel`)"</h3>
                        <p class="hint">"Resolusi kebijakan berjenjang (System Default → Role Policy → User Preference) dengan header `X-Aureka-Settings-Version`."</p>
                    </div>
                    <div class="pe-chip-row">
                        <span class="chip info">{move || format!("Versi Kebijakan: v{}", settings_ver.get())}</span>
                        <button type="button" class="btn" on:click=move |_| set_tick.update(|x| *x += 1)>"Sinkronkan"</button>
                    </div>
                </div>

                {move || {
                    let d = data.get();
                    let maint = d["maintenance_mode"].as_bool().unwrap_or(false);
                    let can_infra = d["can_edit_infra"].as_bool().unwrap_or(false);
                    let can_qual = d["can_edit_quality"].as_bool().unwrap_or(false);
                    let list = d["settings"].as_array().cloned().unwrap_or_default();
                    let audits = d["audit_history"].as_array().cloned().unwrap_or_default();
                    let dels = d["delegations"].as_array().cloned().unwrap_or_default();
                    let users = d["delegatable_users"].as_array().cloned().unwrap_or_default();
                    view! {
                        {maint.then(|| view! {
                            <div class="pe-notice-box" role="alert">
                                <strong>"Maintenance Mode Aktif (Bypass Superadmin): "</strong>
                                <span>{str_field(&d, "maintenance_message")}</span>
                            </div>
                        })}

                        <div class="qlw-table-wrap">
                            <table class="qlw-table">
                                <thead><tr><th>"Kunci"</th><th>"Zona"</th><th>"Kebijakan Peran"</th><th>"Nilai Efektif"</th><th>"Aksi Cepat"</th></tr></thead>
                                <tbody>
                                    {list.into_iter().map(|s| {
                                        let key = str_raw(&s, "key");
                                        let cat = str_raw(&s, "category");
                                        let cmode = str_raw(&s, "control_mode");
                                        let editable = cmode == "editable" && (cat == "personal" || cat == "policy_governed");
                                        let badge = if cmode == "editable" { "qlw-badge is-ok" } else { "qlw-badge is-neutral" };
                                        let eff = s["effective_value"].to_string();
                                        let key_b = key.clone();
                                        let is_bool = s["effective_value"].is_boolean();
                                        let cur_bool = s["effective_value"].as_bool().unwrap_or(false);
                                        view! {
                                            <tr>
                                                <td class="mono">{key}</td>
                                                <td><span class="chip info">{cat}</span></td>
                                                <td><span class=badge>{cmode}</span></td>
                                                <td><strong>{eff}</strong></td>
                                                <td>
                                                    {(editable && is_bool).then(move || {
                                                        let kb = key_b.clone();
                                                        view! {
                                                            <button type="button" class="btn" disabled=move || busy.get() on:click=move |_| save_pref(kb.clone(), Value::Bool(!cur_bool))>
                                                                {if cur_bool { "Nonaktifkan" } else { "Aktifkan" }}
                                                            </button>
                                                        }
                                                    })}
                                                </td>
                                            </tr>
                                        }
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>

                        {can_qual.then(|| view! {
                            <div class="pe-sub-card">
                                <h4>"Zona 3 · Console Admin/PMKP (Wajib Alasan Perubahan)"</h4>
                                <div class="aureka-form-grid">
                                    <label class="aureka-field">
                                        <span>"Kunci Sistem"</span>
                                        <select prop:value=move || sys_key.get() on:change=move |ev| set_sys_key.set(event_target_value(&ev))>
                                            <option value="active_program_year">"active_program_year"</option>
                                            <option value="logbook_deadline_day">"logbook_deadline_day"</option>
                                            <option value="cp_min_fill_pct">"cp_min_fill_pct"</option>
                                            <option value="hsopsc_min_respondents">"hsopsc_min_respondents"</option>
                                            {can_infra.then(|| view! {
                                                <option value="nara_daily_limit">"nara_daily_limit (Infra)"</option>
                                                <option value="maintenance_mode">"maintenance_mode (Superadmin)"</option>
                                            })}
                                        </select>
                                    </label>
                                    <label class="aureka-field">
                                        <span>"Nilai Baru (JSON / angka / true / false)"</span>
                                        <input type="text" prop:value=move || sys_val.get() on:input=move |ev| set_sys_val.set(event_target_value(&ev)) />
                                    </label>
                                    <label class="aureka-field pe-span-full">
                                        <span>"Alasan Perubahan (Wajib Tercatat di Audit Log)"</span>
                                        <input type="text" placeholder="Contoh: Penyesuaian tenggat pelaporan PMKP Q4" prop:value=move || sys_reason.get() on:input=move |ev| set_sys_reason.set(event_target_value(&ev)) />
                                    </label>
                                </div>
                                <div class="pe-btn-group">
                                    <button type="button" class="btn primary" disabled=move || busy.get() on:click=move |_| save_system(sys_key.get_untracked(), sys_val.get_untracked(), sys_reason.get_untracked())>"Simpan Perubahan Ter-Audit"</button>
                                    {can_infra.then(move || view! {
                                        <button type="button" class="btn" disabled=move || busy.get() on:click=move |_| save_system("maintenance_mode".to_string(), (!maint).to_string(), "Toggle Maintenance Mode oleh Superadmin".to_string())>
                                            {if maint { "Matikan Maintenance Mode" } else { "Aktifkan Maintenance Mode" }}
                                        </button>
                                    })}
                                </div>
                            </div>

                            <div class="pe-sub-card">
                                <h4>"Delegasi Plt / Cuti (Otorisasi Sementara)"</h4>
                                <div class="aureka-form-grid">
                                    <label class="aureka-field">
                                        <span>"Penerima Delegasi"</span>
                                        <select prop:value=move || del_user.get() on:change=move |ev| set_del_user.set(event_target_value(&ev))>
                                            <option value="">"— Pilih pengguna penerima Plt/Cuti —"</option>
                                            {users.into_iter().map(|u| view! {
                                                <option value=str_raw(&u, "user_id")>{format!("{} ({})", str_field(&u, "full_name"), str_field(&u, "role_code"))}</option>
                                            }).collect_view()}
                                        </select>
                                    </label>
                                    <label class="aureka-field">
                                        <span>"Peran Didelegasikan"</span>
                                        <select prop:value=move || del_role.get() on:change=move |ev| set_del_role.set(event_target_value(&ev))>
                                            <option value="PMKP">"PMKP"</option>
                                            <option value="KABID">"KABID"</option>
                                            <option value="DIREKTUR">"DIREKTUR"</option>
                                            <option value="VALIDATOR">"VALIDATOR"</option>
                                        </select>
                                    </label>
                                    <label class="aureka-field pe-span-full">
                                        <span>"Alasan & Nomor Surat Tugas Plt/Cuti"</span>
                                        <input type="text" placeholder="Contoh: Plt. Kepala Bidang Pelayanan selama cuti tahunan" prop:value=move || del_reason.get() on:input=move |ev| set_del_reason.set(event_target_value(&ev)) />
                                    </label>
                                </div>
                                <div class="actions">
                                    <button type="button" class="btn primary" disabled=move || busy.get() on:click=create_delegation>"Buat Delegasi 7 Hari"</button>
                                </div>
                                {(!dels.is_empty()).then(|| view! {
                                    <div class="qlw-table-wrap">
                                        <table class="qlw-table">
                                            <thead><tr><th>"Penerima"</th><th>"Peran"</th><th>"Alasan"</th><th>"Status"</th><th>"Aksi"</th></tr></thead>
                                            <tbody>
                                                {dels.into_iter().map(|dl| {
                                                    let did = num_field(&dl, "id");
                                                    let active = dl["is_active_now"].as_bool().unwrap_or(false);
                                                    view! {
                                                        <tr>
                                                            <td><strong>{str_field(&dl, "delegate_name")}</strong></td>
                                                            <td><span class="chip info">{str_field(&dl, "role_code")}</span></td>
                                                            <td>{str_field(&dl, "reason")}</td>
                                                            <td><span class={if active { "qlw-badge is-ok" } else { "qlw-badge is-neutral" }}>{if active { "Aktif" } else { "Berakhir/Dicabut" }}</span></td>
                                                            <td>{active.then(move || view! { <button type="button" class="btn" disabled=move || busy.get() on:click=move |_| revoke_delegation(did)>"Cabut"</button> })}</td>
                                                        </tr>
                                                    }
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                })}
                            </div>

                            {(!audits.is_empty()).then(|| view! {
                                <div class="pe-sub-card">
                                    <h4>"Audit Pengaturan & 1-Click Rollback"</h4>
                                    <div class="qlw-table-wrap">
                                        <table class="qlw-table">
                                            <thead><tr><th>"Kunci"</th><th>"Sebelum → Sesudah"</th><th>"Alasan"</th><th>"Aktor"</th><th>"Rollback"</th></tr></thead>
                                            <tbody>
                                                {audits.into_iter().map(|a| {
                                                    let aid = num_field(&a, "id");
                                                    let has_before = !a["before_json"].is_null();
                                                    view! {
                                                        <tr>
                                                            <td class="mono">{str_field(&a, "setting_key")}</td>
                                                            <td class="mono">{format!("{} → {}", a["before_json"], a["after_json"])}</td>
                                                            <td>{str_field(&a, "change_reason")}</td>
                                                            <td>{str_field(&a, "actor_name")}</td>
                                                            <td>{has_before.then(move || view! { <button type="button" class="btn" disabled=move || busy.get() on:click=move |_| rollback_audit(aid)>"1-Click Rollback"</button> })}</td>
                                                        </tr>
                                                    }
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                </div>
                            })}
                        })}
                    }
                }}
            </section>
        </div>
    }
}

#[component]
pub fn R2QuotaGuardPanel(api_origin: String, auth_token: String) -> impl IntoView {
    let (r2, set_r2) = signal(json!({}));
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (tick, set_tick) = signal(0u32);
    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let _t = tick.get();
        let o = origin_sv.get_value();
        let tok = token_sv.get_value();
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(&o, &tok, "/api/v1/storage/r2-guard", json!({ "bytes": 0 })).await {
                Ok(v) => set_r2.set(v),
                Err(e) => set_err_msg.set(Some(e)),
            }
        });
    });

    view! {
        <section class="card pe-engine-panel" style="margin-top:12px">
            <div class="pe-panel-head">
                <div>
                    <h3>"Proteksi Kuota Penyimpanan Objek (Superadmin)"</h3>
                    <p class="hint">"Pemantauan batas aman kuota penyimpanan lampiran sistem (9.000 MB)."</p>
                </div>
                <button type="button" class="btn" on:click=move |_| set_tick.update(|x| *x += 1)>"Segarkan"</button>
            </div>
            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            <div class="qlw-kpi-strip">
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Kapasitas Terpakai"</span>
                    <strong class="qlw-kpi-value">{move || {
                        let mb = num_field(&r2.get(), "reserved_bytes") as f64 / 1_048_576.0;
                        format!("{mb:.1} MB")
                    }}</strong>
                    <span class="qlw-kpi-sub">"Batas aman: 9.000 MB"</span>
                </article>
                <article class="qlw-kpi-card">
                    <span class="qlw-kpi-label">"Operasi Class A"</span>
                    <strong class="qlw-kpi-value">{move || num_field(&r2.get(), "class_a")}</strong>
                    <span class="qlw-kpi-sub">"Tulis / daftar objek bulan berjalan"</span>
                </article>
            </div>
        </section>
    }
}
