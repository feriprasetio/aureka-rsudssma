use aureka_contracts::Module;
use aureka_contracts::navigation::{Destination, NavigationOwner, resolve_workspace_hash};

pub fn current_workspace(hash: &str) -> Option<Destination> {
    // Old AUREKA bookmarks also use #root without a slash. Keep local
    // calculator anchors independent from legacy workspace routes.
    if hash.starts_with("#/") {
        return Some(resolve_workspace_hash(hash));
    }
    const LEGACY_ROOTS: &[&str] = &[
        "beranda",
        "dashboard",
        "pasien",
        "register-pasien",
        "metadata",
        "indikator-mutu",
        "mutu-klinis",
        "peningkatan-kinerja-klinis",
        "keselamatan-pasien",
        "manajemen-risiko",
        "analitik-rumah-sakit",
        "program",
        "program-indikator",
        "sekretariat",
        "secretariat",
        "sumber-daya-manusia",
        "tenaga-klinis",
        "pendidikan-dan-pelatihan",
        "pengaturan",
        "administrasi",
        "nara",
        "nara-ai",
    ];
    let root = hash
        .strip_prefix('#')?
        .split('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    LEGACY_ROOTS
        .contains(&root.as_str())
        .then(|| resolve_workspace_hash(hash))
}

pub const fn workspace_href(module: Module) -> &'static str {
    match module {
        Module::Home => "#/dashboard",
        Module::Nara => "#/nara-ai",
        Module::Patients => "#/register-pasien",
        Module::Quality => "#/indikator-mutu",
        Module::Clinical => "#/peningkatan-kinerja-klinis",
        Module::Safety => "#/keselamatan-pasien",
        Module::Risk => "#/manajemen-risiko",
        Module::Insights => "#/analitik-rumah-sakit",
        Module::Analytics => "#/program",
        Module::Secretariat => "#/sekretariat",
        Module::Staff => "#/sumber-daya-manusia",
        Module::Settings => "#/pengaturan",
    }
}

pub fn related_preview(destination: &Destination) -> Option<(&'static str, &'static str)> {
    match (destination.module, destination.section.as_str()) {
        (Module::Quality, "quality-overview") => {
            Some(("#quality-preview", "Buka contoh ringkasan indikator"))
        }
        (Module::Quality, "spm") => Some(("#spm-form", "Buka contoh agregasi SPM")),
        (Module::Clinical, "audit-pathway") => {
            Some(("#clinical-form", "Buka contoh audit Clinical Pathway"))
        }
        (Module::Safety, "incidents") => Some(("#incident-form", "Buka contoh grading insiden")),
        (Module::Staff, "oppe-fppe") => Some(("#oppe-preview", "Buka contoh penilaian OPPE")),
        (Module::Analytics, "recommendations") => {
            Some(("#governance-preview", "Buka contoh pemantauan RTL"))
        }
        _ => None,
    }
}

pub struct SectionLink {
    pub section: &'static str,
    pub href: &'static str,
    pub label: &'static str,
}

const fn link(section: &'static str, href: &'static str, label: &'static str) -> SectionLink {
    SectionLink {
        section,
        href,
        label,
    }
}

