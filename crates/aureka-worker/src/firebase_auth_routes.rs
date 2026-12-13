//! Staff identity and optional private browser session lifecycle.
use crate::{
    firebase_identity::verify_active_google_account,
    firebase_password, firebase_workspace_session as sessions,
    native_auth::{self, AuthError},
    native_auth_routes::{bounded_staff_body, connect_binding, fail, respond},
    supabase_identity,
};
use serde_json::json;
use std::net::IpAddr;
use worker::{Date, Env, Method, Request, Response, Result};

pub(crate) const PATH: &str = "/api/v1/firebase/staff-session";
const LOGOUT: &str = "/api/v1/firebase/staff-logout";
const PASSWORD: &str = "/api/v1/firebase/password";
const VERIFY_EMAIL: &str = "/api/v1/firebase/verify-email";
const REGISTER: &str = "/api/v1/firebase/register";
const RECOVER: &str = "/api/v1/supabase/recover";
const RESET: &str = "/api/v1/supabase/reset";
const LOGIN_PAGE: &str = "/staff-login";
const LOGIN_SCRIPT: &str = "/staff-login.js";
const LOGIN_STYLE: &str = "/staff-login.css";
const LOGIN_STATUS: &str = "/staff-login/status";
const WORKSPACE: &str = "/staff-workspace";

pub(crate) fn handles(path: &str) -> bool {
    matches!(
        path,
        PATH | LOGOUT
            | PASSWORD
            | VERIFY_EMAIL
            | REGISTER
            | RECOVER
            | RESET
            | LOGIN_PAGE
            | LOGIN_SCRIPT
            | LOGIN_STYLE
            | LOGIN_STATUS
            | WORKSPACE
    )
}
const STAFF_ORIGIN: &str = "https://aureka-rsudssma.feri-prasetio.workers.dev";
const PUBLIC_PORTAL_ORIGIN: &str = "https://aureka-rsudssma-staff.feri-prasetio.workers.dev";
const PROJECT: &str = "aureka-rsudssma";

