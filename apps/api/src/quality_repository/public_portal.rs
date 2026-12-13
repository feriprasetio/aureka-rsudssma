//! Public portal snapshot lifecycle. Not registered as a production route.
//! All writes require the verified actor and session-bound least-privilege RLS.
use super::canonical_encounter::{require, scoped_rooms};
use super::governance_rpc::{Caller, me};
use super::inm_repository::consume_inm_attestation;
use super::*;
use aureka_engine::publication::{PublicCount, safe_partition};
fn parse(s: String) -> Result<Value> {
    serde_json::from_str(&s).map_err(|_| RpcError::Database)
}
fn role(c: &Caller, approve: bool) -> Result<()> {
    if matches!(c.role.as_str(), "ADMIN" | "PMKP" | "DIREKTUR")
        || (!approve && c.role == "MANAGEMENT")
    {
        Ok(())
    } else {
        Err(RpcError::Forbidden)
    }
}
fn domain_ok(domain: &str) -> Result<()> {
    if matches!(domain, "inm" | "safety" | "risk") {
        Ok(())
    } else {
        Err(RpcError::Invalid)
    }
}
async fn lock(tx: &mut Transaction<'_, Postgres>, domain: &str) -> Result<()> {
    domain_ok(domain)?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('aureka-public-portal-'||$1))")
        .bind(domain)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
