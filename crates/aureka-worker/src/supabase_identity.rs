//! Supabase password identity bridge. No provider tokens leave the Worker.
use crate::{native_auth::AuthError, request_body::JsonBody};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use futures_util::{StreamExt, future};
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{
    AbortController, Date, Delay, Fetch, Headers, Method, Request, RequestInit, RequestRedirect,
};

pub(crate) const ISSUER: &str = "https://cgiznqvgrwpgmxqrmlga.supabase.co/auth/v1";
type AuthResult<T> = Result<T, AuthError>;
const LOCAL_LOGOUT: &str = "/logout?scope=local";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Credentials {
    pub(crate) email: String,
    pub(crate) password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EmailAddress {
    email: String,
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
}

#[derive(Deserialize)]
struct Claims {
    iss: String,
    sub: String,
    aud: String,
    role: String,
    exp: u64,
    #[serde(default)]
    is_anonymous: bool,
}

#[derive(Deserialize)]
struct User {
    id: String,
    role: String,
    email_confirmed_at: Option<String>,
    #[serde(default)]
    is_anonymous: bool,
}

pub(crate) struct Identity {
    pub issuer: String,
    pub subject: String,
    pub expires_at: u64,
}

fn subject_valid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
        && s != "00000000-0000-0000-0000-000000000000"
}

fn credentials(c: &Credentials, signup: bool) -> AuthResult<()> {
    if c.email.trim().is_empty()
        || c.email.trim().len() > 254
        || !c.email.contains('@')
        || c.password.is_empty()
        || c.password.len() > 4096
        || c.password.contains('\0')
        || (signup && c.password.chars().count() < 12)
    {
        return Err(AuthError::Invalid);
    }
    Ok(())
}

fn request_method(endpoint: &str, has_body: bool) -> Method {
    if endpoint == "/user" && has_body {
        Method::Put
    } else if endpoint == LOCAL_LOGOUT || has_body {
        Method::Post
    } else {
        Method::Get
    }
}

async fn request<T: serde::de::DeserializeOwned>(
    endpoint: &'static str,
    key: &str,
    body: Option<Value>,
    token: Option<&str>,
) -> AuthResult<T> {
    if !key.starts_with("sb_publishable_")
        || key.len() > 128
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(AuthError::Unavailable);
    }
    let headers = Headers::new();
    headers
        .set("apikey", key)
        .map_err(|_| AuthError::Unavailable)?;
    headers
        .set("Content-Type", "application/json")
        .map_err(|_| AuthError::Unavailable)?;
    headers
        .set("Cache-Control", "no-store")
        .map_err(|_| AuthError::Unavailable)?;
    if let Some(token) = token {
        headers
            .set("Authorization", &format!("Bearer {token}"))
            .map_err(|_| AuthError::Denied)?;
    }
    let mut init = RequestInit::new();
    init.with_method(request_method(endpoint, body.is_some()))
        .with_headers(headers)
        .with_redirect(RequestRedirect::Error);
    if let Some(body) = body {
        init.with_body(Some(body.to_string().into()));
    }
    let req = Request::new_with_init(&format!("{ISSUER}{endpoint}"), &init)
        .map_err(|_| AuthError::Unavailable)?;
    let controller = AbortController::default();
    let signal = controller.signal();
    let fetch = async {
        let mut res = Fetch::Request(req)
            .send_with_signal(&signal)
            .await
            .map_err(|_| AuthError::Unavailable)?;
        match res.status_code() {
            200..=299 => (),
            400 | 401 | 403 | 422 => return Err(AuthError::Denied),
            429 => return Err(AuthError::Limited),
            _ => return Err(AuthError::Unavailable),
        }
        // GoTrue local sign-out returns 204 without a JSON body.
        if endpoint == LOCAL_LOGOUT {
            if res.status_code() != 204 {
                return Err(AuthError::Unavailable);
            }
            return serde_json::from_value(Value::Null).map_err(|_| AuthError::Unavailable);
        }
        let stream = res.stream().map_err(|_| AuthError::Unavailable)?;
        futures_util::pin_mut!(stream);
        let mut body = JsonBody::new(None, 32 * 1024).map_err(|_| AuthError::Unavailable)?;
        while let Some(chunk) = stream.next().await {
            body.push(&chunk.map_err(|_| AuthError::Unavailable)?)
                .map_err(|_| AuthError::Unavailable)?;
        }
        body.finish::<T>().map_err(|_| AuthError::Unavailable)
    };
    let timeout = Delay::from(std::time::Duration::from_secs(8));
    futures_util::pin_mut!(fetch, timeout);
    match future::select(fetch, timeout).await {
        future::Either::Left((result, _)) => result,
        future::Either::Right(_) => {
            controller.abort();
            Err(AuthError::Unavailable)
        }
    }
}

