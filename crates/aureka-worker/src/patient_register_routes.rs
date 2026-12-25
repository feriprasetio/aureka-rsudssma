//! Read-only Patient Register & Care Pattern analytics routes via WORKSHEET_HYPERDRIVE.
//! Mirrors /api/v1/patients/summary and /api/v1/patients/directory using the hashed staff bearer token.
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

pub(crate) const SUMMARY_PATH: &str = "/api/v1/patients/summary";
pub(crate) const DIRECTORY_PATH: &str = "/api/v1/patients/directory";
const BINDING: &str = "WORKSHEET_HYPERDRIVE";
const MAX_BODY: usize = 2048;
const LIMIT_BYTES: usize = 2_097_152;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SummaryInput {
    profile_year: i32,
    #[serde(default)]
    room_id: Option<i64>,
    #[serde(default)]
    month: Option<i32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DirectoryInput {
    profile_year: i32,
    #[serde(default)]
    room_id: Option<i64>,
    #[serde(default)]
    month: Option<i32>,
    #[serde(default)]
    search: String,
    #[serde(default = "default_limit")]
    limit: i32,
    #[serde(default)]
    offset: i32,
}

fn default_limit() -> i32 {
    50
}

pub(crate) fn handles(path: &str) -> bool {
    matches!(path, SUMMARY_PATH | DIRECTORY_PATH)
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
    let is_directory = req.path() == DIRECTORY_PATH;
    let digest = session_digest(&bearer);

    enum QueryKind {
        Summary {
            year: i32,
            room_id: Option<i64>,
            month: Option<i32>,
        },
        Directory {
            year: i32,
            room_id: Option<i64>,
            month: Option<i32>,
            search: String,
            limit: i32,
            offset: i32,
        },
    }

    let kind = if is_directory {
        let Ok(input) = bounded_staff_body::<DirectoryInput>(&mut req, MAX_BODY).await else {
            return fail(AuthError::Invalid, true);
        };
        if !matches!(input.profile_year, 2026 | 2027)
            || !input.room_id.is_none_or(|r| (1..=38).contains(&r))
            || !input.month.is_none_or(|m| (1..=12).contains(&m))
            || input.search.len() > 200
            || input.search.contains('\0')
            || input.offset < 0
        {
            return fail(AuthError::Invalid, true);
        }
        QueryKind::Directory {
            year: input.profile_year,
            room_id: input.room_id,
            month: input.month,
            search: input.search,
            limit: input.limit.clamp(1, 200),
            offset: input.offset.max(0),
        }
    } else {
        let Ok(input) = bounded_staff_body::<SummaryInput>(&mut req, MAX_BODY).await else {
            return fail(AuthError::Invalid, true);
        };
        if !matches!(input.profile_year, 2026 | 2027)
            || !input.room_id.is_none_or(|r| (1..=38).contains(&r))
            || !input.month.is_none_or(|m| (1..=12).contains(&m))
        {
            return fail(AuthError::Invalid, true);
        }
        QueryKind::Summary {
            year: input.profile_year,
            room_id: input.room_id,
            month: input.month,
        }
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
        let row = match &kind {
            QueryKind::Summary {
                year,
                room_id,
                month,
            } => tx
                .query_one(
                    "SELECT aureka_worksheets.patient_register_summary($1::text,$2::integer,$3::bigint,$4::integer)::text",
                    &[&digest, year, room_id, month],
                )
                .await
                .map_err(|_| AuthError::Unavailable)?,
            QueryKind::Directory {
                year,
                room_id,
                month,
                search,
                limit,
                offset,
            } => tx
                .query_one(
                    "SELECT aureka_worksheets.patient_register_directory($1::text,$2::integer,$3::bigint,$4::integer,$5::text,$6::integer,$7::integer)::text",
                    &[&digest, year, room_id, month, search, limit, offset],
                )
                .await
                .map_err(|_| AuthError::Unavailable)?,
        };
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
