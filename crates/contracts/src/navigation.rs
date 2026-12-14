//! Hash-route compatibility with the pinned AUREKA source.
//! Route resolution selects a view only; it never authorizes data access.

use crate::Module;
use serde::Serialize;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Destination {
    pub module: Module,
    pub section: String,
}

/// Navigation ownership is independent of transport modules and authorization.
/// The variants correspond to the legacy sidebar destinations and quick links.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NavigationOwner {
    Dashboard,
    Nara,
    PatientDirectory,
    PatientPatterns,
    Realcost,
    ClinicalPathway,
    ClinicalAudit,
    QualityIndicators,
    ManagementQuality,
    PatientSafety,
    Risk,
    Insights,
    SecretariatPrograms,
    Staff,
    InHouseTraining,
    StudentOrientation,
    ExecutiveRecommendations,
    AccountPreferences,
    SystemPreferences,
}

impl NavigationOwner {
    /// Preserve the existing canonical legacy link, including transport aliases.
    pub const fn href(self) -> &'static str {
        match self {
            Self::Dashboard => "#/dashboard",
            Self::Nara => "#/nara-ai",
            Self::PatientDirectory => "#/register-pasien",
            Self::PatientPatterns => "#/pasien/statistik/ringkasan",
            Self::Realcost => "#/peningkatan-kinerja-klinis/realcost",
            Self::ClinicalPathway => "#/peningkatan-kinerja-klinis",
            Self::ClinicalAudit => "#/peningkatan-kinerja-klinis/audit-klinis",
            Self::QualityIndicators => "#/indikator-mutu",
            Self::ManagementQuality => "#/indikator-mutu/spm",
            Self::PatientSafety => "#/keselamatan-pasien",
            Self::Risk => "#/manajemen-risiko",
            Self::Insights => "#/analitik-rumah-sakit",
            Self::SecretariatPrograms => "#/sekretariat",
            Self::Staff => "#/sumber-daya-manusia",
            Self::InHouseTraining => "#/sumber-daya-manusia/training",
            Self::StudentOrientation => "#/sumber-daya-manusia/student-orientation",
            Self::ExecutiveRecommendations => "#/program/recommendations",
            Self::AccountPreferences => "#/pengaturan/profile",
            Self::SystemPreferences => "#/pengaturan/appearance",
        }
    }
}

impl Destination {
    /// Presentation only. Never use this to grant record or action access.
    pub fn navigation_owner(&self) -> NavigationOwner {
        use Module::*;
        use NavigationOwner as Owner;
        match (self.module, self.section.as_str()) {
            (Home, _) => Owner::Dashboard,
            (Nara, _) => Owner::Nara,
            (Patients, "directory") => Owner::PatientDirectory,
            (Patients, _) => Owner::PatientPatterns,
            (Clinical, "realcost") => Owner::Realcost,
            (Clinical, "audit-clinical" | "audit-death" | "result-clinical-death") => {
                Owner::ClinicalAudit
            }
            (Clinical, _) => Owner::ClinicalPathway,
            (Quality, "spm" | "sop") => Owner::ManagementQuality,
            (Quality, _) => Owner::QualityIndicators,
            (Safety, _) => Owner::PatientSafety,
            (Risk, _) => Owner::Risk,
            (Insights, _) => Owner::Insights,
            (Secretariat, _) => Owner::SecretariatPrograms,
            (Analytics, "recommendations") => Owner::ExecutiveRecommendations,
            (Analytics, _) => Owner::SecretariatPrograms,
            (Staff, "training") => Owner::InHouseTraining,
            (Staff, "student-orientation") => Owner::StudentOrientation,
            (Staff, _) => Owner::Staff,
            (Settings, "appearance" | "system" | "audit" | "legal") => Owner::SystemPreferences,
            (Settings, _) => Owner::AccountPreferences,
        }
    }
}

