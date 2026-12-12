//! Firebase ID-token boundary for the Rust Worker. This module only
//! verifies identity; it does not provision roles or assert revocation.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;

#[derive(Deserialize)]
struct Header {
    alg: String,
    kid: String,
    #[serde(flatten)]
    rest: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct Claims {
    iss: String,
    aud: String,
    sub: String,
    exp: u64,
    iat: u64,
    auth_time: u64,
    email_verified: bool,
    nbf: Option<u64>,
    firebase: Provider,
}

#[derive(Deserialize)]
struct Provider {
    sign_in_provider: String,
    tenant: Option<String>,
}

#[derive(Deserialize)]
struct Keys {
    keys: Vec<Key>,
}

#[derive(Deserialize)]
struct Key {
    kid: String,
    kty: String,
    n: Option<String>,
    e: Option<String>,
    alg: Option<String>,
    #[serde(rename = "use")]
    usage: Option<String>,
}

pub(crate) struct FirebaseIdentity {
    pub issuer: String,
    pub subject: String,
    pub auth_time: u64,
    pub expires_at: u64,
}

fn shape(s: &str, max: usize) -> bool {
    (1..=max).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

/// Supply only fresh keys obtained from Google's fixed trusted Secure Token
/// endpoint by the server. Never use keys or endpoints nominated by a request.
/// The pre-approved mapping must be (issuer, subject), never by email.
pub(crate) async fn verify(
    raw: &str,
    project_id: &str,
    trusted_keys: &[u8],
    now: u64,
) -> Option<FirebaseIdentity> {
    if raw.len() > 8192
        || trusted_keys.len() > 32768
        || project_id.len() < 6
        || !shape(project_id, 30)
        || now == 0
    {
        return None;
    }
    let (message, sig) = raw.rsplit_once('.')?;
    let (header, payload) = message.split_once('.')?;
    let header: Header = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(header).ok()?).ok()?;
    if header.alg != "RS256"
        || !shape(&header.kid, 128)
        || ["crit", "b64", "jwk", "jku", "x5u", "x5c"]
            .iter()
            .any(|field| header.rest.contains_key(*field))
    {
        return None;
    }
    let claims: Claims = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).ok()?).ok()?;
    if claims.iss != format!("https://securetoken.google.com/{project_id}")
        || claims.aud != project_id
        || !claims.email_verified
        || !shape(&claims.sub, 128)
        || claims.exp <= now
        || claims.iat == 0
        || claims.iat > now
        || claims
            .exp
            .checked_sub(claims.iat)
            .is_none_or(|v| v == 0 || v > 3600)
        || claims.auth_time == 0
        || claims.auth_time > claims.iat
        || claims.nbf.is_some_and(|nbf| nbf == 0 || nbf > now)
        || claims.firebase.tenant.is_some()
        || !matches!(
            claims.firebase.sign_in_provider.as_str(),
            "password" | "google.com"
        )
    {
        return None;
    }
    let keys: Keys = serde_json::from_slice(trusted_keys).ok()?;
    if keys.keys.len() > 20 {
        return None;
    }
    let mut matches = keys.keys.into_iter().filter(|k| k.kid == header.kid);
    let key = matches.next()?;
    if matches.next().is_some()
        || key.kty != "RSA"
        || key.e.as_deref() != Some("AQAB")
        || key.alg.as_deref().is_some_and(|v| v != "RS256")
        || key.usage.as_deref().is_some_and(|v| v != "sig")
    {
        return None;
    }
    let n = key.n?;
    let modulus = URL_SAFE_NO_PAD.decode(&n).ok()?;
    let sig = URL_SAFE_NO_PAD.decode(sig).ok()?;
    if !(256..=512).contains(&modulus.len())
        || (modulus[0] & 128) == 0
        || sig.len() != modulus.len()
    {
        return None;
    }
    if !web_verify(&n, &sig, message.as_bytes()).await? {
        return None;
    }
    Some(FirebaseIdentity {
        issuer: claims.iss,
        subject: claims.sub,
        auth_time: claims.auth_time,
        expires_at: claims.exp,
    })
}

