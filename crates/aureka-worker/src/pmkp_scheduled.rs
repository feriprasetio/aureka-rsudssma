//! Platform scheduled report candidate; no public HTTP write endpoint.
use crate::{native_auth::AuthError, native_auth_routes::connect_binding, pmkp_report};
use serde_json::Value;
use tokio_postgres::IsolationLevel;
use worker::{Date, Env, ScheduleContext, ScheduledEvent, event};

type R<T> = std::result::Result<T, AuthError>;
const REPORT_SQL: &str = include_str!("pmkp_report_query.sql");
const PERIOD_SQL: &str = "WITH local_day AS (
    SELECT (to_timestamp($1::bigint::double precision/1000)
      AT TIME ZONE 'Asia/Pontianak')::date AS day
), closed_month AS (
    SELECT day,(date_trunc('month',day::timestamp)-interval '1 month')::date AS period
    FROM local_day
)
SELECT to_char(day,'YYYY-MM-DD'),to_char(period,'YYYY-MM-DD'),
       extract(year FROM period)::integer,extract(month FROM period)::integer
FROM closed_month";

async fn persist(env: &Env, at: i64) -> R<bool> {
    let mut client = connect_binding(env, "PMKP_REPORT_HYPERDRIVE").await?;
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    tx.batch_execute("SET LOCAL statement_timeout = '20s'; SET LOCAL lock_timeout = '2s'")
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let role = tx
        .query_one(
            "SELECT current_user='aureka_pmkp_report_runtime'
             AND session_user=current_user AND NOT rolsuper AND NOT rolbypassrls
             AND NOT rolcreaterole AND NOT rolcreatedb AND NOT rolreplication
             AND NOT EXISTS(SELECT 1 FROM pg_auth_members m WHERE m.member=r.oid)
             FROM pg_roles r WHERE rolname=current_user",
            &[],
        )
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if role.try_get::<_, bool>(0).ok() != Some(true) {
        return Err(AuthError::Unavailable);
    }
    let scoped = tx
        .query_one(
            "SELECT count(*)=10 AND bool_and(c.relrowsecurity AND c.relforcerowsecurity
             AND NOT pg_has_role(current_user,c.relowner,'MEMBER')
             AND EXISTS(SELECT 1 FROM pg_policies p WHERE p.schemaname=n.nspname
               AND p.tablename=c.relname AND p.policyname='pmkp_automation_read'
               AND p.cmd='SELECT' AND current_user=ANY(p.roles)))
             FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace
             WHERE (n.nspname,c.relname) IN (
               ('aureka_quality','indicator_profiles'),('aureka_quality','spm_indicators'),
               ('aureka_quality','spm_monthly_measurements'),('aureka_quality','quality_monthly_reviews'),
               ('aureka_quality','monthly_report_validations'),('aureka_risk','risk_register'),
               ('aureka_risk','mitigation_plans'),('aureka_risk','fmea_analyses'),
               ('aureka_governance','actions'),('aureka_patient_safety','incidents'))",
            &[],
        )
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if scoped.try_get::<_, bool>(0).ok() != Some(true) {
        return Err(AuthError::Unavailable);
    }
    let period = tx
        .query_one(PERIOD_SQL, &[&at])
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let as_of: &str = period.try_get(0).map_err(|_| AuthError::Unavailable)?;
    let start: &str = period.try_get(1).map_err(|_| AuthError::Unavailable)?;
    let year: i32 = period.try_get(2).map_err(|_| AuthError::Unavailable)?;
    let month: i32 = period.try_get(3).map_err(|_| AuthError::Unavailable)?;
    let invocation = format!("cf-pmkp-daily-{at}");
    let existing = tx
        .query_opt(
            "SELECT 1 FROM aureka_automation.daily_reports
             WHERE as_of_date=$1::text::date OR invocation_id=$2 LIMIT 1",
            &[&as_of, &invocation],
        )
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if existing.is_some() {
        tx.commit().await.map_err(|_| AuthError::Unavailable)?;
        return Ok(false);
    }
    let row = tx
        .query_one(REPORT_SQL, &[&year, &month, &as_of, &start])
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let raw: &str = row.try_get(0).map_err(|_| AuthError::Unavailable)?;
    if raw.len() > 4096 {
        return Err(AuthError::Unavailable);
    }
    let report: Value = serde_json::from_str(raw).map_err(|_| AuthError::Unavailable)?;
    if !pmkp_report::valid_counts(&report) {
        return Err(AuthError::Unavailable);
    }
    let inserted = tx
        .execute(
            "INSERT INTO aureka_automation.daily_reports
             (as_of_date,period_start,invocation_id,report)
             VALUES($1::text::date,$2::text::date,$3,$4::text::jsonb)
             ON CONFLICT DO NOTHING",
            &[&as_of, &start, &invocation, &raw],
        )
        .await
        .map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(inserted == 1)
}

async fn run_proactive_alerts(env: &Env) {
    if let Ok(client) = connect_binding(env, "WORKSHEET_HYPERDRIVE").await {
        if !crate::static_check(
            &client,
            "SELECT current_database()='neondb' AND current_user='aureka_worksheet_runtime' AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreaterole FROM pg_roles WHERE rolname=current_user",
        )
        .await
        {
            return;
        }
        let _ = client
            .query_one(
                "SELECT aureka_worksheets.rpc_cron_generate_alerts('{}'::jsonb)::text",
                &[],
            )
            .await;
    }
}

#[event(scheduled)]
async fn scheduled(event: ScheduledEvent, env: Env, _ctx: ScheduleContext) {
    if env
        .var("AUREKA_PMKP_REPORT_ENABLED")
        .ok()
        .map(|v| v.to_string())
        .as_deref()
        != Some("1")
    {
        return;
    }
    let Some(at) = pmkp_report::delivery(&event.cron(), event.schedule(), Date::now().as_millis())
    else {
        panic!("PMKP scheduled delivery rejected");
    };
    if persist(&env, at).await.is_err() {
        panic!("PMKP scheduled report unavailable");
    }
    run_proactive_alerts(&env).await;
}
