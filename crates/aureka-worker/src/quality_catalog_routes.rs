//! Same-origin catalog for Pages. Scope comes only from the worksheet RPC.
//! No clinical measurements, URL credentials or caller-selected unit.
use crate::native_auth::AuthError;
use crate::native_auth_routes::{ORIGIN, connect_binding, fail, respond, token};
use futures_util::{
    StreamExt,
    future::{Either, select},
    pin_mut,
};
use serde_json::{Value, json};
use std::time::Duration;
use worker::{Delay, Env, Method, Request, Response, Result};

pub(crate) const PATH: &str = "/api/v1/quality/catalog";
const BINDING: &str = "WORKSHEET_HYPERDRIVE";
const LIMIT: usize = 2_097_152;

fn enabled(env: &Env, key: &str) -> bool {
    env.var(key).is_ok_and(|v| v.to_string() == "1")
}

pub(crate) async fn dispatch(mut req: Request, env: &Env) -> Result<Response> {
    let url = req.url()?;
    let requested_year: Option<i32> = match url.query() {
        None => None,
        Some(q) => {
            if let Some(val) = q.strip_prefix("profile_year=") {
                match val {
                    "2026" => Some(2026),
                    "2027" => Some(2027),
                    _ => return respond(json!({"error":"forbidden"}), 403, false),
                }
            } else {
                return respond(json!({"error":"forbidden"}), 403, false);
            }
        }
    };
    if req.headers().get("Origin")?.as_deref() != Some(ORIGIN)
        || req.headers().get("Cookie")?.is_some()
    {
        return respond(json!({"error":"forbidden"}), 403, false);
    }
    if req.method() == Method::Options {
        return crate::native_auth_routes::preflight(true);
    }
    if req.method() != Method::Post {
        return respond(json!({"error":"forbidden"}), 403, false);
    }
    if !enabled(env, "AUREKA_QUALITY_CATALOG_ENABLED") {
        return fail(AuthError::Unavailable, true);
    }
    let Ok(bearer) = token(&req) else {
        return fail(AuthError::Denied, true);
    };
    if req.headers().get("Content-Encoding")?.is_some()
        || req
            .headers()
            .get("Content-Length")?
            .is_some_and(|v| v != "0")
    {
        return fail(AuthError::Invalid, true);
    }
    let call = async {
        // A body-less POST can arrive as an empty stream in workerd.
        if req.inner().body().is_some() {
            let mut stream = req.stream().map_err(|_| AuthError::Invalid)?;
            while let Some(chunk) = stream.next().await {
                if !chunk.map_err(|_| AuthError::Invalid)?.is_empty() {
                    return Err(AuthError::Invalid);
                }
            }
        }
        let digest = crate::native_auth_routes::session_digest(&bearer);
        if !env
            .rate_limiter("CATALOG_RATE_LIMITER")
            .map_err(|_| AuthError::Unavailable)?
            .limit(format!("catalog:{digest}"))
            .await
            .map_err(|_| AuthError::Unavailable)?
            .success
        {
            return Err(AuthError::Limited);
        }
        let h = env
            .hyperdrive(BINDING)
            .map_err(|_| AuthError::Unavailable)?;
        if h.user() != "aureka_worksheet_runtime" || h.database() != "neondb" {
            return Err(AuthError::Unavailable);
        }
        let mut client = connect_binding(env, BINDING).await?;
        let tx = client
            .build_transaction()
            .read_only(true)
            .start()
            .await
            .map_err(|_| AuthError::Unavailable)?;
        if !crate::static_check(&tx,"SELECT current_database()='neondb' AND current_user='aureka_worksheet_runtime' AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreaterole FROM pg_roles WHERE rolname=current_user").await{
            return Err(AuthError::Unavailable)
        }
        let row = match requested_year {
            Some(year) => tx
                .query_one(
                    "SELECT aureka_worksheets.quality_catalog($1::text,$2::integer)::text",
                    &[&digest, &year],
                )
                .await
                .map_err(|_| AuthError::Unavailable)?,
            None => tx
                .query_one(
                    "SELECT aureka_worksheets.quality_catalog($1::text)::text",
                    &[&digest],
                )
                .await
                .map_err(|_| AuthError::Unavailable)?,
        };
        let raw: &str = row.try_get(0).map_err(|_| AuthError::Unavailable)?;
        if raw.len() > LIMIT {
            return Err(AuthError::Unavailable);
        }
        let mut data: Value = serde_json::from_str(raw).map_err(|_| AuthError::Unavailable)?;
        match data["status"].as_u64() {
            Some(401 | 403) => return Err(AuthError::Denied),
            Some(200) => {}
            _ => return Err(AuthError::Unavailable),
        }
        let mut output = json!({"reports_enabled":enabled(env,"AUREKA_QUALITY_READ_ENABLED")});
        for key in ["rooms", "profiles", "spm", "mappings"] {
            if !data[key].as_array().is_some_and(|a| a.len() <= 5000) {
                return Err(AuthError::Unavailable);
            }
            output[key] = data[key].take();
        }
        if enabled(env, "AUREKA_EPISODE_DRAFTS_ENABLED")
            && env
                .hyperdrive("EPISODE_HYPERDRIVE")
                .is_ok_and(|h| h.user() == "aureka_episode_runtime" && h.database() == "neondb")
            && env.rate_limiter("EPISODE_RATE_LIMITER").is_ok()
        {
            output["episode_drafts"] = json!(true);
        }
        if output.to_string().len() > LIMIT {
            return Err(AuthError::Unavailable);
        }
        tx.commit().await.map_err(|_| AuthError::Unavailable)?;
        Ok(output)
    };
    let timeout = Delay::from(Duration::from_secs(15));
    pin_mut!(call, timeout);
    match select(call, timeout).await {
        Either::Left((Ok(data), _)) => respond(data, 200, true),
        Either::Left((Err(e), _)) => fail(e, true),
        _ => fail(AuthError::Unavailable, true),
    }
}
