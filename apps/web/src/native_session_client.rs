//! Native session transport. No token persistence, no fixture fallback.
//! Staff authentication requires an explicitly approved dedicated same-origin host.
use aureka_engine::native_session::{
    CHANGE_PASSWORD_PATH, LOGIN_PATH, LOGOUT_PATH, Login, MANAGED_ACTIVE_PATH, MANAGED_LOGOUT_PATH,
    SESSION_PATH, Session,
};
use gloo_net::http::Request;
use leptos::{prelude::*, task::spawn_local};
use serde_json::{Value, json};
use std::time::Duration;
use web_sys::{
    AbortController, AbortSignal, RequestCache, RequestCredentials, RequestMode, RequestRedirect,
};

const NETWORK_ERROR: &str = "Layanan masuk tidak dapat dijangkau. Periksa koneksi Anda.";
const TIMEOUT: &str = "Waktu permintaan habis.";
const UNAVAILABLE: &str = "Layanan autentikasi belum tersedia. Hubungi Super Admin.";
const LIMITED: &str = "Batas percobaan tercapai.";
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
    let origin = if matches!(path, MANAGED_ACTIVE_PATH | MANAGED_LOGOUT_PATH) {
        managed_google_api()
    } else {
        api_origin()
    }
    .ok_or("Layanan masuk tidak tersedia pada alamat ini.")?;
    let controller = AbortController::new().map_err(|_| NETWORK_ERROR)?;
    let signal = controller.signal();
    let timer = leptos::leptos_dom::helpers::set_timeout_with_handle(
        move || controller.abort(),
        AUTH_REQUEST_TIMEOUT,
    )
    .map_err(|_| NETWORK_ERROR)?;
    let result = send(origin, path, body, token, &signal).await;
    timer.clear();
    if signal.aborted() {
        return Err(TIMEOUT);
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
    let mut request = if matches!(path, SESSION_PATH | MANAGED_ACTIVE_PATH) {
        Request::get(&url)
    } else {
        Request::post(&url)
    }
    .abort_signal(Some(signal))
    .cache(RequestCache::NoStore)
    .credentials(RequestCredentials::Omit)
    .mode(if origin.is_empty() {
        RequestMode::SameOrigin
    } else {
        RequestMode::Cors
    })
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
    .map_err(|_| NETWORK_ERROR)?;
    if !response.ok() {
        return Err(match response.status() {
            401 | 403 => "Kredensial atau sesi tidak valid.",
            429 => LIMITED,
            400 => "Permintaan tidak valid.",
            503 => UNAVAILABLE,
            500..=599 => NETWORK_ERROR,
            _ => "Respons tidak valid.",
        });
    }
    let raw = response.text().await.map_err(|_| "Respons tidak valid.")?;
    if raw.len() > 16_384 {
        return Err("Respons tidak valid.");
    }
    serde_json::from_str(&raw).map_err(|_| "Sesi belum dapat diverifikasi. Silakan coba lagi.")
}

const PAGES_ORIGIN: &str = "https://aureka-rsudssma.pages.dev";
const GITHUB_ORIGIN: &str = "https://feriprasetio.github.io";
const GITHUB_API_ORIGIN: &str = "https://aureka-github-auth.feri-prasetio.workers.dev";

pub(crate) fn github_release_location() -> bool {
    web_sys::window().is_some_and(|window| {
        let location = window.location();
        location.origin().ok().as_deref() == Some(GITHUB_ORIGIN)
            && location.pathname().ok().is_some_and(|path| {
                matches!(
                    path.as_str(),
                    "/aureka-rsudssma/" | "/aureka-rsudssma/index.html"
                )
            })
    })
}

fn pages_origin() -> bool {
    web_sys::window()
        .and_then(|window| window.location().origin().ok())
        .is_some_and(|origin| origin == PAGES_ORIGIN)
}

fn google_release_configured() -> bool {
    let expected = if github_release_location() {
        GITHUB_API_ORIGIN
    } else if pages_origin() {
        PAGES_ORIGIN
    } else {
        return false;
    };
    let provider_configured = match option_env!("AUREKA_AUTH_PROVIDER") {
        Some("supabase") => true,
        None | Some("neon") => {
            option_env!("AUREKA_NEON_AUTH_URL").is_some_and(|url| !url.is_empty())
        }
        _ => false,
    };
    option_env!("AUREKA_API_ORIGIN") == Some(expected) && provider_configured
}

