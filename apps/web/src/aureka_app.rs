#![allow(dead_code)]

use crate::shell::{
    command_palette::{CommandAction, CommandItem, CommandPalette},
    controls::{NativeSelect, SelectOption, ToggleSwitch},
    gateway::GatewayScreen,
    header::Header,
    icons::Icon,
    modal_host::FormModalHost,
    overlays::{ConfirmModal, ContextMenu, ContextMenuState, Toast, ToastMessage},
    sidebar::{
        Sidebar, breadcrumb_for_slug, modal_for_route, shell_nav_groups, subtabs_for_route,
        tabs_for_slug,
    },
};
use gloo_net::http::Request;
use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen_futures::spawn_local;
use web_sys::wasm_bindgen::JsCast;
use web_sys::wasm_bindgen::closure::Closure;

const DEFAULT_API_ORIGIN: &str = "https://aureka-github-auth.feri-prasetio.workers.dev";
const DEFAULT_NEON_AUTH_URL: &str =
    "https://ep-bold-mode-bip987bx.neonauth.c-5.ap-southeast-1.aws.neon.tech/aureka_identity/auth";

fn api_origin() -> &'static str {
    match option_env!("AUREKA_API_ORIGIN") {
        Some(v) if !v.is_empty() => v,
        _ => DEFAULT_API_ORIGIN,
    }
}

fn neon_auth_url() -> &'static str {
    match option_env!("AUREKA_NEON_AUTH_URL") {
        Some(v) if !v.is_empty() => v,
        _ => DEFAULT_NEON_AUTH_URL,
    }
}

fn is_jwt(value: &str) -> bool {
    if value.len() > 8192 {
        return false;
    }
    let mut parts = value.split('.');
    let valid_part = |p: Option<&str>| {
        p.is_some_and(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
    };
    valid_part(parts.next())
        && valid_part(parts.next())
        && valid_part(parts.next())
        && parts.next().is_none()
}

fn extract_jwt_from_value(val: &Value) -> Option<String> {
    [
        val.get("access_token").and_then(Value::as_str),
        val.get("token").and_then(Value::as_str),
        val.get("session")
            .and_then(|s| s.get("access_token"))
            .and_then(Value::as_str),
        val.get("session")
            .and_then(|s| s.get("token"))
            .and_then(Value::as_str),
    ]
    .into_iter()
    .flatten()
    .find(|t| is_jwt(t))
    .map(str::to_string)
}

fn oauth_callback_url() -> String {
    if let Some(win) = web_sys::window() {
        let loc = win.location();
        if let (Ok(origin), Ok(pathname)) = (loc.origin(), loc.pathname())
            && origin.starts_with("https://")
        {
            return format!("{origin}{pathname}#/dashboard");
        }
    }
    "https://feriprasetio.github.io/aureka-rsudssma/#/dashboard".to_string()
}

fn read_oauth_verifier() -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    let query = search.strip_prefix('?').unwrap_or(&search);
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=')
            && k == "neon_auth_session_verifier"
            && !v.is_empty()
            && v.len() <= 512
            && v.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'%'))
        {
            return Some(v.to_string());
        }
    }
    None
}

fn strip_oauth_verifier_from_url() {
    let Some(win) = web_sys::window() else {
        return;
    };
    let loc = win.location();
    let Ok(pathname) = loc.pathname() else {
        return;
    };
    let hash = loc.hash().unwrap_or_default();
    let search = loc.search().unwrap_or_default();
    let kept: Vec<&str> = search
        .strip_prefix('?')
        .unwrap_or(&search)
        .split('&')
        .filter(|p| !p.is_empty() && !p.starts_with("neon_auth_session_verifier="))
        .collect();
    let clean_url = if kept.is_empty() {
        format!("{pathname}{hash}")
    } else {
        format!("{pathname}?{}{hash}", kept.join("&"))
    };
    if let Ok(hist) = js_sys::Reflect::get(&win, &"history".into())
        && let Ok(replace_fn) = js_sys::Reflect::get(&hist, &"replaceState".into())
        && let Ok(func) = replace_fn.dyn_into::<js_sys::Function>()
    {
        let _ = func.call3(
            &hist,
            &web_sys::wasm_bindgen::JsValue::NULL,
            &"".into(),
            &clean_url.into(),
        );
    }
}

const THEMES: &[(&str, &str)] = &[
    ("alkadrie", "Alkadrie"),
    ("minimalis", "Minimalis"),
    ("modern", "Modern"),
];

const MODES: &[(&str, &str)] = &[("light", "Terang"), ("dark", "Gelap"), ("system", "Sistem")];

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub slug: String,
    pub id: Option<String>,
}

fn parse_hash(hash: &str) -> Route {
    let trimmed = hash.trim_start_matches('#').trim_start_matches('/');
    if trimmed.is_empty() {
        return Route {
            slug: "dashboard".to_string(),
            id: None,
        };
    }
    let mut parts = trimmed.splitn(2, '/');
    let slug = parts.next().unwrap_or("dashboard").to_string();
    let id = parts
        .next()
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    if is_known_slug(&slug) {
        Route { slug, id }
    } else {
        Route {
            slug: "dashboard".to_string(),
            id: None,
        }
    }
}

fn is_known_slug(slug: &str) -> bool {
    let in_sidebar = crate::shell::sidebar::shell_nav_groups()
        .iter()
        .flat_map(|g| g.items.iter())
        .any(|item| item.slug == slug);
    in_sidebar
        || matches!(
            slug,
            "dashboard"
                | "dashboard-exec"
                | "patients-overview"
                | "clinical-overview"
                | "pmkp-overview"
                | "ops-overview"
                | "diklat-overview"
                | "gov-overview"
                | "exec-overview"
                | "patient-directory"
                | "patient-patterns"
                | "realcost"
                | "clinical-pathway"
                | "clinical-death"
                | "clinical-performance"
                | "secretariat"
                | "quality"
                | "safety"
                | "risk"
                | "spm"
                | "staff"
                | "training-iht"
                | "training-orientation"
                | "certificates"
                | "regulasi-sk"
                | "regulasi-spo"
                | "regulasi-profil"
                | "executive-disposisi"
                | "executive-rtl"
                | "settings-account"
                | "settings-system"
                | "nara"
                | "insights"
                | "program-rtl"
        )
}

fn current_hash() -> String {
    web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default()
}

fn navigate(slug: &str, id: Option<&str>) {
    if let Some(win) = web_sys::window() {
        let target = match id {
            Some(i) if !i.is_empty() => format!("#/{slug}/{i}"),
            _ => format!("#/{slug}"),
        };
        let _ = win.location().set_hash(&target);
    }
}

fn storage_get(key: &str) -> Option<String> {
    web_sys::window()?
        .local_storage()
        .ok()
        .flatten()?
        .get_item(key)
        .ok()
        .flatten()
}

fn storage_set(key: &str, val: &str) {
    if let Some(st) = web_sys::window()
        .and_then(|w| w.local_storage().ok())
        .flatten()
    {
        let _ = st.set_item(key, val);
    }
}

fn session_get(key: &str) -> Option<String> {
    web_sys::window()?
        .session_storage()
        .ok()
        .flatten()?
        .get_item(key)
        .ok()
        .flatten()
}

fn session_set(key: &str, val: &str) {
    if let Some(st) = web_sys::window()
        .and_then(|w| w.session_storage().ok())
        .flatten()
    {
        let _ = st.set_item(key, val);
    }
}

fn session_remove(key: &str) {
    if let Some(st) = web_sys::window()
        .and_then(|w| w.session_storage().ok())
        .flatten()
    {
        let _ = st.remove_item(key);
    }
}

fn apply_theme_and_mode(theme: &str, mode: &str) {
    if let Some(doc) = web_sys::window().and_then(|w| w.document())
        && let Some(root) = doc.document_element()
    {
        let _ = root.set_attribute("data-theme", theme);
        let _ = root.set_attribute("data-mode", mode);
    }
}

#[derive(Clone, Debug, PartialEq)]
struct LiveSession {
    email: String,
    role: String,
    primary_room_id: Option<i64>,
    token: String,
}

