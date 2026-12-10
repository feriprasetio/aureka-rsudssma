#![forbid(unsafe_code)]

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use tower::ServiceExt;

#[tokio::test]
#[ignore = "requires isolated synthetic PostgreSQL service; explicitly run in CI"]
async fn ready_with_synthetic_database() {
    let url = std::env::var("AUREKA_TEST_DATABASE_URL").expect("CI test database required");
    let options: sqlx::postgres::PgConnectOptions = url.parse().expect("valid test URL");
    assert_eq!(options.get_database(), Some("aureka_synthetic"));
    assert!(matches!(options.get_host(), "localhost" | "127.0.0.1"));
    let pool = aureka_api::connect_pool(&url).await.unwrap();
    let response = aureka_api::router(pool)
        .oneshot(
            Request::builder()
                .uri("/readyz")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}
