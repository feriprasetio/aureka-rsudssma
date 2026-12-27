#![forbid(unsafe_code)]

#[cfg(test)]
mod storage_authorization;
#[cfg(test)]
mod storage_contract;

pub mod access_token;
#[cfg(target_arch = "wasm32")]
mod accreditation_export_routes;
#[cfg(target_arch = "wasm32")]
mod approval_cert_routes;
#[cfg(target_arch = "wasm32")]
mod clinical_routes;
#[cfg(target_arch = "wasm32")]
mod comms_routes;
#[cfg(target_arch = "wasm32")]
mod dashboard_routes;
#[cfg(target_arch = "wasm32")]
mod diklat_gov_exec_routes;
#[cfg(target_arch = "wasm32")]
mod document_ingest_routes;
#[cfg(target_arch = "wasm32")]
mod episode_routes;
#[cfg(any(target_arch = "wasm32", test))]
mod gateway_identity;
#[cfg(target_arch = "wasm32")]
mod incident_routes;
#[cfg(target_arch = "wasm32")]
mod logbook_records_routes;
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
#[cfg(target_arch = "wasm32")]
mod patient_register_routes;
#[cfg(target_arch = "wasm32")]
mod pmkp_ops_routes;
#[cfg(any(target_arch = "wasm32", test))]
mod pmkp_report;
#[cfg(target_arch = "wasm32")]
mod pmkp_scheduled;
#[cfg(target_arch = "wasm32")]
mod public_portal_routes;
#[cfg(target_arch = "wasm32")]
mod quality_calculator_routes;
#[cfg(target_arch = "wasm32")]
mod quality_catalog_routes;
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
mod safety_survey_routes;
#[cfg(target_arch = "wasm32")]
mod security_audit_routes;
#[cfg(target_arch = "wasm32")]
mod settings_routes;
#[cfg(target_arch = "wasm32")]
mod settings_v2_routes;
#[cfg(target_arch = "wasm32")]
mod validation_import_routes;
#[cfg(target_arch = "wasm32")]
mod workspace_rpc;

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

// Fixed, parameter-free checks only. Require one PostgreSQL boolean and
// completion of exactly one SELECT. Never interpolate request values.
#[cfg(target_arch = "wasm32")]
async fn static_check(client: &impl tokio_postgres::GenericClient, sql: &'static str) -> bool {
    use tokio_postgres::SimpleQueryMessage::{CommandComplete, Row, RowDescription};
    let Ok(messages) = client.simple_query(sql).await else {
        return false;
    };
    matches!(
        messages.as_slice(),
        [RowDescription(_), Row(row), CommandComplete(1)]
            if row.len() == 1 && row.get(0) == Some("t")
    )
}

#[cfg(target_arch = "wasm32")]
mod edge {
    use tokio_postgres::config::SslMode;
    use worker::*;

    fn unavailable(stage: &str) -> Error {
        console_error!("AUREKA readiness unavailable at {}", stage);
        Error::RustError("database unavailable".into())
    }

    const CLEAR_CONTEXT: &str = include_str!("clear_probe_context.sql");
    const READY_PROBE: &str = include_str!("readiness_probe.sql");

    async fn readiness(env: &Env) -> Result<bool> {
        let binding = env
            .hyperdrive("HYPERDRIVE")
            .map_err(|_| unavailable("binding"))?;
        let mut config = binding
            .connection_string()
            .parse::<tokio_postgres::Config>()
            .map_err(|_| Error::RustError("database configuration unavailable".into()))?;
        #[cfg(not(feature = "ci-local-pg"))]
        let (mut client, connection) = {
            // Use the private binding socket, not a direct origin connection.
            // Hyperdrive enforces TLS on its separate connection to Neon.
            let socket = binding.connect().map_err(|_| unavailable("socket"))?;
            config.ssl_mode(SslMode::Disable);
            config
                .connect_raw(socket, tokio_postgres::NoTls)
                .await
                .map_err(|_| unavailable("connect"))?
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
            let socket = binding.connect().map_err(|_| unavailable("socket"))?;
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
            .map_err(|_| unavailable("begin"))?;
        let ok = async {
            // Verify the actual PostgreSQL principal inside the same transaction.
            #[cfg(not(feature = "ci-local-pg"))]
            if !crate::static_check(
                &tx,
                "SELECT current_user='aureka_readiness_runtime' AND current_database()='neondb'",
            )
            .await
            {
                return Err(unavailable("principal"));
            }
            tx.batch_execute(CLEAR_CONTEXT)
                .await
                .map_err(|_| unavailable("context"))?;
            if !crate::static_check(&tx, READY_PROBE).await {
                return Err(unavailable("probe"));
            }
            Ok(true)
        }
        .await;
        tx.rollback().await.map_err(|_| unavailable("rollback"))?;
        ok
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
        if path == crate::quality_catalog_routes::PATH {
            return crate::quality_catalog_routes::dispatch(req, &env).await;
        }
        if path == crate::logbook_records_routes::PATH {
            return crate::logbook_records_routes::dispatch(req, &env).await;
        }
        if crate::patient_register_routes::handles(&path) {
            return crate::patient_register_routes::dispatch(req, &env).await;
        }
        if crate::dashboard_routes::handles(&path) {
            return crate::dashboard_routes::dispatch(req, &env).await;
        }
        if crate::clinical_routes::handles(&path) {
            return crate::clinical_routes::dispatch(req, &env).await;
        }
        if crate::pmkp_ops_routes::handles(&path) {
            return crate::pmkp_ops_routes::dispatch(req, &env).await;
        }
        if crate::diklat_gov_exec_routes::handles(&path) {
            return crate::diklat_gov_exec_routes::dispatch(req, &env).await;
        }
        if crate::settings_routes::handles(&path) {
            return crate::settings_routes::dispatch(req, &env).await;
        }
        if crate::settings_v2_routes::handles(&path) {
            return crate::settings_v2_routes::dispatch(req, &env).await;
        }
        if crate::validation_import_routes::handles(&path) {
            return crate::validation_import_routes::dispatch(req, &env).await;
        }
        if crate::public_portal_routes::handles(&path) {
            return crate::public_portal_routes::dispatch(req, &env).await;
        }
        if crate::approval_cert_routes::handles(&path) {
            return crate::approval_cert_routes::dispatch(req, &env).await;
        }
        if crate::security_audit_routes::handles(&path) {
            return crate::security_audit_routes::dispatch(req, &env).await;
        }
        if crate::accreditation_export_routes::handles(&path) {
            return crate::accreditation_export_routes::dispatch(req, &env).await;
        }
        if crate::comms_routes::handles(&path) {
            return crate::comms_routes::dispatch(req, &env).await;
        }
        if path == aureka_engine::episode::PATH {
            return crate::episode_routes::dispatch(req, &env).await;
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
        if crate::managed_auth_routes::handles(&path) {
            return crate::managed_auth_routes::dispatch(req, &env).await;
        }
        if crate::incident_routes::handles(&path) {
            return crate::incident_routes::dispatch(req, &env).await;
        }
        if crate::safety_survey_routes::handles(&path) {
            return crate::safety_survey_routes::dispatch(req, &env).await;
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
