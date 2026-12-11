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
    // Native authentication is explicitly gated until RLS and session
    // compatibility pass. Never initialize the legacy provider accidentally.
    match env::var("AUREKA_AUTH_MODE").as_deref() {
        Ok("native") => {
            if staging_reads
                || env::var_os("AUREKA_AUTH_ORIGIN").is_some()
                || env::var_os("AUREKA_AUTH_PUBLISHABLE_KEY").is_some()
            {
                return Err("Native mode forbids legacy auth configuration");
            }
            if !addr.ip().is_loopback() {
                return Err("Native candidate must bind loopback until release gates pass");
            }
            let auth_url = env::var("AUREKA_NATIVE_AUTH_DATABASE_URL")
                .map_err(|_| "Dedicated native auth database URL required")?;
            let auth_pool = aureka_api::connect_pool(&auth_url)
                .await
                .map_err(|_| "Native authentication database unavailable")?;
            let safe=sqlx::query_scalar::<_,bool>("SELECT current_user='aureka_native_auth_runtime' AND NOT rolsuper AND NOT rolbypassrls FROM pg_roles WHERE rolname=current_user")
                .fetch_one(&auth_pool).await.map_err(|_|"Native authentication role unavailable")?;
            if !safe {
                return Err("Native authentication requires restricted role");
            }
            router = router.merge(aureka_api::native_auth::http::routes(
                aureka_api::native_auth::NativeAuth::new(auth_pool),
            ));
        }
        Ok("legacy-staging") if addr.ip().is_loopback() => {
            let origin =
                env::var("AUREKA_AUTH_ORIGIN").map_err(|_| "Legacy staging origin missing")?;
            let key = env::var("AUREKA_AUTH_PUBLISHABLE_KEY")
                .map_err(|_| "Legacy staging key missing")?;
            let auth = aureka_api::auth::AuthClient::new(&origin, &key)
                .map_err(|_| "Invalid legacy staging auth")?;
            if staging_reads {
                router = router.merge(aureka_api::auth::quality::routes(auth.clone()));
                router = router.merge(aureka_api::auth::staging_session::routes(auth.clone()));
            }
            router = router.merge(aureka_api::auth::routes(auth));
        }
        Err(env::VarError::NotPresent)
            if !staging_reads
                && env::var_os("AUREKA_AUTH_ORIGIN").is_none()
                && env::var_os("AUREKA_AUTH_PUBLISHABLE_KEY").is_none() => {}
        _ => return Err("Explicit supported auth mode required"),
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
