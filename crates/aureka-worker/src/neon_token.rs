//! Verification for the Managed Better Auth token contract.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;

#[derive(Deserialize)]
struct Header {
    alg: String,
    kid: String,
    crit: Option<Vec<String>>,
    b64: Option<bool>,
}

#[derive(Deserialize)]
struct Claims {
    iss: String,
    aud: String,
    sub: String,
    iat: u64,
    exp: u64,
    nbf: Option<u64>,
    banned: bool,
    #[serde(rename = "emailVerified")]
    email_verified: bool,
}

#[derive(Deserialize)]
struct KeySet {
    keys: Vec<Key>,
}

#[derive(Deserialize)]
struct Key {
    kid: String,
    kty: String,
    crv: Option<String>,
    x: Option<String>,
    alg: Option<String>,
    #[serde(rename = "use")]
    usage: Option<String>,
}

pub(crate) struct Token<'a> {
    message: &'a str,
    claims: &'a str,
    key_id: String,
    signature: Signature,
}

impl<'a> Token<'a> {
    pub(crate) fn parse(raw: &'a str) -> Option<Self> {
        if raw.len() > 8192 {
            return None;
        }
        let (message, signature) = raw.rsplit_once('.')?;
        let (header, claims) = message.split_once('.')?;
        let header: Header = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(header).ok()?).ok()?;
        if header.alg != "EdDSA"
            || !(1..=128).contains(&header.kid.len())
            || header.crit.is_some()
            || header.b64 == Some(false)
        {
            return None;
        }
        Some(Self {
            message,
            claims,
            key_id: header.kid,
            signature: Signature::from_slice(&URL_SAFE_NO_PAD.decode(signature).ok()?).ok()?,
        })
    }

    #[cfg(test)]
    pub(crate) fn verified_subject(
        &self,
        jwks: &[u8],
        expected_origin: &str,
        now: u64,
    ) -> Option<String> {
        self.verified_identity(jwks, expected_origin, now)
            .map(|(subject, _)| subject)
    }

    pub(crate) fn verified_identity(
        &self,
        jwks: &[u8],
        expected_origin: &str,
        now: u64,
    ) -> Option<(String, u64)> {
        let keys: KeySet = serde_json::from_slice(jwks).ok()?;
        let mut matching = keys.keys.iter().filter(|key| key.kid == self.key_id);
        let key = matching.next()?;
        if matching.next().is_some()
            || key.kty != "OKP"
            || key.crv.as_deref() != Some("Ed25519")
            || key.alg.as_deref().is_some_and(|alg| alg != "EdDSA")
            || key.usage.as_deref().is_some_and(|usage| usage != "sig")
        {
            return None;
        }
        let public_key = URL_SAFE_NO_PAD
            .decode(key.x.as_ref()?)
            .ok()?
            .try_into()
            .ok()?;
        VerifyingKey::from_bytes(&public_key)
            .ok()?
            .verify_strict(self.message.as_bytes(), &self.signature)
            .ok()?;
        let claims: Claims =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(self.claims).ok()?).ok()?;
        if claims.iss != expected_origin
            || claims.aud != expected_origin
            || !claims.email_verified
            || claims.banned
            || !valid_subject(&claims.sub)
            || claims.exp <= now
            || claims.iat > now.saturating_add(30)
            || claims
                .exp
                .checked_sub(claims.iat)
                .is_none_or(|seconds| !(1..=900).contains(&seconds))
            || claims.nbf.is_some_and(|nbf| nbf > now)
        {
            return None;
        }
        Some((claims.sub, claims.exp))
    }
}

fn valid_subject(subject: &str) -> bool {
    (1..=128).contains(&subject.len())
        && subject
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use serde_json::{Value, json};

    const ORIGIN: &str = "https://auth.example.invalid";
    const NOW: u64 = 2000;

    fn fixture(overrides: Value) -> (String, Vec<u8>) {
        let key = SigningKey::from_bytes(&[1; 32]);
        let mut claims = json!({
            "iss": ORIGIN, "aud": ORIGIN, "sub": "immutable_subject",
            "iat": NOW - 1, "exp": NOW + 899, "emailVerified": true,
            "banned": false, "role": "ADMIN"
        });
        for (name, value) in overrides.as_object().unwrap() {
            claims[name] = value.clone();
        }
        let message = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(br#"{"alg":"EdDSA","kid":"test"}"#),
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap())
        );
        let sig = URL_SAFE_NO_PAD.encode(key.sign(message.as_bytes()).to_bytes());
        let jwks = json!({"keys": [{"kid":"test", "kty":"OKP", "crv":"Ed25519",
            "x":URL_SAFE_NO_PAD.encode(key.verifying_key().to_bytes())}]});
        (
            format!("{message}.{sig}"),
            serde_json::to_vec(&jwks).unwrap(),
        )
    }

    #[test]
    fn validates_signed_subject_and_rejects_unknown_key_and_wrong_signature() {
        let (token, jwks) = fixture(json!({}));
        let parsed = Token::parse(&token).unwrap();
        assert_eq!(
            parsed.verified_subject(&jwks, ORIGIN, NOW).as_deref(),
            Some("immutable_subject")
        );
        assert!(
            parsed
                .verified_subject(br#"{"keys":[]}"#, ORIGIN, NOW)
                .is_none()
        );
        let (message, _) = token.rsplit_once('.').unwrap();
        let other = SigningKey::from_bytes(&[2; 32]);
        let forged = format!(
            "{message}.{}",
            URL_SAFE_NO_PAD.encode(other.sign(message.as_bytes()).to_bytes())
        );
        assert!(
            Token::parse(&forged)
                .unwrap()
                .verified_subject(&jwks, ORIGIN, NOW)
                .is_none()
        );
    }

    #[test]
    fn rejects_invalid_claims_and_duplicate_keys() {
        for claims in [
            json!({"aud":"other"}),
            json!({"iss":"other"}),
            json!({"exp":NOW}),
            json!({"exp":NOW + 900}),
            json!({"iat":NOW + 60}),
            json!({"nbf":NOW + 1}),
            json!({"banned":true}),
            json!({"emailVerified":false}),
            json!({"sub":""}),
        ] {
            let (token, jwks) = fixture(claims);
            assert!(
                Token::parse(&token)
                    .unwrap()
                    .verified_subject(&jwks, ORIGIN, NOW)
                    .is_none()
            );
        }
        let (token, jwks) = fixture(json!({}));
        let mut jwks: Value = serde_json::from_slice(&jwks).unwrap();
        let duplicate = jwks["keys"][0].clone();
        jwks["keys"].as_array_mut().unwrap().push(duplicate);
        assert!(
            Token::parse(&token)
                .unwrap()
                .verified_subject(&serde_json::to_vec(&jwks).unwrap(), ORIGIN, NOW)
                .is_none()
        );
    }
}
