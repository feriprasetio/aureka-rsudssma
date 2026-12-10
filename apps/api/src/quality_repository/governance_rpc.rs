//! Governance repository candidates. No HTTP exposure or production grants.
//! Source links use an exhaustive server-owned query list, never client SQL.
use super::*;
use aureka_engine::{catalog_rules::action_evaluation_contract, risk_workflow::can_manage_all};

pub(super) struct Caller {
    pub(super) role: String,
    pub(super) primary: Option<i64>,
    pub(super) name: Option<String>,
}
pub(super) async fn me(tx: &mut Transaction<'_, Postgres>, actor: Uuid) -> Result<Caller> {
    let (role, primary) = actor_role(tx, actor).await?;
    let name = sqlx::query_scalar::<_, Option<String>>(
        "SELECT full_name FROM aureka_system.user_profiles WHERE user_id=$1::text::uuid",
    )
    .bind(actor.to_string())
    .fetch_one(&mut **tx)
    .await?;
    Ok(Caller {
        role,
        primary,
        name,
    })
}
pub(super) async fn write_audit(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    action: &str,
    kind: &str,
    id: Option<&str>,
    detail: Value,
) -> Result<()> {
    sqlx::query("INSERT INTO aureka_governance.audit_log(actor_user_id,actor_name,actor_role,action,object_type,object_id,detail)
        VALUES($1::text::uuid,$2,$3,$4,$5,$6,$7::text::jsonb)")
        .bind(actor.to_string()).bind(c.name.as_deref()).bind(&c.role).bind(action).bind(kind).bind(id)
        .bind(detail.to_string()).execute(&mut **tx).await?;
    Ok(())
}
async fn permission(tx: &mut Transaction<'_, Postgres>, c: &Caller, key: &str) -> Result<bool> {
    Ok(sqlx::query_scalar::<_,bool>("SELECT granted FROM aureka_governance.role_permissions WHERE role_code=$1 AND permission=$2 FOR SHARE")
        .bind(&c.role).bind(key).fetch_optional(&mut **tx).await?.unwrap_or(false))
}
pub(super) async fn scoped(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    room: Option<i64>,
) -> Result<()> {
    match room {
        Some(room) => room_access(tx, actor, &c.role, c.primary, room).await,
        None if can_manage_all(&c.role) => Ok(()),
        None => Err(RpcError::Forbidden),
    }
}
fn admin(c: &Caller) -> Result<()> {
    if c.role == "ADMIN" {
        Ok(())
    } else {
        Err(RpcError::Forbidden)
    }
}
pub(super) fn source_role(c: &Caller) -> Result<()> {
    if matches!(c.role.as_str(), "ADMIN" | "PMKP") {
        Ok(())
    } else {
        Err(RpcError::Forbidden)
    }
}
fn json(s: String) -> Result<Value> {
    serde_json::from_str(&s).map_err(|_| RpcError::Database)
}
fn not_blank(s: Option<&str>) -> bool {
    s.is_some_and(|s| !s.trim_matches(' ').is_empty())
}
fn active(status: &str) -> bool {
    !matches!(
        status.to_ascii_lowercase().as_str(),
        "archived" | "dibatalkan" | "cancelled" | "canceled" | "withdrawn" | "revoked" | "inactive"
    )
}

struct Source {
    label: String,
    status: String,
    room: Option<i64>,
    date: Option<String>,
}
/// For a specific linked source. ADMIN/PMKP only, domain-specific permission
/// checked before lookup. All returned fields are metadata, not clinical payload.
async fn source_lookup(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    kind: &str,
    id: Uuid,
) -> Result<Source> {
    source_role(c)?;
    let (required, sql) = match kind {
        "indicator" => (
            Some("quality.read.aggregate"),
            "SELECT concat(t.code,' · ',t.title,' · ',t.profile_year),t.status,t.room_id,t.created_at::date::text FROM aureka_quality.indicator_profiles t WHERE t.id=$1::text::uuid FOR SHARE OF t",
        ),
        "incident" => (
            Some("incident.read"),
            "SELECT concat(t.incident_code,' · ',t.incident_date),t.status,t.room_id,t.incident_date::text FROM aureka_patient_safety.incidents t WHERE t.id=$1::text::uuid FOR SHARE OF t",
        ),
        "investigation" => (
            Some("incident.read.investigation_detail"),
            "SELECT concat(t.investigation_code,' · ',i.incident_code),t.status,i.room_id,t.created_at::date::text FROM aureka_patient_safety.investigations t JOIN aureka_patient_safety.incidents i ON i.id=t.incident_id WHERE t.id=$1::text::uuid FOR SHARE OF t,i",
        ),
        "risk" => (
            Some("risk.read"),
            "SELECT concat(t.risk_code,' · ',t.unit_name),t.status,t.unit_id,t.created_at::date::text FROM aureka_risk.risk_register t WHERE t.id=$1::text::uuid FOR SHARE OF t",
        ),
        "fmea" => (
            Some("risk.read"),
            "SELECT concat(t.fmea_code,' · ',t.analysis_type),t.status,r.unit_id,t.created_at::date::text FROM aureka_risk.fmea_analyses t LEFT JOIN aureka_risk.risk_register r ON r.id=t.risk_register_id WHERE t.id=$1::text::uuid FOR SHARE OF t",
        ),
        "mitigation" => (
            Some("risk.read"),
            "SELECT concat(t.plan_code,' · ',t.title),t.status,t.owner_room_id,t.created_at::date::text FROM aureka_risk.mitigation_plans t WHERE t.id=$1::text::uuid FOR SHARE OF t",
        ),
        "pathway" => (
            Some("patient.read.clinical_detail"),
            "SELECT concat(t.template_code,' · ',t.admission_date,' · ',left(t.id::text,8)),t.status,t.room_id,t.admission_date::text FROM aureka_quality.clinical_pathway_audits t WHERE t.id=$1::text::uuid FOR SHARE OF t",
        ),
        "clinical_audit" => (
            Some("patient.read.clinical_detail"),
            "SELECT concat(t.audit_type,' · ',t.review_period,' · ',left(t.id::text,8)),t.status,t.room_id,t.created_at::date::text FROM aureka_quality.clinical_death_audits t WHERE t.id=$1::text::uuid FOR SHARE OF t",
        ),
        "priority" => (
            None,
            "SELECT concat(t.code,' · ',t.title,' · ',t.program_year),t.status,t.owner_room_id,t.created_at::date::text FROM aureka_governance.annual_priority_areas t WHERE t.id=$1::text::uuid FOR SHARE OF t",
        ),
        "annual_activity" => (
            None,
            "SELECT concat(t.title,' · ',t.program_year),t.status,t.owner_room_id,t.start_date::text FROM aureka_governance.annual_program_activities t WHERE t.id=$1::text::uuid FOR SHARE OF t",
        ),
        "meeting" => (
            None,
            "SELECT concat(t.meeting_code,' · ',t.meeting_date),t.status,t.room_id,t.meeting_date::text FROM aureka_system.pmkp_meetings t WHERE t.id=$1::text::uuid FOR SHARE OF t",
        ),
        "education" => (
            None,
            "SELECT concat(t.event_code,' · ',t.title),t.status,t.room_id,t.start_at::date::text FROM aureka_system.education_events t WHERE t.id=$1::text::uuid FOR SHARE OF t",
        ),
        "sop" => (
            Some("quality.read.aggregate"),
            "SELECT concat(t.document_number,' · ',t.title,' · Rev ',t.revision_number),t.status,NULL::bigint,t.issue_date::text FROM aureka_quality.standard_operating_procedures t WHERE t.id=$1::text::uuid FOR SHARE OF t",
        ),
        _ => return Err(RpcError::Invalid),
    };
    if let Some(required) = required {
        if !permission(tx, c, required).await? {
            return Err(RpcError::Forbidden);
        }
    }
    if kind == "fmea" {
        let (kind,risk)=sqlx::query_as::<_,(String,Option<String>)>("SELECT analysis_type,risk_register_id::text FROM aureka_risk.fmea_analyses WHERE id=$1::text::uuid FOR SHARE")
            .bind(id.to_string()).fetch_optional(&mut **tx).await?.ok_or(RpcError::Forbidden)?;
        if kind == "reactive" && !permission(tx, c, "incident.read.investigation_detail").await? {
            return Err(RpcError::Forbidden);
        }
        if let Some(risk) = risk {
            let room = sqlx::query_scalar::<_, Option<i64>>(
                "SELECT unit_id FROM aureka_risk.risk_register WHERE id=$1::text::uuid FOR SHARE",
            )
            .bind(risk)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(RpcError::Forbidden)?;
            scoped(tx, actor, c, room).await?;
        }
    }
    let (label, status, room, date) =
        sqlx::query_as::<_, (String, String, Option<i64>, Option<String>)>(sql)
            .bind(id.to_string())
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(RpcError::Forbidden)?;
    if matches!(kind, "indicator" | "pathway" | "clinical_audit") && room.is_none() {
        return Err(RpcError::Forbidden);
    }
    scoped(tx, actor, c, room).await?;
    Ok(Source {
        label,
        status,
        room,
        date,
    })
}
pub(super) async fn lock_action(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    id: Uuid,
) -> Result<Option<i64>> {
    let room = sqlx::query_scalar::<_, Option<i64>>(
        "SELECT assigned_room_id FROM aureka_governance.actions WHERE id=$1::text::uuid FOR UPDATE",
    )
    .bind(id.to_string())
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(RpcError::Forbidden)?;
    scoped(tx, actor, c, room).await?;
    Ok(room)
}
async fn links(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> Result<Vec<(String, String, String)>> {
    Ok(sqlx::query_as::<_,(String,String,String)>("SELECT source_kind,source_id::text,linked_at::text
        FROM aureka_governance.action_source_links WHERE action_id=$1::text::uuid AND unlinked_at IS NULL
        ORDER BY linked_at DESC,source_kind,source_id FOR SHARE")
        .bind(id.to_string()).fetch_all(&mut **tx).await?)
}
impl QualityRepository {
    pub async fn gov_perm_matrix(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let result=sqlx::query_scalar::<_,String>("SELECT jsonb_build_object('role',$1::text,'can_edit',$1='ADMIN',
            'mine',coalesce((SELECT jsonb_agg(permission ORDER BY permission) FROM aureka_governance.role_permissions WHERE role_code=$1 AND granted),'[]'::jsonb),
            'permissions',(SELECT jsonb_agg(to_jsonb(p) ORDER BY p.code) FROM aureka_governance.permissions p),
            'matrix',CASE WHEN $1 IN ('ADMIN','DIREKTUR','PMKP') THEN (SELECT jsonb_agg(jsonb_build_object(
                'role_code',role_code,'permission',permission,'granted',granted) ORDER BY role_code,permission) FROM aureka_governance.role_permissions)
                ELSE '[]'::jsonb END)::text").bind(&c.role).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        json(result)
    }
    pub async fn gov_perm_set(
        &self,
        actor: Uuid,
        role: &str,
        key: &str,
        granted: bool,
    ) -> Result<()> {
        if role == "ADMIN" && key == "regulation.approve" && granted {
            return Err(RpcError::Forbidden);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        admin(&c)?;
        let known = sqlx::query_scalar::<_, String>(
            "SELECT code FROM aureka_system.app_roles WHERE code=$1 AND is_active FOR SHARE",
        )
        .bind(role)
        .fetch_optional(&mut *tx)
        .await?
        .is_some();
        let exists = sqlx::query_scalar::<_, String>(
            "SELECT code FROM aureka_governance.permissions WHERE code=$1 FOR SHARE",
        )
        .bind(key)
        .fetch_optional(&mut *tx)
        .await?
        .is_some();
        if !known || !exists {
            return Err(RpcError::Invalid);
        }
        sqlx::query("INSERT INTO aureka_governance.role_permissions(role_code,permission,granted,updated_by,updated_at)
            VALUES($1,$2,$3,$4::text::uuid,now()) ON CONFLICT(role_code,permission) DO UPDATE SET
            granted=excluded.granted,updated_by=excluded.updated_by,updated_at=now()")
            .bind(role).bind(key).bind(granted).bind(actor.to_string()).execute(&mut *tx).await?;
        write_audit(
            &mut tx,
            actor,
            &c,
            if granted {
                "permission_grant"
            } else {
                "permission_revoke"
            },
            "permission",
            Some(&format!("{role}:{key}")),
            serde_json::json!({}),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn gov_settings_get(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let rows=sqlx::query_scalar::<_,String>("SELECT jsonb_build_object('can_edit',$1::boolean,'settings',
            (SELECT jsonb_agg(jsonb_build_object('key',key,'value',value,'label',label,'description',description,
            'updated_at',updated_at) ORDER BY key) FROM aureka_governance.system_settings))::text")
            .bind(c.role=="ADMIN").fetch_one(&mut *tx).await?;
        tx.commit().await?;
        json(rows)
    }
    pub async fn gov_settings_set(&self, actor: Uuid, key: &str, value: Value) -> Result<()> {
        if key.is_empty() || value.to_string().len() > 65536 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        admin(&c)?;
        let old = sqlx::query_scalar::<_, String>(
            "SELECT value::text FROM aureka_governance.system_settings WHERE key=$1 FOR UPDATE",
        )
        .bind(key)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Invalid)?;
        sqlx::query("UPDATE aureka_governance.system_settings SET value=$2::text::jsonb,updated_by=$3::text::uuid,
            updated_at=now() WHERE key=$1").bind(key).bind(value.to_string()).bind(actor.to_string()).execute(&mut *tx).await?;
        write_audit(
            &mut tx,
            actor,
            &c,
            "setting_update",
            "system_setting",
            Some(key),
            serde_json::json!({"before":json(old)?,"after":value}),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn gov_audit_log(
        &self,
        actor: Uuid,
        limit: i32,
        kind: Option<&str>,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "DIREKTUR" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        let result=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY x.created_at DESC,x.id DESC),'[]'::jsonb)::text
            FROM (SELECT * FROM aureka_governance.audit_log WHERE ($1::text IS NULL OR object_type=$1)
            ORDER BY created_at DESC,id DESC LIMIT $2) x").bind(kind).bind(i64::from(limit.clamp(1,1000)))
            .fetch_one(&mut *tx).await?;
        tx.commit().await?;
        json(result)
    }
    /// Internal trusted audit event; caller must already authorize the underlying
    /// sensitive operation. Do not accept arbitrary client detail objects.
    pub async fn gov_log_access(
        &self,
        actor: Uuid,
        kind: &str,
        id: Option<&str>,
        purpose: &str,
        detail: Value,
    ) -> Result<()> {
        if !matches!(
            kind,
            "patient_identity"
                | "patient_profile"
                | "incident_investigation"
                | "survey_named_response"
                | "hr_performance"
                | "data_export"
        ) || !detail.is_object()
            || detail.to_string().len() > 4096
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let mut detail = detail.as_object().cloned().ok_or(RpcError::Invalid)?;
        detail.insert(
            "purpose".into(),
            Value::String(purpose.chars().take(300).collect()),
        );
        let id = id.map(|s| s.chars().take(200).collect::<String>());
        write_audit(
            &mut tx,
            actor,
            &c,
            "view_sensitive",
            kind,
            id.as_deref(),
            Value::Object(detail),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn set_action_source(
        &self,
        actor: Uuid,
        id: Uuid,
        kind: &str,
        source: Uuid,
        enabled: bool,
    ) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        source_role(&c)?;
        lock_action(&mut tx, actor, &c, id).await?;
        let _ = source_lookup(&mut tx, actor, &c, kind, source).await?;
        let changed = if enabled {
            sqlx::query("INSERT INTO aureka_governance.action_source_links AS l(action_id,source_kind,source_id,linked_by)
                VALUES($1::text::uuid,$2,$3::text::uuid,$4::text::uuid) ON CONFLICT(action_id,source_kind,source_id)
                DO UPDATE SET linked_at=now(),linked_by=excluded.linked_by,unlinked_at=NULL,unlinked_by=NULL WHERE l.unlinked_at IS NOT NULL")
                .bind(id.to_string()).bind(kind).bind(source.to_string()).bind(actor.to_string()).execute(&mut *tx).await?.rows_affected()
        } else {
            sqlx::query("UPDATE aureka_governance.action_source_links SET unlinked_at=now(),unlinked_by=$4::text::uuid
                WHERE action_id=$1::text::uuid AND source_kind=$2 AND source_id=$3::text::uuid AND unlinked_at IS NULL")
                .bind(id.to_string()).bind(kind).bind(source.to_string()).bind(actor.to_string()).execute(&mut *tx).await?.rows_affected()
        };
        if changed > 0 {
            write_audit(
                &mut tx,
                actor,
                &c,
                if enabled { "link" } else { "unlink" },
                "action_source",
                Some(&id.to_string()),
                serde_json::json!({"source_kind":kind,"source_id":source}),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(true)
    }
    pub async fn action_sources(&self, actor: Uuid, id: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        source_role(&c)?;
        lock_action(&mut tx, actor, &c, id).await?;
        let mut rows = Vec::new();
        for (kind, source, linked_at) in links(&mut tx, id).await? {
            let key = Uuid::parse_str(&source).map_err(|_| RpcError::Database)?;
            match source_lookup(&mut tx, actor, &c, &kind, key).await {
                Ok(s) => rows.push(
                    serde_json::json!({"source_kind":kind,"source_id":source,"label":s.label,
                    "source_status":s.status,"linked_at":linked_at,"room_id":s.room}),
                ),
                Err(RpcError::Forbidden) => {}
                Err(e) => return Err(e),
            }
        }
        tx.commit().await?;
        Ok(Value::Array(rows))
    }
    pub async fn gov_evaluate_action(
        &self,
        actor: Uuid,
        id: Uuid,
        result: &str,
        decision: &str,
        note: &str,
        evidence: Option<&str>,
    ) -> Result<Uuid> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP" | "DIREKTUR") {
            return Err(RpcError::Forbidden);
        }
        lock_action(&mut tx, actor, &c, id).await?;
        let (status,existing,output,cycle)=sqlx::query_as::<_,(String,Option<String>,String,bool)>("SELECT status,evidence_url,expected_output,
            length(btrim(cycle_plan))>=5 AND length(btrim(cycle_do))>=5 AND length(btrim(cycle_study_check))>=5 AND length(btrim(cycle_act))>=5
            FROM aureka_governance.actions WHERE id=$1::text::uuid").bind(id.to_string()).fetch_one(&mut *tx).await?;
        let evidence = evidence
            .map(|s| s.trim_matches(' '))
            .filter(|s| !s.is_empty())
            .or_else(|| {
                existing
                    .as_deref()
                    .map(|s| s.trim_matches(' '))
                    .filter(|s| !s.is_empty())
            });
        if status != "selesai"
            || !action_evaluation_contract(
                Some(result),
                Some(decision),
                Some(note),
                not_blank(evidence),
                not_blank(Some(&output)),
                cycle,
            )
        {
            return Err(RpcError::Invalid);
        }
        if decision == "ditutup" {
            for (kind, source, _) in links(&mut tx, id).await? {
                if c.role == "DIREKTUR" {
                    return Err(RpcError::Forbidden);
                }
                let key = Uuid::parse_str(&source).map_err(|_| RpcError::Database)?;
                let s = source_lookup(&mut tx, actor, &c, &kind, key).await?;
                if !active(&s.status) {
                    return Err(RpcError::Conflict);
                }
            }
        }
        let key = sqlx::query_scalar::<_, String>(
            "INSERT INTO aureka_governance.action_evaluations
            (action_id,result,decision,note,evidence_url,evaluator_user_id,evaluator_name)
            VALUES($1::text::uuid,$2,$3,$4,$5,$6::text::uuid,$7) RETURNING id::text",
        )
        .bind(id.to_string())
        .bind(result)
        .bind(decision)
        .bind(note.trim_matches(' '))
        .bind(evidence)
        .bind(actor.to_string())
        .bind(c.name.as_deref())
        .fetch_one(&mut *tx)
        .await?;
        let key = Uuid::parse_str(&key).map_err(|_| RpcError::Database)?;
        sqlx::query("UPDATE aureka_governance.actions SET status=$2,updated_at=now() WHERE id=$1::text::uuid")
            .bind(id.to_string()).bind(if decision=="ditutup"{"terverifikasi"}else{"berjalan"}).execute(&mut *tx).await?;
        write_audit(
            &mut tx,
            actor,
            &c,
            "evaluate",
            "action",
            Some(&id.to_string()),
            serde_json::json!({"result":result,"decision":decision,"evaluation_id":key}),
        )
        .await?;
        tx.commit().await?;
        Ok(key)
    }
}