/// Task-oriented presentation metadata, independent of permissions and transport.
pub fn workspace_archetype(destination: &Destination) -> &'static str {
    use Module::*;
    match (destination.module, destination.section.as_str()) {
        (Home, _) | (Quality, "quality-overview") | (Safety, "overview") => "command-center",
        (Patients, "directory") | (Risk, "connections") | (Staff, "" | "directory") => {
            "master-detail"
        }
        (Quality, "audit-indicators" | "spm")
        | (Clinical, "realcost")
        | (Risk, "register")
        | (Patients, "visite")
        | (Settings, "units" | "audit") => "spreadsheet",
        (Clinical, "audit-pathway" | "pathway-manual" | "audit-clinical" | "audit-death")
        | (Safety, "investigation")
        | (Staff, "oppe-fppe" | "fppe") => "clinical-case",
        (Risk, "overview" | "profile" | "fmea-overview") => "risk-intelligence",
        (Risk, "mitigation") | (Analytics, "programs" | "timeline") | (Staff, "training") => {
            "timeline"
        }
        (Nara, _) => "chat-artifact",
        (Staff, "certificate-editor") => "canvas-editor",
        (Quality, "sop") | (Secretariat, "register") | (Settings, "legal" | "mydata") => {
            "document-evidence"
        }
        (Quality, "profile-indicators") | (Safety, "survey") | (Settings, _) => "settings-form",
        (Safety, "incidents") => "master-detail",
        (Patients, "pemulangan")
        | (Quality, "quality-reporting" | "quality-reconciliation")
        | (Safety, "fmea-reactive")
        | (Risk, "fmea")
        | (Staff, "team" | "student-orientation")
        | (Analytics, "proposals" | "recommendations")
        | (Secretariat, "invitations") => "workflow",
        _ => "analytical",
    }
}

/// Clinical Pathway deep-link identity, not a clinical record lookup or grant.
/// Reserved tab names are never treated as diagnosis identifiers. Preserve the
/// legacy module/section resolver separately, including the mutu-klinis alias.
pub fn diagnosis_slug(hash: &str) -> Option<&str> {
    let path = hash.strip_prefix('#')?;
    let path = path.strip_prefix('/').unwrap_or(path).trim_end_matches('/');
    let mut parts = path.split('/');
    let root = parts.next()?;
    let section = parts.next()?;
    let slug = parts.next()?;
    (["peningkatan-kinerja-klinis", "mutu-klinis"]
        .iter()
        .any(|legacy_root| root.eq_ignore_ascii_case(legacy_root))
        && section.eq_ignore_ascii_case("clinical-pathway")
        && !slug.is_empty()
        && !["manual", "hasil-capaian"]
            .iter()
            .any(|tab| slug.eq_ignore_ascii_case(tab))
        && parts.next().is_none())
    .then_some(slug)
}

