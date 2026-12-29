//! Wave 3 Enterprise UI Components:
//! - SessionIdleGuard (HIPAA/STARKES auto-logout with 2-minute warning modal)
//! - ExportJustificationModal + Watermarked CSV download
//! - SecurityAuditDashboardPanel (Audit Keamanan & Kesehatan 3 Platform)
//! - AccreditationVaultPanel (Akreditasi STARKES Evidence Vault + 1-Klik Paket Telusur)
//! - ExternalStandardExportPanel (INM Kemenkes, IKP KNKP, SPM Dinkes, Dewas)
//! - EmesysPastePanel (Client-side WASM eMesys TSV/CSV parser)
//! - RoleWalkthroughModal (Panduan Cepat 3 Langkah Per Peran)
use crate::connected_api::{api_post, csv_data_uri, num_field, parse_year_num, str_field, str_raw};
use crate::shell::icons::Icon;
use aureka_engine::emesys_parser::parse_emesys_paste;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use web_sys::wasm_bindgen::JsCast;
use web_sys::wasm_bindgen::closure::Closure;

fn storage_get_item(key: &str) -> Option<String> {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(key).ok().flatten())
}

fn storage_set_item(key: &str, val: &str) {
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.set_item(key, val);
    }
}

/// Download a CSV file with an embedded HIPAA/STARKES dynamic watermark footer row.
pub fn trigger_watermarked_csv_download(
    filename: &str,
    headers: &[&str],
    mut rows: Vec<Vec<String>>,
    watermark_text: &str,
) {
    if !watermark_text.trim().is_empty() {
        let mut footer = vec![format!("# WATERMARK: {watermark_text}")];
        while footer.len() < headers.len() {
            footer.push(String::new());
        }
        rows.push(footer);
    }
    let href = csv_data_uri(headers, &rows);
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Ok(el) = doc.create_element("a") else {
        return;
    };
    let _ = el.set_attribute("href", &href);
    let _ = el.set_attribute("download", filename);
    if let Ok(anchor) = el.dyn_into::<web_sys::HtmlElement>() {
        anchor.click();
    }
}

/// 1. Session Keepalive & Optional Idle Guard (default 0 = Never Expire; silent 4-min keepalive).
#[component]
pub fn SessionIdleGuard(
    api_origin: String,
    auth_token: String,
    on_timeout: Callback<()>,
) -> impl IntoView {
    let default_mins = storage_get_item("aureka-idle-timeout-min")
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|m| *m == 0 || (5..=120).contains(m))
        .unwrap_or(0);
    let (idle_mins, set_idle_mins) = signal(default_mins);
    let (last_active_ms, set_last_active_ms) = signal(js_sys::Date::now());
    let (warn_seconds_left, set_warn_seconds_left) = signal(Option::<u32>::None);
    let orig_sv = StoredValue::new(api_origin);
    let tok_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let Some(win) = web_sys::window() else {
            return;
        };
        let reset = move || {
            if warn_seconds_left.get_untracked().is_none() {
                set_last_active_ms.set(js_sys::Date::now());
            }
        };
        let on_act = Closure::<dyn FnMut(web_sys::Event)>::new(move |_ev: web_sys::Event| {
            reset();
        });
        let events = ["mousemove", "keydown", "click", "touchstart"];
        for ev_name in events {
            let _ = win.add_event_listener_with_callback(ev_name, on_act.as_ref().unchecked_ref());
        }
        let tick_cb = Closure::<dyn FnMut()>::new(move || {
            if let Some(m) = storage_get_item("aureka-idle-timeout-min")
                .and_then(|s| s.parse::<u32>().ok())
                .filter(|v| *v == 0 || (5..=120).contains(v))
                && m != idle_mins.get_untracked()
            {
                set_idle_mins.set(m);
            }
            let limit_mins = idle_mins.get_untracked();
            if limit_mins == 0 {
                if warn_seconds_left.get_untracked().is_some() {
                    set_warn_seconds_left.set(None);
                }
                return;
            }
            let total_ms = f64::from(limit_mins) * 60_000.0;
            let elapsed = (js_sys::Date::now() - last_active_ms.get_untracked()).max(0.0);
            let remaining_ms = total_ms - elapsed;
            if remaining_ms <= 0.0 {
                set_warn_seconds_left.set(None);
                set_last_active_ms.set(js_sys::Date::now());
                on_timeout.run(());
            } else if remaining_ms <= 120_000.0 {
                set_warn_seconds_left.set(Some((remaining_ms / 1000.0).ceil() as u32));
            } else if warn_seconds_left.get_untracked().is_some() {
                set_warn_seconds_left.set(None);
            }
        });
        let interval_id = win
            .set_interval_with_callback_and_timeout_and_arguments_0(
                tick_cb.as_ref().unchecked_ref(),
                1000,
            )
            .ok();

        let keepalive_cb = Closure::<dyn FnMut()>::new(move || {
            let o = orig_sv.get_value();
            let t = tok_sv.get_value();
            if t.is_empty() {
                return;
            }
            spawn_local(async move {
                let _ = api_post(&o, &t, "/api/v1/session/keepalive", json!({})).await;
            });
        });
        let keepalive_id = win
            .set_interval_with_callback_and_timeout_and_arguments_0(
                keepalive_cb.as_ref().unchecked_ref(),
                240_000,
            )
            .ok();

        let on_act_ref = on_act.into_js_value();
        let tick_ref = tick_cb.into_js_value();
        let keepalive_ref = keepalive_cb.into_js_value();
        on_cleanup(move || {
            if let Some(w) = web_sys::window() {
                if let Some(id) = interval_id {
                    w.clear_interval_with_handle(id);
                }
                if let Some(id) = keepalive_id {
                    w.clear_interval_with_handle(id);
                }
                if let Ok(f) = on_act_ref.dyn_into::<js_sys::Function>() {
                    for ev_name in events {
                        let _ = w.remove_event_listener_with_callback(ev_name, &f);
                    }
                }
            }
            drop(tick_ref);
            drop(keepalive_ref);
        });
    });

    view! {
        <Show when=move || warn_seconds_left.get().is_some()>
            <div class="w3-modal-backdrop" role="alertdialog" aria-modal="true" aria-label="Peringatan batas waktu sesi tidak aktif">
                <div class="w3-modal-card">
                    <h3 style="margin:0 0 8px">"Sesi AUREKA Akan Berakhir Otomatis"</h3>
                    <p style="margin:0 0 12px">
                        {move || format!(
                            "Demi keamanan data klinis (HIPAA/STARKES), sesi tidak aktif akan ditutup otomatis dalam {} detik.",
                            warn_seconds_left.get().unwrap_or(0)
                        )}
                    </p>
                    <div class="w3-action-row">
                        <button
                            type="button"
                            class="btn primary"
                            on:click=move |_| {
                                set_last_active_ms.set(js_sys::Date::now());
                                set_warn_seconds_left.set(None);
                            }
                        >
                            "Lanjutkan Sesi"
                        </button>
                        <button
                            type="button"
                            class="qlw-btn qlw-btn-outline"
                            on:click=move |_| {
                                set_warn_seconds_left.set(None);
                                on_timeout.run(());
                            }
                        >
                            "Keluar Sekarang"
                        </button>
                    </div>
                </div>
            </div>
        </Show>
    }
}

