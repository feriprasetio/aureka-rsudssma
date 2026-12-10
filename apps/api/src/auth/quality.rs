//! Opt-in loopback staging endpoints for existing quality metadata and aggregates.
//! Caller JWT and source RLS remain authoritative; no elevated database connection.
use super::{AuthClient, AuthError, bearer};
use aureka_contracts::Role;
use axum::{
    Json, Router,
    extract::{Query, State, rejection::QueryRejection},
    http::{HeaderMap, header},
    response::IntoResponse,
    routing::get,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope {
    room_id: u64,
    year: i32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileQuery {
    room_id: u64,
    year: i32,
    #[serde(default = "default_limit")]
    limit: usize,
    after: Option<Uuid>,
}

fn default_limit() -> usize {
    50
}

#[derive(Debug, Deserialize, Serialize)]
struct ProfileRow {
    id: Uuid,
    room_id: u64,
    profile_year: i32,
    code: String,
    title: String,
    indicator_type: Option<String>,
    unit_of_measure: Option<String>,
    target_operator: Option<String>,
    target_value: Value,
    measurement_grain: Option<String>,
    status: String,
    is_active: bool,
}

#[derive(Debug, Serialize)]
struct ProfilePage {
    room_id: u64,
    year: i32,
    items: Vec<ProfileRow>,
    next_cursor: Option<Uuid>,
}

#[derive(Debug, Deserialize, Serialize)]
struct MonthCount {
    room_id: u64,
    month: u8,
    measurement_grain: String,
    total: u64,
}

fn valid_scope(room_id: u64, year: i32) -> bool {
    room_id > 0 && room_id <= 9_007_199_254_740_991 && (2000..=2100).contains(&year)
}

async fn authorize<'a>(
    auth: &AuthClient,
    headers: &'a HeaderMap,
    room_id: u64,
    year: i32,
) -> Result<&'a str, AuthError> {
    if !valid_scope(room_id, year) {
        return Err(AuthError::InvalidRequest);
    }
    let token = bearer(headers)?;
    let session = auth.session(token).await?;
    // Intentionally narrower than the complete source room-assignment model.
    if session.must_change_password
        || session.primary_room_id != Some(room_id)
        || session.role == Role::DewanPengawas
    {
        return Err(AuthError::Forbidden);
    }
    Ok(token)
}

fn valid_profile(row: &ProfileRow, query: &ProfileQuery) -> bool {
    let target_ok = match &row.target_value {
        Value::Null => true,
        Value::Number(n) => n.as_f64().is_some_and(f64::is_finite),
        Value::String(s) => s.len() <= 128,
        _ => false,
    };
    row.room_id == query.room_id
        && row.profile_year == query.year
        && row.is_active
        && row.status == "published"
        && !row.id.is_nil()
        && !row.code.is_empty()
        && row.code.len() <= 128
        && !row.title.is_empty()
        && row.title.len() <= 512
        && target_ok
        && [
            &row.indicator_type,
            &row.unit_of_measure,
            &row.target_operator,
            &row.measurement_grain,
        ]
        .into_iter()
        .all(|v| v.as_ref().is_none_or(|s| s.len() <= 128))
}