pub fn resolve_workspace_hash(hash: &str) -> Destination {
    use Module::*;
    let input = hash
        .strip_prefix("#/")
        .or_else(|| hash.strip_prefix('#'))
        .unwrap_or(hash)
        .to_lowercase();
    let mut pieces = input.split('/');
    let root = pieces.next().unwrap_or_default();
    let part = pieces.next().unwrap_or_default();
    let detail = pieces.next().unwrap_or_default();
    let extra = pieces.next().unwrap_or_default();

    let (module, section) = match root {
        "pasien" | "register-pasien" => patient_route(part, detail, extra),
        "peningkatan-kinerja-klinis" => clinical_route(part, detail),
        "metadata" => (Quality, "profile-indicators"),
        "indikator-mutu" | "mutu-klinis" => quality_route(root, part, detail),
        "sumber-daya-manusia" | "tenaga-klinis" | "pendidikan-dan-pelatihan" => match part {
            "kinerja-pic" => (Quality, "pic-performance"),
            "oppe" | "oppe-fppe" => (Staff, "oppe-fppe"),
            "training" | "in-house-training" => (Staff, "training"),
            "student-orientation" | "orientasi-mahasiswa" => (Staff, "student-orientation"),
            "directory" | "team" | "fppe" => (Staff, part),
            _ => (Staff, ""),
        },
        "sekretariat" | "secretariat" => match part {
            "program-kerja" => (
                Analytics,
                match detail {
                    "area-prioritas" => "priorities",
                    "usulan-indikator" => "proposals",
                    "timeline" => "timeline",
                    _ => "programs",
                },
            ),
            "undangan" | "invitations" | "kirim-undangan" => (Secretariat, "invitations"),
            _ => (Secretariat, "register"),
        },
        "program" | "program-indikator" => (
            Analytics,
            match part {
                "recommendations" | "rtl" | "rtl-dewas" | "rtl-direktur" | "rtl-kabid" => {
                    "recommendations"
                }
                _ => "programs",
            },
        ),
        "pengaturan" | "administrasi" => (
            Settings,
            match part {
                "audit-log" => "audit",
                "profile" | "security" | "users" | "units" | "appearance" | "system"
                | "permissions" | "mydata" | "legal" => part,
                _ => "profile",
            },
        ),
        "keselamatan-pasien" => (
            Safety,
            match part {
                "incidents" | "investigation" | "fmea-reactive" | "survey" | "responses" => part,
                _ => "overview",
            },
        ),
        "manajemen-risiko" => (
            Risk,
            match part {
                "register" | "mitigation" | "connections" | "fmea" | "fmea-overview"
                | "profile" | "evaluation" => part,
                _ => "overview",
            },
        ),
        "analitik-rumah-sakit" => (Insights, ""),
        "nara" | "nara-ai" => (Nara, ""),
        _ => (Home, ""),
    };
    Destination {
        module,
        section: section.to_owned(),
    }
}

fn patient_route<'a>(part: &'a str, detail: &'a str, extra: &'a str) -> (Module, &'a str) {
    let target = match part {
        "register-pasien" | "metadata-pasien" | "database-pasien" => detail,
        _ => part,
    };
    if target == "tambah-pasien" {
        return (Module::Quality, "audit-indicators");
    }
    if matches!(target, "direktori-pasien" | "rekapan-pasien")
        || matches!(part, "metadata-pasien" | "database-pasien")
    {
        return (Module::Patients, "directory");
    }
    let section = if matches!(
        target,
        "pola-perawatan" | "analisis-rekam-medis" | "statistik" | "stats"
    ) {
        let tab = if part == "register-pasien" {
            extra
        } else {
            detail
        };
        match tab {
            "icd-10" => "icd",
            "icd" | "los" | "readmisi" | "visite" | "pemulangan" | "case-mix" => tab,
            "ringkasan" => "patterns",
            _ => "icd",
        }
    } else {
        "directory"
    };
    (Module::Patients, section)
}

fn clinical_route(part: &str, detail: &str) -> (Module, &'static str) {
    let section = match part {
        "realcost" => "realcost",
        "clinical-pathway" => match detail {
            "hasil-capaian" => "pathway-analysis",
            "manual" => "pathway-manual",
            _ => "audit-pathway",
        },
        "audit-kematian"
        | "audit-death"
        | "audit-klinis"
        | "clinical-audit"
        | "audit-klinis-dan-kematian" => {
            if detail == "hasil-capaian" {
                "result-clinical-death"
            } else if matches!(part, "audit-kematian" | "audit-death") {
                "audit-death"
            } else {
                "audit-clinical"
            }
        }
        _ => "audit-pathway",
    };
    (Module::Clinical, section)
}

