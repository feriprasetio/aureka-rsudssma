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

async fn visible_source(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    kind: &str,
    id: Uuid,
) -> Result<Option<Value>> {
    match catalog(
        tx,
        actor,
        c,
        CatalogQuery {
            kind,
            search: "",
            target: Some(id),
            limit: 2,
            active_only: false,
        },
    )
    .await
    {
        Ok(mut rows) if rows.len() == 1 => Ok(rows.pop()),
        Ok(rows) if rows.is_empty() => Ok(None),
        Ok(_) => Err(RpcError::Conflict),
        Err(RpcError::Forbidden) => Ok(None),
        Err(e) => Err(e),
    }
}
impl QualityRepository {
    pub async fn source_linked_actions(
        &self,
        actor: Uuid,
        kind: &str,
        source: Uuid,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let src = visible_source(&mut tx, actor, &c, kind, source)
            .await?
            .ok_or(RpcError::Forbidden)?;
        let rooms = scoped_rooms(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY x.due_date NULLS LAST,x.id),'[]')::text FROM
            (SELECT a.id,a.title,a.status,a.due_date,a.improvement_method,l.linked_at FROM aureka_governance.action_source_links l JOIN aureka_governance.actions a ON a.id=l.action_id
            WHERE l.source_kind=$1 AND l.source_id=$2::text::uuid AND l.unlinked_at IS NULL AND (a.assigned_room_id IS NULL OR a.assigned_room_id=ANY($3::bigint[]))
            ORDER BY a.due_date NULLS LAST,a.id LIMIT 100)x").bind(kind).bind(source.to_string()).bind(rooms).fetch_one(&mut *tx).await?;
        let result = serde_json::json!({"source_kind":kind,"source_id":source,"actions":parse(raw)?,"limit":100,"source_room_id":src["room_id"],
            "source_status":src["source_status"],"can_create":text(&src,"source_status").is_some_and(active)});
        tx.commit().await?;
        Ok(result)
    }
    pub async fn action_closure_evidence(&self, actor: Uuid, id: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        let rooms = scoped_rooms(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT jsonb_build_object('status',a.status,'method',a.improvement_method,
            'expected_output',nullif(btrim(a.expected_output),'') IS NOT NULL,'action_evidence',nullif(btrim(a.evidence_url),'') IS NOT NULL,
            'cycle',jsonb_build_object('plan',nullif(btrim(a.cycle_plan),'') IS NOT NULL,'do',nullif(btrim(a.cycle_do),'') IS NOT NULL,
            'study_check',nullif(btrim(a.cycle_study_check),'') IS NOT NULL,'act',nullif(btrim(a.cycle_act),'') IS NOT NULL),
            'evaluation',(SELECT jsonb_build_object('result',e.result,'decision',e.decision,'evaluated_at',e.evaluated_at,'has_evidence',nullif(btrim(e.evidence_url),'') IS NOT NULL)
            FROM aureka_governance.action_evaluations e WHERE e.action_id=a.id ORDER BY e.evaluated_at DESC,e.id DESC LIMIT 1))::text
            FROM aureka_governance.actions a WHERE a.id=$1::text::uuid AND (a.assigned_room_id IS NULL OR a.assigned_room_id=ANY($2::bigint[])) FOR SHARE")
            .bind(id.to_string()).bind(rooms).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        let mut out = parse(raw)?;
        let links=sqlx::query_as::<_,(String,String)>("SELECT source_kind,source_id::text FROM aureka_governance.action_source_links WHERE action_id=$1::text::uuid AND unlinked_at IS NULL ORDER BY source_kind,source_id LIMIT 1001")
            .bind(id.to_string()).fetch_all(&mut *tx).await?;
        if links.len() > 1000 {
            return Err(RpcError::Conflict);
        }
        let mut visible = 0;
        let mut inactive = 0;
        for (kind, key) in &links {
            let src = Uuid::parse_str(key).map_err(|_| RpcError::Database)?;
            if let Some(row) = visible_source(&mut tx, actor, &c, kind, src).await? {
                visible += 1;
                if !text(&row, "source_status").is_some_and(active) {
                    inactive += 1;
                }
            }
        }
        let total = links.len();
        let e = &out["evaluation"];
        let needs = text(&out, "status") == Some("terverifikasi")
            && (e.is_null()
                || text(e, "decision") != Some("ditutup")
                || text(e, "result") != Some("efektif")
                || total == 0
                || visible != total
                || inactive > 0
                || out["expected_output"] != true
                || (e["has_evidence"] != true && out["action_evidence"] != true)
                || ["plan", "do", "study_check", "act"]
                    .iter()
                    .any(|k| out["cycle"][*k] != true));
        out["action_id"] = serde_json::json!(id);
        out["sources_total"] = serde_json::json!(total);
        out["sources_visible"] = serde_json::json!(visible);
        out["sources_inactive"] = serde_json::json!(inactive);
        out["sources_unavailable"] = serde_json::json!(total - visible);
        out["closure_review_required"] = serde_json::json!(needs);
        tx.commit().await?;
        Ok(out)
    }
    pub async fn spo_reference_history(&self, actor: Uuid, id: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        require(&mut tx, &c, "quality.read.aggregate").await?;
        let s = sop(&mut tx, id).await?;
        let snapshot = spo_content_snapshot(&s).to_string();
        let rooms = scoped_rooms(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY x.linked_at DESC,x.id),'[]')::text FROM(
            SELECT h.id,h.target_kind,h.target_id,h.linked_at,h.withdrawn_at,h.status_at_link,h.snapshot->>'revision_number' revision,
            h.snapshot=$2::text::jsonb content_matches FROM aureka_quality.spo_reference_history h WHERE h.sop_id=$1::text::uuid ORDER BY h.linked_at DESC,h.id LIMIT 1001)x")
            .bind(id.to_string()).bind(snapshot).fetch_one(&mut *tx).await?;
        let rows: Vec<Value> = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        if rows.len() > 1000 {
            return Err(RpcError::Conflict);
        }
        let mut visible = Vec::new();
        let mut total = 0;
        for mut row in rows {
            let kind = text(&row, "target_kind").ok_or(RpcError::Database)?;
            let target = id_value(&row, "target_id")?;
            let label = if kind == "action" {
                sqlx::query_scalar::<_,String>("SELECT title FROM aureka_governance.actions WHERE id=$1::text::uuid AND (assigned_room_id IS NULL OR assigned_room_id=ANY($2::bigint[]))")
                    .bind(target.to_string()).bind(&rooms).fetch_optional(&mut *tx).await?
            } else {
                visible_source(&mut tx, actor, &c, kind, target)
                    .await?
                    .and_then(|s| field(&s, "label"))
            };
            if let Some(label) = label {
                total += 1;
                if visible.len() < 100 {
                    row["label"] = serde_json::json!(label);
                    visible.push(row);
                }
            }
        }
        tx.commit().await?;
        Ok(
            serde_json::json!({"sop_id":id,"status":s["status"],"revision":s["revision_number"],"total":total,"rows":visible}),
        )
    }
}
fn id_value(v: &Value, k: &str) -> Result<Uuid> {
    text(v, k)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(RpcError::Database)
}

