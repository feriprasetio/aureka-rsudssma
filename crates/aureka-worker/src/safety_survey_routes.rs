//! Independent Neon-backed Culture of Patient Safety & Staff Wellbeing survey routes.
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

const SUBMIT_PATH: &str = "/api/safety/survey/submit";
const RECAP_PATH: &str = "/api/safety/survey/recap";
const HSOPSC_PATH: &str = "/api/safety/survey/hsopsc";
const MAX_SURVEY_BODY_BYTES: usize = 32_768;
const MAX_RESPONSE_BYTES: usize = 2_097_152;
const SAFETY_TIMEOUT_SECS: u64 = 15;
const SAFETY_ROLE: &str = "aureka_patient_safety_runtime";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SurveySubmitPayload {
    #[serde(default)]
    survey_period: String,
    unit_name: String,
    profession_group: String,
    #[serde(default)]
    hospital_tenure: String,
    #[serde(default)]
    unit_tenure: String,
    #[serde(default)]
    shift_pattern: String,
    #[serde(default)]
    direct_patient_contact: String,
    #[serde(default)]
    identity_mode: String,
    answers: Value,
}

fn allowed_status(raw: Option<u64>) -> u16 {
    match raw {
        Some(code @ (200 | 400 | 401 | 403 | 409 | 429 | 503)) => code as u16,
        _ => 503,
    }
}

fn is_valid_period(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() == 4
        && b[0] == b'2'
        && b[1] == b'0'
        && (b'2'..=b'9').contains(&b[2])
        && b[3].is_ascii_digit()
}

fn safety_enabled(env: &Env) -> bool {
    env.var("AUREKA_SAFETY_ROUTES_ENABLED")
        .ok()
        .map(|v| v.to_string())
        .as_deref()
        == Some("1")
}

fn hsopsc_spec(method: Method, path: &str) -> Option<crate::workspace_rpc::RpcSpec> {
    if path == HSOPSC_PATH && matches!(method, Method::Get | Method::Post) {
        Some(crate::workspace_rpc::RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_safety_culture_hsopsc($1::text,$2::text::jsonb)::text",
            read_only: true,
        })
    } else {
        None
    }
}

pub(crate) fn handles(path: &str) -> bool {
    matches!(path, SUBMIT_PATH | RECAP_PATH | HSOPSC_PATH)
}

pub(crate) async fn dispatch(mut req: Request, env: &Env) -> Result<Response> {
    if req.path() == HSOPSC_PATH {
        return crate::workspace_rpc::execute_with_query(req, env, hsopsc_spec).await;
    }
    let origin_ok = req.headers().get("Origin")?.as_deref() == Some(ORIGIN);
    if !origin_ok || req.headers().get("Cookie")?.is_some() {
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
    match rl.limit(format!("safety:survey:{digest}")).await {
        Ok(outcome) if outcome.success => {}
        Ok(_) => return fail(AuthError::Limited, true),
        Err(_) => return fail(AuthError::Unavailable, true),
    }

    match (req.method(), path.as_str()) {
        (Method::Post, SUBMIT_PATH) => {
            if req.url()?.query().is_some() {
                return fail(AuthError::Invalid, true);
            }
            let Ok(payload) =
                bounded_staff_body::<SurveySubmitPayload>(&mut req, MAX_SURVEY_BODY_BYTES).await
            else {
                return fail(AuthError::Invalid, true);
            };
            let payload_str = json!({
                "survey_period": payload.survey_period,
                "unit_name": payload.unit_name,
                "profession_group": payload.profession_group,
                "hospital_tenure": payload.hospital_tenure,
                "unit_tenure": payload.unit_tenure,
                "shift_pattern": payload.shift_pattern,
                "direct_patient_contact": payload.direct_patient_contact,
                "identity_mode": payload.identity_mode,
                "answers": payload.answers,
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
                "SELECT aureka_patient_safety.submit_culture_response($1, $2::text::jsonb)::text",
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
        (Method::Get, RECAP_PATH) => {
            let mut period = "2026".to_string();
            let mut seen_period = false;
            for (k, v) in req.url()?.query_pairs() {
                if k != "period" || seen_period || !is_valid_period(v.as_ref()) {
                    return fail(AuthError::Invalid, true);
                }
                seen_period = true;
                period = v.into_owned();
            }
            let client = match connect_binding(env, "SAFETY_HYPERDRIVE").await {
                Ok(c) => c,
                Err(e) => return fail(e, true),
            };
            if !crate::static_check(&client, SAFETY_ROLE).await {
                return fail(AuthError::Unavailable, true);
            }
            let params: [&(dyn tokio_postgres::types::ToSql + Sync); 2] = [&digest, &period];
            let query = pin!(client.query_one(
                "SELECT aureka_patient_safety.list_culture_recap($1, $2)::text",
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
