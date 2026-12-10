//! Server-side identity verification against Auth and the existing profile RPC.
//! No service-role key, user_metadata trust, or patient data access.
use std::time::Duration;

use aureka_contracts::Role;
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::{Deserialize, Serialize};

pub mod quality;
pub mod staging_session;

const MAX_RESPONSE: usize = 64 * 1024;
const MAX_TOKEN: usize = 8192;

#[derive(Clone)]
pub struct AuthClient {
    client: reqwest::Client,
    origin: reqwest::Url,
    key: HeaderValue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthError {
    InvalidRequest,
    RateLimited,
    Unauthenticated,
    Forbidden,
    Unavailable,
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        let (status, code) = match self {
            Self::InvalidRequest => (StatusCode::BAD_REQUEST, "invalid_request"),
            Self::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
            Self::Unauthenticated => (StatusCode::UNAUTHORIZED, "unauthenticated"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            Self::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
        };
        (
            status,
            [(header::CACHE_CONTROL, "no-store")],
            Json(serde_json::json!({"error":code})),
        )
            .into_response()
    }
}

#[derive(Deserialize)]
struct Identity {
    id: uuid::Uuid,
    role: String,
    is_anonymous: bool,
}

#[derive(Deserialize)]
struct Profile {
    user_id: uuid::Uuid,
    role_code: Role,
    primary_room_id: Option<u64>,
    is_active: bool,
    must_change_password: bool,
}

#[derive(Debug, Serialize)]
pub struct Session {
    user_id: uuid::Uuid,
    role: Role,
    primary_room_id: Option<u64>,
    must_change_password: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum SensitivePermission {
    PatientIdentity,
    IncidentInvestigation,
    SurveyNamedResponse,
    HrPerformance,
    DataExport,
    RealcostDetail,
}

impl SensitivePermission {
    fn code(self) -> &'static str {
        match self {
            Self::PatientIdentity => "patient.read.identifiable",
            Self::IncidentInvestigation => "incident.read.investigation_detail",
            Self::SurveyNamedResponse => "survey.read.named_response",
            Self::HrPerformance => "hr.read.performance",
            Self::DataExport => "data.export.sensitive",
            Self::RealcostDetail => "realcost.read.detail",
        }
    }
}

impl AuthClient {
    /// Accept only a fixed HTTPS origin and a publishable API key; reject secret keys.
    pub fn new(origin: &str, key: &str) -> Result<Self, AuthError> {
        Self::build(origin, key, false)
    }

    fn build(origin: &str, key: &str, allow_loopback: bool) -> Result<Self, AuthError> {
        let origin = reqwest::Url::parse(origin).map_err(|_| AuthError::Unavailable)?;
        let loopback =
            allow_loopback && origin.scheme() == "http" && origin.host_str() == Some("127.0.0.1");
        if !(origin.scheme() == "https" || loopback)
            || origin.host_str().is_none()
            || !origin.username().is_empty()
            || origin.password().is_some()
            || origin.path() != "/"
            || origin.query().is_some()
            || origin.fragment().is_some()
            || !key.starts_with("sb_publishable_")
            || key.len() > 1024
        {
            return Err(AuthError::Unavailable);
        }
        let mut key = HeaderValue::from_str(key).map_err(|_| AuthError::Unavailable)?;
        key.set_sensitive(true);
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(8))
            .build()
            .map_err(|_| AuthError::Unavailable)?;
        Ok(Self {
            client,
            origin,
            key,
        })
    }

