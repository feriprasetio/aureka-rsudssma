use std::net::IpAddr;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

fn verified_ip(value: &str, key: &[u8], method: &str, path: &str, now: u64) -> Option<IpAddr> {
    let (payload, signature) = value.rsplit_once(';')?;
    let (timestamp, ip) = payload.split_once(';')?;
    if key.len() < 32 || now.abs_diff(timestamp.parse::<u64>().ok()?) > 30 {
        return None;
    }
    let mut mac = Hmac::<Sha256>::new_from_slice(key).ok()?;
    mac.update(format!("aureka-github-auth-v1\n{method}\n{path}\n{payload}").as_bytes());
    mac.verify_slice(&URL_SAFE_NO_PAD.decode(signature).ok()?)
        .ok()?;
    ip.parse().ok()
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn client_ip(req: &worker::Request, env: &worker::Env, path: &str) -> Option<IpAddr> {
    if let Some(value) = req.headers().get("X-Aureka-Gateway-Identity").ok()? {
        let key = env.secret("AUREKA_GATEWAY_IDENTITY_KEY").ok()?.to_string();
        return verified_ip(
            &value,
            key.as_bytes(),
            req.method().as_ref(),
            path,
            worker::Date::now().as_millis() / 1000,
        );
    }
    req.headers().get("CF-Connecting-IP").ok()??.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_fresh_identity_for_the_signed_route() {
        let key = b"synthetic-key-for-gateway-tests-only";
        let path = "/api/v1/managed/session";
        let payload = "100;192.0.2.1";
        let mut signer = Hmac::<Sha256>::new_from_slice(key).unwrap();
        signer.update(format!("aureka-github-auth-v1\nPOST\n{path}\n{payload}").as_bytes());
        let signature = URL_SAFE_NO_PAD.encode(signer.finalize().into_bytes());
        let value = format!("{payload};{signature}");
        assert_eq!(
            verified_ip(&value, key, "POST", path, 100),
            Some("192.0.2.1".parse().unwrap())
        );
        assert_eq!(verified_ip(&value, key, "POST", path, 131), None);
        assert_eq!(verified_ip(&value, key, "GET", path, 100), None);
        assert_eq!(
            verified_ip(
                &value.replace("192.0.2.1", "192.0.2.2"),
                key,
                "POST",
                path,
                100
            ),
            None
        );
    }
}
