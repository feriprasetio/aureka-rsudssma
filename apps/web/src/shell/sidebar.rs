use crate::shell::icons::Icon;
use leptos::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub struct NavTab {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavItem {
    pub slug: String,
    pub label: String,
    pub icon: String,
    pub count: Option<u32>,
    pub tabs: Vec<NavTab>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavGroup {
    pub id: String,
    pub label: String,
    pub items: Vec<NavItem>,
}

fn nav_tab(id: &str, label: &str) -> NavTab {
    NavTab {
        id: id.to_string(),
        label: label.to_string(),
    }
}

fn nav_item(slug: &str, label: &str, icon: &str, tabs: Vec<NavTab>) -> NavItem {
    NavItem {
        slug: slug.to_string(),
        label: label.to_string(),
        icon: icon.to_string(),
        count: None,
        tabs,
    }
}

/// 9-category navigation registry:
/// Kategori -> Modul (-) -> Tab (--)
pub fn shell_nav_groups() -> Vec<NavGroup> {
    vec![
        NavGroup {
            id: "dashboard-cat".to_string(),
            label: "Dashboard".to_string(),
            items: vec![
                nav_item(
                    "dashboard",
                    "Monitoring",
                    "layout-dashboard",
                    vec![
                        nav_tab("capaian-rs", "Capaian Rumah Sakit"),
                        nav_tab("pelaporan-unit", "Pelaporan dan Kinerja Unit"),
                    ],
                ),
                nav_item("nara", "NARA AI", "sparkles", vec![]),
            ],
        },
        NavGroup {
            id: "register-pasien".to_string(),
            label: "Register Pasien".to_string(),
            items: vec![
                nav_item("patient-directory", "Direktori Pasien", "users", vec![]),
                nav_item(
                    "patient-patterns",
                    "Pola Perawatan",
                    "activity",
                    vec![
                        nav_tab("icd10", "ICD-10"),
                        nav_tab("los", "Length of Stay"),
                        nav_tab("readmission", "Readmisi"),
                        nav_tab("visite", "Visite Dokter"),
                        nav_tab("discharge", "Discharge"),
                        nav_tab("realcost", "Realcost"),
                    ],
                ),
            ],
        },
        NavGroup {
            id: "kinerja-klinis".to_string(),
            label: "Kinerja Klinis".to_string(),
            items: vec![
                nav_item(
                    "clinical-pathway",
                    "Audit Clinical Pathway",
                    "stethoscope",
                    vec![
                        nav_tab("form-cp", "Form Clinical Pathway"),
                        nav_tab("ppk", "Panduan Praktek Klinis"),
                    ],
                ),
                nav_item(
                    "clinical-death",
                    "Audit Pelayanan Kedokteran",
                    "file-text",
                    vec![
                        nav_tab("medical", "Audit Medis"),
                        nav_tab("clinical", "Audit Klinis"),
                        nav_tab("death", "Audit Kematian"),
                    ],
                ),
                nav_item(
                    "clinical-performance",
                    "Audit Kinerja Klinis",
                    "clipboard-check",
                    vec![
                        nav_tab("oppe", "Formulir OPPE"),
                        nav_tab("fppe", "Formulir FPPE"),
                        nav_tab("directory", "Direktori Kinerja Klinis"),
                    ],
                ),
            ],
        },
        NavGroup {
            id: "pmkp".to_string(),
            label: "Peningkatan Mutu dan Keselamatan Pasien".to_string(),
            items: vec![
                nav_item(
                    "secretariat",
                    "Sekretariat",
                    "file-text",
                    vec![
                        nav_tab("administrasi", "Administrasi Kegiatan"),
                        nav_tab("surat", "Surat Menyurat"),
                    ],
                ),
                nav_item(
                    "quality",
                    "Indikator Mutu",
                    "activity",
                    vec![
                        nav_tab("logbook", "Form Logbook"),
                        nav_tab("capaian", "Capaian Indikator"),
                    ],
                ),
                nav_item(
                    "safety",
                    "Keselamatan Pasien",
                    "shield-alert",
                    vec![
                        nav_tab("incidents", "Formulir Insiden"),
                        nav_tab("investigation", "Formulir Investigasi"),
                        nav_tab("culture", "Budaya Keselamatan Pasien"),
                    ],
                ),
                nav_item(
                    "risk",
                    "Manajemen Risiko",
                    "alert-triangle",
                    vec![
                        nav_tab("register", "Risk Register"),
                        nav_tab("connections", "Konektor Risiko"),
                        nav_tab("mitigation", "Tindak Pengendalian"),
                    ],
                ),
            ],
        },
        NavGroup {
            id: "manajemen-rs".to_string(),
            label: "Manajemen Rumah Sakit".to_string(),
            items: vec![
                nav_item(
                    "spm",
                    "Standar Pelayanan Minimal",
                    "clipboard-check",
                    vec![],
                ),
                nav_item(
                    "staff",
                    "Sumber Daya Manusia",
                    "users",
                    vec![
                        nav_tab("directory", "Direktori Tenaga Kerja"),
                        nav_tab("team", "Tim dan Penugasan"),
                    ],
                ),
            ],
        },
        NavGroup {
            id: "diklat".to_string(),
            label: "Pendidikan dan Pelatihan".to_string(),
            items: vec![
                nav_item(
                    "training-iht",
                    "Pengembangan Profesi",
                    "book-open",
                    vec![
                        nav_tab("training", "In House Training"),
                        nav_tab("other-training", "Pelatihan Lainnya"),
                    ],
                ),
                nav_item(
                    "training-orientation",
                    "Mahasiswa",
                    "users",
                    vec![
                        nav_tab("students", "Direktori Mahasiswa"),
                        nav_tab("orientation", "Orientasi dan Praktikum"),
                        nav_tab("research", "Pendidikan dan Penelitian"),
                    ],
                ),
                nav_item("certificates", "Direktori Sertifikat", "file-text", vec![]),
            ],
        },
        NavGroup {
            id: "regulasi".to_string(),
            label: "Regulasi dan Pembukuan Rumah Sakit".to_string(),
            items: vec![
                nav_item(
                    "regulasi-sk",
                    "Surat Keputusan Direktur",
                    "file-text",
                    vec![
                        nav_tab("form-sk", "Formulir SK"),
                        nav_tab("dir-sk", "Direktori SK"),
                    ],
                ),
                nav_item(
                    "regulasi-spo",
                    "Standar Prosedur Operasional",
                    "clipboard-check",
                    vec![
                        nav_tab("form-spo", "Formulir SPO"),
                        nav_tab("dir-spo", "Direktori SPO"),
                    ],
                ),
                nav_item(
                    "regulasi-profil",
                    "Profil",
                    "book-open",
                    vec![
                        nav_tab("profil-rs", "Profil Rumah Sakit"),
                        nav_tab("profil-mutu", "Profil Indikator Mutu"),
                        nav_tab("profil-risiko", "Profil Risiko"),
                    ],
                ),
            ],
        },
        NavGroup {
            id: "direktur-dewas".to_string(),
            label: "Direktur dan Dewan Pengawas".to_string(),
            items: vec![
                nav_item("executive-disposisi", "Disposisi", "file-text", vec![]),
                nav_item("program-rtl", "Tindak Lanjut", "clipboard-check", vec![]),
                nav_item(
                    "executive-rtl",
                    "Evaluasi Tindak Lanjut",
                    "activity",
                    vec![],
                ),
            ],
        },
        NavGroup {
            id: "pengaturan".to_string(),
            label: "Pengaturan".to_string(),
            items: vec![
                nav_item("settings-account", "Preferensi Akun", "user", vec![]),
                nav_item("settings-system", "Preferensi Sistem", "settings", vec![]),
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
        "realcost" => ("Register Pasien".to_string(), "Pola Perawatan".to_string()),
        "insights" => ("Dashboard".to_string(), "Monitoring".to_string()),
        _ => ("Dashboard".to_string(), "Monitoring".to_string()),
    }
}

/// Look up module tabs (`--`) for the navigation bar below the header.
pub fn tabs_for_slug(slug: &str) -> Vec<NavTab> {
    let target = match slug {
        "realcost" => "patient-patterns",
        "insights" => "dashboard",
        other => other,
    };
    for group in shell_nav_groups() {
        for item in group.items {
            if item.slug == target {
                return item.tabs;
            }
        }
    }
    Vec::new()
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
        .filter(|g| g.id != "pengaturan")
        .cloned()
        .collect();
    let system_group = groups.iter().find(|g| g.id == "pengaturan").cloned();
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
