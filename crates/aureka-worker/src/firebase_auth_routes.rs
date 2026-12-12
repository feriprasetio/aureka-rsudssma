//! Read-only staff identity resolution. Not a workspace session issuer.
use crate::{
    firebase_identity::verify_active_google_account,
    native_auth::{self, AuthError},
    native_auth_routes::{connect_binding, fail, respond},
};
use serde_json::json;
use std::net::IpAddr;
use worker::{Env, Method, Request, Response, Result};

pub(crate) const PATH: &str = "/api/v1/firebase/staff-session";
const STAFF_ORIGIN: &str = "https://aureka-rsudssma.feri-prasetio.workers.dev";
const PROJECT: &str = "aureka-rsudssma";

pub(crate) async fn dispatch(req: Request, env: &Env) -> Result<Response> {
    if env
        .var("AUREKA_FIREBASE_AUTH_ENABLED")
        .ok()
        .map(|value| value.to_string())
        .as_deref()
        != Some("1")
        || !req.url().is_ok_and(|url| {
            url.origin().ascii_serialization() == STAFF_ORIGIN && url.query().is_none()
        })
    {
        return respond(json!({"error":"not_found"}), 404, false);
    }
    if req.method() != Method::Post {
        let mut response = respond(json!({"error":"method_not_allowed"}), 405, false)?;
        response.headers_mut().set("Allow", "POST")?;
        return Ok(response);
    }
    if req.headers().get("Origin")?.as_deref() != Some(STAFF_ORIGIN) {
        return respond(json!({"error":"origin_not_allowed"}), 403, false);
    }

    let result = async {
        let value = req
            .headers()
            .get("Authorization")
            .map_err(|_| AuthError::Denied)?
            .ok_or(AuthError::Denied)?;
        let (scheme, token) = value.split_once(' ').ok_or(AuthError::Denied)?;
        if !scheme.eq_ignore_ascii_case("bearer")
            || token.len() > 8192
            || token.is_empty()
            || !token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        {
            return Err(AuthError::Denied);
        }
        let ip: IpAddr = req
            .headers()
            .get("CF-Connecting-IP")
            .map_err(|_| AuthError::Unavailable)?
            .ok_or(AuthError::Unavailable)?
            .parse()
            .map_err(|_| AuthError::Unavailable)?;
        let key = match ip {
            IpAddr::V4(address) => format!("firebase:v4:{address}"),
            IpAddr::V6(address) => {
                let [a, b, c, d, ..] = address.segments();
                format!("firebase:v6:{a:x}:{b:x}:{c:x}:{d:x}")
            }
        };
        if !env
            .rate_limiter("FIREBASE_AUTH_RATE_LIMITER")
            .map_err(|_| AuthError::Unavailable)?
            .limit(key)
            .await
            .map_err(|_| AuthError::Unavailable)?
            .success
        {
            return Err(AuthError::Limited);
        }
        let api_key = env
            .secret("AUREKA_FIREBASE_WEB_API_KEY")
            .map_err(|_| AuthError::Unavailable)?
            .to_string();
        let identity = verify_active_google_account(token, PROJECT, &api_key).await?;
        let mut client = connect_binding(env, "FIREBASE_AUTH_HYPERDRIVE").await?;
        native_auth::managed_session(&mut client, &identity.issuer, &identity.subject).await
    }
    .await;
    match result {
        Ok(staff) => respond(json!({"staff":staff}), 200, false),
        Err(error) => fail(error, false),
    }
}