fn quality_route(root: &str, part: &str, detail: &str) -> (Module, &'static str) {
    use Module::*;
    if root == "mutu-klinis" {
        match part {
            "oppe-fppe" => return (Staff, "oppe-fppe"),
            "clinical-pathway" => {
                return (
                    Clinical,
                    if detail == "hasil-capaian" {
                        "pathway-analysis"
                    } else {
                        "audit-pathway"
                    },
                );
            }
            "audit-klinis-dan-kematian" => {
                return (
                    Clinical,
                    if detail == "hasil-capaian" {
                        "result-clinical-death"
                    } else {
                        "audit-clinical"
                    },
                );
            }
            "audit-indikator" => {
                return (
                    Quality,
                    if detail == "hasil-capaian" {
                        "result-unit"
                    } else {
                        "audit-indicators"
                    },
                );
            }
            _ => {}
        }
    }
    match part {
        "usulan-indikator" => (Analytics, "proposals"),
        "hasil-capaian" => (
            Quality,
            if detail == "kategori-indikator" {
                "result-category"
            } else {
                "result-unit"
            },
        ),
        "monitoring" => (
            Quality,
            if detail == "kinerja-pic" {
                "pic-performance"
            } else {
                "quality-reporting"
            },
        ),
        "form-logbook" => (Quality, "audit-indicators"),
        "profil-indikator" => (Quality, "profile-indicators"),
        "rekonsiliasi" => (Quality, "quality-reconciliation"),
        "spm" => (Quality, "spm"),
        "spo" => (Quality, "sop"),
        _ => (Quality, "quality-overview"),
    }
}

/// A destination in the legacy header import chooser. Not an upload endpoint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CentralImportTarget {
    pub href: &'static str,
    pub label: &'static str,
}

impl CentralImportTarget {
    const fn new(href: &'static str, label: &'static str) -> Self {
        Self { href, label }
    }
}

/// Source: components/UnifiedImportCenter.tsx at 2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311.
/// The order is user-visible. Routes use canonical permission keys (including OPPE).
pub const CENTRAL_IMPORT_TARGETS: &[CentralImportTarget] = &[
    CentralImportTarget::new("#/indikator-mutu/form-logbook", "Indikator Mutu / Logbook"),
    CentralImportTarget::new("#/indikator-mutu/spm", "Standar Pelayanan Minimal"),
    CentralImportTarget::new("#/keselamatan-pasien/incidents", "Register Insiden"),
    CentralImportTarget::new("#/manajemen-risiko/register", "Manajemen Risiko"),
    CentralImportTarget::new(
        "#/peningkatan-kinerja-klinis/clinical-pathway",
        "Clinical Pathway",
    ),
    CentralImportTarget::new("#/peningkatan-kinerja-klinis/realcost", "Real Cost"),
    CentralImportTarget::new("#/sumber-daya-manusia/oppe-fppe", "OPPE"),
    CentralImportTarget::new(
        "#/sumber-daya-manusia/student-orientation",
        "Orientasi Mahasiswa",
    ),
    CentralImportTarget::new("#/sumber-daya-manusia/training", "In House Training"),
];

/// Filter presentation using current trusted route permissions and importer availability.
/// The Worker must independently authorize every eventual import request.
pub fn central_import_choices(
    can_open: impl Fn(&Destination) -> bool,
    importer_enabled: impl Fn(&Destination) -> bool,
) -> Vec<CentralImportTarget> {
    CENTRAL_IMPORT_TARGETS
        .iter()
        .copied()
        .filter(|choice| {
            let destination = resolve_workspace_hash(choice.href);
            can_open(&destination) && importer_enabled(&destination)
        })
        .collect()
}

#[cfg(test)]
mod central_import_tests {
    use super::*;

    #[test]
    fn header_destinations_use_the_legacy_order_and_canonical_sections() {
        use Module::*;
        let expected = [
            (Quality, "audit-indicators"),
            (Quality, "spm"),
            (Safety, "incidents"),
            (Risk, "register"),
            (Clinical, "audit-pathway"),
            (Clinical, "realcost"),
            (Staff, "oppe-fppe"),
            (Staff, "student-orientation"),
            (Staff, "training"),
        ];
        assert_eq!(CENTRAL_IMPORT_TARGETS.len(), expected.len());
        for (target, (module, section)) in CENTRAL_IMPORT_TARGETS.iter().zip(expected) {
            let resolved = resolve_workspace_hash(target.href);
            assert_eq!(
                (resolved.module, resolved.section.as_str()),
                (module, section)
            );
        }
        assert_eq!(
            resolve_workspace_hash("#/sumber-daya-manusia/oppe"),
            resolve_workspace_hash(CENTRAL_IMPORT_TARGETS[6].href),
        );
    }

