//! Internal access-token verification. No key fetch, auth routes, or live defaults.
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use serde::Deserialize;
use sha2::Sha256;

const MAX_TOKEN_BYTES: usize = 8_192;
const MAX_HEADER_BYTES: usize = 384;
const MAX_LIFETIME_SECONDS: u64 = 3_600;
type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, PartialEq, Eq)]
pub enum VerificationError {
    InvalidConfiguration,
    InvalidToken,
}

/// A minimal proof type; cannot be constructed from request fields.
pub struct VerifiedAccessClaims {
    subject: String,
    session_id: String,
}

impl VerifiedAccessClaims {
    pub fn subject(&self) -> &str {
        &self.subject
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    alg: String,
    typ: Option<String>,
    kid: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Audience {
    One(String),
    Many(Vec<String>),
}

impl Audience {
    fn matches(&self, configured: &str) -> bool {
        match self {
            Self::One(value) => value == configured,
            Self::Many(values) => matches!(values.as_slice(), [one] if one == configured),
        }
    }
}

/// Source-compatible identity claims only. Application role is resolved in
/// PostgreSQL; user metadata, role overrides and room hints are never used.
#[derive(Deserialize)]
struct Claims {
    iss: String,
    aud: Audience,
    sub: String,
    session_id: String,
    exp: u64,
    iat: u64,
    nbf: Option<u64>,
    role: String,
    is_anonymous: bool,
}

/// Synthetic HS256 only: requires a reserved .invalid issuer. It cannot be
/// configured for a real issuer. No algorithm or key is selected from a token.
pub struct SyntheticHs256AccessVerifier<'a> {
    issuer: &'a str,
    audience: &'a str,
    kid: Option<&'a str>,
    key: &'a [u8],
    lifetime_seconds: u64,
}

fn bounded_ascii(s: &str, max: usize) -> bool {
    !s.is_empty() && s.len() <= max && s.bytes().all(|b| (0x21..=0x7e).contains(&b))
}

fn issuer_shape(s: &str) -> bool {
    bounded_ascii(s, 512)
        && !s.bytes().any(|b| b"?#@\\".contains(&b))
        && s.strip_prefix("https://").is_some_and(|root| {
            let host = root.split('/').next().unwrap_or_default();
            host.ends_with(".invalid")
                && host.len() > ".invalid".len()
                && host
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
        })
}

fn non_nil_uuid(s: &str) -> bool {
    s.len() == 36
        && s != "00000000-0000-0000-0000-000000000000"
        && s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
            }
        })
}

fn object<T: serde::de::DeserializeOwned>(segment: &str) -> Result<T, VerificationError> {
    let decoded = URL_SAFE_NO_PAD
        .decode(segment)
        .map_err(|_| VerificationError::InvalidToken)?;
    if decoded.iter().copied().find(|b| !b.is_ascii_whitespace()) != Some(b'{') {
        return Err(VerificationError::InvalidToken);
    }
    serde_json::from_slice(&decoded).map_err(|_| VerificationError::InvalidToken)
}

impl<'a> SyntheticHs256AccessVerifier<'a> {
    pub fn new(
        issuer: &'a str,
        audience: &'a str,
        kid: Option<&'a str>,
        key: &'a [u8],
        lifetime_seconds: u64,
    ) -> Result<Self, VerificationError> {
        if !issuer_shape(issuer)
            || !bounded_ascii(audience, 128)
            || kid.is_some_and(|k| !bounded_ascii(k, 128))
            || !(32..=128).contains(&key.len())
            || !(1..=MAX_LIFETIME_SECONDS).contains(&lifetime_seconds)
        {
            return Err(VerificationError::InvalidConfiguration);
        }
        Ok(Self {
            issuer,
            audience,
            kid,
            key,
            lifetime_seconds,
        })
    }

