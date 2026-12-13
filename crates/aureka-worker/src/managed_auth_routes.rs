//! Feature-gated session readback for Neon identities linked by an operator.
use crate::{
    native_auth::{self, AuthError},
    native_auth_routes::{ORIGIN, connect_binding, fail, respond},
    neon_token::Token,
};
use aureka_engine::native_session::{
    MANAGED_ACTIVE_PATH, MANAGED_LOGOUT_PATH, MANAGED_SESSION_PATH,
};
use futures_util::StreamExt;
use serde_json::json;
use std::net::IpAddr;
use worker::*;

pub(crate) fn handles(path: &str) -> bool {
    matches!(
        path,
        MANAGED_SESSION_PATH | MANAGED_ACTIVE_PATH | MANAGED_LOGOUT_PATH
    )
}

async fn jwks(base: &str) -> std::result::Result<Vec<u8>, AuthError> {
    let mut init = RequestInit::new();
    init.with_redirect(RequestRedirect::Error);
    let request = Request::new_with_init(&format!("{base}/.well-known/jwks.json"), &init)
        .map_err(|_| AuthError::Unavailable)?;
    let controller = AbortController::default();
    let signal = controller.signal();
    let timeout = Delay::from(std::time::Duration::from_secs(5));
    let fetch = async {
        let mut response = Fetch::Request(request)
            .send_with_signal(&signal)
            .await
            .map_err(|_| AuthError::Unavailable)?;
        if response.status_code() != 200 {
            return Err(AuthError::Unavailable);
        }
        let mut bytes = Vec::new();
        let stream = response.stream().map_err(|_| AuthError::Unavailable)?;
        futures_util::pin_mut!(stream);
        while let Some(part) = stream.next().await {
            let part = part.map_err(|_| AuthError::Unavailable)?;
            if part.len() > 32768 - bytes.len() {
                return Err(AuthError::Unavailable);
            }
            bytes.extend_from_slice(&part);
        }
        Ok(bytes)
    };
    futures_util::pin_mut!(fetch, timeout);
    match futures_util::future::select(fetch, timeout).await {
        futures_util::future::Either::Left((result, _)) => result,
        futures_util::future::Either::Right(_) => {
            controller.abort();
            Err(AuthError::Unavailable)
        }
    }
}

pub(crate) async fn dispatch(req: Request, env: &Env) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let cors = origin.as_deref() == Some(ORIGIN);
    if origin.is_some() && !cors {
        return respond(json!({"error":"origin_not_allowed"}), 403, false);
    }
    if req.method() == Method::Options {
        return respond(json!({}), 200, cors);
    }
    let path = req.path();
    let method = req.method();
    if !matches!(
        (path.as_str(), &method),
        (MANAGED_SESSION_PATH, Method::Get | Method::Post)
            | (MANAGED_ACTIVE_PATH, Method::Get)
            | (MANAGED_LOGOUT_PATH, Method::Post)
    ) {
        return respond(json!({"error":"method_not_allowed"}), 405, cors);
    }
    if method == Method::Post && !cors {
        return respond(json!({"error":"origin_not_allowed"}), 403, false);
    }
    let mut phase = "configuration";
    let result = async {
        if env
            .var("AUREKA_MANAGED_AUTH_ENABLED")
            .ok()
            .map(|v| v.to_string())
            .as_deref()
            != Some("1")
        {
            return Err(AuthError::Unavailable);
        }
        let binding = if env.hyperdrive("MANAGED_AUTH_HYPERDRIVE").is_ok() {
            "MANAGED_AUTH_HYPERDRIVE"
        } else {
            "FIREBASE_AUTH_HYPERDRIVE"
        };
        phase = "rate_limit";
        let ip: IpAddr = req
            .headers()
            .get("CF-Connecting-IP")
            .map_err(|_| AuthError::Unavailable)?
            .ok_or(AuthError::Unavailable)?
            .parse()
            .map_err(|_| AuthError::Unavailable)?;
        let key = match ip {
            IpAddr::V4(addr) => format!("neon:v4:{addr}"),
            IpAddr::V6(addr) => {
                let [a, b, c, d, ..] = addr.segments();
                format!("neon:v6:{a:x}:{b:x}:{c:x}:{d:x}")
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
        if path == MANAGED_ACTIVE_PATH || path == MANAGED_LOGOUT_PATH {
            phase = "session_token";
            let raw = crate::native_auth_routes::token(&req)?;
            phase = "database_connect";
            let mut client = connect_binding(env, binding).await?;
            if path == MANAGED_LOGOUT_PATH {
                phase = "logout";
                native_auth::managed_logout(&mut client, &raw).await?;
                return Ok(json!({"signed_out":true}));
            }
            phase = "active_session";
            let session = native_auth::managed_active(&mut client, &raw).await?;
            return Ok(json!(session));
        }
        phase = "provider_token";
        let authorization = req
            .headers()
            .get("Authorization")
            .map_err(|_| AuthError::Denied)?
            .ok_or(AuthError::Denied)?;
        let (scheme, raw) = authorization.split_once(' ').ok_or(AuthError::Denied)?;
        if !scheme.eq_ignore_ascii_case("bearer") {
            return Err(AuthError::Denied);
        }
        let token = Token::parse(raw).ok_or(AuthError::Denied)?;
        phase = "provider_config";
        let base = env
            .var("AUREKA_NEON_AUTH_URL")
            .map_err(|_| AuthError::Unavailable)?
            .to_string();
        let parsed = Url::parse(&base).map_err(|_| AuthError::Unavailable)?;
        if parsed.scheme() != "https"
            || parsed.port().is_some()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
            || !parsed
                .host_str()
                .is_some_and(|host| host.ends_with(".neon.tech"))
            || !matches!(parsed.path(), "/neondb/auth" | "/aureka_identity/auth")
            || parsed.as_str() != base
        {
            return Err(AuthError::Unavailable);
        }
        let issuer = parsed.origin().ascii_serialization();
        phase = "jwks";
        let keys = jwks(&base).await?;
        phase = "verify_token";
        let (subject, expiry) = token
            .verified_identity(&keys, &issuer, Date::now().as_millis() / 1000)
            .ok_or(AuthError::Denied)?;
        phase = "database_connect";
        let mut client = connect_binding(env, binding).await?;
        if method == Method::Post {
            let seconds = expiry
                .saturating_sub(Date::now().as_millis() / 1000)
                .saturating_sub(5)
                .min(300);
            phase = "issue_session";
            let login =
                native_auth::managed_login(&mut client, &issuer, &subject, seconds as u32).await?;
            Ok(json!(login))
        } else {
            phase = "identity_lookup";
            let session = native_auth::managed_session(&mut client, &issuer, &subject).await?;
            Ok(json!(session))
        }
    }
    .await;
    match result {
        Ok(session) => respond(json!(session), 200, cors),
        Err(error) => {
            if matches!(error, AuthError::Unavailable) {
                worker::console_error!("AUREKA managed auth unavailable at {}", phase);
            }
            fail(error, cors)
        }
    }
}