// Only routes with an implemented local preview are advertised here.
// These links are navigation, never a permission decision.
pub fn preview_sections(module: Module) -> &'static [SectionLink] {
    const PATIENTS: &[SectionLink] = &[
        link("icd", "#/pasien/statistik/icd", "ICD-10"),
        link("los", "#/pasien/statistik/los", "Length of Stay"),
        link("directory", "#/register-pasien", "Direktori pasien"),
        link("patterns", "#/pasien/statistik/ringkasan", "Pola perawatan"),
        link("readmisi", "#/pasien/statistik/readmisi", "Readmisi"),
        link("visite", "#/pasien/statistik/visite", "Visite Dokter"),
        link("pemulangan", "#/pasien/statistik/pemulangan", "Pemulangan"),
        link("case-mix", "#/pasien/statistik/case-mix", "Case Mix"),
    ];
    const QUALITY: &[SectionLink] = &[
        link("quality-overview", "#/indikator-mutu", "Ringkasan mutu"),
        link(
            "quality-reporting",
            "#/indikator-mutu/monitoring",
            "Monitoring Pelaporan",
        ),
        link("result-unit", "#/indikator-mutu/hasil-capaian", "Per Unit"),
        link("spm", "#/indikator-mutu/spm", "Standar Pelayanan Minimal"),
        link(
            "pic-performance",
            "#/indikator-mutu/monitoring/kinerja-pic",
            "Kinerja PIC",
        ),
        link(
            "result-category",
            "#/indikator-mutu/hasil-capaian/kategori-indikator",
            "Per Kategori",
        ),
        link(
            "sop",
            "#/indikator-mutu/spo",
            "Standar Prosedur Operasional",
        ),
        link(
            "profile-indicators",
            "#/indikator-mutu/profil-indikator",
            "Profil Indikator",
        ),
        link(
            "quality-reconciliation",
            "#/indikator-mutu/rekonsiliasi",
            "Validasi dan Rekonsiliasi",
        ),
        link(
            "audit-indicators",
            "#/indikator-mutu/form-logbook",
            "Form Logbook",
        ),
    ];
    const CLINICAL: &[SectionLink] = &[
        link(
            "audit-pathway",
            "#/peningkatan-kinerja-klinis/clinical-pathway",
            "Isi Otomatis dari SOAP",
        ),
        link(
            "pathway-analysis",
            "#/peningkatan-kinerja-klinis/clinical-pathway/hasil-capaian",
            "Analisis Clinical Pathway",
        ),
        link(
            "pathway-manual",
            "#/peningkatan-kinerja-klinis/clinical-pathway/manual",
            "Isi Manual",
        ),
        link(
            "audit-clinical",
            "#/peningkatan-kinerja-klinis/audit-klinis",
            "Form Audit Klinis",
        ),
        link(
            "audit-death",
            "#/peningkatan-kinerja-klinis/audit-kematian",
            "Form Audit Kematian",
        ),
        link(
            "result-clinical-death",
            "#/peningkatan-kinerja-klinis/audit-klinis-dan-kematian/hasil-capaian",
            "Hasil capaian audit",
        ),
        link(
            "realcost",
            "#/peningkatan-kinerja-klinis/realcost",
            "Realcost",
        ),
    ];
    const SAFETY: &[SectionLink] = &[
        link("overview", "#/keselamatan-pasien", "Ringkasan"),
        link(
            "incidents",
            "#/keselamatan-pasien/incidents",
            "Register Insiden",
        ),
        link(
            "investigation",
            "#/keselamatan-pasien/investigation",
            "Investigasi",
        ),
        link(
            "fmea-reactive",
            "#/keselamatan-pasien/fmea-reactive",
            "FMEA Reaktif",
        ),
        link(
            "survey",
            "#/keselamatan-pasien/survey",
            "Form Survei Tahunan",
        ),
        link(
            "responses",
            "#/keselamatan-pasien/responses",
            "Register Survei Tahunan",
        ),
    ];
    const RISK: &[SectionLink] = &[
        link("overview", "#/manajemen-risiko", "Ringkasan risiko"),
        link("register", "#/manajemen-risiko/register", "Daftar Risiko"),
        link("fmea", "#/manajemen-risiko/fmea", "Analisis FMEA Preventif"),
        link(
            "mitigation",
            "#/manajemen-risiko/mitigation",
            "Mitigasi dan Rencana Tindak Pengendalian",
        ),
        link(
            "connections",
            "#/manajemen-risiko/connections",
            "Konektor Risiko",
        ),
        link("profile", "#/manajemen-risiko/profile", "Profil Risiko"),
        link(
            "evaluation",
            "#/manajemen-risiko/evaluation",
            "Evaluasi pengendalian",
        ),
    ];
    const STAFF: &[SectionLink] = &[
        link(
            "directory",
            "#/sumber-daya-manusia/directory",
            "Tenaga Kerja",
        ),
        link("team", "#/sumber-daya-manusia/team", "Tim dan Penugasan"),
        link("oppe-fppe", "#/sumber-daya-manusia/oppe-fppe", "OPPE"),
        link("fppe", "#/sumber-daya-manusia/fppe", "FPPE"),
        link(
            "training",
            "#/sumber-daya-manusia/training",
            "In-house training",
        ),
        link(
            "student-orientation",
            "#/sumber-daya-manusia/student-orientation",
            "Orientasi mahasiswa",
        ),
    ];
    const ANALYTICS: &[SectionLink] = &[
        link("programs", "#/program", "Program tahunan"),
        link(
            "priorities",
            "#/sekretariat/program-kerja/area-prioritas",
            "Area prioritas",
        ),
        link(
            "timeline",
            "#/sekretariat/program-kerja/timeline",
            "Rencana Kegiatan dan Timeline",
        ),
        link(
            "proposals",
            "#/indikator-mutu/usulan-indikator",
            "Usulan Indikator Baru",
        ),
        link(
            "recommendations",
            "#/program/recommendations",
            "Pemantauan RTL",
        ),
    ];
    const SECRETARIAT: &[SectionLink] = &[
        link("register", "#/sekretariat", "Register Kegiatan"),
        link("invitations", "#/sekretariat/undangan", "Kirim Undangan"),
    ];
    const SETTINGS: &[SectionLink] = &[
        link(
            "appearance",
            "#/pengaturan/appearance",
            "Preferensi Tampilan",
        ),
        link("profile", "#/pengaturan/profile", "Profil Pengguna"),
        link("security", "#/pengaturan/security", "Keamanan"),
        link("users", "#/pengaturan/users", "Role Pengguna dan Hak Akses"),
        link("units", "#/pengaturan/units", "Unit dan Instalasi"),
        link("system", "#/pengaturan/system", "Konfigurasi Sistem"),
        link("permissions", "#/pengaturan/permissions", "Hak akses"),
        link("mydata", "#/pengaturan/mydata", "Data saya"),
        link("audit", "#/pengaturan/audit-log", "Audit Log"),
        link("legal", "#/pengaturan/legal", "Legal dan Asset"),
    ];
    match module {
        Module::Settings => SETTINGS,
        Module::Secretariat => SECRETARIAT,
        Module::Patients => PATIENTS,
        Module::Quality => QUALITY,
        Module::Clinical => CLINICAL,
        Module::Safety => SAFETY,
        Module::Risk => RISK,
        Module::Staff => STAFF,
        Module::Analytics => ANALYTICS,
        _ => &[],
    }
}

