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
use serde::Deserialize;
use serde_json::json;
use std::net::IpAddr;
use worker::*;

const ROOMS_PATH: &str = "/api/v1/managed/rooms";
const REGISTRATION_PATH: &str = "/api/v1/managed/registration";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Registration {
    username: String,
    room_id: String,
}

fn valid_username(name: &str) -> bool {
    (3..=30).contains(&name.len())
        && name
            .as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

pub(crate) fn handles(path: &str) -> bool {
    matches!(
        path,
        MANAGED_SESSION_PATH
            | MANAGED_ACTIVE_PATH
            | MANAGED_LOGOUT_PATH
            | ROOMS_PATH
            | REGISTRATION_PATH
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

pub(crate) async fn dispatch(mut req: Request, env: &Env) -> Result<Response> {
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
            | (ROOMS_PATH, Method::Get)
            | (REGISTRATION_PATH, Method::Post)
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
        if path == ROOMS_PATH {
            phase = "signup_rooms";
            let client = connect_binding(env, binding).await?;
            let rows = client
                .query("SELECT id::text,name FROM public.master_rooms WHERE is_active IS TRUE ORDER BY sort_order,id LIMIT 1001", &[])
                .await
                .map_err(|_| AuthError::Unavailable)?;
            if rows.len() > 1000 {
                return Err(AuthError::Unavailable);
            }
            let mut rooms = Vec::with_capacity(rows.len());
            for row in rows {
                let id: String = row.try_get(0).map_err(|_| AuthError::Unavailable)?;
                let name: String = row.try_get(1).map_err(|_| AuthError::Unavailable)?;
                rooms.push(json!({"id":id,"name":name}));
            }
            return Ok(json!({"rooms":rooms}));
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
        if path == REGISTRATION_PATH {
            phase = "registration";
            let form: Registration = crate::native_auth_routes::bounded_staff_body(&mut req, 1024).await?;
            let room = form.room_id.parse::<i64>().map_err(|_| AuthError::Invalid)?;
            if !valid_username(&form.username) || !(1..=9_007_199_254_740_991).contains(&room)
                || room.to_string() != form.room_id {
                return Err(AuthError::Invalid);
            }
            let tx = client.transaction().await.map_err(|_| AuthError::Unavailable)?;
            tx.query_one("SELECT set_config('app.managed_issuer',$1,true),set_config('app.managed_subject',$2,true)", &[&issuer,&subject])
                .await.map_err(|_| AuthError::Unavailable)?;
            let valid: bool = tx.query_one("SELECT EXISTS(SELECT 1 FROM public.master_rooms WHERE id=$1 AND is_active IS TRUE)", &[&room])
                .await.map_err(|_| AuthError::Unavailable)?.try_get(0).map_err(|_| AuthError::Unavailable)?;
            if !valid {
                return Err(AuthError::Invalid);
            }
            tx.execute("INSERT INTO aureka_auth.managed_registration_requests(issuer,subject,requested_username,requested_room_id)
                VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING", &[&issuer,&subject,&form.username,&room])
                .await.map_err(|_| AuthError::Unavailable)?;
            tx.commit().await.map_err(|_| AuthError::Unavailable)?;
            return Ok(json!({"submitted":true}));
        }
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
