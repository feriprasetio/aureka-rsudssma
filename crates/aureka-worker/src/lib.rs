#![forbid(unsafe_code)]

pub mod access_token;
#[cfg(target_arch = "wasm32")]
mod native_auth;
#[cfg(target_arch = "wasm32")]
mod native_auth_routes;
#[cfg(target_arch = "wasm32")]
mod nara_provider;
#[cfg(target_arch = "wasm32")]
mod nara_routes;
#[cfg(target_arch = "wasm32")]
mod quality_source_queries;
#[cfg(target_arch = "wasm32")]
mod quality_calculator_routes;
#[cfg(target_arch = "wasm32")]
mod document_ingest_routes;

#[cfg(any(target_arch = "wasm32", test))]
pub mod identity;
#[cfg(any(target_arch = "wasm32", test))]
pub mod quality;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod quality_integration_tests;

#[cfg(target_arch = "wasm32")]
mod edge {
    use tokio_postgres::config::SslMode;
    use worker::{postgres_tls::PassthroughTls, *};

    const CLEAR_CONTEXT: &str = include_str!("clear_probe_context.sql");
    const READY_PROBE: &str = include_str!("readiness_probe.sql");

    async fn readiness(env: &Env) -> Result<bool> {
        let binding = env.hyperdrive("HYPERDRIVE")?;
        let socket = Socket::builder()
            .secure_transport(SecureTransport::StartTls)
            .connect(binding.host(), binding.port())?;
        let mut config = binding
            .connection_string()
            .parse::<tokio_postgres::Config>()
            .map_err(|_| Error::RustError("database configuration unavailable".into()))?;
        config.ssl_mode(SslMode::Require);
        let (mut client, connection) = config
            .connect_raw(socket, PassthroughTls)
            .await
            .map_err(|_| Error::RustError("database unavailable".into()))?;
        wasm_bindgen_futures::spawn_local(async move {
            // Never log wire errors, connection strings or credentials.
            let _ = connection.await;
        });

        // Only the dedicated synthetic probe table; no identity or business data.
        let tx = client
            .build_transaction()
            .read_only(true)
            .start()
            .await
            .map_err(|_| Error::RustError("database unavailable".into()))?;
        let ok = async {
            tx.batch_execute(CLEAR_CONTEXT).await?;
            let row = tx.query_one(READY_PROBE, &[]).await?;
            row.try_get::<_, bool>(0)
        }
        .await;
        // A probe never persists session settings or writes, even on success.
        let rolled_back = tx.rollback().await.is_ok();
        Ok(matches!(ok, Ok(true)) && rolled_back)
    }

    fn reply(body: &'static str, status: u16) -> Result<Response> {
        let mut response = Response::ok(body)?.with_status(status);
        response
            .headers_mut()
            .set("Content-Type", "application/json")?;
        response.headers_mut().set("Cache-Control", "no-store")?;
        response
            .headers_mut()
            .set("X-Content-Type-Options", "nosniff")?;
        Ok(response)
    }

    #[event(fetch)]
    async fn main(req: Request, env: Env, _ctx: Context) -> Result<Response> {
        if crate::document_ingest_routes::handles(&req.path()) {
            return crate::document_ingest_routes::dispatch(req,&env).await;
        }
        if crate::quality_calculator_routes::handles(&req.path()) {
            return crate::quality_calculator_routes::dispatch(req,&env).await;
        }
        if crate::nara_routes::handles(&req.path()) {
            return crate::nara_routes::dispatch(req,&env).await;
        }
        if crate::native_auth_routes::handles(&req.path()) {
            return crate::native_auth_routes::dispatch(req, &env).await;
        }
        match (req.method(), req.path().as_str()) {
            (Method::Get, "/healthz") => reply(r#"{"status":"ok"}"#, 200),
            (Method::Get, "/readyz") => match readiness(&env).await {
                Ok(true) => reply(r#"{"status":"ok"}"#, 200),
                _ => reply(r#"{"status":"unavailable"}"#, 503),
            },
            // No auth, R2, AI or clinical endpoints until parity/RLS gates pass.
            _ => reply(r#"{"error":"not_found"}"#, 404),
        }
    }
}
