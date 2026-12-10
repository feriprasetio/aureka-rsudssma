//! Scoped clinical audit writes and dictionary expansion candidates.
//! No public route; never expose identifiable records without session-bound authorization.
use super::governance_rpc::{Caller, me};
use super::*;
use aureka_engine::{
    catalog_rules::nara_normalize_diagnosis,
    clinical_diagnoses::{self, DiagnosisTerm},
    clinical_pathway_audit,
};

async fn permit(tx: &mut Transaction<'_, Postgres>, c: &Caller, key: &str) -> Result<()> {
    let ok=sqlx::query_scalar::<_,bool>("SELECT granted FROM aureka_governance.role_permissions WHERE role_code=$1 AND permission=$2 FOR SHARE")
        .bind(&c.role).bind(key).fetch_optional(&mut **tx).await?.unwrap_or(false);
    if ok { Ok(()) } else { Err(RpcError::Forbidden) }
}
fn uuid_opt(p: &Value, key: &str) -> Result<Option<String>> {
    optional(p, key)
        .map(|s| {
            Uuid::parse_str(&s)
                .map(|u| u.to_string())
                .map_err(|_| RpcError::Invalid)
        })
        .transpose()
}
fn json(v: &Value) -> String {
    v.to_string()
}
async fn source_patient(
    tx: &mut Transaction<'_, Postgres>,
    room: i64,
    source: Option<&str>,
    patient: Option<&str>,
) -> Result<()> {
    if let Some(source) = source {
        let (actual, linked) = sqlx::query_as::<_, (i64, Option<String>)>(
            "SELECT room_id,patient_index_id::text
            FROM aureka_quality.quality_records WHERE id=$1::text::uuid AND status<>'archived'
            AND archived_at IS NULL AND measurement_grain='patient_episode' FOR SHARE",
        )
        .bind(source)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(RpcError::Forbidden)?;
        if actual != room || patient.is_some_and(|p| linked.as_deref() != Some(p)) {
            return Err(RpcError::Forbidden);
        }
    } else if patient.is_some() {
        return Err(RpcError::Forbidden);
    }
    Ok(())
}
async fn staff_changes(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    room: i64,
    entity: &str,
    id: &str,
    changes: &Value,
) -> Result<()> {
    let changes = changes.as_object().ok_or(RpcError::Invalid)?;
    if changes.len() > 200 {
        return Err(RpcError::Invalid);
    }
    for (key, staff) in changes {
        if key.len() > 200
            || !(if entity == "clinical_death_audit" {
                key == "dpjp"
            } else {
                key.starts_with("ppa:") || key.starts_with("performer:")
            })
        {
            return Err(RpcError::Invalid);
        }
        let staff = match staff {
            Value::Null => None,
            Value::String(s) => Some(Uuid::parse_str(s).map_err(|_| RpcError::Invalid)?),
            _ => return Err(RpcError::Invalid),
        };
        if let Some(staff) = staff {
            let locked=sqlx::query_scalar::<_,String>("SELECT a.id::text FROM aureka_quality.staff_team_assignments a
                JOIN aureka_quality.staff_directory d ON d.id=a.staff_id WHERE a.staff_id=$1::text::uuid AND a.room_id=$2
                AND a.assignment_status='active' AND a.is_locked AND d.directory_status='available' LIMIT 1 FOR SHARE OF a,d")
                .bind(staff.to_string()).bind(room).fetch_optional(&mut **tx).await?;
            if locked.is_none() {
                return Err(RpcError::Forbidden);
            }
        }
        sqlx::query("DELETE FROM aureka_quality.staff_entity_attributions WHERE entity_type=$1 AND entity_id=$2::text::uuid AND field_key=$3")
            .bind(entity).bind(id).bind(key).execute(&mut **tx).await?;
        if let Some(staff) = staff {
            sqlx::query("INSERT INTO aureka_quality.staff_entity_attributions(entity_type,entity_id,staff_id,field_key,attribution_type,created_by,updated_by)
                VALUES($1,$2::text::uuid,$3::text::uuid,$4,$5,$6::text::uuid,$6::text::uuid)")
                .bind(entity).bind(id).bind(staff.to_string()).bind(key)
                .bind(if entity=="clinical_death_audit"||key.starts_with("ppa:"){"responsible_provider"}else{"involved_person"})
                .bind(actor.to_string()).execute(&mut **tx).await?;
        }
    }
    Ok(())
}

impl QualityRepository {
    pub async fn save_clinical_audit(
        &self,
        actor: Uuid,
        kind: &str,
        id: Option<Uuid>,
        expected: Option<&str>,
        mut p: Value,
        changes: Value,
    ) -> Result<Value> {
        if id.is_some() != expected.is_some()
            || !p.is_object()
            || !changes.is_object()
            || p.to_string().len() > 2_000_000
        {
            return Err(RpcError::Invalid);
        }
        let room = integer(&p, "room_id")
            .filter(|n| *n > 0)
            .ok_or(RpcError::Invalid)?;
        let status = text(&p, "status").unwrap_or("draft").to_owned();
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        permit(&mut tx, &c, "patient.read.clinical_detail").await?;
        permit(&mut tx, &c, "patient.read.identifiable").await?;
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        let unit = sqlx::query_scalar::<_, String>(
            "SELECT name FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
        )
        .bind(room)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Conflict)?;
        let management = matches!(c.role.as_str(), "ADMIN" | "PMKP");
        if status == "validated" && !management {
            return Err(RpcError::Forbidden);
        }
        if id.is_none() && !matches!(status.as_str(), "draft" | "submitted") {
            return Err(RpcError::Invalid);
        }
        p["status"] = Value::String(status.clone());
        let (entity, saved) = match kind {
            "pathway" => {
                if !matches!(
                    status.as_str(),
                    "draft" | "submitted" | "validated" | "archived"
                ) {
                    return Err(RpcError::Invalid);
                }
                let code = text(&p, "template_code")
                    .ok_or(RpcError::Invalid)?
                    .to_owned();
                let source = uuid_opt(&p, "source_quality_record_id")?;
                let patient = uuid_opt(&p, "patient_index_id")?;
                source_patient(&mut tx, room, source.as_deref(), patient.as_deref()).await?;
                let (snapshot, name, version) = if let Some(id) = id {
                    let (old_room,creator,old_status,old_code,name,version,snapshot,old_source,old_patient)=
                        sqlx::query_as::<_,(i64,String,String,String,String,i32,String,Option<String>,Option<String>)>(
                        "SELECT room_id,created_by::text,status,template_code,template_name,template_version,template_snapshot::text,
                        source_quality_record_id::text,patient_index_id::text FROM aureka_quality.clinical_pathway_audits
                        WHERE id=$1::text::uuid AND updated_at=$2::text::timestamptz FOR UPDATE")
                        .bind(id.to_string()).bind(expected).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
                    room_access(&mut tx, actor, &c.role, c.primary, old_room).await?;
                    if (!management && creator != actor.to_string())
                        || old_room != room
                        || old_code != code
                        || old_source != source
                        || old_patient != patient
                        || matches!(old_status.as_str(), "validated" | "archived")
                    {
                        return Err(RpcError::Forbidden);
                    }
                    (
                        serde_json::from_str::<Value>(&snapshot).map_err(|_| RpcError::Database)?,
                        name,
                        version,
                    )
                } else {
                    let (raw,name,version)=sqlx::query_as::<_,(String,String,i32)>("SELECT template_json::text,name,version
                        FROM aureka_quality.clinical_pathway_templates WHERE code=$1 AND status='published' FOR SHARE")
                        .bind(&code).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
                    (
                        serde_json::from_str::<Value>(&raw).map_err(|_| RpcError::Database)?,
                        name,
                        version,
                    )
                };
                for k in [
                    "clinical_data",
                    "inclusion_json",
                    "answers_json",
                    "selected_items_json",
                    "ppa_names",
                ] {
                    if p[k].is_null() {
                        p[k] = serde_json::json!({});
                    }
                    if !p[k].is_object() {
                        return Err(RpcError::Invalid);
                    }
                }
                if p["additional_phases_json"].is_null() {
                    p["additional_phases_json"] = serde_json::json!([]);
                }
                if p["variations_json"].is_null() {
                    p["variations_json"] = serde_json::json!({"items":[],"reviewed":false});
                }
                let calculation = clinical_pathway_audit::recalculate(
                    &snapshot,
                    &p["selected_items_json"],
                    &p["answers_json"],
                    &p["inclusion_json"],
                    &p["additional_phases_json"],
                    &p["variations_json"],
                )
                .map_err(|_| RpcError::Invalid)?;
                p["template_snapshot"] = snapshot;
                p["template_name"] = Value::String(name);
                p["template_version"] = serde_json::json!(version);
                p["unit_name"] = Value::String(unit.clone());
                p["calculation_json"] = calculation;
                let key=sqlx::query_scalar::<_,String>("WITH v AS (SELECT * FROM jsonb_populate_record(NULL::aureka_quality.clinical_pathway_audits,$1::text::jsonb))
                    INSERT INTO aureka_quality.clinical_pathway_audits AS a
                    (id,room_id,patient_index_id,source_quality_record_id,template_code,template_name,template_version,template_snapshot,
                    patient_name,medical_record_no,sex,date_of_birth,admission_date,discharge_date,unit_name,dpjp,ppa_names,clinical_data,
                    selected_items_json,additional_phases_json,inclusion_json,answers_json,variations_json,calculation_json,status,created_by,updated_by,validated_by,validated_at)
                    SELECT coalesce($2::text::uuid,gen_random_uuid()),room_id,patient_index_id,source_quality_record_id,template_code,template_name,
                    template_version,template_snapshot,patient_name,coalesce(medical_record_no,''),coalesce(sex,''),date_of_birth,
                    admission_date,discharge_date,unit_name,coalesce(dpjp,''),ppa_names,clinical_data,selected_items_json,additional_phases_json,
                    inclusion_json,answers_json,variations_json,calculation_json,status,$3::text::uuid,$3::text::uuid,
                    CASE WHEN status='validated' THEN $3::text::uuid END,CASE WHEN status='validated' THEN now() END FROM v
                    ON CONFLICT(id) DO UPDATE SET patient_name=excluded.patient_name,medical_record_no=excluded.medical_record_no,
                    sex=excluded.sex,date_of_birth=excluded.date_of_birth,admission_date=excluded.admission_date,discharge_date=excluded.discharge_date,
                    unit_name=excluded.unit_name,dpjp=excluded.dpjp,ppa_names=excluded.ppa_names,clinical_data=excluded.clinical_data,
                    selected_items_json=excluded.selected_items_json,additional_phases_json=excluded.additional_phases_json,
                    inclusion_json=excluded.inclusion_json,answers_json=excluded.answers_json,variations_json=excluded.variations_json,
                    calculation_json=excluded.calculation_json,status=excluded.status,updated_by=excluded.updated_by,updated_at=now(),
                    validated_by=excluded.validated_by,validated_at=excluded.validated_at
                    WHERE a.updated_at=$4::text::timestamptz RETURNING to_jsonb(a)::text")
                    .bind(json(&p)).bind(id.map(|i|i.to_string())).bind(actor.to_string()).bind(expected)
                    .fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
                ("clinical_pathway_audit", key)
            }
            "death" => {
                if !matches!(
                    status.as_str(),
                    "draft" | "submitted" | "validated" | "reopened" | "archived"
                ) {
                    return Err(RpcError::Invalid);
                }
                let source = uuid_opt(&p, "source_record_id")?;
                source_patient(&mut tx, room, source.as_deref(), None).await?;
                for k in ["episode_snapshot", "criteria_snapshot", "review_json"] {
                    if !p[k].is_object() {
                        return Err(RpcError::Invalid);
                    }
                }
                if let Some(id) = id {
                    let (old_room,creator,old_status,old_source)=sqlx::query_as::<_,(i64,String,String,Option<String>)>(
                        "SELECT room_id,created_by::text,status,source_record_id::text FROM aureka_quality.clinical_death_audits
                        WHERE id=$1::text::uuid AND updated_at=$2::text::timestamptz FOR UPDATE")
                        .bind(id.to_string()).bind(expected).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
                    room_access(&mut tx, actor, &c.role, c.primary, old_room).await?;
                    if old_room != room
                        || old_source != source
                        || (!management && creator != actor.to_string())
                        || old_status == "archived"
                        || (old_status == "validated" && (!management || status != "reopened"))
                    {
                        return Err(RpcError::Forbidden);
                    }
                }
                let raw=sqlx::query_scalar::<_,String>("WITH v AS (SELECT * FROM jsonb_populate_record(NULL::aureka_quality.clinical_death_audits,$1::text::jsonb))
                    INSERT INTO aureka_quality.clinical_death_audits AS a
                    (id,room_id,source_record_id,source_subject_key,audit_type,review_period,episode_snapshot,criteria_snapshot,review_json,
                    overall_care_score,care_issue_identified,contribution_to_outcome,avoidability_score,status,created_by,updated_by,validated_by,validated_at)
                    SELECT coalesce($2::text::uuid,gen_random_uuid()),room_id,source_record_id,source_subject_key,audit_type,review_period,
                    episode_snapshot,criteria_snapshot,review_json,overall_care_score,care_issue_identified,contribution_to_outcome,
                    avoidability_score,status,$3::text::uuid,$3::text::uuid,CASE WHEN status='validated' THEN $3::text::uuid END,
                    CASE WHEN status='validated' THEN now() END FROM v
                    ON CONFLICT(id) DO UPDATE SET source_subject_key=excluded.source_subject_key,audit_type=excluded.audit_type,
                    review_period=excluded.review_period,episode_snapshot=excluded.episode_snapshot,criteria_snapshot=excluded.criteria_snapshot,
                    review_json=excluded.review_json,overall_care_score=excluded.overall_care_score,care_issue_identified=excluded.care_issue_identified,
                    contribution_to_outcome=excluded.contribution_to_outcome,avoidability_score=excluded.avoidability_score,status=excluded.status,
                    updated_by=excluded.updated_by,updated_at=now(),validated_by=excluded.validated_by,validated_at=excluded.validated_at
                    WHERE a.updated_at=$4::text::timestamptz RETURNING to_jsonb(a)::text")
                    .bind(json(&p)).bind(id.map(|i|i.to_string())).bind(actor.to_string()).bind(expected)
                    .fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
                ("clinical_death_audit", raw)
            }
            _ => return Err(RpcError::Invalid),
        };
        let saved: Value = serde_json::from_str(&saved).map_err(|_| RpcError::Database)?;
        let key = text(&saved, "id").ok_or(RpcError::Database)?;
        if changes.as_object().is_some_and(|o| !o.is_empty()) {
            permit(&mut tx, &c, "hr.read.performance").await?;
        }
        staff_changes(&mut tx, actor, room, entity, key, &changes).await?;
        tx.commit().await?;
        Ok(saved)
    }

    /// Cache and dictionary lookups are internal only; do not log raw diagnosis text.
    pub async fn clinical_diagnosis_terms(
        &self,
        actor: Uuid,
        input: &str,
    ) -> Result<Vec<DiagnosisTerm>> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        permit(&mut tx, &c, "patient.read.clinical_detail").await?;
        let fallback = clinical_diagnoses::split_clinical_diagnoses(input);
        if fallback.is_empty() {
            return Ok(vec![]);
        }
        let raw = sqlx::query_scalar::<_, String>(
            "SELECT terms::text FROM aureka_quality.diagnosis_split_cache
            WHERE document_hash=encode(sha256(convert_to(btrim($1),'UTF8')),'hex')",
        )
        .bind(input)
        .fetch_optional(&mut *tx)
        .await?;
        let terms = match raw {
            Some(s) => {
                serde_json::from_str::<Vec<DiagnosisTerm>>(&s).map_err(|_| RpcError::Database)?
            }
            None => fallback,
        };
        // Only retrieve dictionary metadata for specific terms, never the entire dictionary.
        let mut existing = HashSet::new();
        let mut mapped = HashSet::new();
        for t in &terms {
            let pieces = t.term.split_whitespace().collect::<Vec<_>>();
            let mut keys = vec![nara_normalize_diagnosis(&t.term)];
            let mut start = 0usize;
            for (i, w) in pieces.iter().enumerate() {
                if w.eq_ignore_ascii_case("dan") || w.eq_ignore_ascii_case("and") {
                    keys.push(nara_normalize_diagnosis(&pieces[start..i].join(" ")));
                    start = i + 1;
                }
            }
            if start > 0 {
                keys.push(nara_normalize_diagnosis(&pieces[start..].join(" ")));
            }
            let keys = keys.into_iter().flatten().collect::<Vec<_>>();
            if keys.is_empty() {
                continue;
            }
            let rows=sqlx::query_as::<_,(String,bool)>("SELECT diagnosis_key,(mapping_status IN ('proposed','validated') AND icd10_code IS NOT NULL)
                FROM aureka_quality.nara_icd10_dictionary WHERE diagnosis_key=ANY($1::text[])")
                .bind(keys).fetch_all(&mut *tx).await?;
            for (key, valid) in rows {
                if valid {
                    mapped.insert(key.clone());
                }
                existing.insert(key);
            }
        }
        let expanded = clinical_diagnoses::expand_clinical_diagnoses(
            terms,
            |s| nara_normalize_diagnosis(s).is_some_and(|key| existing.contains(&key)),
            |s| nara_normalize_diagnosis(s).is_some_and(|key| mapped.contains(&key)),
        );
        tx.commit().await?;
        Ok(expanded)
    }
}