/// 2. Reusable Export Justification Modal + Dynamic Watermark Registration.
#[component]
pub fn ExportJustificationModal(
    open: ReadSignal<bool>,
    module_slug: String,
    export_format: String,
    contains_phi: bool,
    row_count: Signal<usize>,
    api_origin: String,
    auth_token: String,
    on_close: Callback<()>,
    on_approved: Callback<(String, String)>,
) -> impl IntoView {
    let (reason, set_reason) = signal(String::new());
    let (busy, set_busy) = signal(false);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);

    let mod_sv = StoredValue::new(module_slug);
    let fmt_sv = StoredValue::new(export_format);
    let orig_sv = StoredValue::new(api_origin);
    let tok_sv = StoredValue::new(auth_token);

    let confirm_export = move |_| {
        let j = reason.get_untracked().trim().to_string();
        if contains_phi && j.chars().count() < 5 {
            set_err_msg.set(Some(
                "Alasan ekspor (minimal 5 karakter) wajib diisi untuk data ber-PHI.".to_string(),
            ));
            return;
        }
        let o = orig_sv.get_value();
        let t = tok_sv.get_value();
        let m = mod_sv.get_value();
        let f = fmt_sv.get_value();
        let rc = row_count.get_untracked();
        set_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &o,
                &t,
                "/api/v1/security/export-log",
                json!({
                    "module_slug": m,
                    "export_format": f,
                    "contains_phi": contains_phi,
                    "justification": if j.is_empty() { "Pelaporan operasional RSUD SSMA".to_string() } else { j },
                    "row_count": rc
                }),
            )
            .await
            {
                Ok(v) => {
                    set_busy.set(false);
                    set_reason.set(String::new());
                    on_approved.run((str_raw(&v, "watermark_id"), str_raw(&v, "watermark_text")));
                    on_close.run(());
                }
                Err(e) => {
                    set_busy.set(false);
                    set_err_msg.set(Some(e));
                }
            }
        });
    };

    view! {
        <Show when=move || open.get()>
            <div class="w3-modal-backdrop" on:click=move |_| on_close.run(())>
                <div class="w3-modal-card" role="dialog" aria-modal="true" aria-label="Alasan Ekspor & Watermark Keamanan" on:click=move |ev| ev.stop_propagation()>
                    <div class="w3-card-top" style="margin-bottom:8px">
                        <h3 style="margin:0">"Konfirmasi Ekspor & Audit Watermark"</h3>
                        <button type="button" class="aureka-icon-btn" aria-label="Tutup" on:click=move |_| on_close.run(())>
                            <Icon name="x" size=16/>
                        </button>
                    </div>
                    <p class="hint" style="margin:0 0 10px">
                        {if contains_phi {
                            "Data ini mengandung atribut pasien (PHI). Setiap unduhan dicatat permanen (append-only) dan disisipi watermark dinamis."
                        } else {
                            "Catat tujuan ekspor untuk jejak audit STARKES dan penyisipan watermark resmi RSUD SSMA."
                        }}
                    </p>
                    {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
                    <label class="aureka-field">
                        <span>"Alasan / Tujuan Penggunaan Ekspor"</span>
                        <input
                            type="text"
                            placeholder="Contoh: Telaah Audit Klinis Komite Medik Triwulan IV"
                            prop:value=move || reason.get()
                            on:input=move |ev| set_reason.set(event_target_value(&ev))
                        />
                    </label>
                    <div class="w3-action-row" style="margin-top:12px">
                        <button type="button" class="btn primary" disabled=move || busy.get() on:click=confirm_export>
                            {move || if busy.get() { "Mencatat Audit..." } else { "Catat & Unduh Ber-Watermark" }}
                        </button>
                        <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| on_close.run(())>"Batal"</button>
                    </div>
                </div>
            </div>
        </Show>
    }
}