pub(crate) fn managed_google_api() -> Option<&'static str> {
    if !google_release_configured() {
        return None;
    }
    if pages_origin() {
        Some("")
    } else if github_release_location() {
        Some(GITHUB_API_ORIGIN)
    } else {
        None
    }
}

pub fn managed_google_configured() -> bool {
    managed_google_api().is_some()
}

// Both published release hosts require an application session. Unconfigured
// GitHub-shaped artifacts are used only by the isolated browser fixture CI.
pub fn production_origin() -> bool {
    pages_origin()
        || (google_release_configured() && github_release_location())
        || web_sys::window()
            .and_then(|window| window.location().origin().ok())
            .is_some_and(|origin| aureka_engine::native_session::staff_origin(&origin))
}

fn navigate(hash: &str) {
    if let Some(window) = web_sys::window() {
        let _ = window.location().set_hash(hash);
    }
}

fn notify_signout() {
    if let Some(window) = web_sys::window()
        && let Ok(event) = web_sys::Event::new("aureka-managed-signout")
    {
        let _ = window.dispatch_event(&event);
    }
}

// A positive acknowledgement is sent only after server readback. The panel
// may use the remaining time to resume on reload, never to authorize access.
fn acknowledge(event: &web_sys::Event, accepted: bool) {
    use leptos::wasm_bindgen::JsCast;
    if let Ok(callback) = js_sys::Reflect::get(event.as_ref(), &"acknowledge".into())
        && let Some(callback) = callback.dyn_ref::<js_sys::Function>()
    {
        let _ = callback.call1(&event.clone().into(), &accepted.into());
    }
}