    #[test]
    fn chooser_hides_disabled_importers_and_denied_destinations() {
        assert!(central_import_choices(|_| false, |_| true).is_empty());
        assert!(central_import_choices(|_| true, |_| false).is_empty());
        assert_eq!(
            central_import_choices(
                |destination| destination.module == Module::Quality,
                |destination| destination.section == "spm",
            ),
            vec![CENTRAL_IMPORT_TARGETS[1]],
        );
    }
}

#[cfg(test)]
mod workspace_archetype_tests {
    use super::*;

    #[test]
    fn task_layout_keeps_navigation_ownership_independent() {
        let spm = resolve_workspace_hash("#/indikator-mutu/spm");
        assert_eq!(workspace_archetype(&spm), "spreadsheet");
        assert_eq!(spm.navigation_owner(), NavigationOwner::ManagementQuality);
        let cp = resolve_workspace_hash("#/peningkatan-kinerja-klinis");
        assert_eq!(workspace_archetype(&cp), "clinical-case");
        assert_eq!(cp.navigation_owner(), NavigationOwner::ClinicalPathway);
        let risk = resolve_workspace_hash("#/manajemen-risiko/mitigation");
        assert_eq!(workspace_archetype(&risk), "timeline");
        let nara = resolve_workspace_hash("#/nara-ai");
        assert_eq!(workspace_archetype(&nara), "chat-artifact");
        let settings = resolve_workspace_hash("#/pengaturan/appearance");
        assert_eq!(workspace_archetype(&settings), "settings-form");
    }
}

#[cfg(test)]
mod diagnosis_slug_tests {
    use super::*;

    #[test]
    fn list_and_reserved_tabs_are_not_diagnoses() {
        for hash in [
            "#/peningkatan-kinerja-klinis/clinical-pathway",
            "#/peningkatan-kinerja-klinis/clinical-pathway/manual",
            "#/peningkatan-kinerja-klinis/clinical-pathway/hasil-capaian",
            "#/mutu-klinis/clinical-pathway/MANUAL/",
            "#/mutu-klinis/clinical-pathway/HASIL-CAPAIAN",
            "#/peningkatan-kinerja-klinis/clinical-pathway/stroke/extra",
            "#/indikator-mutu/clinical-pathway/stroke",
        ] {
            assert_eq!(diagnosis_slug(hash), None, "{hash}");
        }
    }

    #[test]
    fn legacy_and_canonical_diagnoses_keep_their_own_identity() {
        for (hash, expected) in [
            (
                "#/peningkatan-kinerja-klinis/clinical-pathway/stroke",
                "stroke",
            ),
            ("#mutu-klinis/clinical-pathway/mastektomi/", "mastektomi"),
            ("#/MUTU-KLINIS/CLINICAL-PATHWAY/Stroke", "Stroke"),
        ] {
            assert_eq!(diagnosis_slug(hash), Some(expected));
            let destination = resolve_workspace_hash(hash);
            assert_eq!(destination.module, Module::Clinical);
            assert_eq!(destination.section, "audit-pathway");
        }
    }

    #[test]
    fn legacy_manual_alias_retains_source_section() {
        let canonical =
            resolve_workspace_hash("#/peningkatan-kinerja-klinis/clinical-pathway/manual");
        let legacy = resolve_workspace_hash("#/mutu-klinis/clinical-pathway/manual");
        assert_eq!(canonical.section, "pathway-manual");
        assert_eq!(legacy.section, "audit-pathway");
        assert_eq!(
            diagnosis_slug("#/mutu-klinis/clinical-pathway/manual"),
            None
        );
    }
}
