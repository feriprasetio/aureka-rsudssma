#![allow(dead_code)]

use leptos::prelude::*;
use serde_json::Value;
use std::collections::HashMap;
use web_sys::wasm_bindgen::JsCast;
use web_sys::wasm_bindgen::closure::Closure;

const DATA_JSON: &str = include_str!("../data.json");
const ICONS_JSON: &str = include_str!("../icons.json");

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
            Value::Bool(b) => Some(b.to_string()),
            _ => None,
        })
        .unwrap_or_default()
}

fn icon_svg(icons: &HashMap<String, String>, name: &str) -> String {
    let path = icons
        .get(name)
        .map(|s| s.as_str())
        .unwrap_or("<circle cx='12' cy='12' r='9'/>");
    format!(
        "<svg viewBox='0 0 24 24' width='16' height='16' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'>{path}</svg>"
    )
}

fn set_doc_attr(attr: &str, val: &str) {
    if let Some(doc) = web_sys::window().and_then(|w| w.document())
        && let Some(el) = doc.document_element()
    {
        let _ = el.set_attribute(attr, val);
    }
}

#[component]
pub fn AurekaApp() -> impl IntoView {
    let data: Value = serde_json::from_str(DATA_JSON).unwrap_or(Value::Null);
    let icons: HashMap<String, String> = serde_json::from_str(ICONS_JSON).unwrap_or_default();
    let data_stored = StoredValue::new(data);
    let icons_stored = StoredValue::new(icons);

    let (route, set_route) = signal(parse_hash(&current_hash()));
    let (sidebar_open, set_sidebar_open) = signal(false);
    let (sim_open, set_sim_open) = signal(false);
    let (sim_state, set_sim_state) = signal("normal".to_string());
    let (theme_open, set_theme_open) = signal(false);
    let (theme, set_theme) = signal("alkadrie".to_string());
    let (mode, set_mode) = signal("system".to_string());
    let (cmd_open, set_cmd_open) = signal(false);
    let (cmd_query, set_cmd_query) = signal(String::new());
    let (import_open, set_import_open) = signal(false);
    let (notif_open, set_notif_open) = signal(false);
    let (toast, set_toast) = signal(Option::<String>::None);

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

    let show_toast = move |msg: &str| {
        set_toast.set(Some(msg.to_string()));
    };

    view! {
        <a href="#main" class="skip-link">"Lewati ke konten utama"</a>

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

        <Show when=move || sim_open.get()>
            <aside id="simDrawer" class="sim-drawer open" role="dialog" aria-label="Simulator state UI">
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
                                    class="sim-opt"
                                    class:active=move || sim_state.get() == id_active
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
        </Show>

        <Show when=move || sidebar_open.get()>
            <div class="sidebar-backdrop open" on:click=move |_| set_sidebar_open.set(false)></div>
        </Show>

        <div class="app">
            <aside class="sidebar" class:open=move || sidebar_open.get() id="sidebar" aria-label="Navigasi utama">
                <div class="brand">
                    <div class="brand-mark" aria-hidden="true">"A"</div>
                    <div class="brand-text">
                        <strong>"AUREKA"</strong>
                        <span>"RSUD SSMA • Mutu & Keselamatan"</span>
                    </div>
                    <button class="icon-btn sidebar-close" on:click=move |_| set_sidebar_open.set(false) aria-label="Tutup navigasi">
                        <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "x"))></span>
                    </button>
                </div>

                <nav class="nav" id="nav">
                    {nav_groups.iter().map(|grp| {
                        let group_label = str_field(grp, "group");
                        let items = unwrap_array(&grp["items"]);
                        view! {
                            <div class="nav-group">
                                <div class="nav-group-label">{group_label}</div>
                                {items.iter().map(|item| {
                                    let slug = str_field(item, "slug");
                                    let label = str_field(item, "label");
                                    let icon_name = str_field(item, "icon");
                                    let badge = str_field(item, "badge");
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
                                            <span class="nav-icon" inner_html=svg></span>
                                            <span class="nav-label">{label}</span>
                                            {(!badge.is_empty()).then(|| view! { <span class="nav-badge">{badge}</span> })}
                                        </a>
                                    }
                                }).collect_view()}
                            </div>
                        }
                    }).collect_view()}

                    <div class="nav-group">
                        <div class="nav-group-label">"Akses Cepat"</div>
                        {quick_links.iter().map(|q| {
                            let slug = str_field(q, "slug");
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
                                    <span class="nav-icon" inner_html=svg></span>
                                    <span class="nav-label">{label}</span>
                                </a>
                            }
                        }).collect_view()}
                    </div>
                </nav>

                <div class="sidebar-foot">
                    <div class="quota" aria-label="Ringkasan penggunaan provider">
                        <div class="quota-row"><span>"Neon compute"</span><span>"42%"</span></div>
                        <div class="quota-bar"><i style="width:42%"></i></div>
                        <div class="quota-row"><span>"Cloudflare requests"</span><span>"18%"</span></div>
                        <div class="quota-bar"><i style="width:18%"></i></div>
                        <div class="quota-note">"Snapshot tertunda • sumber: provider API (simulasi)"</div>
                    </div>
                </div>
            </aside>

            <div class="main">
                <header class="topbar">
                    <button class="icon-btn" id="menuBtn" aria-label="Buka navigasi" on:click=move |_| set_sidebar_open.update(|v| *v = !*v)>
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
                        <button class="icon-btn" id="bellBtn" title="Notifikasi" aria-label="Notifikasi" on:click=move |_| set_notif_open.update(|v| *v = !*v)>
                            <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "bell"))></span>
                            <span class="notif-dot" aria-hidden="true"></span>
                        </button>
                        <div class="pop-wrap">
                            <button class="icon-btn" id="themeBtn" title="Tampilan" aria-label="Tampilan" on:click=move |_| set_theme_open.update(|v| *v = !*v)>
                                <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "palette"))></span>
                            </button>
                            <Show when=move || theme_open.get()>
                                <div class="pop open" id="themePop" role="dialog" aria-label="Pengaturan tampilan">
                                    <div class="pop-title">"Tema visual"</div>
                                    <div class="theme-grid">
                                        {["alkadrie", "emerald", "slate", "indigo", "rose", "amber"].into_iter().map(|t| {
                                            let t_str = t.to_string();
                                            let t_cmp = t_str.clone();
                                            view! {
                                                <button
                                                    class="chip"
                                                    class:active=move || theme.get() == t_cmp
                                                    on:click=move |_| {
                                                        set_theme.set(t_str.clone());
                                                        set_doc_attr("data-theme", &t_str);
                                                    }
                                                >{t}</button>
                                            }
                                        }).collect_view()}
                                    </div>
                                    <div class="pop-title" style="margin-top:10px">"Mode"</div>
                                    <div class="theme-grid">
                                        {["system", "light", "dark"].into_iter().map(|m| {
                                            let m_str = m.to_string();
                                            let m_cmp = m_str.clone();
                                            view! {
                                                <button
                                                    class="chip"
                                                    class:active=move || mode.get() == m_cmp
                                                    on:click=move |_| {
                                                        set_mode.set(m_str.clone());
                                                        set_doc_attr("data-mode", &m_str);
                                                    }
                                                >{m}</button>
                                            }
                                        }).collect_view()}
                                    </div>
                                </div>
                            </Show>
                        </div>
                    </div>
                </header>

                <main id="main" class="content" tabindex="-1">
                    {move || {
                        let st = sim_state.get();
                        if st == "loading" {
                            return view! {
                                <div class="state-card">
                                    <h3>"Memuat data…"</h3>
                                    <p>"Menarik snapshot sintetis dari workspace."</p>
                                </div>
                            }.into_any();
                        }
                        if st == "offline" || st == "error" || st == "unauthorized" {
                            return view! {
                                <div class="state-card">
                                    <h3>{format!("Simulasi state: {st}")}</h3>
                                    <p>"Ini adalah simulasi kontrak UI. Pilih 'normal' di Simulator untuk kembali."</p>
                                    <button class="btn primary" on:click=move |_| set_sim_state.set("normal".to_string())>"Kembali ke Normal"</button>
                                </div>
                            }.into_any();
                        }

                        let r = route.get();
                        let d = data_stored.get_value();
                        let ic = icons_stored.get_value();
                        view! {
                            <div>
                                {(st != "normal").then(|| view! {
                                    <div class="banner-warn">
                                        <strong>{format!("Simulator aktif: {st}")}</strong>
                                        " — menampilkan perilaku state UI."
                                    </div>
                                })}
                                {render_route(&r, &d, &ic, show_toast)}
                            </div>
                        }.into_any()
                    }}
                </main>
            </div>
        </div>

        <Show when=move || cmd_open.get()>
            <div class="modal-backdrop open" on:click=move |_| set_cmd_open.set(false)>
                <div class="modal" on:click=move |ev| ev.stop_propagation()>
                    <div class="modal-head">
                        <input
                            type="search"
                            class="cmd-input"
                            placeholder="Ketik nama halaman (mis. Indikator, Keselamatan, NARA)…"
                            prop:value=move || cmd_query.get()
                            on:input=move |ev| set_cmd_query.set(event_target_value(&ev))
                        />
                        <button class="icon-btn" on:click=move |_| set_cmd_open.set(false)>
                            <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "x"))></span>
                        </button>
                    </div>
                    <div class="modal-body">
                        {move || {
                            let q = cmd_query.get().to_lowercase();
                            let d = data_stored.get_value();
                            let groups = unwrap_array(&d["NAV"]);
                            let mut matches = Vec::new();
                            for g in groups {
                                for item in unwrap_array(&g["items"]) {
                                    let label = str_field(&item, "label");
                                    let slug = str_field(&item, "slug");
                                    if q.is_empty() || label.to_lowercase().contains(&q) || slug.to_lowercase().contains(&q) {
                                        matches.push((slug, label));
                                    }
                                }
                            }
                            matches.into_iter().take(12).map(|(slug, label)| {
                                let s = slug.clone();
                                view! {
                                    <button class="cmd-item" on:click=move |_| {
                                        navigate(&s, None);
                                        set_cmd_open.set(false);
                                    }>
                                        <span>{label}</span>
                                        <span class="muted">{format!("#/{slug}")}</span>
                                    </button>
                                }
                            }).collect_view()
                        }}
                    </div>
                </div>
            </div>
        </Show>

        <Show when=move || import_open.get()>
            <div class="modal-backdrop open" on:click=move |_| set_import_open.set(false)>
                <div class="modal" on:click=move |ev| ev.stop_propagation()>
                    <div class="modal-head">
                        <h3>"Import Center (Simulasi)"</h3>
                        <button class="icon-btn" on:click=move |_| set_import_open.set(false)>
                            <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "x"))></span>
                        </button>
                    </div>
                    <div class="modal-body">
                        <p>"Unggah berkas XLSX/CSV untuk validasi struktur indikator mutu, realcost, atau sensus harian."</p>
                        <div class="modal-actions">
                            <button class="btn primary" on:click=move |_| {
                                set_import_open.set(false);
                                show_toast("Simulasi impor berhasil divalidasi (0 error).");
                            }>"Jalankan Validasi Contoh"</button>
                            <button class="btn" on:click=move |_| set_import_open.set(false)>"Tutup"</button>
                        </div>
                    </div>
                </div>
            </div>
        </Show>

        <Show when=move || notif_open.get()>
            <div class="modal-backdrop open" on:click=move |_| set_notif_open.set(false)>
                <div class="modal" on:click=move |ev| ev.stop_propagation()>
                    <div class="modal-head">
                        <h3>"Notifikasi Workspace"</h3>
                        <button class="icon-btn" on:click=move |_| set_notif_open.set(false)>
                            <span inner_html=icons_stored.with_value(|ic| icon_svg(ic, "x"))></span>
                        </button>
                    </div>
                    <div class="modal-body">
                        <div class="list-item"><strong>"IKP-01"</strong>" — Capaian triwulan memerlukan verifikasi komite."</div>
                        <div class="list-item"><strong>"INS-2026-041"</strong>" — Laporan keselamatan pasien menunggu grading."</div>
                        <div class="list-item"><strong>"SPM-01"</strong>" — Pembaruan target waktu tanggap IGD."</div>
                    </div>
                </div>
            </div>
        </Show>

        <Show when=move || toast.get().is_some()>
            <div class="toast open" role="status">
                <span>{move || toast.get().unwrap_or_default()}</span>
                <button class="icon-btn" on:click=move |_| set_toast.set(None)>"×"</button>
            </div>
        </Show>
    }
}

