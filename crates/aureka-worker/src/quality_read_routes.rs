//! Disabled-by-default candidate transport for the authorized read model.
use crate::{
    native_auth_routes::{ORIGIN, bounded_staff_body, connect_binding, respond, token},
    quality::{ReadError, read_bundle_opaque},
    quality_read_contract::Input,
};
use futures_util::{
    future::{Either, select},
    pin_mut,
};
use serde_json::{Value, json};
use std::time::Duration;
use worker::{Delay, Env, Method, Request, Response, Result};

pub(crate) async fn dispatch(mut req: Request, env: &Env) -> Result<Response> {
    let origin = req.headers().get("Origin")?;
    let cors = origin.as_deref() == Some(ORIGIN);
    if !cors || req.headers().get("Cookie")?.is_some() {
        return respond(json!({"error":"origin_or_request_not_allowed"}), 403, false);
    }
    if req.url()?.query().is_some() {
        return respond(json!({"error":"invalid_request"}), 400, cors);
    }
    if req.method() == Method::Options {
        return crate::native_auth_routes::preflight(cors);
    }
    if req.method() != Method::Post {
        return respond(json!({"error":"method_not_allowed"}), 405, cors);
    }
    if env
        .var("AUREKA_QUALITY_READ_ENABLED")
        .ok()
        .map(|v| v.to_string())
        .as_deref()
        != Some("1")
    {
        return respond(json!({"error":"unavailable"}), 503, cors);
    }
    let Ok(bearer) = token(&req) else {
        return respond(json!({"error":"unauthorized"}), 401, cors);
    };
    let Ok(input) = bounded_staff_body::<Input>(&mut req, 2048).await else {
        return respond(json!({"error":"invalid_request"}), 400, cors);
    };
    if !input.valid() {
        return respond(json!({"error":"invalid_request"}), 400, cors);
    }
    let read = async {
        let binding = env
            .hyperdrive("QUALITY_READ_HYPERDRIVE")
            .map_err(|_| ReadError::Unavailable)?;
        if binding.user() != "aureka_native_quality_runtime" || binding.database() != "neondb" {
            return Err(ReadError::Unavailable);
        }
        let mut client = connect_binding(env, "QUALITY_READ_HYPERDRIVE")
            .await
            .map_err(|_| ReadError::Unavailable)?;
        let bundle = read_bundle_opaque(
            &mut client,
            &bearer,
            input.room_id,
            input.year,
            input.after.as_deref(),
            input.limit,
        )
        .await?;
        serde_json::to_value(bundle).map_err(|_| ReadError::Unavailable)
    };
    let timer = Delay::from(Duration::from_secs(25));
    pin_mut!(read, timer);
    let result: std::result::Result<Value, ReadError> = match select(read, timer).await {
        Either::Left((value, _)) => value,
        Either::Right((_, _)) => Err(ReadError::Unavailable),
    };
    match result {
        Ok(value) => respond(value, 200, cors),
        Err(ReadError::InvalidScope) => respond(json!({"error":"invalid_request"}), 400, cors),
        Err(ReadError::Denied) => respond(json!({"error":"forbidden"}), 403, cors),
        Err(ReadError::Unavailable) => respond(json!({"error":"unavailable"}), 503, cors),
    }
}
