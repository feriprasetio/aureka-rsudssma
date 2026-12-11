//! Native INM source and attestation candidates. Raw rows are strictly
//! internal calculator inputs, never HTTP responses or publicly accessible DTOs.
use super::canonical_encounter::{require, scoped_rooms};
use super::governance_rpc::me;
use super::*;
use aureka_engine::public_feed::{self, Domain};
const SCOPE: &str = r#"SELECT (aureka_system.inm_source_fingerprint($1)||jsonb_build_object('profile_rows',coalesce((
  select jsonb_agg(jsonb_build_object(
   'id',p.id,'room_id',p.room_id,'code',p.code,'title',p.title,'indicator_type',p.indicator_type,'category',p.category,
   'unit_of_measure',p.unit_of_measure,'target_text',p.target_text,'target_operator',p.target_operator,'target_value',p.target_value,
   'numerator_definition',p.numerator_definition,'denominator_definition',p.denominator_definition,'measurement_grain',p.measurement_grain,
   'schema_json',p.schema_json,'options_json',p.options_json,'version',p.version,'profile_year',p.profile_year
  ) order by p.room_id,p.code,p.id)
  from aureka_quality.indicator_profiles p where p.profile_year=$1 and p.status='published' and p.is_active and p.indicator_type ilike 'INM%'
 ),'[]'::jsonb)))::text"#;
const PAGE: &str = r#"SELECT (coalesce((
  with profiles as materialized (
   select p.id,p.room_id from aureka_quality.indicator_profiles p
   where p.profile_year=$1 and p.status='published' and p.is_active and p.indicator_type ilike 'INM%'
  ), page as materialized (
   select r.id,r.room_id,r.profile_year,r.record_date,r.status,r.created_at,r.updated_at,r.measurement_grain,r.core_data
   from aureka_quality.quality_records r where r.profile_year=$1 and r.status='validated' and r.archived_at is null
   and r.room_id in (select room_id from profiles)
   order by r.created_at desc,r.id offset $2 limit $3
  ), reviews as (
   select rr.record_id,jsonb_agg(jsonb_build_object('record_id',rr.record_id,'indicator_id',rr.indicator_id,
    'review_status',rr.review_status,'response_code',rr.response_code,'response_label',rr.response_label,'raw_value',rr.raw_value)
    order by rr.indicator_id,rr.id) as rows
   from aureka_quality.quality_record_responses rr join page r on r.id=rr.record_id join profiles p on p.id=rr.indicator_id
   group by rr.record_id
  )
  select jsonb_agg(jsonb_build_object('id',r.id,'room_id',r.room_id,'profile_year',r.profile_year,
   'record_date',r.record_date,'status',r.status,'created_at',r.created_at,'updated_at',r.updated_at,'measurement_grain',r.measurement_grain,
   'indicator_values',r.core_data->'indicator_values','source_import',r.core_data->'source_import',
   'core_record_date',r.core_data->>'record_date','admission_at',r.core_data->>'admission_at','admit',r.core_data->'admit',
   'form_fields',r.core_data->'form_fields','form_data',r.core_data->'form_data','review_rows',coalesce(v.rows,'[]'::jsonb))
   order by r.created_at desc,r.id)
  from page r left join reviews v on v.record_id=r.id
 ),'[]'::jsonb))::text"#;
const PERIODS: &str = r#"SELECT (with bounds as (select date_trunc('month',now() at time zone 'Asia/Pontianak')::date as cutoff),
 periods as (
  select distinct to_char(q.record_date,'YYYY-MM') as period
  from aureka_quality.quality_records q cross join bounds b
  where q.status='validated' and q.archived_at is null and q.record_date<b.cutoff
   and q.record_date>=b.cutoff-interval '24 months'
   and exists(select 1 from aureka_quality.indicator_profiles p
    where p.room_id=q.room_id and p.profile_year=q.profile_year and p.status='published' and p.is_active and p.indicator_type ilike 'INM%')
  order by period desc limit 3
 )
 select coalesce(jsonb_agg(period order by period desc),'[]'::jsonb) from periods)::text"#;

