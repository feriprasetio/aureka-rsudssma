#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// Source registry navigation eligibility only. Never use as database authorization.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Role {
    Admin,
    Pmkp,
    Management,
    Kabid,
    Direktur,
    DewanPengawas,
    Pic,
    Validator,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Module {
    Home,
    Nara,
    Patients,
    Quality,
    Clinical,
    Safety,
    Risk,
    Insights,
    Analytics,
    Secretariat,
    Staff,
    Settings,
}

impl Module {
    pub const ALL: [Self; 12] = [
        Self::Home,
        Self::Nara,
        Self::Patients,
        Self::Quality,
        Self::Clinical,
        Self::Safety,
        Self::Risk,
        Self::Insights,
        Self::Analytics,
        Self::Secretariat,
        Self::Staff,
        Self::Settings,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Home => "Dashboard",
            Self::Nara => "NARA AI",
            Self::Patients => "Register Pasien",
            Self::Quality => "Indikator Mutu",
            Self::Clinical => "Peningkatan Kinerja Klinis",
            Self::Safety => "Keselamatan Pasien",
            Self::Risk => "Manajemen Risiko",
            Self::Insights => "Analitik Rumah Sakit",
            Self::Analytics => "Program & RTL",
            Self::Secretariat => "Sekretariat",
            Self::Staff => "Sumber Daya Manusia",
            Self::Settings => "Pengaturan",
        }
    }

    pub const fn registry_eligible(self, role: Role) -> bool {
        match self {
            Self::Patients | Self::Clinical | Self::Staff => !matches!(role, Role::DewanPengawas),
            Self::Safety => !matches!(role, Role::DewanPengawas | Role::Validator),
            Self::Risk | Self::Secretariat => !matches!(role, Role::Validator),
            _ => true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Alkadrie,
    Minimalis,
    Modern,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ServiceHealth {
    pub status: HealthStatus,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Ok,
    Unavailable,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_has_twelve_modules_and_source_labels() {
        assert_eq!(Module::ALL.len(), 12);
        assert_eq!(Module::Clinical.label(), "Peningkatan Kinerja Klinis");
    }

    #[test]
    fn source_registry_role_matrix() {
        use Role::*;
        let roles = [
            Admin,
            Pmkp,
            Management,
            Kabid,
            Direktur,
            DewanPengawas,
            Pic,
            Validator,
        ];
        // Each row follows the source registry order in Module::ALL.
        let expected = [
            "11111111",
            "11111111",
            "11111011",
            "11111111",
            "11111011",
            "11111010",
            "11111110",
            "11111111",
            "11111111",
            "11111110",
            "11111011",
            "11111111",
        ];
        for (module, row) in Module::ALL.into_iter().zip(expected) {
            for (role, expected) in roles.into_iter().zip(row.bytes()) {
                assert_eq!(module.registry_eligible(role), expected == b'1');
            }
        }
    }

    #[test]
    fn serialization_rejects_unknown_roles_and_preserves_contract() {
        assert_eq!(
            serde_json::to_string(&Role::DewanPengawas).unwrap(),
            "\"DEWAN_PENGAWAS\""
        );
        assert!(serde_json::from_str::<Role>("\"SUPERUSER\"").is_err());
        assert_eq!(
            serde_json::to_string(&Theme::Minimalis).unwrap(),
            "\"minimalis\""
        );
        assert_eq!(Mode::default(), Mode::System);
    }
}
