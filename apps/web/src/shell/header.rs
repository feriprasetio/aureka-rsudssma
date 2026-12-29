use crate::doc_generator::download_csv;
use crate::shell::command_palette::{CommandAction, CommandItem};
use crate::shell::icons::Icon;
use crate::shell::overlays::Popover;
use leptos::prelude::*;
use web_sys::wasm_bindgen::JsCast;

const THEMES: &[(&str, &str, &str)] = &[
    ("alkadrie", "Alkadrie", "#0E7C3B"),
    ("minimalis", "Minimalis", "#1D1D1F"),
    ("modern", "Modern", "#1E56A0"),
];

const MODES: &[(&str, &str, &str)] = &[
    ("light", "Terang", "sun"),
    ("dark", "Gelap", "moon"),
    ("system", "Sistem", "monitor"),
];

const DENSITIES: &[(&str, &str)] = &[("comfortable", "Lega"), ("compact", "Rapat")];

const TEXT_SIZES: &[(&str, &str)] = &[("small", "Kecil"), ("normal", "Normal"), ("large", "Besar")];

const PERIODS: &[&str] = &["2027", "2026", "2025", "2024"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeaderPopover {
    Period,
    Search,
    Transfer,
    ControlCenter,
    Chat,
    Notifications,
    Profile,
}

fn detect_shortcut_label() -> &'static str {
    let is_apple = web_sys::window()
        .and_then(|w| {
            js_sys::Reflect::get(&w, &web_sys::wasm_bindgen::JsValue::from_str("navigator")).ok()
        })
        .and_then(|nav| {
            js_sys::Reflect::get(&nav, &web_sys::wasm_bindgen::JsValue::from_str("userAgent")).ok()
        })
        .and_then(|ua| ua.as_string())
        .is_some_and(|ua| {
            let lower = ua.to_lowercase();
            lower.contains("mac os")
                || lower.contains("macintosh")
                || lower.contains("iphone")
                || lower.contains("ipad")
        });
    if is_apple { "⌘K" } else { "Ctrl+K" }
}

fn compute_initials(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return "SA".to_string();
    }
    if trimmed.eq_ignore_ascii_case("superadmin") || trimmed.eq_ignore_ascii_case("super admin") {
        return "SA".to_string();
    }
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() >= 2 {
        let mut out = String::new();
        if let Some(c1) = words[0].chars().next() {
            out.extend(c1.to_uppercase());
        }
        if let Some(c2) = words[1].chars().next() {
            out.extend(c2.to_uppercase());
        }
        if !out.is_empty() {
            return out;
        }
    }
    let out: String = trimmed
        .chars()
        .filter(|c| c.is_alphanumeric())
        .take(2)
        .flat_map(|c| c.to_uppercase())
        .collect();
    if out.is_empty() {
        "SA".to_string()
    } else {
        out
    }
}

fn is_import_capable_slug(slug: &str) -> bool {
    matches!(
        slug,
        "staff-directory"
            | "workforce"
            | "sdm"
            | "logbook-inm"
            | "logbook-spm"
            | "logbook"
            | "kpi-unit"
            | "monitoring-unit"
            | "spo-sk"
            | "clinical-pathway"
            | "patient-register"
            | "risk-register"
            | "incident-safety"
            | "import-center"
            | "workbook"
    )
}

fn trigger_dom_button_by_selector(selector: &str) -> bool {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return false;
    };
    if let Ok(Some(el)) = doc.query_selector(selector)
        && let Ok(html_el) = el.dyn_into::<web_sys::HtmlElement>()
    {
        html_el.click();
        return true;
    }
    false
}

fn query_all_elements(
    root: &web_sys::wasm_bindgen::JsValue,
    selector: &str,
) -> Vec<web_sys::Element> {
    let mut out = Vec::new();
    let Ok(func) = js_sys::Reflect::get(root, &"querySelectorAll".into()) else {
        return out;
    };
    let Ok(f) = func.dyn_into::<js_sys::Function>() else {
        return out;
    };
    let Ok(list) = f.call1(root, &selector.into()) else {
        return out;
    };
    let len = js_sys::Reflect::get(&list, &"length".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0) as u32;
    for i in 0..len {
        if let Ok(item) = js_sys::Reflect::get(&list, &i.into())
            && let Ok(el) = item.dyn_into::<web_sys::Element>()
        {
            out.push(el);
        }
    }
    out
}