impl LiveSession {
    fn is_superadmin(&self) -> bool {
        matches!(
            self.role.trim().to_uppercase().as_str(),
            "SUPER_ADMIN" | "SUPERADMIN" | "ADMIN"
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
struct NeonRoom {
    id: i64,
    name: String,
}

#[derive(Clone, Debug, PartialEq)]
struct NeonMapping {
    room_id: Option<i64>,
    profile_year: Option<i64>,
    source_header: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
struct LiveCatalog {
    rooms: Vec<NeonRoom>,
    profiles: Vec<CatalogIndicator>,
    spm: Vec<CatalogIndicator>,
    mappings: Vec<NeonMapping>,
}

#[derive(Clone, Debug, PartialEq)]
struct CatalogIndicator {
    id: String,
    code: String,
    name: String,
    category: String,
    target: String,
    target_operator: Option<String>,
    target_value: Option<f64>,
    room_id: Option<i64>,
    room_name: String,
    profile_year: Option<i64>,
    measurement_grain: String,
    numerator_definition: String,
    denominator_definition: String,
    options_json: Value,
    schema_json: Value,
    imported_summary: Option<crate::quality_logbook_workspace::ImportedSummary>,
}

fn str_any(item: &Value, keys: &[&str], fallback: &str) -> String {
    for k in keys {
        if let Some(v) = item.get(*k) {
            if let Some(s) = v.as_str()
                && !s.trim().is_empty()
            {
                return s.trim().to_string();
            }
            if let Some(n) = v.as_f64() {
                return format!("{n}");
            }
        }
    }
    fallback.to_string()
}

fn i64_any(item: &Value, keys: &[&str]) -> Option<i64> {
    for k in keys {
        if let Some(v) = item.get(*k) {
            if let Some(n) = v.as_i64() {
                return Some(n);
            }
            if let Some(s) = v.as_str()
                && let Ok(n) = s.trim().parse::<i64>()
            {
                return Some(n);
            }
        }
    }
    None
}

fn f64_any(item: &Value, keys: &[&str]) -> Option<f64> {
    for k in keys {
        if let Some(v) = item.get(*k) {
            if let Some(n) = v.as_f64() {
                return Some(n);
            }
            if let Some(s) = v.as_str()
                && let Ok(n) = s.trim().parse::<f64>()
            {
                return Some(n);
            }
        }
    }
    None
}

fn code_room_id(code: &str) -> Option<i64> {
    code.split('.').next()?.trim().parse::<i64>().ok()
}

fn parse_live_catalog(val: &Value) -> LiveCatalog {
    let rooms = val
        .get("rooms")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .enumerate()
                .map(|(idx, r)| NeonRoom {
                    id: i64_any(r, &["id", "room_id"]).unwrap_or((idx + 1) as i64),
                    name: str_any(r, &["name", "room_name", "label", "code"], "Unit"),
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let profiles = val
        .get("profiles")
        .or_else(|| val.get("indicators"))
        .or_else(|| val.get("items"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|item| {
                    let code = str_any(item, &["code", "indicator_code", "id"], "-");
                    let room_id =
                        i64_any(item, &["room_id", "unit_id"]).or_else(|| code_room_id(&code));
                    let room_name = str_any(item, &["room", "unit_name"], "");
                    let schema_json = item
                        .get("schema_json")
                        .cloned()
                        .unwrap_or_else(|| json!({}));
                    let imported_summary =
                        crate::quality_logbook_workspace::parse_imported_summary(&schema_json);
                    let target_operator = item
                        .get("target_operator")
                        .and_then(Value::as_str)
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    let target_value = f64_any(item, &["target_value"]);
                    let target = str_any(
                        item,
                        &[
                            "target_text",
                            "target_label",
                            "target",
                            "target_value",
                            "standard",
                        ],
                        "-",
                    );
                    CatalogIndicator {
                        id: str_any(item, &["id"], &code),
                        code,
                        name: str_any(item, &["title", "name", "indicator_name", "label"], "-"),
                        category: str_any(
                            item,
                            &["indicator_type", "category", "group", "kind"],
                            "Mutu",
                        ),
                        target,
                        target_operator,
                        target_value,
                        room_id,
                        room_name,
                        profile_year: i64_any(item, &["profile_year", "year"]),
                        measurement_grain: str_any(item, &["measurement_grain"], "patient_episode"),
                        numerator_definition: str_any(item, &["numerator_definition"], ""),
                        denominator_definition: str_any(item, &["denominator_definition"], ""),
                        options_json: item
                            .get("options_json")
                            .cloned()
                            .unwrap_or_else(|| json!([])),
                        schema_json,
                        imported_summary,
                    }
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let spm = val
        .get("spm")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|item| {
                    let code = str_any(item, &["code", "spm_code", "id"], "-");
                    let room_id =
                        i64_any(item, &["room_id", "unit_id"]).or_else(|| code_room_id(&code));
                    CatalogIndicator {
                        id: str_any(item, &["id"], &code),
                        code,
                        name: str_any(item, &["title", "name", "indicator_name", "label"], "-"),
                        category: str_any(
                            item,
                            &["service_type", "group_name", "category", "group"],
                            "SPM",
                        ),
                        target: str_any(
                            item,
                            &["target_text", "target_label", "target", "standard"],
                            "-",
                        ),
                        target_operator: item
                            .get("target_operator")
                            .and_then(Value::as_str)
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty()),
                        target_value: f64_any(item, &["target_value"]),
                        room_id,
                        room_name: str_any(item, &["room"], ""),
                        profile_year: i64_any(item, &["profile_year", "year"]),
                        measurement_grain: "monthly".to_string(),
                        numerator_definition: str_any(item, &["numerator_definition"], ""),
                        denominator_definition: str_any(item, &["denominator_definition"], ""),
                        options_json: json!([]),
                        schema_json: json!({}),
                        imported_summary: None,
                    }
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let mappings = val
        .get("mappings")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|m| {
                    let source_header = str_any(m, &["source_header", "label", "name"], "-");
                    let room_id = i64_any(m, &["room_id", "unit_id"])
                        .or_else(|| code_room_id(&str_any(m, &["code", "indicator_code"], "")));
                    NeonMapping {
                        room_id,
                        profile_year: i64_any(m, &["profile_year", "year"]),
                        source_header,
                    }
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    LiveCatalog {
        rooms,
        profiles,
        spm,
        mappings,
    }
}

#[component]
pub fn AurekaApp() -> impl IntoView {
    let init_theme = storage_get("aureka-theme").unwrap_or_else(|| "alkadrie".to_string());
    let init_mode = storage_get("aureka-mode").unwrap_or_else(|| "light".to_string());
    let init_unit = storage_get("aureka-unit").unwrap_or_else(|| "Semua Unit".to_string());
    let init_year = storage_get("aureka-year")
        .filter(|y| y.len() == 4 && y.starts_with("20") && y.bytes().all(|b| b.is_ascii_digit()))
        .unwrap_or_else(|| "2026".to_string());
    let init_collapsed = storage_get("aureka-sidebar-collapsed").as_deref() == Some("1");
    apply_theme_and_mode(&init_theme, &init_mode);

    let (route, set_route) = signal(parse_hash(&current_hash()));
    let (sidebar_open, set_sidebar_open) = signal(false);
    let (sidebar_collapsed, set_sidebar_collapsed) = signal(init_collapsed);
    let (theme, set_theme) = signal(init_theme);
    let (mode, set_mode) = signal(init_mode);
    let (selected_unit, set_selected_unit) = signal(init_unit);
    let (selected_year, set_selected_year) = signal(init_year);
    let (cmd_open, set_cmd_open) = signal(false);
    let (cmd_query, set_cmd_query) = signal(String::new());
    let (unread_count, set_unread_count) = signal(0usize);
    let (logout_confirm_open, set_logout_confirm_open) = signal(false);
    let (context_menu, set_context_menu) = signal(Option::<ContextMenuState>::None);
    let (toast, set_toast) = signal(Option::<ToastMessage>::None);

    // Live Neon Better Auth State
    let (session, set_session) = signal(Option::<LiveSession>::None);
    let (auth_email, set_auth_email) = signal(String::new());
    let (auth_password, set_auth_password) = signal(String::new());
    let (auth_busy, set_auth_busy) = signal(false);
    let (auth_error, set_auth_error) = signal(Option::<String>::None);
    let (auth_notice, set_auth_notice) = signal(Option::<String>::None);
    let (catalog, set_catalog) = signal(LiveCatalog::default());
    let (catalog_loading, set_catalog_loading) = signal(false);
    let (neon_status, set_neon_status) = signal("Menunggu autentikasi".to_string());
    let (compact_density, set_compact_density) = signal(false);
    let (ws_query, set_ws_query) = signal(String::new());
    let clinical_search = RwSignal::new(String::new());

    let show_toast = move |msg: &str| {
        set_toast.set(Some(ToastMessage {
            text: msg.to_string(),
            undo_label: None,
        }));
        set_timeout(
            move || set_toast.set(None),
            std::time::Duration::from_secs(4),
        );
    };

    let fetch_neon_catalog = move |token: String| {
        set_catalog_loading.set(true);
        spawn_local(async move {
            let url = format!("{}/api/v1/quality/catalog", api_origin());
            let resp = Request::post(&url)
                .header("Authorization", &format!("Bearer {token}"))
                .send()
                .await;
            match resp {
                Ok(r) if r.ok() => {
                    if let Ok(val) = r.json::<Value>().await {
                        let parsed = parse_live_catalog(&val);
                        set_neon_status.set(format!(
                            "{} unit · {} indikator",
                            parsed.rooms.len(),
                            parsed.profiles.len()
                        ));
                        set_catalog.set(parsed);
                    } else {
                        set_neon_status.set(
                            "Respons katalog tidak dapat diproses — coba muat ulang".to_string(),
                        );
                    }
                }
                Ok(r) if matches!(r.status(), 401 | 403) => {
                    set_session.set(None);
                    set_neon_status.set("Sesi berakhir — silakan masuk kembali".to_string());
                }
                _ => {
                    set_neon_status.set(
                        "Koneksi terganggu saat memuat katalog — sesi tetap aktif".to_string(),
                    );
                }
            }
            set_catalog_loading.set(false);
        });
    };

    // Scrub any legacy bearer token left in sessionStorage from older builds.
    session_remove("aureka-session-token");

    // Restore active session on HTTPS origins (and complete Google OAuth callbacks
    // carrying ?neon_auth_session_verifier=...) via HttpOnly cookie without storing
    // bearer tokens in sessionStorage/localStorage.
    Effect::new(move |_| {
        let verifier = read_oauth_verifier();
        let is_https = web_sys::window()
            .and_then(|w| w.location().protocol().ok())
            .is_some_and(|p| p == "https:");
        if (!is_https && verifier.is_none()) || session.get_untracked().is_some() {
            return;
        }
        let from_oauth = verifier.is_some();
        if from_oauth {
            set_auth_busy.set(true);
            set_auth_error.set(None);
            set_auth_notice.set(Some("Menyelesaikan verifikasi akun Google…".to_string()));
        }
        spawn_local(async move {
            let mut provider_jwt: Option<String> = None;
            let get_session_url = match verifier.as_deref() {
                Some(v) => format!(
                    "{}/get-session?neon_auth_session_verifier={v}",
                    neon_auth_url()
                ),
                None => format!("{}/get-session", neon_auth_url()),
            };
            if let Ok(gs_resp) = Request::get(&get_session_url)
                .credentials(web_sys::RequestCredentials::Include)
                .send()
                .await
            {
                if from_oauth {
                    strip_oauth_verifier_from_url();
                }
                if gs_resp.ok() {
                    provider_jwt = gs_resp.headers().get("set-auth-jwt").filter(|v| is_jwt(v));
                    if let Ok(val) = gs_resp.json::<Value>().await
                        && provider_jwt.is_none()
                    {
                        provider_jwt = extract_jwt_from_value(&val);
                    }
                }
            } else if from_oauth {
                strip_oauth_verifier_from_url();
            }

            if provider_jwt.is_none() {
                let token_url = format!("{}/token", neon_auth_url());
                if let Ok(tok_resp) = Request::get(&token_url)
                    .credentials(web_sys::RequestCredentials::Include)
                    .send()
                    .await
                    && tok_resp.ok()
                    && let Ok(tok_val) = tok_resp.json::<Value>().await
                {
                    provider_jwt = extract_jwt_from_value(&tok_val);
                }
            }

            let Some(jwt) = provider_jwt else {
                if from_oauth {
                    set_auth_notice.set(None);
                    set_auth_error.set(Some(
                        "Verifikasi Google belum menghasilkan sesi aktif. Silakan coba masuk dengan Google kembali."
                            .to_string(),
                    ));
                    set_auth_busy.set(false);
                }
                return;
            };

            let session_url = format!("{}/api/v1/managed/session", api_origin());
            let resp = match Request::post(&session_url)
                .header("Authorization", &format!("Bearer {jwt}"))
                .send()
                .await
            {
                Ok(r) => r,
                Err(_) => {
                    if from_oauth {
                        set_auth_notice.set(None);
                        set_auth_error.set(Some(
                            "Akun Google terverifikasi, namun layanan sesi AUREKA tidak dapat dijangkau. Coba kembali."
                                .to_string(),
                        ));
                        set_auth_busy.set(false);
                    }
                    return;
                }
            };
            if !resp.ok() {
                if from_oauth {
                    let status = resp.status();
                    set_auth_notice.set(None);
                    let msg = if matches!(status, 401 | 403) {
                        "Akun Google terverifikasi, namun belum terdaftar atau aktif di AUREKA RSUD SSMA. Hubungi Komite PMKP."
                            .to_string()
                    } else if status == 429 {
                        "Terlalu banyak percobaan masuk. Coba kembali beberapa saat lagi."
                            .to_string()
                    } else {
                        "Layanan sesi AUREKA sedang tidak tersedia sementara. Coba kembali beberapa saat lagi."
                            .to_string()
                    };
                    set_auth_error.set(Some(msg));
                    set_auth_busy.set(false);
                }
                return;
            }
            let Ok(val) = resp.json::<Value>().await else {
                if from_oauth {
                    set_auth_notice.set(None);
                    set_auth_error.set(Some(
                        "Respons sesi AUREKA tidak dapat diproses. Silakan coba kembali."
                            .to_string(),
                    ));
                    set_auth_busy.set(false);
                }
                return;
            };
            let token = val
                .get("access_token")
                .or_else(|| val.get("token"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            if token.is_empty() {
                if from_oauth {
                    set_auth_notice.set(None);
                    set_auth_error.set(Some(
                        "Token sesi tidak diterima. Silakan coba masuk kembali.".to_string(),
                    ));
                    set_auth_busy.set(false);
                }
                return;
            }
            let email = val
                .get("session")
                .and_then(|s| s.get("email"))
                .or_else(|| val.get("email"))
                .and_then(Value::as_str)
                .unwrap_or("Pengguna AUREKA")
                .to_string();
            let role = val
                .get("session")
                .and_then(|s| s.get("role_code"))
                .or_else(|| val.get("role_code"))
                .and_then(Value::as_str)
                .unwrap_or("STAFF")
                .to_string();
            let primary_room_id = val
                .get("session")
                .and_then(|s| i64_any(s, &["primary_room_id", "room_id"]))
                .or_else(|| i64_any(&val, &["primary_room_id", "room_id"]));
            set_session.set(Some(LiveSession {
                email,
                role,
                primary_room_id,
                token: token.clone(),
            }));
            set_auth_notice.set(None);
            set_auth_error.set(None);
            set_auth_busy.set(false);
            set_neon_status.set("Sesi aktif".to_string());
            fetch_neon_catalog(token);
            if from_oauth {
                show_toast("Berhasil masuk ke AUREKA dengan Google.");
            }
        });
    });

    let toggle_sidebar_desktop = move || {
        set_sidebar_collapsed.update(|v| {
            *v = !*v;
            storage_set("aureka-sidebar-collapsed", if *v { "1" } else { "0" });
        });
    };

    let (density, set_density) =
        signal(storage_get("aureka-density").unwrap_or_else(|| "comfortable".to_string()));
    let (privacy_mode, set_privacy_mode) =
        signal(storage_get("aureka-privacy-mode").as_deref() == Some("1"));
    let (presentation_mode, set_presentation_mode) = signal(false);

    let set_root_attr = |attr: &str, val: &str| {
        if let Some(el) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
        {
            let _ = el.set_attribute(attr, val);
        }
    };

    Effect::new(move |_| {
        set_root_attr("data-density", &density.get());
    });
    Effect::new(move |_| {
        set_root_attr(
            "data-privacy",
            if privacy_mode.get() { "on" } else { "off" },
        );
    });
    Effect::new(move |_| {
        set_root_attr(
            "data-presentation",
            if presentation_mode.get() { "on" } else { "off" },
        );
    });

    let on_select_density = Callback::new(move |next: String| {
        storage_set("aureka-density", &next);
        set_density.set(next);
    });
    let on_toggle_privacy = Callback::new(move |next: bool| {
        storage_set("aureka-privacy-mode", if next { "1" } else { "0" });
        set_privacy_mode.set(next);
    });
    let on_toggle_presentation = Callback::new(move |next: bool| {
        set_presentation_mode.set(next);
    });

    // Listen to hashchange
    Effect::new(move |_| {
        if let Some(win) = web_sys::window() {
            if current_hash().is_empty() {
                navigate("dashboard", None);
            }
            let cb = Closure::<dyn FnMut()>::new(move || {
                set_route.set(parse_hash(&current_hash()));
            });
            let _ = win.add_event_listener_with_callback("hashchange", cb.as_ref().unchecked_ref());
            cb.forget();
        }
    });

    // Keyboard shortcuts: Ctrl/Cmd+K (Command Palette), Ctrl/Cmd+B (Sidebar Rail), Escape
    Effect::new(move |_| {
        if let Some(win) = web_sys::window() {
            let cb = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(
                move |ev: web_sys::KeyboardEvent| {
                    if (ev.ctrl_key() || ev.meta_key()) && ev.key().eq_ignore_ascii_case("k") {
                        ev.prevent_default();
                        set_cmd_open.update(|v| *v = !*v);
                    } else if (ev.ctrl_key() || ev.meta_key()) && ev.key().eq_ignore_ascii_case("b")
                    {
                        ev.prevent_default();
                        toggle_sidebar_desktop();
                    } else if ev.key() == "Escape" {
                        set_cmd_open.set(false);
                        set_logout_confirm_open.set(false);
                        set_context_menu.set(None);
                        set_sidebar_open.set(false);
                    }
                },
            );
            let _ = win.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref());
            cb.forget();
        }
    });

    // Build Command Palette items
    let mut cmd_items: Vec<CommandItem> = Vec::new();
    for group in shell_nav_groups() {
        for item in group.items {
            cmd_items.push(CommandItem {
                id: item.slug.clone(),
                label: item.label,
                group: group.label.clone(),
                meta: format!("#/{}", item.slug),
                icon: item.icon,
                action: CommandAction::Navigate(item.slug, None),
            });
        }
    }
    for (tid, tlabel) in THEMES {
        cmd_items.push(CommandItem {
            id: format!("theme-{tid}"),
            label: format!("Tema: {tlabel}"),
            group: "Tampilan".to_string(),
            meta: "Palet".to_string(),
            icon: "palette".to_string(),
            action: CommandAction::SetTheme((*tid).to_string()),
        });
    }
    for (mid, mlabel) in MODES {
        cmd_items.push(CommandItem {
            id: format!("mode-{mid}"),
            label: format!("Mode: {mlabel}"),
            group: "Tampilan".to_string(),
            meta: "Mode".to_string(),
            icon: if *mid == "dark" {
                "moon".to_string()
            } else if *mid == "light" {
                "sun".to_string()
            } else {
                "monitor".to_string()
            },
            action: CommandAction::SetMode((*mid).to_string()),
        });
    }
    cmd_items.push(CommandItem {
        id: "toggle-sidebar".to_string(),
        label: "Ciutkan / Perluas Sidebar".to_string(),
        group: "Navigasi".to_string(),
        meta: "⌘B".to_string(),
        icon: "panel-left".to_string(),
        action: CommandAction::ToggleSidebar,
    });

    let active_slug = Signal::derive(move || route.get().slug);
    let breadcrumb_group = Signal::derive(move || breadcrumb_for_slug(&route.get().slug).0);
    let breadcrumb_page = Signal::derive(move || breadcrumb_for_slug(&route.get().slug).1);

    let on_navigate = Callback::new(move |(slug, id): (String, Option<String>)| {
        navigate(&slug, id.as_deref());
    });
    let on_select_theme = Callback::new(move |t: String| {
        set_theme.set(t.clone());
        storage_set("aureka-theme", &t);
        apply_theme_and_mode(&t, &mode.get_untracked());
    });
    let on_select_mode = Callback::new(move |m: String| {
        set_mode.set(m.clone());
        storage_set("aureka-mode", &m);
        storage_set("aureka-mode-preference", &m);
        apply_theme_and_mode(&theme.get_untracked(), &m);
    });
    let on_select_year = Callback::new(move |y: String| {
        set_selected_year.set(y.clone());
        storage_set("aureka-year", &y);
    });
    let on_select_unit = Callback::new(move |u: String| {
        set_selected_unit.set(u.clone());
        storage_set("aureka-unit", &u);
    });

    let do_login = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let email = auth_email.get_untracked().trim().to_string();
        let password = auth_password.get_untracked();
        if email.is_empty() || password.is_empty() {
            set_auth_error.set(Some("Email dan kata sandi wajib diisi.".to_string()));
            return;
        }
        if !email.contains('@') {
            set_auth_error.set(Some(
                "Gunakan alamat email RSUD SSMA yang terdaftar untuk masuk.".to_string(),
            ));
            return;
        }
        set_auth_busy.set(true);
        set_auth_error.set(None);
        spawn_local(async move {
            let sign_in_url = format!("{}/sign-in/email", neon_auth_url());
            let body = json!({ "email": email, "password": password });
            let req = Request::post(&sign_in_url)
                .credentials(web_sys::RequestCredentials::Include)
                .header("Content-Type", "application/json")
                .body(body.to_string());
            let Ok(built) = req else {
                set_auth_error.set(Some("Gagal membentuk permintaan login.".to_string()));
                set_auth_busy.set(false);
                return;
            };
            let sign_in_resp = match built.send().await {
                Ok(r) => r,
                Err(_) => {
                    set_auth_error.set(Some(
                        "Tidak dapat menghubungi layanan autentikasi. Periksa koneksi internet Anda."
                            .to_string(),
                    ));
                    set_auth_busy.set(false);
                    return;
                }
            };
            if !sign_in_resp.ok() {
                let status = sign_in_resp.status();
                let err_code = sign_in_resp
                    .json::<Value>()
                    .await
                    .ok()
                    .and_then(|v| v.get("code").and_then(|c| c.as_str()).map(str::to_string));
                let msg = if err_code.as_deref() == Some("EMAIL_NOT_VERIFIED") {
                    "Email belum diverifikasi. Periksa kotak masuk email Anda untuk aktivasi."
                        .to_string()
                } else if matches!(status, 400 | 401 | 403) {
                    "Email atau kata sandi tidak valid. Periksa kembali kredensial Anda."
                        .to_string()
                } else if status == 429 {
                    "Terlalu banyak percobaan masuk. Coba kembali beberapa saat lagi.".to_string()
                } else {
                    format!("Layanan autentikasi sedang sibuk (HTTP {status}). Coba kembali nanti.")
                };
                set_auth_error.set(Some(msg));
                set_auth_busy.set(false);
                return;
            }

            let mut provider_jwt = sign_in_resp
                .headers()
                .get("set-auth-jwt")
                .filter(|v| is_jwt(v));

            if let Ok(val) = sign_in_resp.json::<Value>().await
                && provider_jwt.is_none()
            {
                provider_jwt = [
                    val.get("access_token").and_then(Value::as_str),
                    val.get("token").and_then(Value::as_str),
                    val.get("session")
                        .and_then(|s| s.get("access_token"))
                        .and_then(Value::as_str),
                    val.get("session")
                        .and_then(|s| s.get("token"))
                        .and_then(Value::as_str),
                ]
                .into_iter()
                .flatten()
                .find(|t| is_jwt(t))
                .map(str::to_string);
            }

            if provider_jwt.is_none() {
                let token_url = format!("{}/token", neon_auth_url());
                if let Ok(tok_resp) = Request::get(&token_url)
                    .credentials(web_sys::RequestCredentials::Include)
                    .send()
                    .await
                    && tok_resp.ok()
                    && let Ok(tok_val) = tok_resp.json::<Value>().await
                {
                    provider_jwt = tok_val
                        .get("token")
                        .and_then(Value::as_str)
                        .filter(|t| is_jwt(t))
                        .map(str::to_string);
                }
            }

            let Some(jwt) = provider_jwt else {
                set_auth_error.set(Some(
                    "Token verifikasi identitas tidak diterima. Coba masuk kembali.".to_string(),
                ));
                set_auth_busy.set(false);
                return;
            };

            let session_url = format!("{}/api/v1/managed/session", api_origin());
            match Request::post(&session_url)
                .header("Authorization", &format!("Bearer {jwt}"))
                .send()
                .await
            {
                Ok(resp) if resp.ok() => {
                    if let Ok(val) = resp.json::<Value>().await {
                        let token = val
                            .get("access_token")
                            .or_else(|| val.get("token"))
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let role = val
                            .get("session")
                            .and_then(|s| s.get("role_code"))
                            .or_else(|| val.get("role_code"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("STAFF")
                            .to_string();
                        let primary_room_id = val
                            .get("session")
                            .and_then(|s| i64_any(s, &["primary_room_id", "room_id"]))
                            .or_else(|| i64_any(&val, &["primary_room_id", "room_id"]));
                        if !token.is_empty() {
                            set_session.set(Some(LiveSession {
                                email: email.clone(),
                                role,
                                primary_room_id,
                                token: token.clone(),
                            }));
                            set_auth_password.set(String::new());
                            set_neon_status.set("Sesi aktif".to_string());
                            fetch_neon_catalog(token);
                            show_toast("Berhasil masuk ke AUREKA.");
                        } else {
                            set_auth_error
                                .set(Some("Token sesi tidak diterima dari server.".to_string()));
                        }
                    } else {
                        set_auth_error.set(Some(
                            "Respons autentikasi tidak dapat diproses.".to_string(),
                        ));
                    }
                }
                Ok(resp) => {
                    let status = resp.status();
                    let msg = if matches!(status, 401 | 403) {
                        "Email terverifikasi, namun akun belum terhubung atau aktif di AUREKA RSUD SSMA. Hubungi Komite PMKP."
                            .to_string()
                    } else if status == 429 {
                        "Terlalu banyak percobaan masuk. Coba kembali beberapa saat lagi."
                            .to_string()
                    } else {
                        format!("Gagal membuka sesi AUREKA (HTTP {status}). Coba kembali nanti.")
                    };
                    set_auth_error.set(Some(msg));
                }
                Err(_) => {
                    set_auth_error.set(Some(
                        "Tidak dapat menghubungi layanan sesi AUREKA. Periksa koneksi internet Anda."
                            .to_string(),
                    ));
                }
            }
            set_auth_busy.set(false);
        });
    };

    let do_signup = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let email = auth_email.get_untracked().trim().to_string();
        let password = auth_password.get_untracked();
        if !email.contains('@') || password.len() < 8 {
            set_auth_error.set(Some(
                "Masukkan email yang valid dan kata sandi minimal 8 karakter.".to_string(),
            ));
            return;
        }
        set_auth_busy.set(true);
        set_auth_error.set(None);
        set_auth_notice.set(None);
        spawn_local(async move {
            let derived_name = email
                .split('@')
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Pengguna AUREKA");
            let url = format!("{}/sign-up/email", neon_auth_url());
            let body = json!({
                "email": email,
                "password": password,
                "name": derived_name,
            });
            let req = Request::post(&url)
                .credentials(web_sys::RequestCredentials::Include)
                .header("Content-Type", "application/json")
                .body(body.to_string());
            match req {
                Ok(built) => match built.send().await {
                    Ok(resp) if resp.ok() => {
                        set_auth_password.set(String::new());
                        set_auth_notice.set(Some(
                            "Pendaftaran diterima. Periksa email Anda untuk verifikasi sebelum aktivasi Komite PMKP.".to_string(),
                        ));
                    }
                    Ok(resp) => {
                        let status = resp.status();
                        set_auth_error.set(Some(format!(
                            "Pendaftaran ditolak (HTTP {status}). Pastikan email belum terdaftar atau hubungi Komite PMKP."
                        )));
                    }
                    Err(_) => {
                        set_auth_error.set(Some(
                            "Tidak dapat menghubungi layanan autentikasi. Periksa koneksi internet Anda."
                                .to_string(),
                        ));
                    }
                },
                Err(_) => {
                    set_auth_error.set(Some("Gagal membentuk permintaan pendaftaran.".to_string()));
                }
            }
            set_auth_busy.set(false);
        });
    };

    let do_google_login = move |()| {
        if auth_busy.get_untracked() {
            return;
        }
        set_auth_busy.set(true);
        set_auth_error.set(None);
        set_auth_notice.set(Some("Membuka autentikasi Google…".to_string()));
        spawn_local(async move {
            let social_url = format!("{}/sign-in/social", neon_auth_url());
            let body = json!({
                "provider": "google",
                "callbackURL": oauth_callback_url(),
            });
            let req = Request::post(&social_url)
                .credentials(web_sys::RequestCredentials::Include)
                .header("Content-Type", "application/json")
                .body(body.to_string());
            let Ok(built) = req else {
                set_auth_notice.set(None);
                set_auth_error.set(Some(
                    "Gagal menyiapkan autentikasi Google. Coba kembali.".to_string(),
                ));
                set_auth_busy.set(false);
                return;
            };
            match built.send().await {
                Ok(resp) if resp.ok() => {
                    let redirect_url = resp
                        .json::<Value>()
                        .await
                        .ok()
                        .and_then(|v| v.get("url").and_then(Value::as_str).map(str::to_string))
                        .filter(|u| u.starts_with("https://"));
                    if let Some(target) = redirect_url {
                        if let Some(win) = web_sys::window() {
                            if win.location().assign(&target).is_err() {
                                set_auth_notice.set(None);
                                set_auth_error.set(Some(
                                    "Browser menolak pengalihan ke Google. Coba kembali."
                                        .to_string(),
                                ));
                                set_auth_busy.set(false);
                            }
                        } else {
                            set_auth_notice.set(None);
                            set_auth_busy.set(false);
                        }
                    } else {
                        set_auth_notice.set(None);
                        set_auth_error.set(Some(
                            "Tautan autentikasi Google tidak tersedia. Coba kembali.".to_string(),
                        ));
                        set_auth_busy.set(false);
                    }
                }
                Ok(resp) => {
                    let status = resp.status();
                    set_auth_notice.set(None);
                    let msg = if status == 429 {
                        "Terlalu banyak percobaan masuk. Coba kembali beberapa saat lagi."
                            .to_string()
                    } else {
                        "Layanan masuk dengan Google sedang tidak tersedia sementara. Gunakan email & kata sandi atau coba kembali."
                            .to_string()
                    };
                    set_auth_error.set(Some(msg));
                    set_auth_busy.set(false);
                }
                Err(_) => {
                    set_auth_notice.set(None);
                    set_auth_error.set(Some(
                        "Tidak dapat menghubungi layanan autentikasi Google. Periksa koneksi internet Anda."
                            .to_string(),
                    ));
                    set_auth_busy.set(false);
                }
            }
        });
    };

    let do_logout = move || {
        let tok = session.get_untracked().map(|s| s.token);
        session_remove("aureka-session-token");
        crate::shell::modal_host::clear_all_drafts();
        set_session.set(None);
        set_catalog.set(LiveCatalog::default());
        set_neon_status.set("Menunggu autentikasi".to_string());
        spawn_local(async move {
            if let Some(token) = tok {
                let url = format!("{}/api/v1/managed/logout", api_origin());
                let _ = Request::post(&url)
                    .header("Authorization", &format!("Bearer {token}"))
                    .send()
                    .await;
            }
            let sign_out_url = format!("{}/sign-out", neon_auth_url());
            if let Ok(req) = Request::post(&sign_out_url)
                .credentials(web_sys::RequestCredentials::Include)
                .header("Content-Type", "application/json")
                .body("{}")
            {
                let _ = req.send().await;
            }
        });
        show_toast("Anda telah keluar dari sesi AUREKA.");
    };

    view! {
        <a href="#main" class="skip-link">"Lewati ke konten utama"</a>

        {move || {
            let Some(active_sess) = session.get() else {
                return view! {
                    <GatewayScreen
                        theme=theme
                        mode=mode
                        on_select_theme=on_select_theme
                        on_select_mode=on_select_mode
                        auth_email=auth_email
                        set_auth_email=set_auth_email
                        auth_password=auth_password
                        set_auth_password=set_auth_password
                        auth_busy=auth_busy
                        auth_error=auth_error
                        auth_notice=auth_notice
                        on_login=Callback::new(do_login)
                        on_signup=Callback::new(do_signup)
                        on_google_login=Callback::new(do_google_login)
                    />
                }.into_any();
            };

            let is_sa = active_sess.is_superadmin();
            let user_room_id = active_sess.primary_room_id;
            let user_role = active_sess.role.clone();
            let user_email = active_sess.email.clone();
            let user_token = active_sess.token.clone();
            let user_role_label = if is_sa {
                "Superadmin".to_string()
            } else if user_role.trim().is_empty() {
                "Pengguna".to_string()
            } else {
                user_role.clone()
            };
            let user_display_name = if is_sa {
                "Superadmin".to_string()
            } else {
                let local = user_email.split('@').next().unwrap_or("").trim();
                let formatted = local
                    .split(['.', '_', '-'])
                    .filter(|w| !w.is_empty())
                    .map(|w| {
                        let mut chars = w.chars();
                        match chars.next() {
                            Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                            None => String::new(),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                if formatted.is_empty() {
                    user_role_label.clone()
                } else {
                    formatted
                }
            };

            view! {
                <div class="app aureka-shell">
                    <Sidebar
                        active_slug=active_slug
                        collapsed=sidebar_collapsed
                        mobile_open=sidebar_open
                        on_close_mobile=Callback::new(move |_| set_sidebar_open.set(false))
                        on_navigate=on_navigate
                    />

                    <div class="main aureka-main-col">
                        <Header
                            breadcrumb_group=breadcrumb_group
                            breadcrumb_page=breadcrumb_page
                            sidebar_collapsed=sidebar_collapsed
                            on_toggle_sidebar_desktop=Callback::new(move |_| toggle_sidebar_desktop())
                            on_toggle_sidebar_mobile=Callback::new(move |_| set_sidebar_open.update(|v| *v = !*v))
                            on_open_cmd=Callback::new(move |_| set_cmd_open.set(true))
                            selected_year=selected_year
                            on_select_year=on_select_year
                            unread_count=unread_count
                            on_mark_all_read=Callback::new(move |_| {
                                set_unread_count.set(0);
                            })
                            on_navigate=on_navigate
                            theme=theme
                            on_select_theme=on_select_theme
                            mode=mode
                            on_select_mode=on_select_mode
                            density=density
                            on_select_density=on_select_density
                            privacy_mode=privacy_mode
                            on_toggle_privacy=on_toggle_privacy
                            presentation_mode=presentation_mode
                            on_toggle_presentation=on_toggle_presentation
                            user_display_name=Signal::derive({
                                let dn = user_display_name.clone();
                                move || dn.clone()
                            })
                            user_role=Signal::derive({
                                let role_label = user_role_label.clone();
                                move || role_label.clone()
                            })
                            unit_label=Signal::derive(move || {
                                let cur = selected_unit.get();
                                if !cur.is_empty() {
                                    cur
                                } else if let Some(rid) = user_room_id {
                                    catalog
                                        .get()
                                        .rooms
                                        .into_iter()
                                        .find(|r| r.id == rid)
                                        .map(|r| r.name)
                                        .unwrap_or_else(|| format!("Ruang {rid}"))
                                } else {
                                    "Semua Unit".to_string()
                                }
                            })
                            status_summary=Signal::derive(move || {
                                let cat = catalog.get();
                                let units = if cat.rooms.is_empty() { 38 } else { cat.rooms.len() };
                                let inds = if cat.profiles.is_empty() { 380 } else { cat.profiles.len() };
                                format!("Sistem aktif · {units} unit · {inds} indikator")
                            })
                            on_request_logout=Callback::new(move |_| set_logout_confirm_open.set(true))
                        />

                        {
                            let (active_tab, set_active_tab) = signal(String::new());
                            let (active_subtab, set_active_subtab) = signal("inm".to_string());
                            let (form_modal_open, set_form_modal_open) = signal(false);
                            let current_tabs = Signal::derive(move || tabs_for_slug(&route.get().slug));
                            let resolved_tab = Signal::derive(move || {
                                let tabs = current_tabs.get();
                                let cur = active_tab.get();
                                if tabs.iter().any(|t| t.id == cur) {
                                    cur
                                } else if route.get().slug == "realcost"
                                    && tabs.iter().any(|t| t.id == "realcost")
                                {
                                    "realcost".to_string()
                                } else {
                                    tabs.first().map(|t| t.id.clone()).unwrap_or_default()
                                }
                            });
                            let current_subtabs = Signal::derive(move || {
                                subtabs_for_route(&route.get().slug, &resolved_tab.get())
                            });
                            let active_modal_spec = Signal::derive(move || {
                                modal_for_route(&route.get().slug, &resolved_tab.get())
                            });

                            let domain_view = move |title: &'static str,
                                                    status_badge: &'static str,
                                                    scope_note: &'static str| {
                                view! {
                                    <div class="aureka-kpi-strip" role="region" aria-label="Ringkasan KPI">
                                        <div class="aureka-kpi-card">
                                            <span class="aureka-kpi-label">"Status Layanan"</span>
                                            <span class="aureka-kpi-value">"Aktif"</span>
                                        </div>
                                        <div class="aureka-kpi-card">
                                            <span class="aureka-kpi-label">"Periode Aktif"</span>
                                            <span class="aureka-kpi-value tabular-nums">{move || selected_year.get()}</span>
                                        </div>
                                    </div>
                                    <section class="card aureka-domain-card">
                                        <div class="aureka-domain-card-head">
                                            <h2>{title}</h2>
                                            <span class="chip info">{status_badge}</span>
                                        </div>
                                        <p class="aureka-domain-card-desc">{scope_note}</p>
                                    </section>
                                }
                                .into_any()
                            };

                            view! {
                                <Show when=move || !current_tabs.get().is_empty()>
                                    <div class="aureka-subtab-wrap">
                                        <nav
                                            class="aureka-subtab-bar"
                                            role="tablist"
                                            aria-label="Navigasi tab modul"
                                        >
                                        {move || {
                                            current_tabs.get().into_iter().map(|tab| {
                                                let tab_id_active = tab.id.clone();
                                                let tab_id_click = tab.id.clone();
                                                view! {
                                                    <button
                                                        type="button"
                                                        role="tab"
                                                        class="aureka-subtab"
                                                        class:active=move || resolved_tab.get() == tab_id_active
                                                        on:click=move |_| set_active_tab.set(tab_id_click.clone())
                                                    >
                                                        {tab.label}
                                                    </button>
                                                }
                                            }).collect_view()
                                        }}
                                        </nav>
                                    </div>
                                </Show>

                                <Show when=move || !current_subtabs.get().is_empty()>
                                    <nav
                                        class="aureka-subtab-secondary"
                                        role="tablist"
                                        aria-label="Sub-tab capaian indikator"
                                    >
                                        {move || {
                                            current_subtabs.get().into_iter().map(|st| {
                                                let st_active = st.id.clone();
                                                let st_click = st.id.clone();
                                                view! {
                                                    <button
                                                        type="button"
                                                        role="tab"
                                                        class="aureka-subtab-pill"
                                                        class:active=move || active_subtab.get() == st_active
                                                        on:click=move |_| set_active_subtab.set(st_click.clone())
                                                    >
                                                        {st.label}
                                                    </button>
                                                }
                                            }).collect_view()
                                        }}
                                    </nav>
                                </Show>

                                <FormModalHost
                                    spec=active_modal_spec
                                    open=form_modal_open
                                    on_close=Callback::new(move |_| set_form_modal_open.set(false))
                                />

                                <main id="main" class="canvas aureka-canvas" tabindex="-1">
                                    {move || {
                                        let slug_now = route.get().slug;
                                        let show_unit_select = is_sa
                                            && matches!(slug_now.as_str(), "dashboard" | "spm");
                                        let has_modal = active_modal_spec.get().is_some();
                                        (show_unit_select || has_modal).then(|| view! {
                                            <div class="aureka-page-action-bar">
                                                <Show when=move || show_unit_select>
                                                    <div class="context-bar" role="region" aria-label="Filter unit kerja" style="flex:1;margin:0">
                                                        <div class="ctx-chips">
                                                        {move || {
                                                            let cat = catalog.get();
                                                            let mut opts: Vec<SelectOption> = Vec::new();
                                                            opts.push(SelectOption {
                                                                value: "Semua Unit".to_string(),
                                                                label: format!("Semua Unit ({} unit)", cat.rooms.len()),
                                                                dot_class: Some("info".to_string()),
                                                            });
                                                            for rm in &cat.rooms {
                                                                opts.push(SelectOption {
                                                                    value: rm.name.clone(),
                                                                    label: rm.name.clone(),
                                                                    dot_class: Some("success".to_string()),
                                                                });
                                                            }
                                                            view! {
                                                                <NativeSelect
                                                                    id="workspace-unit-select"
                                                                    aria_label="Pilih Unit"
                                                                    options=opts
                                                                    value=selected_unit
                                                                    on_change=on_select_unit
                                                                />
                                                            }
                                                        }}
                                                        </div>
                                                    </div>
                                                </Show>
                                                <Show when=move || active_modal_spec.get().is_some()>
                                                    <button
                                                        type="button"
                                                        class="btn primary"
                                                        on:click=move |_| set_form_modal_open.set(true)
                                                    >
                                                        {move || active_modal_spec.get().map(|m| m.action_label).unwrap_or_default()}
                                                    </button>
                                                </Show>
                                            </div>
                                        })
                                    }}

                                    {move || {
                                        let r = route.get();
                                        let tab = resolved_tab.get();
                                        match r.slug.as_str() {
                                            "dashboard-exec" => domain_view(
                                                "Ringkasan Eksekutif",
                                                "Dalam persiapan integrasi",
                                                "Ringkasan eksekutif capaian mutu, keselamatan pasien, dan kinerja rumah sakit periode berjalan.",
                                            ),
                                            "patients-overview" => {
                                                let rooms_vec: Vec<(i64, String)> = catalog
                                                    .get()
                                                    .rooms
                                                    .into_iter()
                                                    .map(|rm| (rm.id, rm.name))
                                                    .collect();
                                                view! {
                                                    <crate::patient_register_workspace::PatientRegisterOverview
                                                        api_origin=api_origin().to_string()
                                                        auth_token=user_token.clone()
                                                        rooms=rooms_vec
                                                        is_superadmin=is_sa
                                                        default_room_id=user_room_id
                                                        synced_year=selected_year
                                                        synced_unit=selected_unit
                                                    />
                                                }
                                                .into_any()
                                            }
                                            "clinical-overview" => domain_view(
                                                "Ikhtisar Kinerja Klinis",
                                                "Dalam persiapan integrasi",
                                                "Ringkasan kepatuhan Clinical Pathway, audit pelayanan kedokteran, dan evaluasi kinerja klinis (OPPE/FPPE).",
                                            ),
                                            "pmkp-overview" => domain_view(
                                                "Ikhtisar Mutu & Keselamatan (PMKP)",
                                                "Dalam persiapan integrasi",
                                                "Ikhtisar terpadu indikator mutu (INM, IMPRS, IMPU), insiden keselamatan pasien, dan profil risiko.",
                                            ),
                                            "ops-overview" => domain_view(
                                                "Ikhtisar Operasional & SDM",
                                                "Dalam persiapan integrasi",
                                                "Ringkasan capaian Standar Pelayanan Minimal (SPM) dan sebaran sumber daya manusia.",
                                            ),
                                            "diklat-overview" => domain_view(
                                                "Ikhtisar Diklat & Kompetensi",
                                                "Dalam persiapan integrasi",
                                                "Ringkasan pengembangan profesi, peserta didik, dan register sertifikat otomatis AUREKA.",
                                            ),
                                            "gov-overview" => domain_view(
                                                "Ikhtisar Tata Kelola & Regulasi",
                                                "Dalam persiapan integrasi",
                                                "Ringkasan status Surat Keputusan (SK), Prosedur Operasional (SPO), dan profil rumah sakit.",
                                            ),
                                            "exec-overview" => domain_view(
                                                "Ikhtisar Direksi & Dewas",
                                                "Dalam persiapan integrasi",
                                                "Ringkasan disposisi pimpinan, progres tindak lanjut, dan hasil evaluasi tindak lanjut.",
                                            ),
                                            "settings-system" => view! {
                                                <section class="card" style="max-width:640px;padding:20px">
                                                    <h2 style="margin:0 0 12px;font-size:17px">"Preferensi Sistem"</h2>
                                                    <ToggleSwitch
                                                        label="Mode Kerapatan Ringkas"
                                                        description="Mengurangi jarak vertikal pada tabel dan daftar kerja."
                                                        checked=compact_density
                                                        on_toggle=Callback::new(move |v| set_compact_density.set(v))
                                                    />
                                                    <div style="margin-top:16px;font-size:12.5px;color:var(--muted)">
                                                        <div>{format!("Peran Aktif: {user_role_label}")}</div>
                                                        <div>{move || format!("Status Layanan: {}", neon_status.get())}</div>
                                                    </div>
                                                </section>
                                            }.into_any(),
                                            "patient-directory" => {
                                                let rooms_vec: Vec<(i64, String)> = catalog
                                                    .get()
                                                    .rooms
                                                    .into_iter()
                                                    .map(|rm| (rm.id, rm.name))
                                                    .collect();
                                                view! {
                                                    <crate::patient_register_workspace::PatientDirectoryLive
                                                        api_origin=api_origin().to_string()
                                                        auth_token=user_token.clone()
                                                        rooms=rooms_vec
                                                        is_superadmin=is_sa
                                                        default_room_id=user_room_id
                                                        synced_year=selected_year
                                                        synced_unit=selected_unit
                                                    />
                                                }
                                                .into_any()
                                            }
                                            "patient-patterns" | "realcost" => {
                                                let rooms_vec: Vec<(i64, String)> = catalog
                                                    .get()
                                                    .rooms
                                                    .into_iter()
                                                    .map(|rm| (rm.id, rm.name))
                                                    .collect();
                                                let section = if r.slug == "realcost" && tab.is_empty() {
                                                    "realcost".to_string()
                                                } else {
                                                    tab
                                                };
                                                view! {
                                                    <crate::patient_register_workspace::PatientPatternsLive
                                                        section=section
                                                        api_origin=api_origin().to_string()
                                                        auth_token=user_token.clone()
                                                        rooms=rooms_vec
                                                        is_superadmin=is_sa
                                                        default_room_id=user_room_id
                                                        synced_year=selected_year
                                                        synced_unit=selected_unit
                                                    />
                                                }
                                                .into_any()
                                            }
                                            "clinical-pathway" => {
                                                if tab == "ppk" {
                                                    domain_view(
                                                        "Panduan Praktek Klinis",
                                                        "Dalam persiapan integrasi",
                                                        "Kelola dan pantau Panduan Praktik Klinis (PPK) RSUD Sultan Syarif Mohamad Alkadrie.",
                                                    )
                                                } else {
                                                    view! { <crate::clinical_workspace::ClinicalWorkspace slug=r.id.clone() search=clinical_search/> }.into_any()
                                                }
                                            }
                                            "clinical-death" => view! {
                                                <crate::clinical_audit_workspace::ClinicalAuditWorkspace section=tab production=true/>
                                            }.into_any(),
                                            "clinical-performance" => match tab.as_str() {
                                                "oppe" => domain_view(
                                                    "Formulir OPPE",
                                                    "Dalam persiapan integrasi",
                                                    "Kelola formulir penilaian kinerja klinis berkelanjutan (OPPE) staf medis RSUD Sultan Syarif Mohamad Alkadrie.",
                                                ),
                                                "fppe" => view! {
                                                    <crate::workforce_workspace::WorkforceWorkspace section="fppe".to_string() production=true/>
                                                }.into_any(),
                                                _ => domain_view(
                                                    "Direktori Kinerja Klinis",
                                                    "Dalam persiapan integrasi",
                                                    "Pantau rekapitulasi evaluasi kinerja klinis (OPPE dan FPPE) staf medis secara berkala.",
                                                ),
                                            },
                                            "safety" => view! {
                                                <crate::safety_workspace::SafetyWorkspace
                                                    section=tab
                                                    is_superadmin=is_sa
                                                    api_origin=api_origin().to_string()
                                                    auth_token=active_sess.token.clone()
                                                    default_unit=selected_unit.get_untracked()
                                                    production=true
                                                />
                                            }.into_any(),
                                            "risk" => view! {
                                                <crate::risk_workspace::RiskWorkspace/>
                                            }.into_any(),
                                            "secretariat" => {
                                                let is_surat = tab == "surat";
                                                view! {
                                                    <crate::secretariat_workspace::SecretariatWorkspace invitations=is_surat production=true/>
                                                }
                                                .into_any()
                                            }
                                            "executive-disposisi" => domain_view(
                                                "Disposisi Direktur dan Dewan Pengawas",
                                                "Dalam persiapan integrasi",
                                                "Catat dan pantau disposisi Direktur serta Dewan Pengawas beserta status tindak lanjutnya.",
                                            ),
                                            "program-rtl" => view! {
                                                <crate::program_workspace::ProgramWorkspace section="programs".to_string() production=true/>
                                            }.into_any(),
                                            "executive-rtl" => view! {
                                                <crate::program_workspace::ProgramWorkspace section="rtl".to_string() production=true/>
                                            }.into_any(),
                                            "staff" => view! {
                                                <crate::workforce_workspace::WorkforceWorkspace section=tab production=true/>
                                            }.into_any(),
                                            "training-iht" => match tab.as_str() {
                                                "training" => view! {
                                                    <crate::workforce_workspace::WorkforceWorkspace section="training".to_string() production=true/>
                                                }.into_any(),
                                                _ => domain_view(
                                                    "Pelatihan Lainnya",
                                                    "Dalam persiapan integrasi",
                                                    "Kelola kegiatan pelatihan eksternal dan pengembangan kompetensi staf rumah sakit.",
                                                ),
                                            },
                                            "training-orientation" => match tab.as_str() {
                                                "orientation" => view! {
                                                    <crate::workforce_workspace::WorkforceWorkspace section="orientation".to_string() production=true/>
                                                }.into_any(),
                                                "students" => domain_view(
                                                    "Direktori Mahasiswa",
                                                    "Dalam persiapan integrasi",
                                                    "Kelola direktori peserta didik, mahasiswa praktik, dan rotasi klinis di RSUD Sultan Syarif Mohamad Alkadrie.",
                                                ),
                                                _ => domain_view(
                                                    "Pendidikan dan Penelitian",
                                                    "Dalam persiapan integrasi",
                                                    "Pantau kegiatan pendidikan klinis, penelitian, dan evaluasi pembelajaran di rumah sakit.",
                                                ),
                                            },
                                            "certificates" => domain_view(
                                                "Direktori Sertifikat",
                                                "Dalam persiapan integrasi",
                                                "Register sertifikat pelatihan dan orientasi yang diterbitkan secara terpusat di AUREKA.",
                                            ),
                                            "regulasi-sk" => match tab.as_str() {
                                                "form-sk" => domain_view(
                                                    "Formulir SK Direktur",
                                                    "Dalam persiapan integrasi",
                                                    "Catat dan arsipkan Surat Keputusan (SK) Direktur RSUD Sultan Syarif Mohamad Alkadrie.",
                                                ),
                                                _ => domain_view(
                                                    "Direktori SK Direktur",
                                                    "Dalam persiapan integrasi",
                                                    "Kelola dan telusuri direktori Surat Keputusan (SK) Direktur yang berlaku.",
                                                ),
                                            },
                                            "regulasi-spo" => match tab.as_str() {
                                                "form-spo" => domain_view(
                                                    "Formulir SPO",
                                                    "Dalam persiapan integrasi",
                                                    "Susun dan catat Standar Prosedur Operasional (SPO) unit kerja secara terkendali.",
                                                ),
                                                _ => domain_view(
                                                    "Direktori SPO",
                                                    "Dalam persiapan integrasi",
                                                    "Kelola dan telusuri direktori Standar Prosedur Operasional (SPO) aktif lintas unit.",
                                                ),
                                            },
                                            "regulasi-profil" => match tab.as_str() {
                                                "profil-rs" => domain_view(
                                                    "Profil Rumah Sakit",
                                                    "Dalam persiapan integrasi",
                                                    "Informasi profil institusi, layanan unggulan, dan struktur unit kerja RSUD Sultan Syarif Mohamad Alkadrie.",
                                                ),
                                                "profil-mutu" => domain_view(
                                                    "Profil Indikator Mutu",
                                                    "Dalam persiapan integrasi",
                                                    "Kelola profil definisi operasional, numerator, denominator, dan target indikator mutu.",
                                                ),
                                                _ => domain_view(
                                                    "Profil Risiko",
                                                    "Dalam persiapan integrasi",
                                                    "Pantau profil risiko rumah sakit, tingkat paparan, dan prioritas mitigasi lintas unit.",
                                                ),
                                            },
                                            "insights" => view! {
                                                <crate::insights_workspace::InsightsWorkspace production=true/>
                                            }.into_any(),
                                            "nara" => view! {
                                                <crate::nara_workspace::NaraWorkspace production=true/>
                                            }.into_any(),
                                            "settings-account" => view! {
                                                <crate::account_workspace::AccountWorkspace
                                                    section="profile".to_string()
                                                    production=true
                                                    user_display_name=user_display_name.clone()
                                                    user_email=user_email.clone()
                                                    user_role=user_role_label.clone()
                                                    unit_label=selected_unit.get_untracked()
                                                />
                                            }.into_any(),
                                            "dashboard" if tab == "pelaporan-unit" => view! {
                                                <crate::insights_workspace::InsightsWorkspace production=true/>
                                            }.into_any(),
                                            "quality" => {
                                                let rooms_sig = Signal::derive(move || {
                                                    catalog
                                                        .get()
                                                        .rooms
                                                        .into_iter()
                                                        .map(|rm| crate::quality_logbook_workspace::RoomEntry {
                                                            id: rm.id,
                                                            name: rm.name,
                                                        })
                                                        .collect::<Vec<_>>()
                                                });
                                                let profiles_sig = Signal::derive(move || {
                                                    let cat = catalog.get();
                                                    cat.profiles
                                                        .into_iter()
                                                        .map(|p| {
                                                            let rname = if p.room_name.is_empty() {
                                                                p.room_id
                                                                    .and_then(|rid| cat.rooms.iter().find(|r| r.id == rid).map(|r| r.name.clone()))
                                                                    .unwrap_or_default()
                                                            } else {
                                                                p.room_name
                                                            };
                                                            crate::quality_logbook_workspace::QualityProfileItem {
                                                                id: p.id,
                                                                code: p.code,
                                                                name: p.name,
                                                                category: p.category,
                                                                target: p.target,
                                                                target_operator: p.target_operator,
                                                                target_value: p.target_value,
                                                                room_id: p.room_id,
                                                                room_name: rname,
                                                                profile_year: p.profile_year,
                                                                measurement_grain: p.measurement_grain,
                                                                numerator_definition: p.numerator_definition,
                                                                denominator_definition: p.denominator_definition,
                                                                options_json: p.options_json,
                                                                schema_json: p.schema_json,
                                                                imported_summary: p.imported_summary,
                                                            }
                                                        })
                                                        .collect::<Vec<_>>()
                                                });
                                                let tok_reload = user_token.clone();
                                                let tok_ws = user_token.clone();
                                                let origin_ws = api_origin().to_string();
                                                view! {
                                                    <crate::quality_logbook_workspace::QualityLogbookWorkspace
                                                        tab=tab
                                                        rooms=rooms_sig
                                                        profiles=profiles_sig
                                                        selected_year=selected_year
                                                        on_select_year=on_select_year
                                                        selected_unit=selected_unit
                                                        on_select_unit=on_select_unit
                                                        is_superadmin=is_sa
                                                        user_room_id=user_room_id
                                                        api_origin=origin_ws
                                                        user_token=tok_ws
                                                        catalog_loading=catalog_loading
                                                        on_reload=Callback::new(move |_| fetch_neon_catalog(tok_reload.clone()))
                                                    />
                                                }.into_any()
                                            }
                                    slug => {
                                        let (_, page_title) = breadcrumb_for_slug(slug);
                                        let cat = catalog.get();
                                        let loading = catalog_loading.get();
                                        let tok_reload = user_token.clone();
                                        let sess_email = user_email.clone();
                                        let sess_role = user_role.clone();
                                        let yr_num = selected_year.get().parse::<i64>().ok();
                                        let cur_unit = selected_unit.get();

                                        // Determine active room_id scope:
                                        // Superadmin can view all ("Semua Unit") or any chosen room.
                                        // Non-superadmin is strictly scoped to primary_room_id.
                                        let active_room_id: Option<i64> = if is_sa {
                                            if cur_unit == "Semua Unit" {
                                                None
                                            } else {
                                                cat.rooms.iter().find(|rm| rm.name == cur_unit).map(|rm| rm.id)
                                            }
                                        } else {
                                            user_room_id
                                        };

                                        let filter_ind = |list: &[CatalogIndicator]| -> Vec<CatalogIndicator> {
                                            list.iter()
                                                .filter(|it| {
                                                    let year_ok = match (yr_num, it.profile_year) {
                                                        (Some(y), Some(py)) => y == py,
                                                        _ => true,
                                                    };
                                                    let room_ok = match active_room_id {
                                                        None => true,
                                                        Some(rid) => it.room_id.is_none() || it.room_id == Some(rid),
                                                    };
                                                    year_ok && room_ok
                                                })
                                                .cloned()
                                                .collect()
                                        };

                                        let scoped_profiles = filter_ind(&cat.profiles);
                                        let scoped_spm = filter_ind(&cat.spm);
                                        let scoped_mappings: Vec<NeonMapping> = cat
                                            .mappings
                                            .iter()
                                            .filter(|m| {
                                                let year_ok = match (yr_num, m.profile_year) {
                                                    (Some(y), Some(py)) => y == py,
                                                    _ => true,
                                                };
                                                let room_ok = match active_room_id {
                                                    None => true,
                                                    Some(rid) => m.room_id.is_none() || m.room_id == Some(rid),
                                                };
                                                year_ok && room_ok
                                            })
                                            .cloned()
                                            .collect();

                                        let q_text = ws_query.get().trim().to_lowercase();
                                        let rows: Vec<CatalogIndicator> = (if slug == "spm" {
                                            scoped_spm.clone()
                                        } else {
                                            scoped_profiles.clone()
                                        })
                                        .into_iter()
                                        .filter(|it| {
                                            q_text.is_empty()
                                                || it.code.to_lowercase().contains(&q_text)
                                                || it.name.to_lowercase().contains(&q_text)
                                                || it.category.to_lowercase().contains(&q_text)
                                        })
                                        .collect();
                                        let show_kpis = slug == "dashboard";
                                        let show_all_units_table = is_sa && slug == "dashboard" && active_room_id.is_none();

                                        view! {
                                            <section class="card">
                                                <div style="display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap">
                                                    <div>
                                                        <h2>{page_title}</h2>
                                                        <p class="hint" style="margin-top:4px">
                                                            {format!("{} ({}) • Unit: {} • Tahun: {}", sess_email, sess_role, cur_unit, selected_year.get())}
                                                        </p>
                                                    </div>
                                                    <div class="actions">
                                                        <input
                                                            type="search"
                                                            class="aureka-ws-search"
                                                            placeholder="Filter kode atau indikator…"
                                                            aria-label="Filter indikator"
                                                            prop:value=move || ws_query.get()
                                                            on:input=move |ev| set_ws_query.set(event_target_value(&ev))
                                                        />
                                                        <button
                                                            type="button"
                                                            class="aureka-btn aureka-btn-secondary"
                                                            on:click=move |_| fetch_neon_catalog(tok_reload.clone())
                                                        >
                                                            "Muat Ulang Data"
                                                        </button>
                                                    </div>
                                                </div>

                                                {show_kpis.then(|| view! {
                                                    <div class="portal-grid">
                                                        <div class="portal-card">
                                                            <strong>{if is_sa { "Total Unit Kerja" } else { "Unit Anda" }}</strong>
                                                            <div class="portal-value">{if is_sa { cat.rooms.len() } else { 1 }}</div>
                                                        </div>
                                                        <div class="portal-card">
                                                            <strong>"Indikator Mutu"</strong>
                                                            <div class="portal-value">{scoped_profiles.len()}</div>
                                                        </div>
                                                        <div class="portal-card">
                                                            <strong>"Indikator SPM"</strong>
                                                            <div class="portal-value">{scoped_spm.len()}</div>
                                                        </div>
                                                        <div class="portal-card">
                                                            <strong>"Pemetaan Kolom"</strong>
                                                            <div class="portal-value">{scoped_mappings.len()}</div>
                                                        </div>
                                                    </div>
                                                })}

                                                {show_all_units_table.then(|| {
                                                    let rooms_list = cat.rooms.clone();
                                                    let profs_all = scoped_profiles.clone();
                                                    let spm_all = scoped_spm.clone();
                                                    let maps_all = scoped_mappings.clone();
                                                    view! {
                                                        <div style="display:flex;flex-direction:column;gap:10px">
                                                            <h3>{format!("Daftar {} Unit RSUD SSMA · Tahun {}", rooms_list.len(), selected_year.get())}</h3>
                                                            <div class="table-scroll" style="max-height:360px">
                                                                <table class="portal-table">
                                                                    <thead>
                                                                        <tr>
                                                                            <th>"ID"</th>
                                                                            <th>"Nama Unit"</th>
                                                                            <th>"Indikator Mutu"</th>
                                                                            <th>"SPM"</th>
                                                                            <th>"Pemetaan"</th>
                                                                            <th>"Aksi"</th>
                                                                        </tr>
                                                                    </thead>
                                                                    <tbody>
                                                                        {rooms_list.into_iter().map(|rm| {
                                                                            let p_cnt = profs_all.iter().filter(|p| p.room_id == Some(rm.id)).count();
                                                                            let s_cnt = spm_all.iter().filter(|s| s.room_id == Some(rm.id)).count();
                                                                            let m_cnt = maps_all.iter().filter(|m| m.room_id == Some(rm.id)).count();
                                                                            let rname_click = rm.name.clone();
                                                                            let rname_logbook = rm.name.clone();
                                                                            view! {
                                                                                <tr>
                                                                                    <td class="mono tabular-nums">{rm.id}</td>
                                                                                    <td><strong>{rm.name}</strong></td>
                                                                                    <td class="tabular-nums">{p_cnt}</td>
                                                                                    <td class="tabular-nums">{s_cnt}</td>
                                                                                    <td class="tabular-nums">{m_cnt}</td>
                                                                                    <td style="white-space:nowrap">
                                                                                        <button
                                                                                            type="button"
                                                                                            class="aureka-link-btn"
                                                                                            on:click=move |_| on_select_unit.run(rname_click.clone())
                                                                                        >
                                                                                            "Filter Unit"
                                                                                        </button>
                                                                                        {" · "}
                                                                                        <button
                                                                                            type="button"
                                                                                            class="aureka-link-btn"
                                                                                            on:click=move |_| {
                                                                                                on_select_unit.run(rname_logbook.clone());
                                                                                                on_navigate.run(("quality".to_string(), None));
                                                                                            }
                                                                                        >
                                                                                            "Buka Logbook"
                                                                                        </button>
                                                                                    </td>
                                                                                </tr>
                                                                            }
                                                                        }).collect_view()}
                                                                    </tbody>
                                                                </table>
                                                            </div>
                                                        </div>
                                                    }
                                                })}

                                                {if loading {
                                                    view! {
                                                        <div class="empty-state">
                                                            <p>"Memuat katalog indikator…"</p>
                                                        </div>
                                                    }.into_any()
                                                } else if rows.is_empty() {
                                                    view! {
                                                        <div class="empty-state">
                                                            <Icon name="file-text" size=20/>
                                                            <h3 style="margin:8px 0 4px;font-size:15px">"Belum ada indikator untuk unit & tahun ini"</h3>
                                                            <p class="hint">"Pilih unit/tahun lain atau klik 'Muat Ulang Data'."</p>
                                                        </div>
                                                    }.into_any()
                                                } else {
                                                    view! {
                                                        <div class="table-scroll">
                                                            <table class="portal-table">
                                                                <thead>
                                                                    <tr>
                                                                        <th>"Kode"</th>
                                                                        <th>"Indikator"</th>
                                                                        <th>"Kategori"</th>
                                                                        <th>"Target"</th>
                                                                    </tr>
                                                                </thead>
                                                                <tbody>
                                                                    {rows.into_iter().map(|it| view! {
                                                                        <tr>
                                                                            <td class="mono">{it.code}</td>
                                                                            <td>{it.name}</td>
                                                                            <td>{it.category}</td>
                                                                            <td class="tabular-nums">{it.target}</td>
                                                                        </tr>
                                                                    }).collect_view()}
                                                                </tbody>
                                                            </table>
                                                        </div>
                                                    }.into_any()
                                                }}
                                            </section>
                                        }.into_any()
                                    }
                                }
                            }}
                                </main>
                            }
                        }
                    </div>
                </div>
            }.into_any()
        }}

        <CommandPalette
            open=cmd_open
            query=cmd_query
            set_query=set_cmd_query
            items=cmd_items
            on_close=Callback::new(move |_| {
                set_cmd_open.set(false);
                set_cmd_query.set(String::new());
            })
            on_execute=Callback::new(move |action: CommandAction| match action {
                CommandAction::Navigate(slug, id) => navigate(&slug, id.as_deref()),
                CommandAction::SetTheme(t) => on_select_theme.run(t),
                CommandAction::SetMode(m) => on_select_mode.run(m),
                CommandAction::SetYear(y) => on_select_year.run(y),
                CommandAction::SetDensity(d) => on_select_density.run(d),
                CommandAction::TogglePrivacy => {
                    on_toggle_privacy.run(!privacy_mode.get_untracked());
                }
                CommandAction::TogglePresentation => {
                    on_toggle_presentation.run(!presentation_mode.get_untracked());
                }
                CommandAction::ToggleSidebar => toggle_sidebar_desktop(),
            })
        />

        <ContextMenu
            state=context_menu
            on_close=Callback::new(move |_| set_context_menu.set(None))
            on_action=Callback::new(move |act: String| {
                show_toast(&format!("Aksi dijalankan: {act}"));
            })
        />

        <ConfirmModal
            open=logout_confirm_open
            title="Keluar dari Sesi AUREKA?"
            message="Pastikan seluruh perubahan indikator dan catatan mutu telah tersimpan sebelum keluar."
            confirm_label="Keluar Sesi"
            cancel_label="Batal"
            danger=true
            on_confirm=Callback::new(move |_| {
                set_logout_confirm_open.set(false);
                do_logout();
            })
            on_cancel=Callback::new(move |_| set_logout_confirm_open.set(false))
        />

        <Toast
            message=toast
            on_dismiss=Callback::new(move |_| set_toast.set(None))
        />
    }
}
