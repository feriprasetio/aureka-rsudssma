//! Fixed route allowlist for native authentication and retired legacy endpoints.
//! Separate Hyperdrive auth connection, no automatic deployment. No raw DB errors.
use crate::native_auth::{self, AuthError};
use aureka_engine::native_session::{CHANGE_PASSWORD_PATH, LOGIN_PATH, LOGOUT_PATH, SESSION_PATH};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_postgres::{Client, NoTls, config::SslMode};
use worker::*;
pub(crate) const ORIGIN: &str = "https://aureka-rsudssma.pages.dev";
const LEGACY_LOGIN: &str = "/functions/v1/aureka-username-auth";
const RESET: &str = "/functions/v1/aureka-admin-reset-unit-password";
fn retired(path: &str) -> bool {
    matches!(
        path,
        "/functions/v1/aureka-spo-analyze"
            | "/functions/v1/aureka-secretariat-parse"
            | "/functions/v1/aureka-provision-unit-accounts"
    )
}
pub fn handles(path: &str) -> bool {
    retired(path)
        || matches!(
            path,
            LOGIN_PATH | LEGACY_LOGIN | RESET | SESSION_PATH | LOGOUT_PATH | CHANGE_PASSWORD_PATH
        )
}
pub(crate) fn respond(value: Value, status: u16, cors: bool) -> Result<Response> {
    let mut r = Response::from_json(&value)?.with_status(status);
    let h = r.headers_mut();
    h.set("Cache-Control", "no-store, max-age=0")?;
    h.set("X-Content-Type-Options", "nosniff")?;
    h.set("Vary", "Origin")?;
    if cors {
        h.set("Access-Control-Allow-Origin", ORIGIN)?;
        h.set("Access-Control-Allow-Methods", "GET, POST, OPTIONS")?;
        h.set(
            "Access-Control-Allow-Headers",
            "authorization, content-type",
        )?;
    }
    Ok(r)
}
pub(crate) fn preflight(cors: bool) -> Result<Response> {
    let mut r = Response::empty()?.with_status(204);
    let h = r.headers_mut();
    h.set("Cache-Control", "no-store, max-age=0")?;
    h.set("X-Content-Type-Options", "nosniff")?;
    h.set("Vary", "Origin")?;
    if cors {
        h.set("Access-Control-Allow-Origin", ORIGIN)?;
        h.set("Access-Control-Allow-Methods", "GET, POST, OPTIONS")?;
        h.set(
            "Access-Control-Allow-Headers",
            "authorization, content-type",
        )?;
    }
    Ok(r)
}
pub(crate) fn fail(err: AuthError, cors: bool) -> Result<Response> {
    let (status, code) = match err {
        AuthError::Invalid => (400, "invalid_request"),
        AuthError::Denied => (401, "unauthorized"),
        AuthError::Limited => (429, "rate_limited"),
        AuthError::Unavailable => (503, "unavailable"),
    };
    respond(json!({"error":code}), status, cors)
}
async fn connect(env: &Env) -> std::result::Result<Client, AuthError> {
    connect_binding(env, "AUTH_HYPERDRIVE").await
}
pub(crate) async fn connect_binding(
    env: &Env,
    binding: &str,
) -> std::result::Result<Client, AuthError> {
    let report = |stage: &str| {
        // Only fixed stage labels, never driver messages, DSNs or credentials.
        if binding == "MANAGED_AUTH_HYPERDRIVE" {
            worker::console_error!("AUREKA managed Hyperdrive {}", stage);
        }
        AuthError::Unavailable
    };
    let h = env
        .hyperdrive(binding)
        .map_err(|_| report("binding_missing"))?;
    let socket = h.connect().map_err(|_| report("socket_connect"))?;
    let mut config = h
        .connection_string()
        .parse::<tokio_postgres::Config>()
        .map_err(|_| report("configuration_invalid"))?;
    // Cloudflare Hyperdrive terminates the local PostgreSQL protocol: inbound
    // STARTTLS on a binding socket is unsupported. Hyperdrive itself requires
    // TLS to the origin. Never use this transport for a direct database socket,
    // and never retry against an origin or a different binding.
    config.ssl_mode(SslMode::Disable);
    let connect = config.connect_raw(socket, NoTls);
    let timeout = Delay::from(std::time::Duration::from_secs(8));
    futures_util::pin_mut!(connect, timeout);
    let (client, connection) = match futures_util::future::select(connect, timeout).await {
        futures_util::future::Either::Left((Ok(value), _)) => value,
        futures_util::future::Either::Left((Err(error), _)) => {
            let mut current: Option<&(dyn std::error::Error + 'static)> = Some(&error);
            let mut ssl_unavailable = false;
            while let Some(cause) = current {
                let message = cause.to_string().to_ascii_lowercase();
                ssl_unavailable |= message.contains("does not support tls")
                    || message.contains("does not support ssl")
                    || message.contains("ssl-unavailable")
                    || message.contains("tls required but not supported");
                current = cause.source();
            }
            return Err(report(if ssl_unavailable {
                "tls_not_supported"
            } else {
                "protocol_or_authentication"
            }));
        }
        futures_util::future::Either::Right(_) => return Err(report("connect_timeout")),
    };
    wasm_bindgen_futures::spawn_local(async move {
        let _ = connection.await;
    });
    Ok(client)
}
pub(crate) fn session_digest(bearer: &str) -> String {
    use sha2::{Digest, Sha256};
    use std::fmt::Write;
    let mut digest = String::with_capacity(64);
    for b in Sha256::digest(bearer.as_bytes()) {
        let _ = write!(digest, "{b:02x}");
    }
    digest
}

pub(crate) fn token(req: &Request) -> std::result::Result<String, AuthError> {
    let value = req
        .headers()
        .get("Authorization")
        .map_err(|_| AuthError::Denied)?
        .ok_or(AuthError::Denied)?;
    let (scheme, token) = value.split_once(' ').ok_or(AuthError::Denied)?;
    if !scheme.eq_ignore_ascii_case("bearer") || !native_auth::valid_token(token) {
        return Err(AuthError::Denied);
    }
    Ok(token.to_owned())
}
async fn body<T: serde::de::DeserializeOwned>(
    req: &mut Request,
) -> std::result::Result<T, AuthError> {
    read_json_body(req, 4096, false).await
}

pub(crate) async fn bounded_body<T: serde::de::DeserializeOwned>(
    req: &mut Request,
    max: usize,
) -> std::result::Result<T, AuthError> {
    read_json_body(req, max, true).await
}

// Service-binding/browser requests may omit Content-Length; the stream cap
// and exact JSON/content-encoding validation remain in force.
pub(crate) async fn bounded_staff_body<T: serde::de::DeserializeOwned>(
    req: &mut Request,
    max: usize,
) -> std::result::Result<T, AuthError> {
    read_json_body(req, max, false).await
}

async fn read_json_body<T: serde::de::DeserializeOwned>(
    req: &mut Request,
    max: usize,
    require_length: bool,
) -> std::result::Result<T, AuthError> {
    // Auth accepts bounded browser streams even when transport omits length.
    // For other callers, preserve their explicit length requirement.
    let len = req
        .headers()
        .get("Content-Length")
        .map_err(|_| AuthError::Invalid)?;
    if require_length && len.is_none() {
        return Err(AuthError::Invalid);
    }
    let mut body =
        crate::request_body::JsonBody::new(len.as_deref(), max).map_err(|_| AuthError::Invalid)?;
    let ct = req
        .headers()
        .get("Content-Type")
        .map_err(|_| AuthError::Invalid)?
        .unwrap_or_default();
    if ct.split(';').next() != Some("application/json") {
        return Err(AuthError::Invalid);
    }
    if req
        .headers()
        .get("Content-Encoding")
        .map_err(|_| AuthError::Invalid)?
        .is_some_and(|v| v != "identity")
    {
        return Err(AuthError::Invalid);
    }
    let stream = req.stream().map_err(|_| AuthError::Invalid)?;
    use futures_util::StreamExt;
    futures_util::pin_mut!(stream);
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| AuthError::Invalid)?;
        body.push(&chunk).map_err(|_| AuthError::Invalid)?;
    }
    body.finish().map_err(|_| AuthError::Invalid)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyLogin {
    action: String,
    username: String,
    #[serde(default)]
    password: String,
}
pub async fn dispatch(mut req: Request, env: &Env) -> Result<Response> {
    let path = req.path();
    let origin = req.headers().get("Origin")?;
    let cors = origin.as_deref() == Some(ORIGIN);
    if origin.is_some() && !cors {
        return respond(json!({"error":"origin_not_allowed"}), 403, false);
    }
    if req.method() == Method::Options {
        let mut r = respond(json!({}), 200, cors)?;
        r.headers_mut().set("Access-Control-Max-Age", "600")?;
        return Ok(r);
    }
    if retired(&path) {
        if path != "/functions/v1/aureka-provision-unit-accounts" && req.method() != Method::Post {
            return respond(json!({"error":"method_not_allowed"}), 405, cors);
        }
        let code = if path.ends_with("aureka-provision-unit-accounts") {
            "UNIT_ACCOUNT_PROVISIONING_DISABLED"
        } else {
            "ENDPOINT_RETIRED_ZERO_FILE"
        };
        return respond(
            json!({"error":code,"code":code,"storage_policy":"data-only"}),
            410,
            cors,
        );
    }
    if (path == SESSION_PATH && req.method() != Method::Get)
        || (path != SESSION_PATH && req.method() != Method::Post)
    {
        return respond(json!({"error":"method_not_allowed"}), 405, cors);
    }
    // Explicit release gate; secrets and actual bindings are provisioned only
    // after session, RLS and route compatibility verification.
    if env
        .var("AUREKA_NATIVE_AUTH_ENABLED")
        .map(|x| x.to_string())
        .ok()
        .as_deref()
        != Some("1")
    {
        return fail(AuthError::Unavailable, cors);
    }
    let result: std::result::Result<Value, AuthError> = async {
        if path == LOGIN_PATH || path == LEGACY_LOGIN {
            let credentials = if path == LEGACY_LOGIN {
                let p: LegacyLogin = body(&mut req).await?;
                // Recovery and resend are deliberately unavailable until the
                // verified email token/delivery workflow has been ported.
                if p.action != "login" {
                    return Err(if matches!(p.action.as_str(), "recover" | "resend") {
                        AuthError::Unavailable
                    } else {
                        AuthError::Invalid
                    });
                }
                native_auth::Credentials {
                    username: p.username,
                    password: p.password,
                }
            } else {
                body(&mut req).await?
            };
            let mut client = connect(env).await?;
            let output = native_auth::login(&mut client, credentials).await?;
            return serde_json::to_value(output).map_err(|_| AuthError::Unavailable);
        }
        let token = token(&req)?;
        let mut client = connect(env).await?;
        match path.as_str() {
            SESSION_PATH => serde_json::to_value(native_auth::session(&client, &token).await?)
                .map_err(|_| AuthError::Unavailable),
            LOGOUT_PATH => {
                native_auth::logout(&client, &token).await?;
                Ok(json!({"signed_out":true}))
            }
            CHANGE_PASSWORD_PATH => {
                let input = body(&mut req).await?;
                native_auth::change_password(&mut client, &token, input).await?;
                Ok(json!({"changed":true,"reauthenticate":true}))
            }
            RESET => {
                let input = body(&mut req).await?;
                let username = native_auth::reset_password(&mut client, &token, input).await?;
                Ok(json!({"success":true,"username":username,"must_change_password":true}))
            }
            _ => Err(AuthError::Invalid),
        }
    }
    .await;
    match result {
        Ok(v) => respond(v, 200, cors),
        Err(e) => fail(e, cors),
    }
}