impl QualityRepository {
    pub async fn create_source_action(
        &self,
        actor: Uuid,
        kind: &str,
        source: Uuid,
        request: Uuid,
        input: Value,
    ) -> Result<Value> {
        let allowed = [
            "title",
            "description",
            "responsible_level",
            "assigned_to_name",
            "assigned_room_id",
            "due_date",
            "expected_output",
            "improvement_method",
            "cycle_plan",
            "cycle_do",
            "cycle_study_check",
            "cycle_act",
        ];
        if source.is_nil()
            || request.is_nil()
            || input.to_string().len() > 24000
            || input
                .as_object()
                .is_none_or(|o| o.keys().any(|k| !allowed.contains(&k.as_str())))
        {
            return Err(RpcError::Invalid);
        }
        for k in [
            "title",
            "expected_output",
            "cycle_plan",
            "cycle_do",
            "cycle_study_check",
            "cycle_act",
        ] {
            if !text(&input, k)
                .is_some_and(|s| (5..=4000).contains(&s.trim_matches(' ').chars().count()))
            {
                return Err(RpcError::Invalid);
            }
        }
        let level = text(&input, "responsible_level")
            .filter(|s| matches!(*s, "DEWAN_PENGAWAS" | "DIREKTUR" | "KABID" | "UNIT"))
            .ok_or(RpcError::Invalid)?;
        let method = text(&input, "improvement_method")
            .filter(|s| matches!(*s, "PDCA" | "PDSA"))
            .ok_or(RpcError::Invalid)?;
        let room = if optional(&input, "assigned_room_id").is_none() {
            None
        } else {
            Some(
                integer(&input, "assigned_room_id")
                    .filter(|r| *r > 0)
                    .ok_or(RpcError::Invalid)?,
            )
        };
        if level == "UNIT" && room.is_none() {
            return Err(RpcError::Invalid);
        }
        let due = date(&input, "due_date")?.ok_or(RpcError::Invalid)?;
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        if let Some(room) = room {
            room_access(&mut tx, actor, &c.role, c.primary, room).await?;
            if sqlx::query_scalar::<_, i64>(
                "SELECT id FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
            )
            .bind(room)
            .fetch_optional(&mut *tx)
            .await?
            .is_none()
            {
                return Err(RpcError::Conflict);
            }
        }
        let src = visible_source(&mut tx, actor, &c, kind, source)
            .await?
            .ok_or(RpcError::Forbidden)?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1),hashtext($2))")
            .bind(actor.to_string())
            .bind(request.to_string())
            .execute(&mut *tx)
            .await?;
        let hash=sqlx::query_scalar::<_,String>("SELECT encode(sha256(convert_to(jsonb_build_object('kind',$1::text,'source_id',$2::text::uuid,'action',$3::text::jsonb)::text,'UTF8')),'hex')")
            .bind(kind).bind(source.to_string()).bind(input.to_string()).fetch_one(&mut *tx).await?;
        if let Some((old,key))=sqlx::query_as::<_,(String,String)>("SELECT request_digest,action_id::text FROM aureka_governance.source_action_requests WHERE actor_id=$1::text::uuid AND request_id=$2::text::uuid")
            .bind(actor.to_string()).bind(request.to_string()).fetch_optional(&mut *tx).await?{
            if old!=hash{return Err(RpcError::Conflict);}
            super::governance_rpc::lock_action(&mut tx,actor,&c,Uuid::parse_str(&key).map_err(|_|RpcError::Database)?).await?;
            tx.commit().await?;return Ok(serde_json::json!({"action_id":key,"source_kind":kind,"source_id":source,"replayed":true}));
        }
        if !text(&src, "source_status").is_some_and(active) {
            return Err(RpcError::Conflict);
        }
        let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_governance.actions(title,description,responsible_level,assigned_to_name,assigned_room_id,due_date,
            expected_output,improvement_method,cycle_plan,cycle_do,cycle_study_check,cycle_act,status,created_by)
            VALUES($1,$2,$3,$4,$5,$6::text::date,$7,$8,$9,$10,$11,$12,'terbuka',$13::text::uuid) RETURNING id::text")
            .bind(text(&input,"title")).bind(text(&input,"description").unwrap_or("")).bind(level).bind(optional(&input,"assigned_to_name")).bind(room).bind(due)
            .bind(text(&input,"expected_output")).bind(method).bind(text(&input,"cycle_plan")).bind(text(&input,"cycle_do")).bind(text(&input,"cycle_study_check"))
            .bind(text(&input,"cycle_act")).bind(actor.to_string()).fetch_one(&mut *tx).await?;
        sqlx::query("INSERT INTO aureka_governance.action_source_links(action_id,source_kind,source_id,linked_by)
            VALUES($1::text::uuid,$2,$3::text::uuid,$4::text::uuid)").bind(&key).bind(kind).bind(source.to_string()).bind(actor.to_string()).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO aureka_governance.source_action_requests(actor_id,request_id,source_kind,source_id,request_digest,action_id)
            VALUES($1::text::uuid,$2::text::uuid,$3,$4::text::uuid,$5,$6::text::uuid)").bind(actor.to_string()).bind(request.to_string()).bind(kind)
            .bind(source.to_string()).bind(hash).bind(&key).execute(&mut *tx).await?;
        write_audit(
            &mut tx,
            actor,
            &c,
            "create",
            "action",
            Some(&key),
            serde_json::json!({"source_kind":kind,"source_id":source,"request_id":request}),
        )
        .await?;
        tx.commit().await?;
        Ok(
            serde_json::json!({"action_id":key,"source_kind":kind,"source_id":source,"replayed":false}),
        )
    }
}