    /// Caller must supply trusted server Unix seconds, never a request value.
    /// Does not check the database session lifetime/revocation or permissions.
    pub fn verify(&self, token: &str, now: u64) -> Result<VerifiedAccessClaims, VerificationError> {
        if now == 0 || token.is_empty() || token.len() > MAX_TOKEN_BYTES {
            return Err(VerificationError::InvalidToken);
        }
        let (signed, tag) = token
            .rsplit_once('.')
            .ok_or(VerificationError::InvalidToken)?;
        let (header, payload) = signed
            .split_once('.')
            .ok_or(VerificationError::InvalidToken)?;
        if header.len() > MAX_HEADER_BYTES || payload.is_empty() || payload.contains('.') {
            return Err(VerificationError::InvalidToken);
        }
        // A 32-byte HMAC tag uses exactly 43 base64url characters without padding.
        if tag.len() != 43 {
            return Err(VerificationError::InvalidToken);
        }
        let header: Header = object(header)?;
        if header.alg != "HS256"
            || header.typ.as_deref().is_some_and(|kind| kind != "JWT")
            || header.kid.as_deref() != self.kid
        {
            return Err(VerificationError::InvalidToken);
        }
        let signature = URL_SAFE_NO_PAD
            .decode(tag)
            .map_err(|_| VerificationError::InvalidToken)?;
        let mut verifier = HmacSha256::new_from_slice(self.key)
            .map_err(|_| VerificationError::InvalidConfiguration)?;
        verifier.update(signed.as_bytes());
        verifier
            .verify_slice(&signature)
            .map_err(|_| VerificationError::InvalidToken)?;

        let claims: Claims = object(payload)?;
        if claims.iss != self.issuer
            || !claims.aud.matches(self.audience)
            || claims.role != "authenticated"
            || claims.is_anonymous
            || !non_nil_uuid(&claims.sub)
            || !non_nil_uuid(&claims.session_id)
            || claims.iat == 0
            || claims.iat > now
            || claims.exp <= now
            || claims.nbf.is_some_and(|v| v > now || v >= claims.exp)
            || !matches!(claims.exp.checked_sub(claims.iat), Some(v) if (1..=self.lifetime_seconds).contains(&v))
        {
            return Err(VerificationError::InvalidToken);
        }
        Ok(VerifiedAccessClaims {
            subject: claims.sub,
            session_id: claims.session_id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    // Public synthetic vectors, never operational credentials.
    const KEY: &[u8] = &[0xc1; 32];
    const ANOTHER_KEY: &[u8] = &[0xc2; 32];
    const SUBJECT: &str = "00000000-0000-4000-8000-000000000001";
    const SID: &str = "00000000-0000-4000-8000-000000000002";
    const ISSUER: &str = "https://issuer.synthetic.invalid/auth/v1";
    const AUDIENCE: &str = "authenticated";
    const NOW: u64 = 10_000;

    fn make_verifier() -> SyntheticHs256AccessVerifier<'static> {
        SyntheticHs256AccessVerifier::new(ISSUER, AUDIENCE, Some("test-only"), KEY, 900).unwrap()
    }

    fn header() -> Value {
        json!({"alg":"HS256","typ":"JWT","kid":"test-only"})
    }

    fn claims() -> Value {
        json!({"iss":ISSUER,"aud":AUDIENCE,"sub":SUBJECT,"session_id":SID,
            "iat":NOW-10,"exp":NOW+200,"nbf":NOW-10,"role":"authenticated",
            "is_anonymous":false,"user_metadata":{"role":"UNTRUSTED","primary_room_id":42}})
    }

    fn signed(header: &str, claims: &str, key: &[u8]) -> String {
        let bytes = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header),
            URL_SAFE_NO_PAD.encode(claims)
        );
        let mut mac = HmacSha256::new_from_slice(key).unwrap();
        mac.update(bytes.as_bytes());
        format!(
            "{bytes}.{}",
            URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
        )
    }

    fn synthetic(header: Value, claims: Value) -> String {
        signed(&header.to_string(), &claims.to_string(), KEY)
    }

    #[test]
    fn signed_identity_and_session_are_the_only_proof_values() {
        let verified = make_verifier()
            .verify(&synthetic(header(), claims()), NOW)
            .unwrap();
        assert_eq!(verified.subject(), SUBJECT);
        assert_eq!(verified.session_id(), SID);

        let mut body = claims();
        body["aud"] = json!([AUDIENCE]);
        assert!(
            make_verifier()
                .verify(&synthetic(header(), body), NOW)
                .is_ok()
        );
    }

    #[test]
    fn unknown_algorithm_header_and_wrong_key_are_denied() {
        let v = make_verifier();
        for head in [
            json!({"alg":"ES256","kid":"test-only"}),
            json!({"alg":"HS256","kid":"wrong"}),
            json!({"alg":"HS256"}),
            json!({"alg":"HS256","kid":"test-only","typ":"refresh"}),
            json!({"alg":"HS256","kid":"test-only","crit":["fixture_only"]}),
        ] {
            assert!(v.verify(&synthetic(head, claims()), NOW).is_err());
        }
        assert!(
            v.verify(
                &signed(&header().to_string(), &claims().to_string(), ANOTHER_KEY),
                NOW,
            )
            .is_err()
        );
    }

    #[test]
    fn claim_boundaries_are_conservative() {
        let v = make_verifier();
        for (key, value) in [
            ("iss", json!("https://other.synthetic.invalid/auth/v1")),
            ("aud", json!(["another", AUDIENCE])),
            ("role", json!("service_role")),
            ("is_anonymous", json!(true)),
            ("sub", json!("00000000-0000-0000-0000-000000000000")),
            ("session_id", json!("not-a-session")),
            ("iat", json!(NOW + 1)),
            ("iat", json!(0)),
            ("exp", json!(NOW)),
            ("exp", json!(NOW + 901)),
            ("nbf", json!(NOW + 1)),
        ] {
            let mut body = claims();
            body[key] = value;
            assert!(v.verify(&synthetic(header(), body), NOW).is_err(), "{key}");
        }
        let mut body = claims();
        body.as_object_mut().unwrap().remove("session_id");
        assert!(v.verify(&synthetic(header(), body), NOW).is_err());
    }

    #[test]
    fn strict_framing_and_configuration() {
        for value in ["", "x.y.z", "a.b.c.d"] {
            assert!(make_verifier().verify(value, NOW).is_err());
        }
        let token = synthetic(header(), claims());
        assert!(make_verifier().verify(&format!("{token}="), NOW).is_err());
        assert!(
            make_verifier()
                .verify(&"a".repeat(MAX_TOKEN_BYTES + 1), NOW)
                .is_err()
        );
        assert!(SyntheticHs256AccessVerifier::new(ISSUER, AUDIENCE, None, b"short", 1).is_err());
        assert!(
            SyntheticHs256AccessVerifier::new("http://bad.invalid", AUDIENCE, None, KEY, 1)
                .is_err()
        );
        assert!(
            SyntheticHs256AccessVerifier::new("https://example.org", AUDIENCE, None, KEY, 1)
                .is_err()
        );
        assert!(SyntheticHs256AccessVerifier::new(ISSUER, AUDIENCE, None, KEY, 3_601).is_err());

        let body = claims().to_string();
        let duplicated = format!("{{\"aud\":\"authenticated\",{}", &body[1..]);
        assert!(
            make_verifier()
                .verify(&signed(&header().to_string(), &duplicated, KEY), NOW)
                .is_err()
        );
    }
}
