//! Short, opaque, revocable sessions for the isolated staff origin.
use crate::native_auth::AuthError;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use tokio_postgres::{Client, Transaction};
use worker::{
    Request,
    js_sys::{Function, Reflect, Uint8Array},
    wasm_bindgen::{JsCast, JsValue},
};

pub(crate) const COOKIE_NAME: &str = "__Host-aureka-staff";
pub(crate) const MAX_AGE: u64 = 600;
type AuthResult<T> = std::result::Result<T, AuthError>;

pub(crate) fn generate_token() -> AuthResult<String> {
    let crypto = Reflect::get(&worker::js_sys::global(), &JsValue::from_str("crypto"))
        .map_err(|_| AuthError::Unavailable)?;
    let random = Reflect::get(&crypto, &JsValue::from_str("getRandomValues"))
        .map_err(|_| AuthError::Unavailable)?
        .dyn_into::<Function>()
        .map_err(|_| AuthError::Unavailable)?;
    let bytes = Uint8Array::new_with_length(32);
    random
        .call1(&crypto, bytes.as_ref())
        .map_err(|_| AuthError::Unavailable)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes.to_vec()))
}

fn digest(token: &str) -> AuthResult<String> {
    if token.len() != 43
        || URL_SAFE_NO_PAD
            .decode(token)
            .ok()
            .is_none_or(|v| v.len() != 32)
    {
        return Err(AuthError::Denied);
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for byte in Sha256::digest(token.as_bytes()) {
        out.push(char::from(HEX[usize::from(byte >> 4)]));
        out.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    Ok(out)
}

pub(crate) fn cookie(token: &str, max_age: u64) -> String {
    format!("{COOKIE_NAME}={token}; Max-Age={max_age}; Path=/; Secure; HttpOnly; SameSite=Strict")
}

pub(crate) fn token_from_cookie(req: &Request) -> AuthResult<String> {
    let raw = req
        .headers()
        .get("Cookie")
        .map_err(|_| AuthError::Denied)?
        .ok_or(AuthError::Denied)?;
    if raw.len() > 8192 {
        return Err(AuthError::Denied);
    }
    let mut tokens = raw.split(';').filter_map(|field| {
        let (name, value) = field.trim().split_once('=')?;
        (name == COOKIE_NAME).then_some(value)
    });
    let token = tokens.next().ok_or(AuthError::Denied)?;
    if tokens.next().is_some() {
        return Err(AuthError::Denied);
    }
    digest(token)?;
    Ok(token.to_owned())
}

async fn begin<'a>(client: &'a mut Client, digest: &str) -> AuthResult<Transaction<'a>> {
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
                     WHERE n.nspname='aureka_auth' AND c.relname='firebase_workspace_sessions'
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
        "SELECT set_config('app.firebase_session_digest',$1,true)",
        &[&digest],
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    Ok(tx)
}

pub(crate) async fn issue(
    client: &mut Client,
    token: &str,
    issuer: &str,
    subject: &str,
    max_age: u64,
) -> AuthResult<()> {
    if !(1..=MAX_AGE).contains(&max_age) {
        return Err(AuthError::Denied);
    }
    let digest = digest(token)?;
    let tx = begin(client, &digest).await?;
    tx.query_one(
        "SELECT set_config('app.managed_issuer',$1,true),set_config('app.managed_subject',$2,true)",
        &[&issuer, &subject],
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let seconds = i32::try_from(max_age).map_err(|_| AuthError::Unavailable)?;
    let inserted = tx
        .execute(
            "INSERT INTO aureka_auth.firebase_workspace_sessions(digest,issuer,subject,expires_at)
         VALUES ($1,$2,$3,statement_timestamp()+$4::int*interval '1 second')",
            &[&digest, &issuer, &subject, &seconds],
        )
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if inserted != 1 {
        return Err(AuthError::Unavailable);
    }
    tx.commit().await.map_err(|_| AuthError::Unavailable)
}

pub(crate) async fn lookup(client: &mut Client, token: &str) -> AuthResult<(String, String)> {
    let digest = digest(token)?;
    let tx = begin(client, &digest).await?;
    let row = tx
        .query_opt(
            "SELECT issuer,subject FROM aureka_auth.firebase_workspace_sessions
         WHERE digest=$1 AND revoked_at IS NULL AND expires_at>statement_timestamp()",
            &[&digest],
        )
        .await
        .map_err(|_| AuthError::Unavailable)?
        .ok_or(AuthError::Denied)?;
    let issuer = row.try_get(0).map_err(|_| AuthError::Unavailable)?;
    let subject = row.try_get(1).map_err(|_| AuthError::Unavailable)?;
    tx.rollback().await.map_err(|_| AuthError::Unavailable)?;
    Ok((issuer, subject))
}

pub(crate) async fn revoke(client: &mut Client, token: &str) -> AuthResult<()> {
    let digest = digest(token)?;
    let tx = begin(client, &digest).await?;
    tx.execute(
        "UPDATE aureka_auth.firebase_workspace_sessions SET revoked_at=statement_timestamp()
         WHERE digest=$1 AND revoked_at IS NULL",
        &[&digest],
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)
}