fn trigger_visible_table_csv_export(slug: &str, year: &str) -> bool {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return false;
    };
    for el in query_all_elements(doc.as_ref(), "main button") {
        let text = el.text_content().unwrap_or_default().to_lowercase();
        if text.contains("csv")
            && (text.contains("ekspor") || text.contains("unduh"))
            && let Ok(html_el) = el.dyn_into::<web_sys::HtmlElement>()
        {
            html_el.click();
            return true;
        }
    }
    let Ok(Some(table)) = doc.query_selector("main table") else {
        return false;
    };
    let headers: Vec<String> = query_all_elements(table.as_ref(), "thead th")
        .into_iter()
        .map(|n| n.text_content().unwrap_or_default().trim().to_string())
        .collect();
    let mut rows: Vec<Vec<String>> = Vec::new();
    for tr in query_all_elements(table.as_ref(), "tbody tr") {
        let row: Vec<String> = query_all_elements(tr.as_ref(), "td")
            .into_iter()
            .map(|td| td.text_content().unwrap_or_default().trim().to_string())
            .collect();
        if !row.is_empty() {
            rows.push(row);
        }
    }
    if headers.is_empty() && rows.is_empty() {
        return false;
    }
    let hdr_refs: Vec<&str> = headers.iter().map(String::as_str).collect();
    let filename = format!("aureka-{slug}-{year}.csv");
    download_csv(&filename, &hdr_refs, &rows);
    true
}

fn download_import_template(slug: &str) {
    match slug {
        "staff-directory" | "workforce" | "sdm" => {
            download_csv(
                "template-impor-sdm-rsud-ssma.csv",
                &[
                    "NIP",
                    "Nama Lengkap",
                    "Profesi",
                    "Unit Kerja",
                    "Status Kepegawaian",
                ],
                &[vec![
                    "199001012020121001".to_string(),
                    "dr. Contoh Nama, Sp.PD".to_string(),
                    "Dokter Spesialis".to_string(),
                    "Instalasi Rawat Inap".to_string(),
                    "ASN".to_string(),
                ]],
            );
        }
        "spo-sk" => {
            download_csv(
                "template-impor-spo-sk.csv",
                &[
                    "Nomor Dokumen",
                    "Judul",
                    "Kategori",
                    "Revisi",
                    "Tanggal Berlaku",
                ],
                &[vec![
                    "SPO/PMKP/001/2026".to_string(),
                    "Contoh Judul SPO".to_string(),
                    "PMKP".to_string(),
                    "01".to_string(),
                    "2026-01-01".to_string(),
                ]],
            );
        }
        _ => {
            download_csv(
                &format!("template-impor-{slug}.csv"),
                &[
                    "Kode Indikator",
                    "Unit",
                    "Bulan",
                    "Numerator",
                    "Denominator",
                ],
                &[vec![
                    "INM-01".to_string(),
                    "IGD".to_string(),
                    "2026-01".to_string(),
                    "95".to_string(),
                    "100".to_string(),
                ]],
            );
        }
    }
}

fn is_fullscreen_active() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| js_sys::Reflect::get(&d, &"fullscreenElement".into()).ok())
        .is_some_and(|v| !v.is_null() && !v.is_undefined())
}

fn toggle_fullscreen(set_fullscreen: WriteSignal<bool>) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    if is_fullscreen_active() {
        if let Ok(func) = js_sys::Reflect::get(&doc, &"exitFullscreen".into())
            && let Ok(f) = func.dyn_into::<js_sys::Function>()
        {
            let _ = f.call0(&doc);
        }
        set_fullscreen.set(false);
    } else if let Some(el) = doc.document_element() {
        if let Ok(func) = js_sys::Reflect::get(&el, &"requestFullscreen".into())
            && let Ok(f) = func.dyn_into::<js_sys::Function>()
        {
            let _ = f.call0(&el);
        }
        set_fullscreen.set(true);
    }
}

fn focus_search_input() {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("workspace-global-query"))
        && let Ok(input) = el.dyn_into::<web_sys::HtmlInputElement>()
    {
        let _ = input.focus();
    }
}

fn blur_search_input() {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("workspace-global-query"))
        && let Ok(html_el) = el.dyn_into::<web_sys::HtmlElement>()
    {
        let _ = html_el.blur();
    }
}