fn claims(raw: &str, now: u64) -> AuthResult<Claims> {
    if raw.len() > 8192 || raw.split('.').count() != 3 {
        return Err(AuthError::Denied);
    }
    let payload = raw.split('.').nth(1).ok_or(AuthError::Denied)?;
    let decoded = URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|_| AuthError::Denied)?;
    let c: Claims = serde_json::from_slice(&decoded).map_err(|_| AuthError::Denied)?;
    if c.iss != ISSUER
        || c.aud != "authenticated"
        || c.role != "authenticated"
        || c.is_anonymous
        || !subject_valid(&c.sub)
        || c.exp <= now
    {
        return Err(AuthError::Denied);
    }
    Ok(c)
}

/// Claims are never trusted alone: the fixed project's Auth server must
/// authenticate the exact token and return the same verified user.
pub(crate) async fn exchange(p: Credentials, key: &str) -> AuthResult<Identity> {
    credentials(&p, false)?;
    let token: Token = request(
        "/token?grant_type=password",
        key,
        Some(json!({"email":p.email.trim(),"password":p.password})),
        None,
    )
    .await?;
    let verified = verify_login(&token, key).await;
    // This bridge does not retain or refresh the provider session. Revoke only
    // that session before issuing the independent bounded application session.
    // Never use global logout here: other devices must remain unaffected.
    let cleanup: AuthResult<Value> =
        request(LOCAL_LOGOUT, key, None, Some(&token.access_token)).await;
    let identity = verified?;
    cleanup?;
    Ok(identity)
}

async fn verify_login(token: &Token, key: &str) -> AuthResult<Identity> {
    let now = Date::now().as_millis() / 1000;
    let c = claims(&token.access_token, now)?;
    let user: User = request("/user", key, None, Some(&token.access_token)).await?;
    if user.id != c.sub
        || user.role != "authenticated"
        || user.is_anonymous
        || user
            .email_confirmed_at
            .as_ref()
            .is_none_or(|s| s.is_empty())
        || c.exp <= Date::now().as_millis() / 1000
    {
        return Err(AuthError::Denied);
    }
    Ok(Identity {
        issuer: c.iss,
        subject: c.sub,
        expires_at: c.exp,
    })
}

