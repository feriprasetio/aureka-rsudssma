use crate::shell::icons::Icon;
use leptos::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModalTier {
    /// Centered Modal (max-w-lg / max-w-2xl)
    Tier1Centered,
    /// Slide-over Drawer (50%–65% viewport width) + unsaved guard + auto-save draft
    Tier2Drawer,
    /// Wide / Full-screen Modal with Stepper (85%–95% viewport) + unsaved guard + auto-save draft
    Tier3Stepper,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModalSpec {
    pub action_label: String,
    pub modal_title: String,
    pub tier: ModalTier,
    pub draft_key: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavSubTab {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavTab {
    pub id: String,
    pub label: String,
    pub header_title: String,
    pub sub_tabs: Vec<NavSubTab>,
    pub modal: Option<ModalSpec>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavItem {
    pub slug: String,
    pub label: String,
    pub icon: String,
    pub count: Option<u32>,
    pub tabs: Vec<NavTab>,
    pub modal: Option<ModalSpec>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavGroup {
    pub id: String,
    pub label: String,
    pub items: Vec<NavItem>,
}

fn modal_spec(
    action_label: &str,
    modal_title: &str,
    tier: ModalTier,
    draft_key: &str,
) -> ModalSpec {
    ModalSpec {
        action_label: action_label.to_string(),
        modal_title: modal_title.to_string(),
        tier,
        draft_key: draft_key.to_string(),
    }
}

fn nav_subtab(id: &str, label: &str) -> NavSubTab {
    NavSubTab {
        id: id.to_string(),
        label: label.to_string(),
    }
}

fn nav_tab(id: &str, label: &str) -> NavTab {
    NavTab {
        id: id.to_string(),
        label: label.to_string(),
        header_title: label.to_string(),
        sub_tabs: Vec::new(),
        modal: None,
    }
}

fn nav_tab_modal(
    id: &str,
    label: &str,
    header_title: &str,
    action_label: &str,
    tier: ModalTier,
    draft_key: &str,
) -> NavTab {
    NavTab {
        id: id.to_string(),
        label: label.to_string(),
        header_title: header_title.to_string(),
        sub_tabs: Vec::new(),
        modal: Some(modal_spec(action_label, header_title, tier, draft_key)),
    }
}

fn nav_tab_with_subtabs(id: &str, label: &str, sub_tabs: Vec<NavSubTab>) -> NavTab {
    NavTab {
        id: id.to_string(),
        label: label.to_string(),
        header_title: label.to_string(),
        sub_tabs,
        modal: None,
    }
}

fn nav_item(slug: &str, label: &str, icon: &str, tabs: Vec<NavTab>) -> NavItem {
    NavItem {
        slug: slug.to_string(),
        label: label.to_string(),
        icon: icon.to_string(),
        count: None,
        tabs,
        modal: None,
    }
}

fn nav_item_modal(
    slug: &str,
    label: &str,
    icon: &str,
    action_label: &str,
    tier: ModalTier,
) -> NavItem {
    NavItem {
        slug: slug.to_string(),
        label: label.to_string(),
        icon: icon.to_string(),
        count: None,
        tabs: Vec::new(),
        modal: Some(modal_spec(action_label, label, tier, slug)),
    }
}

/// Single Source of Truth: 9-category AUREKA navigation registry.
/// Sidebar: Kategori (Group) -> Modul (Item).
/// Top Tab Bar: only rendered when a module has >= 2 tabs.
/// Sub-Tab Bar: only used under PMKP -> Indikator Mutu -> Capaian Indikator (INM | IMPRS | IMPU).
pub fn shell_nav_groups() -> Vec<NavGroup> {
    vec![
        NavGroup {
            id: "dashboard-cat".to_string(),
            label: "Dashboard".to_string(),
            items: vec![
                nav_item(
                    "dashboard-exec",
                    "Ringkasan Eksekutif",
                    "layout-dashboard",
                    vec![],
                ),
                nav_item(
                    "dashboard",
                    "Monitoring",
                    "activity",
                    vec![
                        nav_tab("capaian-rs", "Capaian Rumah Sakit"),
                        nav_tab("laporan-presentasi", "Laporan & Presentasi"),
                        nav_tab("kinerja-unit", "Kinerja Unit"),
                    ],
                ),
                nav_item("nara", "NARA AI", "sparkles", vec![]),
            ],
        },
        NavGroup {
            id: "register-pasien".to_string(),
            label: "Register Pasien".to_string(),
            items: vec![
                nav_item(
                    "patients-overview",
                    "Ringkasan Pasien",
                    "layout-dashboard",
                    vec![],
                ),
                // READ-ONLY — tanpa tombol Tambah Pasien
                nav_item("patient-directory", "Indeks Pasien", "users", vec![]),
                // READ-ONLY — derived dari Logbook Indikator
                nav_item(
                    "patient-patterns",
                    "Pola Perawatan",
                    "activity",
                    vec![
                        nav_tab("icd10", "Diagnosis (ICD-10)"),
                        nav_tab("los", "Length of Stay"),
                        nav_tab("readmission", "Readmisi"),
                        nav_tab("visite", "Visite Dokter"),
                        nav_tab("discharge", "Discharge"),
                        nav_tab("realcost", "Biaya Riil"),
                    ],
                ),
            ],
        },
        NavGroup {
            id: "kinerja-klinis".to_string(),
            label: "Kinerja Klinis".to_string(),
            items: vec![
                nav_item(
                    "clinical-overview",
                    "Ringkasan Klinis",
                    "layout-dashboard",
                    vec![],
                ),
                nav_item(
                    "clinical-pathway",
                    "Standar Klinis",
                    "stethoscope",
                    vec![
                        nav_tab("form-cp", "Clinical Pathway"),
                        nav_tab_modal(
                            "ppk",
                            "Panduan Praktik Klinis (PPK)",
                            "Pustaka PPK",
                            "+ Input PPK",
                            ModalTier::Tier2Drawer,
                            "ppk",
                        ),
                    ],
                ),
                nav_item(
                    "clinical-death",
                    "Audit Medis",
                    "file-text",
                    vec![
                        nav_tab_modal(
                            "medical",
                            "Audit Medis",
                            "Telaah Audit Medis",
                            "+ Kelola Audit",
                            ModalTier::Tier2Drawer,
                            "audit-medis",
                        ),
                        nav_tab_modal(
                            "clinical",
                            "Audit Klinis",
                            "Register Audit Klinis",
                            "+ Audit Klinis",
                            ModalTier::Tier3Stepper,
                            "audit-klinis",
                        ),
                        nav_tab_modal(
                            "death",
                            "Audit Mortalitas",
                            "Telaah Mortalitas",
                            "+ Input Telaah",
                            ModalTier::Tier3Stepper,
                            "audit-mortalitas",
                        ),
                    ],
                ),
                nav_item(
                    "clinical-performance",
                    "Evaluasi Kinerja Klinis",
                    "clipboard-check",
                    vec![
                        nav_tab_modal(
                            "oppe",
                            "OPPE",
                            "Evaluasi Kinerja Klinis (OPPE)",
                            "+ Input OPPE",
                            ModalTier::Tier3Stepper,
                            "oppe",
                        ),
                        nav_tab_modal(
                            "fppe",
                            "FPPE",
                            "Evaluasi Kinerja Klinis (FPPE)",
                            "+ Input FPPE",
                            ModalTier::Tier3Stepper,
                            "fppe",
                        ),
                    ],
                ),
            ],
        },
        NavGroup {
            id: "pmkp".to_string(),
            label: "Mutu & Keselamatan (PMKP)".to_string(),
            items: vec![
                nav_item(
                    "pmkp-overview",
                    "Ringkasan PMKP",
                    "layout-dashboard",
                    vec![],
                ),
                nav_item(
                    "secretariat",
                    "Sekretariat",
                    "file-text",
                    vec![
                        nav_tab_modal(
                            "administrasi",
                            "Agenda & Kegiatan",
                            "Agenda & Kegiatan",
                            "+ Tambah Agenda",
                            ModalTier::Tier1Centered,
                            "secretariat-agenda",
                        ),
                        nav_tab_modal(
                            "surat",
                            "Korespondensi",
                            "Korespondensi",
                            "+ Tambah Surat",
                            ModalTier::Tier1Centered,
                            "secretariat-surat",
                        ),
                    ],
                ),
                nav_item(
                    "quality",
                    "Indikator Mutu",
                    "activity",
                    vec![
                        nav_tab("logbook", "Logbook Indikator"),
                        nav_tab_with_subtabs(
                            "capaian",
                            "Capaian Indikator",
                            vec![
                                nav_subtab("inm", "INM"),
                                nav_subtab("imprs", "IMPRS"),
                                nav_subtab("impu", "IMPU"),
                            ],
                        ),
                        nav_tab("komparasi", "Komparasi Lintas Unit"),
                    ],
                ),
                nav_item(
                    "safety",
                    "Keselamatan Pasien",
                    "shield-alert",
                    vec![
                        nav_tab("incidents", "Insiden (IKP)"),
                        nav_tab_modal(
                            "investigation",
                            "Investigasi (RCA)",
                            "Tindak Lanjut & Investigasi (RCA)",
                            "+ Buat Investigasi",
                            ModalTier::Tier3Stepper,
                            "safety-rca",
                        ),
                        nav_tab("culture", "Budaya Keselamatan (SBK)"),
                    ],
                ),
                nav_item(
                    "risk",
                    "Manajemen Risiko",
                    "alert-triangle",
                    vec![
                        nav_tab_modal(
                            "register",
                            "Risk Register",
                            "Risk Register",
                            "+ Tambah Risiko",
                            ModalTier::Tier1Centered,
                            "risk-register",
                        ),
                        nav_tab("connections", "Konektor Risiko"),
                        nav_tab_modal(
                            "mitigation",
                            "Mitigasi Risiko",
                            "Mitigasi Risiko",
                            "+ Tambah Mitigasi",
                            ModalTier::Tier2Drawer,
                            "risk-mitigation",
                        ),
                    ],
                ),
            ],
        },
        NavGroup {
            id: "manajemen-rs".to_string(),
            label: "Operasional & SDM".to_string(),
            items: vec![
                nav_item(
                    "ops-overview",
                    "Ringkasan Operasional",
                    "layout-dashboard",
                    vec![],
                ),
                nav_item_modal(
                    "spm",
                    "SPM",
                    "clipboard-check",
                    "+ Input SPM",
                    ModalTier::Tier1Centered,
                ),
                nav_item(
                    "staff",
                    "Sumber Daya Manusia",
                    "users",
                    vec![
                        nav_tab_modal(
                            "directory",
                            "Direktori SDM",
                            "Direktori SDM",
                            "+ Tambah SDM",
                            ModalTier::Tier1Centered,
                            "staff-directory",
                        ),
                        nav_tab_modal(
                            "team",
                            "Tim & Penugasan",
                            "Tim & Penugasan",
                            "+ Tambah Penugasan",
                            ModalTier::Tier1Centered,
                            "staff-team",
                        ),
                    ],
                ),
            ],
        },
        NavGroup {
            id: "diklat".to_string(),
            label: "Diklat & Kompetensi".to_string(),
            items: vec![
                nav_item(
                    "diklat-overview",
                    "Ringkasan Diklat",
                    "layout-dashboard",
                    vec![],
                ),
                nav_item(
                    "training-iht",
                    "Pengembangan Profesi",
                    "book-open",
                    vec![
                        nav_tab_modal(
                            "training",
                            "In-House Training",
                            "In-House Training",
                            "+ Tambah IHT",
                            ModalTier::Tier1Centered,
                            "diklat-iht",
                        ),
                        nav_tab_modal(
                            "other-training",
                            "Pelatihan Eksternal",
                            "Pelatihan Eksternal",
                            "+ Tambah Pelatihan",
                            ModalTier::Tier1Centered,
                            "diklat-eksternal",
                        ),
                    ],
                ),
                nav_item(
                    "training-orientation",
                    "Peserta Didik",
                    "users",
                    vec![
                        nav_tab_modal(
                            "students",
                            "Direktori Peserta Didik",
                            "Direktori Peserta Didik",
                            "+ Tambah Peserta",
                            ModalTier::Tier1Centered,
                            "diklat-students",
                        ),
                        nav_tab_modal(
                            "orientation",
                            "Orientasi & Praktikum",
                            "Orientasi & Praktikum",
                            "+ Tambah Orientasi",
                            ModalTier::Tier1Centered,
                            "diklat-orientation",
                        ),
                        nav_tab_modal(
                            "research",
                            "Pendidikan & Penelitian",
                            "Pendidikan & Penelitian",
                            "+ Tambah Kegiatan",
                            ModalTier::Tier1Centered,
                            "diklat-research",
                        ),
                    ],
                ),
                // AUTO-GENERATED REGISTRY — tanpa tombol upload
                nav_item("certificates", "Register Sertifikat", "file-text", vec![]),
            ],
        },
        NavGroup {
            id: "regulasi".to_string(),
            label: "Tata Kelola & Regulasi".to_string(),
            items: vec![
                nav_item(
                    "gov-overview",
                    "Ringkasan Tata Kelola",
                    "layout-dashboard",
                    vec![],
                ),
                nav_item("regulasi-sk", "Surat Keputusan (SK)", "file-text", vec![]),
                nav_item("regulasi-spo", "Dokumen SPO", "clipboard-check", vec![]),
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
            label: "Direksi & Dewas".to_string(),
            items: vec![
                nav_item(
                    "exec-overview",
                    "Ringkasan Direksi",
                    "layout-dashboard",
                    vec![],
                ),
                nav_item_modal(
                    "executive-disposisi",
                    "Disposisi",
                    "file-text",
                    "+ Tambah Disposisi",
                    ModalTier::Tier1Centered,
                ),
                nav_item_modal(
                    "program-rtl",
                    "Tindak Lanjut",
                    "clipboard-check",
                    "+ Tambah Tindak Lanjut",
                    ModalTier::Tier1Centered,
                ),
                nav_item_modal(
                    "executive-rtl",
                    "Evaluasi Tindak Lanjut",
                    "activity",
                    "+ Input Evaluasi",
                    ModalTier::Tier1Centered,
                ),
            ],
        },
        NavGroup {
            id: "pengaturan".to_string(),
            label: "Pengaturan".to_string(),
            items: vec![
                nav_item("settings-account", "Akun Saya", "user", vec![]),
                nav_item("settings-system", "Konfigurasi Sistem", "settings", vec![]),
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
        _ => ("Dashboard".to_string(), "Ringkasan Eksekutif".to_string()),
    }
}

/// Look up module tabs for the top navigation bar.
/// Rule: only returned if module has >= 2 tabs.
pub fn tabs_for_slug(slug: &str) -> Vec<NavTab> {
    let target = match slug {
        "realcost" => "patient-patterns",
        "insights" => "dashboard",
        other => other,
    };
    for group in shell_nav_groups() {
        for item in group.items {
            if item.slug == target {
                return if item.tabs.len() >= 2 {
                    item.tabs
                } else {
                    Vec::new()
                };
            }
        }
    }
    Vec::new()
}

/// Look up active modal spec for the current (slug, tab) pair.
pub fn modal_for_route(slug: &str, tab: &str) -> Option<ModalSpec> {
    let target = match slug {
        "realcost" => "patient-patterns",
        "insights" => "dashboard",
        other => other,
    };
    for group in shell_nav_groups() {
        for item in group.items {
            if item.slug == target {
                if let Some(t) = item.tabs.iter().find(|t| t.id == tab)
                    && t.modal.is_some()
                {
                    return t.modal.clone();
                }
                return item.modal;
            }
        }
    }
    None
}

/// Look up sub-tabs for the active (slug, tab) pair (only PMKP -> Indikator Mutu -> Capaian Indikator).
pub fn subtabs_for_route(slug: &str, tab: &str) -> Vec<NavSubTab> {
    for group in shell_nav_groups() {
        for item in group.items {
            if item.slug == slug
                && let Some(t) = item.tabs.iter().find(|t| t.id == tab)
            {
                return t.sub_tabs.clone();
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

    // Per-category expand/collapse state persisted in localStorage
    let init_collapsed_groups: Vec<String> = web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|st| st.get_item("aureka-nav-collapsed-groups").ok().flatten())
        .map(|raw| {
            raw.split(',')
                .map(|part| part.trim().to_string())
                .filter(|part| !part.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let (collapsed_groups, set_collapsed_groups) = signal(init_collapsed_groups);

    let persist_collapsed = move |list: &[String]| {
        if let Some(st) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = st.set_item("aureka-nav-collapsed-groups", &list.join(","));
        }
    };

    // Always auto-expand the category that contains the currently active route
    let groups_for_effect = main_groups.clone();
    Effect::new(move |_| {
        let slug = active_slug.get();
        if let Some(active_grp) = groups_for_effect
            .iter()
            .find(|g| g.items.iter().any(|it| it.slug == slug))
        {
            let target_id = active_grp.id.clone();
            if collapsed_groups
                .get_untracked()
                .iter()
                .any(|id| id == &target_id)
            {
                set_collapsed_groups.update(|list| {
                    list.retain(|id| id != &target_id);
                    persist_collapsed(list);
                });
            }
        }
    });

    let dock_routes: &[(&str, &str, &str)] = &[
        ("dashboard", "Beranda", "layout-dashboard"),
        ("quality", "Mutu", "activity"),
        ("safety", "Keselamatan", "shield-alert"),
        ("clinical-pathway", "Klinis", "stethoscope"),
    ];

    view! {
        // Mobile & Tablet sidebar drawer backdrop (z-index 70, strictly below open sidebar at z-index 75)
        <Show when=move || mobile_open.get()>
            <div class="aureka-sidebar-backdrop" on:click=move |_| on_close_mobile.run(())></div>
        </Show>

        // Adaptive Sidebar (Desktop: 240px / 68px rail, Tablet & Mobile: 280px slide-over drawer)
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
                    <span class="aureka-brand-mark" aria-hidden="true">
                        <img src="./logo-aureka-v2.svg" alt="" class="aureka-brand-logo" width="24" height="24"/>
                    </span>
                    <span class="aureka-brand-copy">
                        <strong>"AUREKA"</strong>
                        <span>"RSUD Sultan Syarif Mohamad Alkadrie"</span>
                    </span>
                </a>
                <button
                    type="button"
                    class="aureka-icon-btn aureka-drawer-close"
                    aria-label="Tutup navigasi"
                    on:click=move |_| on_close_mobile.run(())
                >
                    <Icon name="x" size=17/>
                </button>
            </div>

            <nav id="workspace-nav" class="aureka-nav-scroll">
                {main_groups.into_iter().map(|group| {
                    let group_id_state = group.id.clone();
                    let group_id_aria = group.id.clone();
                    let group_id_toggle = group.id.clone();
                    let is_group_collapsed = move || {
                        collapsed_groups
                            .get()
                            .iter()
                            .any(|id| id == &group_id_state)
                    };
                    let toggle_group = move |_| {
                        let gid = group_id_toggle.clone();
                        set_collapsed_groups.update(|list| {
                            if let Some(pos) = list.iter().position(|id| id == &gid) {
                                list.remove(pos);
                            } else {
                                list.push(gid);
                            }
                            persist_collapsed(list);
                        });
                    };
                    view! {
                        <div
                            class="aureka-nav-group"
                            class:is-collapsed=is_group_collapsed
                        >
                            <button
                                type="button"
                                class="aureka-nav-group-toggle"
                                aria-expanded=move || {
                                    (!collapsed_groups
                                        .get()
                                        .iter()
                                        .any(|id| id == &group_id_aria))
                                        .to_string()
                                }
                                on:click=toggle_group
                            >
                                <span class="aureka-nav-group-title">{group.label}</span>
                                <span class="aureka-nav-group-chevron" aria-hidden="true">
                                    <Icon name="chevron-down" size=14/>
                                </span>
                            </button>
                            <div class="aureka-nav-items">
                                {group.items.into_iter().map(|item| {
                                    let slug_nav = item.slug.clone();
                                    let slug_active = item.slug.clone();
                                    let tooltip = item.label.clone();
                                    let title_attr = item.label.clone();
                                    view! {
                                        <a
                                            href=format!("#/{}", item.slug)
                                            class="aureka-nav-item"
                                            class:active=move || active_slug.get() == slug_active
                                            data-tooltip=tooltip
                                            title=title_attr
                                            on:click=move |ev| {
                                                ev.prevent_default();
                                                on_navigate.run((slug_nav.clone(), None));
                                                on_close_mobile.run(());
                                            }
                                        >
                                            <Icon name=item.icon size=17/>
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

            // Subtle Bottom Footnote (Akun Saya & Konfigurasi Sistem live in KM Profile Popover)
            {let _ = system_group;
                view! {
                    <div class="aureka-sidebar-foot">
                        <div class="aureka-sidebar-caption">
                            <span class="aureka-sys-dot" aria-hidden="true"></span>
                            <span class="aureka-nav-label">"RSUD SSMA · Mutu Klinis"</span>
                        </div>
                    </div>
                }
            }
        </aside>

        // Mobile Native iOS Bottom Tab Bar (<= 768px): 4 primary routes + Lainnya
        <nav class="aureka-bottom-dock" aria-label="Navigasi cepat mobile">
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
                        <span class="aureka-dock-icon">
                            <Icon name=ic size=20/>
                        </span>
                        <span class="aureka-dock-label">{*label}</span>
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
                <span class="aureka-dock-icon">
                    <Icon name="more-horizontal" size=20/>
                </span>
                <span class="aureka-dock-label">"Lainnya"</span>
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
