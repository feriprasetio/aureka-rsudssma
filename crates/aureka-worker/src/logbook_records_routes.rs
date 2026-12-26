//! Scoped, paginated logbook records reader via WORKSHEET_HYPERDRIVE.
//! Calls aureka_worksheets.list_logbook_records with the hashed staff bearer token.
use crate::native_auth::AuthError;
use crate::native_auth_routes::{
    ORIGIN, bounded_staff_body, connect_binding, fail, respond, session_digest, token,
};
use futures_util::future::{Either, select};
use futures_util::pin_mut;
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;
use worker::{Delay, Env, Method, Request, Response, Result};

pub(crate) const PATH: &str = "/api/v1/quality/logbook-records";
const BINDING: &str = "WORKSHEET_HYPERDRIVE";
const MAX_BODY: usize = 2048;
const LIMIT_BYTES: usize = 2_097_152;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListInput {
    room_id: i64,
    profile_year: i32,
    #[serde(default)]
    search: String,
    #[serde(default = "default_limit")]
    limit: i32,
    #[serde(default)]
    offset: i32,
    #[serde(default)]
    month: Option<i32>,
}

fn default_limit() -> i32 {
    100
}

pub(crate) async fn dispatch(mut req: Request, env: &Env) -> Result<Response> {
    if req.headers().get("Origin")?.as_deref() != Some(ORIGIN)
        || req.headers().get("Cookie")?.is_some()
        || req.url()?.query().is_some()
    {
        return respond(json!({"error":"forbidden"}), 403, false);
    }
    if req.method() == Method::Options {
        return crate::native_auth_routes::preflight(true);
    }
    if req.method() != Method::Post {
        return respond(json!({"error":"forbidden"}), 403, false);
    }
    let Ok(bearer) = token(&req) else {
        return fail(AuthError::Denied, true);
    };
    let Ok(input) = bounded_staff_body::<ListInput>(&mut req, MAX_BODY).await else {
        return fail(AuthError::Invalid, true);
    };
    if !(1..=38).contains(&input.room_id)
        || !matches!(input.profile_year, 2026 | 2027)
        || input.search.len() > 200
        || input.search.contains('\0')
        || input.offset < 0
        || !input.month.is_none_or(|m| (1..=12).contains(&m))
    {
        return fail(AuthError::Invalid, true);
    }
    let limit = input.limit.clamp(1, 200);
    let offset = input.offset.max(0);
    let digest = session_digest(&bearer);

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
            .read_only(true)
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
            .query_one(
                "SELECT aureka_worksheets.list_logbook_records($1::text,$2::bigint,$3::integer,$4::text,$5::integer,$6::integer,$7::integer)::text",
                &[
                    &digest,
                    &input.room_id,
                    &input.profile_year,
                    &input.search,
                    &limit,
                    &offset,
                    &input.month,
                ],
            )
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
            Some(400) => Err(AuthError::Invalid),
            Some(401) => Err(AuthError::Denied),
            Some(403) => Ok((json!({"error":"forbidden"}), 403)),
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
