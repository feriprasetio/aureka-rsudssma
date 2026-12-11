//! Same-origin loopback staging client. No browser persistence of tokens.
use aureka_contracts::Role;
use gloo_net::http::Request;
use leptos::{prelude::*, task::spawn_local};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use web_sys::{RequestCredentials, RequestMode, RequestRedirect};

pub(crate) fn local_origin() -> bool {
    web_sys::window().is_some_and(|w| {
        let l = w.location();
        matches!(
            l.hostname().ok().as_deref(),
            Some("127.0.0.1" | "localhost")
        ) && matches!(l.protocol().ok().as_deref(), Some("http:" | "https:"))
    })
}
fn request(builder: gloo_net::http::RequestBuilder) -> gloo_net::http::RequestBuilder {
    builder
        .credentials(RequestCredentials::Omit)
        .mode(RequestMode::SameOrigin)
        .redirect(RequestRedirect::Error)
        .header("Cache-Control", "no-store")
        .header("Accept", "application/json")
}
fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
fn count(v: &Value) -> Option<u64> {
    v.as_u64().filter(|n| *n <= 9_007_199_254_740_991)
}
fn unit(v: &Value) -> Option<u64> {
    count(v).filter(|n| *n > 0)
}
fn bearer_valid(t: &str) -> bool {
    !t.is_empty()
        && t.len() <= 8192
        && t.split('.').count() == 3
        && t.split('.').all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
}
fn valid_session(s: &Value) -> bool {
    s.is_object()
        && s["user_id"].as_str().is_some_and(uuid)
        && serde_json::from_value::<Role>(s["role"].clone()).is_ok()
        && s.get("primary_room_id")
            .is_some_and(|v| v.is_null() || unit(v).is_some())
        && s["must_change_password"].is_boolean()
}
fn login_valid(v: &Value) -> bool {
    v["access_token"].as_str().is_some_and(bearer_valid)
        && valid_session(&v["session"])
        && v.get("refresh_token").is_none()
}
fn valid_credentials(u: &str, p: &str) -> bool {
    (3..=30).contains(&u.len())
        && u.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && u.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
        && !p.is_empty()
        && p.encode_utf16().count() <= 128
}
fn valid_page(v: &Value, room: u64, year: i32, kind: &str) -> bool {
    if unit(&v["room_id"]) != Some(room) || v["year"].as_i64() != Some(i64::from(year)) {
        return false;
    }
    let Some(rows) = v["items"].as_array() else {
        return false;
    };
    let limit = match kind {
        "profiles" => 20,
        "counts" => 512,
        "reports" => 12,
        _ => return false,
    };
    if rows.len() > limit {
        return false;
    }
    if kind == "profiles"
        && !v
            .get("next_cursor")
            .is_some_and(|c| c.is_null() || c.as_str().is_some_and(uuid))
    {
        return false;
    }
    let mut seen = BTreeSet::new();
    rows.iter().all(|r| {
        if unit(&r["room_id"]) != Some(room) {
            return false;
        }
        if kind == "profiles" {
            return r["id"]
                .as_str()
                .is_some_and(|id| uuid(id) && seen.insert(id.to_owned()))
                && r["profile_year"].as_i64() == Some(i64::from(year))
                && r["status"] == "published"
                && r["is_active"] == true
                && r["code"].as_str().is_some_and(|x| !x.trim().is_empty())
                && r["title"].as_str().is_some_and(|x| !x.trim().is_empty());
        }
        let Some(month) = count(&r["month"]).filter(|n| (1..=12).contains(n)) else {
            return false;
        };
        if count(&r["total"]).is_none() {
            return false;
        }
        if kind == "counts" {
            r["measurement_grain"]
                .as_str()
                .is_some_and(|g| !g.is_empty() && seen.insert(format!("{month}:{g}")))
        } else {
            seen.insert(month.to_string())
                && r.get("latest_period")
                    .is_some_and(|v| v.is_null() || v.is_string())
        }
    })
}
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => "—".into(),
    }
}
fn error(status: u16) -> &'static str {
    match status {
        400 => "Permintaan tidak valid.",
        401 => "Sesi atau kredensial tidak valid.",
        403 => "Akses ditolak.",
        429 => "Batas percobaan tercapai.",
        _ => "Layanan staging tidak tersedia.",
    }
}
async fn response(
    r: Result<gloo_net::http::Response, gloo_net::Error>,
) -> Result<Value, &'static str> {
    let r = r.map_err(|_| "Layanan staging tidak tersedia.")?;
    if !r.ok() {
        return Err(error(r.status()));
    }
    let body = r.text().await.map_err(|_| "Respons staging tidak valid.")?;
    if body.len() > 1_048_576 {
        return Err("Respons staging melampaui batas.");
    }
    serde_json::from_str::<Value>(&body).map_err(|_| "Respons staging tidak valid.")
}
async fn read(path: &str, token: &str) -> Result<Value, &'static str> {
    if !local_origin() || !bearer_valid(token) || !path.starts_with("/api/v1/staging/quality/") {
        return Err("Koneksi staging ditolak.");
    }
    response(
        request(Request::get(path))
            .header("Authorization", &format!("Bearer {token}"))
            .send()
            .await,
    )
    .await
}