pub fn install_managed_session_listener(
    login: RwSignal<Option<Login>>,
    account_name: RwSignal<String>,
    notice: RwSignal<String>,
    busy: RwSignal<bool>,
) {
    if !managed_google_configured() {
        return;
    }
    let listener = window_event_listener_untyped("aureka-managed-session", move |event| {
        if busy.get_untracked() {
            acknowledge(&event, false);
            return;
        }
        let previous = login.get_untracked();
        let Some(raw) = js_sys::Reflect::get(event.as_ref(), &"detail".into())
            .ok()
            .and_then(|value| value.as_string())
            .filter(|value| value.len() <= 16_384)
        else {
            return;
        };
        let Ok(value) = serde_json::from_str::<Login>(&raw) else {
            return;
        };
        if !value.valid() || value.expires_in > 300 || value.session.must_change_password {
            acknowledge(&event, false);
            return;
        }
        let resume = js_sys::Reflect::get(event.as_ref(), &"resume".into())
            .ok()
            .and_then(|flag| flag.as_bool())
            .unwrap_or(false);
        if previous.as_ref().is_some_and(|current| {
            resume
                || current.session.user_id != value.session.user_id
                || current.access_token == value.access_token
        }) {
            acknowledge(&event, false);
            return;
        }
        let deadline = js_sys::Date::now() + f64::from(value.expires_in.saturating_sub(5)) * 1_000.;
        busy.set(true);
        spawn_local(async move {
            let mut readback = call(MANAGED_ACTIVE_PATH, None, Some(&value.access_token)).await;
            // A mobile network change can interrupt the first readback. Retry
            // only this idempotent GET, never credentials, denial or throttling.
            if resume
                && matches!(readback, Err(NETWORK_ERROR | TIMEOUT | UNAVAILABLE))
                && js_sys::Date::now() < deadline
            {
                readback = call(MANAGED_ACTIVE_PATH, None, Some(&value.access_token)).await;
            }
            let result = readback.and_then(|profile| {
                serde_json::from_value::<Session>(profile).map_err(|_| "Respons sesi tidak valid.")
            });
            busy.set(false);
            let unchanged = login.with_untracked(|current| {
                current.as_ref().map(|item| &item.access_token)
                    == previous.as_ref().map(|item| &item.access_token)
            });
            if !unchanged {
                acknowledge(&event, false);
                let _ = call(MANAGED_LOGOUT_PATH, None, Some(&value.access_token)).await;
                return;
            }
            match result {
                Ok(session)
                    if session.valid()
                        && session.user_id == value.session.user_id
                        && !session.must_change_password =>
                {
                    let token = value.access_token.clone();
                    let remaining = (deadline - js_sys::Date::now())
                        .min(f64::from(value.expires_in.saturating_sub(5)) * 1_000.)
                        as u64;
                    if remaining == 0 {
                        acknowledge(&event, false);
                        notice.set("Sesi berakhir. Silakan masuk kembali.".into());
                        let _ = call(MANAGED_LOGOUT_PATH, None, Some(&token)).await;
                        return;
                    }
                    account_name.set(session.role_code.clone());
                    login.set(Some(Login { session, ..value }));
                    acknowledge(&event, true);
                    notice.set("Sesi AUREKA terverifikasi.".into());
                    // Refresh only the matching, still-active token. Do not navigate away
                    // from the user's current workspace on successful rotation.
                    if remaining > 45_000 && option_env!("AUREKA_AUTH_PROVIDER") != Some("supabase")
                    {
                        let renewal_token = token.clone();
                        leptos::leptos_dom::helpers::set_timeout(
                            move || {
                                if login
                                    .try_get_untracked()
                                    .flatten()
                                    .is_some_and(|item| item.access_token == renewal_token)
                                    && let Some(window) = web_sys::window()
                                    && let Ok(event) = web_sys::Event::new("aureka-managed-renew")
                                {
                                    let _ = window.dispatch_event(&event);
                                }
                            },
                            Duration::from_millis(remaining - 45_000),
                        );
                    }
                    leptos::leptos_dom::helpers::set_timeout(
                        move || {
                            if login
                                .try_get_untracked()
                                .flatten()
                                .is_some_and(|item| item.access_token == token)
                            {
                                notify_signout();
                                login.set(None);
                                account_name.set(String::new());
                                notice.set("Sesi berakhir. Silakan masuk kembali.".into());
                                navigate("#native-session");
                            }
                        },
                        Duration::from_millis(remaining),
                    );
                    if let Some(old) = previous {
                        let _ = call(MANAGED_LOGOUT_PATH, None, Some(&old.access_token)).await;
                    } else if !resume {
                        navigate("#/dashboard");
                    }
                }
                _ => {
                    acknowledge(&event, false);
                    let _ = call(MANAGED_LOGOUT_PATH, None, Some(&value.access_token)).await;
                    notice.set(
                        "Sesi aplikasi belum dapat diverifikasi. Silakan coba masuk kembali."
                            .into(),
                    );
                }
            }
        });
    });
    on_cleanup(move || listener.remove());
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
    let managed = managed_google_configured();
    if managed {
        notify_signout();
    }
    login.set(None);
    account_name.set(String::new());
    busy.set(true);
    navigate("#native-session");
    spawn_local(async move {
        let path = if managed {
            MANAGED_LOGOUT_PATH
        } else {
            LOGOUT_PATH
        };
        let result = call(path, None, Some(&current.access_token)).await;
        notice.set(if result.is_ok_and(|v| v["signed_out"] == true) {
            "Anda telah keluar.".into()
        } else {
            "Sesi lokal dihapus; pencabutan server belum terkonfirmasi.".into()
        });
        busy.set(false);
    });
}

fn refresh_session(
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
    busy.set(true);
    spawn_local(async move {
        let path = if managed_google_configured() {
            MANAGED_ACTIVE_PATH
        } else {
            SESSION_PATH
        };
        let result = call(path, None, Some(&current.access_token))
            .await
            .and_then(|v| {
                serde_json::from_value::<Session>(v).map_err(|_| "Respons sesi tidak valid.")
            });
        if !login.with_untracked(|v| {
            v.as_ref()
                .is_some_and(|item| item.access_token == current.access_token)
        }) {
            busy.set(false);
            return;
        }
        match result {
            Ok(session) if session.valid() && session.user_id == current.session.user_id => {
                if managed_google_configured() {
                    account_name.set(session.role_code.clone());
                }
                let rotate = session.must_change_password;
                login.set(Some(Login { session, ..current }));
                notice.set("Sesi diperbarui.".into());
                if rotate {
                    navigate("#native-session");
                }
            }
            Err(NETWORK_ERROR | TIMEOUT | UNAVAILABLE | LIMITED) => {
                // Keep the original expiry timer. A failed network request grants
                // no new time and does not count as a server revocation.
                notice.set("Pemeriksaan tertunda. Periksa jaringan lalu coba lagi.".into());
            }
            _ => {
                if managed_google_configured() {
                    notify_signout();
                }
                login.set(None);
                account_name.set(String::new());
                notice.set("Sesi tidak dapat diverifikasi.".into());
                navigate("#native-session");
            }
        }
        busy.set(false);
    });
}