pub(crate) async fn dispatch(mut req: Request, env: &Env) -> Result<Response> {
    let Ok(url) = req.url() else {
        return respond(json!({"error":"not_found"}), 404, false);
    };
    let origin = url.origin().ascii_serialization();
    let public_portal = origin == PUBLIC_PORTAL_ORIGIN;
    let public_enabled = env
        .var("AUREKA_FIREBASE_PUBLIC_PORTAL_ENABLED")
        .ok()
        .is_some_and(|value| value.to_string() == "1");
    let accepted_origin = origin == STAFF_ORIGIN || (public_portal && public_enabled);
    if url.query().is_some() || !accepted_origin {
        return respond(json!({"error":"not_found"}), 404, false);
    }
    let auth_enabled = env
        .var("AUREKA_FIREBASE_AUTH_ENABLED")
        .ok()
        .map(|value| value.to_string())
        .as_deref()
        == Some("1");
    let persistence = env
        .var("AUREKA_FIREBASE_WORKSPACE_SESSIONS_ENABLED")
        .ok()
        .map(|flag| flag.to_string())
        .as_deref()
        == Some("1");
    let provider = env
        .var("AUREKA_STAFF_AUTH_PROVIDER")
        .ok()
        .map(|value| value.to_string())
        .unwrap_or_else(|| "firebase".to_owned());
    let supabase = match provider.as_str() {
        "supabase" => true,
        "firebase" => false,
        _ => return fail(AuthError::Unavailable, false),
    };
    let path = req.path();
    let admin_only = env
        .var("AUREKA_FIREBASE_ADMIN_ONLY")
        .ok()
        .is_some_and(|value| value.to_string() == "1");
    // Public onboarding initially supports only the reviewed Super Admin scope.
    // The Access-protected recovery origin retains its existing behavior.
    if public_portal && !admin_only {
        return respond(json!({"error":"not_found"}), 404, false);
    }
    // The public password portal uses cookie-session readback only.
    // Keep the separate bearer-token exchange on the protected recovery origin.
    if (public_portal || supabase) && path == PATH && req.method() != Method::Get {
        return method_error("GET");
    }
    let form_enabled = persistence
        && env
            .var("AUREKA_FIREBASE_PASSWORD_PORTAL_ENABLED")
            .ok()
            .map(|value| value.to_string())
            .as_deref()
            == Some("1");
    let registration_enabled = auth_enabled
        && form_enabled
        && env
            .var("AUREKA_FIREBASE_REGISTRATION_ENABLED")
            .ok()
            .map(|flag| flag.to_string())
            .as_deref()
            == Some("1");
    let recovery_enabled = supabase
        && auth_enabled
        && form_enabled
        && env
            .var("AUREKA_SUPABASE_RECOVERY_ENABLED")
            .ok()
            .is_some_and(|value| value.to_string() == "1");
    let username_enabled = supabase
        && auth_enabled
        && form_enabled
        && env
            .var("AUREKA_SUPABASE_USERNAME_ENABLED")
            .ok()
            .is_some_and(|value| value.to_string() == "1");
    if path == WORKSPACE {
        if !auth_enabled || !form_enabled || !admin_only {
            return respond(json!({"error":"not_found"}), 404, false);
        }
        if req.method() != Method::Get {
            return method_error("GET");
        }
        return match restore_staff(&req, env, true, supabase).await {
            Ok(_) => static_resource(
                include_str!("staff_portal/index.html"),
                "text/html; charset=utf-8",
            ),
            Err(AuthError::Denied) => {
                let mut response = respond(json!({"error":"sign_in_required"}), 303, false)?;
                response.headers_mut().set("Location", LOGIN_PAGE)?;
                Ok(response)
            }
            Err(error) => fail(error, false),
        };
    }
    if matches!(path.as_str(), LOGIN_PAGE | LOGIN_SCRIPT | LOGIN_STYLE) {
        if req.method() != Method::Get {
            return method_error("GET");
        }
        return match path.as_str() {
            LOGIN_PAGE => static_resource(
                include_str!("staff_portal/index.html"),
                "text/html; charset=utf-8",
            ),
            LOGIN_SCRIPT => static_resource(
                include_str!("staff_portal/index.js"),
                "text/javascript; charset=utf-8",
            ),
            _ => static_resource(
                concat!(
                    include_str!("../../../apps/web/typography.css"),
                    include_str!("staff_portal/index.css")
                ),
                "text/css; charset=utf-8",
            ),
        };
    }
    if path == LOGIN_STATUS {
        if req.method() != Method::Get {
            return method_error("GET");
        }
        if req.headers().get("Sec-Fetch-Site")?.as_deref() != Some("same-origin") {
            return respond(json!({"error":"origin_not_allowed"}), 403, false);
        }
        let provider_key = if supabase {
            "AUREKA_SUPABASE_PUBLISHABLE_KEY"
        } else {
            "AUREKA_FIREBASE_WEB_API_KEY"
        };
        let provider_configured = env.secret(provider_key).is_ok_and(|secret| {
            let key = secret.to_string();
            !key.is_empty() && (!supabase || key.starts_with("sb_publishable_"))
        });
        return if auth_enabled && form_enabled && provider_configured {
            respond(
                json!({"available":true,"registration":registration_enabled,"provider":provider,"recovery":recovery_enabled,"username":username_enabled}),
                200,
                false,
            )
        } else {
            respond(json!({"available":false}), 503, false)
        };
    }
    if !auth_enabled
        || (matches!(path.as_str(), PASSWORD | VERIFY_EMAIL) && !form_enabled)
        || (path == REGISTER && !registration_enabled)
        || (matches!(path.as_str(), RECOVER | RESET) && !recovery_enabled)
    {
        return respond(json!({"error":"not_found"}), 404, false);
    }
    if path == LOGOUT {
        if !persistence {
            return respond(json!({"error":"not_found"}), 404, false);
        }
        if req.method() != Method::Post {
            return method_error("POST");
        }
        if req.headers().get("Origin")?.as_deref() != Some(origin.as_str()) {
            return respond(json!({"error":"origin_not_allowed"}), 403, false);
        }
        let result = async {
            if req
                .headers()
                .get("Cookie")
                .map_err(|_| AuthError::Denied)?
                .is_some()
                && let Ok(token) = sessions::token_from_cookie(&req)
            {
                let mut client = connect_binding(env, "FIREBASE_AUTH_HYPERDRIVE").await?;
                sessions::revoke(&mut client, &token).await?;
            }
            Ok(())
        }
        .await;
        return match result {
            Ok(()) => with_cookie(respond(json!({"signed_out":true}), 200, false)?, "", 0),
            Err(error) => fail(error, false),
        };
    }
    if path == PATH && req.method() == Method::Get && persistence {
        if req.headers().get("Sec-Fetch-Site")?.as_deref() != Some("same-origin") {
            return respond(json!({"error":"origin_not_allowed"}), 403, false);
        }
        return match restore_staff(&req, env, admin_only, supabase).await {
            Ok(staff) => respond(
                json!({"staff":staff,"admin_workspace":admin_only && form_enabled}),
                200,
                false,
            ),
            Err(error) => fail(error, false),
        };
    }
    if req.method() != Method::Post {
        return method_error(if persistence && path == PATH {
            "GET, POST"
        } else {
            "POST"
        });
    }
    if req.headers().get("Origin")?.as_deref() != Some(origin.as_str()) {
        return respond(json!({"error":"origin_not_allowed"}), 403, false);
    }

    let result = async {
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
        let (issuer, subject, expires_at) = if supabase {
            let key = env
                .secret("AUREKA_SUPABASE_PUBLISHABLE_KEY")
                .map_err(|_| AuthError::Unavailable)?
                .to_string();
            if path == RECOVER {
                let email = bounded_staff_body(&mut req, 8192).await?;
                supabase_identity::recover(email, &key).await?;
                return Ok(None);
            }
            if path == RESET {
                let payload = bounded_staff_body(&mut req, 8192).await?;
                let reset = supabase_identity::verify_recovery(payload, &key).await?;
                let mut client = connect_binding(env, "FIREBASE_AUTH_HYPERDRIVE").await?;
                let staff = native_auth::managed_session(
                    &mut client,
                    &reset.identity.issuer,
                    &reset.identity.subject,
                )
                .await?;
                require_admin(&staff, admin_only)?;
                reset.update(&key).await?;
                if let Ok(token) = sessions::token_from_cookie(&req) {
                    sessions::revoke(&mut client, &token).await?;
                }
                return Ok(None);
            }
            if path == REGISTER {
                let credentials = bounded_staff_body(&mut req, 8192).await?;
                supabase_identity::register(credentials, &key).await?;
                return Ok(None);
            }
            if path == VERIFY_EMAIL {
                let email = bounded_staff_body(&mut req, 8192).await?;
                supabase_identity::resend(email, &key).await?;
                return Ok(None);
            }
            if path != PASSWORD {
                return Err(AuthError::Denied);
            }
            let mut credentials: supabase_identity::Credentials =
                bounded_staff_body(&mut req, 8192).await?;
            let expected_subject = if credentials.email.contains('@') {
                None
            } else {
                if !username_enabled {
                    return Err(AuthError::Denied);
                }
                let mut client = connect_binding(env, "FIREBASE_AUTH_HYPERDRIVE").await?;
                let (email, subject) =
                    supabase_identity::resolve_username(&mut client, &credentials.email).await?;
                credentials.email = email;
                Some(subject)
            };
            let identity = supabase_identity::exchange(credentials, &key).await?;
            if expected_subject
                .as_ref()
                .is_some_and(|subject| subject != &identity.subject)
            {
                return Err(AuthError::Denied);
            }
            (identity.issuer, identity.subject, identity.expires_at)
        } else {
            let api_key = env
                .secret("AUREKA_FIREBASE_WEB_API_KEY")
                .map_err(|_| AuthError::Unavailable)?
                .to_string();
            if path == REGISTER {
                let credentials = bounded_staff_body(&mut req, 8192).await?;
                let token = firebase_password::register(credentials, &api_key).await?;
                firebase_password::send_verification(&token, &api_key).await?;
                return Ok(None);
            }
            let token = if matches!(path.as_str(), PASSWORD | VERIFY_EMAIL) {
                let credentials = bounded_staff_body(&mut req, 8192).await?;
                firebase_password::exchange(credentials, &api_key).await?
            } else {
                bearer_token(&req)?
            };
            if path == VERIFY_EMAIL {
                firebase_password::send_verification(&token, &api_key).await?;
                return Ok(None);
            }
            let identity = verify_active_google_account(&token, PROJECT, &api_key).await?;
            (identity.issuer, identity.subject, identity.expires_at)
        };
        let mut client = connect_binding(env, "FIREBASE_AUTH_HYPERDRIVE").await?;
        let staff = native_auth::managed_session(&mut client, &issuer, &subject).await?;
        require_admin(&staff, admin_only)?;
        if !persistence {
            return Ok(Some((staff, None)));
        }
        let now = Date::now().as_millis() / 1000;
        let max_age = expires_at.saturating_sub(now).min(sessions::MAX_AGE);
        if max_age == 0 {
            return Err(AuthError::Denied);
        }
        if let Ok(old_token) = sessions::token_from_cookie(&req) {
            sessions::revoke(&mut client, &old_token).await?;
        }
        let token = sessions::generate_token()?;
        sessions::issue(&mut client, &token, &issuer, &subject, max_age).await?;
        Ok(Some((staff, Some((token, max_age)))))
    }
    .await;
    match result {
        Ok(Some((staff, Some((token, max_age))))) => with_cookie(
            respond(
                json!({"staff":staff,"admin_workspace":admin_only && form_enabled}),
                200,
                false,
            )?,
            &token,
            max_age,
        ),
        Ok(Some((staff, None))) => respond(json!({"staff":staff}), 200, false),
        Ok(None) if path == RESET => with_cookie(
            respond(json!({"password_updated":true}), 200, false)?,
            "",
            0,
        ),
        Ok(None) if path == RECOVER => respond(json!({"recovery_requested":true}), 202, false),
        Ok(None) if path == REGISTER => respond(
            json!({"verification_requested":true,"staff_access":"pending_approval"}),
            202,
            false,
        ),
        Ok(None) => respond(json!({"verification_requested":true}), 202, false),
        Err(error) => fail(error, false),
    }
}

