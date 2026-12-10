//! Monthly report reviews and scoped reporting counts. Source review and
//! previous-calendar-month attestation are intentionally distinct contracts.
use super::canonical_encounter::scoped_rooms;
use super::governance_rpc::me;
use super::*;

fn valid_month(room: i64, year: i32, month: i32) -> Result<()> {
    if room <= 0 || !(2020..=2100).contains(&year) || !(1..=12).contains(&month) {
        return Err(RpcError::Invalid);
    }
    Ok(())
}
fn parse(raw: String) -> Result<Value> {
    serde_json::from_str(&raw).map_err(|_| RpcError::Database)
}
type Counts = (i32, i32, i32, Option<String>);
async fn review_counts(
    tx: &mut Transaction<'_, Postgres>,
    room: i64,
    year: i32,
    month: i32,
) -> Result<Counts> {
    Ok(sqlx::query_as::<_,Counts>("WITH b AS (
        SELECT make_date($2,$3,1) s,(make_date($2,$3,1)+interval '1 month')::date e
    ), q AS (
        SELECT count(*)::integer n,max(updated_at) latest FROM aureka_quality.quality_records,b WHERE room_id=$1 AND archived_at IS NULL
        AND coalesce(record_date,(created_at AT TIME ZONE 'Asia/Pontianak')::date)>=b.s
        AND coalesce(record_date,(created_at AT TIME ZONE 'Asia/Pontianak')::date)<b.e
    ), p AS (
        SELECT count(*)::integer n,max(updated_at) latest FROM aureka_quality.clinical_pathway_audits,b WHERE room_id=$1 AND status<>'archived'
        AND coalesce(admission_date,(created_at AT TIME ZONE 'Asia/Pontianak')::date)>=b.s
        AND coalesce(admission_date,(created_at AT TIME ZONE 'Asia/Pontianak')::date)<b.e
    ), d AS (
        SELECT count(*)::integer n,max(updated_at) latest FROM aureka_quality.clinical_death_audits,b WHERE room_id=$1 AND status<>'archived'
        AND created_at>=b.s::timestamp AT TIME ZONE 'Asia/Pontianak' AND created_at<b.e::timestamp AT TIME ZONE 'Asia/Pontianak'
    ) SELECT q.n,p.n,d.n,greatest(q.latest,p.latest,d.latest)::text FROM q,p,d")
        .bind(room).bind(year).bind(month).fetch_one(&mut **tx).await?)
}
impl QualityRepository {
    pub async fn quality_month_review_status(
        &self,
        actor: Uuid,
        room: i64,
        year: i32,
        month: i32,
    ) -> Result<Value> {
        valid_month(room, year, month)?;
        let mut tx = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *tx)
            .await?;
        let c = me(&mut tx, actor).await?;
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        let (q, p, d, latest) = review_counts(&mut tx, room, year, month).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT jsonb_build_object(
            'reviewed',r.id IS NOT NULL,'is_current',r.id IS NOT NULL AND r.quality_record_count=$4 AND r.clinical_pathway_count=$5
                AND r.clinical_death_count=$6 AND r.latest_source_updated_at IS NOT DISTINCT FROM $7::text::timestamptz,
            'reviewed_by',r.reviewed_by,'reviewed_at',r.reviewed_at,'quality_record_count',$4::integer,
            'clinical_pathway_count',$5::integer,'clinical_death_count',$6::integer,'latest_source_updated_at',$7::text::timestamptz)::text
            FROM (SELECT 1) x LEFT JOIN aureka_quality.quality_monthly_reviews r ON r.room_id=$1 AND r.review_year=$2 AND r.review_month=$3")
            .bind(room).bind(year).bind(month).bind(q).bind(p).bind(d).bind(latest)
            .fetch_one(&mut *tx).await?;
        tx.commit().await?;
        parse(raw)
    }
    pub async fn validator_review_quality_month(
        &self,
        actor: Uuid,
        room: i64,
        year: i32,
        month: i32,
    ) -> Result<Value> {
        valid_month(room, year, month)?;
        let mut tx = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *tx)
            .await?;
        let c = me(&mut tx, actor).await?;
        if c.role != "VALIDATOR" {
            return Err(RpcError::Forbidden);
        }
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        let (q, p, d, latest) = review_counts(&mut tx, room, year, month).await?;
        let raw=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.quality_monthly_reviews AS r
            (room_id,review_year,review_month,reviewed_by,reviewed_at,quality_record_count,clinical_pathway_count,clinical_death_count,latest_source_updated_at)
            VALUES($1,$2,$3,$4::text::uuid,clock_timestamp(),$5,$6,$7,$8::text::timestamptz)
            ON CONFLICT(room_id,review_year,review_month) DO UPDATE SET reviewed_by=excluded.reviewed_by,reviewed_at=excluded.reviewed_at,
            quality_record_count=excluded.quality_record_count,clinical_pathway_count=excluded.clinical_pathway_count,
            clinical_death_count=excluded.clinical_death_count,latest_source_updated_at=excluded.latest_source_updated_at
            RETURNING to_jsonb(r)::text").bind(room).bind(year).bind(month).bind(actor.to_string()).bind(q).bind(p).bind(d).bind(latest)
            .fetch_one(&mut *tx).await?;
        tx.commit().await?;
        parse(raw)
    }
    pub async fn validate_quality_monthly_report(
        &self,
        actor: Uuid,
        room: i64,
        year: i32,
        month: i32,
    ) -> Result<Value> {
        valid_month(room, year, month)?;
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if c.role != "VALIDATOR" {
            return Err(RpcError::Forbidden);
        }
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        let previous=sqlx::query_scalar::<_,bool>("SELECT make_date($1,$2,1)=(date_trunc('month',now() AT TIME ZONE 'Asia/Pontianak')-interval '1 month')::date")
            .bind(year).bind(month).fetch_one(&mut *tx).await?;
        if !previous {
            return Err(RpcError::Invalid);
        }
        let inserted=sqlx::query_scalar::<_,String>("WITH b AS (
            SELECT make_date($2,$3,1) s,(make_date($2,$3,1)+interval '1 month')::date e,(now() AT TIME ZONE 'Asia/Pontianak')::date today
        ), q AS (SELECT count(*)::integer n FROM aureka_quality.quality_records,b WHERE room_id=$1
            AND status IN ('ready','validated','reopened') AND archived_at IS NULL AND record_date>=b.s AND record_date<b.e
        ), p AS (SELECT count(*)::integer n FROM aureka_quality.clinical_pathway_audits,b WHERE room_id=$1 AND status IN ('submitted','validated')
            AND admission_date>=b.s AND admission_date<b.e
        ), d AS (SELECT count(*)::integer n FROM aureka_quality.clinical_death_audits,b WHERE room_id=$1 AND status IN ('submitted','validated')
            AND aureka_quality.history_iso_day(coalesce(nullif(episode_snapshot->>'discharge_date',''),nullif(episode_snapshot->>'admission_date','')))>=b.s
            AND aureka_quality.history_iso_day(coalesce(nullif(episode_snapshot->>'discharge_date',''),nullif(episode_snapshot->>'admission_date','')))<b.e
        ) INSERT INTO aureka_quality.monthly_report_validations AS v
            (room_id,report_year,report_month,quality_record_count,clinical_pathway_count,clinical_death_count,total_record_count,
            deadline_date,validated_by,validated_at,validated_on_time)
            SELECT $1,$2,$3,q.n,p.n,d.n,q.n+p.n+d.n,b.e+9,$4::text::uuid,now(),b.today<=b.e+9 FROM b,q,p,d
            ON CONFLICT(room_id,report_year,report_month) DO NOTHING RETURNING (to_jsonb(v)||jsonb_build_object('already_validated',false))::text")
            .bind(room).bind(year).bind(month).bind(actor.to_string()).fetch_optional(&mut *tx).await?;
        let raw=match inserted{Some(s)=>s,None=>sqlx::query_scalar::<_,String>("SELECT (to_jsonb(v)||jsonb_build_object('already_validated',true))::text
            FROM aureka_quality.monthly_report_validations v WHERE room_id=$1 AND report_year=$2 AND report_month=$3")
            .bind(room).bind(year).bind(month).fetch_one(&mut *tx).await?};
        tx.commit().await?;
        parse(raw)
    }
    pub async fn quality_room_month_counts(
        &self,
        actor: Uuid,
        year: i32,
        grain: Option<&str>,
    ) -> Result<Value> {
        if !(1900..=2200).contains(&year) || grain.is_some_and(|s| !allowed_grain(s)) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let rooms = scoped_rooms(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY room_id,month,measurement_grain),'[]'::jsonb)::text
            FROM (SELECT room_id,extract(month FROM coalesce(record_date,period_start))::integer month,measurement_grain,count(*) total
            FROM aureka_quality.quality_records WHERE room_id=ANY($1::bigint[]) AND profile_year=$2 AND archived_at IS NULL AND status<>'archived'
            AND ($3::text IS NULL OR measurement_grain=$3) GROUP BY 1,2,3)x")
            .bind(rooms).bind(year).bind(grain).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        parse(raw)
    }
    pub async fn quality_room_reporting_status(&self, actor: Uuid, year: i32) -> Result<Value> {
        if !(1900..=2200).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let rooms = scoped_rooms(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY room_id,month),'[]'::jsonb)::text
            FROM (SELECT room_id,extract(month FROM coalesce(record_date,period_start))::integer month,count(*) total,
            max(coalesce(updated_at,created_at)) latest_report_at,max(coalesce(record_date,period_start)) latest_period
            FROM aureka_quality.quality_records WHERE room_id=ANY($1::bigint[]) AND profile_year=$2 AND archived_at IS NULL AND status<>'archived'
            AND coalesce(record_date,period_start)>=make_date($2,1,1) AND coalesce(record_date,period_start)<make_date($2+1,1,1) GROUP BY 1,2)x")
            .bind(rooms).bind(year).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        parse(raw)
    }
}
