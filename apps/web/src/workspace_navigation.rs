use aureka_contracts::Module;
use aureka_contracts::navigation::{Destination, resolve_workspace_hash};

pub fn current_workspace(hash: &str) -> Option<Destination> {
    hash.starts_with("#/").then(|| resolve_workspace_hash(hash))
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
        link("icd", "#/pasien/statistik/icd", "Distribusi ICD-10"),
        link("los", "#/pasien/statistik/los", "Lama rawat (LOS)"),
        link("directory", "#/register-pasien", "Direktori pasien"),
        link("patterns", "#/pasien/statistik/ringkasan", "Pola perawatan"),
        link("readmisi", "#/pasien/statistik/readmisi", "Readmisi"),
        link("visite", "#/pasien/statistik/visite", "Visite"),
        link("pemulangan", "#/pasien/statistik/pemulangan", "Pemulangan"),
        link("case-mix", "#/pasien/statistik/case-mix", "Case Mix"),
    ];
    const QUALITY: &[SectionLink] = &[
        link("quality-overview", "#/indikator-mutu", "Ringkasan mutu"),
        link(
            "quality-reporting",
            "#/indikator-mutu/monitoring",
            "Monitoring pelaporan",
        ),
        link(
            "result-unit",
            "#/indikator-mutu/hasil-capaian",
            "Capaian unit",
        ),
        link("spm", "#/indikator-mutu/spm", "SPM"),
        link(
            "pic-performance",
            "#/indikator-mutu/monitoring/kinerja-pic",
            "Kinerja PIC",
        ),
        link(
            "result-category",
            "#/indikator-mutu/hasil-capaian/kategori-indikator",
            "Capaian kategori",
        ),
        link("sop", "#/indikator-mutu/spo", "SPO"),
        link(
            "profile-indicators",
            "#/indikator-mutu/profil-indikator",
            "Profil indikator",
        ),
        link(
            "quality-reconciliation",
            "#/indikator-mutu/rekonsiliasi",
            "Rekonsiliasi bukti",
        ),
        link(
            "audit-indicators",
            "#/indikator-mutu/form-logbook",
            "Telaah logbook",
        ),
    ];
    const CLINICAL: &[SectionLink] = &[
        link(
            "audit-pathway",
            "#/peningkatan-kinerja-klinis/clinical-pathway",
            "Clinical Pathway",
        ),
        link(
            "pathway-analysis",
            "#/peningkatan-kinerja-klinis/clinical-pathway/hasil-capaian",
            "Capaian Clinical Pathway",
        ),
        link(
            "pathway-manual",
            "#/peningkatan-kinerja-klinis/clinical-pathway/manual",
            "Audit manual",
        ),
        link(
            "audit-clinical",
            "#/peningkatan-kinerja-klinis/audit-klinis",
            "Audit Klinis",
        ),
        link(
            "audit-death",
            "#/peningkatan-kinerja-klinis/audit-kematian",
            "Audit Kematian",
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
            "Grading insiden",
        ),
        link(
            "investigation",
            "#/keselamatan-pasien/investigation",
            "Investigasi IKP",
        ),
        link(
            "fmea-reactive",
            "#/keselamatan-pasien/fmea-reactive",
            "FMEA Reaktif",
        ),
        link(
            "survey",
            "#/keselamatan-pasien/survey",
            "Survei budaya keselamatan",
        ),
        link(
            "responses",
            "#/keselamatan-pasien/responses",
            "Ringkasan survei",
        ),
    ];
    const RISK: &[SectionLink] = &[
        link("overview", "#/manajemen-risiko", "Ringkasan risiko"),
        link("register", "#/manajemen-risiko/register", "Matriks risiko"),
        link("fmea", "#/manajemen-risiko/fmea", "FMEA Proaktif"),
        link(
            "mitigation",
            "#/manajemen-risiko/mitigation",
            "Rencana mitigasi",
        ),
        link(
            "connections",
            "#/manajemen-risiko/connections",
            "Keterkaitan risiko",
        ),
        link("profile", "#/manajemen-risiko/profile", "Profil risiko"),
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
            "Direktori SDM",
        ),
        link("team", "#/sumber-daya-manusia/team", "Tim unit"),
        link(
            "oppe-fppe",
            "#/sumber-daya-manusia/oppe-fppe",
            "Penilaian OPPE",
        ),
        link("fppe", "#/sumber-daya-manusia/fppe", "Evaluasi FPPE"),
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
            "Timeline",
        ),
        link(
            "proposals",
            "#/indikator-mutu/usulan-indikator",
            "Usulan indikator",
        ),
        link(
            "recommendations",
            "#/program/recommendations",
            "Pemantauan RTL",
        ),
    ];
    const SECRETARIAT: &[SectionLink] = &[
        link("register", "#/sekretariat", "Register dokumen"),
        link("invitations", "#/sekretariat/undangan", "Undangan PIC"),
    ];
    const SETTINGS: &[SectionLink] = &[
        link(
            "appearance",
            "#/pengaturan/appearance",
            "Preferensi tampilan",
        ),
        link("profile", "#/pengaturan/profile", "Profil akun"),
        link("security", "#/pengaturan/security", "Keamanan"),
        link("users", "#/pengaturan/users", "Pengguna"),
        link("units", "#/pengaturan/units", "Unit kerja"),
        link("system", "#/pengaturan/system", "Konfigurasi sistem"),
        link("permissions", "#/pengaturan/permissions", "Hak akses"),
        link("mydata", "#/pengaturan/mydata", "Data saya"),
        link("audit", "#/pengaturan/audit-log", "Audit akses"),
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

#[cfg(test)]
mod tests {
    use super::*;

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
