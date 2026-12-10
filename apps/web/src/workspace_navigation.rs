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