/// Uses the existing verified application session only; never exposes bearer
/// tokens or treats the role label as permission to access other records.
#[component]
pub fn VerifiedAccountWorkspace(
    login: RwSignal<Option<Login>>,
    account_name: RwSignal<String>,
    notice: RwSignal<String>,
    busy: RwSignal<bool>,
    security: bool,
) -> impl IntoView {
    view! {
        <section id="verified-account-workspace" class="portal workspace-form" aria-labelledby="verified-account-title">
            <h2 id="verified-account-title">{if security { "Keamanan sesi" } else { "Profil akun aktif" }}</h2>
            {move || login.with(|v| v.as_ref().map(|item| item.session.clone())).map(|session| view! {
                <div class="table-scroll staff-table" tabindex="0" role="region" aria-label="Rincian sesi">
                    <table class="portal-table" aria-label="Rincian sesi">
                        <thead><tr><th scope="col">"Atribut"</th><th scope="col">"Akun aktif"</th></tr></thead>
                        <tbody>
                    <tr><th scope="row">"Status sesi"</th><td id="verified-session-status">{if session.must_change_password { "Wajib mengganti kata sandi" } else { "Terverifikasi" }}</td></tr>
                    <tr><th scope="row">"Peran akun"</th><td id="verified-account-role">{session.role_code}</td></tr>
                    <tr><th scope="row">"Unit utama"</th><td id="verified-account-unit">{session.primary_room_id.map_or_else(|| "Belum ditetapkan".into(), |id| format!("Unit {id}"))}</td></tr>
                        </tbody>
                    </table>
                </div>
                <p class="hint">"Hubungi administrator untuk memperbarui profil atau unit Anda."</p>
                <div class="actions">
                    <button id="verified-account-refresh" type="button" disabled=move || busy.get() on:click=move |_| refresh_session(login, account_name, notice, busy)>"Periksa ulang sesi"</button>
                    <a href="#native-session">"Kelola keamanan akun"</a>
                    <button type="button" class="secondary" disabled=move || busy.get() on:click=move |_| sign_out(login, account_name, notice, busy)>"Keluar dari AUREKA"</button>
                </div>
            })}
            <p role="status">{move || notice.get()}</p>
        </section>
    }
}

