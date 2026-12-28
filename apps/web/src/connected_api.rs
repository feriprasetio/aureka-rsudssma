//! Shared Neon Worker API helpers for connected AUREKA workspaces.
//! Zero panics on runtime HTTP/JSON inputs; friendly Indonesian Opsi C errors.
use gloo_net::http::Request;
use serde_json::Value;

pub fn parse_year_num(raw: &str) -> i32 {
    match raw.trim() {
        "2027" => 2027,
        _ => 2026,
    }
}

pub fn resolve_room_id(
    rooms: &[(i64, String)],
    selected_unit: &str,
    is_superadmin: bool,
    default_room_id: Option<i64>,
) -> Option<i64> {
    if !is_superadmin {
        return default_room_id;
    }
    let trimmed = selected_unit.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("Semua Unit") {
        return None;
    }
    rooms
        .iter()
        .find(|(id, name)| name == trimmed || id.to_string() == trimmed)
        .map(|(id, _)| *id)
}

fn friendly_http_error(status: u16, body: Option<&Value>) -> String {
    if let Some(msg) = body
        .and_then(|v| v.get("error"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.contains('_'))
    {
        return msg.to_string();
    }
    match status {
        400 => "Data yang dikirim tidak valid. Periksa kembali kolom isian Anda.".to_string(),
        401 => "Sesi login berakhir. Silakan muat ulang atau masuk kembali ke AUREKA.".to_string(),
        403 => "Anda tidak memiliki hak akses untuk tindakan atau unit ini.".to_string(),
        404 => "Data referensi tidak ditemukan di server.".to_string(),
        429 => "Terlalu banyak permintaan. Coba kembali beberapa saat lagi.".to_string(),
        _ => format!("Layanan data RSUD sedang tidak tersedia sementara (HTTP {status})."),
    }
}

pub async fn api_post(
    api_origin: &str,
    token: &str,
    path: &str,
    payload: Value,
) -> Result<Value, String> {
    if token.trim().is_empty() {
        return Err("Sesi aktif diperlukan untuk memuat data aplikasi.".to_string());
    }
    let url = format!("{}{}", api_origin.trim_end_matches('/'), path);
    let body_str = serde_json::to_string(&payload)
        .map_err(|_| "Gagal memproses data formulir. Coba lagi.".to_string())?;
    let req = Request::post(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .body(body_str)
        .map_err(|_| "Gagal membuat permintaan HTTP.".to_string())?;
    let resp = req.send().await.map_err(|_| {
        "Tidak dapat terhubung ke gateway AUREKA. Periksa koneksi jaringan.".to_string()
    })?;
    let status = resp.status();
    let parsed = resp.json::<Value>().await.ok();
    if !(200..300).contains(&status) {
        return Err(friendly_http_error(status, parsed.as_ref()));
    }
    let Some(val) = parsed else {
        return Err("Respons server tidak dapat dibaca.".to_string());
    };
    if val["status"].as_u64().unwrap_or(200) != 200 {
        let code = val["status"].as_u64().unwrap_or(503) as u16;
        return Err(friendly_http_error(code, Some(&val)));
    }
    Ok(val)
}

/// Work around `gloo-net 0.6.0` bug where `Request::get("...?a=1")` appends a stray trailing `&`.
pub fn get_request_with_query(url: &str) -> gloo_net::http::RequestBuilder {
    if let Some((base, query_str)) = url.split_once('?') {
        let pairs: Vec<(&str, &str)> = query_str
            .split('&')
            .filter(|pair| !pair.is_empty())
            .filter_map(|pair| pair.split_once('='))
            .collect();
        let req = Request::get(base);
        if pairs.is_empty() {
            req
        } else {
            req.query(pairs)
        }
    } else {
        Request::get(url)
    }
}

pub async fn api_get(api_origin: &str, token: &str, path: &str) -> Result<Value, String> {
    if token.trim().is_empty() {
        return Err("Sesi aktif diperlukan untuk memuat data aplikasi.".to_string());
    }
    let url = format!("{}{}", api_origin.trim_end_matches('/'), path);
    let resp = get_request_with_query(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .send()
        .await
        .map_err(|_| {
            "Tidak dapat terhubung ke gateway AUREKA. Periksa koneksi jaringan.".to_string()
        })?;
    let status = resp.status();
    let parsed = resp.json::<Value>().await.ok();
    if !(200..300).contains(&status) {
        return Err(friendly_http_error(status, parsed.as_ref()));
    }
    let Some(val) = parsed else {
        return Err("Respons server tidak dapat dibaca.".to_string());
    };
    if val["status"].as_u64().unwrap_or(200) != 200 {
        let code = val["status"].as_u64().unwrap_or(503) as u16;
        return Err(friendly_http_error(code, Some(&val)));
    }
    Ok(val)
}

pub fn str_field(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("—")
        .to_string()
}

pub fn str_raw(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

pub fn num_field(v: &Value, key: &str) -> i64 {
    v.get(key)
        .and_then(|x| {
            x.as_i64()
                .or_else(|| x.as_u64().and_then(|u| i64::try_from(u).ok()))
                .or_else(|| x.as_str().and_then(|s| s.parse::<i64>().ok()))
        })
        .unwrap_or(0)
}

pub fn f64_opt(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(|x| {
        x.as_f64()
            .or_else(|| x.as_str().and_then(|s| s.parse::<f64>().ok()))
    })
}

pub fn csv_data_uri(headers: &[&str], rows: &[Vec<String>]) -> String {
    let mut out = String::new();
    let push_cell = |buf: &mut String, cell: &str| {
        let safe = if cell.trim_start().starts_with(['=', '+', '-', '@']) {
            format!("'{cell}")
        } else {
            cell.to_string()
        };
        buf.push('"');
        buf.push_str(&safe.replace('"', "\"\""));
        buf.push('"');
    };
    for (idx, h) in headers.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_cell(&mut out, h);
    }
    out.push('\n');
    for row in rows {
        for (idx, c) in row.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            push_cell(&mut out, c);
        }
        out.push('\n');
    }
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut uri = String::from("data:text/csv;charset=utf-8,");
    for b in out.bytes() {
        uri.push('%');
        uri.push(HEX[(b >> 4) as usize] as char);
        uri.push(HEX[(b & 15) as usize] as char);
    }
    uri
}

/// Public unauthenticated GET helper (no Authorization header) for `#/portal-mutu` & `#/verify/<code>`.
pub async fn api_public_get(api_origin: &str, path: &str) -> Result<Value, String> {
    let url = format!("{}{}", api_origin.trim_end_matches('/'), path);
    let resp = get_request_with_query(&url).send().await.map_err(|_| {
        "Tidak dapat terhubung ke layanan publik AUREKA. Periksa koneksi jaringan.".to_string()
    })?;
    let status = resp.status();
    let parsed = resp.json::<Value>().await.ok();
    if let Some(val) = parsed {
        if (200..300).contains(&status) || status == 404 {
            return Ok(val);
        }
        return Err(friendly_http_error(status, Some(&val)));
    }
    Err(friendly_http_error(status, None))
}

/// Public unauthenticated POST helper (no Authorization header) for `#/lapor-ikp/<token>`.
pub async fn api_public_post(
    api_origin: &str,
    path: &str,
    payload: Value,
) -> Result<Value, String> {
    let url = format!("{}{}", api_origin.trim_end_matches('/'), path);
    let body_str = serde_json::to_string(&payload)
        .map_err(|_| "Gagal memproses data formulir. Coba lagi.".to_string())?;
    let req = Request::post(&url)
        .header("Content-Type", "application/json")
        .body(body_str)
        .map_err(|_| "Gagal membuat permintaan HTTP.".to_string())?;
    let resp = req.send().await.map_err(|_| {
        "Tidak dapat terhubung ke layanan publik AUREKA. Periksa koneksi jaringan.".to_string()
    })?;
    let status = resp.status();
    let parsed = resp.json::<Value>().await.ok();
    if !(200..300).contains(&status) {
        return Err(friendly_http_error(status, parsed.as_ref()));
    }
    parsed.ok_or_else(|| "Respons server tidak dapat dibaca.".to_string())
}

/// Authenticated GET returning `(Value, Option<String>)` where the second element is `X-Aureka-Settings-Version`.
pub async fn api_get_with_settings_version(
    api_origin: &str,
    token: &str,
    path: &str,
) -> Result<(Value, Option<String>), String> {
    if token.trim().is_empty() {
        return Err("Sesi aktif diperlukan untuk memuat pengaturan.".to_string());
    }
    let url = format!("{}{}", api_origin.trim_end_matches('/'), path);
    let resp = get_request_with_query(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .send()
        .await
        .map_err(|_| {
            "Tidak dapat terhubung ke gateway AUREKA. Periksa koneksi jaringan.".to_string()
        })?;
    let status = resp.status();
    let ver = resp
        .headers()
        .get("X-Aureka-Settings-Version")
        .filter(|s| !s.is_empty());
    let parsed = resp.json::<Value>().await.ok();
    if !(200..300).contains(&status) {
        return Err(friendly_http_error(status, parsed.as_ref()));
    }
    let Some(val) = parsed else {
        return Err("Respons server tidak dapat dibaca.".to_string());
    };
    Ok((val, ver))
}

/// Notify all open browser tabs on the same origin via `BroadcastChannel("aureka-settings")`.
/// Uses `js_sys::Reflect` so zero additional Cargo/web-sys features are needed.
pub fn broadcast_settings_change(version: &str, key: &str) {
    use web_sys::wasm_bindgen::JsCast;
    let Some(win) = web_sys::window() else {
        return;
    };
    let Ok(ctor) = js_sys::Reflect::get(&win, &"BroadcastChannel".into()) else {
        return;
    };
    let Some(ctor_fn) = ctor.dyn_ref::<js_sys::Function>() else {
        return;
    };
    let args = js_sys::Array::of1(&"aureka-settings".into());
    let Ok(channel) = js_sys::Reflect::construct(ctor_fn, &args) else {
        return;
    };
    if let Ok(post_fn) = js_sys::Reflect::get(&channel, &"postMessage".into())
        && let Some(func) = post_fn.dyn_ref::<js_sys::Function>()
    {
        let payload = serde_json::json!({ "version": version, "key": key }).to_string();
        let _ = func.call1(&channel, &payload.into());
    }
    if let Ok(close_fn) = js_sys::Reflect::get(&channel, &"close".into())
        && let Some(func) = close_fn.dyn_ref::<js_sys::Function>()
    {
        let _ = func.call0(&channel);
    }
}
