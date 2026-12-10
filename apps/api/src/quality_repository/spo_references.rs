//! Scoped improvement-source and SPO reference candidates. No arbitrary SQL
//! or raw clinical payloads are returned. Source labels are metadata only.
use super::canonical_encounter::{granted, require, scoped_rooms};
use super::governance_rpc::{Caller, me, write_audit};
use super::*;
use aureka_engine::catalog_rules::spo_content_snapshot;
fn parse(s: String) -> Result<Value> {
    serde_json::from_str(&s).map_err(|_| RpcError::Database)
}
fn active(s: &str) -> bool {
    !matches!(
        s.to_ascii_lowercase().as_str(),
        "archived" | "dibatalkan" | "cancelled" | "canceled" | "withdrawn" | "revoked" | "inactive"
    )
}
fn spo_kind(s: &str) -> bool {
    matches!(
        s,
        "indicator" | "pathway" | "fmea" | "education" | "clinical_audit"
    )
}
struct CatalogQuery<'a> {
    kind: &'a str,
    search: &'a str,
    target: Option<Uuid>,
    limit: i64,
    active_only: bool,
}

async fn catalog(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    input: CatalogQuery<'_>,
) -> Result<Vec<Value>> {
    let CatalogQuery {
        kind,
        search,
        target,
        limit,
        active_only,
    } = input;
    if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
        return Err(RpcError::Forbidden);
    }
    if search.chars().count() > 200 || !(1..=100).contains(&limit) {
        return Err(RpcError::Invalid);
    }
    let (permission, sql) = match kind {
        "indicator" => (
            Some("quality.read.aggregate"),
            r#"select t.id,concat(t.code,' · ',t.title,' · ',t.profile_year),t.status,t.room_id,t.created_at::date
      from aureka_quality.indicator_profiles t where (t.room_id=ANY($1::bigint[]))"#,
        ),
        "incident" => (
            Some("incident.read"),
            r#"select t.id,concat(t.incident_code,' · ',t.incident_date),t.status,t.room_id,t.incident_date
      from aureka_patient_safety.incidents t where (t.room_id IS NULL OR t.room_id=ANY($1::bigint[]))"#,
        ),
        "investigation" => (
            Some("incident.read.investigation_detail"),
            r#"select t.id,concat(t.investigation_code,' · ',i.incident_code),t.status,i.room_id,t.created_at::date
      from aureka_patient_safety.investigations t join aureka_patient_safety.incidents i on i.id=t.incident_id
      where (i.room_id IS NULL OR i.room_id=ANY($1::bigint[]))"#,
        ),
        "risk" => (
            Some("risk.read"),
            r#"select t.id,concat(t.risk_code,' · ',t.unit_name),t.status,t.unit_id,t.created_at::date
      from aureka_risk.risk_register t where (t.unit_id IS NULL OR t.unit_id=ANY($1::bigint[]))"#,
        ),
        "fmea" => (
            Some("risk.read"),
            r#"select t.id,concat(t.fmea_code,' · ',t.analysis_type),t.status,r.unit_id,t.created_at::date
      from aureka_risk.fmea_analyses t left join aureka_risk.risk_register r on r.id=t.risk_register_id
      where (r.unit_id IS NULL OR r.unit_id=ANY($1::bigint[]))
        and (t.analysis_type is distinct from 'reactive' or $2::boolean)"#,
        ),
        "mitigation" => (
            Some("risk.read"),
            r#"select t.id,concat(t.plan_code,' · ',t.title),t.status,t.owner_room_id,t.created_at::date
      from aureka_risk.mitigation_plans t where (t.owner_room_id IS NULL OR t.owner_room_id=ANY($1::bigint[]))"#,
        ),
        "pathway" => (
            Some("patient.read.clinical_detail"),
            r#"select t.id,concat(t.template_code,' · ',t.admission_date,' · ',left(t.id::text,8)),t.status,t.room_id,t.admission_date
      from aureka_quality.clinical_pathway_audits t where (t.room_id=ANY($1::bigint[]))"#,
        ),
        "clinical_audit" => (
            Some("patient.read.clinical_detail"),
            r#"select t.id,concat(t.audit_type,' · ',t.review_period,' · ',left(t.id::text,8)),t.status,t.room_id,t.created_at::date
      from aureka_quality.clinical_death_audits t where (t.room_id=ANY($1::bigint[]))"#,
        ),
        "priority" => (
            None,
            r#"select t.id,concat(t.code,' · ',t.title,' · ',t.program_year),t.status,t.owner_room_id,t.created_at::date
    from aureka_governance.annual_priority_areas t where (t.owner_room_id IS NULL OR t.owner_room_id=ANY($1::bigint[]))"#,
        ),
        "annual_activity" => (
            None,
            r#"select t.id,concat(t.title,' · ',t.program_year),t.status,t.owner_room_id,t.start_date
    from aureka_governance.annual_program_activities t where (t.owner_room_id IS NULL OR t.owner_room_id=ANY($1::bigint[]))"#,
        ),
        "meeting" => (
            None,
            r#"select t.id,concat(t.meeting_code,' · ',t.meeting_date),t.status,t.room_id,t.meeting_date
      from aureka_system.pmkp_meetings t where (t.room_id IS NULL OR t.room_id=ANY($1::bigint[]))"#,
        ),
        "education" => (
            None,
            r#"select t.id,concat(t.event_code,' · ',t.title),t.status,t.room_id,t.start_at::date
      from aureka_system.education_events t where (t.room_id IS NULL OR t.room_id=ANY($1::bigint[]))"#,
        ),
        "sop" => (
            Some("quality.read.aggregate"),
            r#"select t.id,concat(t.document_number,' · ',t.title,' · Rev ',t.revision_number),t.status,null::bigint,t.issue_date
      from aureka_quality.standard_operating_procedures t"#,
        ),
        _ => return Err(RpcError::Invalid),
    };
    if let Some(p) = permission {
        require(tx, c, p).await?;
    }
    let rooms = scoped_rooms(tx, actor, c, None).await?;
    let reactive = if kind == "fmea" {
        granted(tx, c, "incident.read.investigation_detail").await?
    } else {
        false
    };
    // The CTE column aliases preserve the source RPC's five-field contract.
    // Dummy typed binds keep the static query parameters consistent for all kinds.
    let query=format!("WITH params AS (SELECT $1::bigint[] rooms,$2::boolean reactive), src(source_id,label,source_status,room_id,source_date) AS ({sql}),
        page AS (SELECT * FROM src WHERE ($3::text::uuid IS NULL OR source_id=$3::text::uuid)
        AND (NOT $6::boolean OR lower(coalesce(source_status,'')) NOT IN ('archived','dibatalkan','cancelled','canceled','withdrawn','revoked','inactive'))
        AND (position(lower(btrim($4)) in lower(label))>0 OR (NOT $6::boolean AND source_id::text=$4)) ORDER BY CASE WHEN $6::boolean THEN label END,CASE WHEN NOT $6::boolean THEN source_date END DESC NULLS LAST,source_id LIMIT $5)
        SELECT coalesce(jsonb_agg(to_jsonb(p) ORDER BY CASE WHEN $6::boolean THEN label END,CASE WHEN NOT $6::boolean THEN source_date END DESC NULLS LAST,source_id),'[]'::jsonb)::text FROM page p");
    let raw = sqlx::query_scalar::<_, String>(&query)
        .bind(rooms)
        .bind(reactive)
        .bind(target.map(|x| x.to_string()))
        .bind(search)
        .bind(limit)
        .bind(active_only)
        .fetch_one(&mut **tx)
        .await?;
    serde_json::from_str(&raw).map_err(|_| RpcError::Database)
}
async fn sop(tx: &mut Transaction<'_, Postgres>, id: Uuid) -> Result<Value> {
    parse(sqlx::query_scalar::<_,String>("SELECT to_jsonb(s)::text FROM aureka_quality.standard_operating_procedures s WHERE id=$1::text::uuid FOR SHARE")
        .bind(id.to_string()).fetch_optional(&mut **tx).await?.ok_or(RpcError::Forbidden)?)
}
impl QualityRepository {
    pub async fn improvement_sources(
        &self,
        actor: Uuid,
        kind: &str,
        search: &str,
        limit: i64,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if search.chars().count() > 100 {
            return Err(RpcError::Invalid);
        }
        let rows = catalog(
            &mut tx,
            actor,
            &c,
            CatalogQuery {
                kind,
                search,
                target: None,
                limit,
                active_only: false,
            },
        )
        .await?;
        tx.commit().await?;
        Ok(serde_json::json!(rows))
    }
    pub async fn spo_reference_catalog(
        &self,
        actor: Uuid,
        id: Uuid,
        kind: &str,
        search: &str,
    ) -> Result<Value> {
        if !spo_kind(kind) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        require(&mut tx, &c, "quality.read.aggregate").await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        if text(&sop(&mut tx, id).await?, "status") != Some("approved") {
            return Err(RpcError::Conflict);
        }
        let rows = catalog(
            &mut tx,
            actor,
            &c,
            CatalogQuery {
                kind,
                search,
                target: None,
                limit: 50,
                active_only: true,
            },
        )
        .await?;
        tx.commit().await?;
        Ok(serde_json::json!({"sop_id":id,"kind":kind,"rows":rows}))
    }
    pub async fn set_spo_reference(
        &self,
        actor: Uuid,
        id: Uuid,
        kind: &str,
        target: Uuid,
        link: bool,
    ) -> Result<bool> {
        if !spo_kind(kind) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        require(&mut tx, &c, "quality.read.aggregate").await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        let row = sop(&mut tx, id).await?;
        let status = text(&row, "status").ok_or(RpcError::Database)?;
        let rows = catalog(
            &mut tx,
            actor,
            &c,
            CatalogQuery {
                kind,
                search: "",
                target: Some(target),
                limit: 2,
                active_only: false,
            },
        )
        .await?;
        if rows.len() != 1 {
            return Err(RpcError::Forbidden);
        }
        let changed = if link {
            if status != "approved" || !text(&rows[0], "source_status").is_some_and(active) {
                return Err(RpcError::Conflict);
            }
            sqlx::query("INSERT INTO aureka_quality.spo_reference_history(sop_id,target_kind,target_id,snapshot,status_at_link,linked_by)
                VALUES($1::text::uuid,$2,$3::text::uuid,$4::text::jsonb,$5,$6::text::uuid)
                ON CONFLICT(sop_id,target_kind,target_id) WHERE withdrawn_at IS NULL DO NOTHING")
                .bind(id.to_string()).bind(kind).bind(target.to_string()).bind(spo_content_snapshot(&row).to_string())
                .bind(status).bind(actor.to_string()).execute(&mut *tx).await?.rows_affected()
        } else {
            sqlx::query("UPDATE aureka_quality.spo_reference_history SET withdrawn_at=now(),withdrawn_by=$4::text::uuid
                WHERE sop_id=$1::text::uuid AND target_kind=$2 AND target_id=$3::text::uuid AND withdrawn_at IS NULL")
                .bind(id.to_string()).bind(kind).bind(target.to_string()).bind(actor.to_string()).execute(&mut *tx).await?.rows_affected()
        };
        if changed > 0 {
            write_audit(
                &mut tx,
                actor,
                &c,
                if link { "link" } else { "unlink" },
                "spo_reference",
                Some(&id.to_string()),
                serde_json::json!({"target_kind":kind,"target_id":target}),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(true)
    }
}