/// 3. Security Audit & 3-Platform Health Dashboard (Konfigurasi Sistem, Superadmin/PMKP).
#[component]
pub fn SecurityAuditDashboardPanel(api_origin: String, auth_token: String) -> impl IntoView {
    let (days, set_days) = signal(30i32);
    let (data, set_data) = signal(Value::Null);
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (cron_busy, set_cron_busy) = signal(false);
    let (idle_pref, set_idle_pref) =
        signal(storage_get_item("aureka-idle-timeout-min").unwrap_or_else(|| "0".to_string()));
    let (tick, set_tick) = signal(0u64);

    let orig_sv = StoredValue::new(api_origin);
    let tok_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let d = days.get();
        let _t = tick.get();
        let o = orig_sv.get_value();
        let t = tok_sv.get_value();
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &o,
                &t,
                "/api/v1/security/audit-dashboard",
                json!({ "days": d }),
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

    let run_cron_now = move |_| {
        let o = orig_sv.get_value();
        let t = tok_sv.get_value();
        set_cron_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(&o, &t, "/api/v1/cron/alerts/run", json!({})).await {
                Ok(v) => {
                    set_cron_busy.set(false);
                    let a = &v["alerts"];
                    set_notice.set(Some(format!(
                        "Eskalasi Harian berhasil dijalankan ({}) · {} unit belum validasi · {} IKP Merah/Kuning · {} RTL overdue · {} SPO ≤90h.",
                        str_field(&v, "as_of_date"),
                        num_field(a, "unsubmitted_monthly_units"),
                        num_field(a, "open_red_yellow_ikp"),
                        num_field(a, "overdue_rtl_actions"),
                        num_field(a, "spo_expiring_90d"),
                    )));
                    set_tick.update(|x| *x += 1);
                }
                Err(e) => {
                    set_cron_busy.set(false);
                    set_err_msg.set(Some(e));
                }
            }
        });
    };

    let save_idle_timeout = move |val: String| {
        set_idle_pref.set(val.clone());
        storage_set_item("aureka-idle-timeout-min", &val);
        let o = orig_sv.get_value();
        let t = tok_sv.get_value();
        spawn_local(async move {
            let _ = api_post(
                &o,
                &t,
                "/api/settings/preferences",
                json!({ "key": "idle_timeout_minutes", "value": val }),
            )
            .await;
            set_notice.set(Some(
                "Batas waktu auto-logout sesi tidak aktif berhasil diperbarui.".to_string(),
            ));
        });
    };

    view! {
        <div class="w3-stack">
            <section class="card" style="padding:16px">
                <div class="w3-card-top" style="margin-bottom:10px;flex-wrap:wrap">
                    <div>
                        <h3 style="margin:0;font-size:15px">"Audit Keamanan HIPAA/STARKES & Kesehatan 3 Platform"</h3>
                        <p class="hint" style="margin:4px 0 0">
                            "Neon PostgreSQL (RLS + Append-Only Audit), Cloudflare Workers/R2 Guard, NARA AI Zero-PHI Proxy, dan Cron Eskalasi."
                        </p>
                    </div>
                    <div class="w3-action-row">
                        <select prop:value=move || days.get().to_string() on:change=move |ev| {
                            if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                                set_days.set(v);
                            }
                        }>
                            <option value="7">"7 Hari Terakhir"</option>
                            <option value="30">"30 Hari Terakhir"</option>
                            <option value="90">"90 Hari Terakhir"</option>
                        </select>
                        <button type="button" class="btn primary" disabled=move || cron_busy.get() on:click=run_cron_now>
                            {move || if cron_busy.get() { "Menjalankan..." } else { "Jalankan Cek Eskalasi Cron" }}
                        </button>
                    </div>
                </div>

                {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
                {move || notice.get().map(|n| view! { <div class="chip success" style="margin-bottom:10px">{n}</div> })}

                <div class="w3-idle-row">
                    <label class="aureka-field" style="max-width:280px">
                        <span>"Batas Auto-Logout Tidak Aktif (Menit)"</span>
                        <select prop:value=move || idle_pref.get() on:change=move |ev| save_idle_timeout(event_target_value(&ev))>
                            <option value="0">"Tidak Pernah Kedaluwarsa (Aktif)"</option>
                            <option value="15">"15 menit (Ketat)"</option>
                            <option value="30">"30 menit (Standar HIPAA/STARKES)"</option>
                            <option value="45">"45 menit"</option>
                            <option value="60">"60 menit"</option>
                        </select>
                    </label>
                </div>

                {move || {
                    if loading.get() {
                        return view! { <div class="empty-state"><p>"Memuat telemetri keamanan & kuota 3 platform…"</p></div> }.into_any();
                    }
                    let d = data.get();
                    let s = &d["summary"];
                    let r2 = &d["r2_quota"];
                    let nara = &d["nara_quota"];
                    let exports = d["recent_exports"].as_array().cloned().unwrap_or_default();
                    let phis = d["recent_phi_access"].as_array().cloned().unwrap_or_default();
                    let secs = d["recent_security_events"].as_array().cloned().unwrap_or_default();
                    view! {
                        <section class="qlw-kpi-strip" style="margin-top:12px">
                            <article class="qlw-kpi-card">
                                <span class="qlw-kpi-label">"Akses PHI Pasien"</span>
                                <strong class="qlw-kpi-value">{num_field(s, "phi_access_count")}</strong>
                                <span class="qlw-kpi-sub">{format!("{} trigger append-only aktif", num_field(s, "append_only_triggers"))}</span>
                            </article>
                            <article class="qlw-kpi-card">
                                <span class="qlw-kpi-label">"Ekspor Ber-Watermark"</span>
                                <strong class="qlw-kpi-value is-ok">{num_field(s, "export_count")}</strong>
                                <span class="qlw-kpi-sub">{format!("{} tabel FORCE RLS aktif", num_field(s, "rls_enforced_tables"))}</span>
                            </article>
                            <article class="qlw-kpi-card">
                                <span class="qlw-kpi-label">"Kuota R2 & NARA Hari Ini"</span>
                                <strong class="qlw-kpi-value">{format!("{}/{}", num_field(nara, "daily_calls"), num_field(nara, "daily_limit"))}</strong>
                                <span class="qlw-kpi-sub">{format!("R2 reserved: {} B · Class A: {}", num_field(r2, "reserved_bytes"), num_field(r2, "class_a"))}</span>
                            </article>
                            <article class="qlw-kpi-card">
                                <span class="qlw-kpi-label">"Event Keamanan & NARA Audit"</span>
                                <strong class="qlw-kpi-value">{num_field(s, "security_events_count")}</strong>
                                <span class="qlw-kpi-sub">{format!("{} audit klinis NARA", num_field(s, "nara_clinical_audit_count"))}</span>
                            </article>
                        </section>

                        <h4 style="margin:16px 0 8px;font-size:14px">"Log Ekspor Data & Watermark Resmi (Append-Only)"</h4>
                        <div class="qlw-table-wrap">
                            {if exports.is_empty() {
                                view! { <div class="empty-state"><p>"Belum ada riwayat ekspor tercatat pada rentang hari ini."</p></div> }.into_any()
                            } else {
                                view! {
                                    <table class="qlw-table">
                                        <thead><tr><th>"Watermark ID"</th><th>"Pengguna"</th><th>"Modul"</th><th>"PHI"</th><th>"Baris"</th><th>"Alasan Ekspor"</th><th>"Waktu"</th></tr></thead>
                                        <tbody>
                                            {exports.into_iter().map(|e| {
                                                let has_phi = e["contains_phi"].as_bool().unwrap_or(false);
                                                view! {
                                                    <tr>
                                                        <td class="mono">{str_field(&e, "watermark_id")}</td>
                                                        <td><strong>{str_field(&e, "actor_name")}</strong></td>
                                                        <td>{str_field(&e, "module_slug")}</td>
                                                        <td><span class={if has_phi { "qlw-badge is-warn" } else { "qlw-badge is-ok" }}>{if has_phi { "Ya (PHI)" } else { "Agregat" }}</span></td>
                                                        <td class="qlw-num">{num_field(&e, "row_count")}</td>
                                                        <td>{str_field(&e, "justification")}</td>
                                                        <td class="qlw-num">{str_field(&e, "created_at")}</td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                }.into_any()
                            }}
                        </div>

                        <h4 style="margin:16px 0 8px;font-size:14px">"Log Akses Data Pasien (PHI) & Event Keamanan Akun"</h4>
                        <div class="aureka-form-grid">
                            <div class="pe-sub-card">
                                <h4>{format!("Akses PHI Terbaru ({})", phis.len())}</h4>
                                {if phis.is_empty() {
                                    view! { <p class="hint">"Belum ada akses detail pasien tercatat."</p> }.into_any()
                                } else {
                                    phis.into_iter().take(8).map(|p| view! {
                                        <p style="margin:2px 0;font-size:12.5px">
                                            <strong>{str_field(&p, "actor_name")}</strong>" — "{str_field(&p, "purpose")}
                                        </p>
                                    }).collect_view().into_any()
                                }}
                            </div>
                            <div class="pe-sub-card">
                                <h4>{format!("Event Keamanan Terbaru ({})", secs.len())}</h4>
                                {if secs.is_empty() {
                                    view! { <p class="hint">"Tidak ada anomali login atau reset sandi pada periode ini."</p> }.into_any()
                                } else {
                                    secs.into_iter().take(8).map(|ev| view! {
                                        <p style="margin:2px 0;font-size:12.5px">
                                            <span class="chip info">{str_field(&ev, "event_kind")}</span>" · "{str_field(&ev, "actor_name")}
                                        </p>
                                    }).collect_view().into_any()
                                }}
                            </div>
                        </div>
                    }.into_any()
                }}
            </section>
        </div>
    }
}

/// 4. Akreditasi STARKES Evidence Vault & 1-Klik Paket Telusur Surveior.
#[component]
pub fn AccreditationVaultPanel(
    api_origin: String,
    auth_token: String,
    selected_year: ReadSignal<String>,
) -> impl IntoView {
    let (chapter, set_chapter) = signal("ALL".to_string());
    let (data, set_data) = signal(Value::Null);
    let (loading, set_loading) = signal(true);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (export_busy, set_export_busy) = signal(false);
    let (editing_ep, set_editing_ep) = signal(Option::<String>::None);
    let (edit_status, set_edit_status) = signal("ready".to_string());
    let (edit_url, set_edit_url) = signal(String::new());
    let (edit_notes, set_edit_notes) = signal(String::new());
    let (tick, set_tick) = signal(0u64);

    let orig_sv = StoredValue::new(api_origin);
    let tok_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let yr = parse_year_num(&selected_year.get());
        let ch = chapter.get();
        let _t = tick.get();
        let o = orig_sv.get_value();
        let t = tok_sv.get_value();
        set_loading.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &o,
                &t,
                "/api/v1/accreditation/matrix",
                json!({ "chapter": ch, "year": yr }),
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

    let export_bundle = move |_| {
        let yr = parse_year_num(&selected_year.get_untracked());
        let ch = chapter.get_untracked();
        let o = orig_sv.get_value();
        let t = tok_sv.get_value();
        set_export_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &o,
                &t,
                "/api/v1/accreditation/export-bundle",
                json!({ "chapter": ch, "year": yr }),
            )
            .await
            {
                Ok(val) => {
                    set_export_busy.set(false);
                    let rows: Vec<Vec<String>> = val["rows"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .into_iter()
                        .map(|r| {
                            vec![
                                str_field(&r, "chapter_code"),
                                str_field(&r, "ep_code"),
                                str_field(&r, "ep_title"),
                                str_field(&r, "required_evidence_kind"),
                                str_field(&r, "evidence_volume"),
                                str_field(&r, "effective_status"),
                                str_field(&r, "manual_evidence_url"),
                                str_field(&r, "notes"),
                            ]
                        })
                        .collect();
                    let wm = str_raw(&val, "watermark_text");
                    trigger_watermarked_csv_download(
                        &format!("paket-telusur-starkes-{ch}-{yr}.csv"),
                        &[
                            "Bab",
                            "Kode EP",
                            "Elemen Penilaian",
                            "Jenis Bukti Wajib",
                            "Volume Bukti Live (n<5 Disupresi)",
                            "Status Kesiapan",
                            "Tautan Bukti Tambahan",
                            "Catatan",
                        ],
                        rows,
                        &wm,
                    );
                    set_notice.set(Some(format!(
                        "Paket Telusur Surveior STARKES berhasil diunduh (Watermark: {}).",
                        str_field(&val, "watermark_id")
                    )));
                }
                Err(e) => {
                    set_export_busy.set(false);
                    set_err_msg.set(Some(e));
                }
            }
        });
    };

    let save_ep = move |_| {
        let Some(ep_code) = editing_ep.get_untracked() else {
            return;
        };
        let o = orig_sv.get_value();
        let t = tok_sv.get_value();
        let st = edit_status.get_untracked();
        let url = edit_url.get_untracked();
        let notes = edit_notes.get_untracked();
        spawn_local(async move {
            match api_post(
                &o,
                &t,
                "/api/v1/accreditation/ep-update",
                json!({
                    "ep_code": ep_code,
                    "readiness_status": st,
                    "manual_evidence_url": url,
                    "notes": notes
                }),
            )
            .await
            {
                Ok(v) => {
                    set_editing_ep.set(None);
                    set_notice.set(Some(str_field(&v, "message")));
                    set_tick.update(|x| *x += 1);
                }
                Err(e) => set_err_msg.set(Some(e)),
            }
        });
    };

    view! {
        <section class="card" id="starkes-evidence-vault" style="padding:16px;margin-top:14px">
            <div class="w3-card-top" style="margin-bottom:10px;flex-wrap:wrap">
                <div>
                    <h3 style="margin:0;font-size:15px">"Kesiapan Akreditasi STARKES-2024 (Evidence Vault)"</h3>
                    <p class="hint" style="margin:4px 0 0">
                        "Auto-pull bukti live dari SK, SPO, PPK, Indikator, IKP, RCA, FMEA, OPPE, Rapat, Sertifikat, dan RTL (bebas PHI, supresi n < 5)."
                    </p>
                </div>
                <div class="w3-action-row">
                    <span class="chip success">
                        {move || format!("Kesiapan Total: {}%", data.get()["overall_readiness_pct"].as_f64().unwrap_or(0.0))}
                    </span>
                    <button type="button" class="btn primary" disabled=move || export_busy.get() on:click=export_bundle>
                        {move || if export_busy.get() { "Menyiapkan Paket..." } else { "1-Klik Ekspor Paket Telusur Surveior" }}
                    </button>
                </div>
            </div>

            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice.get().map(|n| view! { <div class="chip success" style="margin-bottom:10px">{n}</div> })}

            <div class="portal-tabs" role="tablist" aria-label="Filter Bab STARKES">
                {["ALL", "PMKP", "SKP", "TKRS", "KPS", "PPI", "MRMIK"].into_iter().map(|ch| {
                    let ch_s = ch.to_string();
                    let ch_a = ch.to_string();
                    let lbl = if ch == "ALL" { "Semua 6 Bab (24 EP)" } else { ch };
                    view! {
                        <button
                            type="button"
                            role="tab"
                            aria-pressed=move || (chapter.get() == ch_a).to_string()
                            on:click=move |_| set_chapter.set(ch_s.clone())
                        >{lbl}</button>
                    }
                }).collect_view()}
            </div>

            {move || {
                if loading.get() {
                    return view! { <div class="empty-state"><p>"Menghitung kelengkapan bukti 24 EP STARKES dari server…"</p></div> }.into_any();
                }
                let val = data.get();
                let chapters = val["chapters"].as_array().cloned().unwrap_or_default();
                let rows = val["rows"].as_array().cloned().unwrap_or_default();
                view! {
                    <div class="pe-hsopsc-grid" style="margin:12px 0">
                        {chapters.into_iter().map(|c| {
                            let pct = c["readiness_pct"].as_f64().unwrap_or(0.0).clamp(0.0, 100.0);
                            let w_style = format!("width:{pct:.0}%");
                            view! {
                                <div class="pe-hsopsc-item">
                                    <div class="pe-hsopsc-top">
                                        <strong>{format!("Bab {}", str_field(&c, "chapter_code"))}</strong>
                                        <span class="qlw-num">{format!("{pct:.0}% ({}/{})", num_field(&c, "ready_ep"), num_field(&c, "total_ep"))}</span>
                                    </div>
                                    <div class="pe-bar-track"><div class="pe-bar-fill" style=w_style></div></div>
                                </div>
                            }
                        }).collect_view()}
                    </div>

                    <Show when=move || editing_ep.get().is_some()>
                        <div class="pe-sub-card" style="margin-bottom:12px">
                            <h4>{move || format!("Perbarui Bukti & Catatan EP: {}", editing_ep.get().unwrap_or_default())}</h4>
                            <div class="aureka-form-grid">
                                <label class="aureka-field">
                                    <span>"Status Kesiapan"</span>
                                    <select prop:value=move || edit_status.get() on:change=move |ev| set_edit_status.set(event_target_value(&ev))>
                                        <option value="ready">"Siap Survei (Ready)"</option>
                                        <option value="partial">"Sebagian (Partial)"</option>
                                        <option value="incomplete">"Belum Lengkap (Incomplete)"</option>
                                    </select>
                                </label>
                                <label class="aureka-field">
                                    <span>"Tautan Bukti Manual (Opsional)"</span>
                                    <input type="url" placeholder="https://..." prop:value=move || edit_url.get() on:input=move |ev| set_edit_url.set(event_target_value(&ev)) />
                                </label>
                            </div>
                            <label class="aureka-field">
                                <span>"Catatan Verifikasi PMKP"</span>
                                <input type="text" prop:value=move || edit_notes.get() on:input=move |ev| set_edit_notes.set(event_target_value(&ev)) />
                            </label>
                            <div class="w3-action-row">
                                <button type="button" class="btn primary" on:click=save_ep>"Simpan EP"</button>
                                <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_editing_ep.set(None)>"Batal"</button>
                            </div>
                        </div>
                    </Show>

                    <div class="qlw-table-wrap">
                        <table class="qlw-table">
                            <thead>
                                <tr>
                                    <th>"Kode EP"</th>
                                    <th>"Elemen Penilaian"</th>
                                    <th>"Bukti Auto-Pull Live"</th>
                                    <th>"Status"</th>
                                    <th>"Aksi"</th>
                                </tr>
                            </thead>
                            <tbody>
                                {rows.into_iter().map(|r| {
                                    let ep = str_raw(&r, "ep_code");
                                    let st = str_raw(&r, "effective_status");
                                    let url_init = str_raw(&r, "manual_evidence_url");
                                    let notes_init = str_raw(&r, "notes");
                                    let badge_cls = match st.as_str() {
                                        "ready" => "qlw-badge is-ok",
                                        "partial" => "qlw-badge is-warn",
                                        _ => "qlw-badge is-bad",
                                    };
                                    let badge_txt = match st.as_str() {
                                        "ready" => "Siap",
                                        "partial" => "Parsial",
                                        _ => "Belum",
                                    };
                                    view! {
                                        <tr>
                                            <td class="mono"><strong>{str_field(&r, "ep_code")}</strong></td>
                                            <td>
                                                <div>{str_field(&r, "ep_title")}</div>
                                                <small class="hint">{str_field(&r, "required_evidence_kind")}</small>
                                            </td>
                                            <td class="qlw-num">
                                                {format!("{} rekaman ({})", num_field(&r, "auto_evidence_count"), str_field(&r, "auto_source_table"))}
                                            </td>
                                            <td><span class=badge_cls>{badge_txt}</span></td>
                                            <td>
                                                <button type="button" class="aureka-link-btn" on:click=move |_| {
                                                    set_editing_ep.set(Some(ep.clone()));
                                                    set_edit_status.set(st.clone());
                                                    set_edit_url.set(url_init.clone());
                                                    set_edit_notes.set(notes_init.clone());
                                                }>"Kelola"</button>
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

/// 5. Ekspor Format Baku Eksternal (Mutu Fasyankes INM, E-Report IKP KNKP, SPM Dinkes, Dewas).
#[component]
pub fn ExternalStandardExportPanel(
    api_origin: String,
    auth_token: String,
    selected_year: ReadSignal<String>,
) -> impl IntoView {
    let (busy_target, set_busy_target) = signal(Option::<String>::None);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let orig_sv = StoredValue::new(api_origin);
    let tok_sv = StoredValue::new(auth_token);

    let run_export = move |target: &'static str, filename_prefix: &'static str| {
        let yr = parse_year_num(&selected_year.get_untracked());
        let o = orig_sv.get_value();
        let t = tok_sv.get_value();
        set_busy_target.set(Some(target.to_string()));
        set_err_msg.set(None);
        set_notice.set(None);
        spawn_local(async move {
            match api_post(
                &o,
                &t,
                "/api/v1/exports/external",
                json!({ "target": target, "year": yr, "period": format!("TAHUN-{yr}") }),
            )
            .await
            {
                Ok(val) => {
                    set_busy_target.set(None);
                    let hdrs_owned: Vec<String> = val["headers"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .into_iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect();
                    let hdr_refs: Vec<&str> = hdrs_owned.iter().map(String::as_str).collect();
                    let rows: Vec<Vec<String>> = val["rows"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .into_iter()
                        .map(|row| {
                            row.as_array()
                                .cloned()
                                .unwrap_or_default()
                                .into_iter()
                                .map(|c| {
                                    c.as_str()
                                        .map(str::to_string)
                                        .unwrap_or_else(|| c.to_string())
                                })
                                .collect()
                        })
                        .collect();
                    let row_cnt = rows.len();
                    let wm = str_raw(&val, "watermark_text");
                    trigger_watermarked_csv_download(
                        &format!("{filename_prefix}-{yr}.csv"),
                        &hdr_refs,
                        rows,
                        &wm,
                    );
                    set_notice.set(Some(format!(
                        "{} berhasil diekspor ({row_cnt} baris, bebas PII · Watermark: {}).",
                        str_field(&val, "title"),
                        str_field(&val, "watermark_id")
                    )));
                }
                Err(e) => {
                    set_busy_target.set(None);
                    set_err_msg.set(Some(e));
                }
            }
        });
    };

    view! {
        <section class="card" style="padding:16px;margin-top:12px">
            <h3 style="margin:0 0 6px;font-size:15px">"Ekspor Format Baku Eksternal (Bebas PII & Ber-Watermark)"</h3>
            <p class="hint" style="margin:0 0 12px">
                "Unduh 1-klik dataset sesuai struktur kolom pelaporan resmi Kemenkes, KNKP, Dinas Kesehatan, dan Dewan Pengawas."
            </p>
            {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
            {move || notice.get().map(|n| view! { <div class="chip success" style="margin-bottom:10px">{n}</div> })}
            <div class="w3-action-row">
                <button type="button" class="btn primary" disabled=move || busy_target.get().is_some() on:click=move |_| run_export("kemenkes_inm", "mutu-fasyankes-inm")>
                    "Ekspor Mutu Fasyankes (INM)"
                </button>
                <button type="button" class="qlw-btn qlw-btn-outline" disabled=move || busy_target.get().is_some() on:click=move |_| run_export("knkp_ikp", "ereport-ikp-knkp")>
                    "Ekspor E-Report IKP (KNKP)"
                </button>
                <button type="button" class="qlw-btn qlw-btn-outline" disabled=move || busy_target.get().is_some() on:click=move |_| run_export("dinkes_spm", "laporan-spm-dinkes")>
                    "Ekspor SPM Dinkes"
                </button>
                <button type="button" class="qlw-btn qlw-btn-outline" disabled=move || busy_target.get().is_some() on:click=move |_| run_export("dewas_triwulan", "laporan-dewas-triwulan")>
                    "Ekspor Laporan Dewas"
                </button>
            </div>
        </section>
    }
}

/// 6. Client-side eMesys Copy-Paste Parser (TSV/CSV -> normalized preview + watermarked PHI export).
#[component]
pub fn EmesysPastePanel(api_origin: String, auth_token: String) -> impl IntoView {
    let (raw_paste, set_raw_paste) = signal(String::new());
    let (export_modal_open, set_export_modal_open) = signal(false);
    let (notice, set_notice) = signal(Option::<String>::None);

    let parsed = Memo::new(move |_| parse_emesys_paste(&raw_paste.get()));
    let row_count_sig = Signal::derive(move || parsed.get().valid_rows);

    let on_export_approved = Callback::new(move |(wm_id, wm_text): (String, String)| {
        let sum = parsed.get_untracked();
        let rows: Vec<Vec<String>> = sum
            .records
            .into_iter()
            .map(|r| {
                vec![
                    r.mrn,
                    r.patient_name,
                    r.unit_name,
                    r.admission_date,
                    r.discharge_date,
                    r.los_days
                        .map_or_else(|| "—".to_string(), |d| d.to_string()),
                    r.icd10,
                    r.dpjp,
                    r.discharge_status,
                    r.hospital_tariff
                        .map_or_else(|| "0".to_string(), |v| format!("{v:.0}")),
                    r.inacbg_tariff
                        .map_or_else(|| "0".to_string(), |v| format!("{v:.0}")),
                    r.variance_amount
                        .map_or_else(|| "0".to_string(), |v| format!("{v:.0}")),
                ]
            })
            .collect();
        trigger_watermarked_csv_download(
            "emesys-normalized-aureka.csv",
            &[
                "No. RM",
                "Nama Pasien",
                "Unit",
                "Tgl Masuk",
                "Tgl Keluar",
                "LOS (Hari)",
                "ICD-10",
                "DPJP",
                "Status Pulang",
                "Tarif RS",
                "INA-CBG",
                "Selisih",
            ],
            rows,
            &wm_text,
        );
        set_notice.set(Some(format!(
            "Data eMesys ter-normalisasi berhasil diunduh (Watermark Audit: {wm_id})."
        )));
    });

    view! {
        <section class="card" style="padding:16px;margin-bottom:14px">
            <div class="w3-card-top" style="margin-bottom:8px;flex-wrap:wrap">
                <div>
                    <h3 style="margin:0;font-size:15px">"Tempel Data dari eMesys (Parser Lokal WASM)"</h3>
                    <p class="hint" style="margin:4px 0 0">
                        "Salin-tempel langsung tabel pasien pulang, klaim INA-CBG/Realcost, atau kunjungan IGD/Ranap dari eMesys (TSV/CSV). Diproses 100% lokal di browser."
                    </p>
                </div>
                <button
                    type="button"
                    class="btn primary"
                    disabled=move || { parsed.get().valid_rows == 0 }
                    on:click=move |_| set_export_modal_open.set(true)
                >
                    "Unduh CSV Normalisasi (Ber-Watermark)"
                </button>
            </div>

            {move || notice.get().map(|n| view! { <div class="chip success" style="margin-bottom:8px">{n}</div> })}

            <label class="aureka-field">
                <span>"Tempel Tabel eMesys (Header + Baris Data)"</span>
                <textarea
                    rows=4
                    placeholder="No. RM\tNama Pasien\tRuangan\tTgl Masuk\tTgl Keluar\tICD-10\tDPJP\tStatus Pulang\tTarif RS\tINA-CBG"
                    prop:value=move || raw_paste.get()
                    on:input=move |ev| set_raw_paste.set(event_target_value(&ev))
                />
            </label>

            {move || {
                let s = parsed.get();
                if raw_paste.get().trim().is_empty() {
                    return ().into_any();
                }
                view! {
                    <div class="w3-stack" style="margin-top:10px">
                        <section class="qlw-kpi-strip">
                            <article class="qlw-kpi-card">
                                <span class="qlw-kpi-label">"Baris Valid"</span>
                                <strong class="qlw-kpi-value is-ok">{s.valid_rows}</strong>
                                <span class="qlw-kpi-sub">{format!("Format: {}", s.delimiter)}</span>
                            </article>
                            <article class="qlw-kpi-card">
                                <span class="qlw-kpi-label">"Rata-rata LOS"</span>
                                <strong class="qlw-kpi-value">{s.avg_los_days.map_or_else(|| "—".to_string(), |d| format!("{d:.1} hari"))}</strong>
                                <span class="qlw-kpi-sub">"Durasi rawat inap"</span>
                            </article>
                            <article class="qlw-kpi-card">
                                <span class="qlw-kpi-label">"Total Tarif RS"</span>
                                <strong class="qlw-kpi-value">{format!("Rp {:.0}", s.total_hospital_tariff)}</strong>
                                <span class="qlw-kpi-sub">{format!("INA-CBG: Rp {:.0}", s.total_inacbg_tariff)}</span>
                            </article>
                            <article class="qlw-kpi-card">
                                <span class="qlw-kpi-label">"Selisih Klaim"</span>
                                <strong class={if s.total_variance >= 0.0 { "qlw-kpi-value is-ok" } else { "qlw-kpi-value is-bad" }}>
                                    {format!("Rp {:.0}", s.total_variance)}
                                </strong>
                                <span class="qlw-kpi-sub">"INA-CBG dikurangi Tarif RS"</span>
                            </article>
                        </section>

                        {(!s.records.is_empty()).then(|| view! {
                            <div class="qlw-table-wrap">
                                <table class="qlw-table">
                                    <thead>
                                        <tr><th>"No. RM"</th><th>"Pasien"</th><th>"Masuk → Keluar"</th><th>"LOS"</th><th>"ICD-10"</th><th>"DPJP"</th><th>"Tarif RS"</th><th>"INA-CBG"</th></tr>
                                    </thead>
                                    <tbody>
                                        {s.records.into_iter().take(25).map(|r| view! {
                                            <tr>
                                                <td class="qlw-num privacy-mask">{r.mrn}</td>
                                                <td class="privacy-mask"><strong>{r.patient_name}</strong></td>
                                                <td class="qlw-num">{format!("{} → {}", r.admission_date, r.discharge_date)}</td>
                                                <td class="qlw-num">{r.los_days.map_or_else(|| "—".to_string(), |d| format!("{d}h"))}</td>
                                                <td class="mono">{r.icd10}</td>
                                                <td>{r.dpjp}</td>
                                                <td class="qlw-num">{r.hospital_tariff.map_or_else(|| "—".to_string(), |v| format!("{v:.0}"))}</td>
                                                <td class="qlw-num">{r.inacbg_tariff.map_or_else(|| "—".to_string(), |v| format!("{v:.0}"))}</td>
                                            </tr>
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        })}
                    </div>
                }.into_any()
            }}

            <ExportJustificationModal
                open=export_modal_open
                module_slug="emesys-parser".to_string()
                export_format="csv".to_string()
                contains_phi=true
                row_count=row_count_sig
                api_origin=api_origin
                auth_token=auth_token
                on_close=Callback::new(move |_| set_export_modal_open.set(false))
                on_approved=on_export_approved
            />
        </section>
    }
}

/// 7. Panduan Cepat 3 Langkah Per Peran (Walkthrough shown once on first login, reopenable from Profile menu).
#[component]
pub fn RoleWalkthroughModal(
    open: ReadSignal<bool>,
    user_role: Signal<String>,
    api_origin: String,
    auth_token: String,
    on_close: Callback<()>,
) -> impl IntoView {
    let orig_sv = StoredValue::new(api_origin);
    let tok_sv = StoredValue::new(auth_token);

    let finish = move |_| {
        storage_set_item("aureka-walkthrough-done", "1");
        let o = orig_sv.get_value();
        let t = tok_sv.get_value();
        spawn_local(async move {
            let _ = api_post(
                &o,
                &t,
                "/api/settings/preferences",
                json!({ "key": "walkthrough_completed", "value": true }),
            )
            .await;
        });
        on_close.run(());
    };

    view! {
        <Show when=move || open.get()>
            <div class="w3-modal-backdrop" on:click=move |_| on_close.run(())>
                <div class="w3-modal-card" role="dialog" aria-modal="true" aria-label="Panduan Cepat Peran AUREKA" on:click=move |ev| ev.stop_propagation()>
                    <div class="w3-card-top" style="margin-bottom:8px">
                        <h3 style="margin:0">"Panduan Cepat 3 Langkah AUREKA RSUD SSMA"</h3>
                        <button type="button" class="aureka-icon-btn" aria-label="Tutup panduan" on:click=move |_| on_close.run(())>
                            <Icon name="x" size=16/>
                        </button>
                    </div>
                    {move || {
                        let role = user_role.get().to_uppercase();
                        let (badge, steps): (&str, [(&str, &str); 3]) = if role.contains("SUPERADMIN") || role.contains("ADMIN") || role.contains("PMKP") {
                            (
                                "Peran Superadmin / Komite PMKP",
                                [
                                    ("1. Pantau Mutu & Akreditasi STARKES", "Gunakan Ringkasan Eksekutif, Validasi Bulanan, dan Evidence Vault STARKES (Tata Kelola) untuk ekspor Paket Telusur Surveior 1-klik."),
                                    ("2. Broadcast Pengumuman & Undangan RSVP", "Klik ikon Lonceng di header untuk mengirim pengumuman resmi ber-Read Receipt, membalas chat PIC, atau mengirim undangan rapat dari Sekretariat."),
                                    ("3. Jaga Keamanan HIPAA & Kesehatan 3 Platform", "Aktifkan Mode Privasi saat rapat presentasi, pantau tab Keamanan & 3 Platform di Konfigurasi Sistem, dan manfaatkan NARA AI lintas 32 modul."),
                                ],
                            )
                        } else if role.contains("DIREKTUR") || role.contains("DEWAS") || role.contains("KABID") || role.contains("MANAGEMENT") {
                            (
                                "Peran Direksi / Dewan Pengawas / Kabid",
                                [
                                    ("1. Telaah Capaian & Disposisi", "Buka Ringkasan Eksekutif dan Monitoring → Laporan & Presentasi untuk unduh Ekspor Format Baku (INM, KNKP, SPM, Dewas)."),
                                    ("2. Persetujuan Dokumen & Undangan Rapat", "Setujui antrean dokumen berjenjang di Tata Kelola dan konfirmasi kehadiran rapat (RSVP) lewat ikon Lonceng di header."),
                                    ("3. Mode Presentasi & Privasi 1-Klik", "Gunakan tombol Mode Privasi (ikon mata di header) agar nama pasien & No. RM otomatis tersamar saat paparan rapat."),
                                ],
                            )
                        } else {
                            (
                                "Peran PIC Unit / Validator",
                                [
                                    ("1. Isi Logbook & Validasi Sebelum Tanggal 5", "Masukkan capaian indikator unit, gunakan Tempel dari eMesys pada Import Center/Clinical Pathway, lalu submit validasi bulanan."),
                                    ("2. Pantau Pengumuman & Undangan Rapat", "Klik ikon Lonceng di header untuk membaca pengumuman resmi, klik RSVP undangan rapat (Hadir/Diwakilkan/Berhalangan), dan chat langsung dengan Sekretariat."),
                                    ("3. Gunakan NARA AI & Mode Privasi", "Tanyakan regulasi SPO/SK atau analisis mutu di NARA AI (PHI otomatis disamarkan) dan selalu tutup sesi setelah selesai."),
                                ],
                            )
                        };
                        view! {
                            <span class="chip info" style="margin-bottom:10px">{badge}</span>
                            <div class="w3-stack">
                                {steps.into_iter().map(|(title, desc)| view! {
                                    <article class="pe-sub-card">
                                        <strong>{title}</strong>
                                        <p class="hint" style="margin:0">{desc}</p>
                                    </article>
                                }).collect_view()}
                            </div>
                        }
                    }}
                    <div class="w3-action-row" style="margin-top:14px">
                        <button type="button" class="btn primary" on:click=finish>"Mengerti & Mulai Bekerja"</button>
                    </div>
                </div>
            </div>
        </Show>
    }
}