async fn web_verify(n: &str, sig: &[u8], message: &[u8]) -> Option<bool> {
    use worker::{
        js_sys::{Array, Function, JSON, Promise, Reflect, Uint8Array},
        wasm_bindgen::{JsCast, JsValue},
        wasm_bindgen_futures::JsFuture,
    };

    let get = |obj: &JsValue, name: &str| Reflect::get(obj, &JsValue::from_str(name)).ok();
    let crypt = get(&worker::js_sys::global(), "crypto")?;
    let subtle = get(&crypt, "subtle")?;
    let import: Function = get(&subtle, "importKey")?.dyn_into().ok()?;
    let jwk = JSON::parse(&serde_json::json!({"kty":"RSA","n":n,"e":"AQAB"}).to_string()).ok()?;
    const ALGORITHM: &str = "RSASSA-PKCS1-v1_5";
    let algorithm = JSON::parse(r#"{"name":"RSASSA-PKCS1-v1_5","hash":"SHA-256"}"#).ok()?;
    let usage = Array::of1(&JsValue::from_str("verify"));
    let promise: Promise = import
        .call5(
            &subtle,
            &JsValue::from_str("jwk"),
            &jwk,
            &algorithm,
            &JsValue::FALSE,
            &usage,
        )
        .ok()?
        .dyn_into()
        .ok()?;
    let key = JsFuture::from(promise).await.ok()?;
    let verify: Function = get(&subtle, "verify")?.dyn_into().ok()?;
    let promise: Promise = verify
        .call4(
            &subtle,
            &JsValue::from_str(ALGORITHM),
            &key,
            &Uint8Array::from(sig),
            &Uint8Array::from(message),
        )
        .ok()?
        .dyn_into()
        .ok()?;
    JsFuture::from(promise).await.ok()?.as_bool()
}

/// Fetch the Secure Token Service public key set directly from Google.
/// A failed or oversized response cannot produce an authenticated identity.
pub(crate) async fn verify_google(
    raw: &str,
    project_id: &str,
) -> Result<Option<FirebaseIdentity>, crate::native_auth::AuthError> {
    use crate::native_auth::AuthError;
    use futures_util::{StreamExt, future};
    use worker::{AbortController, Date, Delay, Fetch, Request, RequestInit, RequestRedirect};

    const GOOGLE_KEYS_URL: &str =
        "https://www.googleapis.com/service_accounts/v1/jwk/securetoken@system.gserviceaccount.com";
    const MAX_KEYS: usize = 32 * 1024;
    if raw.len() > 8192 {
        return Ok(None);
    }

    let mut opts = RequestInit::new();
    opts.with_redirect(RequestRedirect::Error);
    let request =
        Request::new_with_init(GOOGLE_KEYS_URL, &opts).map_err(|_| AuthError::Unavailable)?;
    let controller = AbortController::default();
    let signal = controller.signal();
    let fetch = async {
        let mut response = Fetch::Request(request)
            .send_with_signal(&signal)
            .await
            .map_err(|_| AuthError::Unavailable)?;
        if response.status_code() != 200 {
            return Err(AuthError::Unavailable);
        }
        let stream = response.stream().map_err(|_| AuthError::Unavailable)?;
        futures_util::pin_mut!(stream);
        let mut keys = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|_| AuthError::Unavailable)?;
            if chunk.len() > MAX_KEYS - keys.len() {
                return Err(AuthError::Unavailable);
            }
            keys.extend_from_slice(&chunk);
        }
        Ok(keys)
    };
    let timeout = Delay::from(std::time::Duration::from_secs(5));
    futures_util::pin_mut!(fetch, timeout);
    let keys = match future::select(fetch, timeout).await {
        future::Either::Left((result, _)) => result?,
        future::Either::Right(_) => {
            controller.abort();
            return Err(AuthError::Unavailable);
        }
    };
    Ok(verify(raw, project_id, &keys, Date::now().as_millis() / 1000).await)
}

#[derive(Deserialize)]
struct Lookup {
    users: Vec<LiveAccount>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LiveAccount {
    local_id: String,
    email_verified: bool,
    valid_since: String,
    #[serde(default)]
    disabled: bool,
}

/// Signatures alone do not prove that a Firebase account is still active.
/// Call with a deployment-configured Firebase Web API key, never caller input.
/// The bearer is sent only to Google's fixed account-lookup endpoint; never
/// expose it, the API key, or lookup response in diagnostics. Authorization
/// still requires a separate active Neon mapping for this issuer and subject.
pub(crate) async fn verify_active_google_account(
    raw: &str,
    project_id: &str,
    web_api_key: &str,
) -> Result<FirebaseIdentity, crate::native_auth::AuthError> {
    use crate::native_auth::AuthError;
    use futures_util::{StreamExt, future};
    use worker::{
        AbortController, Date, Delay, Fetch, Headers, Method, Request, RequestInit, RequestRedirect,
    };

    if !shape(web_api_key, 128) {
        return Err(AuthError::Unavailable);
    }
    let identity = verify_google(raw, project_id)
        .await?
        .ok_or(AuthError::Denied)?;
    let headers = Headers::new();
    headers
        .set("Content-Type", "application/json")
        .map_err(|_| AuthError::Unavailable)?;
    let mut opts = RequestInit::new();
    opts.with_method(Method::Post)
        .with_headers(headers)
        .with_redirect(RequestRedirect::Error)
        .with_body(Some(serde_json::json!({"idToken": raw}).to_string().into()));
    let request = Request::new_with_init(
        &format!("https://identitytoolkit.googleapis.com/v1/accounts:lookup?key={web_api_key}"),
        &opts,
    )
    .map_err(|_| AuthError::Unavailable)?;
    let controller = AbortController::default();
    let signal = controller.signal();
    let fetch = async {
        let mut response = Fetch::Request(request)
            .send_with_signal(&signal)
            .await
            .map_err(|_| AuthError::Unavailable)?;
        match response.status_code() {
            200 => (),
            400 | 401 | 403 => return Err(AuthError::Denied),
            _ => return Err(AuthError::Unavailable),
        }
        let stream = response.stream().map_err(|_| AuthError::Unavailable)?;
        futures_util::pin_mut!(stream);
        let mut body = crate::request_body::JsonBody::new(None, 32 * 1024)
            .map_err(|_| AuthError::Unavailable)?;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|_| AuthError::Unavailable)?;
            body.push(&chunk).map_err(|_| AuthError::Unavailable)?;
        }
        body.finish::<Lookup>().map_err(|_| AuthError::Unavailable)
    };
    let timeout = Delay::from(std::time::Duration::from_secs(5));
    futures_util::pin_mut!(fetch, timeout);
    let Lookup { users } = match future::select(fetch, timeout).await {
        future::Either::Left((result, _)) => result?,
        future::Either::Right(_) => {
            controller.abort();
            return Err(AuthError::Unavailable);
        }
    };
    let [user] = users.as_slice() else {
        return Err(AuthError::Denied);
    };
    let revoked_before: u64 = user
        .valid_since
        .parse()
        .map_err(|_| AuthError::Unavailable)?;
    if user.disabled
        || !user.email_verified
        || user.local_id != identity.subject
        || identity.auth_time < revoked_before
        || identity.expires_at <= Date::now().as_millis() / 1000
    {
        return Err(AuthError::Denied);
    }
    Ok(identity)
}
