//! Shared wire contract for native username sessions. Parsing is not authorization.
use serde::{Deserialize, Serialize};

pub const LOGIN_PATH: &str = "/api/v1/native/login";
pub const SESSION_PATH: &str = "/api/v1/native/session";
pub const MANAGED_SESSION_PATH: &str = "/api/v1/managed/session";
pub const MANAGED_ACTIVE_PATH: &str = "/api/v1/managed/active";
pub const MANAGED_LOGOUT_PATH: &str = "/api/v1/managed/logout";
pub const LOGOUT_PATH: &str = "/api/v1/native/logout";
pub const CHANGE_PASSWORD_PATH: &str = "/api/v1/native/change-password";
pub const SESSION_SECONDS: u32 = 900;

/// A dedicated staff origin must be explicitly configured at build time.
/// The public preview has no configured staff origin. Never authorize a retired
/// Pages host or a shared github.io origin, even if misconfigured.
fn approved_origin_matches(origin: &str, approved: Option<&str>) -> bool {
    if approved != Some(origin) {
        return false;
    }
    let Some(host) = origin.strip_prefix("https://") else {
        return false;
    };
    let Some((_, tld)) = host.rsplit_once('.') else {
        return false;
    };
    if host.len() > 253
        || !tld.bytes().any(|byte| byte.is_ascii_lowercase())
        || host == "github.io"
        || host.ends_with(".github.io")
        || host == "pages.dev"
        || host.ends_with(".pages.dev")
        || host.ends_with(".localhost")
    {
        return false;
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    })
}

/// The approved origin is immutable in the staff artifact; there is no
/// runtime override, fallback, or cross-origin credential transport.
pub fn staff_origin(origin: &str) -> bool {
    approved_origin_matches(origin, option_env!("AUREKA_STAFF_ORIGIN"))
}

/// Only the exact approved staff origin or an independently verified
/// trusted loopback may transport native credentials.
pub fn same_origin_transport(origin: &str, trusted_loopback: bool) -> bool {
    staff_origin(origin) || trusted_loopback
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    pub user_id: String,
    pub role_code: String,
    pub primary_room_id: Option<i64>,
    pub must_change_password: bool,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Login {
    pub access_token: String,
    pub session: Session,
    pub expires_in: u32,
}

pub fn valid_token(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Session {
    pub fn valid(&self) -> bool {
        let id = &self.user_id;
        id.len() == 36
            && id != "00000000-0000-0000-0000-000000000000"
            && id.bytes().enumerate().all(|(i, b)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    b == b'-'
                } else {
                    b.is_ascii_hexdigit()
                }
            })
            && matches!(
                self.role_code.as_str(),
                "ADMIN"
                    | "PMKP"
                    | "MANAGEMENT"
                    | "KABID"
                    | "DIREKTUR"
                    | "DEWAN_PENGAWAS"
                    | "PIC"
                    | "VALIDATOR"
            )
            && self
                .primary_room_id
                .is_none_or(|id| (1..=9_007_199_254_740_991).contains(&id))
    }
}

impl Login {
    pub fn valid(&self) -> bool {
        valid_token(&self.access_token)
            && self.session.valid()
            && (1..=SESSION_SECONDS).contains(&self.expires_in)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn credentials_require_an_exact_approved_staff_origin_or_trusted_loopback() {
        let approved = "https://staff.example.org";
        assert!(approved_origin_matches(approved, Some(approved)));
        assert!(!approved_origin_matches(approved, None));
        assert!(same_origin_transport("http://127.0.0.1:8765", true));
        for origin in [
            "https://feriprasetio.github.io",
            "https://github.io",
            "https://aureka-rsudssma.pages.dev",
            "https://preview.aureka-rsudssma.pages.dev",
            "https://staff.example.org.evil.invalid",
            "https://staff.example.org/path",
            "https://staff.example.org:443",
            "https://staff.example.org@evil.invalid",
            "https://staff.example.org.",
            "http://staff.example.org",
            "https://127.0.0.1",
            "null",
        ] {
            assert!(!approved_origin_matches(origin, Some(approved)));
        }
        for forbidden in [
            "https://feriprasetio.github.io",
            "https://aureka-rsudssma.pages.dev",
            "https://staff.example.org/path",
            "https://staff.example.org:443",
            "https://staff.example.org@evil.invalid",
            "http://staff.example.org",
            "https://127.0.0.1",
            "null",
        ] {
            assert!(!approved_origin_matches(forbidden, Some(forbidden)));
            assert!(!same_origin_transport(forbidden, false));
        }
    }

    #[test]
    fn wire_contract_rejects_legacy_jwt_unknown_role_and_invalid_scope() {
        let mut raw = json!({
            "access_token": "a".repeat(64),
            "session": {
                "user_id": "00000000-0000-4000-8000-000000000001",
                "role_code": "PIC",
                "primary_room_id": 30,
                "must_change_password": true
            },
            "expires_in": 900
        });
        assert!(
            serde_json::from_value::<Login>(raw.clone())
                .unwrap()
                .valid()
        );
        raw["access_token"] = json!("legacy.jwt.token");
        assert!(
            !serde_json::from_value::<Login>(raw.clone())
                .unwrap()
                .valid()
        );
        raw["access_token"] = json!("a".repeat(64));
        raw["session"]["role_code"] = json!("SUPERUSER");
        assert!(
            !serde_json::from_value::<Login>(raw.clone())
                .unwrap()
                .valid()
        );
        raw["session"]["role_code"] = json!("PIC");
        raw["session"]["primary_room_id"] = json!(0);
        assert!(!serde_json::from_value::<Login>(raw).unwrap().valid());
    }
}