#[component]
pub fn StagingSession() -> impl IntoView {
    let allowed = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let message = RwSignal::new(String::new());
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let token = RwSignal::new(String::new());
    let session = RwSignal::new(Value::Null);
    let year = RwSignal::new("2026".to_owned());
    let data = RwSignal::new(Value::Null);
    let counts = RwSignal::new(Value::Null);
    let reports = RwSignal::new(Value::Null);
    let clear = move || {
        token.set(String::new());
        session.set(Value::Null);
        data.set(Value::Null);
        counts.set(Value::Null);
        reports.set(Value::Null);
        password.set(String::new());
    };
    let load = move |next: bool| {
        if busy.get_untracked() || !local_origin() || !allowed.get_untracked() {
            return;
        }
        let s = session.get_untracked();
        if !valid_session(&s) {
            clear();
            message.set("Sesi staging tidak valid.".into());
            return;
        }
        let Some(room) = unit(&s["primary_room_id"]) else {
            message.set("Unit utama belum tersedia.".into());
            return;
        };
        if s["must_change_password"] != false {
            message.set("Penggantian kata sandi wajib dilakukan di aplikasi sumber.".into());
            return;
        }
        let Some(y) = year
            .get_untracked()
            .parse::<i32>()
            .ok()
            .filter(|y| (2000..=2100).contains(y))
        else {
            message.set("Tahun tidak valid.".into());
            return;
        };
        let bearer = token.get_untracked();
        if !bearer_valid(&bearer) {
            return;
        }
        let cursor = if next {
            data.get_untracked()["next_cursor"]
                .as_str()
                .filter(|s| uuid(s))
                .map(str::to_owned)
        } else {
            None
        };
        if next && cursor.is_none() {
            return;
        }
        busy.set(true);
        message.set("Memuat data staging…".into());
        data.set(Value::Null);
        counts.set(Value::Null);
        reports.set(Value::Null);
        spawn_local(async move {
            let scope = format!("room_id={room}&year={y}");
            let path = format!(
                "/api/v1/staging/quality/profiles?{scope}&limit=20{}",
                cursor.map(|c| format!("&after={c}")).unwrap_or_default()
            );
            let result = async {
                let profiles = read(&path, &bearer).await?;
                if busy.try_get_untracked().is_none() {
                    return Err("Ruang kerja sudah ditutup.");
                }
                let c = read(
                    &format!("/api/v1/staging/quality/month-counts?{scope}"),
                    &bearer,
                )
                .await?;
                if busy.try_get_untracked().is_none() {
                    return Err("Ruang kerja sudah ditutup.");
                }
                let r = read(
                    &format!("/api/v1/staging/quality/reporting-status?{scope}"),
                    &bearer,
                )
                .await?;
                if !valid_page(&profiles, room, y, "profiles")
                    || !valid_page(&c, room, y, "counts")
                    || !valid_page(&r, room, y, "reports")
                {
                    return Err("Cakupan respons tidak sesuai.");
                }
                Ok((profiles, c, r))
            }
            .await;
            if busy.try_get_untracked().is_none() {
                return;
            }
            match result {
                Ok((p, c, r)) => {
                    data.set(p);
                    counts.set(c);
                    reports.set(r);
                    message.set("Data staging dimuat.".into());
                }
                Err(e) => {
                    clear();
                    message.set(e.into());
                }
            }
            busy.set(false);
        });
    };
    view! {
        <section id="staging-session" class="panel portal workspace-form">
            <h2>"Sesi dan data mutu — staging terisolasi"</h2>
            <p class="hint">"Hanya untuk server loopback dan akun uji. Jangan gunakan akun atau data produksi. Sesi tidak disimpan dalam browser."</p>
            <button id="staging-check" type="button" disabled=move||busy.get()||!local_origin()||allowed.get() on:click=move|_|{
                if !local_origin()||busy.get_untracked(){return;}
                busy.set(true);
                spawn_local(async move{
                    let valid=response(request(Request::get("/api/v1/staging/capabilities")).send().await).await.is_ok_and(|v|v["staging_session"]==true&&v["quality_reads"]==true);
                    if busy.try_get_untracked().is_none(){return;}
                    allowed.set(valid);message.set(if valid{"Staging tersedia."}else{"Staging tidak diaktifkan pada origin ini."}.into());busy.set(false);
                });
            }>"Periksa koneksi staging"</button>
            <p id="staging-message" role="status">{move||message.get()}</p>
            <div id="staging-login-panel" hidden=move||!allowed.get()||!token.get().is_empty()>
                <form on:submit=move|ev|{
                    ev.prevent_default();
                    if busy.get_untracked()||!allowed.get_untracked()||!local_origin(){return;}
                    let u=username.get_untracked().trim().to_ascii_lowercase();let p=password.get_untracked();
                    if !valid_credentials(&u,&p){password.set(String::new());message.set("Format kredensial uji tidak valid.".into());return;}
                    password.set(String::new());busy.set(true);message.set("Memeriksa sesi…".into());
                    spawn_local(async move{
                        let body=request(Request::post("/api/v1/staging/login")).json(&json!({"username":u,"password":p}));
                        let result=match body{Ok(r)=>response(r.send().await).await,Err(_)=>Err("Permintaan tidak valid.")};
                        if busy.try_get_untracked().is_none(){return;}
                        match result{
                            Ok(v) if login_valid(&v)=>{
                                token.set(v["access_token"].as_str().unwrap_or_default().to_owned());session.set(v["session"].clone());
                                message.set(if v["session"]["must_change_password"]==true{"Penggantian kata sandi wajib dilakukan di aplikasi sumber."}else{"Sesi staging terverifikasi."}.into());
                            }
                            Ok(_)=>{clear();message.set("Respons sesi tidak valid.".into());}
                            Err(e)=>{clear();message.set(e.into());}
                        }
                        busy.set(false);
                    });
                }>
                    <div class="portal-grid">
                        <label>"Username uji"<input id="staging-user" autocomplete="username" maxlength="30" required=true prop:value=move||username.get() on:input=move|ev|username.set(event_target_value(&ev))/></label>
                        <label>"Kata sandi uji"<input id="staging-password" type="password" autocomplete="current-password" maxlength="128" required=true prop:value=move||password.get() on:input=move|ev|password.set(event_target_value(&ev))/></label>
                    </div>
                    <button id="staging-login" type="submit" disabled=move||busy.get()>"Masuk staging"</button>
                </form>
            </div>
            <div id="staging-data-panel" hidden=move||token.get().is_empty()>
                <p id="staging-role">{move||{let s=session.get();format!("Peran: {} · Unit utama: {}",text(&s["role"]),text(&s["primary_room_id"]))}}</p>
                <div class="portal-grid">
                    <label>"Tahun"<input id="staging-year" type="number" min="2000" max="2100" disabled=move||busy.get() prop:value=move||year.get() on:input=move|ev|{year.set(event_target_value(&ev));data.set(Value::Null);counts.set(Value::Null);reports.set(Value::Null);}/></label>
                </div>
                <div class="actions">
                    <button id="staging-load" disabled=move||busy.get()||session.get()["must_change_password"]!=false type="button" on:click=move|_|load(false)>"Muat profil dan pelaporan"</button>
                    <button id="staging-next" disabled=move||busy.get()||data.get()["next_cursor"].is_null() type="button" on:click=move|_|load(true)>"Halaman berikutnya"</button>
                    <button id="staging-logout" class="secondary" disabled=move||busy.get() type="button" on:click=move|_|{
                        let bearer=token.get_untracked();clear();
                        if !local_origin()||!bearer_valid(&bearer){message.set("Sesi lokal dibersihkan.".into());return;}busy.set(true);
                        spawn_local(async move{
                            let result=response(request(Request::post("/api/v1/staging/logout")).header("Authorization",&format!("Bearer {bearer}")).send().await).await;
                            if busy.try_get_untracked().is_none(){return;}
                            message.set(if result.is_ok_and(|v|v["signed_out"]==true){"Sesi lokal dibersihkan; sign-out upstream diterima."}else{"Sesi lokal dibersihkan; sign-out upstream belum terkonfirmasi."}.into());busy.set(false);
                        });
                    }>"Keluar"</button>
                </div>
                <h3>"Profil indikator aktif"</h3>
                <div class="table-scroll"><table class="portal-table"><thead><tr><th>"Kode"</th><th>"Indikator"</th><th>"Target"</th></tr></thead><tbody id="staging-profiles">
                    {move||data.get()["items"].as_array().into_iter().flatten().map(|r|view!{<tr><td>{text(&r["code"])}</td><td>{text(&r["title"])}</td><td>{format!("{} {}",text(&r["target_operator"]),text(&r["target_value"]))}</td></tr>}).collect_view()}
                </tbody></table></div>
                <h3>"Agregat bulanan"</h3>
                <table class="portal-table"><thead><tr><th>"Bulan"</th><th>"Grain"</th><th>"Jumlah"</th></tr></thead><tbody id="staging-counts">
                    {move||counts.get()["items"].as_array().into_iter().flatten().map(|r|view!{<tr><td>{text(&r["month"])}</td><td>{text(&r["measurement_grain"])}</td><td>{text(&r["total"])}</td></tr>}).collect_view()}
                </tbody></table>
                <h3>"Monitoring pelaporan"</h3>
                <div class="table-scroll"><table class="portal-table"><thead><tr><th>"Bulan"</th><th>"Periode terakhir"</th><th>"Jumlah"</th></tr></thead><tbody id="staging-reports">
                    {move||reports.get()["items"].as_array().into_iter().flatten().map(|r|view!{<tr><td>{text(&r["month"])}</td><td>{text(&r["latest_period"])}</td><td>{text(&r["total"])}</td></tr>}).collect_view()}
                </tbody></table></div>
            </div>
        </section>
    }
}