async fn period_ok(tx: &mut Transaction<'_, Postgres>, domain: &str, period: &str) -> Result<i32> {
    domain_ok(domain)?;
    let year = period
        .get(..4)
        .filter(|s| s.starts_with("20") && s.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|s| s.parse::<i32>().ok())
        .ok_or(RpcError::Invalid)?;
    let valid = if domain == "inm" {
        period.len() == 7
            && period.as_bytes()[4] == b'-'
            && matches!(
                period.get(5..),
                Some(
                    "01" | "02"
                        | "03"
                        | "04"
                        | "05"
                        | "06"
                        | "07"
                        | "08"
                        | "09"
                        | "10"
                        | "11"
                        | "12"
                )
            )
    } else {
        period.len() == 4
    };
    if !valid {
        return Err(RpcError::Invalid);
    }
    let current =
        sqlx::query_scalar::<_, String>("SELECT to_char(now() AT TIME ZONE 'Asia/Pontianak',$1)")
            .bind(if domain == "inm" { "YYYY-MM" } else { "YYYY" })
            .fetch_one(&mut **tx)
            .await?;
    if (domain == "inm" && period >= current.as_str())
        || (domain != "inm" && period > current.as_str())
    {
        return Err(RpcError::Invalid);
    }
    Ok(year)
}
fn partition(v: &Value) -> Result<Vec<PublicCount>> {
    let rows = v.as_array().ok_or(RpcError::Database)?;
    let counts: Vec<PublicCount> =
        serde_json::from_value(Value::Array(rows.clone())).map_err(|_| RpcError::Database)?;
    Ok(safe_partition(&counts))
}
/// Recompute the entire hospital aggregate from source, not submitted JSON.
/// The runtime pool must have complete hospital-wide read scope for this domain.
async fn source_aggregate(
    tx: &mut Transaction<'_, Postgres>,
    c: &Caller,
    domain: &str,
    year: i32,
) -> Result<Value> {
    if !matches!(
        c.role.as_str(),
        "ADMIN" | "PMKP" | "DIREKTUR" | "MANAGEMENT"
    ) {
        return Err(RpcError::Forbidden);
    }
    require(tx, c, "dashboard.read.infographics").await?;
    // Explicit domain permissions; never infer access from a dashboard role.
    require(
        tx,
        c,
        if domain == "safety" {
            "incident.read"
        } else {
            "risk.read"
        },
    )
    .await?;
    let sql = if domain == "safety" {
        r#"WITH rows AS MATERIALIZED(SELECT status,incident_type,extract(month FROM incident_date)::integer month FROM aureka_patient_safety.incidents
          WHERE incident_date>=make_date($1,1,1) AND incident_date<make_date($1+1,1,1)),
          monthly AS (SELECT m.n, count(r.month) n_count FROM generate_series(1,12)m(n) LEFT JOIN rows r ON r.month=m.n GROUP BY m.n)
          SELECT jsonb_build_object('total',(SELECT count(*) FROM rows),
          'monthly',(SELECT jsonb_agg(jsonb_build_object('label',$1::text||'-'||lpad(n::text,2,'0'),'count',n_count) ORDER BY n) FROM monthly),
          'classifications',(SELECT jsonb_agg(jsonb_build_object('label',k.label,'count',
              (SELECT count(*) FROM rows r WHERE r.incident_type=k.label AND r.status IN ('submitted','under_review','investigation','closed'))) ORDER BY k.ord)
              FROM (VALUES(1,'KPC'),(2,'KNC'),(3,'KTC'),(4,'KTD'),(5,'Sentinel')) k(ord,label)),
          'actions',jsonb_build_array(jsonb_build_object('label','Terbuka','count',(SELECT count(*) FROM rows WHERE lower(status) IN ('submitted','under_review','investigation'))),
          jsonb_build_object('label','Ditutup','count',(SELECT count(*) FROM rows WHERE lower(status) IN ('closed','resolved','selesai','ditutup')))))::text"#
    } else {
        r#"WITH rows AS MATERIALIZED(SELECT risk_level,created_at FROM aureka_risk.risk_register),
          monthly AS (SELECT m.n,count(r.created_at) n_count FROM generate_series(1,12)m(n)
          LEFT JOIN rows r ON extract(month FROM r.created_at AT TIME ZONE 'Asia/Pontianak')=m.n
          AND r.created_at>=make_timestamptz($1,1,1,0,0,0,'Asia/Pontianak') AND r.created_at<make_timestamptz($1+1,1,1,0,0,0,'Asia/Pontianak') GROUP BY m.n),
          levels AS (SELECT risk_level label,count(*) count FROM rows WHERE risk_level IN ('Very High','High','Moderate','Medium','Low','Very Low','Sangat Tinggi','Tinggi','Sedang','Rendah','Sangat Rendah') GROUP BY risk_level)
          SELECT jsonb_build_object('total',(SELECT count(*) FROM rows),
          'monthly',(SELECT jsonb_agg(jsonb_build_object('label',$1::text||'-'||lpad(n::text,2,'0'),'count',n_count) ORDER BY n) FROM monthly),
          'levels',coalesce((SELECT jsonb_agg(to_jsonb(l) ORDER BY label) FROM levels l),'[]'::jsonb))::text"#
    };
    let source = parse(
        sqlx::query_scalar::<_, String>(sql)
            .bind(year)
            .fetch_one(&mut **tx)
            .await?,
    )?;
    let mut result = serde_json::Map::new();
    let monthly = partition(&source["monthly"])?;
    if !monthly.is_empty() {
        result.insert(
            "monthly".into(),
            serde_json::to_value(monthly).map_err(|_| RpcError::Database)?,
        );
    }
    let key = if domain == "safety" {
        "actions"
    } else {
        "levels"
    };
    let p = partition(&source[key])?;
    let total = source["total"].as_f64().ok_or(RpcError::Database)?;
    if !p.is_empty() && p.iter().map(|x| x.count).sum::<f64>() == total {
        result.insert(
            key.into(),
            serde_json::to_value(p).map_err(|_| RpcError::Database)?,
        );
    }
    if domain == "safety"
        && let Some(classifications) = aureka_engine::public_feed::complete_incident_partition(
            &source["classifications"],
            total,
        )
    {
        result.insert("classifications".into(), classifications);
    }
    if result.is_empty() {
        return Err(RpcError::Conflict);
    }
    Ok(Value::Object(result))
}
async fn validate(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    domain: &str,
    period: &str,
    payload: &Value,
    consume: bool,
) -> Result<()> {
    let year = period_ok(tx, domain, period).await?;
    if !payload.is_object() || payload.to_string().len() > 65536 {
        return Err(RpcError::Invalid);
    }
    if domain == "inm" {
        require(tx, c, "quality.read.aggregate").await?;
        if !sqlx::query_scalar::<_, bool>(
            "SELECT aureka_system.native_validate_inm_publication($1,$2::text::jsonb)",
        )
        .bind(period)
        .bind(payload.to_string())
        .fetch_one(&mut **tx)
        .await?
        {
            return Err(RpcError::Invalid);
        }
        if consume {
            consume_inm_attestation(tx, actor, period, payload).await?;
        }
    } else {
        let expected = source_aggregate(tx, c, domain, year).await?;
        // PostgreSQL numeric equality and set containment preserve the source
        // contract, while array length checks reject repeated cells.
        let equal=sqlx::query_scalar::<_,bool>("SELECT $1::text::jsonb @> $2::text::jsonb AND $2::text::jsonb @> $1::text::jsonb
            AND NOT EXISTS(SELECT 1 FROM jsonb_each($1::text::jsonb) e WHERE CASE WHEN jsonb_typeof(e.value)='array' THEN
            jsonb_array_length(e.value) IS DISTINCT FROM jsonb_array_length(($2::text::jsonb)->e.key) ELSE true END)")
            .bind(payload.to_string()).bind(expected.to_string()).fetch_one(&mut **tx).await?;
        if !equal {
            return Err(RpcError::Conflict);
        }
    }
    Ok(())
}
async fn draft(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    domain: &str,
    period: &str,
    payload: &Value,
) -> Result<Uuid> {
    let id = sqlx::query_scalar::<_, String>(
        "INSERT INTO aureka_system.public_portal_snapshots(domain,period_label,payload,created_by)
        VALUES($1,$2,$3::text::jsonb,$4::text::uuid) RETURNING id::text",
    )
    .bind(domain)
    .bind(period)
    .bind(payload.to_string())
    .bind(actor.to_string())
    .fetch_one(&mut **tx)
    .await?;
    Uuid::parse_str(&id).map_err(|_| RpcError::Database)
}
async fn supersede(tx: &mut Transaction<'_, Postgres>, domain: &str) -> Result<()> {
    sqlx::query("UPDATE aureka_system.public_portal_snapshots SET status='superseded' WHERE domain=$1 AND status='published'").bind(domain).execute(&mut **tx).await?;
    Ok(())
}
impl QualityRepository {
    pub async fn stage_public_portal_snapshot(
        &self,
        actor: Uuid,
        domain: &str,
        period: &str,
        payload: Value,
    ) -> Result<Uuid> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        role(&c, false)?;
        lock(&mut tx, domain).await?;
        validate(&mut tx, actor, &c, domain, period, &payload, true).await?;
        let key = draft(&mut tx, actor, domain, period, &payload).await?;
        tx.commit().await?;
        Ok(key)
    }
    pub async fn approve_public_portal_snapshot(&self, actor: Uuid, id: Uuid) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        role(&c, true)?;
        let domain=sqlx::query_scalar::<_,String>("SELECT domain FROM aureka_system.public_portal_snapshots WHERE id=$1::text::uuid AND status='draft'")
            .bind(id.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        lock(&mut tx, &domain).await?;
        let (period,raw,creator)=sqlx::query_as::<_,(String,String,String)>("SELECT period_label,payload::text,created_by::text FROM aureka_system.public_portal_snapshots
            WHERE id=$1::text::uuid AND domain=$2 AND status='draft' FOR UPDATE").bind(id.to_string()).bind(&domain).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        if creator == actor.to_string() {
            return Err(RpcError::Forbidden);
        }
        if sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_system.public_portal_snapshots WHERE domain=$1 AND
            ((status='published' AND period_label>$2) OR (status='withdrawn' AND period_label=$2)))").bind(&domain).bind(&period).fetch_one(&mut *tx).await?{return Err(RpcError::Conflict);}
        validate(&mut tx, actor, &c, &domain, &period, &parse(raw)?, true).await?;
        supersede(&mut tx, &domain).await?;
        if sqlx::query("UPDATE aureka_system.public_portal_snapshots SET status='published',approved_by=$2::text::uuid,published_at=now()
            WHERE id=$1::text::uuid AND status='draft'").bind(id.to_string()).bind(actor.to_string()).execute(&mut *tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
        tx.commit().await?;
        Ok(true)
    }
    pub async fn withdraw_public_portal_snapshot(&self, actor: Uuid, id: Uuid) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        role(&c, true)?;
        let domain = sqlx::query_scalar::<_, String>(
            "SELECT domain FROM aureka_system.public_portal_snapshots WHERE id=$1::text::uuid",
        )
        .bind(id.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        let Some(domain) = domain else {
            tx.commit().await?;
            return Ok(false);
        };
        lock(&mut tx, &domain).await?;
        let changed=sqlx::query("UPDATE aureka_system.public_portal_snapshots SET status='withdrawn',withdrawn_at=now() WHERE id=$1::text::uuid AND status='published'")
            .bind(id.to_string()).execute(&mut *tx).await?.rows_affected()==1;
        tx.commit().await?;
        Ok(changed)
    }
    pub async fn public_auto_policy(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        role(&c, false)?;
        let enabled = sqlx::query_scalar::<_, bool>(
            "SELECT enabled FROM aureka_system.public_auto_policy WHERE singleton",
        )
        .fetch_optional(&mut *tx)
        .await?
        .unwrap_or(false);
        tx.commit().await?;
        Ok(serde_json::json!({"enabled":enabled}))
    }
    pub async fn set_public_auto_policy(&self, actor: Uuid, enabled: bool) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if c.role != "DIREKTUR" {
            return Err(RpcError::Forbidden);
        }
        lock(&mut tx, "inm").await?;
        sqlx::query("WITH policy AS (INSERT INTO aureka_system.public_auto_policy(singleton,enabled,approved_by,updated_at)
            VALUES(true,$1,$2::text::uuid,clock_timestamp()) ON CONFLICT(singleton) DO UPDATE SET
            enabled=excluded.enabled,approved_by=excluded.approved_by,updated_at=excluded.updated_at RETURNING *)
            INSERT INTO aureka_system.public_auto_policy_events(enabled,actor_id,changed_at) SELECT enabled,approved_by,updated_at FROM policy")
            .bind(enabled).bind(actor.to_string()).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(true)
    }
    pub async fn auto_sync_public_snapshot(
        &self,
        actor: Uuid,
        domain: &str,
        period: &str,
        payload: Value,
    ) -> Result<String> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        role(&c, false)?;
        period_ok(&mut tx, domain, period).await?;
        if !payload.is_object() || payload.to_string().len() > 65536 {
            return Err(RpcError::Invalid);
        }
        lock(&mut tx, domain).await?;
        let raw = payload.to_string();
        let state=sqlx::query_scalar::<_,String>("SELECT CASE
            WHEN EXISTS(SELECT 1 FROM aureka_system.public_portal_snapshots WHERE domain=$1 AND status='published' AND period_label>$2) THEN 'older'
            WHEN EXISTS(SELECT 1 FROM aureka_system.public_portal_snapshots WHERE domain=$1 AND status='published' AND period_label=$2 AND payload=$3::text::jsonb) THEN 'unchanged'
            WHEN EXISTS(SELECT 1 FROM aureka_system.public_portal_snapshots WHERE domain=$1 AND status='withdrawn' AND period_label=$2) THEN 'withdrawn'
            WHEN EXISTS(SELECT 1 FROM aureka_system.public_portal_snapshots WHERE domain=$1 AND status='draft' AND period_label=$2 AND payload=$3::text::jsonb) THEN 'review'
            ELSE 'new' END").bind(domain).bind(period).bind(&raw).fetch_one(&mut *tx).await?;
        if state != "new" {
            tx.commit().await?;
            return Ok(state);
        }
        let policy = if domain == "inm"
            && role(&c, true).is_ok()
            && payload["indicators"]
                .as_array()
                .is_some_and(|a| a.len() == 13)
        {
            sqlx::query_as::<_,(String,String)>("SELECT p.approved_by::text,p.updated_at::text FROM aureka_system.public_auto_policy p
                JOIN aureka_system.user_profiles u ON u.user_id=p.approved_by JOIN aureka_system.app_roles r ON r.id=u.role_id
                JOIN aureka_auth.auth_users a ON a.id=u.user_id
                WHERE p.singleton AND p.enabled AND p.approved_by<>$1::text::uuid AND u.is_active AND u.deactivated_at IS NULL
                AND NOT u.must_change_password AND a.disabled_at IS NULL AND r.is_active AND r.code='DIREKTUR'
                AND NOT EXISTS(SELECT 1 FROM aureka_system.public_portal_snapshots WHERE domain='inm' AND status='published' AND period_label>=$2)
                AND NOT EXISTS(SELECT 1 FROM aureka_system.public_portal_snapshots WHERE domain='inm' AND status='withdrawn' AND withdrawn_at>=p.updated_at)
                FOR SHARE OF p,u,r,a").bind(actor.to_string()).bind(period).fetch_optional(&mut *tx).await?
        } else {
            None
        };
        validate(&mut tx, actor, &c, domain, period, &payload, true).await?;
        let state = if let Some((approver, at)) = policy {
            supersede(&mut tx, domain).await?;
            sqlx::query("INSERT INTO aureka_system.public_portal_snapshots(domain,period_label,payload,status,created_by,approved_by,published_at,publication_mode,policy_approved_at)
                VALUES($1,$2,$3::text::jsonb,'published',$4::text::uuid,$5::text::uuid,now(),'automatic',$6::text::timestamptz)")
                .bind(domain).bind(period).bind(raw).bind(actor.to_string()).bind(approver).bind(at).execute(&mut *tx).await?;
            "published"
        } else {
            draft(&mut tx, actor, domain, period, &payload).await?;
            "staged"
        };
        tx.commit().await?;
        Ok(state.into())
    }
    pub async fn manage_public_portal_snapshots(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        role(&c, false)?;
        let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY created_at DESC,id),'[]'::jsonb)::text FROM(
            SELECT id,domain,period_label period,status,payload,created_at,created_by,approved_by,published_at,publication_mode,policy_approved_at
            FROM aureka_system.public_portal_snapshots ORDER BY created_at DESC,id LIMIT 100)x").fetch_one(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn public_sync_periods(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        role(&c, false)?;
        require(&mut tx, &c, "quality.read.aggregate").await?;
        let rooms = scoped_rooms(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(p.period ORDER BY p.period DESC),'[]'::jsonb)::text FROM(
            SELECT DISTINCT to_char(r.record_date,'YYYY-MM') period FROM aureka_quality.quality_records r
            WHERE r.room_id=ANY($1::bigint[]) AND r.status='validated' AND r.archived_at IS NULL
            AND r.record_date<date_trunc('month',now() AT TIME ZONE 'Asia/Pontianak')::date
            AND r.record_date>=date_trunc('month',now() AT TIME ZONE 'Asia/Pontianak')::date-interval '24 months'
            AND EXISTS(SELECT 1 FROM aureka_quality.indicator_profiles i WHERE i.room_id=r.room_id AND i.profile_year=r.profile_year AND i.is_active AND i.status='published' AND i.indicator_type ILIKE 'INM%')
            ORDER BY period DESC LIMIT 3)p").bind(rooms).fetch_one(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
}
/// Dedicated public-only pool. Must be granted a projection of published rows
/// only; never construct from a general clinical or management pool.
pub struct PublicSnapshotReader {
    pool: PgPool,
}
impl PublicSnapshotReader {
    pub fn new_internal(pool: PgPool) -> Self {
        Self { pool }
    }
    /// Candidate static publication export. The configured pool must be
    /// restricted to published snapshots; no frontend route or deployment is
    /// authorized by this method. Legacy level-only risk snapshots remain null.
    pub async fn public_visuals(&self) -> Result<Value> {
        let published = self.public_intelligence().await?;
        Ok(aureka_engine::public_feed::public_visual_snapshot(
            &published,
        ))
    }

    pub async fn public_intelligence(&self) -> Result<Value> {
        parse(sqlx::query_scalar::<_,String>("SELECT jsonb_object_agg(d.domain,(SELECT jsonb_build_object('period',s.period_label,'published_at',s.published_at,'payload',s.payload)
            FROM aureka_system.public_portal_snapshots s WHERE s.domain=d.domain AND s.status='published' ORDER BY s.published_at DESC,s.id LIMIT 1))::text
            FROM (VALUES('inm'),('safety'),('risk'))d(domain)").fetch_one(&self.pool).await?)
    }
}
