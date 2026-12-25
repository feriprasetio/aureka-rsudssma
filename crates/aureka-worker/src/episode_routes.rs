//! The gateway forwards the opaque staff session, never an actor or a role.
//! A dedicated, uncached binding can execute only the session-scoped draft RPC.
use crate::native_auth::AuthError;
use crate::native_auth_routes::{
    ORIGIN, bounded_staff_body, connect_binding, fail, respond, token,
};
use aureka_engine::episode::{MAX_BODY_BYTES, Request as Input};
use futures_util::{
    future::{Either, select},
    pin_mut,
};
use serde_json::{Value, json};
use std::time::Duration;
use worker::{Delay, Env, Method, Request, Response, Result};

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
    if env
        .var("AUREKA_EPISODE_DRAFTS_ENABLED")
        .ok()
        .map(|s| s.to_string())
        .as_deref()
        != Some("1")
    {
        return fail(AuthError::Unavailable, true);
    }
    let Ok(bearer) = token(&req) else {
        return fail(AuthError::Denied, true);
    };
    let digest = crate::native_auth_routes::session_digest(&bearer);
    let Ok(input) = bounded_staff_body::<Input>(&mut req, MAX_BODY_BYTES).await else {
        return fail(AuthError::Invalid, true);
    };
    if !input.valid()
        || input
            .save
            .as_ref()
            .is_some_and(|d| !crate::quality::valid_cursor(&d.id))
    {
        return fail(AuthError::Invalid, true);
    }
    let call = async {
        if !env
            .rate_limiter("EPISODE_RATE_LIMITER")
            .map_err(|_| AuthError::Unavailable)?
            .limit(format!("episode:{digest}"))
            .await
            .map_err(|_| AuthError::Unavailable)?
            .success
        {
            return Err(AuthError::Limited);
        }
        let binding = env
            .hyperdrive("EPISODE_HYPERDRIVE")
            .map_err(|_| AuthError::Unavailable)?;
        if binding.user() != "aureka_episode_runtime" || binding.database() != "neondb" {
            return Err(AuthError::Unavailable);
        }
        let mut client = connect_binding(env, "EPISODE_HYPERDRIVE").await?;
        let tx = client
            .transaction()
            .await
            .map_err(|_| AuthError::Unavailable)?;
        if !crate::static_check(&tx,"SELECT current_user='aureka_episode_runtime' AND current_database()='neondb' AND NOT rolsuper AND NOT rolbypassrls FROM pg_roles WHERE rolname=current_user").await{
            return Err(AuthError::Unavailable)
        }
        let save = input.save.as_ref().map(|d| json!(d).to_string());
        let year = input.effective_year();
        let row = tx
            .query_one(
                "SELECT aureka_quality.episode_draft($1,$2,$3::text::jsonb,$4::integer)::text",
                &[&digest, &i64::from(input.room), &save, &year],
            )
            .await
            .map_err(|_| AuthError::Unavailable)?;
        let raw: &str = row.try_get(0).map_err(|_| AuthError::Unavailable)?;
        if raw.len() > 524288 {
            return Err(AuthError::Unavailable);
        }
        let mut value: Value = serde_json::from_str(raw).map_err(|_| AuthError::Unavailable)?;
        match value["status"].as_u64() {
            Some(200) if value["room"] == input.room => {
                if let Some(draft) = &input.save {
                    if value["id"] != draft.id
                        || value["revision"] != draft.revision + 1
                        || !draft.eligible(&value["checks"])
                    {
                        tx.rollback().await.map_err(|_| AuthError::Unavailable)?;
                        return Err(AuthError::Invalid);
                    }
                    value
                        .as_object_mut()
                        .ok_or(AuthError::Unavailable)?
                        .remove("checks");
                }
                tx.commit().await.map_err(|_| AuthError::Unavailable)?;
                Ok((value, 200))
            }
            Some(400) => Err(AuthError::Invalid),
            Some(403) => Ok((json!({"error":"forbidden"}), 403)),
            Some(409) => Ok((json!({"error":"revision_conflict"}), 409)),
            _ => Err(AuthError::Unavailable),
        }
    };
    let timeout = Delay::from(Duration::from_secs(20));
    pin_mut!(call, timeout);
    match select(call, timeout).await {
        Either::Left((Ok((body, status)), _)) => respond(body, status, true),
        Either::Left((Err(e), _)) => fail(e, true),
        _ => fail(AuthError::Unavailable, true),
    }
}