    async fn request<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        token: &str,
        payload: Option<serde_json::Value>,
    ) -> Result<T, AuthError> {
        let url = self.origin.join(path).map_err(|_| AuthError::Unavailable)?;
        self.request_url(url, token, payload, None).await
    }

    async fn request_url<T: serde::de::DeserializeOwned>(
        &self,
        url: reqwest::Url,
        token: &str,
        payload: Option<serde_json::Value>,
        schema: Option<&'static str>,
    ) -> Result<T, AuthError> {
        let mut auth = HeaderValue::from_str(&format!("Bearer {token}"))
            .map_err(|_| AuthError::Unauthenticated)?;
        auth.set_sensitive(true);
        let request = if let Some(body) = payload {
            self.client.post(url).json(&body)
        } else {
            self.client.get(url)
        };
        let request = if let Some(schema) = schema {
            request.header("Accept-Profile", schema)
        } else {
            request
        };
        let mut response = request
            .header("apikey", self.key.clone())
            .header(header::AUTHORIZATION, auth)
            .header(header::CACHE_CONTROL, "no-store")
            .send()
            .await
            .map_err(|_| AuthError::Unavailable)?;
        match response.status() {
            StatusCode::UNAUTHORIZED => return Err(AuthError::Unauthenticated),
            StatusCode::FORBIDDEN => return Err(AuthError::Forbidden),
            status if !status.is_success() => return Err(AuthError::Unavailable),
            _ => {}
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| AuthError::Unavailable)? {
            if chunk.len() > MAX_RESPONSE.saturating_sub(bytes.len()) {
                return Err(AuthError::Unavailable);
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes).map_err(|_| AuthError::Unavailable)
    }

    async fn session(&self, token: &str) -> Result<Session, AuthError> {
        let identity: Identity = self.request("/auth/v1/user", token, None).await?;
        if identity.is_anonymous || identity.role != "authenticated" || identity.id.is_nil() {
            return Err(AuthError::Forbidden);
        }
        // The pinned source accepts either a single profile object or an RPC row array.
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum ProfileResponse {
            One(Profile),
            Rows(Vec<Profile>),
        }
        let result: ProfileResponse = self
            .request(
                "/rest/v1/rpc/aureka_get_my_profile",
                token,
                Some(serde_json::json!({})),
            )
            .await?;
        let profile = match result {
            ProfileResponse::One(profile) => profile,
            ProfileResponse::Rows(mut rows) if rows.len() == 1 => rows.remove(0),
            _ => return Err(AuthError::Forbidden),
        };
        if profile.user_id != identity.id
            || !profile.is_active
            || profile
                .primary_room_id
                .is_some_and(|id| id == 0 || id > 9_007_199_254_740_991)
        {
            return Err(AuthError::Forbidden);
        }
        Ok(Session {
            user_id: identity.id,
            role: profile.role_code,
            primary_room_id: profile.primary_room_id,
            must_change_password: profile.must_change_password,
        })
    }

    /// Revalidate identity and profile for each operation, then require the exact
    /// primary unit and explicit server permission. Global scope is not inferred.
    /// This is a conservative prerequisite, NOT sufficient for sensitive access:
    /// resource-level RLS and audited purpose must also be enforced by the eventual
    /// data operation. No data endpoint uses this helper yet.
    pub async fn check_primary_unit_permission(
        &self,
        headers: &HeaderMap,
        unit: u64,
        permission: SensitivePermission,
    ) -> Result<(), AuthError> {
        let token = bearer(headers)?;
        let session = self.session(token).await?;
        if session.must_change_password || session.primary_room_id != Some(unit) {
            return Err(AuthError::Forbidden);
        }
        let allowed: bool = self
            .request(
                "/rest/v1/rpc/aureka_has_permission",
                token,
                Some(serde_json::json!({"p_permission":permission.code()})),
            )
            .await?;
        if !allowed {
            return Err(AuthError::Forbidden);
        }
        Ok(())
    }
}

