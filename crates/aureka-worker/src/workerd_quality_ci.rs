//! Workerd transport verification only; compiled out of the default Worker.
use crate::{
    access_token::SyntheticHs256AccessVerifier,
    quality::{ReadError, read_bundle},
};
use tokio_postgres::config::SslMode;
use worker::{Date, Env, Error, Request, Response, Result};

pub(super) const PATH: &str = "/__ci/workerd-quality";
const ISSUER: &str = "https://quality-fixture.invalid/auth/v1";
const KEY: &[u8; 32] = &[0x2a; 32]; // Same public synthetic vector as the native test.

pub(super) async fn get(req: &Request, env: &Env) -> Result<Response> {
    let reply = super::edge::reply;
    let unavailable = || reply(r#"{"error":"unavailable"}"#, 503);
    let url = req.url()?;
    if url.host_str() != Some("127.0.0.1")
        || env
            .var("AUREKA_CI_WORKERD_QUALITY")
            .ok()
            .map(|v| v.to_string())
            .as_deref()
            != Some("aureka-ci-workerd-quality-v1")
    {
        return reply(r#"{"error":"not_found"}"#, 404);
    }
    match inner(req, env, url.query()).await {
        Ok(response) => Ok(response),
        Err(_) => unavailable(),
    }
}

async fn inner(req: &Request, env: &Env, query: Option<&str>) -> Result<Response> {
    let reply = super::edge::reply;
    // Exactly the two synthetic scopes required for this acceptance check.
    let room = match query {
        Some("room_id=30&year=2027&limit=1") => 30,
        Some("room_id=31&year=2027&limit=1") => 31,
        _ => return reply(r#"{"error":"invalid_request"}"#, 400),
    };
    let verifier = SyntheticHs256AccessVerifier::new(ISSUER, "authenticated", None, KEY, 900)
        .map_err(|_| Error::RustError("fixture unavailable".into()))?;
    let token = req.headers().get("Authorization")?;
    let Some(token) = token.as_deref().and_then(|v| v.strip_prefix("Bearer ")) else {
        return reply(r#"{"error":"unauthenticated"}"#, 401);
    };
    let Ok(claims) = verifier.verify(token, Date::now().as_millis() / 1000) else {
        return reply(r#"{"error":"unauthenticated"}"#, 401);
    };
    let binding = env.hyperdrive("HYPERDRIVE")?;
    if binding.database() != "aureka_ci" || binding.user() != "aureka_ci_worker_runtime" {
        return reply(r#"{"error":"unavailable"}"#, 503);
    }
    let database_error = |_| Error::RustError("fixture database unavailable".into());
    let mut config = binding
        .connection_string()
        .parse::<tokio_postgres::Config>()
        .map_err(database_error)?;
    config.ssl_mode(SslMode::Disable);
    let (mut client, connection) = config
        .connect_raw(binding.connect()?, tokio_postgres::NoTls)
        .await
        .map_err(database_error)?;
    wasm_bindgen_futures::spawn_local(async move {
        let _ = connection.await;
    });
    match read_bundle(&mut client, &claims, room, 2027, None, 1).await {
        Ok(body) => {
            let mut response = Response::from_json(&body)?;
            response.headers_mut().set("Cache-Control", "no-store")?;
            response
                .headers_mut()
                .set("X-Content-Type-Options", "nosniff")?;
            Ok(response)
        }
        Err(ReadError::InvalidScope) => reply(r#"{"error":"invalid_request"}"#, 400),
        Err(ReadError::Denied) => reply(r#"{"error":"forbidden"}"#, 403),
        Err(ReadError::Unavailable) => reply(r#"{"error":"unavailable"}"#, 503),
    }
}
