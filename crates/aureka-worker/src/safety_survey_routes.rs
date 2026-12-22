//! Independent Neon-backed Patient Safety Culture survey & superadmin-only recap routes.
use crate::native_auth::AuthError;
use crate::native_auth_routes::{
    ORIGIN, bounded_staff_body, connect_binding, fail, respond, session_digest, token,
};
use serde_json::{Value, json};
use worker::{Env, Method, Request, Response, Result};

const SUBMIT_PATH: &str = "/api/safety/survey/submit";
const RECAP_PATH: &str = "/api/safety/survey/recap";
const MAX_SURVEY_BODY_BYTES: usize = 65_536;

pub(crate) fn handles(path: &str) -> bool {
    matches!(path, SUBMIT_PATH | RECAP_PATH)
}

pub(crate) async fn dispatch(mut req: Request, env: &Env) -> Result<Response> {
    let origin_ok = req.headers().get("Origin")?.as_deref() == Some(ORIGIN);
    if !origin_ok || req.headers().get("Cookie")?.is_some() {
        return respond(json!({"error": "forbidden"}), 403, false);
    }
    if req.method() == Method::Options {
        return respond(json!({"ok": true}), 204, true);
    }
    let Ok(bearer) = token(&req) else {
        return fail(AuthError::Denied, true);
    };
    let digest = session_digest(&bearer);
    let path = req.path();

    match (req.method(), path.as_str()) {
        (Method::Post, SUBMIT_PATH) => {
            let Ok(payload) = bounded_staff_body::<Value>(&mut req, MAX_SURVEY_BODY_BYTES).await
            else {
                return fail(AuthError::Invalid, true);
            };
            let payload_str = payload.to_string();
            let mut client = match connect_binding(env, "HYPERDRIVE").await {
                Ok(c) => c,
                Err(e) => return fail(e, true),
            };
            let row = match client
                .query_one(
                    "SELECT aureka_patient_safety.submit_culture_response($1, $2::text::jsonb)::text",
                    &[&digest, &payload_str],
                )
                .await
            {
                Ok(r) => r,
                Err(_) => return fail(AuthError::Unavailable, true),
            };
            let raw: &str = row.try_get(0).unwrap_or(r#"{"status":503}"#);
            let value: Value = serde_json::from_str(raw).unwrap_or_else(|_| json!({"status": 503}));
            let status = value["status"].as_u64().unwrap_or(503) as u16;
            respond(value, status, true)
        }
        (Method::Get, RECAP_PATH) => {
            let period = req
                .url()
                .ok()
                .and_then(|u| {
                    u.query_pairs()
                        .find(|(k, _)| k == "period")
                        .map(|(_, v)| v.into_owned())
                })
                .unwrap_or_else(|| "2026".to_string());
            let mut client = match connect_binding(env, "HYPERDRIVE").await {
                Ok(c) => c,
                Err(e) => return fail(e, true),
            };
            let row = match client
                .query_one(
                    "SELECT aureka_patient_safety.list_culture_recap($1, $2)::text",
                    &[&digest, &period],
                )
                .await
            {
                Ok(r) => r,
                Err(_) => return fail(AuthError::Unavailable, true),
            };
            let raw: &str = row.try_get(0).unwrap_or(r#"{"status":503}"#);
            let value: Value = serde_json::from_str(raw).unwrap_or_else(|_| json!({"status": 503}));
            let status = value["status"].as_u64().unwrap_or(503) as u16;
            respond(value, status, true)
        }
        _ => respond(json!({"error": "method_not_allowed"}), 405, true),
    }
}