// Presentation parity with the eight-category legacy registry at
// d25b6a335add22456e0f4bfc931d59f083d61952.
// These are navigation destinations, not authorization or production readiness.
#[derive(Clone, Copy)]
pub struct LegacyLink {
    pub label: &'static str,
    pub href: &'static str,
}

pub struct LegacyGroup {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub short_label: &'static str,
    pub items: &'static [LegacyLink],
}

pub const LEGACY_GROUPS: &[LegacyGroup] = &[
    LegacyGroup {
        id: "command_center",
        label: "Dashboard",
        icon: "M3 11l9-7 9 7M5 10v10h14V10M10 20v-6h4v6",
        short_label: "Dashboard",
        items: &[LegacyLink {
            label: "Dashboard",
            href: "#/dashboard",
        }],
    },
    LegacyGroup {
        id: "patient_registry",
        label: "Register Pasien",
        icon: "M16 8a4 4 0 1 1-8 0 4 4 0 0 1 8 0M4 21a8 8 0 0 1 16 0",
        short_label: "Register Pasien",
        items: &[
            LegacyLink {
                label: "Direktori Pasien",
                href: "#/register-pasien",
            },
            LegacyLink {
                label: "Pola Perawatan",
                href: "#/pasien/statistik/ringkasan",
            },
        ],
    },
    LegacyGroup {
        id: "clinical_performance",
        label: "Peningkatan Kinerja Klinis",
        icon: "M3 12h4l3-7 4 14 3-7h4",
        short_label: "Kinerja Klinis",
        items: &[
            LegacyLink {
                label: "Audit Realcost",
                href: "#/peningkatan-kinerja-klinis/realcost",
            },
            LegacyLink {
                label: "Audit Clinical Pathway",
                href: "#/peningkatan-kinerja-klinis",
            },
            LegacyLink {
                label: "Audit Klinis dan Kematian",
                href: "#/peningkatan-kinerja-klinis/audit-klinis",
            },
        ],
    },
    LegacyGroup {
        id: "quality_patient_safety",
        label: "Peningkatan Mutu dan Keselamatan Pasien",
        icon: "M12 3l8 3v6c0 5-5 8-8 9-3-1-8-4-8-9V6zM8 12l3 3 5-6",
        short_label: "PMKP",
        items: &[
            LegacyLink {
                label: "Sekretariat",
                href: "#/sekretariat",
            },
            LegacyLink {
                label: "Indikator Mutu",
                href: "#/indikator-mutu",
            },
            LegacyLink {
                label: "Keselamatan Pasien",
                href: "#/keselamatan-pasien",
            },
            LegacyLink {
                label: "Manajemen Risiko",
                href: "#/manajemen-risiko",
            },
        ],
    },
    LegacyGroup {
        id: "hospital_management",
        label: "Manajemen Rumah Sakit",
        icon: "M4 21V7h16v14M8 7V3h8v4M8 11h2m4 0h2M8 15h2m4 0h2",
        short_label: "Manajemen RS",
        items: &[
            LegacyLink {
                label: "Pengembangan dan Pengendalian Mutu",
                href: "#/indikator-mutu/spm",
            },
            LegacyLink {
                label: "Sumber Daya Manusia",
                href: "#/sumber-daya-manusia",
            },
        ],
    },
    LegacyGroup {
        id: "education_training",
        label: "Pendidikan dan Pelatihan",
        icon: "M2 9l10-5 10 5-10 5zM6 11v6c4 3 8 3 12 0v-6",
        short_label: "Diklat",
        items: &[
            LegacyLink {
                label: "In House Training",
                href: "#/sumber-daya-manusia/training",
            },
            LegacyLink {
                label: "Orientasi Mahasiswa",
                href: "#/sumber-daya-manusia/student-orientation",
            },
        ],
    },
    LegacyGroup {
        id: "director_supervisory_board",
        label: "Direktur dan Dewan Pengawas",
        icon: "M3 8l9-5 9 5M5 9v10m7-10v10m7-10v10M3 21h18",
        short_label: "Direktur & Dewas",
        items: &[LegacyLink {
            label: "Rekomendasi dan Rencana Tindak Lanjut",
            href: "#/program/recommendations",
        }],
    },
    LegacyGroup {
        id: "settings",
        label: "Pengaturan",
        icon: "M12 3v3m0 12v3M3 12h3m12 0h3M6 6l2 2m8 8 2 2M6 18l2-2m8-8 2-2M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0",
        short_label: "Pengaturan",
        items: &[
            LegacyLink {
                label: "Preferensi Akun",
                href: "#/pengaturan/profile",
            },
            LegacyLink {
                label: "Preferensi Sistem",
                href: "#/pengaturan/appearance",
            },
        ],
    },
];

