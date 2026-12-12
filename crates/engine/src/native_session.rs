//! Shared wire contract for native username sessions. Parsing is not authorization.
use serde::{Deserialize, Serialize};

pub const LOGIN_PATH: &str = "/api/v1/native/login";
pub const SESSION_PATH: &str = "/api/v1/native/session";
pub const MANAGED_SESSION_PATH: &str = "/api/v1/managed/session";
pub const LOGOUT_PATH: &str = "/api/v1/native/logout";
pub const CHANGE_PASSWORD_PATH: &str = "/api/v1/native/change-password";
pub const SESSION_SECONDS: u32 = 900;

/// Only the exact production Pages origin or the existing trusted loopback
/// check may transport native credentials. No external API origin override.
pub fn same_origin_transport(origin: &str, trusted_loopback: bool) -> bool {
    origin == "https://aureka-rsudssma.pages.dev" || trusted_loopback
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
            && self.expires_in == SESSION_SECONDS
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn credentials_are_only_available_on_production_or_trusted_loopback() {
        assert!(same_origin_transport(
            "https://aureka-rsudssma.pages.dev",
            false
        ));
        assert!(same_origin_transport("http://127.0.0.1:8765", true));
        for origin in [
            "https://feriprasetio.github.io",
            "https://preview.aureka-rsudssma.pages.dev",
            "https://aureka-rsudssma.pages.dev.example.invalid",
            "http://aureka-rsudssma.pages.dev",
            "null",
        ] {
            assert!(!same_origin_transport(origin, false));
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