async fn profiles(
    State(auth): State<AuthClient>,
    headers: HeaderMap,
    query: Result<Query<ProfileQuery>, QueryRejection>,
) -> Result<impl IntoResponse, AuthError> {
    let Query(query) = query.map_err(|_| AuthError::InvalidRequest)?;
    if !(1..=100).contains(&query.limit) || query.after.is_some_and(|id| id.is_nil()) {
        return Err(AuthError::InvalidRequest);
    }
    let token = authorize(&auth, &headers, query.room_id, query.year).await?;
    let mut url = auth
        .origin
        .join("/rest/v1/indicator_profiles")
        .map_err(|_| AuthError::Unavailable)?;
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("select", "id,room_id,profile_year,code,title,indicator_type,unit_of_measure,target_operator,target_value,measurement_grain,status,is_active");
        q.append_pair("room_id", &format!("eq.{}", query.room_id));
        q.append_pair("profile_year", &format!("eq.{}", query.year));
        q.append_pair("status", "eq.published");
        q.append_pair("is_active", "eq.true");
        q.append_pair("order", "id.asc");
        q.append_pair("limit", &(query.limit + 1).to_string());
        if let Some(after) = query.after {
            q.append_pair("id", &format!("gt.{after}"));
        }
    }
    let mut rows: Vec<ProfileRow> = auth
        .request_url(url, token, None, Some("aureka_quality"))
        .await?;
    if rows.len() > query.limit + 1
        || rows.iter().any(|r| !valid_profile(r, &query))
        || rows.windows(2).any(|r| r[0].id >= r[1].id)
        || query
            .after
            .is_some_and(|after| rows.first().is_some_and(|r| r.id <= after))
    {
        return Err(AuthError::Unavailable);
    }
    let has_more = rows.len() > query.limit;
    rows.truncate(query.limit);
    let next_cursor = if has_more {
        rows.last().map(|r| r.id)
    } else {
        None
    };
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(ProfilePage {
            room_id: query.room_id,
            year: query.year,
            items: rows,
            next_cursor,
        }),
    ))
}

async fn month_counts(
    State(auth): State<AuthClient>,
    headers: HeaderMap,
    query: Result<Query<Scope>, QueryRejection>,
) -> Result<impl IntoResponse, AuthError> {
    let Query(query) = query.map_err(|_| AuthError::InvalidRequest)?;
    let token = authorize(&auth, &headers, query.room_id, query.year).await?;
    // Pinned RPC enforces source room authorization before returning aggregate
    // counts. No raw quality records are selected. Filter again to primary unit.
    let rows: Vec<Value> = auth
        .request(
            "/rest/v1/rpc/aureka_quality_room_month_counts",
            token,
            Some(json!({"p_year":query.year,"p_grain":null})),
        )
        .await?;
    let mut items = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for row in rows {
        let unit = row["room_id"]
            .as_u64()
            .filter(|id| *id > 0)
            .ok_or(AuthError::Unavailable)?;
        if unit != query.room_id {
            continue;
        }
        let item: MonthCount = serde_json::from_value(row).map_err(|_| AuthError::Unavailable)?;
        if !(1..=12).contains(&item.month)
            || item.measurement_grain.is_empty()
            || item.measurement_grain.len() > 64
            || item.total > 9_007_199_254_740_991
            || !seen.insert((item.month, item.measurement_grain.clone()))
        {
            return Err(AuthError::Unavailable);
        }
        items.push(item);
    }
    items.sort_by(|a, b| (a.month, &a.measurement_grain).cmp(&(b.month, &b.measurement_grain)));
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"room_id":query.room_id,"year":query.year,"items":items})),
    ))
}

#[derive(Debug, Deserialize, Serialize)]
struct ReportingRow {
    room_id: u64,
    month: u8,
    total: u64,
    latest_report_at: Option<String>,
    latest_period: Option<String>,
}