pub const LEGACY_QUICK_LINKS: &[LegacyLink] = &[
    LegacyLink {
        label: "NARA AI",
        href: "#/nara-ai",
    },
    LegacyLink {
        label: "Analitik Rumah Sakit",
        href: "#/analitik-rumah-sakit",
    },
];

/// Only reviewed, static section paths. Never forward browser fragments,
/// query parameters, identifiers, credentials or in-memory drafts.
pub fn operational_section(destination: &Destination) -> Option<&'static SectionLink> {
    use Module::*;
    if !matches!(
        destination.module,
        Quality | Patients | Clinical | Safety | Risk | Staff
    ) {
        return None;
    }
    if destination.module == Risk && destination.section == "fmea-overview" {
        const OVERVIEW: SectionLink =
            link("fmea-overview", "#/manajemen-risiko/fmea-overview", "FMEA");
        return Some(&OVERVIEW);
    }
    preview_sections(destination.module)
        .iter()
        .find(|link| link.section == destination.section)
}

/// The transport module is not the navigation owner. Keep legacy bookmarks and
/// shared engines, but expose only tabs belonging to the selected workspace.
pub fn contextual_sections(destination: &Destination) -> Vec<&'static SectionLink> {
    use Module::*;
    let section = destination.section.as_str();
    let allowed: &[&str] = match (destination.module, section) {
        (Patients, "directory") | (Clinical, "realcost") => &[],
        (Patients, _) => &["icd", "los", "readmisi", "visite", "pemulangan", "case-mix"],
        (Clinical, "audit-pathway" | "pathway-analysis" | "pathway-manual") => {
            &["audit-pathway", "pathway-manual", "pathway-analysis"]
        }
        (Clinical, _) => &["audit-clinical", "audit-death"],
        (Quality, _) if destination.navigation_owner() == NavigationOwner::ManagementQuality => {
            &["spm", "sop"]
        }
        (Quality, _) => &[
            "audit-indicators",
            "result-unit",
            "result-category",
            "profile-indicators",
            "quality-reporting",
            "pic-performance",
            "quality-reconciliation",
        ],
        (Staff, "training" | "student-orientation") => &[],
        (Staff, _) => &["directory", "team", "oppe-fppe", "fppe"],
        (Settings, "appearance" | "system" | "audit" | "legal") => {
            &["system", "appearance", "audit", "legal"]
        }
        (Settings, _) => &["profile", "users", "units"],
        (Secretariat, _) | (Analytics, "programs" | "priorities" | "timeline" | "proposals") => {
            return [
                "register",
                "invitations",
                "timeline",
                "priorities",
                "proposals",
            ]
            .iter()
            .filter_map(|section| {
                preview_sections(Secretariat)
                    .iter()
                    .chain(preview_sections(Analytics))
                    .find(|link| link.section == *section)
            })
            .collect();
        }
        (Analytics, "recommendations") => &[],
        (Safety, _) => &[
            "incidents",
            "investigation",
            "fmea-reactive",
            "survey",
            "responses",
        ],
        (Risk, _) => &["register", "connections", "profile", "fmea", "mitigation"],
        _ => return preview_sections(destination.module).iter().collect(),
    };
    allowed
        .iter()
        .filter_map(|section| {
            preview_sections(destination.module)
                .iter()
                .find(|link| link.section == *section)
        })
        .collect()
}

