//! Transitional username login bridge, restricted to explicitly enabled loopback staging.
//! Uses the active source authentication service and its upstream rate limit.
//! No service-role keys or refresh tokens are sent to this client.
use super::{AuthClient, AuthError, Session, bearer};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::IntoResponse,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Credentials {
    username: String,
    password: String,
}

#[derive(Deserialize)]
struct UpstreamLogin {
    access_token: String,
}

#[derive(Serialize)]
struct Login {
    access_token: String,
    session: Session,
}

fn credentials_valid(username: &str, password: &str) -> bool {
    (3..=30).contains(&username.len())
        && username
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && username
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
        && !password.is_empty()
        && password.encode_utf16().count() <= 128
}

fn same_origin(headers: &HeaderMap) -> bool {
    headers
        .get("sec-fetch-site")
        .is_none_or(|v| v == "same-origin" || v == "none")
}

async fn capabilities() -> impl IntoResponse {
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"staging_session":true,"quality_reads":true})),
    )
}

async fn login(
    State(auth): State<AuthClient>,
    headers: HeaderMap,
    credentials: Result<Json<Credentials>, JsonRejection>,
) -> Result<impl IntoResponse, AuthError> {
    if !same_origin(&headers) {
        return Err(AuthError::Forbidden);
    }
    let Json(mut credentials) = credentials.map_err(|_| AuthError::InvalidRequest)?;
    credentials.username = credentials.username.trim().to_ascii_lowercase();
    if !credentials_valid(&credentials.username, &credentials.password) {
        return Err(AuthError::InvalidRequest);
    }
    let url = auth
        .origin
        .join("/functions/v1/aureka-username-auth")
        .map_err(|_| AuthError::Unavailable)?;
    let mut response = auth.client.post(url)
        .header("apikey", auth.key.clone())
        .header(header::CACHE_CONTROL, "no-store")
        .json(&json!({"action":"login","username":credentials.username,"password":credentials.password}))
        .send().await.map_err(|_| AuthError::Unavailable)?;
    match response.status() {
        StatusCode::UNAUTHORIZED => return Err(AuthError::Unauthenticated),
        StatusCode::TOO_MANY_REQUESTS => return Err(AuthError::RateLimited),
        StatusCode::FORBIDDEN => return Err(AuthError::Forbidden),
        status if !status.is_success() => return Err(AuthError::Unavailable),
        _ => {}
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| AuthError::Unavailable)? {
        if chunk.len() > super::MAX_RESPONSE.saturating_sub(bytes.len()) {
            return Err(AuthError::Unavailable);
        }
        bytes.extend_from_slice(&chunk);
    }
    let upstream: UpstreamLogin =
        serde_json::from_slice(&bytes).map_err(|_| AuthError::Unavailable)?;
    let mut token_headers = HeaderMap::new();
    let mut value = HeaderValue::from_str(&format!("Bearer {}", upstream.access_token))
        .map_err(|_| AuthError::Unavailable)?;
    value.set_sensitive(true);
    token_headers.insert(header::AUTHORIZATION, value);
    let token = bearer(&token_headers).map_err(|_| AuthError::Unavailable)?;
    let session = auth.session(token).await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(Login {
            access_token: upstream.access_token,
            session,
        }),
    ))
}

async fn logout(
    State(auth): State<AuthClient>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AuthError> {
    if !same_origin(&headers) {
        return Err(AuthError::Forbidden);
    }
    let token = bearer(&headers)?;
    let mut value = HeaderValue::from_str(&format!("Bearer {token}"))
        .map_err(|_| AuthError::Unauthenticated)?;
    value.set_sensitive(true);
    let url = auth
        .origin
        .join("/auth/v1/logout?scope=local")
        .map_err(|_| AuthError::Unavailable)?;
    let response = auth
        .client
        .post(url)
        .header("apikey", auth.key.clone())
        .header(header::AUTHORIZATION, value)
        .header(header::CACHE_CONTROL, "no-store")
        .send()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if !response.status().is_success() {
        return Err(AuthError::Unavailable);
    }
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"signed_out":true})),
    ))
}