fn parse(s: String) -> Result<Value> {
    serde_json::from_str(&s).map_err(|_| RpcError::Database)
}
async fn fingerprint(tx: &mut Transaction<'_, Postgres>, year: i32) -> Result<Value> {
    parse(
        sqlx::query_scalar::<_, String>("SELECT aureka_system.inm_source_fingerprint($1)::text")
            .bind(year)
            .fetch_one(&mut **tx)
            .await?,
    )
}
async fn authorized_scope(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    year: i32,
) -> Result<Value> {
    if !(2000..=2099).contains(&year) {
        return Err(RpcError::Invalid);
    }
    let c = me(tx, actor).await?;
    if !matches!(
        c.role.as_str(),
        "ADMIN" | "PMKP" | "DIREKTUR" | "MANAGEMENT"
    ) {
        return Err(RpcError::Forbidden);
    }
    require(tx, &c, "quality.read.aggregate").await?;
    let rooms = scoped_rooms(tx, actor, &c, None).await?;
    let denied = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM aureka_quality.indicator_profiles
        WHERE profile_year=$1 AND status='published' AND is_active AND indicator_type ILIKE 'INM%'
        AND NOT room_id=ANY($2::bigint[]))",
    )
    .bind(year)
    .bind(rooms)
    .fetch_one(&mut **tx)
    .await?;
    if denied {
        return Err(RpcError::Forbidden);
    }
    fingerprint(tx, year).await
}
fn period_year(period: &str) -> Result<i32> {
    if period.len() != 7
        || !period.starts_with("20")
        || period.as_bytes()[4] != b'-'
        || !matches!(
            period.get(5..),
            Some("01" | "02" | "03" | "04" | "05" | "06" | "07" | "08" | "09" | "10" | "11" | "12")
        )
    {
        return Err(RpcError::Invalid);
    }
    period
        .get(..4)
        .and_then(|s| s.parse::<i32>().ok())
        .ok_or(RpcError::Invalid)
}
fn valid_digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
async fn feed_year(tx: &mut Transaction<'_, Postgres>, year: i32) -> Result<()> {
    let current = sqlx::query_scalar::<_, i32>(
        "SELECT extract(year FROM now() AT TIME ZONE 'Asia/Pontianak')::integer",
    )
    .fetch_one(&mut **tx)
    .await?;
    if !(current - 2..=current).contains(&year) {
        return Err(RpcError::Invalid);
    }
    Ok(())
}
/// Consume a recent server attestation within the publication transaction.
pub(super) async fn consume_inm_attestation(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    period: &str,
    payload: &Value,
) -> Result<()> {
    let year = period_year(period)?;
    let scope = authorized_scope(tx, actor, year).await?;
    let digest = text(&scope, "fingerprint").ok_or(RpcError::Database)?;
    let count = sqlx::query("DELETE FROM aureka_system.inm_server_attestations
        WHERE actor_id=$1::text::uuid AND period_label=$2 AND payload=$3::text::jsonb AND source_fingerprint=$4
        AND created_at>=now()-interval '120 seconds'")
        .bind(actor.to_string()).bind(period).bind(payload.to_string()).bind(digest)
        .execute(&mut **tx).await?.rows_affected();
    if count != 1 {
        return Err(RpcError::Conflict);
    }
    Ok(())
}
impl QualityRepository {
    pub async fn inm_server_scope(&self, actor: Uuid, year: i32) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let result = authorized_scope(&mut tx, actor, year).await?;
        tx.commit().await?;
        Ok(result)
    }
    /// Trusted calculator only. payload must originate from the server's
    /// calculation, NOT from arbitrary user input or a claimed client fingerprint.
    pub async fn register_inm_server_attestation(
        &self,
        actor: Uuid,
        period: &str,
        payload: Value,
        digest: &str,
    ) -> Result<bool> {
        let year = period_year(period)?;
        if !payload.is_object() || payload.to_string().len() > 65536 || !valid_digest(digest) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let scope = authorized_scope(&mut tx, actor, year).await?;
        if text(&scope, "fingerprint") != Some(digest) || scope["profiles"].as_i64() != Some(13) {
            return Err(RpcError::Conflict);
        }
        sqlx::query("DELETE FROM aureka_system.inm_server_attestations WHERE created_at<now()-interval '10 minutes'")
            .execute(&mut *tx).await?;
        sqlx::query("INSERT INTO aureka_system.inm_server_attestations(actor_id,period_label,payload,source_fingerprint)
            VALUES($1::text::uuid,$2,$3::text::jsonb,$4) ON CONFLICT(actor_id,period_label) DO UPDATE SET
            payload=excluded.payload,source_fingerprint=excluded.source_fingerprint,created_at=now()")
            .bind(actor.to_string()).bind(period).bind(payload.to_string()).bind(digest).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(true)
    }
}

/// This separate repository is for a dedicated trusted calculator role, never
/// a browser-selected actor or ordinary user pool. Do not register raw routes.
/// Dedicated database grants and RLS must be established before construction.
pub struct InmSourceRepository {
    pool: PgPool,
}
impl InmSourceRepository {
    pub fn new_internal(pool: PgPool) -> Self {
        Self { pool }
    }
    pub async fn live_dashboard_periods(&self) -> Result<Value> {
        parse(
            sqlx::query_scalar::<_, String>(PERIODS)
                .fetch_one(&self.pool)
                .await?,
        )
    }
    /// Read all bounded source pages in ONE repeatable-read snapshot.
    /// The returned private envelope must never be logged or serialized to clients.
    pub async fn load_inm_snapshot(&self, year: i32) -> Result<(Value, Vec<Value>)> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await?;
        feed_year(&mut tx, year).await?;
        let scope = parse(
            sqlx::query_scalar::<_, String>(SCOPE)
                .bind(year)
                .fetch_one(&mut *tx)
                .await?,
        )?;
        let profiles = scope["profile_rows"].as_array().ok_or(RpcError::Database)?;
        let count = scope["records"].as_u64().ok_or(RpcError::Database)?;
        if profiles.len() != 13 || scope["profiles"].as_u64() != Some(13) || count > 100000 {
            return Err(RpcError::Conflict);
        }
        let mut result = Vec::with_capacity(count as usize);
        let mut seen = HashSet::new();
        for offset in (0..count).step_by(400) {
            let page = parse(
                sqlx::query_scalar::<_, String>(PAGE)
                    .bind(year)
                    .bind(offset as i64)
                    .bind(400i64)
                    .fetch_one(&mut *tx)
                    .await?,
            )?;
            let projected = aureka_engine::inm_source_projection::project_internal_page(
                &page,
                &scope["profile_rows"],
                aureka_engine::inm_source_projection::SourceProjection::EffectiveFull,
            )
            .map_err(|_| RpcError::Invalid)?;
            let rows = projected.as_array().ok_or(RpcError::Database)?;
            if rows.len() != (count - offset).min(400) as usize {
                return Err(RpcError::Conflict);
            }
            for r in rows {
                if !seen.insert(text(r, "id").ok_or(RpcError::Database)?.to_owned()) {
                    return Err(RpcError::Conflict);
                }
                result.push(r.clone());
            }
        }
        if result.len() != count as usize {
            return Err(RpcError::Conflict);
        }
        tx.commit().await?;
        Ok((scope, result))
    }
    /// Public-safe aggregate payload, with no patient/staff/unit filter.
    pub async fn live_dashboard_aggregates(&self) -> Result<Value> {
        let raw=sqlx::query_scalar::<_,String>(r#"WITH bounds AS (
            SELECT date_trunc('month',now() AT TIME ZONE 'Asia/Pontianak')::date cutoff,
            extract(year FROM date_trunc('month',now() AT TIME ZONE 'Asia/Pontianak')-interval '1 day')::integer yr,
            to_char(now() AT TIME ZONE 'Asia/Pontianak','YYYY-MM-DD') today
        ), inc AS MATERIALIZED (
            SELECT i.incident_type,i.status,i.incident_date FROM aureka_patient_safety.incidents i CROSS JOIN bounds b
            WHERE i.status IN ('submitted','under_review','investigation','closed')
            AND i.incident_date>=make_date(b.yr,1,1) AND i.incident_date<b.cutoff
        ), inc_month AS (SELECT to_char(incident_date,'YYYY-MM') label,count(*) count FROM inc GROUP BY 1),
        classes AS (SELECT CASE upper(btrim(incident_type)) WHEN 'KPC' THEN 'KPC' WHEN 'KNC' THEN 'KNC'
            WHEN 'KTC' THEN 'KTC' WHEN 'KTD' THEN 'KTD' WHEN 'SENTINEL' THEN 'Sentinel' ELSE NULL END label,count(*) count FROM inc GROUP BY 1),
        levels AS (SELECT risk_level label,count(*) count FROM aureka_risk.risk_register GROUP BY 1),
        risk_month AS (SELECT to_char(created_at AT TIME ZONE 'Asia/Pontianak','YYYY-MM') label,count(*) count
            FROM aureka_risk.risk_register CROSS JOIN bounds b WHERE created_at>=make_date(b.yr,1,1)::timestamp AT TIME ZONE 'Asia/Pontianak'
            AND created_at<b.cutoff::timestamp AT TIME ZONE 'Asia/Pontianak' GROUP BY 1)
        SELECT jsonb_build_object('safety',jsonb_build_object('period',b.yr::text,'payload',jsonb_build_object(
            'monthly',(SELECT jsonb_agg(to_jsonb(x) ORDER BY label) FROM inc_month x),
            'classifications',(SELECT CASE WHEN count(*) FILTER(WHERE label IS NULL)>0 THEN NULL ELSE jsonb_agg(to_jsonb(x) ORDER BY label) END FROM classes x),
            'actions',(SELECT jsonb_build_array(jsonb_build_object('label','Terbuka','count',count(*) FILTER(WHERE status<>'closed')),
                jsonb_build_object('label','Ditutup','count',count(*) FILTER(WHERE status='closed'))) FROM inc))),
            'risk',jsonb_build_object('period','Posisi '||b.today||' / tren '||b.yr::text,'payload',jsonb_build_object(
            'levels',(SELECT jsonb_agg(to_jsonb(x) ORDER BY label) FROM levels x),
            'monthly',(SELECT jsonb_agg(to_jsonb(x) ORDER BY label) FROM risk_month x),
            'controls',(SELECT jsonb_build_array(jsonb_build_object('label','Terkendali/diterima','count',count(*) FILTER(WHERE status IN ('Controlled','Accepted'))),
                jsonb_build_object('label','Belum terkendali','count',count(*) FILTER(WHERE status IN ('Open','In Progress')))) FROM aureka_risk.risk_register))))::text FROM bounds b"#)
            .fetch_one(&self.pool).await?;
        let raw = parse(raw)?;
        Ok(
            serde_json::json!({"safety":public_feed::public_aggregate(&raw["safety"],Domain::Safety),
            "risk":public_feed::public_aggregate(&raw["risk"],Domain::Risk)}),
        )
    }
}

