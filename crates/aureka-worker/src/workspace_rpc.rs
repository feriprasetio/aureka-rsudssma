//! Shared bounded JSONB RPC dispatcher over WORKSHEET_HYPERDRIVE (`aureka_worksheet_runtime`).
//! Zero dynamic SQL interpolation: callers pass a static allowlisted `SELECT aureka_worksheets.rpc_...($1::text,$2::jsonb)::text`.
use crate::native_auth::AuthError;
use crate::native_auth_routes::{ORIGIN, connect_binding, fail, respond, session_digest, token};
use futures_util::future::{Either, select};
use futures_util::pin_mut;
use serde_json::{Value, json};
use std::time::Duration;
use worker::{Delay, Env, Method, Request, Response, Result};

const BINDING: &str = "WORKSHEET_HYPERDRIVE";
const MAX_BODY: usize = 32_768;
const LIMIT_BYTES: usize = 2_097_152;

pub(crate) struct RpcSpec {
    pub(crate) sql: &'static str,
    pub(crate) read_only: bool,
}

async fn read_json_object(
    req: &mut Request,
    is_get: bool,
) -> std::result::Result<Value, AuthError> {
    if is_get {
        return Ok(json!({}));
    }
    let ct = req
        .headers()
        .get("Content-Type")
        .ok()
        .flatten()
        .unwrap_or_default();
    let base_ct = ct.split(';').next().unwrap_or("").trim();
    if !base_ct.is_empty() && !base_ct.eq_ignore_ascii_case("application/json") {
        return Err(AuthError::Invalid);
    }
    let bytes = req.bytes().await.map_err(|_| AuthError::Invalid)?;
    if bytes.len() > MAX_BODY {
        return Err(AuthError::Invalid);
    }
    if bytes.is_empty() {
        return Ok(json!({}));
    }
    let val: Value = serde_json::from_slice(&bytes).map_err(|_| AuthError::Invalid)?;
    if !val.is_object() {
        return Err(AuthError::Invalid);
    }
    Ok(val)
}

pub(crate) async fn execute(
    mut req: Request,
    env: &Env,
    spec_for: fn(Method, &str) -> Option<RpcSpec>,
) -> Result<Response> {
    if req.headers().get("Origin")?.as_deref() != Some(ORIGIN)
        || req.headers().get("Cookie")?.is_some()
        || req.url()?.query().is_some()
    {
        return respond(json!({"error":"forbidden"}), 403, false);
    }
    if req.method() == Method::Options {
        return crate::native_auth_routes::preflight(true);
    }
    let method = req.method();
    let path = req.path();
    let Some(spec) = spec_for(method.clone(), &path) else {
        return respond(json!({"error":"forbidden"}), 403, true);
    };
    let Ok(bearer) = token(&req) else {
        return fail(AuthError::Denied, true);
    };
    let digest = session_digest(&bearer);
    let Ok(payload_val) = read_json_object(&mut req, method == Method::Get).await else {
        return fail(AuthError::Invalid, true);
    };
    let Ok(payload_json) = serde_json::to_string(&payload_val) else {
        return fail(AuthError::Invalid, true);
    };

    let call = async {
        let h = env
            .hyperdrive(BINDING)
            .map_err(|_| AuthError::Unavailable)?;
        if h.user() != "aureka_worksheet_runtime" || h.database() != "neondb" {
            return Err(AuthError::Unavailable);
        }
        let mut client = connect_binding(env, BINDING).await?;
        let tx = client
            .build_transaction()
            .read_only(spec.read_only)
            .start()
            .await
            .map_err(|_| AuthError::Unavailable)?;
        if !crate::static_check(
            &tx,
            "SELECT current_database()='neondb' AND current_user='aureka_worksheet_runtime' AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreaterole FROM pg_roles WHERE rolname=current_user",
        )
        .await
        {
            return Err(AuthError::Unavailable);
        }
        let row = tx
            .query_one(spec.sql, &[&digest, &payload_json])
            .await
            .map_err(|_| AuthError::Unavailable)?;
        let raw: &str = row.try_get(0).map_err(|_| AuthError::Unavailable)?;
        if raw.len() > LIMIT_BYTES {
            return Err(AuthError::Unavailable);
        }
        let data: Value = serde_json::from_str(raw).map_err(|_| AuthError::Unavailable)?;
        tx.commit().await.map_err(|_| AuthError::Unavailable)?;
        match data["status"].as_u64() {
            Some(200) => Ok((data, 200u16)),
            Some(400) => Ok((data, 400u16)),
            Some(401) => Err(AuthError::Denied),
            Some(403) => Ok((json!({"error":"forbidden"}), 403)),
            Some(404) => Ok((data, 404u16)),
            _ => Err(AuthError::Unavailable),
        }
    };

    let timeout = Delay::from(Duration::from_secs(15));
    pin_mut!(call, timeout);
    match select(call, timeout).await {
        Either::Left((Ok((body, status)), _)) => respond(body, status, true),
        Either::Left((Err(e), _)) => fail(e, true),
        _ => fail(AuthError::Unavailable, true),
    }
}
