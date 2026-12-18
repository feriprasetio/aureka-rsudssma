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
const USERNAME_LOGIN_PATH: &str = "/api/v1/managed/username-login";
const SIGNUP_PATH: &str = "/api/v1/managed/supabase-signup";
const SUPABASE_LOGIN_PATH: &str = "/api/v1/managed/supabase-login";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UsernameLogin {
    username: String,
    password: String,
}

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
            | USERNAME_LOGIN_PATH
            | SUPABASE_LOGIN_PATH
            | SIGNUP_PATH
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

fn provider_base(env: &Env) -> std::result::Result<(String, String), AuthError> {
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
    Ok((base, issuer))
}

fn provider_cookie(headers: &Headers) -> std::result::Result<String, AuthError> {
    let all = headers
        .get_all("Set-Cookie")
        .map_err(|_| AuthError::Unavailable)?;
    let mut matches = all.iter().filter_map(|header| {
        let pair = header.split(';').next()?.trim();
        let (key, value) = pair.split_once('=')?;
        (key == "__Secure-neon-auth.session_token"
            && !value.is_empty()
            && value.len() <= 4096
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._~%+-/=".contains(&b)))
        .then_some(pair)
    });
    let cookie = matches.next().ok_or(AuthError::Unavailable)?;
    if matches.next().is_some() {
        return Err(AuthError::Unavailable);
    }
    Ok(cookie.to_owned())
}

async fn provider_post(
    url: &str,
    body: serde_json::Value,
    cookie: Option<&str>,
) -> std::result::Result<Response, AuthError> {
    let headers = Headers::new();
    headers
        .set("Content-Type", "application/json")
        .map_err(|_| AuthError::Unavailable)?;
    headers
        .set("Origin", ORIGIN)
        .map_err(|_| AuthError::Unavailable)?;
    if let Some(cookie) = cookie {
        headers
            .set("Cookie", cookie)
            .map_err(|_| AuthError::Unavailable)?;
    }
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_redirect(RequestRedirect::Error)
        .with_body(Some(body.to_string().into()));
    let request = Request::new_with_init(url, &init).map_err(|_| AuthError::Unavailable)?;
    let controller = AbortController::default();
    let signal = controller.signal();
    let timeout = Delay::from(std::time::Duration::from_secs(6));
    let fetch = async {
        Fetch::Request(request)
            .send_with_signal(&signal)
            .await
            .map_err(|_| AuthError::Unavailable)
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

async fn bounded_provider_json(
    response: &mut Response,
) -> std::result::Result<serde_json::Value, AuthError> {
    let stream = response.stream().map_err(|_| AuthError::Unavailable)?;
    futures_util::pin_mut!(stream);
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| AuthError::Unavailable)?;
        if chunk.len() > 16384 - bytes.len() {
            return Err(AuthError::Unavailable);
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| AuthError::Unavailable)
}

// Managed Neon does not expose the username plugin in this project. A
// short-lived server-side password proof resolves only the exact approved
// identity. Never return a directory result before proof, or hand the
// server's session cookie to JavaScript. The SDK performs the actual browser
// sign-in afterwards, preserving its normal session and renewal semantics.
async fn username_login(
    req: &mut Request,
    env: &Env,
    binding: &str,
) -> std::result::Result<serde_json::Value, AuthError> {
    if env
        .var("AUREKA_MANAGED_USERNAME_ENABLED")
        .ok()
        .map(|v| v.to_string())
        .as_deref()
        != Some("1")
    {
        return Err(AuthError::Unavailable);
    }
    let credentials: UsernameLogin =
        crate::native_auth_routes::bounded_staff_body(req, 1024).await?;
    let username = credentials.username.trim().to_ascii_lowercase();
    if !valid_username(&username)
        || credentials.password.is_empty()
        || credentials.password.len() > 128
        || credentials.password.contains('\0')
    {
        return Err(AuthError::Denied);
    }
    // Existing per-IP edge limit is supplemented by a per-username limit.
    if !env
        .rate_limiter("FIREBASE_AUTH_RATE_LIMITER")
        .map_err(|_| AuthError::Unavailable)?
        .limit(format!("neon:username:{username}"))
        .await
        .map_err(|_| AuthError::Unavailable)?
        .success
    {
        return Err(AuthError::Limited);
    }
    let (base, issuer) = provider_base(env)?;
    let client = connect_binding(env, binding).await?;
    let row = client
        .query_opt(
            "SELECT provider_subject,login_email FROM aureka_auth.managed_username_target($1,$2)",
            &[&issuer, &username],
        )
        .await
        .map_err(|_| AuthError::Unavailable)?
        .ok_or(AuthError::Denied)?;
    let subject: String = row.try_get(0).map_err(|_| AuthError::Unavailable)?;
    let email: String = row.try_get(1).map_err(|_| AuthError::Unavailable)?;
    let mut response = provider_post(
        &format!("{base}/sign-in/email"),
        json!({"email":email,"password":credentials.password,"rememberMe":false}),
        None,
    )
    .await?;
    if response.status_code() == 429 {
        return Err(AuthError::Limited);
    }
    if matches!(response.status_code(), 400 | 401 | 403) {
        return Err(AuthError::Denied);
    }
    if response.status_code() != 200 {
        return Err(AuthError::Unavailable);
    }
    let cookie = provider_cookie(response.headers())?;
    let body = bounded_provider_json(&mut response).await;
    // Revoke the temporary provider session even if its response is malformed.
    let logout = provider_post(&format!("{base}/sign-out"), json!({}), Some(&cookie)).await?;
    if logout.status_code() != 200 {
        return Err(AuthError::Unavailable);
    }
    let body = body?;
    let user = body.get("user").ok_or(AuthError::Denied)?;
    if user["id"].as_str() != Some(subject.as_str())
        || user["emailVerified"].as_bool() != Some(true)
        || user["banned"].as_bool() == Some(true)
        || !user["email"]
            .as_str()
            .is_some_and(|value| value.eq_ignore_ascii_case(&email))
    {
        return Err(AuthError::Denied);
    }
    Ok(json!({"email":email}))
}

// Opt-in password bridge for the existing opaque-session workspace. Never
// accepts a caller-supplied identity or exposes the provider's token.
async fn supabase_login(
    req: &mut Request,
    env: &Env,
    phase: &mut &'static str,
) -> std::result::Result<serde_json::Value, AuthError> {
    use crate::supabase_identity;

    if env
        .var("AUREKA_SUPABASE_MANAGED_LOGIN_ENABLED")
        .ok()
        .is_none_or(|v| v.to_string() != "1")
        || env
            .var("AUREKA_STAFF_AUTH_PROVIDER")
            .ok()
            .is_none_or(|v| v.to_string() != "supabase")
        || req.headers().get("Authorization").ok().flatten().is_some()
        || req.headers().get("Cookie").ok().flatten().is_some()
    {
        return Err(AuthError::Denied);
    }
    let mut credentials: supabase_identity::Credentials =
        crate::native_auth_routes::bounded_staff_body(req, 1024).await?;
    if credentials.password.is_empty() || credentials.password.len() > 128 {
        return Err(AuthError::Invalid);
    }
    let identifier = credentials.email.trim().to_owned();
    let key = env
        .secret("AUREKA_SUPABASE_PUBLISHABLE_KEY")
        .map_err(|_| AuthError::Unavailable)?
        .to_string();

    if req.path() == SIGNUP_PATH {
        if env
            .var("AUREKA_SUPABASE_SIGNUP_ENABLED")
            .ok()
            .is_none_or(|v| v.to_string() != "1")
        {
            return Err(AuthError::Denied);
        }
        *phase = "supabase_signup";
        supabase_identity::register(credentials, &key).await?;
        return Ok(json!({"accepted":true}));
    }

    // The dedicated managed runtime is mandatory. Do not fall back to a
    // different database/role when this binding is missing or fails.
    let expected_subject = if !identifier.contains('@') {
        if env
            .var("AUREKA_SUPABASE_USERNAME_ENABLED")
            .ok()
            .is_none_or(|v| v.to_string() != "1")
        {
            return Err(AuthError::Denied);
        }
        *phase = "supabase_alias_connect";
        let mut client = connect_binding(env, "MANAGED_AUTH_HYPERDRIVE").await?;
        *phase = "supabase_alias_lookup";
        let (email, subject) =
            supabase_identity::resolve_username(&mut client, &identifier).await?;
        credentials.email = email;
        Some(subject)
    } else {
        credentials.email = identifier;
        None
    };
    *phase = "supabase_provider_exchange";
    let identity = supabase_identity::exchange(credentials, &key).await?;
    if identity.issuer != supabase_identity::ISSUER
        || expected_subject
            .as_ref()
            .is_some_and(|subject| subject != &identity.subject)
    {
        return Err(AuthError::Denied);
    }
    let seconds = identity
        .expires_at
        .saturating_sub(Date::now().as_millis() / 1000)
        .saturating_sub(5)
        .min(300);
    *phase = "supabase_session_database_connect";
    let mut client = connect_binding(env, "MANAGED_AUTH_HYPERDRIVE").await?;
    *phase = "supabase_session_issue";
    let login = native_auth::managed_login(
        &mut client,
        &identity.issuer,
        &identity.subject,
        seconds as u32,
    )
    .await?;
    Ok(json!(login))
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
            | (USERNAME_LOGIN_PATH, Method::Post)
            | (SUPABASE_LOGIN_PATH | SIGNUP_PATH, Method::Post)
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
        if matches!(path.as_str(), ROOMS_PATH | REGISTRATION_PATH)
            && env
                .var("AUREKA_MANAGED_REGISTRATION_ENABLED")
                .ok()
                .is_none_or(|v| v.to_string() != "1")
        {
            return Err(AuthError::Unavailable);
        }
        let supabase_managed = env
            .var("AUREKA_SUPABASE_MANAGED_LOGIN_ENABLED")
            .ok()
            .is_some_and(|v| v.to_string() == "1");
        let binding = if supabase_managed || env.hyperdrive("MANAGED_AUTH_HYPERDRIVE").is_ok() {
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
        if path == SUPABASE_LOGIN_PATH || path == SIGNUP_PATH {
            phase = "supabase_login";
            return supabase_login(&mut req, env, &mut phase).await;
        }
        if path == USERNAME_LOGIN_PATH {
            phase = "username_login";
            return username_login(&mut req, env, binding).await;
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
        let (base, issuer) = provider_base(env)?;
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
            let inserted = tx.execute("INSERT INTO aureka_auth.managed_registration_requests(issuer,subject,requested_username,requested_room_id)
                VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING", &[&issuer,&subject,&form.username,&room])
                .await.map_err(|_| AuthError::Unavailable)?;
            tx.commit().await.map_err(|_| AuthError::Unavailable)?;
            return Ok(json!({"submitted":inserted == 1}));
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