/// Existing summary/detail routes keep their content and hash. Only the
/// contextual selection is normalized to the corresponding visible legacy tab.
pub fn contextual_active_section(destination: &Destination) -> &str {
    use Module::*;
    match (destination.module, destination.section.as_str()) {
        (Patients, "patterns") => "icd",
        (Quality, "quality-overview") => "audit-indicators",
        (Clinical, "result-clinical-death") => "audit-clinical",
        (Analytics, "programs") => "timeline",
        (Safety, "overview") => "incidents",
        (Risk, "overview") => "register",
        (Risk, "fmea-overview" | "evaluation") => "fmea",
        (Staff, "") => "directory",
        (Settings, "security" | "mydata") => "profile",
        (Settings, "permissions") => "users",
        (_, section) => section,
    }
}

/// Keep non-tab routes discoverable in the correct workspace, without adding
/// them back to the contextual tree or altering their resolver semantics.
pub fn supplementary_sections(destination: &Destination) -> Vec<&'static SectionLink> {
    use Module::*;
    let ids: &[&str] = match (destination.module, destination.section.as_str()) {
        (Patients, "directory") => &[],
        (Patients, _) => &["patterns"],
        (Clinical, "audit-clinical" | "audit-death" | "result-clinical-death") => {
            &["result-clinical-death"]
        }
        (Quality, _) if destination.navigation_owner() == NavigationOwner::ManagementQuality => &[],
        (Quality, _) => &["quality-overview"],
        (Analytics, "programs" | "timeline" | "priorities" | "proposals") => &["programs"],
        (Safety, _) => &["overview"],
        (Risk, "fmea" | "fmea-overview" | "mitigation" | "evaluation") => &["evaluation"],
        (Risk, _) => &["overview"],
        (Settings, "profile" | "security" | "mydata") => &["security", "mydata"],
        (Settings, "users" | "permissions") => &["permissions", "users"],
        _ => &[],
    };
    preview_sections(destination.module)
        .iter()
        .filter(|link| ids.contains(&link.section) && link.section != destination.section)
        .collect()
}

/// Primary tab groups preserve the legacy contextual rail. Membership uses
/// section IDs rather than URL prefixes, so shared engines stay independent.
pub struct ContextualGroup {
    pub id: &'static str,
    pub label: &'static str,
    pub href: &'static str,
    pub members: &'static [&'static str],
}

