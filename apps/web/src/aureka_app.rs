#![allow(dead_code)]

use leptos::prelude::*;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use web_sys::wasm_bindgen::JsCast;
use web_sys::wasm_bindgen::closure::Closure;

const DATA_JSON: &str = include_str!("../data.json");
const ICONS_JSON: &str = include_str!("../icons.json");

const UNITS: &[&str] = &[
    "Semua Unit",
    "IGD",
    "ICU",
    "Melati",
    "Mawar",
    "KSM Bedah",
    "Rawat Inap",
    "Rawat Jalan",
    "Farmasi",
    "Laboratorium",
    "Komite PPI",
    "Komite Mutu",
];

const YEARS: &[&str] = &["2026", "2025", "2024"];

const THEMES: &[(&str, &str)] = &[
    ("alkadrie", "Alkadrie"),
    ("minimalis", "Minimalis"),
    ("modern", "Modern"),
];

const MODES: &[(&str, &str)] = &[
    ("light", "Terang"),
    ("dark", "Gelap"),
    ("system", "Sistem"),
];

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
    matches!(
        slug,
        "dashboard"
            | "patient-directory"
            | "patient-patterns"
            | "realcost"
            | "clinical-pathway"
            | "clinical-death"
            | "secretariat"
            | "quality"
            | "safety"
            | "risk"
            | "spm"
            | "staff"
            | "training-iht"
            | "training-orientation"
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

pub fn navigate(slug: &str, id: Option<&str>) {
    if let Some(w) = web_sys::window() {
        let target = match id {
            Some(i) if !i.is_empty() => format!("#/{slug}/{i}"),
            _ => format!("#/{slug}"),
        };
        let _ = w.location().set_hash(&target);
    }
}

fn unwrap_array(v: &Value) -> Vec<Value> {
    if let Some(arr) = v.as_array() {
        return arr.clone();
    }
    if let Some(arr) = v.get("value").and_then(|x| x.as_array()) {
        return arr.clone();
    }
    Vec::new()
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| match x {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(if *b { "Ya".to_string() } else { "Tidak".to_string() }),
            _ => None,
        })
        .unwrap_or_default()
}

fn storage_get(key: &str) -> Option<String> {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(key).ok().flatten())
}

fn storage_set(key: &str, val: &str) {
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.set_item(key, val);
    }
}

fn resolve_mode(mode: &str) -> &'static str {
    match mode {
        "dark" => "dark",
        "light" => "light",
        _ => {
            let prefers_dark = web_sys::window()
                .and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten())
                .map(|m| m.matches())
                .unwrap_or(false);
            if prefers_dark { "dark" } else { "light" }
        }
    }
}

fn apply_theme_and_mode(theme: &str, mode: &str) {
    let valid_theme = match theme {
        "minimalis" | "modern" | "alkadrie" => theme,
        _ => "alkadrie",
    };
    let resolved = resolve_mode(mode);
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let _ = el.set_attribute("data-theme", valid_theme);
        let _ = el.set_attribute("data-mode", resolved);
    }
}

fn icon_svg(icons: &HashMap<String, String>, name: &str) -> String {
    let path = icons
        .get(name)
        .map(|s| s.as_str())
        .unwrap_or("<circle cx=\"12\" cy=\"12\" r=\"9\"/>");
    format!(
        "<svg class=\"icon\" viewBox=\"0 0 24 24\" width=\"18\" height=\"18\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.9\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\">{path}</svg>"
    )
}

fn matches_unit(text: &str, selected_unit: &str) -> bool {
    if selected_unit == "Semua Unit" {
        return true;
    }
    text.to_lowercase().contains(&selected_unit.to_lowercase())
}

fn badge_tone_class(status: &str) -> &'static str {
    match status {
        "danger" | "error" | "critical" => "danger",
        "warning" | "warn" => "warning",
        "success" | "good" | "ok" => "success",
        "info" => "info",
        _ => "neutral",
    }
}

fn status_pill_html(status: &str, text: &str) -> AnyView {
    let cls = format!("chip {}", badge_tone_class(status));
    view! { <span class=cls>{text.to_string()}</span> }.into_any()
}

fn spark_bars(values: &[Value]) -> AnyView {
    let nums: Vec<f64> = values
        .iter()
        .filter_map(|v| v.as_f64())
        .collect();
    let max = nums.iter().copied().fold(1.0_f64, f64::max);
    view! {
        <div class="spark" aria-hidden="true">
            {nums.into_iter().map(|n| {
                let pct = ((n / max) * 100.0).clamp(15.0, 100.0);
                let style = format!("height:{pct:.0}%");
                view! { <i style=style></i> }
            }).collect_view()}
        </div>
    }.into_any()
}

