//! Internal-calculator Worker routes. Uses fixed private SQL and pure Rust
//! computations. No source rows are returned. Public role is separate from
//! authenticated calculator role. Both remain disabled until reviewed grants.
use crate::{
    native_auth::AuthError,
    native_auth_routes::{bounded_body, connect_binding, fail, respond, token},
    quality_http_contract::{
        CLOUDFLARE_PAGES_ORIGIN, QualityRoute, RequestDisposition, RequestMethod,
    },
    quality_source_queries as sql,
};
use aureka_engine::{inm_source_projection, public_feed, publication, quality_results};
use futures_util::{
    future::{Either, select},
    pin_mut,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::time::Duration;
use tokio_postgres::{Client, IsolationLevel, Transaction, types::ToSql};
use worker::{Delay, Env, Method, Request, Response};
type R<T> = std::result::Result<T, AuthError>;
const DATA_BYTES: usize = 20_000_000;
pub fn handles(path: &str) -> bool {
    QualityRoute::from_path(path).is_some()
}

fn preflight(cors: bool) -> worker::Result<Response> {
    let mut response = Response::empty()?.with_status(204);
    let headers = response.headers_mut();
    headers.set("Cache-Control", "no-store, max-age=0")?;
    headers.set("Vary", "Origin")?;
    headers.set("X-Content-Type-Options", "nosniff")?;
    if cors {
        headers.set(
            "Access-Control-Allow-Origin",
            "https://aureka-rsudssma.pages.dev",
        )?;
        headers.set("Access-Control-Allow-Methods", "GET, POST, OPTIONS")?;
        headers.set(
            "Access-Control-Allow-Headers",
            "authorization, content-type",
        )?;
    }
    Ok(response)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Period {
    year: i32,
    month: Option<i32>,
}
fn digest(v: &Value) -> R<&str> {
    v["fingerprint"]
        .as_str()
        .filter(|s| {
            s.len() == 64
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .ok_or(AuthError::Unavailable)
}
async fn value(tx: &Transaction<'_>, q: &str, args: &[&(dyn ToSql + Sync)]) -> R<Value> {
    value_with_size(tx, q, args).await.map(|(value, _)| value)
}
async fn value_with_size(
    tx: &Transaction<'_>,
    q: &str,
    args: &[&(dyn ToSql + Sync)],
) -> R<(Value, usize)> {
    let r = tx
        .query_one(q, args)
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let raw: &str = r.try_get(0).map_err(|_| AuthError::Unavailable)?;
    if raw.len() > DATA_BYTES {
        return Err(AuthError::Unavailable);
    }
    let parsed = serde_json::from_str(raw).map_err(|_| AuthError::Unavailable)?;
    Ok((parsed, raw.len()))
}
async fn role(tx: &Transaction<'_>, expected: &str) -> R<()> {
    tx.batch_execute(include_str!("clear_probe_context.sql"))
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let safe=tx.query_one("SELECT current_user::text=$1 AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreaterole
        AND (SELECT count(*)=3 AND bool_and(c.relrowsecurity AND c.relforcerowsecurity AND NOT pg_has_role(current_user,c.relowner,'MEMBER'))
        FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='aureka_quality'
        AND c.relname IN ('indicator_profiles','quality_records','quality_record_responses'))
        FROM pg_roles WHERE rolname=current_user",&[&expected]).await.map_err(|_|AuthError::Unavailable)?;
    if safe.try_get::<_, bool>(0).ok() != Some(true) {
        return Err(AuthError::Unavailable);
    }
    Ok(())
}
async fn actor(tx: &Transaction<'_>, token: &str, year: i32, inm: bool) -> R<String> {
    role(tx, "aureka_calculator_runtime").await?;
    tx.query_one(
        "SELECT set_config('app.current_access_digest',encode(sha256(convert_to($1,'UTF8')),'hex'),true)",
        &[&token],
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let row=tx.query_opt("SELECT s.user_id::text,s.id::text,r.code,p.primary_room_id
        FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id
        JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
        WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.created_at<=now() AND s.expires_at>now()
        AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND u.disabled_at IS NULL AND r.is_active",
        &[&token]).await.map_err(|_|AuthError::Unavailable)?.ok_or(AuthError::Denied)?;
    let who: String = row.try_get(0).map_err(|_| AuthError::Unavailable)?;
    let sid: String = row.try_get(1).map_err(|_| AuthError::Unavailable)?;
    let r: String = row.try_get(2).map_err(|_| AuthError::Unavailable)?;
    let primary: Option<i64> = row.try_get(3).map_err(|_| AuthError::Unavailable)?;
    if inm && !matches!(r.as_str(), "ADMIN" | "PMKP" | "DIREKTUR" | "MANAGEMENT") {
        return Err(AuthError::Denied);
    }
    tx.query_one("SELECT set_config('app.current_user_id',$1,true),set_config('app.current_session_id',$2,true)",&[&who,&sid]).await.map_err(|_|AuthError::Unavailable)?;
    let allowed=tx.query_one("SELECT EXISTS(SELECT 1 FROM aureka_governance.role_permissions WHERE role_code=$1 AND permission='quality.read.aggregate' AND granted)",
        &[&r]).await.map_err(|_|AuthError::Unavailable)?;
    if allowed.try_get::<_, bool>(0).ok() != Some(true) {
        return Err(AuthError::Denied);
    }
    if inm {
        let denied=tx.query_one("SELECT EXISTS(SELECT 1 FROM aureka_quality.indicator_profiles p
            WHERE p.profile_year=$1 AND p.status='published' AND p.is_active AND p.indicator_type ILIKE 'INM%'
            AND NOT EXISTS(SELECT 1 FROM public.master_rooms m WHERE m.id=p.room_id AND m.is_active AND
            ($2 IN ('ADMIN','PMKP') OR m.id=$3 OR EXISTS(SELECT 1 FROM aureka_system.user_room_assignments a WHERE a.user_id=$4::text::uuid AND a.room_id=m.id AND a.is_active))))",
            &[&year,&r,&primary,&who]).await.map_err(|_|AuthError::Unavailable)?;
        if denied.try_get::<_, bool>(0).ok() != Some(false) {
            return Err(AuthError::Denied);
        }
    } else {
        let policy = tx
            .query_one(
                "SELECT aureka_quality.spm_shared_policy($1,$2::text::uuid)",
                &[&year, &who],
            )
            .await
            .map_err(|_| AuthError::Unavailable)?;
        if policy.try_get::<_, bool>(0).ok() != Some(true) {
            return Err(AuthError::Denied);
        }
    }
    Ok(who)
}
async fn inm_snapshot(
    tx: &Transaction<'_>,
    year: i32,
) -> R<(String, Vec<publication::IndicatorResult>)> {
    let scope = value(tx, sql::INM_SCOPE, &[&year]).await?;
    let digest = digest(&scope)?.to_owned();
    let profiles = scope["profile_rows"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or(AuthError::Unavailable)?;
    if scope["profiles"].as_u64().unwrap_or(0) < 1 {
        return Err(AuthError::Unavailable);
    }
    let count = scope["records"]
        .as_u64()
        .filter(|n| *n <= 100000)
        .ok_or(AuthError::Unavailable)?;
    let mut flat = Vec::with_capacity(count as usize);
    let mut bytes = 0usize;
    let mut seen = HashSet::with_capacity(count as usize);
    let mut cursor_time: Option<String> = None;
    let mut cursor_id: Option<String> = None;
    for offset in (0..count).step_by(400) {
        let (page, page_bytes) = value_with_size(
            tx,
            sql::INM_PAGE,
            &[&year, &cursor_time, &cursor_id, &400i64],
        )
        .await?;
        let last = page
            .as_array()
            .and_then(|rows| rows.last())
            .ok_or(AuthError::Unavailable)?;
        cursor_time = Some(
            last["created_at"]
                .as_str()
                .ok_or(AuthError::Unavailable)?
                .to_owned(),
        );
        cursor_id = Some(
            last["id"]
                .as_str()
                .ok_or(AuthError::Unavailable)?
                .to_owned(),
        );
        bytes = bytes
            .checked_add(page_bytes)
            .filter(|n| *n <= DATA_BYTES)
            .ok_or(AuthError::Unavailable)?;
        let projected = inm_source_projection::project_internal_page(
            &page,
            &scope["profile_rows"],
            inm_source_projection::SourceProjection::EffectiveFull,
        )
        .map_err(|_| AuthError::Unavailable)?;
        let Value::Array(rows) = projected else {
            return Err(AuthError::Unavailable);
        };
        if rows.len() != (count - offset).min(400) as usize {
            return Err(AuthError::Unavailable);
        }
        for r in rows {
            if !seen.insert(r["id"].as_str().ok_or(AuthError::Unavailable)?.to_owned()) {
                return Err(AuthError::Unavailable);
            }
            flat.push(r);
        }
    }
    if flat.len() != count as usize {
        return Err(AuthError::Unavailable);
    }
    let rows = quality_results::hydrate_inm(profiles, &flat).map_err(|_| AuthError::Unavailable)?;
    drop(flat);
    let results = quality_results::calculate_results(profiles, &rows, year, false)
        .map_err(|_| AuthError::Unavailable)?;
    let parsed = serde_json::from_value(json!(results)).map_err(|_| AuthError::Unavailable)?;
    Ok((digest, parsed))
}
async fn spm(client: &mut Client, token: &str, year: i32) -> R<Value> {
    if !(1900..=2200).contains(&year) {
        return Err(AuthError::Invalid);
    }
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    actor(&tx, token, year, false).await?;
    let m = value(
        &tx,
        "SELECT aureka_quality.spm_shared_manifest($1)::text",
        &[&year],
    )
    .await?;
    digest(&m)?;
    let profiles = m["profiles"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or(AuthError::Unavailable)?;
    let count = m["records"]
        .as_u64()
        .filter(|n| *n <= 100000)
        .ok_or(AuthError::Unavailable)?;
    let falls = m["falls"]
        .as_array()
        .filter(|a| a.len() == 12)
        .ok_or(AuthError::Unavailable)?;
    let mut rows = Vec::with_capacity(count as usize);
    let mut reviews = Vec::new();
    let mut bytes = 0usize;
    let mut cursor_id: Option<String> = None;
    for offset in (0..count).step_by(400) {
        let limit = (count - offset).min(400);
        let (mut page, page_bytes) =
            value_with_size(&tx, sql::SPM_PAGE, &[&year, &cursor_id, &(limit as i64)]).await?;
        bytes = bytes
            .checked_add(page_bytes)
            .filter(|n| *n <= DATA_BYTES)
            .ok_or(AuthError::Unavailable)?;
        let Value::Array(page_rows) = page["rows"].take() else {
            return Err(AuthError::Unavailable);
        };
        if page_rows.len() != limit as usize {
            return Err(AuthError::Unavailable);
        }
        cursor_id = Some(
            page_rows
                .last()
                .and_then(|row| row["id"].as_str())
                .ok_or(AuthError::Unavailable)?
                .to_owned(),
        );
        let Value::Array(page_reviews) = page["reviews"].take() else {
            return Err(AuthError::Unavailable);
        };
        if page_reviews.len() > 2_000_000usize.saturating_sub(reviews.len()) {
            return Err(AuthError::Unavailable);
        }
        rows.extend(page_rows);
        reviews.extend(page_reviews);
    }
    let rows = quality_results::hydrate_owned(profiles, rows, &reviews)
        .map_err(|_| AuthError::Unavailable)?;
    drop(reviews);
    if rows.len() != count as usize {
        return Err(AuthError::Unavailable);
    }
    let visite =
        quality_results::spm_visite(profiles, &rows, year).map_err(|_| AuthError::Unavailable)?;
    let result = json!({"year":year,"basis":"shared_quality_results_v1_candidate","source_statuses":["ready","validated"],"record_count":count,"profile_count":11,"visite":visite,"falls":falls});
    tx.rollback().await.map_err(|_| AuthError::Unavailable)?;
    Ok(result)
}
async fn inm(client: &mut Client, token: &str, year: i32, month: i32) -> R<Value> {
    if !(2000..=2099).contains(&year) || !(1..=12).contains(&month) {
        return Err(AuthError::Invalid);
    }
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let who = actor(&tx, token, year, true).await?;
    let (digest, results) = inm_snapshot(&tx, year).await?;
    let payload = serde_json::to_value(
        publication::build_public_inm(&results, year, month).map_err(|_| AuthError::Unavailable)?,
    )
    .map_err(|_| AuthError::Unavailable)?;
    tx.rollback().await.map_err(|_| AuthError::Unavailable)?;
    // Fresh authorization and current fingerprint. Never register input from
    // browser. Publication consumer must recheck fingerprint at its own commit.
    let tx = client
        .transaction()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if actor(&tx, token, year, true).await? != who {
        return Err(AuthError::Denied);
    }
    let current = value(
        &tx,
        "SELECT aureka_system.inm_source_fingerprint($1)::text",
        &[&year],
    )
    .await?;
    if current["fingerprint"].as_str() != Some(&digest)
        || current["profiles"].as_u64().unwrap_or(0) < 1
    {
        return Err(AuthError::Unavailable);
    }
    let period = format!("{year}-{month:02}");
    tx.execute("INSERT INTO aureka_system.inm_server_attestations(actor_id,period_label,payload,source_fingerprint)
        VALUES($1::text::uuid,$2,$3::text::jsonb,$4) ON CONFLICT(actor_id,period_label) DO UPDATE SET payload=excluded.payload,
        source_fingerprint=excluded.source_fingerprint,created_at=now()",&[&who,&period,&payload.to_string(),&digest]).await.map_err(|_|AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(json!({"period":period,"payload":payload,"engine":"shared_quality_results_v1_candidate"}))
}
async fn public_aggregates(env: &Env) -> R<Value> {
    let mut c = connect_binding(env, "PUBLIC_FEED_HYPERDRIVE").await?;
    let tx = c
        .build_transaction()
        .read_only(true)
        .start()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    role(&tx, "aureka_public_feed_runtime").await?;
    let raw = value(&tx, sql::LIVE_AGGREGATES, &[]).await?;
    let out = json!({"safety":public_feed::public_aggregate(&raw["safety"],public_feed::Domain::Safety),
        "risk":public_feed::public_aggregate(&raw["risk"],public_feed::Domain::Risk)});
    tx.rollback().await.map_err(|_| AuthError::Unavailable)?;
    Ok(out)
}
async fn public_inm(env: &Env) -> R<Option<Value>> {
    let mut c = connect_binding(env, "PUBLIC_FEED_HYPERDRIVE").await?;
    let tx = c
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    role(&tx, "aureka_public_feed_runtime").await?;
    let periods = value(&tx, sql::PERIODS, &[]).await?;
    let periods = periods
        .as_array()
        .filter(|a| a.len() <= 3)
        .ok_or(AuthError::Unavailable)?;
    let mut data: Option<(i32, Vec<publication::IndicatorResult>)> = None;
    let mut output = None;
    for p in periods {
        let p = p
            .as_str()
            .filter(|s| s.len() == 7 && s.as_bytes()[4] == b'-')
            .ok_or(AuthError::Unavailable)?;
        let year = p
            .get(..4)
            .and_then(|s| s.parse::<i32>().ok())
            .ok_or(AuthError::Unavailable)?;
        let month = p
            .get(5..)
            .and_then(|s| s.parse::<i32>().ok())
            .filter(|m| (1..=12).contains(m))
            .ok_or(AuthError::Unavailable)?;
        if data.as_ref().is_none_or(|(y, _)| *y != year) {
            let (_, results) = inm_snapshot(&tx, year).await?;
            data = Some((year, results));
        }
        if let Some((_, results)) = &data
            && let Ok(v) = public_feed::public_inm(results, year, month)
        {
            output = Some(v);
            break;
        }
    }
    tx.rollback().await.map_err(|_| AuthError::Unavailable)?;
    Ok(output)
}
async fn feed(env: &Env) -> R<Value> {
    let (a, b) = futures_util::join!(public_aggregates(env), public_inm(env));
    let mut unavailable = Vec::new();
    let aggregates = match a {
        Ok(v) => v,
        Err(_) => {
            unavailable.extend(["safety", "risk"]);
            json!({})
        }
    };
    let inm = match b {
        Ok(v) => v,
        Err(_) => {
            unavailable.push("inm");
            None
        }
    };
    if unavailable.len() == 3 {
        return Err(AuthError::Unavailable);
    }
    Ok(
        json!({"inm":inm,"safety":aggregates["safety"],"risk":aggregates["risk"],"unavailable":unavailable,"read_at":worker::Date::now().to_string()}),
    )
}
async fn timed<F: std::future::Future<Output = R<Value>>>(future: F, secs: u64) -> R<Value> {
    let timer = Delay::from(Duration::from_secs(secs));
    pin_mut!(future, timer);
    match select(future, timer).await {
        Either::Left((r, _)) => r,
        Either::Right((_, _)) => Err(AuthError::Unavailable),
    }
}
pub async fn dispatch(req: Request, env: &Env) -> worker::Result<Response> {
    let Some(route) = QualityRoute::from_path(&req.path()) else {
        return respond(json!({"error":"not_found"}), 404, false);
    };
    let origin = req.headers().get("Origin")?;
    if origin
        .as_deref()
        .is_some_and(|origin| !route.allows_origin(origin))
    {
        return respond(json!({"error":"origin_not_allowed"}), 403, false);
    }
    // Public response metadata is applied consistently to normal, preflight and
    // failure responses; no cross-origin credentials are permitted.
    let cors = origin.as_deref() == Some(CLOUDFLARE_PAGES_ORIGIN)
        && route != QualityRoute::PublicDashboard;
    let mut response = dispatch_route(req, env, route, cors).await?;
    if route == QualityRoute::PublicDashboard
        && let Some(origin) = origin
    {
        let headers = response.headers_mut();
        headers.set("Access-Control-Allow-Origin", &origin)?;
        headers.set("Access-Control-Allow-Methods", "GET, OPTIONS")?;
        headers.set(
            "Access-Control-Allow-Headers",
            "apikey, authorization, x-client-info, content-type",
        )?;
    }
    Ok(response)
}

async fn dispatch_route(
    mut req: Request,
    env: &Env,
    route: QualityRoute,
    cors: bool,
) -> worker::Result<Response> {
    let method = match req.method() {
        Method::Get => RequestMethod::Get,
        Method::Post => RequestMethod::Post,
        Method::Options => RequestMethod::Options,
        _ => RequestMethod::Other,
    };
    match route.request(method, req.url()?.query().is_some()) {
        RequestDisposition::Dispatch => {}
        RequestDisposition::Preflight => return preflight(cors),
        RequestDisposition::Reject(status, error) => {
            return respond(json!({"error":error}), status, cors);
        }
    }
    if env
        .var("AUREKA_CALCULATORS_ENABLED")
        .map(|v| v.to_string())
        .ok()
        .as_deref()
        != Some("1")
    {
        return fail(AuthError::Unavailable, cors);
    }
    let result = if route == QualityRoute::PublicDashboard {
        timed(feed(env), 24).await
    } else {
        timed(
            async {
                let token = token(&req)?;
                let p: Period = bounded_body(&mut req, 4096).await?;
                let mut c = connect_binding(env, "CALCULATOR_HYPERDRIVE").await?;
                if route == QualityRoute::Inm {
                    inm(&mut c, &token, p.year, p.month.ok_or(AuthError::Invalid)?).await
                } else {
                    if p.month.is_some() {
                        return Err(AuthError::Invalid);
                    }
                    spm(&mut c, &token, p.year).await
                }
            },
            30,
        )
        .await
    };
    match result {
        Ok(v) => respond(v, 200, cors),
        Err(e) => fail(e, cors),
    }
}
