//! Canonical unit transfers. A proposed transfer is evidence, not an inferred
//! sequence from patient records. Never expose raw reference strings.
use super::canonical_encounter::{lock_encounter_scope, require, review_allowed, scoped_rooms};
use super::governance_rpc::{Caller, me};
use super::*;
fn parse(s: String) -> Result<Value> {
    serde_json::from_str(&s).map_err(|_| RpcError::Database)
}
fn reference_ok(s: &str) -> bool {
    (4..=128).contains(&s.trim_matches(' ').chars().count()) && !s.chars().any(char::is_control)
}
fn local_time_ok(s: &str) -> bool {
    (16..=26).contains(&s.len())
        && s.is_ascii()
        && s.bytes()
            .all(|c| c.is_ascii_digit() || b"-:T .".contains(&c))
        && s.as_bytes().get(4) == Some(&b'-')
        && s.as_bytes().get(7) == Some(&b'-')
        && matches!(s.as_bytes().get(10), Some(b'T' | b' '))
}
async fn active_link(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    record: Uuid,
) -> Result<(String, i64, String, String)> {
    let r = sqlx::query_as::<_, (String, i64, String, String)>(
        "SELECT encounter_id::text,room_id,admission_day::text,discharge_day::text
        FROM aureka_quality.approved_canonical_encounter_links WHERE record_id=$1::text::uuid",
    )
    .bind(record.to_string())
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(RpcError::Forbidden)?;
    room_access(tx, actor, &c.role, c.primary, r.1).await?;
    Ok(r)
}
async fn valid_times(
    tx: &mut Transaction<'_, Postgres>,
    start: &str,
    end: &str,
    admit: &str,
    discharge: &str,
) -> Result<bool> {
    if !local_time_ok(start) || !local_time_ok(end) {
        return Err(RpcError::Invalid);
    }
    Ok(sqlx::query_scalar::<_,bool>("SELECT CASE WHEN pg_input_is_valid($1,'timestamp without time zone') AND pg_input_is_valid($2,'timestamp without time zone')
        THEN aureka_quality.clinical_event_time_valid($1::text::timestamp,$2::text::timestamp,$3::text::date,$4::text::date,now() AT TIME ZONE 'Asia/Pontianak') ELSE false END")
        .bind(start).bind(end).bind(admit).bind(discharge).fetch_one(&mut **tx).await?)
}
impl QualityRepository {
    pub async fn transfer_propose(
        &self,
        actor: Uuid,
        from: Uuid,
        to: Uuid,
        departed: &str,
        arrived: &str,
        reference: &str,
    ) -> Result<Uuid> {
        if from == to || !reference_ok(reference) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        review_allowed(&mut tx, &c).await?;
        lock_encounter_scope(&mut tx).await?;
        let f = active_link(&mut tx, actor, &c, from).await?;
        let d = active_link(&mut tx, actor, &c, to).await?;
        if f.0 != d.0 || f.1 == d.1 || f.2 != d.2 || f.3 != d.3 {
            return Err(RpcError::Conflict);
        }
        if !valid_times(&mut tx, departed, arrived, &f.2, &f.3).await? {
            return Err(RpcError::Invalid);
        }
        let id=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.canonical_unit_transfers(encounter_id,from_record_id,to_record_id,from_room_id,to_room_id,departed_at,arrived_at,reference_hash,proposed_by)
            VALUES($1::text::uuid,$2::text::uuid,$3::text::uuid,$4,$5,$6::text::timestamp,$7::text::timestamp,sha256(convert_to('TRANSFER:'||btrim($8),'UTF8')),$9::text::uuid) RETURNING id::text")
            .bind(f.0).bind(from.to_string()).bind(to.to_string()).bind(f.1).bind(d.1).bind(departed).bind(arrived).bind(reference).bind(actor.to_string())
            .fetch_one(&mut *tx).await?;
        tx.commit().await?;
        Uuid::parse_str(&id).map_err(|_| RpcError::Database)
    }
    pub async fn transfer_review(
        &self,
        actor: Uuid,
        id: Uuid,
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
        let (enc,from,to,fr,tr,status,proposer)=sqlx::query_as::<_,(String,String,String,i64,i64,String,String)>("SELECT encounter_id::text,from_record_id::text,to_record_id::text,from_room_id,to_room_id,status,proposed_by::text
            FROM aureka_quality.canonical_unit_transfers WHERE id=$1::text::uuid FOR UPDATE").bind(id.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        for r in [fr, tr] {
            room_access(&mut tx, actor, &c.role, c.primary, r).await?;
        }
        if decision == "withdraw" {
            if !matches!(status.as_str(), "pending" | "approved") {
                return Err(RpcError::Conflict);
            }
            sqlx::query("UPDATE aureka_quality.canonical_unit_transfers SET status='withdrawn',withdrawn_by=$2::text::uuid,withdrawn_at=now()
                WHERE id=$1::text::uuid").bind(id.to_string()).bind(actor.to_string()).execute(&mut *tx).await?;
        } else {
            if status != "pending" || proposer == actor.to_string() {
                return Err(RpcError::Forbidden);
            }
            if decision == "approve" {
                let reference = reference
                    .filter(|s| reference_ok(s))
                    .ok_or(RpcError::Invalid)?;
                let f = active_link(
                    &mut tx,
                    actor,
                    &c,
                    Uuid::parse_str(&from).map_err(|_| RpcError::Database)?,
                )
                .await?;
                let d = active_link(
                    &mut tx,
                    actor,
                    &c,
                    Uuid::parse_str(&to).map_err(|_| RpcError::Database)?,
                )
                .await?;
                if f.0 != enc || d.0 != enc || f.1 != fr || d.1 != tr || f.2 != d.2 || f.3 != d.3 {
                    return Err(RpcError::Conflict);
                }
                let valid=sqlx::query_scalar::<_,bool>("SELECT t.reference_hash=sha256(convert_to('TRANSFER:'||btrim($2),'UTF8'))
                    AND aureka_quality.clinical_event_time_valid(t.departed_at,t.arrived_at,$3::text::date,$4::text::date,now() AT TIME ZONE 'Asia/Pontianak')
                    AND NOT EXISTS(SELECT 1 FROM aureka_quality.canonical_unit_transfers x WHERE x.encounter_id=t.encounter_id
                        AND x.status='approved' AND x.id<>t.id AND x.departed_at<t.arrived_at AND t.departed_at<x.arrived_at)
                    FROM aureka_quality.canonical_unit_transfers t WHERE t.id=$1::text::uuid")
                    .bind(id.to_string()).bind(reference).bind(f.2).bind(f.3).fetch_one(&mut *tx).await?;
                if !valid {
                    return Err(RpcError::Conflict);
                }
            }
            sqlx::query("UPDATE aureka_quality.canonical_unit_transfers SET status=$2,reviewed_by=$3::text::uuid,reviewed_at=now()
                WHERE id=$1::text::uuid AND status='pending'").bind(id.to_string()).bind(if decision=="approve"{"approved"}else{"rejected"})
                .bind(actor.to_string()).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(id)
    }
    pub async fn transfer_list(&self, actor: Uuid, record: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        review_allowed(&mut tx, &c).await?;
        let f = active_link(&mut tx, actor, &c, record).await?;
        let rooms = scoped_rooms(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"WITH candidates AS(
            SELECT DISTINCT ON(l.room_id) l.record_id,l.room_id,m.name FROM aureka_quality.approved_canonical_encounter_links l
            JOIN public.master_rooms m ON m.id=l.room_id WHERE l.encounter_id=$1::text::uuid AND l.room_id<>$2 AND l.room_id=ANY($3::bigint[]) ORDER BY l.room_id,l.record_id
        ), rows AS MATERIALIZED(
            SELECT t.id,a.name origin,b.name destination,t.departed_at,t.arrived_at,t.status,
            (t.status='pending' AND t.proposed_by<>$4::text::uuid) can_review,t.status IN ('pending','approved') can_withdraw,
            EXISTS(SELECT 1 FROM aureka_quality.live_canonical_unit_transfers l WHERE l.id=t.id) live
            FROM aureka_quality.canonical_unit_transfers t JOIN public.master_rooms a ON a.id=t.from_room_id JOIN public.master_rooms b ON b.id=t.to_room_id
            WHERE t.encounter_id=$1::text::uuid AND t.from_room_id=ANY($3::bigint[]) AND t.to_room_id=ANY($3::bigint[])
        ) SELECT jsonb_build_object('record_id',$5::text::uuid,'encounter_id',$1::text::uuid,'candidates',coalesce((SELECT jsonb_agg(to_jsonb(c) ORDER BY c.name) FROM candidates c),'[]'::jsonb),
            'total',(SELECT count(*) FROM rows),'rows',coalesce((SELECT jsonb_agg(to_jsonb(q) ORDER BY q.departed_at,q.id) FROM (SELECT * FROM rows ORDER BY departed_at,id LIMIT 100)q),'[]'::jsonb))::text"#)
            .bind(f.0).bind(f.1).bind(rooms).bind(actor.to_string()).bind(record.to_string()).fetch_one(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn transfer_summary(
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
        let rooms = scoped_rooms(&mut tx, actor, &c, None).await?;
        if room.is_some_and(|r| !rooms.contains(&r)) {
            return Err(RpcError::Forbidden);
        }
        let raw=sqlx::query_scalar::<_,String>("WITH scoped AS(SELECT t.*,extract(epoch FROM arrived_at-departed_at)/60 minutes FROM aureka_quality.live_canonical_unit_transfers t
            WHERE extract(year FROM departed_at)::integer=$1 AND from_room_id=ANY($2::bigint[]) AND to_room_id=ANY($2::bigint[])
            AND ($3::bigint IS NULL OR $3 IN (from_room_id,to_room_id)))
            SELECT jsonb_build_object('year',$1::integer,'room_id',$3::bigint,'transfers',count(*),'encounters',count(distinct encounter_id),
            'mean_minutes',CASE WHEN count(*)>=5 THEN round(avg(minutes),2) END,'median_minutes',CASE WHEN count(*)>=5 THEN round(percentile_cont(.5) WITHIN GROUP(ORDER BY minutes)::numeric,2) END)::text FROM scoped")
            .bind(year).bind(rooms).bind(room).fetch_one(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
}