#[component]
pub fn AurekaApp() -> impl IntoView {
    let data: Value = serde_json::from_str(DATA_JSON).unwrap_or(Value::Null);
    let icons: HashMap<String, String> = serde_json::from_str(ICONS_JSON).unwrap_or_default();
    let data_stored = StoredValue::new(data);
    let icons_stored = StoredValue::new(icons);

    let init_theme = storage_get("aureka-theme").unwrap_or_else(|| "alkadrie".to_string());
    let init_mode = storage_get("aureka-mode").unwrap_or_else(|| "light".to_string());
    let init_unit = storage_get("aureka-unit").unwrap_or_else(|| "Semua Unit".to_string());
    let init_year = storage_get("aureka-year").unwrap_or_else(|| "2026".to_string());
    apply_theme_and_mode(&init_theme, &init_mode);

    let (route, set_route) = signal(parse_hash(&current_hash()));
    let (sidebar_open, set_sidebar_open) = signal(false);
    let (collapsed_groups, set_collapsed_groups) = signal(HashSet::<String>::new());
    let (sim_open, set_sim_open) = signal(false);
    let (sim_state, set_sim_state) = signal("normal".to_string());
    let (theme_open, set_theme_open) = signal(false);
    let (theme, set_theme) = signal(init_theme);
    let (mode, set_mode) = signal(init_mode);
    let (selected_unit, set_selected_unit) = signal(init_unit);
    let (selected_year, set_selected_year) = signal(init_year);
    let (cmd_open, set_cmd_open) = signal(false);
    let (cmd_query, set_cmd_query) = signal(String::new());
    let (import_open, set_import_open) = signal(false);
    let (notif_open, set_notif_open) = signal(false);
    let (toast, set_toast) = signal(Option::<String>::None);

    let show_toast = move |msg: &str| {
        set_toast.set(Some(msg.to_string()));
    };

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

    // Keyboard shortcuts: Ctrl/Cmd+K & Escape
    Effect::new(move |_| {
        if let Some(win) = web_sys::window() {
            let cb = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(
                move |ev: web_sys::KeyboardEvent| {
                    if (ev.ctrl_key() || ev.meta_key()) && ev.key().eq_ignore_ascii_case("k") {
                        ev.prevent_default();
                        set_cmd_open.update(|v| *v = !*v);
                    } else if ev.key() == "Escape" {
                        set_cmd_open.set(false);
                        set_sim_open.set(false);
                        set_theme_open.set(false);
                        set_import_open.set(false);
                        set_notif_open.set(false);
                    }
                },
            );
            let _ = win.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref());
            cb.forget();
        }
    });

    let nav_groups = data_stored.with_value(|d| unwrap_array(&d["NAV"]));
    let quick_links = data_stored.with_value(|d| unwrap_array(&d["QUICK"]));
    let sim_options = data_stored.with_value(|d| unwrap_array(&d["SIM_OPTIONS"]));

    view! {
        <a href="#main" class="skip-link">"Lewati ke konten utama"</a>

        // Simulator floating button
        <button
            id="simBtn"
            class="sim-btn"
            aria-haspopup="true"
            aria-expanded=move || sim_open.get().to_string()
            title="Simulator state UI"
            on:click=move |_| set_sim_open.update(|v| *v = !*v)
        >
            <span class="dot" id="simDot"></span>
            <span class="label">"Sim: " {move || sim_state.get()}</span>
        </button>

        <aside
            id="simDrawer"
            class="sim-drawer"
            class:open=move || sim_open.get()
            role="dialog"
            aria-label="Simulator state UI"
        >
            <div class="sim-head">
                <h3>"Simulator state"</h3>
                <button class="icon-btn" on:click=move |_| set_sim_open.set(false) aria-label="Tutup simulator">
                    <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "x"))></span>
                </button>
            </div>
            <div class="sim-body">
                <div class="sim-list">
                    {sim_options.iter().map(|opt| {
                        let id = str_field(opt, "id");
                        let label = str_field(opt, "label");
                        let id_click = id.clone();
                        let id_active = id.clone();
                        view! {
                            <button
                                class="btn btn-sm"
                                class:btn-primary=move || sim_state.get() == id_active
                                on:click=move |_| {
                                    set_sim_state.set(id_click.clone());
                                    set_sim_open.set(false);
                                }
                            >
                                {label}
                            </button>
                        }
                    }).collect_view()}
                </div>
                <div class="sim-note">
                    "State ini mensimulasikan kontrak UI: loading, stale, offline, quota_degraded, filtered_empty, conflict, error, unauthorized. Data tetap sintetis."
                </div>
            </div>
        </aside>

        // Mobile sidebar backdrop
        <div
            class="sidebar-backdrop"
            class:open=move || sidebar_open.get()
            on:click=move |_| set_sidebar_open.set(false)
        ></div>

        <div class="app">
            <aside
                class="sidebar"
                class:open=move || sidebar_open.get()
                id="sidebar"
                aria-label="Navigasi utama"
            >
                <div class="brand">
                    <div class="brand-mark" aria-hidden="true">"A"</div>
                    <div class="brand-text">
                        <strong>"AUREKA"</strong>
                        <span>"RSUD SSMA • Mutu & Keselamatan"</span>
                    </div>
                    <button
                        class="icon-btn sidebar-close"
                        on:click=move |_| set_sidebar_open.set(false)
                        aria-label="Tutup navigasi"
                    >
                        <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "x"))></span>
                    </button>
                </div>

                <nav class="nav" id="nav">
                    {nav_groups.iter().map(|grp| {
                        let gid = str_field(grp, "id");
                        let glabel = str_field(grp, "label");
                        let gicon = str_field(grp, "icon");
                        let items = unwrap_array(&grp["items"]);
                        let svg = icons_stored.with_value(|ic| icon_svg(ic, &gicon));
                        let chev = icons_stored.with_value(|ic| icon_svg(ic, "chevronDown"));
                        let gid_toggle = gid.clone();
                        let gid_check = gid.clone();
                        view! {
                            <div class="nav-group" class:collapsed=move || collapsed_groups.get().contains(&gid_check)>
                                <button
                                    type="button"
                                    class="nav-group-btn"
                                    on:click=move |_| {
                                        let id = gid_toggle.clone();
                                        set_collapsed_groups.update(|set| {
                                            if !set.remove(&id) {
                                                set.insert(id);
                                            }
                                        });
                                    }
                                >
                                    <span inner_html=svg></span>
                                    <span>{glabel}</span>
                                    <span class="chev" inner_html=chev></span>
                                </button>
                                <div class="nav-items">
                                    {items.into_iter().map(|item| {
                                        let slug = str_field(&item, "id");
                                        let label = str_field(&item, "label");
                                        let slug_nav = slug.clone();
                                        let slug_active = slug.clone();
                                        view! {
                                            <a
                                                class="nav-item"
                                                class:active=move || route.get().slug == slug_active
                                                href=format!("#/{slug}")
                                                on:click=move |ev| {
                                                    ev.prevent_default();
                                                    navigate(&slug_nav, None);
                                                    set_sidebar_open.set(false);
                                                }
                                            >
                                                <span>{label}</span>
                                            </a>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        }
                    }).collect_view()}

                    <div class="nav-quick">
                        {quick_links.iter().map(|q| {
                            let slug = str_field(q, "id");
                            let label = str_field(q, "label");
                            let icon_name = str_field(q, "icon");
                            let slug_nav = slug.clone();
                            let slug_active = slug.clone();
                            let svg = icons_stored.with_value(|ic| icon_svg(ic, &icon_name));
                            view! {
                                <a
                                    class="nav-item"
                                    class:active=move || route.get().slug == slug_active
                                    href=format!("#/{slug}")
                                    on:click=move |ev| {
                                        ev.prevent_default();
                                        navigate(&slug_nav, None);
                                        set_sidebar_open.set(false);
                                    }
                                >
                                    <span inner_html=svg></span>
                                    <span>{label}</span>
                                </a>
                            }
                        }).collect_view()}
                    </div>
                </nav>

                <div class="sidebar-foot">
                    <div class="quota" aria-label="Status lembar kerja">
                        <div class="quota-row"><span>"Status layanan"</span><span>"Siap"</span></div>
                        <div class="quota-note">"RSUD Sultan Syarif Mohamad Alkadrie"</div>
                    </div>
                </div>
            </aside>

            <div class="main">
                <header class="topbar">
                    <button
                        class="icon-btn"
                        id="menuBtn"
                        aria-label="Buka navigasi"
                        on:click=move |_| set_sidebar_open.update(|v| *v = !*v)
                    >
                        <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "menu"))></span>
                    </button>

                    <div class="search" on:click=move |_| set_cmd_open.set(true)>
                        <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "search"))></span>
                        <input
                            id="globalSearch"
                            type="search"
                            placeholder="Cari halaman, indikator, atau aksi…"
                            autocomplete="off"
                            aria-label="Cari halaman"
                            prop:value=move || cmd_query.get()
                            on:input=move |ev| {
                                set_cmd_query.set(event_target_value(&ev));
                                set_cmd_open.set(true);
                            }
                        />
                        <kbd aria-hidden="true">"⌘K"</kbd>
                    </div>

                    <div class="topbar-actions">
                        <button class="btn" id="importBtn" title="Import Center" on:click=move |_| set_import_open.set(true)>
                            <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "upload"))></span>
                            <span class="import-label">"Impor"</span>
                        </button>
                        <button
                            class="icon-btn"
                            id="bellBtn"
                            title="Notifikasi"
                            aria-label="Notifikasi"
                            on:click=move |_| set_notif_open.update(|v| *v = !*v)
                        >
                            <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "bell"))></span>
                            <span class="notif-dot" aria-hidden="true"></span>
                        </button>
                        <div class="pop-wrap">
                            <button
                                class="icon-btn"
                                id="themeBtn"
                                title="Tampilan"
                                aria-label="Tampilan"
                                aria-expanded=move || theme_open.get().to_string()
                                on:click=move |_| set_theme_open.update(|v| *v = !*v)
                            >
                                <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "palette"))></span>
                            </button>
                            <div class="pop" class:open=move || theme_open.get() id="themePop" role="dialog" aria-label="Pengaturan tampilan">
                                <div class="pop-title">"Tema visual"</div>
                                <div class="seg" style="margin-bottom:10px">
                                    {THEMES.iter().map(|(id, label)| {
                                        let id_str = (*id).to_string();
                                        let id_cmp = id_str.clone();
                                        view! {
                                            <button
                                                type="button"
                                                class:active=move || theme.get() == id_cmp
                                                on:click=move |_| {
                                                    set_theme.set(id_str.clone());
                                                    storage_set("aureka-theme", &id_str);
                                                    apply_theme_and_mode(&id_str, &mode.get_untracked());
                                                }
                                            >{*label}</button>
                                        }
                                    }).collect_view()}
                                </div>
                                <div class="pop-title">"Mode"</div>
                                <div class="seg">
                                    {MODES.iter().map(|(id, label)| {
                                        let id_str = (*id).to_string();
                                        let id_cmp = id_str.clone();
                                        view! {
                                            <button
                                                type="button"
                                                class:active=move || mode.get() == id_cmp
                                                on:click=move |_| {
                                                    set_mode.set(id_str.clone());
                                                    storage_set("aureka-mode", &id_str);
                                                    apply_theme_and_mode(&theme.get_untracked(), &id_str);
                                                }
                                            >{*label}</button>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        </div>
                    </div>
                </header>

                <main id="main" class="canvas" tabindex="-1">
                    // Global Per-Unit & Per-Year Context Bar
                    <div class="context-bar" role="region" aria-label="Filter lembar kerja per unit dan per tahun">
                        <div class="ctx-chips">
                            <span class="chip info">"Lembar Kerja"</span>
                            <label class="ctx-field">
                                <span class="hint">"Unit:"</span>
                                <select
                                    class="input"
                                    aria-label="Pilih Unit"
                                    on:change=move |ev| {
                                        let v = event_target_value(&ev);
                                        set_selected_unit.set(v.clone());
                                        storage_set("aureka-unit", &v);
                                    }
                                >
                                    {UNITS.iter().map(|u| {
                                        let u_str = (*u).to_string();
                                        let u_sel = u_str.clone();
                                        view! {
                                            <option value=u_str selected=move || selected_unit.get() == u_sel>{*u}</option>
                                        }
                                    }).collect_view()}
                                </select>
                            </label>
                            <label class="ctx-field">
                                <span class="hint">"Tahun:"</span>
                                <select
                                    class="input"
                                    aria-label="Pilih Tahun"
                                    on:change=move |ev| {
                                        let v = event_target_value(&ev);
                                        set_selected_year.set(v.clone());
                                        storage_set("aureka-year", &v);
                                    }
                                >
                                    {YEARS.iter().map(|y| {
                                        let y_str = (*y).to_string();
                                        let y_sel = y_str.clone();
                                        view! {
                                            <option value=y_str selected=move || selected_year.get() == y_sel>{*y}</option>
                                        }
                                    }).collect_view()}
                                </select>
                            </label>
                            <span class="chip neutral">
                                {move || format!("{} • {}", selected_unit.get(), selected_year.get())}
                            </span>
                        </div>
                    </div>

                    {move || {
                        let st = sim_state.get();
                        if st == "loading" {
                            return view! {
                                <div class="empty-state">
                                    <h3>"Memuat lembar kerja…"</h3>
                                    <p class="hint">{format!("Menarik data sintetis untuk {} tahun {}.", selected_unit.get(), selected_year.get())}</p>
                                </div>
                            }.into_any();
                        }
                        if st == "error" || st == "unauthorized" {
                            return view! {
                                <div class="error-state">
                                    <h3>{if st == "unauthorized" { "Sesi perlu diperiksa" } else { "Terjadi kendala sementara" }}</h3>
                                    <p>"Koneksi ke server terputus. Periksa jaringan lalu coba lagi."</p>
                                    <button class="btn btn-primary" on:click=move |_| set_sim_state.set("normal".to_string())>"Muat ulang data"</button>
                                </div>
                            }.into_any();
                        }

                        let r = route.get();
                        let d = data_stored.get_value();
                        let ic = icons_stored.get_value();
                        let unit = selected_unit.get();
                        let year = selected_year.get();
                        view! {
                            <div>
                                {(st == "offline").then(|| view! {
                                    <div class="reconnect-banner" role="status">
                                        <span><strong>"Koneksi terganggu."</strong>" Perubahan lokal Anda tetap aman di layar ini."</span>
                                        <button class="btn btn-sm" on:click=move |_| set_sim_state.set("normal".to_string())>"Coba Hubungkan Ulang"</button>
                                    </div>
                                })}
                                {(st != "normal" && st != "offline").then(|| view! {
                                    <div class="banner warning">
                                        <div class="banner-body">
                                            <strong>{format!("Status tampilan: {st}")}</strong>
                                        </div>
                                        <button class="btn btn-sm" on:click=move |_| set_sim_state.set("normal".to_string())>"Muat ulang data"</button>
                                    </div>
                                })}
                                {render_route(
                                    &r,
                                    &d,
                                    &ic,
                                    &unit,
                                    &year,
                                    theme,
                                    set_theme,
                                    mode,
                                    set_mode,
                                    selected_unit,
                                    set_selected_unit,
                                    selected_year,
                                    set_selected_year,
                                    show_toast,
                                )}
                            </div>
                        }.into_any()
                    }}
                </main>
            </div>
        </div>

        // Command Palette Modal
        <div
            class="modal-backdrop"
            class:open=move || cmd_open.get()
            on:click=move |_| set_cmd_open.set(false)
        >
            <div class="modal" role="dialog" aria-label="Command palette" on:click=move |ev| ev.stop_propagation()>
                <div class="modal-head">
                    <input
                        type="search"
                        class="input"
                        placeholder="Ketik nama halaman (mis. Indikator, Keselamatan, NARA)…"
                        prop:value=move || cmd_query.get()
                        on:input=move |ev| set_cmd_query.set(event_target_value(&ev))
                    />
                    <button class="icon-btn" on:click=move |_| set_cmd_open.set(false) aria-label="Tutup">
                        <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "x"))></span>
                    </button>
                </div>
                <div class="modal-body">
                    {move || {
                        let q = cmd_query.get().to_lowercase();
                        let d = data_stored.get_value();
                        let mut matches = Vec::new();
                        for g in unwrap_array(&d["NAV"]) {
                            for item in unwrap_array(&g["items"]) {
                                let label = str_field(&item, "label");
                                let slug = str_field(&item, "id");
                                if q.is_empty() || label.to_lowercase().contains(&q) || slug.to_lowercase().contains(&q) {
                                    matches.push((slug, label));
                                }
                            }
                        }
                        for item in unwrap_array(&d["QUICK"]) {
                            let label = str_field(&item, "label");
                            let slug = str_field(&item, "id");
                            if q.is_empty() || label.to_lowercase().contains(&q) || slug.to_lowercase().contains(&q) {
                                matches.push((slug, label));
                            }
                        }
                        view! {
                            <div class="cp-list">
                                {matches.into_iter().take(15).map(|(slug, label)| {
                                    let s = slug.clone();
                                    view! {
                                        <button type="button" class="cp-item" on:click=move |_| {
                                            navigate(&s, None);
                                            set_cmd_open.set(false);
                                            set_cmd_query.set(String::new());
                                        }>
                                            <div class="cp-main"><strong>{label}</strong></div>
                                            <span class="cp-meta mono">{format!("#/{slug}")}</span>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                        }
                    }}
                </div>
            </div>
        </div>

        // Import Center Modal
        <div
            class="modal-backdrop"
            class:open=move || import_open.get()
            on:click=move |_| set_import_open.set(false)
        >
            <div class="modal" role="dialog" aria-label="Import Center" on:click=move |ev| ev.stop_propagation()>
                <div class="modal-head">
                    <h3>"Import Center (Simulasi)"</h3>
                    <button class="icon-btn" on:click=move |_| set_import_open.set(false) aria-label="Tutup">
                        <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "x"))></span>
                    </button>
                </div>
                <div class="modal-body">
                    <div class="dropzone">
                        <strong>{move || format!("Target: {} • Tahun {}", selected_unit.get(), selected_year.get())}</strong>
                        <p class="hint">"Unggah berkas XLSX/CSV untuk validasi struktur indikator mutu, realcost, atau sensus harian."</p>
                    </div>
                </div>
                <div class="modal-foot">
                    <button class="btn" on:click=move |_| set_import_open.set(false)>"Tutup"</button>
                    <button class="btn btn-primary" on:click=move |_| {
                        let msg = format!("Validasi impor untuk {} ({}) selesai: 0 error.", selected_unit.get_untracked(), selected_year.get_untracked());
                        set_import_open.set(false);
                        show_toast(&msg);
                    }>"Jalankan Validasi Contoh"</button>
                </div>
            </div>
        </div>

        // Notifications Modal
        <div
            class="modal-backdrop"
            class:open=move || notif_open.get()
            on:click=move |_| set_notif_open.set(false)
        >
            <div class="modal" role="dialog" aria-label="Notifikasi" on:click=move |ev| ev.stop_propagation()>
                <div class="modal-head">
                    <h3>"Notifikasi Workspace"</h3>
                    <button class="icon-btn" on:click=move |_| set_notif_open.set(false) aria-label="Tutup">
                        <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "x"))></span>
                    </button>
                </div>
                <div class="modal-body">
                    <div class="cp-list">
                        <button type="button" class="cp-item" on:click=move |_| { navigate("quality", Some("IKP-01")); set_notif_open.set(false); }>
                            <div class="cp-main"><strong>"IKP-01"</strong>" — Capaian kebersihan tangan ICU di bawah target."</div>
                            <span class="chip danger">"Perlu tindakan"</span>
                        </button>
                        <button type="button" class="cp-item" on:click=move |_| { navigate("safety", Some("INS-2026-041")); set_notif_open.set(false); }>
                            <div class="cp-main"><strong>"INS-2026-041"</strong>" — Laporan pasien jatuh menunggu verifikasi."</div>
                            <span class="chip warning">"Verifikasi"</span>
                        </button>
                        <button type="button" class="cp-item" on:click=move |_| { navigate("spm", Some("spm-01")); set_notif_open.set(false); }>
                            <div class="cp-main"><strong>"SPM-01"</strong>" — Pembaruan capaian rawat inap."</div>
                            <span class="chip info">"Info"</span>
                        </button>
                    </div>
                </div>
            </div>
        </div>

        // Toast
        <div class="toast" class:open=move || toast.get().is_some() role="status">
            <span>{move || toast.get().unwrap_or_default()}</span>
            <button class="icon-btn" on:click=move |_| set_toast.set(None) aria-label="Tutup">"×"</button>
        </div>
    }
}