async fn restore_staff(
    req: &Request,
    env: &Env,
    admin_only: bool,
    supabase: bool,
) -> std::result::Result<native_auth::Session, AuthError> {
    let token = sessions::token_from_cookie(req)?;
    let mut client = connect_binding(env, "FIREBASE_AUTH_HYPERDRIVE").await?;
    let (issuer, subject) = sessions::lookup(&mut client, &token).await?;
    let expected_issuer = if supabase {
        supabase_identity::ISSUER
    } else {
        "https://securetoken.google.com/aureka-rsudssma"
    };
    if issuer != expected_issuer {
        return Err(AuthError::Denied);
    }
    let staff = native_auth::managed_session(&mut client, &issuer, &subject).await?;
    require_admin(&staff, admin_only)?;
    Ok(staff)
}

fn require_admin(
    staff: &native_auth::Session,
    admin_only: bool,
) -> std::result::Result<(), AuthError> {
    if admin_only && staff.role_code != "ADMIN" {
        return Err(AuthError::Denied);
    }
    Ok(())
}

fn method_error(allow: &str) -> Result<Response> {
    let mut response = respond(json!({"error":"method_not_allowed"}), 405, false)?;
    response.headers_mut().set("Allow", allow)?;
    Ok(response)
}

fn with_cookie(mut response: Response, token: &str, max_age: u64) -> Result<Response> {
    response
        .headers_mut()
        .set("Set-Cookie", &sessions::cookie(token, max_age))?;
    Ok(response)
}

fn bearer_token(req: &Request) -> std::result::Result<String, AuthError> {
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
    Ok(token.to_owned())
}

fn static_resource(contents: &'static str, content_type: &str) -> Result<Response> {
    let mut response = Response::ok(contents)?;
    let headers = response.headers_mut();
    headers.set("Content-Type", content_type)?;
    headers.set("X-Aureka-Staff-Portal", "1")?;
    headers.set("Cache-Control", "no-store, max-age=0")?;
    headers.set("X-Content-Type-Options", "nosniff")?;
    headers.set("Referrer-Policy", "no-referrer")?;
    headers.set("X-Frame-Options", "DENY")?;
    headers.set("Content-Security-Policy",
        "default-src 'none'; script-src 'self'; style-src 'self'; font-src data:; img-src https://feriprasetio.github.io/aureka-rsudssma/logo-aureka-v2.svg; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'")?;
    Ok(response)
}
