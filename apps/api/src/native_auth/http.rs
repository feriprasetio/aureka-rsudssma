//! Native authentication HTTP adapter candidate. Not merged into the service
//! router; enable only after native auth roles, RLS, TLS and edge rate limits pass.
use super::*;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::json;

impl IntoResponse for NativeAuthError {
    fn into_response(self) -> Response {
        let (status, code) = match self {
            Self::Invalid => (StatusCode::BAD_REQUEST, "invalid_request"),
            Self::Unauthenticated => (StatusCode::UNAUTHORIZED, "unauthenticated"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            Self::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
            Self::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
        };
        (
            status,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({"error":code})),
        )
            .into_response()
    }
}
fn bearer(headers: &HeaderMap) -> Result<&str> {
    if headers.get_all(header::AUTHORIZATION).iter().count() != 1 {
        return Err(NativeAuthError::Unauthenticated);
    }
    let v = headers
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .ok_or(NativeAuthError::Unauthenticated)?;
    let (scheme, token) = v.split_once(' ').ok_or(NativeAuthError::Unauthenticated)?;
    if !scheme.eq_ignore_ascii_case("bearer") || !token_valid(token) {
        return Err(NativeAuthError::Unauthenticated);
    }
    Ok(token)
}
fn same_site(headers: &HeaderMap) -> Result<()> {
    if headers
        .get("sec-fetch-site")
        .is_some_and(|v| v != "same-origin" && v != "none")
    {
        return Err(NativeAuthError::Forbidden);
    }
    Ok(())
}
fn response<T: Serialize>(value: T) -> impl IntoResponse {
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        Json(value),
    )
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Credentials {
    username: String,
    password: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PasswordChange {
    current_password: String,
    new_password: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Permission {
    permission: String,
}

async fn login(
    State(auth): State<NativeAuth>,
    headers: HeaderMap,
    Json(p): Json<Credentials>,
) -> Result<impl IntoResponse> {
    same_site(&headers)?;
    Ok(response(auth.login(&p.username, &p.password).await?))
}
async fn session(State(auth): State<NativeAuth>, headers: HeaderMap) -> Result<impl IntoResponse> {
    Ok(response(auth.session(bearer(&headers)?).await?))
}
async fn profile(State(auth): State<NativeAuth>, headers: HeaderMap) -> Result<impl IntoResponse> {
    Ok(response(auth.get_my_profile(bearer(&headers)?).await?))
}
async fn account(State(auth): State<NativeAuth>, headers: HeaderMap) -> Result<impl IntoResponse> {
    Ok(response(auth.get_my_account(bearer(&headers)?).await?))
}
async fn rooms(State(auth): State<NativeAuth>, headers: HeaderMap) -> Result<impl IntoResponse> {
    let token = bearer(&headers)?;
    if auth.session(token).await?.must_change_password {
        return Err(NativeAuthError::Forbidden);
    }
    Ok(response(
        json!({"room_ids":auth.quality_read_room_ids(token).await?}),
    ))
}
async fn permission(
    State(auth): State<NativeAuth>,
    headers: HeaderMap,
    Json(p): Json<Permission>,
) -> Result<impl IntoResponse> {
    same_site(&headers)?;
    Ok(response(
        json!({"granted":auth.has_permission(bearer(&headers)?,&p.permission).await?}),
    ))
}
async fn logout(State(auth): State<NativeAuth>, headers: HeaderMap) -> Result<impl IntoResponse> {
    same_site(&headers)?;
    auth.logout(bearer(&headers)?).await?;
    Ok(response(json!({"signed_out":true})))
}
async fn change_password(
    State(auth): State<NativeAuth>,
    headers: HeaderMap,
    Json(p): Json<PasswordChange>,
) -> Result<impl IntoResponse> {
    same_site(&headers)?;
    auth.change_password(bearer(&headers)?, &p.current_password, &p.new_password)
        .await?;
    Ok(response(json!({"changed":true,"reauthenticate":true})))
}
pub fn routes(auth: NativeAuth) -> Router {
    Router::new()
        .route("/api/v1/native/login", post(login))
        .route("/api/v1/native/session", get(session))
        .route("/api/v1/native/profile", get(profile))
        .route("/api/v1/native/account", get(account))
        .route("/api/v1/native/quality-rooms", get(rooms))
        .route("/api/v1/native/permission", post(permission))
        .route("/api/v1/native/logout", post(logout))
        .route("/api/v1/native/change-password", post(change_password))
        .layer(DefaultBodyLimit::max(4096))
        .with_state(auth)
}
