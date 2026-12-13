//! Native session transport. No token persistence, no fixture fallback.
//! Staff authentication requires an explicitly approved dedicated same-origin host.
use aureka_engine::native_session::{
    CHANGE_PASSWORD_PATH, LOGIN_PATH, LOGOUT_PATH, Login, SESSION_PATH, Session,
};
use gloo_net::http::Request;
use leptos::{prelude::*, task::spawn_local};
use serde_json::{Value, json};
use std::time::Duration;
use web_sys::{
    AbortController, AbortSignal, RequestCache, RequestCredentials, RequestMode, RequestRedirect,
};

const AUTH_REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
const FIREBASE_PORTAL_URL: &str =
    "https://aureka-rsudssma-staff.feri-prasetio.workers.dev/staff-login";

fn firebase_portal_available() -> bool {
    option_env!("AUREKA_PUBLIC_STAFF_PORTAL_AVAILABLE") == Some("1")
        && web_sys::window()
            .and_then(|window| window.location().origin().ok())
            .is_some_and(|origin| origin == "https://feriprasetio.github.io")
}

fn api_origin() -> Option<&'static str> {
    let window = web_sys::window()?;
    let origin = window.location().origin().ok()?;
    aureka_engine::native_session::same_origin_transport(
        &origin,
        crate::staging_session::local_origin(),
    )
    .then_some("")
}

pub fn configured() -> bool {
    api_origin().is_some()
}

async fn call(
    path: &'static str,
    body: Option<Value>,
    token: Option<&str>,
) -> Result<Value, &'static str> {
    let origin = api_origin().ok_or("Layanan masuk tidak tersedia pada alamat ini.")?;
    let controller = AbortController::new().map_err(|_| "API tidak tersedia.")?;
    let signal = controller.signal();
    let timer = leptos::leptos_dom::helpers::set_timeout_with_handle(
        move || controller.abort(),
        AUTH_REQUEST_TIMEOUT,
    )
    .map_err(|_| "API tidak tersedia.")?;
    let result = send(origin, path, body, token, &signal).await;
    timer.clear();
    if signal.aborted() {
        return Err("Waktu permintaan habis.");
    }
    result
}

async fn send(
    origin: &str,
    path: &'static str,
    body: Option<Value>,
    token: Option<&str>,
    signal: &AbortSignal,
) -> Result<Value, &'static str> {
    let url = format!("{origin}{path}");
    let mut request = if path == SESSION_PATH {
        Request::get(&url)
    } else {
        Request::post(&url)
    }
    .abort_signal(Some(signal))
    .cache(RequestCache::NoStore)
    .credentials(RequestCredentials::Omit)
    .mode(RequestMode::SameOrigin)
    .redirect(RequestRedirect::Error)
    .header("Accept", "application/json");
    if let Some(token) = token {
        request = request.header("Authorization", &format!("Bearer {token}"));
    }
    let response = match body {
        Some(value) => {
            request
                .json(&value)
                .map_err(|_| "Permintaan tidak valid.")?
                .send()
                .await
        }
        None => request.send().await,
    }
    .map_err(|_| "API tidak tersedia.")?;
    if !response.ok() {
        return Err(match response.status() {
            401 | 403 => "Kredensial atau sesi tidak valid.",
            429 => "Batas percobaan tercapai.",
            400 => "Permintaan tidak valid.",
            503 => "Layanan autentikasi belum tersedia. Hubungi Super Admin.",
            _ => "API tidak tersedia.",
        });
    }
    let raw = response.text().await.map_err(|_| "Respons tidak valid.")?;
    if raw.len() > 16_384 {
        return Err("Respons tidak valid.");
    }
    serde_json::from_str(&raw)
        .map_err(|_| "Respons API tidak valid. Layanan autentikasi mungkin belum terhubung.")
}

pub fn production_origin() -> bool {
    web_sys::window()
        .and_then(|window| window.location().origin().ok())
        .is_some_and(|origin| aureka_engine::native_session::staff_origin(&origin))
}

fn navigate(hash: &str) {
    if let Some(window) = web_sys::window() {
        let _ = window.location().set_hash(hash);
    }
}

