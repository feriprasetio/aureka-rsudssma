//! Indicator-review proposal and decision RPC candidates. All permissions and
//! domain evidence are resolved from the current locked database transaction.
use super::*;

const PROFILE_SQL:&str="SELECT room_id,profile_year,version,
    (target_value IS NOT NULL AND nullif(btrim(target_operator),'') IS NOT NULL),
    jsonb_build_object('version',version,'year',profile_year,'room_id',room_id,
    'title',title,'unit',unit_of_measure,'target_operator',target_operator,'target_value',target_value,
    'target_text',target_text,'numerator',numerator_definition,'denominator',denominator_definition,
    'grain',measurement_grain,'schema',schema_json,'options',options_json)::text
    FROM aureka_quality.indicator_profiles WHERE id=$1::text::uuid
    AND is_active AND status='published' FOR SHARE";

async fn has_permission(
    tx: &mut Transaction<'_, Postgres>,
    role: &str,
    permission: &str,
) -> Result<bool> {
    Ok(sqlx::query_scalar::<_, bool>(
        "SELECT granted FROM aureka_governance.role_permissions
        WHERE role_code=$1 AND permission=$2 FOR SHARE",
    )
    .bind(role)
    .bind(permission)
    .fetch_optional(&mut **tx)
    .await?
    .unwrap_or(false))
}
async fn review_actor(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
) -> Result<(String, Option<i64>)> {
    let (role, room) = actor_role(tx, actor).await?;
    if !matches!(role.as_str(), "ADMIN" | "PMKP")
        || !has_permission(tx, &role, "quality.read.aggregate").await?
    {
        return Err(RpcError::Forbidden);
    }
    Ok((role, room))
}
async fn training_evidence(
    tx: &mut Transaction<'_, Postgres>,
    indicator: Uuid,
    room: i64,
    year: i32,
) -> Result<bool> {
    Ok(sqlx::query_scalar::<_,String>("SELECT x.id::text FROM aureka_quality.quality_records r
        JOIN aureka_quality.quality_record_responses x ON x.record_id=r.id
        WHERE x.indicator_id=$1::text::uuid AND r.room_id=$2 AND r.profile_year=$3
        AND r.status='validated' AND r.archived_at IS NULL AND x.review_status IN ('classified','not_required')
        ORDER BY x.id LIMIT 1 FOR SHARE OF r,x")
        .bind(indicator.to_string()).bind(room).bind(year).fetch_optional(&mut **tx).await?.is_some())
}
async fn target_access(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    role: &str,
    primary: Option<i64>,
    kind: &str,
    risk: Option<Uuid>,
    require_active: bool,
) -> Result<()> {
    match kind {
        "training"
            if risk.is_none() && matches!(role, "ADMIN" | "PMKP" | "MANAGEMENT" | "KABID") =>
        {
            Ok(())
        }
        "risk" => {
            let risk = risk.ok_or(RpcError::Invalid)?;
            if !has_permission(tx, role, "risk.read").await? {
                return Err(RpcError::Forbidden);
            }
            let (room, status) = sqlx::query_as::<_, (Option<i64>, String)>(
                "SELECT unit_id,status
                FROM aureka_risk.risk_register WHERE id=$1::text::uuid FOR SHARE",
            )
            .bind(risk.to_string())
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(RpcError::Forbidden)?;
            if let Some(room) = room {
                room_access(tx, actor, role, primary, room).await?;
            } else if !matches!(
                role,
                "ADMIN" | "PMKP" | "MANAGEMENT" | "KABID" | "DIREKTUR" | "DEWAN_PENGAWAS"
            ) {
                return Err(RpcError::Forbidden);
            }
            if require_active
                && matches!(
                    status.as_str(),
                    "archived" | "inactive" | "cancelled" | "canceled" | "dibatalkan"
                )
            {
                return Err(RpcError::Conflict);
            }
            Ok(())
        }
        _ => Err(RpcError::Forbidden),
    }
}
async fn profile(
    tx: &mut Transaction<'_, Postgres>,
    indicator: Uuid,
) -> Result<(i64, i32, i32, bool, String)> {
    sqlx::query_as::<_, (i64, i32, i32, bool, String)>(PROFILE_SQL)
        .bind(indicator.to_string())
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(RpcError::Conflict)
}
async fn governance_audit(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    role: &str,
    action: &str,
    object: Uuid,
    indicator: Uuid,
    kind: &str,
) -> Result<()> {
    let detail = serde_json::json!({"indicator_id":indicator,"kind":kind});
    let inserted = sqlx::query(
        "INSERT INTO aureka_governance.audit_log
        (actor_user_id,actor_name,actor_role,action,object_type,object_id,detail)
        SELECT user_id,full_name,$2,$3,'indicator_review',$4,$5::text::jsonb
        FROM aureka_system.user_profiles WHERE user_id=$1::text::uuid",
    )
    .bind(actor.to_string())
    .bind(role)
    .bind(action)
    .bind(object.to_string())
    .bind(detail.to_string())
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if inserted != 1 {
        return Err(RpcError::Database);
    }
    Ok(())
}
impl QualityRepository {
    pub async fn indicator_review_propose(
        &self,
        actor: Uuid,
        indicator: Uuid,
        kind: &str,
        risk: Option<Uuid>,
        rationale: &str,
    ) -> Result<Uuid> {
        let rationale = rationale.trim_matches(' ');
        if !(10..=2000).contains(&rationale.chars().count()) || !matches!(kind, "risk" | "training")
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let (role, primary) = review_actor(&mut tx, actor).await?;
        let (room, year, version, numeric, snapshot) = profile(&mut tx, indicator).await?;
        room_access(&mut tx, actor, &role, primary, room).await?;
        target_access(&mut tx, actor, &role, primary, kind, risk, true).await?;
        if (kind == "risk" && !numeric)
            || (kind == "training" && !training_evidence(&mut tx, indicator, room, year).await?)
        {
            return Err(RpcError::Invalid);
        }
        let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.indicator_review_links
            (indicator_id,profile_version,profile_snapshot,kind,risk_id,rationale,proposed_by)
            VALUES($1::text::uuid,$2,$3::text::jsonb,$4,$5::text::uuid,$6,$7::text::uuid) RETURNING id::text")
            .bind(indicator.to_string()).bind(version).bind(snapshot).bind(kind).bind(risk.map(|r|r.to_string()))
            .bind(rationale).bind(actor.to_string()).fetch_one(&mut *tx).await?;
        let key = Uuid::parse_str(&key).map_err(|_| RpcError::Database)?;
        governance_audit(&mut tx, actor, &role, "propose", key, indicator, kind).await?;
        tx.commit().await?;
        Ok(key)
    }

    pub async fn indicator_review_decide(
        &self,
        actor: Uuid,
        key: Uuid,
        decision: &str,
    ) -> Result<Uuid> {
        if !matches!(decision, "approve" | "reject" | "withdraw") {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let (role, primary) = review_actor(&mut tx, actor).await?;
        let (indicator,kind,risk,status,proposer,room,snapshot)=sqlx::query_as::<_,(String,String,Option<String>,String,String,i64,String)>(
            "SELECT l.indicator_id::text,l.kind,l.risk_id::text,l.status,l.proposed_by::text,p.room_id,l.profile_snapshot::text
            FROM aureka_quality.indicator_review_links l JOIN aureka_quality.indicator_profiles p ON p.id=l.indicator_id
            WHERE l.id=$1::text::uuid FOR UPDATE OF l FOR SHARE OF p")
            .bind(key.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        let indicator = Uuid::parse_str(&indicator).map_err(|_| RpcError::Database)?;
        let risk = risk
            .as_deref()
            .map(Uuid::parse_str)
            .transpose()
            .map_err(|_| RpcError::Database)?;
        room_access(&mut tx, actor, &role, primary, room).await?;
        target_access(
            &mut tx,
            actor,
            &role,
            primary,
            &kind,
            risk,
            decision == "approve",
        )
        .await?;
        if decision == "withdraw" {
            if !matches!(status.as_str(), "pending" | "approved") {
                return Err(RpcError::Conflict);
            }
            sqlx::query("UPDATE aureka_quality.indicator_review_links SET status='withdrawn',withdrawn_by=$2::text::uuid,
                withdrawn_at=now() WHERE id=$1::text::uuid").bind(key.to_string()).bind(actor.to_string()).execute(&mut *tx).await?;
        } else {
            if status != "pending" || proposer == actor.to_string() {
                return Err(RpcError::Forbidden);
            }
            if decision == "approve" {
                let (room, year, _, _, current) = profile(&mut tx, indicator).await?;
                // Both are canonical JSONB text generated by PostgreSQL, not f64 values.
                if current != snapshot
                    || (kind == "training"
                        && !training_evidence(&mut tx, indicator, room, year).await?)
                {
                    return Err(RpcError::Conflict);
                }
            }
            sqlx::query("UPDATE aureka_quality.indicator_review_links SET status=$2,reviewed_by=$3::text::uuid,reviewed_at=now()
                WHERE id=$1::text::uuid")
                .bind(key.to_string()).bind(if decision=="approve"{"approved"}else{"rejected"})
                .bind(actor.to_string()).execute(&mut *tx).await?;
        }
        governance_audit(&mut tx, actor, &role, decision, key, indicator, &kind).await?;
        tx.commit().await?;
        Ok(key)
    }
}
