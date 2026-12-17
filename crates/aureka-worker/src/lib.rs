#![forbid(unsafe_code)]

#[cfg(test)]
mod storage_authorization;
#[cfg(test)]
mod storage_contract;

pub mod access_token;
#[cfg(target_arch = "wasm32")]
mod document_ingest_routes;
#[cfg(target_arch = "wasm32")]
mod firebase_auth_routes;
#[cfg(target_arch = "wasm32")]
mod firebase_identity;
#[cfg(target_arch = "wasm32")]
mod firebase_password;
#[cfg(target_arch = "wasm32")]
mod firebase_workspace_session;
#[cfg(any(target_arch = "wasm32", test))]
mod gateway_identity;
#[cfg(target_arch = "wasm32")]
mod managed_auth_routes;
#[cfg(target_arch = "wasm32")]
mod nara_provider;
#[cfg(target_arch = "wasm32")]
mod nara_routes;
#[cfg(target_arch = "wasm32")]
mod native_auth;
#[cfg(target_arch = "wasm32")]
mod native_auth_routes;
#[cfg(any(target_arch = "wasm32", test))]
mod neon_token;
#[cfg(any(target_arch = "wasm32", test))]
mod pmkp_report;
#[cfg(target_arch = "wasm32")]
mod pmkp_scheduled;
#[cfg(target_arch = "wasm32")]
mod quality_calculator_routes;
#[cfg(any(target_arch = "wasm32", test))]
mod quality_http_contract;
#[cfg(any(target_arch = "wasm32", test))]
mod quality_read_contract;
#[cfg(target_arch = "wasm32")]
mod quality_read_routes;
#[cfg(target_arch = "wasm32")]
mod quality_source_queries;
#[cfg(any(target_arch = "wasm32", test))]
mod request_body;
#[cfg(target_arch = "wasm32")]
mod supabase_identity;

#[cfg(any(target_arch = "wasm32", test))]
pub mod identity;
#[cfg(any(target_arch = "wasm32", test))]
pub mod quality;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod quality_integration_tests;

#[cfg(all(target_arch = "wasm32", feature = "ci-workerd-quality"))]
mod workerd_quality_ci;

#[cfg(all(target_arch = "wasm32", feature = "ci-workerd-quality"))]
mod workerd_r2_ci;

#[cfg(target_arch = "wasm32")]
mod edge {
    use tokio_postgres::config::SslMode;
    use worker::*;

    const CLEAR_CONTEXT: &str = include_str!("clear_probe_context.sql");
    const READY_PROBE: &str = include_str!("readiness_probe.sql");

    async fn readiness(env: &Env) -> Result<bool> {
        let binding = env.hyperdrive("HYPERDRIVE")?;
        #[cfg(not(feature = "ci-local-pg"))]
        if binding.user() != "aureka_readiness_runtime" || binding.database() != "neondb" {
            return Ok(false);
        }
        let mut config = binding
            .connection_string()
            .parse::<tokio_postgres::Config>()
            .map_err(|_| Error::RustError("database configuration unavailable".into()))?;
        #[cfg(not(feature = "ci-local-pg"))]
        let (mut client, connection) = {
            // Use the private binding socket, not a direct origin connection.
            // Hyperdrive enforces TLS on its separate connection to Neon.
            let socket = binding.connect()?;
            config.ssl_mode(SslMode::Disable);
            config
                .connect_raw(socket, tokio_postgres::NoTls)
                .await
                .map_err(|_| Error::RustError("database unavailable".into()))?
        };
        #[cfg(feature = "ci-local-pg")]
        let (mut client, connection) = {
            // This fixture-only branch cannot be enabled in the default artifact.
            // Wrangler resolves a virtual Hyperdrive host to the CI loopback URL.
            if env
                .var("AUREKA_CI_LOCAL_PG")
                .ok()
                .map(|v| v.to_string())
                .as_deref()
                != Some("aureka-ci-local-probe-v1")
                || binding.database() != "aureka_ci"
                || binding.user() != "aureka_ci_workerd_probe"
            {
                console_log!("local readiness fixture gate rejected");
                return Err(Error::RustError("local probe unavailable".into()));
            }
            let socket = binding.connect()?;
            config.ssl_mode(SslMode::Disable);
            config
                .connect_raw(socket, tokio_postgres::NoTls)
                .await
                .map_err(|_| {
                    console_log!("local readiness database connection denied");
                    Error::RustError("database unavailable".into())
                })?
        };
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

    pub(super) fn reply(body: &'static str, status: u16) -> Result<Response> {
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
        let path = req.path();
        #[cfg(feature = "ci-local-pg")]
        if path == "/readyz"
            && !req
                .url()
                .ok()
                .is_some_and(|url| url.host_str() == Some("127.0.0.1"))
        {
            return reply(r#"{"status":"unavailable"}"#, 503);
        }
        if crate::document_ingest_routes::handles(&path) {
            return crate::document_ingest_routes::dispatch(req, &env).await;
        }
        if path == crate::quality_read_contract::PATH {
            return crate::quality_read_routes::dispatch(req, &env).await;
        }
        if crate::quality_calculator_routes::handles(&path) {
            return crate::quality_calculator_routes::dispatch(req, &env).await;
        }
        if crate::nara_routes::handles(&path) {
            return crate::nara_routes::dispatch(req, &env).await;
        }
        if crate::firebase_auth_routes::handles(&path) {
            return crate::firebase_auth_routes::dispatch(req, &env).await;
        }
        if crate::managed_auth_routes::handles(&path) {
            return crate::managed_auth_routes::dispatch(req, &env).await;
        }
        if crate::native_auth_routes::handles(&path) {
            return crate::native_auth_routes::dispatch(req, &env).await;
        }
        match (req.method(), path.as_str()) {
            (Method::Get, "/healthz") => reply(r#"{"status":"ok"}"#, 200),
            (Method::Get, "/readyz") => match readiness(&env).await {
                Ok(true) => reply(r#"{"status":"ok"}"#, 200),
                _ => reply(r#"{"status":"unavailable"}"#, 503),
            },
            #[cfg(feature = "ci-workerd-quality")]
            (Method::Get, super::workerd_quality_ci::PATH) => {
                super::workerd_quality_ci::get(&req, &env).await
            }
            #[cfg(feature = "ci-workerd-quality")]
            (Method::Post, super::workerd_r2_ci::PATH) => {
                super::workerd_r2_ci::post(&req, &env).await
            }
            // Additional routes above remain behind explicit release gates.
            _ => reply(r#"{"error":"not_found"}"#, 404),
        }
    }
}
