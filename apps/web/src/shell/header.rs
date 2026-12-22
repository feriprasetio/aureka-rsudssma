use crate::shell::icons::Icon;
use crate::shell::overlays::Popover;
use leptos::prelude::*;

const THEMES: &[(&str, &str, &str)] = &[
    ("alkadrie", "Alkadrie", "#15843f"),
    ("minimalis", "Minimalis", "#18181b"),
    ("modern", "Modern", "#163c6b"),
];

const MODES: &[(&str, &str, &str)] = &[
    ("light", "Terang", "sun"),
    ("dark", "Gelap", "moon"),
    ("system", "Sistem", "monitor"),
];

const PERIODS: &[&str] = &["2026", "2025", "2024"];

/// 52px Sticky 3-zone Native Header:
/// Left: sidebar toggle + dynamic breadcrumb (Grup / Halaman aktif)
/// Center: compact Command Palette trigger ("Cari atau lompat..." + ⌘K)
/// Right: #dashboard-period popover, notifications (6px unread dot), theme/palette popover, divider, profile avatar menu.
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
    on_mark_all_read: Callback<()>,
    on_navigate: Callback<(String, Option<String>)>,
    theme: ReadSignal<String>,
    on_select_theme: Callback<String>,
    mode: ReadSignal<String>,
    on_select_mode: Callback<String>,
    on_request_logout: Callback<()>,
) -> impl IntoView {
    let (period_open, set_period_open) = signal(false);
    let (notif_open, set_notif_open) = signal(false);
    let (theme_open, set_theme_open) = signal(false);
    let (profile_open, set_profile_open) = signal(false);

    let close_all = move || {
        set_period_open.set(false);
        set_notif_open.set(false);
        set_theme_open.set(false);
        set_profile_open.set(false);
    };

    view! {
        <header class="aureka-header topbar">
            // Left Zone: Sidebar Toggle + Dynamic Breadcrumb
            <div class="aureka-header-left">
                <button
                    type="button"
                    id="desktop-sidebar-toggle"
                    class="aureka-icon-btn aureka-desktop-only"
                    title="Ciutkan atau perluas navigasi (⌘B)"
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
            </div>

            // Center Zone: Compact Command Palette Trigger
            <div class="aureka-header-center">
                <button
                    type="button"
                    class="aureka-cmd-trigger header-search-trigger"
                    aria-label="Cari atau lompat ke halaman (Ctrl+K)"
                    on:click=move |_| {
                        close_all();
                        on_open_cmd.run(());
                    }
                >
                    <Icon name="search" size=16/>
                    <span class="aureka-cmd-placeholder">"Cari atau lompat…"</span>
                    <kbd class="aureka-kbd aureka-desktop-only">"⌘K"</kbd>
                </button>
            </div>

            // Right Zone: Period, Notifications, Theme, Divider, Profile
            <div class="aureka-header-right preferences">
                // Period Popover (#dashboard-period)
                <div class="aureka-pop-anchor">
                    <button
                        type="button"
                        id="dashboard-period"
                        class="aureka-period-btn"
                        aria-haspopup="listbox"
                        aria-expanded=move || period_open.get().to_string()
                        title="Pilih periode aktif"
                        on:click=move |ev| {
                            ev.stop_propagation();
                            let next = !period_open.get_untracked();
                            close_all();
                            set_period_open.set(next);
                        }
                    >
                        <Icon name="calendar" size=16/>
                        <span class="tabular-nums">{move || selected_year.get()}</span>
                        <Icon name="chevron-down" size=14/>
                    </button>
                    <Popover
                        open=period_open
                        on_close=Callback::new(move |_| set_period_open.set(false))
                        aria_label="Pilih periode aktif"
                    >
                        <div class="aureka-pop-title">"Periode Aktif"</div>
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

                // Notifications Popover (6px dot only when unread > 0)
                <div class="aureka-pop-anchor">
                    <button
                        type="button"
                        id="bellBtn"
                        class="aureka-icon-btn"
                        aria-label="Notifikasi"
                        aria-expanded=move || notif_open.get().to_string()
                        title="Notifikasi"
                        on:click=move |ev| {
                            ev.stop_propagation();
                            let next = !notif_open.get_untracked();
                            close_all();
                            set_notif_open.set(next);
                        }
                    >
                        <Icon name="bell" size=18/>
                        <Show when=move || { unread_count.get() > 0 }>
                            <span class="aureka-unread-dot" aria-hidden="true"></span>
                        </Show>
                    </button>
                    <Popover
                        open=notif_open
                        on_close=Callback::new(move |_| set_notif_open.set(false))
                        aria_label="Notifikasi workspace"
                    >
                        <div class="aureka-pop-head">
                            <span class="aureka-pop-title">"Notifikasi"</span>
                            <button
                                type="button"
                                class="aureka-link-btn"
                                on:click=move |_| on_mark_all_read.run(())
                            >
                                "Tandai dibaca"
                            </button>
                        </div>
                        <button
                            type="button"
                            class="aureka-pop-item aureka-notif-item"
                            on:click=move |_| {
                                on_navigate.run(("quality".to_string(), Some("IKP-01".to_string())));
                                set_notif_open.set(false);
                            }
                        >
                            <span class="aureka-status-dot danger"></span>
                            <span class="aureka-notif-copy">
                                <strong>"IKP-01"</strong>
                                <span>"Kebersihan tangan ICU di bawah target."</span>
                            </span>
                        </button>
                        <button
                            type="button"
                            class="aureka-pop-item aureka-notif-item"
                            on:click=move |_| {
                                on_navigate.run(("safety".to_string(), Some("INS-2026-041".to_string())));
                                set_notif_open.set(false);
                            }
                        >
                            <span class="aureka-status-dot warning"></span>
                            <span class="aureka-notif-copy">
                                <strong>"INS-2026-041"</strong>
                                <span>"Laporan pasien jatuh menunggu verifikasi."</span>
                            </span>
                        </button>
                        <button
                            type="button"
                            class="aureka-pop-item aureka-notif-item"
                            on:click=move |_| {
                                on_navigate.run(("spm".to_string(), Some("spm-01".to_string())));
                                set_notif_open.set(false);
                            }
                        >
                            <span class="aureka-status-dot info"></span>
                            <span class="aureka-notif-copy">
                                <strong>"SPM-01"</strong>
                                <span>"Pembaruan capaian rawat inap."</span>
                            </span>
                        </button>
                    </Popover>
                </div>

                // Theme / Palette Popover
                <div class="aureka-pop-anchor">
                    <button
                        type="button"
                        id="header-appearance-trigger"
                        class="aureka-icon-btn"
                        aria-label="Tampilan"
                        aria-expanded=move || theme_open.get().to_string()
                        title="Tema & Mode Tampilan"
                        on:click=move |ev| {
                            ev.stop_propagation();
                            let next = !theme_open.get_untracked();
                            close_all();
                            set_theme_open.set(next);
                        }
                    >
                        <Icon name="palette" size=18/>
                    </button>
                    <Popover
                        open=theme_open
                        on_close=Callback::new(move |_| set_theme_open.set(false))
                        id="themePop"
                        aria_label="Pengaturan tampilan"
                    >
                        <div class="workspace-header-preferences">
                            <div class="aureka-pop-title">"Palet Tema"</div>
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
                            <div class="aureka-pop-title" style="margin-top:8px">"Mode"</div>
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
                                            <Icon name=ic size=14/>
                                            <span>{*label}</span>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                        </div>
                    </Popover>
                </div>

                <span class="aureka-header-divider" aria-hidden="true"></span>

                // Profile Avatar Menu
                <div class="aureka-pop-anchor">
                    <button
                        type="button"
                        id="profile-menu-trigger"
                        class="aureka-avatar-btn"
                        aria-label="Menu akun"
                        aria-expanded=move || profile_open.get().to_string()
                        title="Akun & Pengaturan"
                        on:click=move |ev| {
                            ev.stop_propagation();
                            let next = !profile_open.get_untracked();
                            close_all();
                            set_profile_open.set(next);
                        }
                    >
                        <span class="aureka-avatar-initials">"KM"</span>
                    </button>
                    <Popover
                        open=profile_open
                        on_close=Callback::new(move |_| set_profile_open.set(false))
                        aria_label="Menu profil"
                    >
                        <div class="aureka-profile-head">
                            <strong>"Komite Mutu"</strong>
                            <span>"RSUD Sultan Syarif Mohamad Alkadrie"</span>
                        </div>
                        <div class="aureka-pop-sep"></div>
                        <button
                            type="button"
                            class="aureka-pop-item"
                            on:click=move |_| {
                                on_navigate.run(("settings-account".to_string(), None));
                                set_profile_open.set(false);
                            }
                        >
                            <span class="aureka-pop-item-main">
                                <Icon name="user" size=16/>
                                <span>"Profil & Akun"</span>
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
                                <Icon name="settings" size=16/>
                                <span>"Pengaturan Sistem"</span>
                            </span>
                        </button>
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
                                <Icon name="log-out" size=16/>
                                <span>"Keluar Sesi"</span>
                            </span>
                        </button>
                    </Popover>
                </div>
            </div>
        </header>
    }
}