fn render_route(
    route: &Route,
    data: &Value,
    _icons: &HashMap<String, String>,
    show_toast: impl Fn(&str) + Copy + Send + Sync + 'static,
) -> AnyView {
    let slug = route.slug.as_str();
    let detail_id = route.id.clone();

    match slug {
        "dashboard" => {
            let kpis = unwrap_array(&data["KPI_DATA"]);
            let prios = unwrap_array(&data["PRIO_DETAIL"]);
            let selected_prio = detail_id.as_ref().and_then(|id| {
                prios.iter().find(|p| str_field(p, "id") == *id).cloned()
            });
            view! {
                <div class="page-head">
                    <div>
                        <h1>"Dashboard Mutu & Keselamatan"</h1>
                        <p class="muted">"Ringkasan indikator prioritas RSUD Sultan Syarif Mohamad Alkadrie"</p>
                    </div>
                </div>
                <div class="kpi-grid">
                    {kpis.into_iter().map(|k| {
                        view! {
                            <div class="kpi-card">
                                <div class="kpi-label">{str_field(&k, "label")}</div>
                                <div class="kpi-val">{str_field(&k, "value")}</div>
                                <div class="kpi-sub">{str_field(&k, "delta")}</div>
                            </div>
                        }
                    }).collect_view()}
                </div>
                <div class="card" style="margin-top:16px">
                    <div class="card-head"><h3>"Prioritas Tindak Lanjut"</h3></div>
                    <div class="table-wrap">
                        <table class="table">
                            <thead><tr><th>"Kode"</th><th>"Judul"</th><th>"Unit"</th><th>"Status"</th></tr></thead>
                            <tbody>
                                {prios.into_iter().map(|p| {
                                    let id = str_field(&p, "id");
                                    let id_nav = id.clone();
                                    view! {
                                        <tr class="clickable" on:click=move |_| navigate("dashboard", Some(&id_nav))>
                                            <td><strong>{id}</strong></td>
                                            <td>{str_field(&p, "title")}</td>
                                            <td>{str_field(&p, "unit")}</td>
                                            <td><span class="badge">{str_field(&p, "status")}</span></td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                </div>
                {selected_prio.map(|p| render_panel("Detail Prioritas", &p, "dashboard"))}
            }.into_any()
        }
        "quality" => render_table_view(
            "Indikator Mutu PMKP",
            "Profil indikator mutu nasional, prioritas rumah sakit, dan unit.",
            "quality",
            unwrap_array(&data["QUALITY_ROWS"]),
            &[("code", "Kode"), ("title", "Indikator"), ("unit", "Unit"), ("value", "Capaian"), ("target", "Target")],
            detail_id.as_deref(),
        ),
        "safety" => {
            let items = unwrap_array(&data["SAFETY_ITEMS"]);
            render_table_view(
                "Keselamatan Pasien",
                "Antrean laporan insiden, grading risiko, dan investigasi.",
                "safety",
                items,
                &[("id", "ID"), ("title", "Insiden"), ("unit", "Unit"), ("stage", "Tahap"), ("grade", "Grade")],
                detail_id.as_deref(),
            )
        }
        "spm" => render_table_view(
            "SPM dan SPO",
            "Standar Pelayanan Minimal dan Standar Prosedur Operasional.",
            "spm",
            unwrap_array(&data["SPM_ROWS"]),
            &[("id", "ID"), ("title", "Standar"), ("unit", "Unit"), ("value", "Capaian"), ("target", "Target")],
            detail_id.as_deref(),
        ),
        "clinical-pathway" => render_table_view(
            "Audit Clinical Pathway",
            "Kepatuhan clinical pathway dan variasi layanan.",
            "clinical-pathway",
            unwrap_array(&data["CP_ROWS"]),
            &[("id", "ID"), ("diagnosis", "Diagnosis"), ("compliance", "Kepatuhan"), ("los", "LOS"), ("status", "Status")],
            detail_id.as_deref(),
        ),
        "patient-directory" => render_table_view(
            "Direktori Pasien",
            "Daftar pasien dengan ID opaque (tanpa PHI di URL).",
            "patient-directory",
            unwrap_array(&data["PATIENT_ROWS"]),
            &[("id", "ID"), ("unit", "Unit"), ("ward", "Ruang"), ("status", "Status")],
            detail_id.as_deref(),
        ),
        "program-rtl" => render_table_view(
            "Program & RTL",
            "Program kerja mutu 2026 dan rencana tindak lanjut.",
            "program-rtl",
            unwrap_array(&data["PROGRAM_ROWS"]),
            &[("id", "ID"), ("title", "Program"), ("owner", "Penanggung Jawab"), ("progress", "Progres"), ("status", "Status")],
            detail_id.as_deref(),
        ),
        "nara" => {
            let (prompt, set_prompt) = signal(String::new());
            let (reply, set_reply) = signal("Tanyakan ringkasan indikator mutu, tren insiden, atau rekomendasi RTL.".to_string());
            view! {
                <div class="page-head">
                    <div><h1>"NARA AI"</h1><p class="muted">"Asisten analitik mutu & keselamatan pasien (simulasi)"</p></div>
                </div>
                <div class="card">
                    <div class="card-body">
                        <div class="nara-reply">{move || reply.get()}</div>
                        <div class="nara-form" style="margin-top:12px; display:flex; gap:8px;">
                            <input
                                type="text"
                                class="input"
                                placeholder="Tulis pertanyaan untuk NARA…"
                                prop:value=move || prompt.get()
                                on:input=move |ev| set_prompt.set(event_target_value(&ev))
                            />
                            <button class="btn primary" on:click=move |_| {
                                let q = prompt.get();
                                if !q.trim().is_empty() {
                                    set_reply.set(format!("Ringkasan NARA untuk \"{q}\": Capaian IKP-01 berada pada 94.2% (target ≥ 90%), dan 2 laporan insiden berada pada tahap verifikasi."));
                                    set_prompt.set(String::new());
                                }
                            }>"Tanya"</button>
                        </div>
                    </div>
                </div>
            }.into_any()
        }
        "insights" => view! {
            <div class="page-head">
                <div><h1>"Analitik Rumah Sakit"</h1><p class="muted">"Perbandingan antar unit, tren bulanan, dan korelasi mutu."</p></div>
            </div>
            <div class="kpi-grid">
                <div class="kpi-card"><div class="kpi-label">"Kepatuhan CP Rata-rata"</div><div class="kpi-val">"88.4%"</div></div>
                <div class="kpi-card"><div class="kpi-label">"Ketepatan Waktu SPM"</div><div class="kpi-val">"92.1%"</div></div>
                <div class="kpi-card"><div class="kpi-label">"Penyelesaian RTL"</div><div class="kpi-val">"79.0%"</div></div>
            </div>
        }.into_any(),
        "settings-account" | "settings-system" => {
            let default_tab = if slug == "settings-system" { 3 } else { 0 };
            let (tab, set_tab) = signal(default_tab);
            view! {
                <div class="page-head">
                    <div><h1>"Preferensi"</h1><p class="muted">"Pengaturan akun, notifikasi, tampilan, dan sistem."</p></div>
                </div>
                <div class="tabs">
                    <button class="tab" class:active=move || tab.get() == 0 on:click=move |_| set_tab.set(0)>"Akun"</button>
                    <button class="tab" class:active=move || tab.get() == 1 on:click=move |_| set_tab.set(1)>"Notifikasi"</button>
                    <button class="tab" class:active=move || tab.get() == 2 on:click=move |_| set_tab.set(2)>"Tampilan"</button>
                    <button class="tab" class:active=move || tab.get() == 3 on:click=move |_| set_tab.set(3)>"Sistem"</button>
                </div>
                <div class="card" style="margin-top:12px">
                    <div class="card-body">
                        {move || match tab.get() {
                            0 => view! { <div><h3>"Profil Akun"</h3><p>"Komite Mutu & Keselamatan Pasien — RSUD SSMA"</p></div> }.into_any(),
                            1 => view! { <div><h3>"Preferensi Notifikasi"</h3><p>"Peringatan insiden baru dan batas waktu pelaporan SPM aktif."</p></div> }.into_any(),
                            2 => view! { <div><h3>"Tampilan"</h3><p>"Gunakan tombol palet di bilah atas untuk mengganti tema dan mode gelap/terang."</p></div> }.into_any(),
                            _ => view! {
                                <div>
                                    <h3>"Konfigurasi Sistem"</h3>
                                    <p>"Mode: Workspace Sintetis • Versi UI: AUREKA 2026"</p>
                                    <button class="btn primary" on:click=move |_| show_toast("Pengaturan sistem disimpan.")>"Simpan Perubahan"</button>
                                </div>
                            }.into_any(),
                        }}
                    </div>
                </div>
            }.into_any()
        }
        _ => {
            let stub = &data["STUBS"][slug];
            let title = {
                let t = str_field(stub, "title");
                if t.is_empty() { slug.to_string() } else { t }
            };
            let subtitle = str_field(stub, "subtitle");
            let kpis = unwrap_array(&stub["kpis"]);
            let rows = unwrap_array(&stub["rows"]);
            view! {
                <div class="page-head">
                    <div>
                        <h1>{title}</h1>
                        {(!subtitle.is_empty()).then(|| view! { <p class="muted">{subtitle}</p> })}
                    </div>
                </div>
                {(!kpis.is_empty()).then(|| view! {
                    <div class="kpi-grid" style="margin-bottom:16px">
                        {kpis.into_iter().map(|k| view! {
                            <div class="kpi-card">
                                <div class="kpi-label">{str_field(&k, "label")}</div>
                                <div class="kpi-val">{str_field(&k, "value")}</div>
                            </div>
                        }).collect_view()}
                    </div>
                })}
                <div class="card">
                    <div class="card-body">
                        {if rows.is_empty() {
                            view! { <p class="muted">"Modul aktif dengan data sintetis siap pakai."</p> }.into_any()
                        } else {
                            view! {
                                <div class="table-wrap">
                                    <table class="table">
                                        <tbody>
                                            {rows.into_iter().map(|r| {
                                                let text = r.to_string();
                                                view! { <tr><td>{text}</td></tr> }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            }.into_any()
                        }}
                    </div>
                </div>
            }.into_any()
        }
    }
}

fn render_table_view(
    title: &str,
    subtitle: &str,
    slug: &'static str,
    rows: Vec<Value>,
    cols: &[(&'static str, &'static str)],
    detail_id: Option<&str>,
) -> AnyView {
    let id_key = cols.first().map(|c| c.0).unwrap_or("id");
    let selected = detail_id.and_then(|id| {
        rows.iter()
            .find(|r| str_field(r, id_key) == id || str_field(r, "id") == id)
            .cloned()
    });

    view! {
        <div class="page-head">
            <div>
                <h1>{title.to_string()}</h1>
                <p class="muted">{subtitle.to_string()}</p>
            </div>
        </div>
        <div class="card">
            <div class="table-wrap">
                <table class="table">
                    <thead>
                        <tr>
                            {cols.iter().map(|(_, label)| view! { <th>{label.to_string()}</th> }).collect_view()}
                        </tr>
                    </thead>
                    <tbody>
                        {rows.into_iter().map(|r| {
                            let row_id = {
                                let v = str_field(&r, id_key);
                                if v.is_empty() { str_field(&r, "id") } else { v }
                            };
                            let row_id_nav = row_id.clone();
                            view! {
                                <tr class="clickable" on:click=move |_| navigate(slug, Some(&row_id_nav))>
                                    {cols.iter().map(|(k, _)| {
                                        let val = str_field(&r, k);
                                        view! { <td>{val}</td> }
                                    }).collect_view()}
                                </tr>
                            }
                        }).collect_view()}
                    </tbody>
                </table>
            </div>
        </div>
        {selected.map(|item| render_panel(title, &item, slug))}
    }.into_any()
}

fn render_panel(title: &str, item: &Value, slug: &'static str) -> AnyView {
    let entries: Vec<(String, String)> = item
        .as_object()
        .map(|obj| {
            obj.iter()
                .map(|(k, v)| {
                    let s = match v {
                        Value::String(s) => s.clone(),
                        Value::Number(n) => n.to_string(),
                        Value::Bool(b) => b.to_string(),
                        _ => v.to_string(),
                    };
                    (k.clone(), s)
                })
                .collect()
        })
        .unwrap_or_default();

    view! {
        <aside class="panel open" role="dialog" aria-label="Detail item">
            <div class="panel-head">
                <h3>{format!("Detail — {title}")}</h3>
                <button class="icon-btn" on:click=move |_| navigate(slug, None) aria-label="Tutup panel">"×"</button>
            </div>
            <div class="panel-body">
                {entries.into_iter().map(|(k, v)| view! {
                    <div class="detail-row">
                        <div class="detail-key">{k}</div>
                        <div class="detail-val">{v}</div>
                    </div>
                }).collect_view()}
            </div>
        </aside>
    }.into_any()
}
