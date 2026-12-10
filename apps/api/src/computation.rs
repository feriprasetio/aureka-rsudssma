//! Local development-only calculator. No database, patient identifiers or persistence.
use aureka_engine::preview::{Failure as PreviewFailure, MAX_BODY, evaluate};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State, rejection::JsonRejection},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::Semaphore;

#[derive(Clone, Copy)]
enum Failure {
    Invalid,
    TooLarge,
    Busy,
    Unknown,
    MediaType,
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let (status, error) = match self {
            Self::Invalid => (StatusCode::UNPROCESSABLE_ENTITY, "invalid_input"),
            Self::TooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "too_large"),
            Self::Busy => (StatusCode::TOO_MANY_REQUESTS, "busy"),
            Self::Unknown => (StatusCode::NOT_FOUND, "unknown_calculator"),
            Self::MediaType => (StatusCode::UNSUPPORTED_MEDIA_TYPE, "json_required"),
        };
        (
            status,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({"error":error})),
        )
            .into_response()
    }
}

pub fn routes() -> Router {
    Router::new()
        .route("/api/v1/dev/compute/{kind}", post(compute))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(Arc::new(Semaphore::new(4)))
}

async fn compute(
    State(limit): State<Arc<Semaphore>>,
    Path(kind): Path<String>,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, Failure> {
    let _permit = limit.try_acquire().map_err(|_| Failure::Busy)?;
    let Json(value) = input.map_err(|e| match e.status() {
        StatusCode::PAYLOAD_TOO_LARGE => Failure::TooLarge,
        StatusCode::UNSUPPORTED_MEDIA_TYPE => Failure::MediaType,
        _ => Failure::Invalid,
    })?;
    let result = evaluate(&kind, value).map_err(|failure| match failure {
        PreviewFailure::Invalid => Failure::Invalid,
        PreviewFailure::TooLarge => Failure::TooLarge,
        PreviewFailure::Unknown => Failure::Unknown,
    })?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"mode":"synthetic_preview","result":result})),
    ))
}
