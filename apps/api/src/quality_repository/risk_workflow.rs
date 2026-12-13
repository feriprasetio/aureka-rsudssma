//! Native risk workflow writes. Internal candidates, not routed in production.
//! Actor UUID must be derived from a freshly verified server session.
use super::*;
use aureka_engine::risk_workflow as rules;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiskRatingInput {
    pub likelihood: i32,
    pub impact: i32,
    pub residual_likelihood: Option<i32>,
    pub residual_impact: Option<i32>,
    pub status: String,
}

async fn lock_risk(
    tx: &mut Transaction<'_, Postgres>,
    risk: Uuid,
) -> Result<(Option<i64>, String)> {
    sqlx::query_as::<_, (Option<i64>, String)>(
        "SELECT unit_id,risk_level FROM aureka_risk.risk_register
        WHERE id=$1::text::uuid FOR UPDATE",
    )
    .bind(risk.to_string())
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(RpcError::Forbidden)
}
fn rating_error(_: rules::RiskError) -> RpcError {
    RpcError::Invalid
}

impl QualityRepository {
    /// Internal review candidate only. The aggregate is not evidence of an
    /// approved matrix or complete hospital-wide RLS scope. No public route.
    pub async fn risk_residual_matrix_review(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = super::governance_rpc::me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        for permission in ["risk.read", "dashboard.read.infographics"] {
            super::canonical_encounter::require(&mut tx, &c, permission).await?;
        }
        // Group in PostgreSQL, including missing/invalid residual values.
        // 26 distinct groups cannot represent a valid five-by-five matrix.
        let rows =
            sqlx::query_as::<_, (Option<i16>, Option<i16>, Option<i16>, Option<String>, i64)>(
                "SELECT residual_likelihood,residual_impact,residual_score,residual_level,count(*)
            FROM aureka_risk.risk_register
            GROUP BY residual_likelihood,residual_impact,residual_score,residual_level
            LIMIT 26",
            )
            .fetch_all(&mut *tx)
            .await?;
        let groups = rows
            .into_iter()
            .map(|(l, i, s, level, count)| {
                Ok(rules::ResidualGroup {
                    likelihood: l.map(i32::from),
                    impact: i.map(i32::from),
                    score: s.map(i32::from),
                    level,
                    count: u64::try_from(count).map_err(|_| RpcError::Database)?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let matrix = rules::residual_review_matrix(&groups);
        tx.commit().await?;
        Ok(serde_json::json!({
            "status": "review_required",
            "basis": "residual",
            "matrix_version_candidate": "aureka-catalog-5x5-v1",
            "review_matrix": matrix,
            "publication_allowed": false
        }))
    }

    pub async fn update_risk_rating(
        &self,
        actor: Uuid,
        risk: Uuid,
        p: RiskRatingInput,
    ) -> Result<Value> {
        let rating = rules::recalculate_risk_register(
            p.likelihood,
            p.impact,
            p.residual_likelihood,
            p.residual_impact,
            &p.status,
        )
        .map_err(rating_error)?;
        let mut tx = self.pool.begin().await?;
        let (role, primary) = actor_role(&mut tx, actor).await?;
        let (room, _) = lock_risk(&mut tx, risk).await?;
        if !rules::can_edit_risk(&role, primary, room) {
            return Err(RpcError::Forbidden);
        }
        let linked=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_risk.risk_relationships WHERE source_risk_id=$1::text::uuid)")
            .bind(risk.to_string()).fetch_one(&mut *tx).await?;
        rules::prevent_downgrade_linked_primary_risk(rating.risk_level, linked)
            .map_err(rating_error)?;
        sqlx::query("UPDATE aureka_risk.risk_register SET likelihood=$2,impact=$3,risk_score=$4,risk_level=$5,
            residual_likelihood=$6,residual_impact=$7,residual_score=$8,residual_level=$9,status=$10,
            updated_by=$11::text::uuid,updated_at=now() WHERE id=$1::text::uuid")
            .bind(risk.to_string()).bind(p.likelihood as i16).bind(p.impact as i16)
            .bind(rating.risk_score as i16).bind(rating.risk_level).bind(p.residual_likelihood.map(|n|n as i16))
            .bind(p.residual_impact.map(|n|n as i16)).bind(rating.residual_score.map(|n|n as i16))
            .bind(rating.residual_level).bind(&p.status).bind(actor.to_string()).execute(&mut *tx).await?;
        tx.commit().await?;
        serde_json::to_value(rating).map_err(|_| RpcError::Database)
    }

    pub async fn update_fmea_rating(
        &self,
        actor: Uuid,
        id: Uuid,
        severity: i32,
        occurrence: i32,
        detection: i32,
    ) -> Result<Value> {
        let rating =
            rules::recalculate_fmea(severity, occurrence, detection).map_err(rating_error)?;
        let mut tx = self.pool.begin().await?;
        let (role, primary) = actor_role(&mut tx, actor).await?;
        let (risk,kind,creator)=sqlx::query_as::<_,(Option<String>,String,String)>("SELECT risk_register_id::text,
            analysis_type,created_by::text FROM aureka_risk.fmea_analyses WHERE id=$1::text::uuid FOR UPDATE")
            .bind(id.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        // Reactive FMEA contains incident-linked information. Restrict to PMKP/admin
        // with the explicit incident investigation permission.
        if kind == "reactive" {
            let allowed = sqlx::query_scalar::<_, bool>(
                "SELECT granted FROM aureka_governance.role_permissions
                WHERE role_code=$1 AND permission='incident.read.investigation_detail' FOR SHARE",
            )
            .bind(&role)
            .fetch_optional(&mut *tx)
            .await?
            .unwrap_or(false);
            if !matches!(role.as_str(), "ADMIN" | "PMKP") || !allowed {
                return Err(RpcError::Forbidden);
            }
        }
        if let Some(risk) = risk {
            let risk = Uuid::parse_str(&risk).map_err(|_| RpcError::Database)?;
            let (room, _) = lock_risk(&mut tx, risk).await?;
            if !rules::can_edit_risk(&role, primary, room) {
                return Err(RpcError::Forbidden);
            }
        } else if !rules::can_manage_all(&role)
            || (!matches!(role.as_str(), "ADMIN" | "PMKP") && creator != actor.to_string())
        {
            return Err(RpcError::Forbidden);
        }
        sqlx::query(
            "UPDATE aureka_risk.fmea_analyses SET severity=$2,occurrence=$3,detection=$4,rpn=$5,
            priority=$6,updated_by=$7::text::uuid,updated_at=now() WHERE id=$1::text::uuid",
        )
        .bind(id.to_string())
        .bind(severity as i16)
        .bind(occurrence as i16)
        .bind(detection as i16)
        .bind(rating.rpn as i16)
        .bind(rating.priority)
        .bind(actor.to_string())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        serde_json::to_value(rating).map_err(|_| RpcError::Database)
    }

    pub async fn add_risk_relationship(
        &self,
        actor: Uuid,
        source: Uuid,
        target: Uuid,
        kind: &str,
        description: &str,
    ) -> Result<Uuid> {
        if source == target
            || !matches!(
                kind,
                "shared_cause"
                    | "shared_control"
                    | "upstream_dependency"
                    | "downstream_effect"
                    | "reinforcing"
                    | "duplicate"
            )
            || description.chars().count() > 4000
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let (role, primary) = actor_role(&mut tx, actor).await?;
        // Stable lock ordering prevents opposing edges from deadlocking each other.
        let (first, second) = if source < target {
            (source, target)
        } else {
            (target, source)
        };
        let a = lock_risk(&mut tx, first).await?;
        let b = lock_risk(&mut tx, second).await?;
        let (src, dst) = if first == source { (a, b) } else { (b, a) };
        if !rules::can_edit_risk(&role, primary, src.0)
            || !rules::can_edit_risk(&role, primary, dst.0)
        {
            return Err(RpcError::Forbidden);
        }
        rules::enforce_very_high_relationship_source(Some(&src.1)).map_err(rating_error)?;
        let key = sqlx::query_scalar::<_, String>(
            "INSERT INTO aureka_risk.risk_relationships
            (source_risk_id,target_risk_id,relationship_type,description,created_by)
            VALUES($1::text::uuid,$2::text::uuid,$3,$4,$5::text::uuid) RETURNING id::text",
        )
        .bind(source.to_string())
        .bind(target.to_string())
        .bind(kind)
        .bind(description)
        .bind(actor.to_string())
        .fetch_one(&mut *tx)
        .await?;
        let key = Uuid::parse_str(&key).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(key)
    }

    pub async fn transition_mitigation_plan(
        &self,
        actor: Uuid,
        plan: Uuid,
        action: &str,
        note: &str,
    ) -> Result<String> {
        let note = note.trim_matches(' ');
        if note.chars().count() > 4000 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let (role, primary) = actor_role(&mut tx, actor).await?;
        let (status, creator, room) = sqlx::query_as::<_, (String, String, Option<i64>)>(
            "SELECT status,created_by::text,owner_room_id
            FROM aureka_risk.mitigation_plans WHERE id=$1::text::uuid FOR UPDATE",
        )
        .bind(plan.to_string())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Forbidden)?;
        let owner = creator == actor.to_string() || primary.is_some_and(|p| room == Some(p));
        let residual = if action == "close" {
            // Parent plan must also be locked by all link writers. Existing linked
            // risks are locked until the closure decision commits.
            sqlx::query_scalar::<_, Option<i16>>(
                "SELECT r.residual_score FROM aureka_risk.mitigation_plan_risks m
                JOIN aureka_risk.risk_register r ON r.id=m.risk_id
                WHERE m.plan_id=$1::text::uuid ORDER BY r.id FOR SHARE OF m,r",
            )
            .bind(plan.to_string())
            .fetch_all(&mut *tx)
            .await?
        } else {
            vec![]
        };
        let next = rules::transition_mitigation(
            rules::MitigationContext {
                status: &status,
                role: &role,
                creator_or_owner: owner,
                note,
                linked_risks: residual.len(),
                all_residual_accepted: residual.iter().all(|s| s.is_some_and(|n| n < 10)),
            },
            action,
        )
        .map_err(rating_error)?;
        let name = sqlx::query_scalar::<_, String>(
            "SELECT coalesce(full_name,'Pengguna AUREKA') FROM aureka_system.user_profiles
            WHERE user_id=$1::text::uuid",
        )
        .bind(actor.to_string())
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query("UPDATE aureka_risk.mitigation_plans SET status=$2,
            kabid_approved_by=CASE WHEN $3='approve' AND status='pending_kabid' THEN $4::text::uuid ELSE kabid_approved_by END,
            kabid_approved_at=CASE WHEN $3='approve' AND status='pending_kabid' THEN now() ELSE kabid_approved_at END,
            director_approved_by=CASE WHEN $3='approve' AND status='pending_director' THEN $4::text::uuid ELSE director_approved_by END,
            director_approved_at=CASE WHEN $3='approve' AND status='pending_director' THEN now() ELSE director_approved_at END,
            board_acknowledged_by=CASE WHEN $3='approve' AND status='pending_board' THEN $4::text::uuid ELSE board_acknowledged_by END,
            board_acknowledged_at=CASE WHEN $3='approve' AND status='pending_board' THEN now() ELSE board_acknowledged_at END,
            last_return_note=CASE WHEN $3='return' THEN $5 ELSE last_return_note END,updated_at=now()
            WHERE id=$1::text::uuid").bind(plan.to_string()).bind(next).bind(action).bind(actor.to_string()).bind(note)
            .execute(&mut *tx).await?;
        sqlx::query("INSERT INTO aureka_risk.risk_workflow_events(plan_id,from_status,to_status,action,note,actor_id,actor_name)
            VALUES($1::text::uuid,$2,$3,$4,$5,$6::text::uuid,$7)")
            .bind(plan.to_string()).bind(status).bind(next).bind(action).bind(note).bind(actor.to_string()).bind(name)
            .execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(next.to_owned())
    }
}