#[component]
#[allow(clippy::too_many_arguments)]
pub fn Header(
    active_slug: Signal<String>,
    breadcrumb_group: Signal<String>,
    breadcrumb_page: Signal<String>,
    sidebar_collapsed: ReadSignal<bool>,
    on_toggle_sidebar_desktop: Callback<()>,
    on_toggle_sidebar_mobile: Callback<()>,
    cmd_items: Vec<CommandItem>,
    on_execute_cmd: Callback<CommandAction>,
    selected_year: ReadSignal<String>,
    on_select_year: Callback<String>,
    unread_count: ReadSignal<usize>,
    chat_unread_count: ReadSignal<usize>,
    on_open_comms_tab: Callback<String>,
    on_mark_comms_read: Callback<()>,
    on_open_walkthrough: Callback<()>,
    on_navigate: Callback<(String, Option<String>)>,
    theme: ReadSignal<String>,
    on_select_theme: Callback<String>,
    mode: ReadSignal<String>,
    on_select_mode: Callback<String>,
    density: ReadSignal<String>,
    on_select_density: Callback<String>,
    text_size: ReadSignal<String>,
    on_select_text_size: Callback<String>,
    presentation_mode: ReadSignal<bool>,
    on_toggle_presentation: Callback<bool>,
    on_reset_control_center: Callback<()>,
    on_copy_link: Callback<()>,
    on_refresh_page: Callback<()>,
    on_notify: Callback<String>,
    user_display_name: Signal<String>,
    user_role: Signal<String>,
    can_write: Signal<bool>,
    can_manage_system: Signal<bool>,
    unit_label: Signal<String>,
    on_request_logout: Callback<()>,
) -> impl IntoView {
    let (active_popover, set_active_popover) = signal(Option::<HeaderPopover>::None);
    let (search_query, set_search_query) = signal(String::new());
    let (search_active_idx, set_search_active_idx) = signal(0usize);
    let (is_fullscreen, set_is_fullscreen) = signal(is_fullscreen_active());
    let (is_refreshing, set_is_refreshing) = signal(false);
    let shortcut_label = detect_shortcut_label();
    let items_stored = StoredValue::new(cmd_items);

    let filtered_cmd = Memo::new(move |_| {
        let q = search_query.get().trim().to_lowercase();
        items_stored.with_value(|list| {
            list.iter()
                .filter(|item| {
                    q.is_empty()
                        || item.label.to_lowercase().contains(&q)
                        || item.group.to_lowercase().contains(&q)
                        || item.meta.to_lowercase().contains(&q)
                })
                .take(12)
                .cloned()
                .collect::<Vec<_>>()
        })
    });

    Effect::new(move |_| {
        let _ = search_query.get();
        set_search_active_idx.set(0);
    });

    let toggle_popover = move |target: HeaderPopover| {
        set_active_popover.update(|cur| {
            if *cur == Some(target) {
                *cur = None;
            } else {
                *cur = Some(target);
            }
        });
    };

    let close_all = move || set_active_popover.set(None);

    let period_open = Signal::derive(move || active_popover.get() == Some(HeaderPopover::Period));
    let search_open = Signal::derive(move || active_popover.get() == Some(HeaderPopover::Search));
    let transfer_open =
        Signal::derive(move || active_popover.get() == Some(HeaderPopover::Transfer));
    let control_open =
        Signal::derive(move || active_popover.get() == Some(HeaderPopover::ControlCenter));
    let chat_open = Signal::derive(move || active_popover.get() == Some(HeaderPopover::Chat));
    let notif_open =
        Signal::derive(move || active_popover.get() == Some(HeaderPopover::Notifications));
    let profile_open = Signal::derive(move || active_popover.get() == Some(HeaderPopover::Profile));

    let on_search_keydown = move |ev: web_sys::KeyboardEvent| {
        let key = ev.key();
        let list = filtered_cmd.get_untracked();
        let len = list.len();
        match key.as_str() {
            "ArrowDown" => {
                ev.prevent_default();
                set_active_popover.set(Some(HeaderPopover::Search));
                if len > 0 {
                    set_search_active_idx.update(|idx| *idx = (*idx + 1) % len);
                }
            }
            "ArrowUp" => {
                ev.prevent_default();
                set_active_popover.set(Some(HeaderPopover::Search));
                if len > 0 {
                    set_search_active_idx
                        .update(|idx| *idx = if *idx == 0 { len - 1 } else { *idx - 1 });
                }
            }
            "Enter" => {
                ev.prevent_default();
                let idx = search_active_idx.get_untracked();
                if let Some(item) = list.get(idx) {
                    on_execute_cmd.run(item.action.clone());
                    set_search_query.set(String::new());
                    close_all();
                    blur_search_input();
                }
            }
            "Escape" => {
                ev.prevent_default();
                close_all();
                blur_search_input();
            }
            _ => {}
        }
    };

    view! {
        <header class="aureka-header topbar">
            <div class="aureka-header-left">
                <button
                    type="button"
                    id="desktop-sidebar-toggle"
                    class="aureka-icon-btn aureka-desktop-only"
                    title="Ciutkan atau perluas navigasi"
                    aria-label="Ciutkan atau perluas navigasi"
                    on:click=move |_| on_toggle_sidebar_desktop.run(())
                >
                    {move || if sidebar_collapsed.get() {
                        view! { <Icon name="panel-left-open" size=18/> }.into_any()
                    } else {
                        view! { <Icon name="panel-left-close" size=18/> }.into_any()
                    }}
                </button>
                <button
                    type="button"
                    id="mobile-menu-toggle"
                    class="aureka-icon-btn aureka-mobile-only"
                    title="Buka navigasi"
                    aria-label="Buka navigasi"
                    on:click=move |_| on_toggle_sidebar_mobile.run(())
                >
                    <Icon name="menu" size=18/>
                </button>

                <nav class="aureka-breadcrumb" aria-label="Lokasi halaman">
                    <span class="aureka-crumb-group">{move || breadcrumb_group.get()}</span>
                    <span class="aureka-crumb-sep" aria-hidden="true">"/"</span>
                    <span class="aureka-crumb-page" id="dashboard-title">{move || breadcrumb_page.get()}</span>
                </nav>

                <span class="aureka-header-divider aureka-desktop-only" aria-hidden="true"></span>

                <div class="aureka-context-pill">
                    <span class="aureka-context-unit" title=move || unit_label.get()>
                        <span class="aureka-context-dot" aria-hidden="true"></span>
                        <span class="aureka-context-unit-name">{move || unit_label.get()}</span>
                    </span>
                    <span class="aureka-context-sep" aria-hidden="true"></span>
                    <div class="aureka-pop-anchor">
                        <button
                            type="button"
                            id="dashboard-period"
                            class="aureka-period-btn"
                            aria-haspopup="listbox"
                            aria-expanded=move || period_open.get().to_string()
                            title="Pilih tahun aktif"
                            on:click=move |ev| {
                                ev.stop_propagation();
                                toggle_popover(HeaderPopover::Period);
                            }
                        >
                            <span class="tabular-nums">{move || selected_year.get()}</span>
                            <Icon name="chevron-down" size=13/>
                        </button>
                        <Popover
                            open=period_open
                            on_close=Callback::new(move |_| close_all())
                            align="left"
                            aria_label="Pilih tahun aktif"
                        >
                            <div class="aureka-sheet-handle aureka-mobile-only" aria-hidden="true"></div>
                            <div class="aureka-pop-title">"Tahun Aktif"</div>
                            {PERIODS.iter().map(|yr| {
                                let y_click = (*yr).to_string();
                                let y_active = (*yr).to_string();
                                view! {
                                    <button
                                        type="button"
                                        class="aureka-pop-item"
                                        class:active=move || selected_year.get() == y_active
                                        on:click=move |_| {
                                            on_select_year.run(y_click.clone());
                                            close_all();
                                        }
                                    >
                                        <span class="aureka-pop-item-main tabular-nums">{format!("Tahun {yr}")}</span>
                                        <span class="aureka-pop-check"><Icon name="check" size=15/></span>
                                    </button>
                                }
                            }).collect_view()}
                        </Popover>
                    </div>
                </div>
            </div>

            <div class="aureka-header-right preferences">
                <Show when=move || presentation_mode.get()>
                    <button
                        type="button"
                        class="aureka-pres-pill"
                        title="Keluar dari Mode Presentasi Direksi"
                        on:click=move |_| on_toggle_presentation.run(false)
                    >
                        <span>"Presentasi"</span>
                        <Icon name="x" size=13/>
                    </button>
                </Show>

                // 1. Inline Quick Search Pill (Ctrl+K / ⌘K)
                <div class="aureka-pop-anchor aureka-search-anchor">
                    <div
                        class="aureka-search-pill header-search"
                        class:is-focused=move || search_open.get()
                        on:click=move |ev| {
                            ev.stop_propagation();
                            set_active_popover.set(Some(HeaderPopover::Search));
                            focus_search_input();
                        }
                    >
                        <Icon name="search" size=15 class="aureka-search-icon"/>
                        <input
                            id="workspace-global-query"
                            type="text"
                            class="aureka-search-input"
                            placeholder="Cari cepat…"
                            autocomplete="off"
                            role="combobox"
                            aria-label=format!("Cari cepat ({shortcut_label})")
                            aria-autocomplete="list"
                            aria-controls="header-search-listbox"
                            aria-expanded=move || search_open.get().to_string()
                            prop:value=move || search_query.get()
                            on:focus=move |_| set_active_popover.set(Some(HeaderPopover::Search))
                            on:input=move |ev| {
                                set_search_query.set(event_target_value(&ev));
                                set_active_popover.set(Some(HeaderPopover::Search));
                            }
                            on:keydown=on_search_keydown
                        />
                        {move || {
                            if search_query.get().is_empty() {
                                view! {
                                    <kbd class="aureka-kbd aureka-desktop-only">{shortcut_label}</kbd>
                                }.into_any()
                            } else {
                                view! {
                                    <button
                                        type="button"
                                        class="aureka-search-clear"
                                        aria-label="Hapus pencarian"
                                        title="Hapus pencarian"
                                        on:click=move |ev| {
                                            ev.stop_propagation();
                                            set_search_query.set(String::new());
                                            focus_search_input();
                                        }
                                    >
                                        <Icon name="x" size=13/>
                                    </button>
                                }.into_any()
                            }
                        }}
                    </div>
                    <Show when=move || search_open.get()>
                        <div class="aureka-popover-backdrop" on:click=move |_| close_all()></div>
                        <div
                            id="header-search-listbox"
                            class="aureka-popover aureka-popover-right aureka-search-dropdown workspace-search-results"
                            role="listbox"
                            aria-label="Hasil pencarian cepat"
                            on:click=move |ev| ev.stop_propagation()
                        >
                            {move || {
                                let list = filtered_cmd.get();
                                if list.is_empty() {
                                    return view! {
                                        <div class="aureka-cmd-empty">
                                            <Icon name="search" size=18/>
                                            <span>"Tidak ada hasil yang cocok."</span>
                                        </div>
                                    }.into_any();
                                }
                                view! {
                                    <div class="aureka-cmd-list">
                                        {list.into_iter().enumerate().map(|(idx, item)| {
                                            let action = item.action.clone();
                                            view! {
                                                <button
                                                    type="button"
                                                    role="option"
                                                    class="aureka-cmd-item"
                                                    class:active=move || search_active_idx.get() == idx
                                                    aria-selected=move || (search_active_idx.get() == idx).to_string()
                                                    on:mouseenter=move |_| set_search_active_idx.set(idx)
                                                    on:click=move |_| {
                                                        on_execute_cmd.run(action.clone());
                                                        set_search_query.set(String::new());
                                                        close_all();
                                                        blur_search_input();
                                                    }
                                                >
                                                    <span class="aureka-cmd-item-left">
                                                        <Icon name=item.icon size=15/>
                                                        <span class="aureka-cmd-item-text">
                                                            <strong>{item.label}</strong>
                                                            <span class="aureka-cmd-item-group">{item.group}</span>
                                                        </span>
                                                    </span>
                                                    <span class="aureka-cmd-item-meta">{item.meta}</span>
                                                </button>
                                            }
                                        }).collect_view()}
                                    </div>
                                }.into_any()
                            }}
                        </div>
                    </Show>
                </div>

                // 2. Contextual Export / Import (⇅)
                <div class="aureka-pop-anchor">
                    <button
                        type="button"
                        id="header-transfer-btn"
                        class="aureka-icon-btn"
                        class:is-active=move || transfer_open.get()
                        aria-label="Ekspor dan Impor Data"
                        aria-expanded=move || transfer_open.get().to_string()
                        title="Ekspor / Impor Data Halaman Aktif"
                        on:click=move |ev| {
                            ev.stop_propagation();
                            toggle_popover(HeaderPopover::Transfer);
                        }
                    >
                        <Icon name="arrow-up-down" size=17/>
                    </button>
                    <Popover
                        open=transfer_open
                        on_close=Callback::new(move |_| close_all())
                        id="transferPop"
                        aria_label="Ekspor dan Impor Kontekstual"
                    >
                        <div class="aureka-sheet-handle aureka-mobile-only" aria-hidden="true"></div>
                        <div class="aureka-transfer-ctx">
                            <span class="aureka-pop-title">"Ekspor & Impor"</span>
                            <div class="aureka-transfer-meta">
                                {move || format!(
                                    "Halaman: {} · {} · {}",
                                    breadcrumb_page.get(),
                                    unit_label.get(),
                                    selected_year.get()
                                )}
                            </div>
                        </div>
                        <div class="aureka-pop-sep"></div>
                        <div class="aureka-pop-title">"Ekspor"</div>
                        <button
                            type="button"
                            class="aureka-pop-item"
                            on:click=move |_| {
                                close_all();
                                if let Some(w) = web_sys::window() {
                                    let _ = w.print();
                                }
                            }
                        >
                            <span class="aureka-pop-item-main">
                                <Icon name="printer" size=15/>
                                <span>"Cetak / Simpan PDF"</span>
                            </span>
                        </button>
                        <button
                            type="button"
                            class="aureka-pop-item"
                            on:click=move |_| {
                                let slug = active_slug.get_untracked();
                                let yr = selected_year.get_untracked();
                                close_all();
                                if trigger_visible_table_csv_export(&slug, &yr) {
                                    on_notify.run("File CSV halaman aktif sedang diunduh.".to_string());
                                } else {
                                    on_notify.run("Tidak ada tabel aktif untuk diekspor ke CSV.".to_string());
                                }
                            }
                        >
                            <span class="aureka-pop-item-main">
                                <Icon name="download" size=15/>
                                <span>"Ekspor CSV Halaman Aktif"</span>
                            </span>
                        </button>

                        <div class="aureka-pop-sep"></div>
                        <div class="aureka-pop-title">"Impor"</div>
                        {move || {
                            let slug = active_slug.get();
                            if is_import_capable_slug(&slug) && can_write.get() {
                                let slug_tpl = slug.clone();
                                view! {
                                    <button
                                        type="button"
                                        class="aureka-pop-item"
                                        on:click=move |_| {
                                            close_all();
                                            let triggered = trigger_dom_button_by_selector("#worksheet-open")
                                                || trigger_dom_button_by_selector("main input[type='file']");
                                            if !triggered {
                                                on_navigate.run(("import-center".to_string(), None));
                                            }
                                        }
                                    >
                                        <span class="aureka-pop-item-main">
                                            <Icon name="upload" size=15/>
                                            <span>"Impor File (.xlsx / .csv)"</span>
                                        </span>
                                    </button>
                                    <button
                                        type="button"
                                        class="aureka-pop-item"
                                        on:click=move |_| {
                                            close_all();
                                            download_import_template(&slug_tpl);
                                            on_notify.run("Template impor berhasil diunduh.".to_string());
                                        }
                                    >
                                        <span class="aureka-pop-item-main">
                                            <Icon name="file-text" size=15/>
                                            <span>"Unduh Template Impor"</span>
                                        </span>
                                    </button>
                                }.into_any()
                            } else {
                                view! {
                                    <div class="aureka-transfer-readonly">
                                        <p>"Halaman ringkasan bersifat baca-saja. Gunakan modul input untuk mengimpor data:"</p>
                                        <div class="aureka-transfer-shortcuts">
                                            <button
                                                type="button"
                                                class="aureka-chip-btn"
                                                on:click=move |_| {
                                                    close_all();
                                                    on_navigate.run(("logbook-inm".to_string(), None));
                                                }
                                            >"Logbook INM & SPM"</button>
                                            <button
                                                type="button"
                                                class="aureka-chip-btn"
                                                on:click=move |_| {
                                                    close_all();
                                                    on_navigate.run(("staff-directory".to_string(), None));
                                                }
                                            >"Direktori SDM"</button>
                                        </div>
                                    </div>
                                }.into_any()
                            }
                        }}
                    </Popover>
                </div>

                // 3. macOS Control Center (Pusat Kontrol)
                <div class="aureka-pop-anchor">
                    <button
                        type="button"
                        id="control-center-btn"
                        class="aureka-icon-btn"
                        class:is-active=move || control_open.get() || presentation_mode.get()
                        aria-label="Pusat Kontrol"
                        aria-expanded=move || control_open.get().to_string()
                        title="Pusat Kontrol Tampilan & Sesi"
                        on:click=move |ev| {
                            ev.stop_propagation();
                            toggle_popover(HeaderPopover::ControlCenter);
                        }
                    >
                        <Icon name="control-center" size=17/>
                    </button>
                    <Popover
                        open=control_open
                        on_close=Callback::new(move |_| close_all())
                        id="controlCenterPop"
                        aria_label="Pusat Kontrol"
                    >
                        <div class="aureka-sheet-handle aureka-mobile-only" aria-hidden="true"></div>
                        <div class="aureka-cc-head">
                            <span class="aureka-cc-title">"Pusat Kontrol"</span>
                            <button
                                type="button"
                                class="aureka-cc-reset"
                                on:click=move |_| on_reset_control_center.run(())
                            >"Reset"</button>
                        </div>

                        // Row 1: 2 Large Tiles
                        <div class="aureka-cc-tiles">
                            <button
                                type="button"
                                class="aureka-cc-tile"
                                class:is-active=move || presentation_mode.get()
                                aria-pressed=move || presentation_mode.get().to_string()
                                on:click=move |_| on_toggle_presentation.run(!presentation_mode.get_untracked())
                            >
                                <span class="aureka-cc-tile-icon"><Icon name="presentation" size=17/></span>
                                <span class="aureka-cc-tile-label">"Presentasi Direksi"</span>
                                <span class="aureka-cc-tile-state">
                                    {move || if presentation_mode.get() { "Aktif" } else { "Nonaktif" }}
                                </span>
                            </button>
                            <button
                                type="button"
                                class="aureka-cc-tile"
                                class:is-active=move || is_fullscreen.get()
                                aria-pressed=move || is_fullscreen.get().to_string()
                                on:click=move |_| toggle_fullscreen(set_is_fullscreen)
                            >
                                <span class="aureka-cc-tile-icon">
                                    {move || if is_fullscreen.get() {
                                        view! { <Icon name="minimize" size=17/> }.into_any()
                                    } else {
                                        view! { <Icon name="maximize" size=17/> }.into_any()
                                    }}
                                </span>
                                <span class="aureka-cc-tile-label">"Layar Penuh"</span>
                                <span class="aureka-cc-tile-state">
                                    {move || if is_fullscreen.get() { "Aktif" } else { "Normal" }}
                                </span>
                            </button>
                        </div>

                        // Row 2: Tampilan Card
                        <div class="aureka-cc-card">
                            <div class="aureka-pop-title">"Tema"</div>
                            <div class="aureka-seg-group">
                                {MODES.iter().map(|(id, label, icon_name)| {
                                    let id_click = (*id).to_string();
                                    let id_active = (*id).to_string();
                                    let ic = (*icon_name).to_string();
                                    view! {
                                        <button
                                            type="button"
                                            class="aureka-seg-btn"
                                            class:active=move || mode.get() == id_active
                                            on:click=move |_| on_select_mode.run(id_click.clone())
                                        >
                                            <Icon name=ic size=13/>
                                            <span>{*label}</span>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>

                            <div class="aureka-pop-title aureka-cc-sublabel">"Aksen"</div>
                            <div class="aureka-seg-group">
                                {THEMES.iter().map(|(id, label, swatch)| {
                                    let id_click = (*id).to_string();
                                    let id_active = (*id).to_string();
                                    let sw_style = format!("background:{swatch}");
                                    view! {
                                        <button
                                            type="button"
                                            class="aureka-seg-btn"
                                            class:active=move || theme.get() == id_active
                                            on:click=move |_| on_select_theme.run(id_click.clone())
                                        >
                                            <span class="aureka-swatch" style=sw_style aria-hidden="true"></span>
                                            <span>{*label}</span>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                        </div>

                        // Row 3: Kenyamanan Baca Card
                        <div class="aureka-cc-card">
                            <div class="aureka-pop-title">"Kepadatan Tabel"</div>
                            <div class="aureka-seg-group aureka-seg-2col">
                                {DENSITIES.iter().map(|(id, label)| {
                                    let id_click = (*id).to_string();
                                    let id_active = (*id).to_string();
                                    view! {
                                        <button
                                            type="button"
                                            class="aureka-seg-btn"
                                            class:active=move || density.get() == id_active
                                            on:click=move |_| on_select_density.run(id_click.clone())
                                        >
                                            <span>{*label}</span>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>

                            <div class="aureka-pop-title aureka-cc-sublabel">"Ukuran Teks"</div>
                            <div class="aureka-seg-group">
                                {TEXT_SIZES.iter().map(|(id, label)| {
                                    let id_click = (*id).to_string();
                                    let id_active = (*id).to_string();
                                    view! {
                                        <button
                                            type="button"
                                            class="aureka-seg-btn"
                                            class:active=move || text_size.get() == id_active
                                            on:click=move |_| on_select_text_size.run(id_click.clone())
                                        >
                                            <span>{*label}</span>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                        </div>

                        // Row 4: Quick Action Buttons
                        <div class="aureka-cc-actions">
                            <button
                                type="button"
                                class="aureka-cc-action-btn"
                                on:click=move |_| {
                                    on_copy_link.run(());
                                    close_all();
                                }
                            >
                                <Icon name="link" size=14/>
                                <span>"Salin Tautan"</span>
                            </button>
                            <button
                                type="button"
                                class="aureka-cc-action-btn"
                                class:is-spinning=move || is_refreshing.get()
                                on:click=move |_| {
                                    set_is_refreshing.set(true);
                                    on_refresh_page.run(());
                                    let set_r = set_is_refreshing;
                                    leptos::prelude::set_timeout(
                                        move || set_r.set(false),
                                        std::time::Duration::from_millis(650),
                                    );
                                }
                            >
                                <Icon name="refresh-cw" size=14/>
                                <span>"Muat Ulang"</span>
                            </button>
                        </div>
                    </Popover>
                </div>

                // 4. Separate Chat / Inbox Button (💬)
                <div class="aureka-pop-anchor">
                    <button
                        type="button"
                        id="chatBtn"
                        class="aureka-icon-btn w3-chat-btn"
                        class:is-active=move || chat_open.get()
                        aria-label="Pesan & Chat Internal"
                        aria-expanded=move || chat_open.get().to_string()
                        title="Pesan & Chat Internal"
                        on:click=move |ev| {
                            ev.stop_propagation();
                            toggle_popover(HeaderPopover::Chat);
                        }
                    >
                        <Icon name="message-circle" size=17/>
                        <Show when=move || { chat_unread_count.get() > 0 }>
                            <span class="w3-unread-dot" aria-label="Pesan chat belum dibaca"></span>
                        </Show>
                    </button>
                    <Popover
                        open=chat_open
                        on_close=Callback::new(move |_| close_all())
                        id="chatPop"
                        aria_label="Pesan dan Chat Internal"
                    >
                        <div class="aureka-sheet-handle aureka-mobile-only" aria-hidden="true"></div>
                        <div class="aureka-cc-head">
                            <span class="aureka-cc-title">"Pesan & Chat"</span>
                            <button
                                type="button"
                                class="aureka-cc-reset"
                                on:click=move |_| {
                                    on_mark_comms_read.run(());
                                    close_all();
                                }
                            >"Tandai dibaca"</button>
                        </div>
                        <div class="aureka-inbox-mini-body">
                            {move || {
                                let n = chat_unread_count.get();
                                if n > 0 {
                                    format!("Anda memiliki {n} pesan chat belum dibaca di Pusat Komunikasi.")
                                } else {
                                    "Semua pesan chat internal sudah terbaca. Mulai percakapan 2 arah berpelindung PHI melalui Inbox Penuh.".to_string()
                                }
                            }}
                        </div>
                        <button
                            type="button"
                            class="aureka-pop-item aureka-inbox-open-btn"
                            on:click=move |_| {
                                close_all();
                                on_open_comms_tab.run("chat".to_string());
                            }
                        >
                            <span class="aureka-pop-item-main">
                                <Icon name="message-circle" size=15/>
                                <span>"Buka Inbox Penuh"</span>
                            </span>
                            <Icon name="chevron-right" size=14/>
                        </button>
                    </Popover>
                </div>

                // 5. Notifications Button (🔔)
                <div class="aureka-pop-anchor">
                    <button
                        type="button"
                        id="bellBtn"
                        class="aureka-icon-btn w3-bell-btn"
                        class:is-active=move || notif_open.get()
                        aria-label="Notifikasi & Pengumuman Resmi"
                        aria-expanded=move || notif_open.get().to_string()
                        title="Notifikasi & Pengumuman Resmi"
                        on:click=move |ev| {
                            ev.stop_propagation();
                            toggle_popover(HeaderPopover::Notifications);
                        }
                    >
                        <Icon name="bell" size=17/>
                        <Show when=move || { unread_count.get() > 0 }>
                            <span class="w3-unread-badge" aria-label="Notifikasi belum dibaca">
                                {move || {
                                    let n = unread_count.get();
                                    if n > 99 { "99+".to_string() } else { n.to_string() }
                                }}
                            </span>
                        </Show>
                    </button>
                    <Popover
                        open=notif_open
                        on_close=Callback::new(move |_| close_all())
                        id="notifPop"
                        aria_label="Notifikasi dan Pengumuman Resmi"
                    >
                        <div class="aureka-sheet-handle aureka-mobile-only" aria-hidden="true"></div>
                        <div class="aureka-cc-head">
                            <span class="aureka-cc-title">"Notifikasi"</span>
                            <button
                                type="button"
                                class="aureka-cc-reset"
                                on:click=move |_| {
                                    on_mark_comms_read.run(());
                                    close_all();
                                }
                            >"Tandai dibaca"</button>
                        </div>
                        <div class="aureka-inbox-mini-body">
                            {move || {
                                let n = unread_count.get();
                                if n > 0 {
                                    format!("Terdapat {n} pengumuman resmi atau undangan rapat belum dibaca.")
                                } else {
                                    "Tidak ada notifikasi sistem atau pengumuman baru.".to_string()
                                }
                            }}
                        </div>
                        <button
                            type="button"
                            class="aureka-pop-item aureka-inbox-open-btn"
                            on:click=move |_| {
                                close_all();
                                on_open_comms_tab.run("announcements".to_string());
                            }
                        >
                            <span class="aureka-pop-item-main">
                                <Icon name="bell" size=15/>
                                <span>"Buka Pusat Pengumuman"</span>
                            </span>
                            <Icon name="chevron-right" size=14/>
                        </button>
                    </Popover>
                </div>

                // 6. Slim User Profile Popover (SA Profil)
                <div class="aureka-pop-anchor">
                    <button
                        type="button"
                        id="profile-menu-trigger"
                        class="aureka-avatar-btn"
                        aria-label=move || format!("Menu profil {}", user_display_name.get())
                        aria-expanded=move || profile_open.get().to_string()
                        title="Profil & Akun"
                        on:click=move |ev| {
                            ev.stop_propagation();
                            toggle_popover(HeaderPopover::Profile);
                        }
                    >
                        <span class="aureka-avatar-circle">
                            {move || compute_initials(&user_display_name.get())}
                        </span>
                        <span class="aureka-avatar-name">{move || user_display_name.get()}</span>
                    </button>
                    <Popover
                        open=profile_open
                        on_close=Callback::new(move |_| close_all())
                        id="profilePop"
                        aria_label="Menu profil"
                    >
                        <div class="aureka-sheet-handle aureka-mobile-only" aria-hidden="true"></div>
                        <div class="aureka-profile-head">
                            <strong>{move || user_display_name.get()}</strong>
                            <span>{move || format!("{} · {}", user_role.get(), unit_label.get())}</span>
                        </div>

                        <div class="aureka-pop-sep"></div>

                        <button
                            type="button"
                            class="aureka-pop-item"
                            on:click=move |_| {
                                on_navigate.run(("settings-account".to_string(), None));
                                close_all();
                            }
                        >
                            <span class="aureka-pop-item-main">
                                <Icon name="user" size=15/>
                                <span>"Akun Saya"</span>
                            </span>
                        </button>

                        <Show when=move || can_manage_system.get()>
                            <button
                                type="button"
                                class="aureka-pop-item"
                                on:click=move |_| {
                                    on_navigate.run(("settings-system".to_string(), None));
                                    close_all();
                                }
                            >
                                <span class="aureka-pop-item-main">
                                    <Icon name="settings" size=15/>
                                    <span>"Konfigurasi Sistem"</span>
                                </span>
                            </button>
                        </Show>

                        <button
                            type="button"
                            class="aureka-pop-item"
                            on:click=move |_| {
                                close_all();
                                on_open_walkthrough.run(());
                            }
                        >
                            <span class="aureka-pop-item-main">
                                <Icon name="book-open" size=15/>
                                <span>"Panduan Cepat Peran"</span>
                            </span>
                        </button>

                        <div class="aureka-pop-sep"></div>

                        <button
                            type="button"
                            class="aureka-pop-item danger"
                            on:click=move |_| {
                                close_all();
                                on_request_logout.run(());
                            }
                        >
                            <span class="aureka-pop-item-main">
                                <Icon name="log-out" size=15/>
                                <span>"Keluar Sesi"</span>
                            </span>
                        </button>
                    </Popover>
                </div>
            </div>
        </header>
    }
}
