//! Native patient safety repository. No public routes, grants or live data migration.
//! Actor UUIDs originate only from verified sessions.
use super::governance_rpc::{Caller, me, scoped};
use super::*;
use aureka_engine::risk_workflow::recalculate_fmea;

fn can_manage(c: &Caller) -> bool {
    matches!(c.role.as_str(), "ADMIN" | "PMKP" | "MANAGEMENT")
}
async fn require_permission(
    tx: &mut Transaction<'_, Postgres>,
    c: &Caller,
    key: &str,
) -> Result<()> {
    let granted = sqlx::query_scalar::<_, bool>(
        "SELECT granted FROM aureka_governance.role_permissions
        WHERE role_code=$1 AND permission=$2 FOR SHARE",
    )
    .bind(&c.role)
    .bind(key)
    .fetch_optional(&mut **tx)
    .await?
    .unwrap_or(false);
    if granted {
        Ok(())
    } else {
        Err(RpcError::Forbidden)
    }
}
fn required(p: &Value, key: &str, min: usize) -> Result<String> {
    let s = text(p, key).unwrap_or("").trim_matches(' ');
    if s.chars().count() < min || s.chars().count() > 10000 {
        return Err(RpcError::Invalid);
    }
    Ok(s.into())
}
fn uuid_opt(p: &Value, key: &str) -> Result<Option<Uuid>> {
    optional(p, key)
        .map(|s| Uuid::parse_str(&s).map_err(|_| RpcError::Invalid))
        .transpose()
}
async fn incident_scope(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    id: Uuid,
) -> Result<(i64, String, String, String)> {
    let (room,unit,kind,code,status)=sqlx::query_as::<_,(Option<i64>,String,String,String,String)>(
        "SELECT room_id,unit_name,incident_type,incident_code,status FROM aureka_patient_safety.incidents
        WHERE id=$1::text::uuid FOR UPDATE").bind(id.to_string()).fetch_optional(&mut **tx).await?.ok_or(RpcError::Forbidden)?;
    let room = room.ok_or(RpcError::Forbidden)?;
    room_access(tx, actor, &c.role, c.primary, room).await?;
    if status == "draft" {
        return Err(RpcError::Conflict);
    }
    Ok((room, unit, kind, code))
}
/// Internal source touch_and_audit equivalent; call in the same transaction as
/// incident/investigation insert or update, not as a separately exposed operation.
pub(super) async fn touch_and_audit(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    entity: &str,
    id: Uuid,
    action: &str,
) -> Result<()> {
    if !matches!(action, "INSERT" | "UPDATE") {
        return Err(RpcError::Invalid);
    }
    let sql = match entity {
        "incident" => {
            "UPDATE aureka_patient_safety.incidents SET updated_at=now() WHERE id=$1::text::uuid"
        }
        "investigation" => {
            "UPDATE aureka_patient_safety.investigations SET updated_at=now() WHERE id=$1::text::uuid"
        }
        _ => return Err(RpcError::Invalid),
    };
    if sqlx::query(sql)
        .bind(id.to_string())
        .execute(&mut **tx)
        .await?
        .rows_affected()
        != 1
    {
        return Err(RpcError::Conflict);
    }
    sqlx::query(
        "INSERT INTO aureka_patient_safety.audit_log(entity_type,entity_id,action,actor_user_id)
        VALUES($1,$2::text::uuid,$3,$4::text::uuid)",
    )
    .bind(entity)
    .bind(id.to_string())
    .bind(action)
    .bind(actor.to_string())
    .execute(&mut **tx)
    .await?;
    Ok(())
}
impl QualityRepository {
    pub async fn can_manage_safety_workflow(&self, actor: Uuid) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let result = can_manage(&c);
        tx.commit().await?;
        Ok(result)
    }
    pub async fn can_export_safety_survey(&self, actor: Uuid) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let result = c.role == "ADMIN";
        tx.commit().await?;
        Ok(result)
    }
    pub async fn reactive_fmea_save(&self, actor: Uuid, p: Value) -> Result<Uuid> {
        let incident = uuid_opt(&p, "source_incident_id")?.ok_or(RpcError::Invalid)?;
        let risk = uuid_opt(&p, "risk_register_id")?;
        let mode = required(&p, "failure_mode", 5)?;
        let effect = required(&p, "failure_effect", 5)?;
        let causes = required(&p, "causes", 5)?;
        let action = required(&p, "action_plan", 5)?;
        let owner = required(&p, "owner_name", 2)?;
        let rating_input = |key| {
            integer(&p, key)
                .filter(|n| (1..=5).contains(n))
                .map(|n| n as i32)
                .ok_or(RpcError::Invalid)
        };
        let s = rating_input("severity")?;
        let o = rating_input("occurrence")?;
        let d = rating_input("detection")?;
        let rating = recalculate_fmea(s, o, d).map_err(|_| RpcError::Invalid)?;
        let due = date(&p, "target_date")?;
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !can_manage(&c) {
            return Err(RpcError::Forbidden);
        }
        require_permission(&mut tx, &c, "incident.read.investigation_detail").await?;
        let (_room, unit, kind, incident_code) =
            incident_scope(&mut tx, actor, &c, incident).await?;
        if let Some(risk) = risk {
            require_permission(&mut tx, &c, "risk.read").await?;
            let room = sqlx::query_scalar::<_, Option<i64>>(
                "SELECT unit_id FROM aureka_risk.risk_register
                WHERE id=$1::text::uuid FOR SHARE",
            )
            .bind(risk.to_string())
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(RpcError::Forbidden)?;
            scoped(&mut tx, actor, &c, room).await?;
        }
        let exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM aureka_risk.fmea_analyses
            WHERE analysis_type='reactive' AND source_incident_id=$1::text::uuid)",
        )
        .bind(incident.to_string())
        .fetch_one(&mut *tx)
        .await?;
        if exists {
            return Err(RpcError::Conflict);
        }
        let code = optional(&p, "fmea_code")
            .map(|s| s.trim_matches(' ').to_owned())
            .filter(|s| !s.is_empty());
        let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_risk.fmea_analyses
            (fmea_code,risk_register_id,unit_name,process_name,failure_mode,failure_effect,causes,existing_controls,
            severity,occurrence,detection,rpn,priority,action_plan,owner_name,target_date,status,created_by,updated_by,
            source_data,analysis_type,source_incident_id,incident_code_snapshot)
            VALUES(coalesce($1,'FMEA-R-'||to_char(now(),'YYYY')||'-'||upper(substr(replace(gen_random_uuid()::text,'-',''),1,8))),
            $2::text::uuid,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16::text::date,'Open',
            $17::text::uuid,$17::text::uuid,jsonb_build_object('source','patient_safety_incident','incident_id',$18::text::uuid,
            'incident_code',$19::text),'reactive',$18::text::uuid,$19) RETURNING id::text")
            .bind(code).bind(risk.map(|r|r.to_string())).bind(if unit.is_empty(){"Unit tidak tercatat"}else{&unit})
            .bind(if kind.is_empty(){"Proses pelayanan"}else{&kind}).bind(mode).bind(effect).bind(causes)
            .bind(text(&p,"existing_controls").unwrap_or("")).bind(s as i16).bind(o as i16).bind(d as i16)
            .bind(rating.rpn as i16).bind(rating.priority).bind(action).bind(owner).bind(due).bind(actor.to_string())
            .bind(incident.to_string()).bind(incident_code).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        Uuid::parse_str(&key).map_err(|_| RpcError::Database)
    }
    pub async fn reactive_fmea_update_status(
        &self,
        actor: Uuid,
        id: Uuid,
        status: &str,
    ) -> Result<bool> {
        if !matches!(status, "Open" | "In Progress" | "Evaluated" | "Closed") {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !can_manage(&c) {
            return Err(RpcError::Forbidden);
        }
        require_permission(&mut tx, &c, "incident.read.investigation_detail").await?;
        let incident = sqlx::query_scalar::<_, String>(
            "SELECT source_incident_id::text FROM aureka_risk.fmea_analyses
            WHERE id=$1::text::uuid AND analysis_type='reactive'",
        )
        .bind(id.to_string())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Forbidden)?;
        let incident = Uuid::parse_str(&incident).map_err(|_| RpcError::Database)?;
        incident_scope(&mut tx, actor, &c, incident).await?;
        let n=sqlx::query("UPDATE aureka_risk.fmea_analyses SET status=$2,updated_by=$3::text::uuid,updated_at=now()
            WHERE id=$1::text::uuid AND analysis_type='reactive' AND source_incident_id=$4::text::uuid")
            .bind(id.to_string()).bind(status).bind(actor.to_string()).bind(incident.to_string()).execute(&mut *tx).await?.rows_affected();
        if n != 1 {
            return Err(RpcError::Conflict);
        }
        tx.commit().await?;
        Ok(true)
    }

    /// Anonymous survey submission. No actor identifiers stored in survey rows.
    /// A dedicated HTTP route must also omit request body/identity from logs.
    pub async fn submit_anonymous_safety_survey(&self, actor: Uuid, p: Value) -> Result<()> {
        let fields = p.as_object().ok_or(RpcError::Invalid)?;
        if fields.keys().any(|k| {
            !matches!(
                k.as_str(),
                "survey_period"
                    | "unit_name"
                    | "profession_group"
                    | "hospital_tenure"
                    | "unit_tenure"
                    | "shift_pattern"
                    | "primary_role"
                    | "direct_patient_contact"
                    | "answers"
            )
        }) {
            return Err(RpcError::Invalid);
        }
        let period = required(&p, "survey_period", 1)?;
        let unit = required(&p, "unit_name", 1)?;
        let profession = required(&p, "profession_group", 1)?;
        let answers = p
            .get("answers")
            .and_then(Value::as_object)
            .ok_or(RpcError::Invalid)?;
        // No free-text answers at this boundary: avoid indirect identification.
        if answers.len() > 100
            || answers.keys().any(|k| {
                k.is_empty()
                    || k.len() > 20
                    || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            })
            || answers.values().any(|v| {
                !v.is_null()
                    && !v.is_boolean()
                    && !v.is_number()
                    && !v
                        .as_str()
                        .is_some_and(|s| s.len() <= 3 && s.bytes().all(|b| b.is_ascii_digit()))
            })
        {
            return Err(RpcError::Invalid);
        }
        let answered = answers.values().filter(|v| !v.is_null()).count() as i32;
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let room = sqlx::query_scalar::<_, i64>(
            "SELECT id FROM public.master_rooms WHERE name=$1 AND is_active FOR SHARE",
        )
        .bind(&unit)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Invalid)?;
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        sqlx::query("INSERT INTO aureka_patient_safety.culture_responses
            (survey_period,unit_name,profession_group,hospital_tenure,unit_tenure,shift_pattern,primary_role,direct_patient_contact,
            answers,answered_item_count,identity_mode,respondent_identity_confirmed)
            VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9::text::jsonb,$10,'anonymous',false)")
            .bind(period).bind(unit).bind(profession).bind(text(&p,"hospital_tenure").unwrap_or(""))
            .bind(text(&p,"unit_tenure").unwrap_or("")).bind(text(&p,"shift_pattern").unwrap_or(""))
            .bind(text(&p,"primary_role").unwrap_or("")).bind(text(&p,"direct_patient_contact").unwrap_or(""))
            .bind(Value::Object(answers.clone()).to_string()).bind(answered).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }
}