#[component]
pub fn HeaderAccount(
    login: RwSignal<Option<Login>>,
    account_name: RwSignal<String>,
    notice: RwSignal<String>,
    busy: RwSignal<bool>,
) -> impl IntoView {
    let entry_href = if !managed_google_configured() && !configured() && firebase_portal_available()
    {
        FIREBASE_PORTAL_URL
    } else {
        "#native-session"
    };
    view! {
        <div id="header-account" class="header-account">
            {move || match login.with(|v| v.as_ref().map(|item| item.session.clone())) {
                None => view! {
                    <a class="entry-primary" href=entry_href rel="noreferrer">"Masuk ke AUREKA"</a>
                }.into_any(),
                Some(session) => {
                    let role=session.role_code.clone();
                    view! {
                    <details class="account-menu">
                        <summary aria-label="Buka menu akun">
                            <span class="account-avatar" aria-hidden="true">"A"</span>
                            <span class="account-identity"><strong>{move || account_name.get()}</strong><small hidden=move || account_name.get() == role>{session.role_code}</small></span>
                        </summary>
                        <div class="account-menu-panel">
                            <strong>"Akun AUREKA"</strong>
                            <p>{if session.must_change_password { "Wajib mengganti kata sandi." } else { "Sesi terverifikasi." }}</p>
                            {(!session.must_change_password).then(|| view! { <a href="#/pengaturan/profile">"Profil dan pengaturan akun"</a> })}
                            <a href="#native-session">"Keamanan dan sesi"</a>
                            <button type="button" class="secondary" disabled=move || busy.get() on:click=move |_| sign_out(login, account_name, notice, busy)>"Keluar dari AUREKA"</button>
                        </div>
                    </details>
                }.into_any() },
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
    let managed_google = managed_google_configured();
    view! {
        <section id="native-session" class="portal workspace-form native-auth-card gw-shell gw-auth-shell" aria-labelledby="staff-login-title">
            <div class="gw-brand-canvas staff-login-identity">
                <div class="gw-aurora" aria-hidden="true">
                    <div class="gw-orb gw-orb-1"></div>
                    <div class="gw-orb gw-orb-2"></div>
                    <div class="gw-orb gw-orb-3"></div>
                </div>
                <div class="gw-corak-layer" aria-hidden="true"></div>
                <div class="gw-ring" aria-hidden="true"></div>
                <div class="gw-brand-top">
                    <div class="gw-brand-lockup">
                        <div class="gw-logo-badge" aria-hidden="true">
                            <crate::branding::BrandLogo variant="symbol"/>
                        </div>
                        <div class="gw-wordmark">
                            <strong>"AUREKA"</strong>
                            <span>"Hospital Quality Intelligence"</span>
                        </div>
                    </div>
                </div>
                <div class="gw-brand-hero">
                    <p class="gw-eyebrow">"RSUD Sultan Syarif Mohamad Alkadrie"</p>
                    <p class="gw-headline gw-headline-compact">"Ruang kerja staf untuk mutu pelayanan & keselamatan pasien."</p>
                    <p class="gw-subcopy">"Akses berbasis peran dan unit kerja dengan sesi terenkripsi tanpa penyimpanan token di browser."</p>
                </div>
                <div class="gw-brand-bottom">
                    <span>"Kota Pontianak · Kalimantan Barat"</span>
                    <span class="gw-security-tag">
                        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>
                            <path d="m9 12 2 2 4-4"/>
                        </svg>
                        "Akses Terverifikasi"
                    </span>
                </div>
            </div>
            <div class="gw-access-panel staff-login-content">
            <div class="gw-access-card">
            <h1 id="staff-login-title">{move || if login.with(|v| v.is_some()) { "Akun dan keamanan" } else { "Masuk ke AUREKA" }}</h1>
            {move || (managed_google && login.with(|v| v.is_none())).then(|| view! {
                <section id="managed-session" aria-labelledby="staff-login-title">
                    <aureka-managed-auth></aureka-managed-auth>
                </section>
            })}
            {enabled.then(|| view! { <p class="hint">"Gunakan username akun terdaftar untuk membuka workspace."</p> })}
            {(!enabled && !managed_google).then(|| view! {
                <div class="entry-unavailable" role="status">
                    <strong>"Portal masuk staf"</strong>
                    {if firebase_portal_available() {
                        view! {
                            <p>"Masuk melalui akun AUREKA yang telah disetujui."</p>
                            <a id="official-staff-login" class="entry-primary" href=FIREBASE_PORTAL_URL rel="noreferrer">"Masuk / Daftar akun"</a>
                        }.into_any()
                    } else {
                        view! {
                            <p id="staff-portal-unavailable">"Layanan login produksi belum tersedia melalui halaman ini. Jangan memasukkan kredensial pada situs informasi publik."</p>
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
                    <p>{if session.must_change_password { "Wajib mengganti kata sandi." } else { "Sesi aktif." }}</p>
                    <button id="native-refresh" type="button" disabled=move || busy.get() on:click=move |_| {
                        refresh_session(login, account_name, notice, busy);
                    }>"Periksa sesi"</button>
                    {(!managed_google).then(|| view! {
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
                    })}
                    {(!session.must_change_password).then(|| view! { <a class="entry-primary" href="#/dashboard">"Buka workspace"</a> })}
                    <button id="native-logout" type="button" disabled=move || busy.get() on:click=move |_| sign_out(login, account_name, notice, busy)>"Keluar"</button>
                </div>
            })}
            <p role="status">{move || notice.get()}</p>
            <details class="staff-login-help">
                <summary>"Bantuan akses"</summary>
                {(!managed_google).then(|| view! { <p class="hint" id="email-login-status">"Layanan login Google belum tersedia pada alamat ini."</p> })}
                <p class="hint" id="staff-enrollment-status">"Untuk bantuan aktivasi akun, hubungi Komite PMKP."</p>
            </details>
            <a class="staff-login-back" href="#landing">"Kembali ke beranda publik"</a>
            </div>
            </div>
        </section>
    }
}