pub fn routes(auth: AuthClient) -> Router {
    Router::new()
        .route("/api/v1/staging/capabilities", get(capabilities))
        .route("/api/v1/staging/login", post(login))
        .route("/api/v1/staging/logout", post(logout))
        .layer(DefaultBodyLimit::max(4096))
        .with_state(auth)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{Body, to_bytes},
        http::Request,
    };
    use serde_json::Value;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tower::ServiceExt;

    const ID: &str = "00000000-0000-4000-8000-000000000001";
    const TOKEN: &str = "synthetic.header.signature";
    async fn mock(
        status: StatusCode,
        rotation: bool,
    ) -> (Router, Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let upstream=Router::new()
            .route("/functions/v1/aureka-username-auth",post(move|headers:HeaderMap,Json(body):Json<Value>|{
                let count=count.clone();
                async move{
                    count.fetch_add(1,Ordering::SeqCst);
                    assert_eq!(headers["apikey"],"sb_publishable_synthetic");
                    assert_eq!(body["username"],"unit.test");
                    assert_eq!(body["action"],"login");
                    assert!(headers.get(header::AUTHORIZATION).is_none());
                    if status.is_success(){(status,Json(json!({"access_token":TOKEN,"refresh_token":"synthetic-refresh"})))}else{(status,Json(json!({"error":"private upstream text"})))}
                }
            }))
            .route("/auth/v1/user",get(||async{Json(json!({"id":ID,"role":"authenticated","is_anonymous":false}))}))
            .route("/rest/v1/rpc/aureka_get_my_profile",post(move||async move{Json(json!({"user_id":ID,"role_code":"PIC","primary_room_id":30,"is_active":true,"must_change_password":rotation}))}))
            .route("/auth/v1/logout",post(|headers:HeaderMap|async move{
                assert_eq!(headers["authorization"],"Bearer synthetic.header.signature");
                StatusCode::NO_CONTENT
            }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
        (
            routes(
                AuthClient::build(&format!("http://{addr}"), "sb_publishable_synthetic", true)
                    .unwrap(),
            ),
            calls,
            task,
        )
    }
    async fn send(app: Router, body: Value, cross: bool) -> (StatusCode, Value) {
        let r = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/staging/login")
                    .header("content-type", "application/json")
                    .header(
                        "sec-fetch-site",
                        if cross { "cross-site" } else { "same-origin" },
                    )
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.headers()["cache-control"], "no-store");
        let status = r.status();
        (
            status,
            serde_json::from_slice(&to_bytes(r.into_body(), 65536).await.unwrap()).unwrap(),
        )
    }
    #[tokio::test]
    async fn login_projects_verified_session_without_refresh_token() {
        let (app, calls, task) = mock(StatusCode::OK, true).await;
        let (status, body) = send(
            app.clone(),
            json!({"username":" UNIT.TEST ","password":"synthetic"}),
            false,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["access_token"], TOKEN);
        assert!(body.get("refresh_token").is_none());
        assert_eq!(body["session"]["primary_room_id"], 30);
        assert_eq!(body["session"]["must_change_password"], true);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        let r = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/staging/logout")
                    .header("authorization", format!("Bearer {TOKEN}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        task.abort();
    }
    #[tokio::test]
    async fn invalid_and_cross_site_requests_never_reach_upstream() {
        let (app, calls, task) = mock(StatusCode::OK, false).await;
        assert_eq!(
            send(
                app.clone(),
                json!({"username":"bad name","password":"synthetic"}),
                false
            )
            .await
            .0,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            send(
                app,
                json!({"username":"unit.test","password":"synthetic"}),
                true
            )
            .await
            .0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        task.abort();
    }
    #[tokio::test]
    async fn preserves_rate_limit_and_hides_upstream_error() {
        let (app, _, task) = mock(StatusCode::TOO_MANY_REQUESTS, false).await;
        let (status, body) = send(
            app,
            json!({"username":"unit.test","password":"synthetic"}),
            false,
        )
        .await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(body, json!({"error":"rate_limited"}));
        task.abort();
    }
}