impl QualityRepository {
    /// Public reporting candidate, not a registered route. Dedicated restricted
    /// pool and edge rate limits required. Never log the token or report payload.
    pub async fn public_submit_incident(&self, token: &str, payload: Value) -> Result<Value> {
        if !(16..=64).contains(&token.len())
            || !payload.is_object()
            || payload.to_string().len() > 16000
        {
            return Err(RpcError::Invalid);
        }
        let mut clean = serde_json::Map::new();
        for k in [
            "A1",
            "A2",
            "A3",
            "A4",
            "A7",
            "A8",
            "B1",
            "D3",
            "D6",
            "reporter_name",
            "reporter_contact",
        ] {
            if let Some(v) = payload.get(k) {
                let s = match v {
                    Value::Null => String::new(),
                    Value::String(s) => s.clone(),
                    v => v.to_string(),
                };
                clean.insert(k.to_owned(), Value::String(s.chars().take(4000).collect()));
            }
        }
        let clean = Value::Object(clean);
        required(&clean, "A1", 10)?;
        date(&clean, "A2")?.ok_or(RpcError::Invalid)?;
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "SELECT pg_advisory_xact_lock(hashtextextended('aureka.public_incident_rate_limit',0))",
        )
        .execute(&mut *tx)
        .await?;
        let (link,room)=sqlx::query_as::<_,(i64,i64)>("SELECT l.id,l.room_id
            FROM aureka_patient_safety.public_report_links l JOIN public.master_rooms r ON r.id=l.room_id
            WHERE l.token=$1 AND l.is_active AND r.is_active FOR SHARE OF l,r")
            .bind(token).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        let (recent,global)=sqlx::query_as::<_,(i64,i64)>("SELECT count(*) FILTER(WHERE link_id=$1 AND created_at>now()-interval '10 minutes'),
            count(*) FROM aureka_patient_safety.public_incident_reports WHERE created_at>now()-interval '1 hour'")
            .bind(link).fetch_one(&mut *tx).await?;
        if recent >= 5 || global >= 60 {
            return Err(RpcError::Conflict);
        }
        let reference = sqlx::query_scalar::<_, String>(
            "INSERT INTO aureka_patient_safety.public_incident_reports(link_id,room_id,payload)
            VALUES($1,$2,$3::text::jsonb) RETURNING upper(left(replace(id::text,'-',''),8))",
        )
        .bind(link)
        .bind(room)
        .bind(clean.to_string())
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(serde_json::json!({"ok":true,"reference":reference}))
    }

    pub async fn incident_improvement_trace(&self, actor: Uuid, incident: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        for p in [
            "incident.read",
            "incident.read.investigation_detail",
            "risk.read",
        ] {
            require_permission(&mut tx, &c, p).await?;
        }
        let room = sqlx::query_scalar::<_, Option<i64>>(
            "SELECT room_id FROM aureka_patient_safety.incidents
            WHERE id=$1::text::uuid FOR SHARE",
        )
        .bind(incident.to_string())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Forbidden)?;
        scoped(&mut tx, actor, &c, room).await?;
        // ADMIN/PMKP have all-room/global access by the source role contract.
        // All relation traversals are explicit, never inferred from incident text.
        let raw=sqlx::query_scalar::<_,String>("WITH i AS MATERIALIZED (
            SELECT id,room_id,incident_type,incident_date,status,(now() AT TIME ZONE 'Asia/Pontianak')::date AS today
            FROM aureka_patient_safety.incidents WHERE id=$1::text::uuid
        ), investigations AS MATERIALIZED (
            SELECT t.id,t.status FROM aureka_patient_safety.investigations t JOIN i ON i.id=t.incident_id
        ), fmea AS MATERIALIZED (
            SELECT f.id,f.risk_register_id FROM aureka_risk.fmea_analyses f JOIN i ON i.id=f.source_incident_id
            LEFT JOIN aureka_risk.risk_register r ON r.id=f.risk_register_id
            WHERE f.analysis_type='reactive' AND (f.risk_register_id IS NULL OR r.id IS NOT NULL)
        ), risks AS MATERIALIZED (
            SELECT DISTINCT r.id FROM fmea f JOIN aureka_risk.risk_register r ON r.id=f.risk_register_id
        ), plans AS MATERIALIZED (
            SELECT DISTINCT m.id FROM risks r JOIN aureka_risk.mitigation_plan_risks p ON p.risk_id=r.id
            JOIN aureka_risk.mitigation_plans m ON m.id=p.plan_id
        ), sources AS (
            SELECT 'incident'::text kind,id FROM i UNION ALL SELECT 'investigation',id FROM investigations
            UNION ALL SELECT 'fmea',id FROM fmea UNION ALL SELECT 'risk',id FROM risks UNION ALL SELECT 'mitigation',id FROM plans
        ), linked AS MATERIALIZED (
            SELECT DISTINCT a.id,a.status FROM sources s JOIN aureka_governance.action_source_links l
            ON l.source_kind=s.kind AND l.source_id=s.id AND l.unlinked_at IS NULL JOIN aureka_governance.actions a ON a.id=l.action_id
        ), evaluated AS (
            SELECT a.*,e.result,e.decision,e.evaluated_at FROM linked a LEFT JOIN LATERAL
            (SELECT result,decision,evaluated_at FROM aureka_governance.action_evaluations WHERE action_id=a.id
             ORDER BY evaluated_at DESC,id DESC LIMIT 1)e ON true
        ) SELECT jsonb_build_object('incident_id',i.id,'basis','explicit_incident_improvement_trace_v1','status',i.status,
            'investigations',(SELECT count(*) FROM investigations),'investigations_closed',(SELECT count(*) FROM investigations WHERE status='closed'),
            'reactive_fmea',(SELECT count(*) FROM fmea),'risks',(SELECT count(*) FROM risks),'mitigation_plans',(SELECT count(*) FROM plans),
            'actions',(SELECT count(*) FROM linked),'actions_evaluated',(SELECT count(*) FROM evaluated WHERE evaluated_at IS NOT NULL),
            'actions_verified_effective',(SELECT count(*) FROM evaluated WHERE status='terverifikasi' AND result='efektif' AND decision='ditutup'),
            'similar_reports',CASE WHEN i.status<>'draft' AND i.room_id IS NOT NULL AND nullif(btrim(i.incident_type),'') IS NOT NULL
            AND i.incident_date<=i.today THEN jsonb_build_object('window_days',90,
                'observed_days',least(i.incident_date+90,i.today)-i.incident_date,'window_complete',i.incident_date+90<=i.today,
                'similar_reports',(SELECT count(*) FROM aureka_patient_safety.incidents n
                    WHERE n.id<>i.id AND n.room_id=i.room_id AND lower(btrim(n.incident_type))=lower(btrim(i.incident_type))
                    AND n.status IN ('submitted','under_review','investigation','closed')
                    AND n.incident_date>i.incident_date AND n.incident_date<=least(i.incident_date+90,i.today))) ELSE NULL END)::text FROM i")
            .bind(incident.to_string()).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }

