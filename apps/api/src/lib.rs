#![forbid(unsafe_code)]

pub mod auth;
pub mod computation;
pub mod quality_repository;
pub mod native_auth;

use std::time::Duration;

use aureka_contracts::{HealthStatus, ServiceHealth};
use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use sqlx::{PgPool, postgres::PgPoolOptions};

pub async fn connect_pool(url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(3))
        .connect(url)
        .await
}

pub fn router(pool: PgPool) -> Router {
    Router::new()
        .route("/healthz", get(liveness))
        .route("/readyz", get(readiness))
        .with_state(pool)
}

async fn liveness() -> Json<ServiceHealth> {
    Json(ServiceHealth {
        status: HealthStatus::Ok,
    })
}

async fn readiness(State(pool): State<PgPool>) -> (StatusCode, Json<ServiceHealth>) {
    let result = tokio::time::timeout(
        Duration::from_secs(3),
        sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&pool),
    )
    .await;
    let (code, status) = if matches!(result, Ok(Ok(1))) {
        (StatusCode::OK, HealthStatus::Ok)
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, HealthStatus::Unavailable)
    };
    (code, Json(ServiceHealth { status }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    #[tokio::test]
    async fn liveness_does_not_require_database_and_unknown_route_is_denied() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/aureka_synthetic")
            .unwrap();
        let app = router(pool);
        for (uri, status) in [
            ("/healthz", StatusCode::OK),
            ("/api/patients", StatusCode::NOT_FOUND),
        ] {
            let response = app
                .clone()
                .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), status);
        }
    }

    #[tokio::test]
    async fn closed_pool_reports_unavailable_without_details() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/aureka_synthetic")
            .unwrap();
        pool.close().await;
        let response = router(pool)
            .oneshot(
                Request::builder()
                    .uri("/readyz")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        assert_eq!(body.as_ref(), br#"{"status":"unavailable"}"#);
    }
}