async fn reporting_status(
    State(auth): State<AuthClient>,
    headers: HeaderMap,
    query: Result<Query<Scope>, QueryRejection>,
) -> Result<impl IntoResponse, AuthError> {
    let Query(query) = query.map_err(|_| AuthError::InvalidRequest)?;
    let token = authorize(&auth, &headers, query.room_id, query.year).await?;
    let rows: Vec<Value> = auth
        .request(
            "/rest/v1/rpc/aureka_quality_room_reporting_status",
            token,
            Some(json!({"p_year":query.year})),
        )
        .await?;
    let mut items = Vec::new();
    let mut months = std::collections::BTreeSet::new();
    for row in rows {
        let unit = row["room_id"]
            .as_u64()
            .filter(|id| *id > 0)
            .ok_or(AuthError::Unavailable)?;
        if unit != query.room_id {
            continue;
        }
        let item: ReportingRow = serde_json::from_value(row).map_err(|_| AuthError::Unavailable)?;
        if !(1..=12).contains(&item.month)
            || item.total > 9_007_199_254_740_991
            || !months.insert(item.month)
            || item.latest_report_at.as_ref().is_some_and(|s| {
                s.len() > 40
                    || !s
                        .bytes()
                        .all(|b| b.is_ascii_digit() || b"-+:T.Z ".contains(&b))
            })
            || item.latest_period.as_ref().is_some_and(|s| {
                s.len() != 10
                    || !s.bytes().all(|b| b.is_ascii_digit() || b == b'-')
                    || !s.starts_with(&format!("{:04}-{:02}-", query.year, item.month))
            })
        {
            return Err(AuthError::Unavailable);
        }
        items.push(item);
    }
    items.sort_by_key(|r| r.month);
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"room_id":query.room_id,"year":query.year,"items":items})),
    ))
}

