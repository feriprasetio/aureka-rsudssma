use crate::shell::controls::ToggleSwitch;
use crate::shell::icons::Icon;
use crate::shell::overlays::Popover;
use leptos::prelude::*;

const THEMES: &[(&str, &str, &str)] = &[
    ("alkadrie", "Alkadrie", "#119A4A"),
    ("minimalis", "Minimalis", "#1D1D1F"),
    ("modern", "Modern", "#1E56A0"),
];

const MODES: &[(&str, &str, &str)] = &[
    ("light", "Terang", "sun"),
    ("dark", "Gelap", "moon"),
    ("system", "Sistem", "monitor"),
];

const DENSITIES: &[(&str, &str)] = &[("comfortable", "Lega"), ("compact", "Rapat")];

const PERIODS: &[&str] = &["2027", "2026", "2025", "2024"];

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

/// 56px Sticky Translucent Single-Row Header (Opsi C: Calm Minimalist)
/// Left: sidebar toggle + compact breadcrumb (Grup / Halaman Aktif) + global Unit/Year pill
/// Center/Right: Spotlight trigger (OS-aware Ctrl+K / ⌘K), Notifications, User Profile Popover
#[component]
#[allow(clippy::too_many_arguments)]
pub fn Header(
    breadcrumb_group: Signal<String>,
    breadcrumb_page: Signal<String>,
    sidebar_collapsed: ReadSignal<bool>,
    on_toggle_sidebar_desktop: Callback<()>,
    on_toggle_sidebar_mobile: Callback<()>,
    on_open_cmd: Callback<()>,
    selected_year: ReadSignal<String>,
    on_select_year: Callback<String>,
    unread_count: ReadSignal<usize>,
    on_open_comms: Callback<()>,
    on_open_walkthrough: Callback<()>,
    on_navigate: Callback<(String, Option<String>)>,
    theme: ReadSignal<String>,
    on_select_theme: Callback<String>,
    mode: ReadSignal<String>,
    on_select_mode: Callback<String>,
    density: ReadSignal<String>,
    on_select_density: Callback<String>,
    privacy_mode: ReadSignal<bool>,
    on_toggle_privacy: Callback<bool>,
    presentation_mode: ReadSignal<bool>,
    on_toggle_presentation: Callback<bool>,
    user_display_name: Signal<String>,
    user_role: Signal<String>,
    unit_label: Signal<String>,
    status_summary: Signal<String>,
    on_request_logout: Callback<()>,
) -> impl IntoView {
    let (period_open, set_period_open) = signal(false);
    let (profile_open, set_profile_open) = signal(false);
    let shortcut_label = detect_shortcut_label();

    let close_all = move || {
        set_period_open.set(false);
        set_profile_open.set(false);
    };

    view! {
        <header class="aureka-header topbar">
            // Left Zone: Sidebar Toggle + Compact Breadcrumb + Unit/Year Pill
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

                // Combined Global Context Pill: Unit + Year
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
                                let next = !period_open.get_untracked();
                                close_all();
                                set_period_open.set(next);
                            }
                        >
                            <span class="tabular-nums">{move || selected_year.get()}</span>
                            <Icon name="chevron-down" size=13/>
                        </button>
                        <Popover
                            open=period_open
                            on_close=Callback::new(move |_| set_period_open.set(false))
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
                                            set_period_open.set(false);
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

            // Right Zone: Spotlight Search + Presentation Exit + Notifications + User Profile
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

                // Spotlight Trigger (OS-aware Ctrl+K / ⌘K)
                <button
                    type="button"
                    class="aureka-cmd-trigger header-search-trigger"
                    aria-label=format!("Cari cepat ({shortcut_label})")
                    title=format!("Cari cepat ({shortcut_label})")
                    on:click=move |_| {
                        close_all();
                        on_open_cmd.run(());
                    }
                >
                    <Icon name="search" size=16/>
                    <span class="aureka-cmd-placeholder">"Cari cepat…"</span>
                    <kbd class="aureka-kbd aureka-desktop-only">{shortcut_label}</kbd>
                </button>

                // 1-Click Global Privacy Mode Toggle (blurs patient names & No. RM across all 32 modules)
                <button
                    type="button"
                    id="privacyQuickBtn"
                    class="aureka-icon-btn w3-privacy-btn"
                    class:is-active=move || privacy_mode.get()
                    aria-pressed=move || privacy_mode.get().to_string()
                    aria-label="Mode Privasi Identitas Pasien"
                    title=move || if privacy_mode.get() {
                        "Mode Privasi AKTIF (klik untuk menonaktifkan)"
                    } else {
                        "Aktifkan Mode Privasi (samarkan Nama Pasien & No. RM)"
                    }
                    on:click=move |_| on_toggle_privacy.run(!privacy_mode.get_untracked())
                >
                    <Icon name="eye" size=17/>
                </button>

                // Unified Communications Inbox Drawer Trigger (live unread badge)
                <button
                    type="button"
                    id="bellBtn"
                    class="aureka-icon-btn w3-bell-btn"
                    aria-label="Pusat Komunikasi, Pengumuman & Undangan Rapat"
                    title="Pusat Komunikasi, Pengumuman & Undangan Rapat"
                    on:click=move |ev| {
                        ev.stop_propagation();
                        close_all();
                        on_open_comms.run(());
                    }
                >
                    <Icon name="bell" size=18/>
                    <Show when=move || { unread_count.get() > 0 }>
                        <span class="w3-unread-badge" aria-label="Pesan belum dibaca">
                            {move || {
                                let n = unread_count.get();
                                if n > 99 { "99+".to_string() } else { n.to_string() }
                            }}
                        </span>
                    </Show>
                </button>

                // Unified User Profile Popover
                <div class="aureka-pop-anchor">
                    <button
                        type="button"
                        id="profile-menu-trigger"
                        class="aureka-avatar-btn"
                        aria-label=move || format!("Menu profil {}", user_display_name.get())
                        aria-expanded=move || profile_open.get().to_string()
                        title="Profil, Tampilan & Pengaturan"
                        on:click=move |ev| {
                            ev.stop_propagation();
                            let next = !profile_open.get_untracked();
                            close_all();
                            set_profile_open.set(next);
                        }
                    >
                        <span class="aureka-avatar-circle">
                            {move || compute_initials(&user_display_name.get())}
                        </span>
                        <span class="aureka-avatar-name">{move || user_display_name.get()}</span>
                    </button>
                    <Popover
                        open=profile_open
                        on_close=Callback::new(move |_| set_profile_open.set(false))
                        id="profilePop"
                        aria_label="Menu profil dan tampilan"
                    >
                        <div class="aureka-sheet-handle aureka-mobile-only" aria-hidden="true"></div>
                        <div class="aureka-profile-head">
                            <strong>{move || user_display_name.get()}</strong>
                            <span>{move || format!("{} · {}", user_role.get(), unit_label.get())}</span>
                        </div>

                        <div class="aureka-pop-sep"></div>

                        // Theme & Mode
                        <div class="aureka-pop-section">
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

                            <div class="aureka-pop-title" style="margin-top:8px">"Aksen"</div>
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

                            <div class="aureka-pop-title" style="margin-top:8px">"Kepadatan Tabel"</div>
                            <div class="aureka-seg-group">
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
                        </div>

                        <div class="aureka-pop-sep"></div>

                        // Privacy & Presentation toggles
                        <div class="aureka-pop-section">
                            <ToggleSwitch
                                label="Mode Privasi Identitas"
                                description="Samarkan nama pasien & No. RM"
                                checked=privacy_mode
                                on_toggle=on_toggle_privacy
                            />
                            <ToggleSwitch
                                label="Mode Presentasi Direksi"
                                description="Sembunyikan sidebar & tombol edit"
                                checked=presentation_mode
                                on_toggle=on_toggle_presentation
                            />
                        </div>

                        <div class="aureka-pop-sep"></div>

                        // Account & System Settings links
                        <button
                            type="button"
                            class="aureka-pop-item"
                            on:click=move |_| {
                                on_navigate.run(("settings-account".to_string(), None));
                                set_profile_open.set(false);
                            }
                        >
                            <span class="aureka-pop-item-main">
                                <Icon name="user" size=15/>
                                <span>"Akun Saya"</span>
                            </span>
                        </button>
                        <button
                            type="button"
                            class="aureka-pop-item"
                            on:click=move |_| {
                                on_navigate.run(("settings-system".to_string(), None));
                                set_profile_open.set(false);
                            }
                        >
                            <span class="aureka-pop-item-main">
                                <Icon name="settings" size=15/>
                                <span>"Konfigurasi Sistem"</span>
                            </span>
                        </button>
                        <button
                            type="button"
                            class="aureka-pop-item"
                            on:click=move |_| {
                                set_profile_open.set(false);
                                on_open_walkthrough.run(());
                            }
                        >
                            <span class="aureka-pop-item-main">
                                <Icon name="book-open" size=15/>
                                <span>"Panduan Cepat Peran"</span>
                            </span>
                        </button>

                        <div class="aureka-pop-sep"></div>

                        // Quiet System Status (moved out of main workspace)
                        <div class="aureka-sys-status">
                            <span class="aureka-sys-dot" aria-hidden="true"></span>
                            <span>{move || status_summary.get()}</span>
                        </div>

                        <div class="aureka-pop-sep"></div>

                        <button
                            type="button"
                            class="aureka-pop-item danger"
                            on:click=move |_| {
                                set_profile_open.set(false);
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