pub fn contextual_groups(destination: &Destination) -> &'static [ContextualGroup] {
    use Module::*;
    const QUALITY: &[ContextualGroup] = &[
        ContextualGroup {
            id: "quality-results",
            label: "Hasil Capaian dan Analitik",
            href: "#/indikator-mutu/hasil-capaian",
            members: &["result-unit", "result-category"],
        },
        ContextualGroup {
            id: "quality-monitoring",
            label: "Monitoring Pelaporan dan Kinerja PIC",
            href: "#/indikator-mutu/monitoring",
            members: &["quality-reporting", "pic-performance"],
        },
    ];
    const PATHWAY: &[ContextualGroup] = &[ContextualGroup {
        id: "audit-pathway",
        label: "Form Clinical Pathway",
        href: "#/peningkatan-kinerja-klinis/clinical-pathway",
        members: &["audit-pathway", "pathway-manual"],
    }];
    const SECRETARIAT: &[ContextualGroup] = &[
        ContextualGroup {
            id: "administration",
            label: "Administrasi Kegiatan",
            href: "#/sekretariat",
            members: &["register", "invitations"],
        },
        ContextualGroup {
            id: "programs",
            label: "Program Kerja Tahunan",
            href: "#/program",
            members: &["programs", "timeline", "priorities", "proposals"],
        },
    ];
    const SAFETY: &[ContextualGroup] = &[
        ContextualGroup {
            id: "grp-incident",
            label: "Insiden",
            href: "#/keselamatan-pasien",
            members: &["overview", "incidents", "investigation", "fmea-reactive"],
        },
        ContextualGroup {
            id: "grp-culture",
            label: "Budaya",
            href: "#/keselamatan-pasien/survey",
            members: &["survey", "responses"],
        },
    ];
    const RISK: &[ContextualGroup] = &[
        ContextualGroup {
            id: "grp-register",
            label: "Register Risiko",
            href: "#/manajemen-risiko",
            members: &["overview", "register", "connections", "profile"],
        },
        ContextualGroup {
            id: "grp-fmea",
            label: "FMEA",
            href: "#/manajemen-risiko/fmea-overview",
            members: &["fmea-overview", "fmea", "mitigation", "evaluation"],
        },
    ];
    const STAFF: &[ContextualGroup] = &[ContextualGroup {
        id: "professional-performance",
        label: "OPPE dan FPPE",
        href: "#/sumber-daya-manusia/oppe-fppe",
        members: &["oppe-fppe", "fppe"],
    }];
    match (destination.module, destination.section.as_str()) {
        (Quality, _) if destination.navigation_owner() == NavigationOwner::ManagementQuality => &[],
        (Quality, _) => QUALITY,
        (Clinical, "audit-pathway" | "pathway-manual" | "pathway-analysis") => PATHWAY,
        (Secretariat, _) | (Analytics, "programs" | "timeline" | "priorities" | "proposals") => {
            SECRETARIAT
        }
        (Safety, _) => SAFETY,
        (Risk, _) => RISK,
        (Staff, "training" | "student-orientation") => &[],
        (Staff, _) => STAFF,
        _ => &[],
    }
}

pub fn navigation_owner_label(destination: &Destination) -> &'static str {
    let href = active_legacy_href(destination);
    LEGACY_GROUPS
        .iter()
        .flat_map(|group| group.items.iter())
        .chain(LEGACY_QUICK_LINKS.iter())
        .find(|link| link.href == href)
        .map_or(destination.module.label(), |link| link.label)
}

/// Match the source Material dock: SPM/SPO and reactive FMEA belong to Lainnya.
pub fn mobile_dock_module(destination: &Destination) -> Option<Module> {
    use Module::*;
    match (destination.module, destination.section.as_str()) {
        (Quality, _) if destination.navigation_owner() == NavigationOwner::ManagementQuality => {
            None
        }
        (Safety, "fmea-reactive") => None,
        (Home | Quality | Safety | Risk, _) => Some(destination.module),
        _ => None,
    }
}

