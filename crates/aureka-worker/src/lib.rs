#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
mod edge {
    use tokio_postgres::config::SslMode;
    use worker::{postgres_tls::PassthroughTls, *};

    async fn readiness(env: &Env) -> Result<bool> {
        let binding = env.hyperdrive("HYPERDRIVE")?;
        let socket = Socket::builder()
            .secure_transport(SecureTransport::StartTls)
            .connect(binding.host(), binding.port())?;
        let mut config = binding.connection_string()
            .parse::<tokio_postgres::Config>()
            .map_err(|_| Error::RustError("database configuration unavailable".into()))?;
        config.ssl_mode(SslMode::Require);
        let (mut client, connection) = config.connect_raw(socket, PassthroughTls)
            .await
            .map_err(|_| Error::RustError("database unavailable".into()))?;
        wasm_bindgen_futures::spawn_local(async move {
            // Do not log wire errors, connection strings or credentials.
            let _ = connection.await;
        });

        // Readiness never reads business data or impersonates an authenticated user.
        // The only database operation is an anonymous transaction-local probe.
        let tx = client.transaction().await
            .map_err(|_| Error::RustError("database unavailable".into()))?;
        let ok = async {
            tx.batch_execute("SET LOCAL statement_timeout = '3s'; SET LOCAL row_security = on;").await?;
            tx.batch_execute("SELECT set_config('request.jwt.claims', '{}', true), set_config('app.current_user_id', '', true), set_config('app.current_unit_id', '', true), set_config('app.current_role', '', true);").await?;
            let rows = tx.simple_query("SELECT 1 FROM pg_roles WHERE rolname = current_user AND NOT rolsuper AND NOT rolbypassrls").await?;
            Ok::<bool, tokio_postgres::Error>(rows.iter().any(|r| matches!(r, tokio_postgres::SimpleQueryMessage::Row(_))))
        }.await;
        match ok {
            Ok(true) => {
                tx.commit().await.map_err(|_| Error::RustError("database unavailable".into()))?;
                Ok(true)
            }
            _ => {
                let _ = tx.rollback().await;
                Ok(false)
            }
        }
    }

    fn reply(body: &'static str, status: u16) -> Result<Response> {
        let mut response = Response::ok(body)?.with_status(status);
        response.headers_mut().set("Content-Type", "application/json")?;
        response.headers_mut().set("Cache-Control", "no-store")?;
        response.headers_mut().set("X-Content-Type-Options", "nosniff")?;
        Ok(response)
    }

    #[event(fetch)]
    async fn main(req: Request, env: Env, _ctx: Context) -> Result<Response> {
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
