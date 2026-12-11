//! Native session transport. No token persistence, no fixture fallback.
//! Production requires an explicitly configured HTTPS API origin and CSP.
use aureka_engine::native_session::{
    CHANGE_PASSWORD_PATH, LOGIN_PATH, LOGOUT_PATH, Login, SESSION_PATH, Session,
};
use gloo_net::http::Request;
use leptos::{prelude::*, task::spawn_local};
use serde_json::{Value, json};
use web_sys::{RequestCredentials, RequestMode, RequestRedirect};

fn api_origin() -> Option<&'static str> {
    if crate::staging_session::local_origin() {
        return Some("");
    }
    let window = web_sys::window()?;
    if window.location().origin().ok()?.as_str() != "https://aureka-rsudssma.pages.dev" {
        return None;
    }
    let origin = option_env!("AUREKA_API_ORIGIN")?;
    let host = origin.strip_prefix("https://")?;
    if host.is_empty()
        || !host.contains('.')
        || !host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b".-".contains(&b))
    {
        return None;
    }
    Some(origin)
}

pub fn configured() -> bool {
    api_origin().is_some()
}

async fn call(
    path: &'static str,
    body: Option<Value>,
    token: Option<&str>,
) -> Result<Value, &'static str> {
    let origin = api_origin().ok_or("API production belum dikonfigurasi.")?;
    let url = format!("{origin}{path}");
    let mut request = if path == SESSION_PATH {
        Request::get(&url)
    } else {
        Request::post(&url)
    }
    .credentials(RequestCredentials::Omit)
    .mode(RequestMode::Cors)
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
            _ => "API tidak tersedia.",
        });
    }
    let raw = response.text().await.map_err(|_| "Respons tidak valid.")?;
    if raw.len() > 16_384 {
        return Err("Respons tidak valid.");
    }
    serde_json::from_str(&raw).map_err(|_| "Respons tidak valid.")
}

#[component]
pub fn NativeSessionPanel() -> impl IntoView {
    let login = RwSignal::new(None::<Login>);
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let next_password = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let message = RwSignal::new(String::new());
    let clear = move || {
        login.set(None);
        password.set(String::new());
        next_password.set(String::new());
    };
    view! {
        <section id="native-session" class="portal workspace-form">
            <h2>"Sesi native AUREKA"</h2>
            <p class="notice">"Kontrak autentikasi kandidat. Modul operasional belum diaktifkan. Tidak ada fallback ke sesi simulasi."</p>
            <div hidden=move || login.with(|v| v.is_some())>
                <label>"Username"<input id="native-user" autocomplete="username" maxlength="30" prop:value=move || username.get() on:input=move |ev| username.set(event_target_value(&ev))/></label>
                <label>"Kata sandi"<input id="native-password" type="password" autocomplete="current-password" prop:value=move || password.get() on:input=move |ev| password.set(event_target_value(&ev))/></label>
                <button id="native-login" type="button" disabled=move || busy.get() on:click=move |_| {
                    if busy.get_untracked() { return; }
                    let user = username.get_untracked().trim().to_ascii_lowercase();
                    let secret = password.get_untracked();
                    password.set(String::new());
                    if user.is_empty() || secret.is_empty() || secret.len() > 72 {
                        message.set("Kredensial tidak valid.".into());
                        return;
                    }
                    busy.set(true);
                    spawn_local(async move {
                        let result = call(LOGIN_PATH, Some(json!({"username":user,"password":secret})), None).await
                            .and_then(|value| serde_json::from_value::<Login>(value).map_err(|_| "Respons sesi tidak valid."))
                            .and_then(|value| if value.valid() { Ok(value) } else { Err("Respons sesi tidak valid.") });
                        if busy.try_get_untracked().is_none() { return; }
                        match result {
                            Ok(value) => { login.set(Some(value)); message.set("Sesi terverifikasi oleh API.".into()); }
                            Err(error) => { login.set(None); message.set(error.into()); }
                        }
                        busy.set(false);
                    });
                }>"Masuk native"</button>
            </div>
            {move || login.with(|v| v.as_ref().map(|l| l.session.clone())).map(|session| view! {
                <div id="native-active">
                    <p>{format!("Role: {}", session.role_code)}</p>
                    <p>{if session.must_change_password { "Wajib mengganti kata sandi." } else { "Sesi aktif; izin modul tetap diperiksa server." }}</p>
                    <button id="native-refresh" type="button" disabled=move || busy.get() on:click=move |_| {
                        if busy.get_untracked() { return; }
                        let Some(current) = login.get_untracked() else { return; };
                        busy.set(true);
                        spawn_local(async move {
                            let result = call(SESSION_PATH, None, Some(&current.access_token)).await
                                .and_then(|v| serde_json::from_value::<Session>(v).map_err(|_| "Respons sesi tidak valid."));
                            if busy.try_get_untracked().is_none() { return; }
                            match result {
                                Ok(session) if session.valid() && session.user_id == current.session.user_id => {
                                    login.set(Some(Login { session, ..current }));
                                    message.set("Sesi diperbarui.".into());
                                }
                                _ => { clear(); message.set("Sesi tidak dapat diverifikasi.".into()); }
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
                        if old.is_empty() || new.is_empty() || old.len() > 72 || new.len() > 72 {
                            message.set("Kata sandi tidak valid.".into());
                            return;
                        }
                        busy.set(true);
                        spawn_local(async move {
                            let result = call(CHANGE_PASSWORD_PATH, Some(json!({"current_password":old,"new_password":new})), Some(&current.access_token)).await;
                            if busy.try_get_untracked().is_none() { return; }
                            clear();
                            message.set(if result.is_ok_and(|v| v["changed"] == true && v["reauthenticate"] == true) { "Kata sandi diperbarui; masuk kembali." } else { "Perubahan tidak terkonfirmasi; masuk kembali." }.into());
                            busy.set(false);
                        });
                    }>"Ganti kata sandi"</button>
                    <button id="native-logout" type="button" disabled=move || busy.get() on:click=move |_| {
                        if busy.get_untracked() { return; }
                        let Some(current) = login.get_untracked() else { return; };
                        clear();
                        busy.set(true);
                        spawn_local(async move {
                            let result = call(LOGOUT_PATH, None, Some(&current.access_token)).await;
                            if busy.try_get_untracked().is_none() { return; }
                            message.set(if result.is_ok_and(|v| v["signed_out"] == true) { "Sesi server diakhiri." } else { "Sesi lokal dihapus; pencabutan server belum terkonfirmasi." }.into());
                            busy.set(false);
                        });
                    }>"Keluar native"</button>
                </div>
            })}
            <p role="status">{move || message.get()}</p>
        </section>
    }
}