pub fn active_legacy_href(destination: &Destination) -> &'static str {
    destination.navigation_owner().href()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_category_destinations_are_unique_and_reachable() {
        assert_eq!(LEGACY_GROUPS.len(), 8);
        let links = LEGACY_GROUPS
            .iter()
            .flat_map(|group| group.items.iter())
            .chain(LEGACY_QUICK_LINKS.iter());
        let mut seen = std::collections::BTreeSet::new();
        for link in links {
            assert!(seen.insert(link.href));
            let destination = current_workspace(link.href).unwrap();
            assert_eq!(active_legacy_href(&destination), link.href);
        }
        assert_eq!(seen.len(), 19);
        assert!(current_workspace("#preview").is_none());
        assert_eq!(
            current_workspace("#pasien/statistik/los").unwrap().section,
            "los"
        );
    }

    #[test]
    fn contextual_tabs_do_not_mix_legacy_navigation_owners() {
        let cases: &[(&str, &[&str], &[&str])] = &[
            (
                "#/indikator-mutu",
                &["audit-indicators", "profile-indicators"],
                &["spm", "sop"],
            ),
            (
                "#/indikator-mutu/spm",
                &["spm", "sop"],
                &["audit-indicators", "profile-indicators"],
            ),
            ("#indikator-mutu/spo", &["spm", "sop"], &["result-unit"]),
            (
                "#/peningkatan-kinerja-klinis/clinical-pathway",
                &["audit-pathway", "pathway-manual"],
                &["realcost", "audit-death"],
            ),
            (
                "#/peningkatan-kinerja-klinis/audit-klinis",
                &["audit-clinical", "audit-death"],
                &["audit-pathway", "realcost"],
            ),
            (
                "#/sumber-daya-manusia/directory",
                &["directory", "team"],
                &["training", "student-orientation"],
            ),
            (
                "#/pengaturan/profile",
                &["profile", "users"],
                &["appearance", "system"],
            ),
            (
                "#/pengaturan/appearance",
                &["appearance", "system"],
                &["profile", "users"],
            ),
            (
                "#/sekretariat",
                &["register", "timeline", "proposals"],
                &["recommendations"],
            ),
            (
                "#/program/recommendations",
                &[],
                &["recommendations", "programs", "register"],
            ),
        ];
        for (hash, required, forbidden) in cases {
            let destination = current_workspace(hash).unwrap();
            let tabs = contextual_sections(&destination);
            for section in *required {
                assert!(
                    tabs.iter().any(|tab| tab.section == *section),
                    "{hash}: missing {section}"
                );
            }
            for section in *forbidden {
                assert!(
                    !tabs.iter().any(|tab| tab.section == *section),
                    "{hash}: unexpected {section}"
                );
            }
        }
        for hash in [
            "#/register-pasien",
            "#/peningkatan-kinerja-klinis/realcost",
            "#/sumber-daya-manusia/training",
            "#/sumber-daya-manusia/student-orientation",
        ] {
            assert!(contextual_sections(&current_workspace(hash).unwrap()).is_empty());
        }
        for hash in ["#/indikator-mutu/spm", "#indikator-mutu/spo"] {
            let destination = current_workspace(hash).unwrap();
            assert_eq!(active_legacy_href(&destination), "#/indikator-mutu/spm");
            assert_eq!(mobile_dock_module(&destination), None);
        }
        assert_eq!(
            mobile_dock_module(&current_workspace("#/keselamatan-pasien/fmea-reactive").unwrap()),
            None
        );
        assert_eq!(
            mobile_dock_module(&current_workspace("#/indikator-mutu").unwrap()),
            Some(Module::Quality)
        );
        for section in [
            "profile",
            "security",
            "users",
            "units",
            "permissions",
            "mydata",
        ] {
            let destination = current_workspace(&format!("#/pengaturan/{section}")).unwrap();
            assert_eq!(active_legacy_href(&destination), "#/pengaturan/profile");
        }
        for section in ["appearance", "system", "audit-log", "legal"] {
            let destination = current_workspace(&format!("#/pengaturan/{section}")).unwrap();
            assert_eq!(active_legacy_href(&destination), "#/pengaturan/appearance");
        }
    }

    #[test]
    fn contextual_groups_preserve_route_ownership() {
        let cases = [
            ("#/indikator-mutu/hasil-capaian", "quality-results"),
            ("#/indikator-mutu/monitoring", "quality-monitoring"),
            (
                "#/peningkatan-kinerja-klinis/clinical-pathway/manual",
                "audit-pathway",
            ),
            ("#/keselamatan-pasien/survey", "grp-culture"),
            ("#/manajemen-risiko/fmea-overview", "grp-fmea"),
            ("#/sekretariat/undangan", "administration"),
            ("#/sekretariat/program-kerja/timeline", "programs"),
            ("#/sumber-daya-manusia/fppe", "professional-performance"),
        ];
        for (hash, group_id) in cases {
            let destination = current_workspace(hash).unwrap();
            let groups = contextual_groups(&destination);
            let selected = groups
                .iter()
                .find(|group| group.members.contains(&destination.section.as_str()))
                .unwrap();
            assert_eq!(selected.id, group_id);
            let default = current_workspace(selected.href).unwrap();
            assert!(selected.members.contains(&default.section.as_str()));
            let mut unique = std::collections::BTreeSet::new();
            for group in groups {
                assert!(group.members.iter().all(|member| unique.insert(member)));
            }
        }
        let spm = current_workspace("#/indikator-mutu/spm").unwrap();
        assert!(contextual_groups(&spm).is_empty());
        assert_eq!(
            navigation_owner_label(&spm),
            "Pengembangan dan Pengendalian Mutu"
        );
    }

    #[test]
    fn exact_contextual_leaf_order_and_alias_selection() {
        let cases: &[(&str, &[&str], &str)] = &[
            (
                "#/pasien/statistik/ringkasan",
                &["icd", "los", "readmisi", "visite", "pemulangan", "case-mix"],
                "icd",
            ),
            (
                "#/indikator-mutu",
                &[
                    "audit-indicators",
                    "result-unit",
                    "result-category",
                    "profile-indicators",
                    "quality-reporting",
                    "pic-performance",
                    "quality-reconciliation",
                ],
                "audit-indicators",
            ),
            (
                "#/program",
                &[
                    "register",
                    "invitations",
                    "timeline",
                    "priorities",
                    "proposals",
                ],
                "timeline",
            ),
            (
                "#/keselamatan-pasien",
                &[
                    "incidents",
                    "investigation",
                    "fmea-reactive",
                    "survey",
                    "responses",
                ],
                "incidents",
            ),
            (
                "#/manajemen-risiko/evaluation",
                &["register", "connections", "profile", "fmea", "mitigation"],
                "fmea",
            ),
            (
                "#/pengaturan/permissions",
                &["profile", "users", "units"],
                "users",
            ),
            (
                "#/pengaturan/security",
                &["profile", "users", "units"],
                "profile",
            ),
            (
                "#/peningkatan-kinerja-klinis/audit-klinis-dan-kematian/hasil-capaian",
                &["audit-clinical", "audit-death"],
                "audit-clinical",
            ),
        ];
        for (hash, expected, active) in cases {
            let destination = current_workspace(hash).unwrap();
            let sections = contextual_sections(&destination);
            let ids: Vec<_> = sections.iter().map(|item| item.section).collect();
            assert_eq!(ids, *expected, "{hash}");
            assert_eq!(contextual_active_section(&destination), *active, "{hash}");
        }
    }

    #[test]
    fn every_contextual_and_supplementary_link_has_the_same_navigation_owner() {
        for module in Module::ALL {
            for link in preview_sections(module) {
                let destination = current_workspace(link.href).unwrap();
                let owner = destination.navigation_owner();
                for related in contextual_sections(&destination)
                    .into_iter()
                    .chain(supplementary_sections(&destination))
                {
                    assert_eq!(
                        current_workspace(related.href).unwrap().navigation_owner(),
                        owner,
                        "{} -> {}",
                        link.href,
                        related.href
                    );
                }
                for group in contextual_groups(&destination) {
                    assert_eq!(
                        current_workspace(group.href).unwrap().navigation_owner(),
                        owner,
                        "{} -> {}",
                        link.href,
                        group.href
                    );
                }
            }
        }
    }

    #[test]
    fn transport_aliases_do_not_define_navigation_ownership() {
        use NavigationOwner as Owner;
        let cases = [
            ("#/indikator-mutu/spm", Owner::ManagementQuality),
            ("#indikator-mutu/spo", Owner::ManagementQuality),
            ("#/indikator-mutu/form-logbook", Owner::QualityIndicators),
            ("#pasien/tambah-pasien", Owner::QualityIndicators),
            ("#tenaga-klinis/kinerja-pic", Owner::QualityIndicators),
            ("#mutu-klinis/oppe-fppe", Owner::Staff),
            (
                "#pendidikan-dan-pelatihan/in-house-training",
                Owner::InHouseTraining,
            ),
            (
                "#pendidikan-dan-pelatihan/orientasi-mahasiswa",
                Owner::StudentOrientation,
            ),
            (
                "#sekretariat/program-kerja/area-prioritas",
                Owner::SecretariatPrograms,
            ),
            ("#program/rtl-dewas", Owner::ExecutiveRecommendations),
            ("#/pasien/statistik/case-mix", Owner::PatientPatterns),
        ];
        for (hash, owner) in cases {
            assert_eq!(
                current_workspace(hash).unwrap().navigation_owner(),
                owner,
                "{hash}"
            );
        }
    }

    #[test]
    fn section_links_match_source_routes() {
        for module in Module::ALL {
            let links = preview_sections(module);
            let mut seen = std::collections::BTreeSet::new();
            for link in links {
                let actual = current_workspace(link.href).unwrap();
                assert_eq!(actual.module, module);
                assert_eq!(actual.section, link.section);
                assert!(seen.insert(link.section));
            }
        }
    }
}