    pub async fn actionable_safety(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
        include_fmea: bool,
    ) -> Result<Value> {
        if !(2000..=2200).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        require_permission(&mut tx, &c, "incident.read").await?;
        if let Some(room) = room {
            room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        }
        let fmea = include_fmea && can_manage(&c);
        let raw=sqlx::query_scalar::<_,String>("WITH incidents AS MATERIALIZED (
            SELECT i.id,i.incident_code,i.incident_type,i.unit_name,i.incident_date,i.status,coalesce(i.submitted_at,i.created_at) reported_at,
            CASE WHEN coalesce(i.summary,'') ~* '(hampir (jatuh|terjatuh)|nyaris (jatuh|terjatuh))' THEN 'Hampir terjatuh'
                WHEN coalesce(i.summary,'') ~* '(jatuh|terjatuh)' THEN 'Kejadian terkait jatuh'
                WHEN coalesce(i.summary,'') ~* '(obat|medikasi|dosis)' THEN 'Kejadian terkait obat'
                WHEN coalesce(i.summary,'') ~* '(identitas|identifikasi|gelang)' THEN 'Kejadian terkait identifikasi'
                WHEN coalesce(i.summary,'') ~* '(spesimen|sampel)' THEN 'Kejadian terkait spesimen'
                WHEN coalesce(i.summary,'') ~* '(ular|hewan)' THEN 'Kejadian terkait lingkungan/hewan'
                WHEN coalesce(i.summary,'') ~* '(infus|kateter)' THEN 'Kejadian terkait alat/tindakan' ELSE NULL END case_category
            FROM aureka_patient_safety.incidents i WHERE ($2::bigint IS NULL OR i.room_id=$2)
            AND ($3 IN ('ADMIN','PMKP') OR i.room_id=$4 OR EXISTS(SELECT 1 FROM aureka_system.user_room_assignments a
                WHERE a.user_id=$5::text::uuid AND a.room_id=i.room_id AND a.is_active))
            AND ($3 IN ('ADMIN','PMKP','MANAGEMENT') OR i.created_by=$5::text::uuid)
            AND coalesce(i.incident_date,(i.created_at AT TIME ZONE 'Asia/Pontianak')::date)>=make_date($1,1,1)
            AND coalesce(i.incident_date,(i.created_at AT TIME ZONE 'Asia/Pontianak')::date)<make_date($1+1,1,1)
        ), latest AS (
            SELECT * FROM incidents ORDER BY (status='draft'),incident_date DESC NULLS LAST,reported_at DESC NULLS LAST,id DESC LIMIT 1
        ) SELECT jsonb_build_object('year',$1::integer,'generated_at',now(),'latest',(SELECT to_jsonb(l) FROM latest l),
            'draft_count',(SELECT count(*) FROM incidents WHERE status='draft'),'submitted_count',(SELECT count(*) FROM incidents WHERE status<>'draft'),
            'fmea_candidates',CASE WHEN $6::boolean THEN (SELECT count(*) FROM incidents i WHERE i.status<>'draft'
                AND NOT EXISTS(SELECT 1 FROM aureka_risk.fmea_analyses f WHERE f.analysis_type='reactive' AND f.source_incident_id=i.id))
                ELSE NULL END)::text")
            .bind(year).bind(room).bind(&c.role).bind(c.primary).bind(actor.to_string()).bind(fmea).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
}

impl QualityRepository {
    /// Direct-table incident write replacement. Patient identity linking is a
    /// separate restricted workflow; this method cannot modify patient_index_id.
    pub async fn save_safety_incident(&self, actor: Uuid, p: Value) -> Result<Uuid> {
        let id = uuid_opt(&p, "id")?;
        let room = integer(&p, "room_id")
            .filter(|r| *r > 0)
            .ok_or(RpcError::Invalid)?;
        let day = date(&p, "incident_date")?;
        let kind = required(&p, "incident_type", 1)?;
        let summary = required(&p, "summary", 1)?;
        let status = text(&p, "status").unwrap_or("draft");
        if !matches!(
            status,
            "draft" | "submitted" | "under_review" | "investigation" | "closed"
        ) {
            return Err(RpcError::Invalid);
        }
        let form = object(&p, "form_data")?;
        if form.len() > 65536 {
            return Err(RpcError::Invalid);
        }
        let time = optional(&p, "incident_time");
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        let unit = sqlx::query_scalar::<_, String>(
            "SELECT name FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
        )
        .bind(room)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Conflict)?;
        let key = if let Some(id) = id {
            let (creator,old_status,old_room)=sqlx::query_as::<_,(String,String,Option<i64>)>(
                "SELECT created_by::text,status,room_id FROM aureka_patient_safety.incidents WHERE id=$1::text::uuid FOR UPDATE")
                .bind(id.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
            scoped(&mut tx, actor, &c, old_room).await?;
            if !can_manage(&c)
                && (creator != actor.to_string()
                    || old_status != "draft"
                    || !matches!(status, "draft" | "submitted")
                    || old_room != Some(room))
            {
                return Err(RpcError::Forbidden);
            }
            if old_status == "closed" && status == "draft" {
                return Err(RpcError::Conflict);
            }
            let n=sqlx::query("UPDATE aureka_patient_safety.incidents SET room_id=$2,unit_name=$3,
                incident_date=$4::text::date,incident_time=$5::text::time,incident_type=$6,summary=$7,status=$8,form_data=$9::text::jsonb,
                submitted_at=CASE WHEN $8='submitted' THEN coalesce(submitted_at,now()) ELSE submitted_at END WHERE id=$1::text::uuid")
                .bind(id.to_string()).bind(room).bind(unit).bind(day).bind(time).bind(kind).bind(summary).bind(status).bind(form)
                .execute(&mut *tx).await?.rows_affected();
            if n != 1 {
                return Err(RpcError::Conflict);
            }
            id
        } else {
            if !matches!(status, "draft" | "submitted") {
                return Err(RpcError::Invalid);
            }
            let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_patient_safety.incidents
                (room_id,unit_name,incident_date,incident_time,incident_type,summary,status,form_data,created_by,submitted_at)
                VALUES($1,$2,$3::text::date,$4::text::time,$5,$6,$7,$8::text::jsonb,$9::text::uuid,
                CASE WHEN $7='submitted' THEN now() ELSE NULL END) RETURNING id::text")
                .bind(room).bind(unit).bind(day).bind(time).bind(kind).bind(summary).bind(status).bind(form).bind(actor.to_string())
                .fetch_one(&mut *tx).await?;
            Uuid::parse_str(&key).map_err(|_| RpcError::Database)?
        };
        touch_and_audit(
            &mut tx,
            actor,
            "incident",
            key,
            if id.is_some() { "UPDATE" } else { "INSERT" },
        )
        .await?;
        tx.commit().await?;
        Ok(key)
    }
    /// Direct-table investigation write replacement. A report must already have
    /// been submitted, and one investigation per incident is enforced by the DB.
    pub async fn save_safety_investigation(&self, actor: Uuid, p: Value) -> Result<Uuid> {
        let id = uuid_opt(&p, "id")?;
        let incident = uuid_opt(&p, "incident_id")?.ok_or(RpcError::Invalid)?;
        let status = text(&p, "status").unwrap_or("draft");
        if !matches!(status, "draft" | "active" | "action_planned" | "closed") {
            return Err(RpcError::Invalid);
        }
        let form = object(&p, "form_data")?;
        if form.len() > 65536 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !can_manage(&c) {
            return Err(RpcError::Forbidden);
        }
        require_permission(&mut tx, &c, "incident.read.investigation_detail").await?;
        incident_scope(&mut tx, actor, &c, incident).await?;
        let key = if let Some(id) = id {
            let n=sqlx::query("UPDATE aureka_patient_safety.investigations SET status=$3,form_data=$4::text::jsonb,
                completed_at=CASE WHEN $3='closed' THEN coalesce(completed_at,now()) ELSE NULL END
                WHERE id=$1::text::uuid AND incident_id=$2::text::uuid")
                .bind(id.to_string()).bind(incident.to_string()).bind(status).bind(form).execute(&mut *tx).await?.rows_affected();
            if n != 1 {
                return Err(RpcError::Conflict);
            }
            id
        } else {
            if !matches!(status, "draft" | "active") {
                return Err(RpcError::Invalid);
            }
            let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_patient_safety.investigations
                (incident_id,status,form_data,created_by) VALUES($1::text::uuid,$2,$3::text::jsonb,$4::text::uuid) RETURNING id::text")
                .bind(incident.to_string()).bind(status).bind(form).bind(actor.to_string()).fetch_one(&mut *tx).await?;
            Uuid::parse_str(&key).map_err(|_| RpcError::Database)?
        };
        touch_and_audit(
            &mut tx,
            actor,
            "investigation",
            key,
            if id.is_some() { "UPDATE" } else { "INSERT" },
        )
        .await?;
        tx.commit().await?;
        Ok(key)
    }
}