pub fn routes(auth: AuthClient) -> Router {
    Router::new()
        .route("/api/v1/staging/quality/profiles", get(profiles))
        .route("/api/v1/staging/quality/month-counts", get(month_counts))
        .route(
            "/api/v1/staging/quality/reporting-status",
            get(reporting_status),
        )
        .with_state(auth)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode, Uri},
        routing::post,
    };
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tower::ServiceExt;

    const ID: &str = "00000000-0000-4000-8000-000000000001";
    const FIRST: &str = "00000000-0000-4000-8000-000000000011";
    const SECOND: &str = "00000000-0000-4000-8000-000000000012";

    #[derive(Clone)]
    struct Mock {
        profile: Value,
        rows: Value,
        calls: Arc<AtomicUsize>,
    }

    fn row(id: &str, room_id: u64) -> Value {
        json!({"id":id,"room_id":room_id,"profile_year":2026,"code":"SYNTHETIC","title":"Synthetic indicator","indicator_type":"INM","unit_of_measure":"%","target_operator":">=","target_value":80,"measurement_grain":"monthly","status":"published","is_active":true,"private":"not selected"})
    }

    fn profile(force: bool) -> Value {
        json!({"user_id":ID,"role_code":"PIC","primary_room_id":30,"is_active":true,"must_change_password":force})
    }

    async fn mock(
        rows: Value,
        force: bool,
    ) -> (Router, Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let app = Router::new()
            .route("/auth/v1/user", get(|| async { Json(json!({"id":ID,"role":"authenticated","is_anonymous":false})) }))
            .route("/rest/v1/rpc/aureka_get_my_profile", post(|State(m):State<Mock>| async move {Json(m.profile)}))
            .route("/rest/v1/indicator_profiles", get(|State(m):State<Mock>, h:HeaderMap, uri:Uri| async move {
                assert_eq!(h["accept-profile"],"aureka_quality");
                assert_eq!(h["authorization"],"Bearer synthetic.header.signature");
                let q=uri.query().unwrap_or_default();
                assert!(q.contains("room_id=eq.30") && q.contains("profile_year=eq.2026") && q.contains("status=eq.published") && q.contains("is_active=eq.true") && q.contains("order=id.asc"));
                m.calls.fetch_add(1,Ordering::SeqCst);
                if q.contains("id=gt.") { Json(json!([row(SECOND,30)])) } else { Json(m.rows) }
            }))
            .route("/rest/v1/rpc/aureka_quality_room_month_counts",post(|State(m):State<Mock>,Json(body):Json<Value>| async move {
                assert_eq!(body["p_year"],2026);
                m.calls.fetch_add(1,Ordering::SeqCst);
                Json(json!([{"room_id":30,"month":1,"measurement_grain":"monthly","total":6},{"room_id":31,"month":1,"measurement_grain":"monthly","total":20}]))
            }))
            .route("/rest/v1/rpc/aureka_quality_room_reporting_status",post(|State(m):State<Mock>,Json(body):Json<Value>| async move{
                assert_eq!(body["p_year"],2026);
                m.calls.fetch_add(1,Ordering::SeqCst);
                Json(json!([{"room_id":30,"month":1,"total":6,"latest_report_at":"2026-01-31T12:00:00Z","latest_period":"2026-01-31","private":"synthetic"},{"room_id":31,"month":1,"total":20}]))
            }))
            .with_state(Mock {profile:profile(force), rows,calls:calls.clone()});
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let auth = AuthClient::build(
            &format!("http://{address}"),
            "sb_publishable_synthetic",
            true,
        )
        .unwrap();
        (routes(auth), calls, task)
    }

    async fn send(app: Router, uri: &str, token: bool) -> (StatusCode, Value) {
        let mut request = Request::builder().uri(uri);
        if token {
            request = request.header("authorization", "Bearer synthetic.header.signature");
        }
        let response = app
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.headers()["cache-control"], "no-store");
        let status = response.status();
        let body = to_bytes(response.into_body(), 128 * 1024).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap())
    }

    #[tokio::test]
    async fn profiles_are_projected_and_cursor_paged() {
        let (app, calls, task) = mock(json!([row(FIRST, 30), row(SECOND, 30)]), false).await;
        let (status, v) = send(
            app.clone(),
            "/api/v1/staging/quality/profiles?room_id=30&year=2026&limit=1",
            true,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["items"].as_array().unwrap().len(), 1);
        assert_eq!(v["next_cursor"], FIRST);
        assert!(v["items"][0].get("private").is_none());
        let (status, v) = send(
            app,
            &format!("/api/v1/staging/quality/profiles?room_id=30&year=2026&limit=1&after={FIRST}"),
            true,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["items"][0]["id"], SECOND);
        assert!(v["next_cursor"].is_null());
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        task.abort();
    }

    #[tokio::test]
    async fn rejects_cross_unit_missing_token_and_forced_rotation_before_data_read() {
        let (app, calls, task) = mock(json!([]), false).await;
        for (uri, token, status) in [
            (
                "/api/v1/staging/quality/profiles?room_id=31&year=2026",
                true,
                StatusCode::FORBIDDEN,
            ),
            (
                "/api/v1/staging/quality/profiles?room_id=30&year=2026",
                false,
                StatusCode::UNAUTHORIZED,
            ),
            (
                "/api/v1/staging/quality/profiles?room_id=30&year=2026&limit=101",
                true,
                StatusCode::BAD_REQUEST,
            ),
        ] {
            assert_eq!(send(app.clone(), uri, token).await.0, status);
        }
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        task.abort();
        let (app, calls, task) = mock(json!([]), true).await;
        assert_eq!(
            send(
                app,
                "/api/v1/staging/quality/month-counts?room_id=30&year=2026",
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
    async fn rejects_unexpected_profile_scope_and_filters_aggregate_output() {
        let (app, _, task) = mock(json!([row(FIRST, 31)]), false).await;
        assert_eq!(
            send(
                app.clone(),
                "/api/v1/staging/quality/profiles?room_id=30&year=2026",
                true
            )
            .await
            .0,
            StatusCode::SERVICE_UNAVAILABLE
        );
        let (status, v) = send(
            app,
            "/api/v1/staging/quality/month-counts?room_id=30&year=2026",
            true,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["items"].as_array().unwrap().len(), 1);
        assert_eq!(v["items"][0]["total"], 6);
        let (app, _, report_task) = mock(json!([]), false).await;
        let (status, v) = send(
            app,
            "/api/v1/staging/quality/reporting-status?room_id=30&year=2026",
            true,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["items"].as_array().unwrap().len(), 1);
        assert_eq!(v["items"][0]["latest_period"], "2026-01-31");
        assert!(v["items"][0].get("private").is_none());
        report_task.abort();
        task.abort();
    }
}
