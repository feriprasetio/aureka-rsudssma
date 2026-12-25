//! Independent Neon-backed Patient Safety Incident Report (IKP) submit & list routes.
use crate::native_auth::AuthError;
use crate::native_auth_routes::{
    ORIGIN, bounded_staff_body, connect_binding, fail, preflight, respond, session_digest, token,
};
use futures_util::future::{Either, select};
use serde::Deserialize;
use serde_json::{Value, json};
use std::pin::pin;
use std::time::Duration;
use worker::{Delay, Env, Method, Request, Response, Result};

const SUBMIT_PATH: &str = "/api/safety/incidents/submit";
const LIST_PATH: &str = "/api/safety/incidents/list";
const MAX_INCIDENT_BODY_BYTES: usize = 65_536;
const MAX_RESPONSE_BYTES: usize = 2_097_152;
const SAFETY_TIMEOUT_SECS: u64 = 15;
const SAFETY_ROLE: &str = "aureka_patient_safety_runtime";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IncidentSubmitPayload {
    a1_title: String,
    a2_date: String,
    #[serde(default)]
    a3_time: String,
    a4_location: String,
    #[serde(default)]
    a8_incident_type: String,
    #[serde(default)]
    details: Option<Value>,
}

fn allowed_status(raw: Option<u64>) -> u16 {
    match raw {
        Some(code @ (200 | 400 | 401 | 403 | 409 | 429 | 503)) => code as u16,
        _ => 503,
    }
}

fn safety_enabled(env: &Env) -> bool {
    env.var("AUREKA_SAFETY_ROUTES_ENABLED")
        .ok()
        .map(|v| v.to_string())
        .as_deref()
        == Some("1")
}

pub(crate) fn handles(path: &str) -> bool {
    matches!(path, SUBMIT_PATH | LIST_PATH)
}

pub(crate) async fn dispatch(mut req: Request, env: &Env) -> Result<Response> {
    let origin_ok = req.headers().get("Origin")?.as_deref() == Some(ORIGIN);
    if !origin_ok || req.headers().get("Cookie")?.is_some() || req.url()?.query().is_some() {
        return respond(json!({"error": "forbidden"}), 403, false);
    }
    if req.method() == Method::Options {
        return preflight(true);
    }
    if !safety_enabled(env) {
        return fail(AuthError::Unavailable, true);
    }
    let Ok(bearer) = token(&req) else {
        return fail(AuthError::Denied, true);
    };
    let digest = session_digest(&bearer);
    let path = req.path();

    let Ok(rl) = env.rate_limiter("SAFETY_RATE_LIMITER") else {
        return fail(AuthError::Unavailable, true);
    };
    match rl.limit(format!("safety:incident:{digest}")).await {
        Ok(outcome) if outcome.success => {}
        Ok(_) => return fail(AuthError::Limited, true),
        Err(_) => return fail(AuthError::Unavailable, true),
    }

    match (req.method(), path.as_str()) {
        (Method::Post, SUBMIT_PATH) => {
            let Ok(payload) =
                bounded_staff_body::<IncidentSubmitPayload>(&mut req, MAX_INCIDENT_BODY_BYTES)
                    .await
            else {
                return fail(AuthError::Invalid, true);
            };
            let payload_str = json!({
                "a1_title": payload.a1_title,
                "a2_date": payload.a2_date,
                "a3_time": payload.a3_time,
                "a4_location": payload.a4_location,
                "a8_incident_type": payload.a8_incident_type,
                "details": payload.details,
            })
            .to_string();
            let client = match connect_binding(env, "SAFETY_HYPERDRIVE").await {
                Ok(c) => c,
                Err(e) => return fail(e, true),
            };
            if !crate::static_check(&client, SAFETY_ROLE).await {
                return fail(AuthError::Unavailable, true);
            }
            let params: [&(dyn tokio_postgres::types::ToSql + Sync); 2] = [&digest, &payload_str];
            let query = pin!(client.query_one(
                "SELECT aureka_patient_safety.submit_incident_report($1, $2::text::jsonb)::text",
                &params,
            ));
            let timeout = pin!(Delay::from(Duration::from_secs(SAFETY_TIMEOUT_SECS)));
            let row = match select(query, timeout).await {
                Either::Left((Ok(r), _)) => r,
                _ => return fail(AuthError::Unavailable, true),
            };
            let raw: &str = row.try_get(0).unwrap_or(r#"{"status":503}"#);
            if raw.len() > MAX_RESPONSE_BYTES {
                return fail(AuthError::Unavailable, true);
            }
            let value: Value = serde_json::from_str(raw).unwrap_or_else(|_| json!({"status": 503}));
            let status = allowed_status(value["status"].as_u64());
            respond(value, status, true)
        }
        (Method::Get, LIST_PATH) => {
            let client = match connect_binding(env, "SAFETY_HYPERDRIVE").await {
                Ok(c) => c,
                Err(e) => return fail(e, true),
            };
            if !crate::static_check(&client, SAFETY_ROLE).await {
                return fail(AuthError::Unavailable, true);
            }
            let params: [&(dyn tokio_postgres::types::ToSql + Sync); 1] = [&digest];
            let query = pin!(client.query_one(
                "SELECT aureka_patient_safety.list_incidents($1)::text",
                &params,
            ));
            let timeout = pin!(Delay::from(Duration::from_secs(SAFETY_TIMEOUT_SECS)));
            let row = match select(query, timeout).await {
                Either::Left((Ok(r), _)) => r,
                _ => return fail(AuthError::Unavailable, true),
            };
            let raw: &str = row.try_get(0).unwrap_or(r#"{"status":503}"#);
            if raw.len() > MAX_RESPONSE_BYTES {
                return fail(AuthError::Unavailable, true);
            }
            let value: Value = serde_json::from_str(raw).unwrap_or_else(|_| json!({"status": 503}));
            let status = allowed_status(value["status"].as_u64());
            respond(value, status, true)
        }
        _ => respond(json!({"error": "method_not_allowed"}), 405, true),
    }
}