fn sign_out(
    login: RwSignal<Option<Login>>,
    account_name: RwSignal<String>,
    notice: RwSignal<String>,
    busy: RwSignal<bool>,
) {
    if busy.get_untracked() {
        return;
    }
    let Some(current) = login.get_untracked() else {
        return;
    };
    login.set(None);
    account_name.set(String::new());
    busy.set(true);
    navigate("#native-session");
    spawn_local(async move {
        let result = call(LOGOUT_PATH, None, Some(&current.access_token)).await;
        notice.set(if result.is_ok_and(|v| v["signed_out"] == true) {
            "Sesi server diakhiri.".into()
        } else {
            "Sesi lokal dihapus; pencabutan server belum terkonfirmasi.".into()
        });
        busy.set(false);
    });
}

#[component]
pub fn HeaderAccount(
    login: RwSignal<Option<Login>>,
    account_name: RwSignal<String>,
    notice: RwSignal<String>,
    busy: RwSignal<bool>,
) -> impl IntoView {
    let entry_href = if !configured() && firebase_portal_available() {
        FIREBASE_PORTAL_URL
    } else if !configured()
        && web_sys::window()
            .and_then(|window| window.location().origin().ok())
            .is_some_and(|origin| origin == "https://feriprasetio.github.io")
    {
        "./login-review.html"
    } else {
        "#native-session"
    };
    view! {
        <div id="header-account" class="header-account">
            {move || match login.with(|v| v.as_ref().map(|item| item.session.clone())) {
                None => view! {
                    <a class="entry-primary" href=entry_href rel="noreferrer">"Masuk ke AUREKA"</a>
                }.into_any(),
                Some(session) => view! {
                    <details class="account-menu">
                        <summary aria-label="Buka menu akun">
                            <span class="account-avatar" aria-hidden="true">"A"</span>
                            <span class="account-identity"><strong>{move || account_name.get()}</strong><small>{session.role_code}</small></span>
                        </summary>
                        <div class="account-menu-panel">
                            <strong>"Akun AUREKA"</strong>
                            <p>{if session.must_change_password { "Wajib mengganti kata sandi." } else { "Sesi terverifikasi." }}</p>
                            {(!session.must_change_password).then(|| view! { <a href="#/pengaturan/profile">"Profil dan pengaturan akun"</a> })}
                            <a href="#native-session">"Keamanan dan sesi"</a>
                            <button type="button" class="secondary" disabled=move || busy.get() on:click=move |_| sign_out(login, account_name, notice, busy)>"Keluar dari AUREKA"</button>
                        </div>
                    </details>
                }.into_any(),
            }}
        </div>
    }
}

