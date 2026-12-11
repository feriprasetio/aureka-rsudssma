//! Native administrator batch validation candidate. No live operations invoked.
use super::canonical_encounter::scoped_rooms;
use super::governance_rpc::me;
use super::*;
pub(super) async fn mass_owner(tx: &mut Transaction<'_, Postgres>, actor: Uuid) -> Result<bool> {
    let key = sqlx::query_scalar::<_, bool>(
        "SELECT value_json=to_jsonb(encode(sha256(convert_to($1,'UTF8')),'hex'))
        FROM aureka_system.app_settings WHERE key='pmkp_mass_validation_owner_sha256' FOR SHARE",
    )
    .bind(actor.to_string())
    .fetch_optional(&mut **tx)
    .await?;
    Ok(key.unwrap_or(false))
}
impl QualityRepository {
    pub async fn superadmin_validation_preview(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
    ) -> Result<Value> {
        self.validation_preview_internal(actor, year, room, false)
            .await
    }
    async fn validation_preview_internal(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
        owner_only: bool,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if c.role != "ADMIN" || (owner_only && !mass_owner(&mut tx, actor).await?) {
            return Err(RpcError::Forbidden);
        }
        let rooms = scoped_rooms(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>("WITH s AS MATERIALIZED(SELECT readiness FROM aureka_quality.bulk_validation_readiness
            WHERE profile_year=$1 AND room_id=ANY($2::bigint[])),g AS(SELECT readiness,count(*) n FROM s GROUP BY 1)
            SELECT jsonb_build_object('year',$1::integer,'room_id',$3::bigint,'total',(SELECT count(*) FROM s),'eligible',(SELECT count(*) FROM s WHERE readiness='eligible'),
            'validated',(SELECT count(*) FROM s WHERE readiness='validated'),'states',coalesce((SELECT jsonb_agg(jsonb_build_object('state',readiness,'count',n) ORDER BY readiness) FROM g),'[]'))::text")
            .bind(year).bind(rooms).bind(room).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn superadmin_validate_ready_batch(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
        limit: usize,
        reason: &str,
    ) -> Result<Value> {
        self.validate_ready_internal(actor, year, room, limit, reason, false)
            .await
    }
    async fn validate_ready_internal(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
        limit: usize,
        reason: &str,
        owner_only: bool,
    ) -> Result<Value> {
        let reason = reason.trim_matches(' ');
        if !(2000..=2100).contains(&year)
            || !(1..=100).contains(&limit)
            || !(10..=500).contains(&reason.chars().count())
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if c.role != "ADMIN" || (owner_only && !mass_owner(&mut tx, actor).await?) {
            return Err(RpcError::Forbidden);
        }
        let rooms = scoped_rooms(&mut tx, actor, &c, room).await?;
        lock_profile_year(&mut tx, year).await?;
        sqlx::query("SELECT pg_advisory_xact_lock(175029,$1)")
            .bind(year)
            .execute(&mut *tx)
            .await?;
        let ids=sqlx::query_scalar::<_,String>("SELECT r.id::text FROM aureka_quality.quality_records r
            JOIN aureka_quality.bulk_validation_readiness s ON s.id=r.id WHERE s.readiness='eligible' AND r.profile_year=$1
            AND r.room_id=ANY($2::bigint[]) ORDER BY r.id LIMIT $3 FOR UPDATE OF r SKIP LOCKED")
            .bind(year).bind(&rooms).bind(limit as i64).fetch_all(&mut *tx).await?;
        let note = format!("Validasi massal Superadmin — pemeriksaan kelayakan sumber; {reason}");
        let mut count = 0usize;
        for key in ids {
            let id = Uuid::parse_str(&key).map_err(|_| RpcError::Database)?;
            // Same parent lock must be used by all response writers.
            let eligible=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_quality.bulk_validation_readiness WHERE id=$1::text::uuid AND readiness='eligible')")
                .bind(&key).fetch_one(&mut *tx).await?;
            if !eligible {
                continue;
            }
            let r=sqlx::query_scalar::<_,i64>("UPDATE aureka_quality.quality_records SET status='validated',review_required=false,
                validated_by=$2::text::uuid,validated_at=now(),validation_note=$3,updated_at=now()
                WHERE id=$1::text::uuid AND status='ready' AND NOT review_required AND archived_at IS NULL RETURNING room_id")
                .bind(&key).bind(actor.to_string()).bind(&note).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
            audit(
                &mut tx,
                actor,
                id,
                "UNIT_VALIDATED",
                serde_json::json!({"status":"ready"}),
                serde_json::json!({"status":"validated","validation_note":note,"room_id":r}),
            )
            .await?;
            count += 1;
        }
        let remaining=sqlx::query_scalar::<_,i64>("SELECT count(*) FROM aureka_quality.bulk_validation_readiness WHERE profile_year=$1 AND room_id=ANY($2::bigint[]) AND readiness='eligible'")
            .bind(year).bind(rooms).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        Ok(
            serde_json::json!({"year":year,"room_id":room,"validated_now":count,"remaining_eligible":remaining}),
        )
    }
    pub async fn pmkp_mass_validation(
        &self,
        actor: Uuid,
        operation: &str,
        year: Option<i32>,
        limit: Option<usize>,
        reason: Option<&str>,
    ) -> Result<Value> {
        if operation == "access" {
            let mut tx = self.pool.begin().await?;
            let c = me(&mut tx, actor).await?;
            let allowed = c.role == "ADMIN" && mass_owner(&mut tx, actor).await?;
            tx.commit().await?;
            return Ok(serde_json::json!(allowed));
        }
        let year = year.ok_or(RpcError::Invalid)?;
        match operation {
            "preview" => {
                // Both read transactions independently recheck the owner.
                let validation = self
                    .validation_preview_internal(actor, year, None, true)
                    .await?;
                let exact = self.exact_preview_internal(actor, year, None, true).await?;
                Ok(serde_json::json!({"validation":validation,"exact":exact}))
            }
            "reconcile" => {
                self.exact_batch_internal(
                    actor,
                    year,
                    None,
                    limit.ok_or(RpcError::Invalid)?,
                    reason.ok_or(RpcError::Invalid)?,
                    true,
                )
                .await
            }
            "validate" => {
                self.validate_ready_internal(
                    actor,
                    year,
                    None,
                    limit.ok_or(RpcError::Invalid)?,
                    reason.ok_or(RpcError::Invalid)?,
                    true,
                )
                .await
            }
            _ => Err(RpcError::Invalid),
        }
    }
}