#[allow(clippy::too_many_arguments)]
fn render_route(
    route: &Route,
    data: &Value,
    icons: &HashMap<String, String>,
    unit: &str,
    year: &str,
    theme: ReadSignal<String>,
    set_theme: WriteSignal<String>,
    mode: ReadSignal<String>,
    set_mode: WriteSignal<String>,
    selected_unit: ReadSignal<String>,
    set_selected_unit: WriteSignal<String>,
    selected_year: ReadSignal<String>,
    set_selected_year: WriteSignal<String>,
    show_toast: impl Fn(&str) + Copy + Send + Sync + 'static,
) -> AnyView {
    let slug = route.slug.as_str();
    let detail_id = route.id.clone();

    match slug {
        "dashboard" => {
            let kpis = unwrap_array(&data["KPI_DATA"]);
            let prios = unwrap_array(&data["PRIO_DETAIL"]);
            let prios_filtered: Vec<(usize, Value)> = prios
                .into_iter()
                .enumerate()
                .filter(|(_, p)| matches_unit(&format!("{} {}", str_field(p, "title"), str_field(p, "metaShort")), unit))
                .collect();
            let selected_prio = detail_id.as_deref().and_then(|id| {
                id.parse::<usize>().ok().and_then(|idx| {
                    prios_filtered.iter().find(|(i, _)| *i == idx).map(|(_, v)| v.clone())
                })
            });

            view! {
                <div class="page-head">
                    <div>
                        <div class="crumb">"AUREKA / Dashboard"</div>
                        <h1>"Dashboard Mutu & Keselamatan"</h1>
                        <p class="subtitle">{format!("Ringkasan lembar kerja {unit} • Tahun {year} (data sintetis)")}</p>
                    </div>
                </div>

                <div class="kpis">
                    {kpis.into_iter().map(|k| {
                        let ic_name = str_field(&k, "ic");
                        let svg = icon_svg(icons, &ic_name);
                        let spark = unwrap_array(&k["spark"]);
                        let cls = str_field(&k, "cls");
                        view! {
                            <div class="kpi">
                                <div class="kpi-top">
                                    <span class="kpi-label">{str_field(&k, "label")}</span>
                                    <span class="kpi-icon" inner_html=svg></span>
                                </div>
                                <div class="kpi-value">
                                    {str_field(&k, "value")}
                                    <span class="unit">{str_field(&k, "unit")}</span>
                                </div>
                                <div class="kpi-foot">
                                    <span class=format!("delta {cls}")>{str_field(&k, "delta")}</span>
                                    <span class="note">{str_field(&k, "note")}</span>
                                </div>
                                {spark_bars(&spark)}
                            </div>
                        }
                    }).collect_view()}
                </div>

                <div class="dash-grid" style="margin-top:16px">
                    <div class="card">
                        <div class="card-head">
                            <h3>"Prioritas Tindak Lanjut"</h3>
                            <span class="chip neutral">{format!("{} item", prios_filtered.len())}</span>
                        </div>
                        <div class="cp-list">
                            {if prios_filtered.is_empty() {
                                view! {
                                    <div class="filtered-empty">
                                        <p>{format!("Tidak ada prioritas khusus untuk unit {unit} ({year}).")}</p>
                                    </div>
                                }.into_any()
                            } else {
                                prios_filtered.into_iter().map(|(idx, p)| {
                                    let idx_str = idx.to_string();
                                    let status = str_field(&p, "status");
                                    let status_text = str_field(&p, "statusText");
                                    view! {
                                        <button type="button" class="cp-item" on:click=move |_| navigate("dashboard", Some(&idx_str))>
                                            <div class="cp-main">
                                                <strong>{str_field(&p, "title")}</strong>
                                                <div class="cp-meta">{str_field(&p, "metaShort")}</div>
                                            </div>
                                            {status_pill_html(&status, &status_text)}
                                        </button>
                                    }
                                }).collect_view().into_any()
                            }}
                        </div>
                    </div>

                    <div class="card">
                        <div class="card-head"><h3>"Ringkasan Lembar Kerja"</h3></div>
                        <div class="kv-list">
                            <div class="kv"><span>"Unit aktif"</span><strong>{unit.to_string()}</strong></div>
                            <div class="kv"><span>"Tahun"</span><strong>{year.to_string()}</strong></div>
                            <div class="kv"><span>"Status data"</span><span class="chip success">"Sintetis aktif"</span></div>
                            <div class="kv"><span>"Indikator PMKP"</span><strong>"10 profil"</strong></div>
                            <div class="kv"><span>"Laporan Insiden"</span><strong>"10 kasus"</strong></div>
                            <div class="kv"><span>"Program & RTL"</span><strong>"5 program"</strong></div>
                        </div>
                    </div>
                </div>

                {selected_prio.map(|p| render_panel("Detail Prioritas", &p, "dashboard"))}
            }.into_any()
        }
        "quality" => {
            let (cat, set_cat) = signal("Semua".to_string());
            let (q, set_q) = signal(String::new());
            let all_rows = unwrap_array(&data["QUALITY_ROWS"]);
            let unit_owned = unit.to_string();
            let year_owned = year.to_string();
            let selected = detail_id.as_deref().and_then(|id| {
                all_rows.iter().find(|r| str_field(r, "kode") == id).cloned()
            });

            view! {
                <div class="page-head">
                    <div>
                        <div class="crumb">"PMKP / Indikator Mutu"</div>
                        <h1>"Indikator Mutu PMKP"</h1>
                        <p class="subtitle">{format!("Lembar kerja {unit} • Tahun {year}")}</p>
                    </div>
                </div>
                <div class="action-bar">
                    <div class="tabs">
                        {["Semua", "IKP", "INM", "IMP-RS", "Unit"].into_iter().map(|c| {
                            let c_str = c.to_string();
                            let c_cmp = c_str.clone();
                            view! {
                                <button type="button" class="tab" class:active=move || cat.get() == c_cmp on:click=move |_| set_cat.set(c_str.clone())>{c}</button>
                            }
                        }).collect_view()}
                    </div>
                    <input
                        type="search"
                        class="input"
                        style="max-width:260px"
                        placeholder="Cari kode atau indikator…"
                        prop:value=move || q.get()
                        on:input=move |ev| set_q.set(event_target_value(&ev))
                    />
                </div>
                <div class="card">
                    <div class="table-wrap">
                        <table class="table">
                            <thead>
                                <tr><th>"Kode"</th><th>"Indikator"</th><th>"Kategori"</th><th>"N / D"</th><th>"Capaian"</th><th>"Target"</th><th>"Status"</th></tr>
                            </thead>
                            <tbody>
                                {move || {
                                    let active_cat = cat.get();
                                    let query = q.get().to_lowercase();
                                    let filtered: Vec<Value> = all_rows.iter().filter(|r| {
                                        let ok_cat = active_cat == "Semua" || str_field(r, "kat") == active_cat;
                                        let hay = format!("{} {} {}", str_field(r, "kode"), str_field(r, "nama"), str_field(r, "pic"));
                                        let ok_q = query.is_empty() || hay.to_lowercase().contains(&query);
                                        let ok_u = matches_unit(&hay, &unit_owned);
                                        ok_cat && ok_q && ok_u
                                    }).cloned().collect();
                                    if filtered.is_empty() {
                                        return view! {
                                            <tr><td colspan="7"><div class="filtered-empty">{format!("Tidak ada indikator untuk {unit_owned} ({year_owned}).")}</div></td></tr>
                                        }.into_any();
                                    }
                                    filtered.into_iter().map(|r| {
                                        let kode = str_field(&r, "kode");
                                        let kode_nav = kode.clone();
                                        let nd = format!("{} / {}", str_field(&r, "n"), str_field(&r, "d"));
                                        let st = str_field(&r, "status");
                                        let st_txt = str_field(&r, "statusText");
                                        view! {
                                            <tr class="clickable" on:click=move |_| navigate("quality", Some(&kode_nav))>
                                                <td class="mono"><strong>{kode}</strong></td>
                                                <td>{str_field(&r, "nama")}</td>
                                                <td><span class="chip neutral">{str_field(&r, "kat")}</span></td>
                                                <td class="num">{nd}</td>
                                                <td class="num"><strong>{str_field(&r, "cap")}</strong></td>
                                                <td class="num">{str_field(&r, "target")}</td>
                                                <td>{status_pill_html(&st, &st_txt)}</td>
                                            </tr>
                                        }
                                    }).collect_view().into_any()
                                }}
                            </tbody>
                        </table>
                    </div>
                </div>
                {selected.map(|item| render_panel("Profil Indikator", &item, "quality"))}
            }.into_any()
        }
        "safety" => {
            let stages = unwrap_array(&data["SAFETY_STAGES"]);
            let stage_labels = &data["SAFETY_STAGE_LABEL"];
            let all_items = unwrap_array(&data["SAFETY_ITEMS"]);
            let filtered: Vec<Value> = all_items
                .iter()
                .filter(|it| matches_unit(&format!("{} {}", str_field(it, "unit"), str_field(it, "title")), unit))
                .cloned()
                .collect();
            let selected = detail_id.as_deref().and_then(|id| {
                all_items.iter().find(|it| str_field(it, "id") == id).cloned()
            });

            view! {
                <div class="page-head">
                    <div>
                        <div class="crumb">"PMKP / Keselamatan Pasien"</div>
                        <h1>"Keselamatan Pasien"</h1>
                        <p class="subtitle">{format!("Antrean laporan insiden {unit} • Tahun {year}")}</p>
                    </div>
                </div>
                <div class="board">
                    {stages.into_iter().map(|st_val| {
                        let st_key = st_val.as_str().unwrap_or_default().to_string();
                        let st_label = str_field(stage_labels, &st_key);
                        let col_items: Vec<Value> = filtered.iter().filter(|it| str_field(it, "stage") == st_key).cloned().collect();
                        view! {
                            <div class="col">
                                <div class="col-head">
                                    <strong>{if st_label.is_empty() { st_key.clone() } else { st_label }}</strong>
                                    <span class="count">{col_items.len().to_string()}</span>
                                </div>
                                {if col_items.is_empty() {
                                    view! { <div class="hint" style="padding:12px">"Kosong"</div> }.into_any()
                                } else {
                                    col_items.into_iter().map(|it| {
                                        let id = str_field(&it, "id");
                                        let id_nav = id.clone();
                                        let tone = str_field(&it, "tone");
                                        let tag = str_field(&it, "tag");
                                        view! {
                                            <div class="col-card clickable" on:click=move |_| navigate("safety", Some(&id_nav))>
                                                <div class="mono" style="font-size:12px;opacity:.75">{id}</div>
                                                <strong>{str_field(&it, "title")}</strong>
                                                <div class="hint">{format!("{} • {}", str_field(&it, "unit"), str_field(&it, "time"))}</div>
                                                {status_pill_html(&tone, &tag)}
                                            </div>
                                        }
                                    }).collect_view().into_any()
                                }}
                            </div>
                        }
                    }).collect_view()}
                </div>
                {selected.map(|item| render_panel("Detail Insiden", &item, "safety"))}
            }.into_any()
        }
        "spm" => {
            let rows: Vec<Value> = unwrap_array(&data["SPM_ROWS"])
                .into_iter()
                .filter(|r| matches_unit(&str_field(r, "nama"), unit))
                .collect();
            let selected = detail_id.as_deref().and_then(|id| {
                rows.iter().find(|r| str_field(r, "id") == id).cloned()
            });
            view! {
                <div class="page-head">
                    <div>
                        <div class="crumb">"Manajemen Rumah Sakit / SPM & SPO"</div>
                        <h1>"SPM dan SPO"</h1>
                        <p class="subtitle">{format!("Standar Pelayanan Minimal {unit} • Tahun {year}")}</p>
                    </div>
                </div>
                <div class="card">
                    <div class="table-wrap">
                        <table class="table">
                            <thead><tr><th>"ID"</th><th>"Standar"</th><th>"Target"</th><th>"Capaian"</th><th>"Bukti"</th><th>"Status"</th></tr></thead>
                            <tbody>
                                {if rows.is_empty() {
                                    view! { <tr><td colspan="6"><div class="filtered-empty">{format!("Tidak ada SPM untuk {unit} ({year}).")}</div></td></tr> }.into_any()
                                } else {
                                    rows.into_iter().map(|r| {
                                        let id = str_field(&r, "id");
                                        let id_nav = id.clone();
                                        let st = str_field(&r, "status");
                                        let st_txt = str_field(&r, "statusText");
                                        view! {
                                            <tr class="clickable" on:click=move |_| navigate("spm", Some(&id_nav))>
                                                <td class="mono"><strong>{id}</strong></td>
                                                <td>{str_field(&r, "nama")}</td>
                                                <td class="num">{str_field(&r, "target")}</td>
                                                <td class="num"><strong>{str_field(&r, "cap")}</strong></td>
                                                <td>{str_field(&r, "bukti")}</td>
                                                <td>{status_pill_html(&st, &st_txt)}</td>
                                            </tr>
                                        }
                                    }).collect_view().into_any()
                                }}
                            </tbody>
                        </table>
                    </div>
                </div>
                {selected.map(|item| render_panel("Detail SPM", &item, "spm"))}
            }.into_any()
        }
        "clinical-pathway" => {
            let rows = unwrap_array(&data["CP_ROWS"]);
            let selected = detail_id.as_deref().and_then(|id| {
                rows.iter().find(|r| str_field(r, "id") == id).cloned()
            });
            view! {
                <div class="page-head">
                    <div>
                        <div class="crumb">"Peningkatan Kinerja Klinis / Clinical Pathway"</div>
                        <h1>"Audit Clinical Pathway"</h1>
                        <p class="subtitle">{format!("Lembar kerja {unit} • Tahun {year}")}</p>
                    </div>
                </div>
                <div class="card">
                    <div class="table-wrap">
                        <table class="table">
                            <thead><tr><th>"ID"</th><th>"Diagnosis"</th><th>"ICD"</th><th>"Versi"</th><th>"Episode"</th><th>"Capaian"</th><th>"Status"</th></tr></thead>
                            <tbody>
                                {rows.into_iter().map(|r| {
                                    let id = str_field(&r, "id");
                                    let id_nav = id.clone();
                                    let st = str_field(&r, "status");
                                    let st_txt = str_field(&r, "statusText");
                                    view! {
                                        <tr class="clickable" on:click=move |_| navigate("clinical-pathway", Some(&id_nav))>
                                            <td class="mono"><strong>{id}</strong></td>
                                            <td>{str_field(&r, "diag")}</td>
                                            <td class="mono">{str_field(&r, "icd")}</td>
                                            <td>{str_field(&r, "versi")}</td>
                                            <td class="num">{str_field(&r, "episode")}</td>
                                            <td class="num"><strong>{str_field(&r, "capaian")}</strong></td>
                                            <td>{status_pill_html(&st, &st_txt)}</td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                </div>
                {selected.map(|item| render_panel("Detail Clinical Pathway", &item, "clinical-pathway"))}
            }.into_any()
        }
        "patient-directory" => {
            let rows: Vec<Value> = unwrap_array(&data["PATIENT_ROWS"])
                .into_iter()
                .filter(|r| matches_unit(&str_field(r, "unit"), unit))
                .collect();
            let selected = detail_id.as_deref().and_then(|id| {
                rows.iter().find(|r| str_field(r, "id") == id).cloned()
            });
            view! {
                <div class="page-head">
                    <div>
                        <div class="crumb">"Operasional Klinis / Direktori Pasien"</div>
                        <h1>"Direktori Pasien"</h1>
                        <p class="subtitle">{format!("ID opaque tanpa PHI di URL • {unit} • Tahun {year}")}</p>
                    </div>
                </div>
                <div class="card">
                    <div class="table-wrap">
                        <table class="table">
                            <thead><tr><th>"ID"</th><th>"No. RM"</th><th>"Inisial"</th><th>"Unit"</th><th>"Episode"</th><th>"Terakhir"</th><th>"Status"</th></tr></thead>
                            <tbody>
                                {if rows.is_empty() {
                                    view! { <tr><td colspan="7"><div class="filtered-empty">{format!("Tidak ada pasien untuk unit {unit} ({year}).")}</div></td></tr> }.into_any()
                                } else {
                                    rows.into_iter().map(|r| {
                                        let id = str_field(&r, "id");
                                        let id_nav = id.clone();
                                        view! {
                                            <tr class="clickable" on:click=move |_| navigate("patient-directory", Some(&id_nav))>
                                                <td class="mono"><strong>{id}</strong></td>
                                                <td class="mono">{str_field(&r, "rm")}</td>
                                                <td>{str_field(&r, "inisial")}</td>
                                                <td>{str_field(&r, "unit")}</td>
                                                <td class="num">{str_field(&r, "episode")}</td>
                                                <td>{str_field(&r, "last")}</td>
                                                <td><span class="chip info">{str_field(&r, "status")}</span></td>
                                            </tr>
                                        }
                                    }).collect_view().into_any()
                                }}
                            </tbody>
                        </table>
                    </div>
                </div>
                {selected.map(|item| render_panel("Detail Pasien", &item, "patient-directory"))}
            }.into_any()
        }
        "program-rtl" => {
            let rows: Vec<Value> = unwrap_array(&data["PROGRAM_ROWS"])
                .into_iter()
                .filter(|r| matches_unit(&format!("{} {}", str_field(r, "pic"), str_field(r, "nama")), unit))
                .collect();
            let selected = detail_id.as_deref().and_then(|id| {
                rows.iter().find(|r| str_field(r, "id") == id).cloned()
            });
            view! {
                <div class="page-head">
                    <div>
                        <div class="crumb">"Tata Kelola / Program & RTL"</div>
                        <h1>"Program & RTL"</h1>
                        <p class="subtitle">{format!("Program kerja mutu {unit} • Tahun {year}")}</p>
                    </div>
                </div>
                <div class="card">
                    <div class="table-wrap">
                        <table class="table">
                            <thead><tr><th>"ID"</th><th>"Program"</th><th>"PIC"</th><th>"Tenggat"</th><th>"Progres"</th><th>"Status"</th></tr></thead>
                            <tbody>
                                {if rows.is_empty() {
                                    view! { <tr><td colspan="6"><div class="filtered-empty">{format!("Tidak ada program untuk {unit} ({year}).")}</div></td></tr> }.into_any()
                                } else {
                                    rows.into_iter().map(|r| {
                                        let id = str_field(&r, "id");
                                        let id_nav = id.clone();
                                        let pct = r.get("progres").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                        let tone = str_field(&r, "tone");
                                        let status = str_field(&r, "status");
                                        view! {
                                            <tr class="clickable" on:click=move |_| navigate("program-rtl", Some(&id_nav))>
                                                <td class="mono"><strong>{id}</strong></td>
                                                <td>{str_field(&r, "nama")}</td>
                                                <td>{str_field(&r, "pic")}</td>
                                                <td>{str_field(&r, "due")}</td>
                                                <td>
                                                    <div class="bar"><i style=format!("width:{pct:.0}%")></i></div>
                                                    <span class="hint">{format!("{pct:.0}%")}</span>
                                                </td>
                                                <td>{status_pill_html(&tone, &status)}</td>
                                            </tr>
                                        }
                                    }).collect_view().into_any()
                                }}
                            </tbody>
                        </table>
                    </div>
                </div>
                {selected.map(|item| render_panel("Detail Program & RTL", &item, "program-rtl"))}
            }.into_any()
        }
        "nara" => {
            const POSES: &[(&str, &str, &str, &str)] = &[
                (
                    "hero",
                    "Hero",
                    "./models/nara/nara_hero_fullbody.png",
                    "Siap membantu analisis mutu & keselamatan pasien",
                ),
                (
                    "happy",
                    "Ceria",
                    "./models/nara/nara_happy.png",
                    "Memantau capaian indikator positif",
                ),
                (
                    "thinking",
                    "Analisis",
                    "./models/nara/nara_thinking.png",
                    "Menganalisis tren unit & tahun secara otomatis",
                ),
                (
                    "headset",
                    "Dukungan",
                    "./models/nara/nara_headset_avatar.png",
                    "Mendampingi laporan insiden & rencana tindak lanjut",
                ),
            ];

            let (prompt, set_prompt) = signal(String::new());
            let (pose_idx, set_pose_idx) = signal(0usize);
            let (messages, set_messages) = signal(vec![(
                "ai".to_string(),
                format!(
                    "Halo! Saya NARA AI v2. Saya siap menganalisis lembar kerja {unit} tahun {year}. Pilih pertanyaan cepat atau ketik pertanyaan Anda."
                ),
            )]);

            // Auto-cycle pose, motion, and gesture every 4.2 seconds without needing clicks
            Effect::new(move |_| {
                if let Some(win) = web_sys::window() {
                    let cb = Closure::<dyn FnMut()>::new(move || {
                        set_pose_idx.update(|i| *i = (*i + 1) % POSES.len());
                    });
                    let _ = win.set_interval_with_callback_and_timeout_and_arguments_0(
                        cb.as_ref().unchecked_ref(),
                        4200,
                    );
                    cb.forget();
                }
            });

            let unit_send = unit.to_string();
            let year_send = year.to_string();
            let send_msg = move |q_raw: String| {
                let q = q_raw.trim().to_string();
                if q.is_empty() {
                    return;
                }
                set_pose_idx.set(2); // Thinking gesture
                let reply = format!(
                    "Ringkasan NARA ({} • {}): berdasarkan pertanyaan \"{q}\", capaian IKP-01 tercatat 77,7% (target ≥ 85%), kepatuhan SPM rawat inap 94%, dan terdapat laporan keselamatan pasien pada tahap verifikasi.",
                    unit_send, year_send
                );
                set_messages.update(|m| {
                    m.push(("user".to_string(), q));
                    m.push(("ai".to_string(), reply));
                });
                set_prompt.set(String::new());
                set_pose_idx.set(1); // Happy gesture after responding
            };

            let quick_prompts = vec![
                format!("Ringkas indikator {unit} {year}"),
                "Mana prioritas insiden keselamatan?".to_string(),
                "Rekomendasi RTL untuk IKP-01".to_string(),
                "Status kepatuhan SPM terbaru".to_string(),
            ];

            let send_for_btn = send_msg.clone();
            let send_for_key = send_msg.clone();

            view! {
                <div class="page-head">
                    <div>
                        <div class="crumb">"Akses Cepat / NARA AI"</div>
                        <h1>"NARA AI"</h1>
                        <p class="subtitle">{format!("Asisten analitik mutu & keselamatan pasien • {unit} • {year} (data sintetis)")}</p>
                    </div>
                </div>

                <div class="nara-studio">
                    <section class="nara-stage" aria-label="Panggung animasi NARA AI">
                        <div class="nara-stage-top">
                            <span class="nara-brand-pill">
                                <img src="./models/nara/aureka-app-icon.png" alt="Logo AUREKA"/>
                                <span>"NARA AI v2"</span>
                            </span>
                            <span class="nara-live-badge">
                                <span class="nara-live-dot" aria-hidden="true"></span>
                                <span>"Aktif Otomatis"</span>
                            </span>
                        </div>

                        <div class="nara-mascot-viewport">
                            <div class="nara-aura" aria-hidden="true"></div>
                            <div class="nara-orbit" aria-hidden="true"></div>
                            <div class=move || format!("nara-avatar-wrap pose-{}", POSES[pose_idx.get()].0)>
                                <img
                                    class="nara-avatar-img"
                                    src=move || POSES[pose_idx.get()].2
                                    alt=move || format!("NARA AI pose {}", POSES[pose_idx.get()].1)
                                />
                            </div>
                        </div>

                        <div>
                            <div class="nara-caption">
                                <strong>{move || format!("Mode Gesture: {}", POSES[pose_idx.get()].1)}</strong>
                                <span>{move || POSES[pose_idx.get()].3}</span>
                            </div>
                            <div class="nara-pose-dots">
                                {POSES.iter().enumerate().map(|(i, (_, label, _, _))| {
                                    view! {
                                        <button
                                            type="button"
                                            class="nara-pose-pill"
                                            class:active=move || pose_idx.get() == i
                                            on:click=move |_| set_pose_idx.set(i)
                                        >{*label}</button>
                                    }
                                }).collect_view()}
                            </div>
                        </div>
                    </section>

                    <section class="nara-chat-panel" aria-label="Percakapan NARA AI">
                        <div class="nara-chat-head">
                            <div class="nara-chat-head-left">
                                <img class="nara-mini-avatar" src="./models/nara/nara_headset_avatar.png" alt="NARA AI"/>
                                <div>
                                    <strong>"NARA Intelligence"</strong>
                                    <span>{format!("Konteks aktif: {unit} • Tahun {year}")}</span>
                                </div>
                            </div>
                            <span class="chip success">"Siap"</span>
                        </div>

                        <div class="nara-quick-prompts">
                            {quick_prompts.into_iter().map(|qp| {
                                let qp_click = qp.clone();
                                let send_chip = send_msg.clone();
                                view! {
                                    <button
                                        type="button"
                                        class="nara-prompt-chip"
                                        on:click=move |_| send_chip(qp_click.clone())
                                    >{qp}</button>
                                }
                            }).collect_view()}
                        </div>

                        <div class="nara-chat-stream">
                            {move || messages.get().into_iter().map(|(role, text)| {
                                let is_user = role == "user";
                                view! {
                                    <div class=if is_user { "nara-msg user" } else { "nara-msg ai" }>
                                        {(!is_user).then(|| view! {
                                            <img class="nara-msg-avatar" src="./models/nara/nara_headset_avatar.png" alt="NARA"/>
                                        })}
                                        <div class="nara-msg-bubble">{text}</div>
                                    </div>
                                }
                            }).collect_view()}
                        </div>

                        <div class="nara-chat-compose">
                            <input
                                type="text"
                                class="input"
                                placeholder="Tulis pertanyaan untuk NARA AI…"
                                prop:value=move || prompt.get()
                                on:input=move |ev| set_prompt.set(event_target_value(&ev))
                                on:keydown=move |ev| {
                                    if ev.key() == "Enter" {
                                        send_for_key(prompt.get_untracked());
                                    }
                                }
                            />
                            <button
                                type="button"
                                class="nara-send-btn"
                                on:click=move |_| send_for_btn(prompt.get_untracked())
                            >"Kirim"</button>
                        </div>
                    </section>
                </div>
            }.into_any()
        }
        "insights" => view! {
            <div class="page-head">
                <div>
                    <div class="crumb">"Akses Cepat / Analitik"</div>
                    <h1>"Analitik Rumah Sakit"</h1>
                    <p class="subtitle">{format!("Perbandingan antar unit & tren • {unit} • {year}")}</p>
                </div>
            </div>
            <div class="kpis">
                <div class="kpi"><div class="kpi-top"><span class="kpi-label">"Kepatuhan CP Rata-rata"</span></div><div class="kpi-value">"88,4"<span class="unit">"%"</span></div></div>
                <div class="kpi"><div class="kpi-top"><span class="kpi-label">"Ketepatan Waktu SPM"</span></div><div class="kpi-value">"92,1"<span class="unit">"%"</span></div></div>
                <div class="kpi"><div class="kpi-top"><span class="kpi-label">"Penyelesaian RTL"</span></div><div class="kpi-value">"79,0"<span class="unit">"%"</span></div></div>
                <div class="kpi"><div class="kpi-top"><span class="kpi-label">"Indikator Tercapai"</span></div><div class="kpi-value">"78"<span class="unit">"%"</span></div></div>
            </div>
            <div class="card" style="margin-top:16px">
                <div class="card-head"><h3>"Perbandingan Capaian per Unit"</h3></div>
                <div class="chart">
                    <div class="bars">
                        {[("IGD", 84), ("ICU", 62), ("Melati", 79), ("Mawar", 91), ("Bedah", 86), ("Farmasi", 94)].into_iter().map(|(lbl, val)| {
                            view! {
                                <div class="bar-col">
                                    <div class="bar"><i style=format!("height:{val}%")></i></div>
                                    <span class="bar-label">{lbl}</span>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                </div>
            </div>
        }.into_any(),
        "settings-account" | "settings-system" => {
            let default_tab = if slug == "settings-system" { 3 } else { 0 };
            let (tab, set_tab) = signal(default_tab);
            view! {
                <div class="page-head">
                    <div>
                        <div class="crumb">"Pengaturan / Preferensi"</div>
                        <h1>"Preferensi"</h1>
                        <p class="subtitle">"Pengaturan akun, notifikasi, tampilan, dan lembar kerja default."</p>
                    </div>
                </div>
                <div class="tabs">
                    <button type="button" class="tab" class:active=move || tab.get() == 0 on:click=move |_| set_tab.set(0)>"Akun"</button>
                    <button type="button" class="tab" class:active=move || tab.get() == 1 on:click=move |_| set_tab.set(1)>"Notifikasi"</button>
                    <button type="button" class="tab" class:active=move || tab.get() == 2 on:click=move |_| set_tab.set(2)>"Tampilan"</button>
                    <button type="button" class="tab" class:active=move || tab.get() == 3 on:click=move |_| set_tab.set(3)>"Sistem"</button>
                </div>
                <div class="card" style="margin-top:12px">
                    {move || match tab.get() {
                        0 => view! {
                            <div class="form-grid">
                                <div class="field"><label>"Nama Unit Kerja"</label><input class="input" value="Komite Mutu & Keselamatan Pasien" readonly/></div>
                                <div class="field"><label>"Instansi"</label><input class="input" value="RSUD Sultan Syarif Mohamad Alkadrie" readonly/></div>
                                <div class="field"><label>"Unit Default"</label>
                                    <select class="input" on:change=move |ev| { let v = event_target_value(&ev); set_selected_unit.set(v.clone()); storage_set("aureka-unit", &v); }>
                                        {UNITS.iter().map(|u| { let s = (*u).to_string(); let c = s.clone(); view! { <option value=s selected=move || selected_unit.get() == c>{*u}</option> } }).collect_view()}
                                    </select>
                                </div>
                                <div class="field"><label>"Tahun Default"</label>
                                    <select class="input" on:change=move |ev| { let v = event_target_value(&ev); set_selected_year.set(v.clone()); storage_set("aureka-year", &v); }>
                                        {YEARS.iter().map(|y| { let s = (*y).to_string(); let c = s.clone(); view! { <option value=s selected=move || selected_year.get() == c>{*y}</option> } }).collect_view()}
                                    </select>
                                </div>
                            </div>
                        }.into_any(),
                        1 => view! {
                            <div class="check-list">
                                <label class="row"><input type="checkbox" checked/><span>"Peringatan insiden keselamatan pasien baru"</span></label>
                                <label class="row"><input type="checkbox" checked/><span>"Pengingat batas waktu pelaporan SPM bulanan"</span></label>
                                <label class="row"><input type="checkbox" checked/><span>"Notifikasi verifikasi indikator mutu IKP/INM"</span></label>
                            </div>
                        }.into_any(),
                        2 => view! {
                            <div class="form-grid">
                                <div class="field">
                                    <label>"Tema Visual"</label>
                                    <div class="seg">
                                        {THEMES.iter().map(|(id, label)| {
                                            let id_str = (*id).to_string();
                                            let id_cmp = id_str.clone();
                                            view! {
                                                <button type="button" class:active=move || theme.get() == id_cmp on:click=move |_| {
                                                    set_theme.set(id_str.clone());
                                                    storage_set("aureka-theme", &id_str);
                                                    apply_theme_and_mode(&id_str, &mode.get_untracked());
                                                }>{*label}</button>
                                            }
                                        }).collect_view()}
                                    </div>
                                </div>
                                <div class="field">
                                    <label>"Mode Warna"</label>
                                    <div class="seg">
                                        {MODES.iter().map(|(id, label)| {
                                            let id_str = (*id).to_string();
                                            let id_cmp = id_str.clone();
                                            view! {
                                                <button type="button" class:active=move || mode.get() == id_cmp on:click=move |_| {
                                                    set_mode.set(id_str.clone());
                                                    storage_set("aureka-mode", &id_str);
                                                    apply_theme_and_mode(&theme.get_untracked(), &id_str);
                                                }>{*label}</button>
                                            }
                                        }).collect_view()}
                                    </div>
                                </div>
                            </div>
                        }.into_any(),
                        _ => view! {
                            <div class="kv-list">
                                <div class="kv"><span>"Mode Workspace"</span><strong>"Sintetis (Local)"</strong></div>
                                <div class="kv"><span>"Lembar Kerja Aktif"</span><strong>{move || format!("{} • {}", selected_unit.get(), selected_year.get())}</strong></div>
                                <div class="kv"><span>"Versi Antarmuka"</span><strong class="mono">"AUREKA 2026"</strong></div>
                                <div style="margin-top:12px">
                                    <button class="btn btn-primary" on:click=move |_| show_toast("Pengaturan sistem berhasil disimpan.")>"Simpan Perubahan"</button>
                                </div>
                            </div>
                        }.into_any(),
                    }}
                </div>
            }.into_any()
        }
        _ => {
            // Stub modules from data.json
            let stub = &data["STUBS"][slug];
            let crumb = str_field(stub, "crumb");
            let title = {
                let t = str_field(stub, "title");
                if t.is_empty() { slug.to_string() } else { t }
            };
            let subtitle = str_field(stub, "subtitle");
            let tabs = unwrap_array(&stub["tabs"]);
            let (active_tab, set_active_tab) = signal(0usize);
            let workflow = unwrap_array(&stub["workflow"]);
            let acceptance = unwrap_array(&stub["acceptance"]);

            view! {
                <div class="page-head">
                    <div>
                        {(!crumb.is_empty()).then(|| view! { <div class="crumb">{crumb}</div> })}
                        <h1>{title}</h1>
                        <p class="subtitle">{if subtitle.is_empty() { format!("Lembar kerja {unit} • Tahun {year}") } else { format!("{subtitle} ({unit} • {year})") }}</p>
                    </div>
                </div>
                {(!tabs.is_empty()).then(|| view! {
                    <div class="tabs">
                        {tabs.into_iter().enumerate().map(|(i, t)| {
                            let label = t.as_str().unwrap_or_default().to_string();
                            view! {
                                <button type="button" class="tab" class:active=move || active_tab.get() == i on:click=move |_| set_active_tab.set(i)>{label}</button>
                            }
                        }).collect_view()}
                    </div>
                })}
                <div class="grid-two" style="margin-top:12px">
                    <div class="card">
                        <div class="card-head"><h3>"Alur Kerja"</h3></div>
                        <ul class="bullet-list">
                            {workflow.into_iter().map(|w| view! { <li>{w.as_str().unwrap_or_default().to_string()}</li> }).collect_view()}
                        </ul>
                    </div>
                    <div class="card">
                        <div class="card-head"><h3>"Kriteria Penerimaan"</h3></div>
                        <ul class="bullet-list">
                            {acceptance.into_iter().map(|a| view! { <li>{a.as_str().unwrap_or_default().to_string()}</li> }).collect_view()}
                        </ul>
                    </div>
                </div>
            }.into_any()
        }
    }
}

fn render_panel(title: &str, item: &Value, slug: &'static str) -> AnyView {
    let entries: Vec<(String, String)> = item
        .as_object()
        .map(|obj| {
            obj.iter()
                .filter(|(_, v)| !v.is_array() && !v.is_object())
                .map(|(k, v)| {
                    let s = match v {
                        Value::String(s) => s.clone(),
                        Value::Number(n) => n.to_string(),
                        Value::Bool(b) => if *b { "Ya".to_string() } else { "Tidak".to_string() },
                        _ => v.to_string(),
                    };
                    (k.clone(), s)
                })
                .collect()
        })
        .unwrap_or_default();

    view! {
        <aside class="ctx-panel open" role="dialog" aria-label=title.to_string()>
            <div class="panel-head">
                <h3>{title.to_string()}</h3>
                <button class="icon-btn" on:click=move |_| navigate(slug, None) aria-label="Tutup panel">"×"</button>
            </div>
            <div class="panel-body">
                <div class="kv-list">
                    {entries.into_iter().map(|(k, v)| view! {
                        <div class="kv">
                            <span>{k}</span>
                            <strong>{v}</strong>
                        </div>
                    }).collect_view()}
                </div>
            </div>
        </aside>
    }.into_any()
}
