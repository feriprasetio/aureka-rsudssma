//! OPPE and FPPE transaction candidates. Named performance information is restricted.
//! The clinical evidence snapshot and FPPE competency summary must be assembled by
//! a trusted server workflow, never passed through directly from public clients.
use super::canonical_encounter::require;
use super::governance_rpc::{Caller, me};
use super::*;
use aureka_engine::{catalog_workflow as guard, oppe_score};
const OPPE_FIELDS: &[&str] = &[
    "room_id",
    "staff_id",
    "staff_key",
    "staff_identifier",
    "staff_name",
    "profession",
    "period_year",
    "period_quarter",
    "behavior_json",
    "professionalism_json",
    "clinical_snapshot_json",
    "source_records_count",
    "evaluator_name",
    "evaluator_role",
    "assessment_notes",
    "development_plan",
];
const FPPE_FIELDS: &[&str] = &[
    "room_id",
    "staff_id",
    "staff_code_snapshot",
    "staff_name_snapshot",
    "profession_snapshot",
    "position_snapshot",
    "unit_snapshot",
    "evaluation_type",
    "trigger_reason",
    "trigger_detail",
    "period_start",
    "period_end",
    "scope_text",
    "form_json",
    "summary_json",
    "review_note",
];

fn manage(c: &Caller) -> bool {
    matches!(c.role.as_str(), "ADMIN" | "PMKP")
}
async fn manager(tx: &mut Transaction<'_, Postgres>, actor: Uuid) -> Result<Caller> {
    let c = me(tx, actor).await?;
    if !manage(&c) {
        return Err(RpcError::Forbidden);
    }
    require(tx, &c, "hr.read.performance").await?;
    Ok(c)
}
fn event_type(old: Option<&str>, next: &str) -> &'static str {
    match old {
        None => "created",
        Some("draft") if next == "draft" => "draft_saved",
        Some(s) if s == next => "updated",
        _ => match next {
            "draft" => "draft_saved",
            "submitted" => "submitted",
            "validated" => "validated",
            "reopened" => "reopened",
            "archived" => "archived",
            _ => "updated",
        },
    }
}
fn event_sql(fppe: bool) -> &'static str {
    if fppe {
        "INSERT INTO aureka_quality.oppe_fppe_evaluation_events
        (evaluation_id,event_type,from_status,to_status,actor_id,summary_snapshot_json)
        SELECT id,$2,$3,status,$4::text::uuid,summary_json FROM aureka_quality.oppe_fppe_evaluations WHERE id=$1::text::uuid"
    } else {
        "INSERT INTO aureka_quality.oppe_assessment_events
        (assessment_id,event_type,from_status,to_status,actor_id,source_records_count,score_snapshot_json)
        SELECT id,$2,$3,status,$4::text::uuid,source_records_count,score_json FROM aureka_quality.oppe_assessments WHERE id=$1::text::uuid"
    }
}
async fn log_event(
    tx: &mut Transaction<'_, Postgres>,
    fppe: bool,
    actor: Uuid,
    id: &str,
    old: Option<&str>,
    next: &str,
) -> Result<()> {
    if sqlx::query(event_sql(fppe))
        .bind(id)
        .bind(event_type(old, next))
        .bind(old)
        .bind(actor.to_string())
        .execute(&mut **tx)
        .await?
        .rows_affected()
        != 1
    {
        return Err(RpcError::Conflict);
    }
    Ok(())
}
async fn roster(
    tx: &mut Transaction<'_, Postgres>,
    staff: Uuid,
    room: i64,
) -> Result<(Value, Vec<Value>)> {
    let raw = sqlx::query_scalar::<_, String>(
        "SELECT to_jsonb(d)::text FROM aureka_quality.staff_directory d
        WHERE id=$1::text::uuid AND directory_status='available' FOR SHARE",
    )
    .bind(staff.to_string())
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(RpcError::Conflict)?;
    let rows=sqlx::query_scalar::<_,String>("SELECT to_jsonb(a)::text FROM aureka_quality.staff_team_assignments a
        WHERE staff_id=$1::text::uuid AND room_id=$2 AND assignment_status='active' AND is_locked FOR SHARE")
        .bind(staff.to_string()).bind(room).fetch_all(&mut **tx).await?;
    if rows.is_empty() {
        return Err(RpcError::Forbidden);
    }
    let staff = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
    let assignments = rows
        .into_iter()
        .map(|s| serde_json::from_str(&s).map_err(|_| RpcError::Database))
        .collect::<Result<Vec<_>>>()?;
    Ok((staff, assignments))
}
fn defaults(fppe: bool) -> Value {
    if fppe {
        serde_json::json!({"status":"draft","profession_snapshot":"","position_snapshot":"","unit_snapshot":"",
        "evaluation_type":"initial","trigger_reason":"","trigger_detail":"","scope_text":"","form_json":{},"summary_json":{},"review_note":""})
    } else {
        serde_json::json!({"status":"draft","behavior_json":[],"professionalism_json":[],"clinical_snapshot_json":[],
        "score_json":{},"source_records_count":0,"evaluator_name":"","evaluator_role":"","assessment_notes":"","development_plan":""})
    }
}
fn oppe_score_from_snapshot(p: &mut Value) -> Result<()> {
    let behavior: Vec<oppe_score::ManualItem> =
        serde_json::from_value(p["behavior_json"].clone()).map_err(|_| RpcError::Invalid)?;
    let professionalism: Vec<oppe_score::ManualItem> =
        serde_json::from_value(p["professionalism_json"].clone()).map_err(|_| RpcError::Invalid)?;
    let clinical: Vec<oppe_score::ClinicalItem> =
        serde_json::from_value(p["clinical_snapshot_json"].clone())
            .map_err(|_| RpcError::Invalid)?;
    let quarter = integer(p, "period_quarter")
        .filter(|n| (1..=4).contains(n))
        .ok_or(RpcError::Invalid)? as i32;
    if behavior.len() > 1000 || professionalism.len() > 1000 || clinical.len() > 1000 {
        return Err(RpcError::Invalid);
    }
    let allowed = |i: &oppe_score::ManualItem| {
        matches!(
            i.status.as_str(),
            "good" | "needs_review" | "pending" | "not_applicable" | "insufficient_data"
        )
    };
    if !behavior.iter().all(allowed) || !professionalism.iter().all(allowed) {
        return Err(RpcError::Invalid);
    }
    let mut b = HashSet::new();
    let mut p_ids = HashSet::new();
    let mut c = HashSet::new();
    if behavior.iter().any(|i| i.id.is_empty() || !b.insert(&i.id))
        || professionalism
            .iter()
            .any(|i| i.id.is_empty() || !p_ids.insert(&i.id))
        || clinical
            .iter()
            .any(|i| i.profile_id.is_empty() || !c.insert(&i.profile_id))
    {
        return Err(RpcError::Invalid);
    }
    p["score_json"] = serde_json::to_value(oppe_score::build(
        &behavior,
        &professionalism,
        &clinical,
        quarter,
    ))
    .map_err(|_| RpcError::Invalid)?;
    Ok(())
}
const OPPE_SAVE:&str="WITH v AS (SELECT * FROM jsonb_populate_record(NULL::aureka_quality.oppe_assessments,$1::text::jsonb))
    INSERT INTO aureka_quality.oppe_assessments AS a
    (id,room_id,staff_id,staff_key,staff_identifier,staff_name,profession,period_year,period_quarter,status,
    behavior_json,professionalism_json,clinical_snapshot_json,score_json,source_records_count,evaluator_name,evaluator_role,
    assessment_notes,development_plan,submitted_at,validated_by,validated_at,created_by,updated_by)
    SELECT coalesce($2::text::uuid,gen_random_uuid()),room_id,staff_id,staff_key,staff_identifier,staff_name,profession,period_year,period_quarter,status,
    behavior_json,professionalism_json,clinical_snapshot_json,score_json,source_records_count,evaluator_name,evaluator_role,
    assessment_notes,development_plan,submitted_at,validated_by,validated_at,created_by,updated_by FROM v
    ON CONFLICT(id) DO UPDATE SET staff_key=excluded.staff_key,staff_identifier=excluded.staff_identifier,staff_name=excluded.staff_name,
    profession=excluded.profession,period_year=excluded.period_year,period_quarter=excluded.period_quarter,status=excluded.status,
    behavior_json=excluded.behavior_json,professionalism_json=excluded.professionalism_json,clinical_snapshot_json=excluded.clinical_snapshot_json,
    score_json=excluded.score_json,source_records_count=excluded.source_records_count,evaluator_name=excluded.evaluator_name,
    evaluator_role=excluded.evaluator_role,assessment_notes=excluded.assessment_notes,development_plan=excluded.development_plan,
    submitted_at=excluded.submitted_at,validated_by=excluded.validated_by,validated_at=excluded.validated_at,
    updated_by=excluded.updated_by,updated_at=now() WHERE a.updated_at=$3::text::timestamptz RETURNING to_jsonb(a)::text";
const FPPE_SAVE:&str="WITH v AS (SELECT * FROM jsonb_populate_record(NULL::aureka_quality.oppe_fppe_evaluations,$1::text::jsonb))
    INSERT INTO aureka_quality.oppe_fppe_evaluations AS a
    (id,room_id,staff_id,staff_code_snapshot,staff_name_snapshot,profession_snapshot,position_snapshot,unit_snapshot,evaluation_type,
    trigger_reason,trigger_detail,period_start,period_end,scope_text,status,form_json,summary_json,review_note,submitted_at,
    validated_by,validated_at,created_by,updated_by)
    SELECT coalesce($2::text::uuid,gen_random_uuid()),room_id,staff_id,staff_code_snapshot,staff_name_snapshot,profession_snapshot,position_snapshot,
    unit_snapshot,evaluation_type,trigger_reason,trigger_detail,period_start,period_end,scope_text,status,form_json,summary_json,review_note,
    submitted_at,validated_by,validated_at,created_by,updated_by FROM v
    ON CONFLICT(id) DO UPDATE SET staff_code_snapshot=excluded.staff_code_snapshot,staff_name_snapshot=excluded.staff_name_snapshot,
    profession_snapshot=excluded.profession_snapshot,position_snapshot=excluded.position_snapshot,unit_snapshot=excluded.unit_snapshot,
    evaluation_type=excluded.evaluation_type,trigger_reason=excluded.trigger_reason,trigger_detail=excluded.trigger_detail,
    period_start=excluded.period_start,period_end=excluded.period_end,scope_text=excluded.scope_text,status=excluded.status,form_json=excluded.form_json,
    summary_json=excluded.summary_json,review_note=excluded.review_note,submitted_at=excluded.submitted_at,validated_by=excluded.validated_by,
    validated_at=excluded.validated_at,updated_by=excluded.updated_by,updated_at=now()
    WHERE a.updated_at=$3::text::timestamptz RETURNING to_jsonb(a)::text";
impl QualityRepository {
    pub async fn can_manage_oppe(&self, actor: Uuid) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let allowed = manage(&c);
        tx.commit().await?;
        Ok(allowed)
    }
    /// Draft edit and status transition. Evidence is a trusted server snapshot.
    /// Never route this method directly to arbitrary client evidence JSON.
    pub async fn save_performance_assessment(
        &self,
        actor: Uuid,
        fppe: bool,
        id: Option<Uuid>,
        expected: Option<&str>,
        input: Value,
    ) -> Result<Value> {
        if id.is_some() != expected.is_some() || input.to_string().len() > 2_000_000 {
            return Err(RpcError::Invalid);
        }
        let fields = input.as_object().ok_or(RpcError::Invalid)?;
        let allowed = if fppe { FPPE_FIELDS } else { OPPE_FIELDS };
        if fields
            .keys()
            .any(|k| k != "status" && !allowed.contains(&k.as_str()))
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = manager(&mut tx, actor).await?;
        let old = if let Some(id) = id {
            let sql = if fppe {
                "SELECT to_jsonb(a)::text FROM aureka_quality.oppe_fppe_evaluations a WHERE id=$1::text::uuid AND updated_at=$2::text::timestamptz FOR UPDATE"
            } else {
                "SELECT to_jsonb(a)::text FROM aureka_quality.oppe_assessments a WHERE id=$1::text::uuid AND updated_at=$2::text::timestamptz FOR UPDATE"
            };
            let raw = sqlx::query_scalar::<_, String>(sql)
                .bind(id.to_string())
                .bind(expected)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(RpcError::Conflict)?;
            Some(serde_json::from_str::<Value>(&raw).map_err(|_| RpcError::Database)?)
        } else {
            None
        };
        let old_status = old.as_ref().and_then(|o| text(o, "status"));
        let mut next = old.clone().unwrap_or_else(|| defaults(fppe));
        if old_status.is_some_and(|s| matches!(s, "submitted" | "validated"))
            && fields
                .keys()
                .any(|k| k != "status" && !(fppe && k == "review_note"))
        {
            return Err(RpcError::Conflict);
        }
        for (k, v) in fields {
            next[k.as_str()] = v.clone();
        }
        let room = integer(&next, "room_id")
            .filter(|n| *n > 0)
            .ok_or(RpcError::Invalid)?;
        let staff = id_from(&next, "staff_id")?;
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        let active = sqlx::query_scalar::<_, String>(
            "SELECT name FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
        )
        .bind(room)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Conflict)?;
        if let Some(old) = &old {
            if integer(old, "room_id") != Some(room)
                || text(old, "staff_id") != Some(staff.to_string().as_str())
            {
                return Err(RpcError::Conflict);
            }
        }
        let status = text(&next, "status").ok_or(RpcError::Invalid)?.to_owned();
        let who = actor.to_string();
        if old.is_none() {
            next["created_by"] = Value::String(who.clone());
        }
        next["updated_by"] = Value::String(who.clone());
        let now = sqlx::query_scalar::<_, String>("SELECT now()::text")
            .fetch_one(&mut *tx)
            .await?;
        if status == "submitted" {
            next["submitted_at"] = Value::String(now.clone());
        }
        if status == "validated" {
            next["validated_by"] = Value::String(who.clone());
            next["validated_at"] = Value::String(now);
        } else {
            next["validated_by"] = Value::Null;
            next["validated_at"] = Value::Null;
        }
        let edit = old.is_none() || matches!(status.as_str(), "draft" | "submitted");
        let (directory, assignments) = if edit {
            let (d, a) = roster(&mut tx, staff, room).await?;
            (Some(d), a)
        } else {
            (None, vec![])
        };
        if fppe {
            if let Some(d) = &directory {
                for (snapshot, master) in [
                    ("staff_code_snapshot", "employee_code"),
                    ("staff_name_snapshot", "display_name"),
                    ("position_snapshot", "position_title"),
                ] {
                    next[snapshot] = d[master].clone();
                }
                next["unit_snapshot"] = Value::String(active);
            }
            for k in ["form_json", "summary_json"] {
                if !next[k].is_object() {
                    return Err(RpcError::Invalid);
                }
            }
            let start = date(&next, "period_start")?;
            let end = date(&next, "period_end")?;
            if start.as_ref().zip(end.as_ref()).is_some_and(|(a, b)| a > b) {
                return Err(RpcError::Invalid);
            }
            guard::guard_oppe_fppe_evaluation_transition(
                old.as_ref(),
                &mut next,
                &who,
                directory.as_ref(),
                &assignments,
            )
            .map_err(|_| RpcError::Invalid)?;
        } else {
            if let Some(d) = &directory {
                next["staff_identifier"] = d["employee_code"].clone();
                next["staff_name"] = d["display_name"].clone();
                next["profession"] = d["profession_group"].clone();
                next["staff_key"] = Value::String(staff.to_string());
            }
            if edit {
                oppe_score_from_snapshot(&mut next)?;
            }
            guard::guard_oppe_assessment_transition(old.as_ref(), &mut next, &who)
                .map_err(|_| RpcError::Invalid)?;
        }
        let raw = sqlx::query_scalar::<_, String>(if fppe { FPPE_SAVE } else { OPPE_SAVE })
            .bind(next.to_string())
            .bind(id.map(|id| id.to_string()))
            .bind(expected)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(RpcError::Conflict)?;
        let saved: Value = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        let key = text(&saved, "id").ok_or(RpcError::Database)?;
        log_event(&mut tx, fppe, actor, key, old_status, &status).await?;
        tx.commit().await?;
        Ok(saved)
    }
    pub async fn save_oppe_indicator_rule(
        &self,
        actor: Uuid,
        profile: Uuid,
        p: Value,
    ) -> Result<Uuid> {
        if !p.is_object() {
            return Err(RpcError::Invalid);
        }
        let status = text(&p, "status").unwrap_or("draft");
        let eligible = p["is_oppe_eligible"].as_bool().unwrap_or(false);
        let profession = text(&p, "profession_label").unwrap_or("");
        let responsibility = text(&p, "responsibility_field").unwrap_or("");
        let method = text(&p, "measurement_method").unwrap_or("manual_review");
        let criticality = text(&p, "criticality").unwrap_or("standard");
        let minimum = integer(&p, "minimum_observations").unwrap_or(5);
        if !matches!(status, "draft" | "active" | "retired")
            || !matches!(
                method,
                "numerator_denominator" | "option_response" | "numeric_target" | "manual_review"
            )
            || !matches!(criticality, "standard" | "high" | "critical")
            || !(1..=5000).contains(&minimum)
            || (status == "active"
                && (!eligible || profession.trim().is_empty() || responsibility.trim().is_empty()))
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = manager(&mut tx, actor).await?;
        let (room,year)=sqlx::query_as::<_,(i64,i32)>("SELECT room_id,profile_year FROM aureka_quality.indicator_profiles
            WHERE id=$1::text::uuid AND ($2<>'active' OR (is_active AND status='published')) FOR SHARE")
            .bind(profile.to_string()).bind(status).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.oppe_indicator_rules
            (profile_id,room_id,profile_year,is_oppe_eligible,profession_label,responsibility_field,measurement_method,minimum_observations,
            criticality,status,notes,created_by,updated_by)
            VALUES($1::text::uuid,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12::text::uuid,$12::text::uuid)
            ON CONFLICT(profile_id) DO UPDATE SET is_oppe_eligible=excluded.is_oppe_eligible,profession_label=excluded.profession_label,
            responsibility_field=excluded.responsibility_field,measurement_method=excluded.measurement_method,minimum_observations=excluded.minimum_observations,
            criticality=excluded.criticality,status=excluded.status,notes=excluded.notes,updated_by=excluded.updated_by,updated_at=now() RETURNING id::text")
            .bind(profile.to_string()).bind(room).bind(year).bind(eligible).bind(profession).bind(responsibility).bind(method)
            .bind(minimum as i32).bind(criticality).bind(status).bind(text(&p,"notes").unwrap_or("")).bind(actor.to_string()).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        Uuid::parse_str(&key).map_err(|_| RpcError::Database)
    }
}
fn id_from(v: &Value, key: &str) -> Result<Uuid> {
    text(v, key)
        .and_then(|s| Uuid::parse_str(s).ok())
        .filter(|u| !u.is_nil())
        .ok_or(RpcError::Invalid)
}