impl InmSourceRepository {
    /// Trusted internal source -> hydrated observations -> public-safe INM.
    /// No input dataset is accepted from the client. Source fingerprint and
    /// complete count are checked by load_inm_snapshot.
    pub async fn calculate_inm(&self, year: i32, month: i32) -> Result<(String, Value, Value)> {
        if !(1..=12).contains(&month) {
            return Err(RpcError::Invalid);
        }
        let (scope, flat) = self.load_inm_snapshot(year).await?;
        let profiles = scope["profile_rows"].as_array().ok_or(RpcError::Database)?;
        let rows = aureka_engine::quality_results::hydrate_inm(profiles, &flat)
            .map_err(|_| RpcError::Conflict)?;
        let results =
            aureka_engine::quality_results::calculate_results(profiles, &rows, year, false)
                .map_err(|_| RpcError::Conflict)?;
        let results: Vec<aureka_engine::publication::IndicatorResult> =
            serde_json::from_value(serde_json::json!(results)).map_err(|_| RpcError::Database)?;
        let payload = aureka_engine::publication::build_public_inm(&results, year, month)
            .map_err(|_| RpcError::Conflict)?;
        let live = aureka_engine::public_feed::public_inm(&results, year, month)
            .map_err(|_| RpcError::Conflict)?;
        let digest = text(&scope, "fingerprint")
            .filter(|s| valid_digest(s))
            .ok_or(RpcError::Database)?
            .to_owned();
        Ok((
            digest,
            serde_json::to_value(payload).map_err(|_| RpcError::Database)?,
            live,
        ))
    }
}
impl QualityRepository {
    /// Trusted endpoint adapter calls with actor from current session and a
    /// separately configured read-only source pool. Recheck actor/source at
    /// attestation registration. Never allow caller-supplied payload/digest.
    pub async fn calculate_inm_attested(
        &self,
        actor: Uuid,
        source: &InmSourceRepository,
        year: i32,
        month: i32,
    ) -> Result<Value> {
        if !(2000..=2099).contains(&year) || !(1..=12).contains(&month) {
            return Err(RpcError::Invalid);
        }
        let before = self.inm_server_scope(actor, year).await?;
        if before["profiles"].as_u64() != Some(13) {
            return Err(RpcError::Conflict);
        }
        let (digest, payload, _) = source.calculate_inm(year, month).await?;
        if before["fingerprint"].as_str() != Some(&digest) {
            return Err(RpcError::Conflict);
        }
        let period = format!("{year}-{month:02}");
        if !self
            .register_inm_server_attestation(actor, &period, payload.clone(), &digest)
            .await?
        {
            return Err(RpcError::Conflict);
        }
        Ok(
            serde_json::json!({"period":period,"payload":payload,"engine":"shared_quality_results_v1_candidate"}),
        )
    }
}