fn bearer(headers: &HeaderMap) -> Result<&str, AuthError> {
    if headers.get_all(header::AUTHORIZATION).iter().count() != 1 {
        return Err(AuthError::Unauthenticated);
    }
    let value = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or(AuthError::Unauthenticated)?;
    let (scheme, token) = value.split_once(' ').ok_or(AuthError::Unauthenticated)?;
    if !scheme.eq_ignore_ascii_case("bearer")
        || token.len() > MAX_TOKEN
        || token.split('.').count() != 3
        || token.split('.').any(|part| {
            part.is_empty()
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
    {
        return Err(AuthError::Unauthenticated);
    }
    Ok(token)
}

pub fn routes(auth: AuthClient) -> Router {
    Router::new()
        .route("/api/v1/session", get(session_handler))
        .with_state(auth)
}

async fn session_handler(
    State(auth): State<AuthClient>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AuthError> {
    let session = auth.session(bearer(&headers)?).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(session)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request, routing::post};
    use tower::ServiceExt;

    const ID: &str = "00000000-0000-4000-8000-000000000001";
    const TOKEN: &str = "synthetic.header.signature";

    #[derive(Clone)]
    struct Mock {
        user: serde_json::Value,
        profile: serde_json::Value,
        allowed: bool,
    }

    fn identity() -> serde_json::Value {
        serde_json::json!({"id":ID,"role":"authenticated","is_anonymous":false,"user_metadata":{"role":"ADMIN"}})
    }

    fn profile() -> serde_json::Value {
        serde_json::json!({"user_id":ID,"role_code":"PIC","primary_room_id":30,"is_active":true,"must_change_password":false})
    }

    fn headers() -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer synthetic.header.signature"),
        );
        headers
    }

    fn valid_headers(headers: &HeaderMap) -> bool {
        headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            == Some("Bearer synthetic.header.signature")
            && headers.get("apikey").and_then(|v| v.to_str().ok())
                == Some("sb_publishable_synthetic")
    }

    async fn mock(
        user: serde_json::Value,
        profile: serde_json::Value,
        allowed: bool,
    ) -> (AuthClient, tokio::task::JoinHandle<()>) {
        let app =
            Router::new()
                .route(
                    "/auth/v1/user",
                    get(|State(m): State<Mock>, h: HeaderMap| async move {
                        if valid_headers(&h) {
                            Json(m.user).into_response()
                        } else {
                            StatusCode::UNAUTHORIZED.into_response()
                        }
                    }),
                )
                .route(
                    "/rest/v1/rpc/aureka_get_my_profile",
                    post(|State(m): State<Mock>, h: HeaderMap| async move {
                        if valid_headers(&h) {
                            Json(m.profile).into_response()
                        } else {
                            StatusCode::UNAUTHORIZED.into_response()
                        }
                    }),
                )
                .route(
                    "/rest/v1/rpc/aureka_has_permission",
                    post(
                        |State(m): State<Mock>,
                         h: HeaderMap,
                         Json(body): Json<serde_json::Value>| async move {
                            if valid_headers(&h)
                                && body["p_permission"] == "patient.read.identifiable"
                            {
                                Json(m.allowed).into_response()
                            } else {
                                StatusCode::FORBIDDEN.into_response()
                            }
                        },
                    ),
                )
                .with_state(Mock {
                    user,
                    profile,
                    allowed,
                });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        (
            AuthClient::build(
                &format!("http://{address}"),
                "sb_publishable_synthetic",
                true,
            )
            .unwrap(),
            task,
        )
    }

    #[test]
    fn rejects_untrusted_config_and_bearer() {
        assert!(AuthClient::new("http://example.com", "sb_publishable_synthetic").is_err());
        assert!(AuthClient::new("https://example.com", "sb_secret_synthetic").is_err());
        assert!(AuthClient::new("https://example.com/path", "sb_publishable_synthetic").is_err());
        assert!(bearer(&HeaderMap::new()).is_err());
        let mut h = headers();
        h.append(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer a.b.c"),
        );
        assert!(bearer(&h).is_err());
    }

    #[tokio::test]
    async fn session_route_uses_server_profile_not_user_metadata() {
        let (auth, task) = mock(identity(), serde_json::json!([profile()]), true).await;
        let app = routes(auth);
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/session")
                    .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        let bytes = axum::body::to_bytes(response.into_body(), MAX_RESPONSE)
            .await
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["role"], "PIC");
        assert_eq!(value["primary_room_id"], 30);
        assert!(value.get("user_metadata").is_none());
        task.abort();
    }

    #[tokio::test]
    async fn rejects_mismatched_inactive_and_anonymous_profiles() {
        let mut wrong = profile();
        wrong["user_id"] = serde_json::json!("00000000-0000-4000-8000-000000000002");
        let mut inactive = profile();
        inactive["is_active"] = serde_json::json!(false);
        let mut anonymous = identity();
        anonymous["is_anonymous"] = serde_json::json!(true);
        for (user, profile) in [
            (identity(), wrong),
            (identity(), inactive),
            (anonymous, profile()),
            (identity(), serde_json::json!([])),
        ] {
            let (auth, task) = mock(user, profile, true).await;
            assert!(matches!(
                auth.session(TOKEN).await,
                Err(AuthError::Forbidden)
            ));
            task.abort();
        }
    }

    #[tokio::test]
    async fn rejects_forged_token_and_malformed_profile() {
        let (auth, task) = mock(identity(), serde_json::json!({"role_code":"ADMIN"}), true).await;
        assert!(matches!(
            auth.session("forged.header.signature").await,
            Err(AuthError::Unauthenticated)
        ));
        assert!(matches!(
            auth.session(TOKEN).await,
            Err(AuthError::Unavailable)
        ));
        task.abort();
        let (auth, task) = mock(identity(), profile(), true).await;
        task.abort();
        let _ = task.await;
        assert!(matches!(
            auth.session(TOKEN).await,
            Err(AuthError::Unavailable)
        ));
    }

    #[tokio::test]
    async fn rejects_cross_unit_denied_permission_and_forced_password_change() {
        for (unit, allowed, forced, expected) in [
            (30, true, false, Ok(())),
            (31, true, false, Err(AuthError::Forbidden)),
            (30, false, false, Err(AuthError::Forbidden)),
            (30, true, true, Err(AuthError::Forbidden)),
        ] {
            let mut p = profile();
            p["must_change_password"] = serde_json::json!(forced);
            let (auth, task) = mock(identity(), p, allowed).await;
            assert_eq!(
                auth.check_primary_unit_permission(
                    &headers(),
                    unit,
                    SensitivePermission::PatientIdentity
                )
                .await,
                expected
            );
            task.abort();
        }
    }
}
