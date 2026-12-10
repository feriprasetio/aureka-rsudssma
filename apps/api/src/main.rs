#![forbid(unsafe_code)]

use std::{env, net::SocketAddr, process::ExitCode};

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), &'static str> {
    let url = env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is required")?;
    let addr: SocketAddr = env::var("AUREKA_BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3000".to_owned())
        .parse()
        .map_err(|_| "Invalid bind address")?;
    let pool = aureka_api::connect_pool(&url)
        .await
        .map_err(|_| "Database connection failed")?;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|_| "Bind failed")?;
    let mut router = aureka_api::router(pool);
    let staging_reads = match env::var("AUREKA_ENABLE_STAGING_QUALITY_READS") {
        Ok(flag) if flag == "1" && addr.ip().is_loopback() => true,
        Err(env::VarError::NotPresent) => false,
        _ => return Err("Staging reads require explicit opt-in and loopback"),
    };
    match (
        env::var("AUREKA_AUTH_ORIGIN"),
        env::var("AUREKA_AUTH_PUBLISHABLE_KEY"),
    ) {
        (Ok(origin), Ok(key)) => {
            let auth = aureka_api::auth::AuthClient::new(&origin, &key)
                .map_err(|_| "Invalid authentication configuration")?;
            if staging_reads {
                router = router.merge(aureka_api::auth::quality::routes(auth.clone()));
                router = router.merge(aureka_api::auth::staging_session::routes(auth.clone()));
            }
            router = router.merge(aureka_api::auth::routes(auth));
        }
        (Err(env::VarError::NotPresent), Err(env::VarError::NotPresent)) if !staging_reads => {}
        _ => return Err("Authentication configuration must be provided together"),
    }
    match env::var("AUREKA_ENABLE_SYNTHETIC_COMPUTE") {
        Ok(flag) if flag == "1" => {
            if !addr.ip().is_loopback() || env::var_os("AUREKA_AUTH_ORIGIN").is_some() {
                return Err("Synthetic compute requires loopback and no auth configuration");
            }
            router = router.merge(aureka_api::computation::routes());
        }
        Err(env::VarError::NotPresent) => {}
        _ => return Err("Invalid synthetic compute configuration"),
    }
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|_| "HTTP server failed")
}