#[component]
pub fn NativeSessionPanel(
    login: RwSignal<Option<Login>>,
    account_name: RwSignal<String>,
    notice: RwSignal<String>,
    busy: RwSignal<bool>,
) -> impl IntoView {
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let next_password = RwSignal::new(String::new());
    let show_password = RwSignal::new(false);
    let enabled = configured();
    let managed_email = production_origin()
        && option_env!("AUREKA_NEON_AUTH_URL").is_some_and(|url| !url.is_empty());
    view! {
        <section id="native-session" class="portal workspace-form native-auth-card" aria-labelledby="staff-login-title">
            <div class="staff-login-identity">
                <p class="eyebrow">"RSUD Sultan Syarif Mohamad Alkadrie"</p>
                <h2>"AUREKA"</h2>
                <p>"Hospital Quality Intelligence"</p>
                <p>"Ruang kerja staf untuk mutu pelayanan dan keselamatan pasien."</p>
            </div>
            <div class="staff-login-content">
            <h1 id="staff-login-title">{move || if login.with(|v| v.is_some()) { "Akun dan keamanan" } else { "Masuk ke AUREKA" }}</h1>
            {move || (managed_email && login.with(|v| v.is_none())).then(|| view! {
                <section id="managed-session" aria-labelledby="managed-session-title">
                    <h2 id="managed-session-title">"Masuk dengan email"</h2>
                    <aureka-managed-auth></aureka-managed-auth>
                </section>
            })}
            {enabled.then(|| view! { <p class="hint">"Gunakan username akun terdaftar untuk membuka workspace."</p> })}
            {(!enabled).then(|| view! {
                <div class="entry-unavailable" role="status">
                    <strong>"Portal masuk staf"</strong>
                    {if firebase_portal_available() {
                        view! {
                            <p>"Masuk melalui akun AUREKA yang telah disetujui."</p>
                            <a id="official-staff-login" class="entry-primary" href=FIREBASE_PORTAL_URL rel="noreferrer">"Masuk / Daftar akun"</a>
                        }.into_any()
                    } else {
                        view! {
                            <p id="staff-portal-unavailable">"Layanan login produksi belum tersedia melalui halaman ini. Pratinjau tidak menerima kredensial; uji akun Supabase terpisah tidak memberikan akses staf."</p>
                            {web_sys::window()
                                .and_then(|window| window.location().origin().ok())
                                .is_some_and(|origin| origin == "https://feriprasetio.github.io")
                                .then(|| view! {
                                    <div>
                                        <a id="login-visual-review" class="entry-secondary" href="./login-review.html">"Lihat tampilan form login"</a>
                                        <a id="supabase-login-entry" class="entry-secondary" href="./supabase-login.html" rel="noreferrer">"Uji masuk Supabase (bukan sesi staf)"</a>
                                    </div>
                                })}
                        }.into_any()
                    }}
                </div>
            })}
            {enabled.then(|| view! {
            <form hidden=move || login.with(|v| v.is_some()) on:submit=move |event| {
                event.prevent_default();
                if !enabled || busy.get_untracked() { return; }
                let user = username.get_untracked().trim().to_ascii_lowercase();
                let secret = password.get_untracked();
                password.set(String::new());
                show_password.set(false);
                if user.is_empty() || secret.is_empty() || secret.len() > 72 {
                    notice.set("Kredensial tidak valid.".into());
                    return;
                }
                busy.set(true);
                spawn_local(async move {
                    let result = call(LOGIN_PATH, Some(json!({"username":user,"password":secret})), None).await
                        .and_then(|v| serde_json::from_value::<Login>(v).map_err(|_| "Respons sesi tidak valid."))
                        .and_then(|v| if v.valid() { Ok(v) } else { Err("Respons sesi tidak valid.") });
                    if username.try_get_untracked().is_none() {
                        busy.set(false);
                        if let Ok(value) = result {
                            let _ = call(LOGOUT_PATH, None, Some(&value.access_token)).await;
                        }
                        return;
                    }
                    busy.set(false);
                    match result {
                        Ok(value) => {
                            let token = value.access_token.clone();
                            let expires = value.expires_in;
                            let rotate = value.session.must_change_password;
                            account_name.set(user);
                            login.set(Some(value));
                            notice.set("Sesi terverifikasi.".into());
                            leptos::leptos_dom::helpers::set_timeout(move || {
                                if login.try_get_untracked().flatten().is_some_and(|v| v.access_token == token) {
                                    login.set(None);
                                    account_name.set(String::new());
                                    notice.set("Sesi berakhir. Silakan masuk kembali.".into());
                                }
                            }, std::time::Duration::from_secs(u64::from(expires)));
                            // Preserve a requested workspace deep link after authentication.
                            // Forced rotation still takes precedence; never navigate to an external URL.
                            let requested = web_sys::window()
                                .and_then(|window| window.location().hash().ok())
                                .filter(|hash| {
                                    crate::workspace_navigation::current_workspace(hash).is_some()
                                });
                            let target = if rotate {
                                "#native-session"
                            } else {
                                requested.as_deref().unwrap_or("#/dashboard")
                            };
                            navigate(target);
                        }
                        Err(error) => { login.set(None); account_name.set(String::new()); notice.set(error.into()); }
                    }
                });
            }>
                <label>"Username"<input id="native-user" disabled=move || !enabled || busy.get() autocomplete="username" maxlength="30" required=true prop:value=move || username.get() on:input=move |ev| username.set(event_target_value(&ev))/></label>
                <label>"Kata sandi"<input id="native-password" disabled=move || !enabled || busy.get() type=move || if show_password.get() { "text" } else { "password" } autocomplete="current-password" maxlength="72" required=true prop:value=move || password.get() on:input=move |ev| password.set(event_target_value(&ev))/></label>
                <button type="button" class="secondary" aria-pressed=move || show_password.get().to_string() disabled=move || !enabled || busy.get() on:click=move |_| show_password.update(|v| *v = !*v)>{move || if show_password.get() { "Sembunyikan kata sandi" } else { "Tampilkan kata sandi" }}</button>
                <button id="native-login" type="submit" disabled=move || !enabled || busy.get()>{move || if busy.get() { "Memproses…" } else { "Masuk" }}</button>
                <p class="hint">"Lupa kata sandi? Hubungi Super Admin atau Komite PMKP untuk pemulihan akun."</p>
            </form>
            })}
            {move || login.with(|v| v.as_ref().map(|l| l.session.clone())).map(|session| view! {
                <div id="native-active">
                    <p>{format!("Peran: {}", session.role_code)}</p>
                    <p>{session.primary_room_id.map_or_else(|| "Unit belum ditetapkan".into(), |id| format!("Unit: {id}"))}</p>
                    <p>{if session.must_change_password { "Wajib mengganti kata sandi." } else { "Sesi aktif; izin modul tetap diperiksa server." }}</p>
                    <button id="native-refresh" type="button" disabled=move || busy.get() on:click=move |_| {
                        if busy.get_untracked() { return; }
                        let Some(current) = login.get_untracked() else { return; };
                        busy.set(true);
                        spawn_local(async move {
                            let result = call(SESSION_PATH, None, Some(&current.access_token)).await
                                .and_then(|v| serde_json::from_value::<Session>(v).map_err(|_| "Respons sesi tidak valid."));
                            if !login.with_untracked(|v| v.as_ref().is_some_and(|item| item.access_token == current.access_token)) { busy.set(false); return; }
                            match result {
                                Ok(session) if session.valid() && session.user_id == current.session.user_id => {
                                    login.set(Some(Login { session, ..current }));
                                    notice.set("Sesi diperbarui.".into());
                                }
                                _ => { login.set(None); account_name.set(String::new()); notice.set("Sesi tidak dapat diverifikasi.".into()); }
                            }
                            busy.set(false);
                        });
                    }>"Periksa sesi"</button>
                    <label>"Kata sandi saat ini"<input id="native-current" type="password" autocomplete="current-password" prop:value=move || password.get() on:input=move |ev| password.set(event_target_value(&ev))/></label>
                    <label>"Kata sandi baru"<input id="native-next" type="password" autocomplete="new-password" prop:value=move || next_password.get() on:input=move |ev| next_password.set(event_target_value(&ev))/></label>
                    <button id="native-change" type="button" disabled=move || busy.get() on:click=move |_| {
                        if busy.get_untracked() { return; }
                        let Some(current) = login.get_untracked() else { return; };
                        let old = password.get_untracked();
                        let new = next_password.get_untracked();
                        password.set(String::new());
                        next_password.set(String::new());
                        if old.is_empty() || new.len() < 12 || old.len() > 72 || new.len() > 72 {
                            notice.set("Gunakan kata sandi baru minimal 12 karakter.".into());
                            return;
                        }
                        busy.set(true);
                        spawn_local(async move {
                            let result = call(CHANGE_PASSWORD_PATH, Some(json!({"current_password":old,"new_password":new})), Some(&current.access_token)).await;
                            login.set(None);
                            account_name.set(String::new());
                            notice.set(if result.is_ok_and(|v| v["changed"] == true && v["reauthenticate"] == true) { "Kata sandi diperbarui; masuk kembali." } else { "Perubahan tidak terkonfirmasi; masuk kembali." }.into());
                            busy.set(false);
                            navigate("#native-session");
                        });
                    }>"Ganti kata sandi"</button>
                    {(!session.must_change_password).then(|| view! { <a class="entry-primary" href="#/dashboard">"Buka workspace"</a> })}
                    <button id="native-logout" type="button" disabled=move || busy.get() on:click=move |_| sign_out(login, account_name, notice, busy)>"Keluar"</button>
                </div>
            })}
            <p role="status">{move || notice.get()}</p>
            <details class="staff-login-help">
                <summary>"Bantuan akses"</summary>
                {(!managed_email).then(|| view! { <p class="hint" id="email-login-status">"Layanan login email dan pemulihan melalui email belum tersedia pada versi ini."</p> })}
                <p class="hint" id="staff-enrollment-status">"Registrasi akun unit belum terhubung ke layanan aktivasi. Hubungi Komite PMKP."</p>
            </details>
            <a class="staff-login-back" href="#landing">"Kembali ke beranda publik"</a>
            </div>
        </section>
    }
}
