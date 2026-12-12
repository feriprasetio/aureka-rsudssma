//! Staff enrollment UI contract. It neither performs enrollment nor grants access.

pub const REGISTRATION_ORIGIN: &str = "https://aureka-rsudssma.pages.dev";

pub fn registration_available(origin: &str, server_enrollment_enabled: bool) -> bool {
    origin == REGISTRATION_ORIGIN && server_enrollment_enabled
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegistrationUnit {
    pub id: u32,
    pub name: String,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RegistrationState {
    #[default]
    Ready,
    Sending,
    AwaitingVerificationAndActivation,
    Rejected(RegistrationError),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RegistrationError {
    RequiredFields,
    InvalidUnit,
    InvalidUsername,
    InvalidEmail,
    Unavailable,
}

impl RegistrationError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::RequiredFields => "Nama, unit utama, dan kata sandi 12–128 karakter wajib diisi.",
            Self::InvalidUnit => "Pilih unit aktif dari daftar yang tersedia.",
            Self::InvalidUsername => {
                "Username 3–30 karakter: mulai dengan huruf atau angka. Gunakan huruf kecil, angka, titik, garis bawah, atau strip."
            }
            Self::InvalidEmail => "Masukkan email aktif untuk verifikasi dan pemulihan akun.",
            Self::Unavailable => "Pendaftaran belum bisa dikonfirmasi. Silakan coba lagi.",
        }
    }
}

/// Deliberately has no Debug, Clone, or serialization implementation.
/// The integration may use it only for its authorized same-origin enrollment call.
pub struct RegistrationDraft {
    pub full_name: String,
    pub primary_room_id: String,
    pub username: String,
    pub email: String,
    pub password: String,
}

fn legacy_space(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'..='\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

pub fn username_as_typed(raw: &str) -> String {
    let mut normalized = String::new();
    let mut in_space = false;
    for c in raw.to_lowercase().chars() {
        if legacy_space(c) {
            if !in_space {
                normalized.push('.');
            }
            in_space = true;
        } else {
            normalized.push(c);
            in_space = false;
        }
    }
    normalized
}

#[cfg(target_arch = "wasm32")]
mod ui;
#[cfg(target_arch = "wasm32")]
pub use ui::StaffRegistration;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_legacy_username_editing_without_touching_password() {
        assert_eq!(username_as_typed("PIC  A\u{00A0}B"), "pic.a.b");
        assert_eq!(username_as_typed("PIC-Unit_24"), "pic-unit_24");
        assert_eq!(username_as_typed(" PIC "), ".pic.");
    }

    #[test]
    fn requires_exact_production_origin_and_server_enrollment_signal() {
        assert!(registration_available(REGISTRATION_ORIGIN, true));
        assert!(!registration_available(REGISTRATION_ORIGIN, false));
        for host in [
            "https://feriprasetio.github.io",
            "https://preview.aureka-rsudssma.pages.dev",
            "https://aureka-rsudssma.pages.dev.example.invalid",
            "http://127.0.0.1:8765",
        ] {
            assert!(!registration_available(host, true));
        }
    }
}
