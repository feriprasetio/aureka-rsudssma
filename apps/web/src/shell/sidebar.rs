use crate::shell::icons::Icon;
use leptos::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub struct NavItem {
    pub slug: String,
    pub label: String,
    pub icon: String,
    pub count: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavGroup {
    pub id: String,
    pub label: String,
    pub items: Vec<NavItem>,
}

/// 4-group navigation registry (max 2 levels):
/// 1. Kerja Harian
/// 2. Mutu & Keselamatan
/// 3. Tata Kelola
/// 4. Sistem (bottom)
pub fn shell_nav_groups() -> Vec<NavGroup> {
    vec![
        NavGroup {
            id: "kerja-harian".to_string(),
            label: "Kerja Harian".to_string(),
            items: vec![
                NavItem {
                    slug: "dashboard".to_string(),
                    label: "Beranda".to_string(),
                    icon: "layout-dashboard".to_string(),
                    count: None,
                },
                NavItem {
                    slug: "patient-directory".to_string(),
                    label: "Direktori Pasien".to_string(),
                    icon: "users".to_string(),
                    count: None,
                },
                NavItem {
                    slug: "clinical-pathway".to_string(),
                    label: "Clinical Pathway".to_string(),
                    icon: "stethoscope".to_string(),
                    count: Some(4),
                },
                NavItem {
                    slug: "nara".to_string(),
                    label: "NARA Asisten".to_string(),
                    icon: "sparkles".to_string(),
                    count: None,
                },
            ],
        },
        NavGroup {
            id: "mutu-keselamatan".to_string(),
            label: "Mutu & Keselamatan".to_string(),
            items: vec![
                NavItem {
                    slug: "quality".to_string(),
                    label: "Indikator Mutu".to_string(),
                    icon: "activity".to_string(),
                    count: Some(12),
                },
                NavItem {
                    slug: "safety".to_string(),
                    label: "Keselamatan Pasien".to_string(),
                    icon: "shield-alert".to_string(),
                    count: Some(3),
                },
                NavItem {
                    slug: "risk".to_string(),
                    label: "Manajemen Risiko".to_string(),
                    icon: "alert-triangle".to_string(),
                    count: Some(5),
                },
                NavItem {
                    slug: "spm".to_string(),
                    label: "Standar Pelayanan Minimal".to_string(),
                    icon: "clipboard-check".to_string(),
                    count: None,
                },
                NavItem {
                    slug: "clinical-death".to_string(),
                    label: "Audit Kematian".to_string(),
                    icon: "file-text".to_string(),
                    count: None,
                },
            ],
        },
        NavGroup {
            id: "tata-kelola".to_string(),
            label: "Tata Kelola".to_string(),
            items: vec![
                NavItem {
                    slug: "secretariat".to_string(),
                    label: "Kesekretariatan".to_string(),
                    icon: "file-text".to_string(),
                    count: None,
                },
                NavItem {
                    slug: "realcost".to_string(),
                    label: "Realcost & Pembiayaan".to_string(),
                    icon: "coins".to_string(),
                    count: None,
                },
                NavItem {
                    slug: "program-rtl".to_string(),
                    label: "Program & RTL".to_string(),
                    icon: "clipboard-check".to_string(),
                    count: Some(2),
                },
                NavItem {
                    slug: "staff".to_string(),
                    label: "SDM & Pelatihan".to_string(),
                    icon: "book-open".to_string(),
                    count: None,
                },
                NavItem {
                    slug: "insights".to_string(),
                    label: "Analitik & Wawasan".to_string(),
                    icon: "sparkles".to_string(),
                    count: None,
                },
            ],
        },
        NavGroup {
            id: "sistem".to_string(),
            label: "Sistem".to_string(),
            items: vec![
                NavItem {
                    slug: "settings-account".to_string(),
                    label: "Akun".to_string(),
                    icon: "user".to_string(),
                    count: None,
                },
                NavItem {
                    slug: "settings-system".to_string(),
                    label: "Pengaturan".to_string(),
                    icon: "settings".to_string(),
                    count: None,
                },
            ],
        },
    ]
}

/// Look up (Group Label, Page Label) for dynamic header breadcrumb.
pub fn breadcrumb_for_slug(slug: &str) -> (String, String) {
    for group in shell_nav_groups() {
        for item in group.items {
            if item.slug == slug {
                return (group.label, item.label);
            }
        }
    }
    match slug {
        "patient-patterns" => ("Kerja Harian".to_string(), "Pola Pasien".to_string()),
        "training-iht" => ("Tata Kelola".to_string(), "Pelatihan IHT".to_string()),
        "training-orientation" => ("Tata Kelola".to_string(), "Orientasi Pegawai".to_string()),
        "executive-rtl" => ("Tata Kelola".to_string(), "RTL Eksekutif".to_string()),
        _ => ("Kerja Harian".to_string(), "Beranda".to_string()),
    }
}

/// Desktop collapsible sidebar (240px <-> 60px icon-rail) + Mobile 58px Bottom Dock & Bottom Sheet.
#[component]
pub fn Sidebar(
    active_slug: Signal<String>,
    collapsed: ReadSignal<bool>,
    mobile_open: ReadSignal<bool>,
    on_close_mobile: Callback<()>,
    on_navigate: Callback<(String, Option<String>)>,
) -> impl IntoView {
    let groups = shell_nav_groups();
    let main_groups: Vec<NavGroup> = groups
        .iter()
        .filter(|g| g.id != "sistem")
        .cloned()
        .collect();
    let system_group = groups.iter().find(|g| g.id == "sistem").cloned();
    let (more_sheet_open, set_more_sheet_open) = signal(false);

    let dock_routes: &[(&str, &str, &str)] = &[
        ("dashboard", "Beranda", "layout-dashboard"),
        ("quality", "Mutu", "activity"),
        ("safety", "Keselamatan", "shield-alert"),
        ("clinical-pathway", "Klinis", "stethoscope"),
    ];

    view! {
        // Mobile sidebar drawer backdrop
        <Show when=move || mobile_open.get()>
            <div class="aureka-sheet-backdrop" on:click=move |_| on_close_mobile.run(())></div>
        </Show>

        // Desktop Sidebar (240px / 60px rail)
        <aside
            id="sidebar"
            class="aureka-sidebar sidebar"
            class:collapsed=move || collapsed.get()
            class:open=move || mobile_open.get()
            aria-label="Navigasi utama"
        >
            <div class="aureka-sidebar-brand">
                <a
                    href="#/dashboard"
                    class="aureka-brand-link"
                    on:click=move |ev| {
                        ev.prevent_default();
                        on_navigate.run(("dashboard".to_string(), None));
                        on_close_mobile.run(());
                    }
                >
                    <img src="./logo-aureka-v2.svg" alt="" class="aureka-brand-logo" width="24" height="24"/>
                    <span class="aureka-brand-copy">
                        <strong>"AUREKA"</strong>
                        <span>"RSUD SSMA"</span>
                    </span>
                </a>
                <button
                    type="button"
                    class="aureka-icon-btn aureka-mobile-only"
                    aria-label="Tutup navigasi"
                    on:click=move |_| on_close_mobile.run(())
                >
                    <Icon name="x" size=16/>
                </button>
            </div>

            <nav id="workspace-nav" class="aureka-nav-scroll">
                {main_groups.into_iter().map(|group| {
                    view! {
                        <div class="aureka-nav-group">
                            <div class="aureka-nav-group-label">{group.label}</div>
                            <div class="aureka-nav-items">
                                {group.items.into_iter().map(|item| {
                                    let slug_nav = item.slug.clone();
                                    let slug_active = item.slug.clone();
                                    let tooltip = item.label.clone();
                                    view! {
                                        <a
                                            href=format!("#/{}", item.slug)
                                            class="aureka-nav-item"
                                            class:active=move || active_slug.get() == slug_active
                                            data-tooltip=tooltip
                                            on:click=move |ev| {
                                                ev.prevent_default();
                                                on_navigate.run((slug_nav.clone(), None));
                                                on_close_mobile.run(());
                                            }
                                        >
                                            <Icon name=item.icon size=16/>
                                            <span class="aureka-nav-label">{item.label}</span>
                                            {item.count.map(|c| view! {
                                                <span class="aureka-nav-count tabular-nums">{c}</span>
                                            })}
                                        </a>
                                    }
                                }).collect_view()}
                            </div>
                        </div>
                    }
                }).collect_view()}
            </nav>

            // Bottom Group: Sistem
            {system_group.map(|group| {
                view! {
                    <div class="aureka-sidebar-foot">
                        <div class="aureka-nav-group-label">{group.label}</div>
                        <div class="aureka-nav-items">
                            {group.items.into_iter().map(|item| {
                                let slug_nav = item.slug.clone();
                                let slug_active = item.slug.clone();
                                let tooltip = item.label.clone();
                                view! {
                                    <a
                                        href=format!("#/{}", item.slug)
                                        class="aureka-nav-item"
                                        class:active=move || active_slug.get() == slug_active
                                        data-tooltip=tooltip
                                        on:click=move |ev| {
                                            ev.prevent_default();
                                            on_navigate.run((slug_nav.clone(), None));
                                            on_close_mobile.run(());
                                        }
                                    >
                                        <Icon name=item.icon size=16/>
                                        <span class="aureka-nav-label">{item.label}</span>
                                    </a>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                }
            })}
        </aside>

        // Mobile Bottom Dock (<= 768px, height 58px): 4 primary routes + Lainnya
        <nav class="aureka-bottom-dock legacy-mobile-dock" aria-label="Navigasi cepat mobile">
            {dock_routes.iter().map(|(slug, label, icon)| {
                let slug_nav = (*slug).to_string();
                let slug_active = (*slug).to_string();
                let ic = (*icon).to_string();
                view! {
                    <a
                        href=format!("#/{slug}")
                        class="aureka-dock-item"
                        class:active=move || active_slug.get() == slug_active
                        on:click=move |ev| {
                            ev.prevent_default();
                            set_more_sheet_open.set(false);
                            on_navigate.run((slug_nav.clone(), None));
                        }
                    >
                        <Icon name=ic size=18/>
                        <span>{*label}</span>
                    </a>
                }
            }).collect_view()}
            <button
                type="button"
                class="aureka-dock-item"
                class:active=move || more_sheet_open.get()
                aria-expanded=move || more_sheet_open.get().to_string()
                on:click=move |_| set_more_sheet_open.update(|v| *v = !*v)
            >
                <Icon name="more-horizontal" size=18/>
                <span>"Lainnya"</span>
            </button>
        </nav>

        // Mobile "Lainnya" Bottom Sheet with drag handle
        <Show when=move || more_sheet_open.get()>
            <div class="aureka-sheet-backdrop" on:click=move |_| set_more_sheet_open.set(false)>
                <div
                    class="aureka-bottom-sheet"
                    role="dialog"
                    aria-modal="true"
                    aria-label="Menu lainnya"
                    on:click=move |ev| ev.stop_propagation()
                >
                    <div class="aureka-sheet-handle" aria-hidden="true"></div>
                    <div class="aureka-sheet-head">
                        <strong>"Semua Modul AUREKA"</strong>
                        <button
                            type="button"
                            class="aureka-icon-btn"
                            aria-label="Tutup menu"
                            on:click=move |_| set_more_sheet_open.set(false)
                        >
                            <Icon name="x" size=18/>
                        </button>
                    </div>
                    <div class="aureka-sheet-body">
                        {shell_nav_groups().into_iter().map(|group| {
                            view! {
                                <div class="aureka-sheet-group">
                                    <div class="aureka-nav-group-label">{group.label}</div>
                                    <div class="aureka-sheet-grid">
                                        {group.items.into_iter().map(|item| {
                                            let slug_nav = item.slug.clone();
                                            let slug_active = item.slug.clone();
                                            view! {
                                                <a
                                                    href=format!("#/{}", item.slug)
                                                    class="aureka-sheet-item"
                                                    class:active=move || active_slug.get() == slug_active
                                                    on:click=move |ev| {
                                                        ev.prevent_default();
                                                        set_more_sheet_open.set(false);
                                                        on_navigate.run((slug_nav.clone(), None));
                                                    }
                                                >
                                                    <Icon name=item.icon size=18/>
                                                    <span>{item.label}</span>
                                                </a>
                                            }
                                        }).collect_view()}
                                    </div>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                </div>
            </div>
        </Show>
    }
}
