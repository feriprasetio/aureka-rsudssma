//! Actual clinical event review candidates. References are hashed in PostgreSQL,
//! not retained as clear text. All routes remain unregistered.
use super::canonical_encounter::{
    granted, lock_encounter_scope, require, review_allowed, scoped_rooms,
};
use super::governance_rpc::{Caller, me};
use super::*;
use aureka_engine::encounter_cohort::{CivilDate, CivilTimestamp, clinical_event_time_valid};
struct Anchor {
    encounter: String,
    room: i64,
    admit: String,
    discharge: String,
}
async fn anchor(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    record: Uuid,
    lock: bool,
) -> Result<Anchor> {
    if lock {
        let room = sqlx::query_scalar::<_, i64>(
            "SELECT room_id FROM aureka_quality.quality_records
            WHERE id=$1::text::uuid FOR UPDATE",
        )
        .bind(record.to_string())
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(RpcError::Forbidden)?;
        room_access(tx, actor, &c.role, c.primary, room).await?;
    }
    let (encounter, room, admit, discharge) = sqlx::query_as::<_, (String, i64, String, String)>(
        "SELECT encounter_id::text,room_id,admission_day::text,discharge_day::text
        FROM aureka_quality.approved_canonical_encounter_links WHERE record_id=$1::text::uuid",
    )
    .bind(record.to_string())
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(RpcError::Forbidden)?;
    room_access(tx, actor, &c.role, c.primary, room).await?;
    Ok(Anchor {
        encounter,
        room,
        admit,
        discharge,
    })
}
async fn hash(tx: &mut Transaction<'_, Postgres>, reference: &str) -> Result<Vec<u8>> {
    let s = reference.trim_matches(' ');
    if !(4..=128).contains(&s.chars().count()) || s.contains('\0') {
        return Err(RpcError::Invalid);
    }
    Ok(
        sqlx::query_scalar::<_, Vec<u8>>("SELECT sha256(convert_to('CLINICAL_EVENT:'||$1,'UTF8'))")
            .bind(s)
            .fetch_one(&mut **tx)
            .await?,
    )
}
async fn valid_time(
    tx: &mut Transaction<'_, Postgres>,
    a: &Anchor,
    start: &str,
    end: Option<&str>,
    kind: &str,
) -> Result<()> {
    let now = sqlx::query_scalar::<_, String>(
        "SELECT (now() AT TIME ZONE 'Asia/Pontianak')::timestamp::text",
    )
    .fetch_one(&mut **tx)
    .await?;
    let start_parsed = CivilTimestamp::parse(start);
    let end_parsed = end
        .map(|s| CivilTimestamp::parse(s).ok_or(RpcError::Invalid))
        .transpose()?;
    if !clinical_event_time_valid(
        start_parsed,
        end_parsed,
        CivilDate::parse(&a.admit),
        CivilDate::parse(&a.discharge),
        CivilTimestamp::parse(&now),
    ) {
        return Err(RpcError::Invalid);
    }
    if kind == "discharge" && end.and_then(|s| s.get(..10)) != Some(a.discharge.as_str()) {
        return Err(RpcError::Invalid);
    }
    Ok(())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClinicalEventInput {
    pub record_id: Uuid,
    pub kind: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub staff_code: Option<String>,
    pub reference: String,
}
impl QualityRepository {
    pub async fn clinical_event_propose(&self, actor: Uuid, p: ClinicalEventInput) -> Result<Uuid> {
        if !matches!(
            p.kind.as_str(),
            "visite" | "discharge" | "laboratory" | "radiology" | "pharmacy"
        ) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        review_allowed(&mut tx, &c).await?;
        lock_encounter_scope(&mut tx).await?;
        let a = anchor(&mut tx, actor, &c, p.record_id, true).await?;
        valid_time(&mut tx, &a, &p.started_at, p.ended_at.as_deref(), &p.kind).await?;
        let staff = if p.kind == "visite" {
            if p.ended_at.is_some() {
                return Err(RpcError::Invalid);
            }
            require(&mut tx, &c, "hr.read.performance").await?;
            let code = p
                .staff_code
                .as_deref()
                .map(|s| s.trim_matches(' '))
                .filter(|s| !s.is_empty())
                .ok_or(RpcError::Invalid)?;
            Some(sqlx::query_scalar::<_,String>("SELECT id::text FROM aureka_quality.staff_directory
                WHERE employee_code=$1 AND directory_status='available' AND profession_group IN ('Dokter','Dokter gigi') FOR SHARE")
                .bind(code).fetch_optional(&mut *tx).await?.ok_or(RpcError::Invalid)?)
        } else {
            if p.ended_at.is_none()
                || p.staff_code
                    .as_deref()
                    .is_some_and(|s| !s.trim_matches(' ').is_empty())
            {
                return Err(RpcError::Invalid);
            }
            None
        };
        let digest = hash(&mut tx, &p.reference).await?;
        let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.canonical_clinical_events
            (encounter_id,source_record_id,room_id,kind,started_at,ended_at,staff_id,reference_hash,proposed_by)
            VALUES($1::text::uuid,$2::text::uuid,$3,$4,$5::text::timestamp,$6::text::timestamp,$7::text::uuid,$8,$9::text::uuid)
            RETURNING id::text").bind(a.encounter).bind(p.record_id.to_string()).bind(a.room).bind(p.kind)
            .bind(p.started_at).bind(p.ended_at).bind(staff).bind(digest).bind(actor.to_string()).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        Uuid::parse_str(&key).map_err(|_| RpcError::Database)
    }
    pub async fn clinical_event_review(
        &self,
        actor: Uuid,
        event: Uuid,
        decision: &str,
        reference: Option<&str>,
    ) -> Result<Uuid> {
        if !matches!(decision, "approve" | "reject" | "withdraw") {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        review_allowed(&mut tx, &c).await?;
        lock_encounter_scope(&mut tx).await?;
        let (record,encounter,room,kind,start,end,status,proposer,digest)=
            sqlx::query_as::<_,(String,String,i64,String,String,Option<String>,String,String,Vec<u8>)>(
            "SELECT source_record_id::text,encounter_id::text,room_id,kind,started_at::text,ended_at::text,status,proposed_by::text,reference_hash
            FROM aureka_quality.canonical_clinical_events WHERE id=$1::text::uuid FOR UPDATE")
            .bind(event.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        if kind == "visite" {
            require(&mut tx, &c, "hr.read.performance").await?;
        }
        if decision == "withdraw" {
            if !matches!(status.as_str(), "pending" | "approved") {
                return Err(RpcError::Conflict);
            }
            sqlx::query(
                "UPDATE aureka_quality.canonical_clinical_events SET status='withdrawn',
                withdrawn_by=$2::text::uuid,withdrawn_at=now() WHERE id=$1::text::uuid",
            )
            .bind(event.to_string())
            .bind(actor.to_string())
            .execute(&mut *tx)
            .await?;
        } else {
            if status != "pending" || proposer == actor.to_string() {
                return Err(RpcError::Forbidden);
            }
            if decision == "approve" {
                let record = Uuid::parse_str(&record).map_err(|_| RpcError::Database)?;
                let a = anchor(&mut tx, actor, &c, record, true).await?;
                if a.encounter != encounter
                    || a.room != room
                    || digest != hash(&mut tx, reference.ok_or(RpcError::Invalid)?).await?
                {
                    return Err(RpcError::Conflict);
                }
                valid_time(&mut tx, &a, &start, end.as_deref(), &kind).await?;
            }
            sqlx::query("UPDATE aureka_quality.canonical_clinical_events SET status=$2,reviewed_by=$3::text::uuid,
                reviewed_at=now() WHERE id=$1::text::uuid").bind(event.to_string())
                .bind(if decision=="approve"{"approved"}else{"rejected"}).bind(actor.to_string()).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(event)
    }
    pub async fn clinical_event_list(
        &self,
        actor: Uuid,
        record: Uuid,
        room: Option<i64>,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        review_allowed(&mut tx, &c).await?;
        let rooms = scoped_rooms(&mut tx, actor, &c, room).await?;
        let a = anchor(&mut tx, actor, &c, record, false).await?;
        if !rooms.contains(&a.room) {
            return Err(RpcError::Forbidden);
        }
        let named = granted(&mut tx, &c, "hr.read.performance").await?;
        let raw=sqlx::query_scalar::<_,String>("WITH rows AS MATERIALIZED(
            SELECT e.id,e.kind,e.started_at,e.ended_at,m.name unit,e.status,
            d.display_name staff_name,d.employee_code staff_code,
            (e.status='pending' AND e.proposed_by<>$3::text::uuid AND x.record_id IS NOT NULL) can_review,
            (e.status IN ('pending','approved')) can_withdraw,(x.record_id IS NOT NULL) live
            FROM aureka_quality.canonical_clinical_events e JOIN public.master_rooms m ON m.id=e.room_id
            LEFT JOIN aureka_quality.staff_directory d ON d.id=e.staff_id
            LEFT JOIN aureka_quality.approved_canonical_encounter_links x ON x.record_id=e.source_record_id
                AND x.encounter_id=e.encounter_id AND x.room_id=e.room_id
            WHERE e.encounter_id=$1::text::uuid AND e.room_id=ANY($2::bigint[]) AND (e.kind<>'visite' OR $4::boolean)
        ) SELECT jsonb_build_object('record_id',$5::text::uuid,'encounter_id',$1::text::uuid,
            'total',(SELECT count(*) FROM rows),'rows',coalesce((SELECT jsonb_agg(to_jsonb(q) ORDER BY started_at DESC,id)
            FROM (SELECT * FROM rows ORDER BY started_at DESC,id LIMIT 100)q),'[]'::jsonb))::text")
            .bind(a.encounter).bind(rooms).bind(actor.to_string()).bind(named).bind(record.to_string()).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn clinical_event_summary(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        review_allowed(&mut tx, &c).await?;
        require(&mut tx, &c, "quality.read.aggregate").await?;
        let rooms = scoped_rooms(&mut tx, actor, &c, room).await?;
        let named = granted(&mut tx, &c, "hr.read.performance").await?;
        let raw=sqlx::query_scalar::<_,String>("WITH events AS MATERIALIZED(
            SELECT e.*,extract(epoch FROM e.ended_at-e.started_at)/60 minutes FROM aureka_quality.canonical_clinical_events e
            JOIN aureka_quality.approved_canonical_encounter_links l ON l.record_id=e.source_record_id
            AND l.encounter_id=e.encounter_id AND l.room_id=e.room_id
            WHERE e.status='approved' AND extract(year FROM e.started_at)=$1 AND e.room_id=ANY($2::bigint[])
        ), kinds AS (
            SELECT kind,count(*) n,CASE WHEN count(minutes)>=5 THEN round(avg(minutes),2) END mean_minutes,
            CASE WHEN count(minutes)>=5 THEN round(percentile_cont(.5) WITHIN GROUP(ORDER BY minutes)::numeric,2) END median_minutes
            FROM events GROUP BY kind
        ), doctors AS (
            SELECT e.staff_id,d.display_name name,count(*) n,
            count(*) FILTER(WHERE e.started_at::time<time '14:00' AND e.started_at::time>=time '06:00') morning,
            count(*) FILTER(WHERE e.started_at::time>=time '14:00') after_14,
            count(*) FILTER(WHERE e.started_at::time<time '06:00') before_06
            FROM events e JOIN aureka_quality.staff_directory d ON d.id=e.staff_id
            WHERE e.kind='visite' AND $3::boolean GROUP BY e.staff_id,d.display_name HAVING count(*)>=5
        ) SELECT jsonb_build_object('year',$1::integer,'room_id',$4::bigint,'basis','reviewed_actual_event_observations_v1',
            'kinds',coalesce((SELECT jsonb_agg(to_jsonb(k) ORDER BY kind) FROM kinds k),'[]'::jsonb),
            'doctors',coalesce((SELECT jsonb_agg(to_jsonb(d) ORDER BY name,staff_id) FROM doctors d),'[]'::jsonb),'named_allowed',$3)::text")
            .bind(year).bind(rooms).bind(named).bind(room).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
}