/// Username aliases are explicitly provisioned by an operator from the verified
/// provider account; no email equality or username lookup grants access.
pub(crate) async fn resolve_username(
    client: &mut tokio_postgres::Client,
    raw: &str,
) -> AuthResult<(String, String)> {
    let username = raw.trim().to_ascii_lowercase();
    if !(3..=30).contains(&username.len())
        || !username.as_bytes()[0].is_ascii_alphanumeric()
        || !username
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    {
        return Err(AuthError::Invalid);
    }
    let tx = client
        .transaction()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let safe = tx
        .query_one(
            "SELECT current_user='aureka_managed_auth_runtime'
         AND NOT r.rolsuper AND NOT r.rolbypassrls AND NOT r.rolcreaterole
         AND NOT r.rolcreatedb AND NOT r.rolreplication
         AND EXISTS (SELECT 1 FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace
             WHERE n.nspname='aureka_auth' AND c.relname='supabase_login_aliases'
             AND c.relrowsecurity AND c.relforcerowsecurity
             AND NOT pg_has_role(current_user,c.relowner,'MEMBER'))
         FROM pg_roles r WHERE r.rolname=current_user",
            &[],
        )
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if safe.try_get::<_, bool>(0).ok() != Some(true) {
        return Err(AuthError::Unavailable);
    }
    tx.query_one(
        "SELECT set_config('app.supabase_login_username',$1,true)",
        &[&username],
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let row = tx
        .query_opt(
            "SELECT email,subject FROM aureka_auth.supabase_login_aliases
             WHERE username=$1 AND issuer=$2 AND disabled_at IS NULL",
            &[&username, &ISSUER],
        )
        .await
        .map_err(|_| AuthError::Unavailable)?
        .ok_or(AuthError::Denied)?;
    let email: String = row.try_get(0).map_err(|_| AuthError::Unavailable)?;
    let subject: String = row.try_get(1).map_err(|_| AuthError::Unavailable)?;
    tx.rollback().await.map_err(|_| AuthError::Unavailable)?;
    if !subject_valid(&subject) {
        return Err(AuthError::Denied);
    }
    Ok((email, subject))
}

/// Signup and resend never create a Neon profile, role or application session.
pub(crate) async fn register(p: Credentials, key: &str) -> AuthResult<()> {
    credentials(&p, true)?;
    let _: Value = request(
        "/signup",
        key,
        Some(json!({"email":p.email.trim(),"password":p.password})),
        None,
    )
    .await?;
    Ok(())
}

pub(crate) async fn resend(p: EmailAddress, key: &str) -> AuthResult<()> {
    if p.email.trim().is_empty() || p.email.trim().len() > 254 || !p.email.contains('@') {
        return Err(AuthError::Invalid);
    }
    let _: Value = request(
        "/resend",
        key,
        Some(json!({"type":"signup","email":p.email.trim()})),
        None,
    )
    .await?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecoveryPayload {
    token_hash: String,
    password: String,
}

pub(crate) struct RecoveryExchange {
    pub identity: Identity,
    token: String,
    password: String,
}

pub(crate) async fn recover(p: EmailAddress, key: &str) -> AuthResult<()> {
    if p.email.trim().is_empty() || p.email.trim().len() > 254 || !p.email.contains('@') {
        return Err(AuthError::Invalid);
    }
    // Do not disclose whether the address has an account.
    match request::<Value>("/recover", key, Some(json!({"email":p.email.trim()})), None).await {
        Ok(_) | Err(AuthError::Denied) => Ok(()),
        Err(e) => Err(e),
    }
}

pub(crate) async fn verify_recovery(p: RecoveryPayload, key: &str) -> AuthResult<RecoveryExchange> {
    if !(32..=128).contains(&p.token_hash.len())
        || !p
            .token_hash
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        || !(12..=128).contains(&p.password.chars().count())
        || p.password.contains('\0')
    {
        return Err(AuthError::Invalid);
    }
    let token: Token = request(
        "/verify",
        key,
        Some(json!({"token_hash":p.token_hash,"type":"recovery"})),
        None,
    )
    .await?;
    let now = Date::now().as_millis() / 1000;
    let c = claims(&token.access_token, now)?;
    let user: User = request("/user", key, None, Some(&token.access_token)).await?;
    if user.id != c.sub
        || user.role != "authenticated"
        || user.is_anonymous
        || user
            .email_confirmed_at
            .as_ref()
            .is_none_or(|s| s.is_empty())
        || c.exp <= Date::now().as_millis() / 1000
    {
        return Err(AuthError::Denied);
    }
    Ok(RecoveryExchange {
        identity: Identity {
            issuer: c.iss,
            subject: c.sub,
            expires_at: c.exp,
        },
        token: token.access_token,
        password: p.password,
    })
}

impl RecoveryExchange {
    pub(crate) async fn update(self, key: &str) -> AuthResult<()> {
        let user: User = request(
            "/user",
            key,
            Some(json!({"password":self.password})),
            Some(&self.token),
        )
        .await?;
        if user.id != self.identity.subject {
            return Err(AuthError::Denied);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn token(issuer: &str, role: &str, expiry: u64) -> String {
        let payload = json!({"iss":issuer,"sub":"01234567-89ab-cdef-0123-456789abcdef",
            "aud":"authenticated","role":role,"exp":expiry});
        format!("a.{}.b", URL_SAFE_NO_PAD.encode(payload.to_string()))
    }
    #[test]
    fn local_logout_uses_post_without_a_request_body() {
        assert!(matches!(request_method(LOCAL_LOGOUT, false), Method::Post));
        assert_eq!(LOCAL_LOGOUT, "/logout?scope=local");
        assert!(matches!(request_method("/user", false), Method::Get));
        assert!(matches!(request_method("/user", true), Method::Put));
        assert!(matches!(request_method("/recover", true), Method::Post));
    }

    #[test]
    fn rejects_wrong_project_role_and_expiry() {
        assert!(claims(&token(ISSUER, "authenticated", 101), 100).is_ok());
        assert!(
            claims(
                &token("https://wrong.example/auth/v1", "authenticated", 101),
                100
            )
            .is_err()
        );
        assert!(claims(&token(ISSUER, "service_role", 101), 100).is_err());
        assert!(claims(&token(ISSUER, "authenticated", 100), 100).is_err());
        assert!(claims("invalid", 100).is_err());
    }
}
