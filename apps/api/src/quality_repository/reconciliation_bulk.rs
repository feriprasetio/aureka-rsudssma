//! Native bulk reconciliation candidates, not exposed as HTTP routes.
//! All changes operate on one locked scope and transaction, with audit evidence.
//! Never infer a clinical numerator from free-text source labels.
use super::*;
mod exact;
use aureka_engine::catalog_rules::quality_reconciliation_normalize_label as normalize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BulkScope {
    pub room_id: i64,
    pub profile_year: i32,
    pub indicator_id: Uuid,
    pub source_label: String,
    pub source_code: Option<String>,
    pub reason: String,
}
struct Profile {
    code: String,
    schema: Value,
    options: Value,
}
struct Pending {
    response: String,
    record: String,
    label: Option<String>,
    code: Option<i16>,
    raw: Value,
    embedded: Value,
    status: String,
    archived: bool,
    key_exists: bool,
    shared: bool,
}

async fn scope(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    p: &BulkScope,
    active: bool,
) -> Result<Profile> {
    let (role, primary) = actor_role(tx, actor).await?;
    if !matches!(role.as_str(), "ADMIN" | "PMKP") {
        return Err(RpcError::Forbidden);
    }
    if p.room_id <= 0
        || !(2000..=2100).contains(&p.profile_year)
        || p.indicator_id.is_nil()
        || !(10..=2000).contains(&p.reason.trim_matches(' ').chars().count())
    {
        return Err(RpcError::Invalid);
    }
    room_access(tx, actor, &role, primary, p.room_id).await?;
    lock_profile_year(tx, p.profile_year).await?;
    sqlx::query("SELECT pg_advisory_xact_lock(175029,$1)")
        .bind(p.profile_year)
        .execute(&mut **tx)
        .await?;
    let (code, schema, options) = sqlx::query_as::<_, (String, String, String)>(
        "SELECT code,schema_json::text,options_json::text FROM aureka_quality.indicator_profiles
        WHERE id=$1::text::uuid AND room_id=$2 AND profile_year=$3
        AND (NOT $4::boolean OR (is_active AND status='published')) FOR SHARE",
    )
    .bind(p.indicator_id.to_string())
    .bind(p.room_id)
    .bind(p.profile_year)
    .bind(active)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(RpcError::Conflict)?;
    Ok(Profile {
        code,
        schema: serde_json::from_str(&schema).map_err(|_| RpcError::Database)?,
        options: serde_json::from_str(&options).map_err(|_| RpcError::Database)?,
    })
}

async fn pending(
    tx: &mut Transaction<'_, Postgres>,
    p: &BulkScope,
    profile: &Profile,
    mapping: Option<&str>,
) -> Result<Vec<Pending>> {
    let rows=sqlx::query_as::<_,(String,String,Option<String>,Option<i16>,String,Option<String>,String,bool,bool,bool)>(
        "SELECT rr.id::text,q.id::text,rr.response_label,rr.response_code,rr.raw_value::text,
        (q.core_data->'indicator_values'->$6::text)::text,q.status,q.archived_at IS NOT NULL,
        coalesce((q.core_data->'indicator_values') ? $6,false),
        EXISTS(SELECT 1 FROM aureka_quality.quality_record_responses x
            JOIN aureka_quality.indicator_profiles ip ON ip.id=x.indicator_id
            WHERE x.record_id=q.id AND ip.code=$6 AND x.id<>rr.id)
        FROM aureka_quality.quality_records q JOIN aureka_quality.quality_record_responses rr ON rr.record_id=q.id
        WHERE q.room_id=$1 AND q.profile_year=$2 AND rr.indicator_id=$3::text::uuid
        AND q.status<>'archived' AND rr.review_status='pending'
        AND coalesce(nullif(btrim(rr.raw_value->>'source_value'),''),rr.response_label,'')=$4
        AND nullif(btrim(rr.raw_value->>'source_code'),'') IS NOT DISTINCT FROM nullif(btrim($5::text),'')
        AND ($7::text IS NULL OR coalesce(nullif(rr.raw_value->>'mapping_status',''),'unknown')=$7)
        ORDER BY q.id,rr.id FOR UPDATE OF q,rr")
        .bind(p.room_id).bind(p.profile_year).bind(p.indicator_id.to_string()).bind(&p.source_label)
        .bind(p.source_code.as_deref()).bind(&profile.code).bind(mapping).fetch_all(&mut **tx).await?;
    if rows.is_empty() {
        return Err(RpcError::Conflict);
    }
    rows.into_iter()
        .map(|r| {
            Ok(Pending {
                response: r.0,
                record: r.1,
                label: r.2,
                code: r.3,
                raw: serde_json::from_str(&r.4).map_err(|_| RpcError::Database)?,
                embedded: r
                    .5
                    .map(|x| serde_json::from_str(&x))
                    .transpose()
                    .map_err(|_| RpcError::Database)?
                    .unwrap_or(Value::Null),
                status: r.6,
                archived: r.7,
                key_exists: r.8,
                shared: r.9,
            })
        })
        .collect()
}
fn writable(r: &Pending) -> bool {
    !r.archived && !r.shared && matches!(r.status.as_str(), "draft" | "ready" | "reopened")
}
fn option_code(v: &Value) -> Option<i16> {
    match field(v, "code")?.as_str() {
        "1" => Some(1),
        "2" => Some(2),
        "3" => Some(3),
        _ => None,
    }
}
fn string_bool(v: &Value, key: &str) -> Option<bool> {
    match field(v, key)?.as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}
fn numerator(profile: &Profile, code: i16) -> Result<bool> {
    let direction = text(&profile.schema, "indicator_direction").unwrap_or("");
    if string_bool(&profile.schema, "numerator_from_option") == Some(true)
        || !matches!(direction, "positive" | "negative")
    {
        let options = profile.options.as_array().ok_or(RpcError::Invalid)?;
        let mut seen = HashSet::new();
        for o in options {
            if option_code(o) == Some(code)
                && string_bool(o, "eligible") != Some(false)
                && string_bool(o, "denominator_excluded") != Some(true)
                && string_bool(o, "denominator") != Some(false)
                && let Some(n) = o["numerator"].as_bool()
            {
                seen.insert(n);
            }
        }
        if seen.len() != 1 {
            return Err(RpcError::Invalid);
        }
        return seen.into_iter().next().ok_or(RpcError::Invalid);
    }
    if let Some(codes) = profile.schema["numerator_codes"].as_array()
        && !codes.is_empty()
        && codes.iter().all(|v| matches!(v.as_i64(), Some(1..=3)))
    {
        return Ok(codes.iter().any(|v| v.as_i64() == Some(i64::from(code))));
    }
    Ok(if direction == "negative" {
        code == 3
    } else {
        code == 1
    })
}
fn merged(base: &Value, patch: &Value) -> Value {
    let mut map = base.as_object().cloned().unwrap_or_default();
    if let Some(fields) = patch.as_object() {
        map.extend(fields.clone());
    }
    Value::Object(map)
}
async fn timestamp(tx: &mut Transaction<'_, Postgres>) -> Result<String> {
    Ok(
        sqlx::query_scalar::<_, String>("SELECT to_jsonb(clock_timestamp()) #>> '{}'")
            .fetch_one(&mut **tx)
            .await?,
    )
}
struct ReconciliationAudit<'a> {
    action: &'a str,
    source: &'a str,
    source_code: Option<&'a str>,
    target: Option<&'a str>,
    code: Option<i16>,
    reason: &'a str,
    before: Value,
    after: Value,
    deleted: bool,
}

async fn audit_bulk(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    p: &BulkScope,
    r: &Pending,
    change: ReconciliationAudit<'_>,
) -> Result<()> {
    let ReconciliationAudit {
        action,
        source,
        source_code,
        target,
        code,
        reason,
        before,
        after,
        deleted,
    } = change;
    sqlx::query("INSERT INTO aureka_quality.quality_reconciliation_audit
        (room_id,profile_year,indicator_id,record_id,response_id,action_type,source_label,source_code,
        target_label,target_code,decision_note,before_json,after_json,actor_id)
        VALUES($1,$2,$3::text::uuid,$4::text::uuid,$5::text::uuid,$6,$7,$8,$9,$10,$11,$12::text::jsonb,$13::text::jsonb,$14::text::uuid)")
        .bind(p.room_id).bind(p.profile_year).bind(p.indicator_id.to_string()).bind(&r.record)
        .bind(if deleted{None}else{Some(r.response.as_str())}).bind(action).bind(source).bind(source_code)
        .bind(target).bind(code).bind(reason).bind(before.to_string()).bind(after.to_string()).bind(actor.to_string())
        .execute(&mut **tx).await?;
    Ok(())
}
struct ResponseClassification<'a> {
    label: Option<&'a str>,
    code: Option<i16>,
    raw: &'a Value,
    reason: &'a str,
    now: &'a str,
}

async fn write_response(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    r: &Pending,
    profile: &Profile,
    change: ResponseClassification<'_>,
) -> Result<()> {
    let ResponseClassification {
        label,
        code,
        raw,
        reason,
        now,
    } = change;
    let n=sqlx::query("UPDATE aureka_quality.quality_record_responses SET response_label=$2,response_code=$3,
        raw_value=$4::text::jsonb,classified_code=$3,classification_note=$5,classified_by=$6::text::uuid,
        classified_at=$7::text::timestamptz,review_status='classified',updated_at=$7::text::timestamptz
        WHERE id=$1::text::uuid AND review_status='pending'")
        .bind(&r.response).bind(label).bind(code).bind(raw.to_string()).bind(reason).bind(actor.to_string()).bind(now)
        .execute(&mut **tx).await?.rows_affected();
    let m=sqlx::query("UPDATE aureka_quality.quality_records SET core_data=jsonb_set(
        coalesce(core_data,'{}'::jsonb),'{indicator_values}',
        (CASE WHEN jsonb_typeof(core_data->'indicator_values')='object' THEN core_data->'indicator_values' ELSE '{}'::jsonb END)
        || jsonb_build_object($2::text,$3::text::jsonb),true),updated_at=$4::text::timestamptz
        WHERE id=$1::text::uuid AND status IN ('draft','ready','reopened') AND archived_at IS NULL")
        .bind(&r.record).bind(&profile.code).bind(raw.to_string()).bind(now).execute(&mut **tx).await?.rows_affected();
    if n != 1 || m != 1 {
        return Err(RpcError::Conflict);
    }
    Ok(())
}

impl QualityRepository {
    pub async fn reconciliation_apply_bulk(
        &self,
        actor: Uuid,
        p: BulkScope,
        target_label: &str,
        target_code: i16,
        action: &str,
    ) -> Result<Value> {
        if !matches!(action, "auto_exact" | "manual")
            || p.source_label.trim().is_empty()
            || target_label.trim().is_empty()
            || !(1..=3).contains(&target_code)
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let profile = scope(&mut tx, actor, &p, true).await?;
        let options = profile.options.as_array().ok_or(RpcError::Invalid)?;
        let matches: Vec<_> = options
            .iter()
            .filter(|o| {
                text(o, "label")
                    .is_some_and(|s| s.trim_matches(' ') == target_label.trim_matches(' '))
                    && option_code(o) == Some(target_code)
            })
            .collect();
        if matches.len() != 1 {
            return Err(RpcError::Invalid);
        }
        let review = string_bool(matches[0], "review_required").unwrap_or(false);
        let reason = if action == "auto_exact" {
            let source = normalize(Some(&p.source_label));
            let count = options
                .iter()
                .filter(|o| option_code(o).is_some() && normalize(text(o, "label")) == source)
                .count();
            if count != 1
                || source != normalize(Some(target_label))
                || p.source_code
                    .as_ref()
                    .is_some_and(|s| s.trim() != target_code.to_string())
            {
                return Err(RpcError::Conflict);
            }
            "Pemetaan otomatis: satu label sumber cocok unik dengan opsi master dan kode sumber konsisten."
        } else {
            p.reason.trim_matches(' ')
        };
        let rows = pending(&mut tx, &p, &profile, None).await?;
        if rows.iter().any(|r| !writable(r)) {
            return Err(RpcError::Conflict);
        }
        let now = timestamp(&mut tx).await?;
        for r in &rows {
            let source = optional(&r.raw, "source_value")
                .or_else(|| r.label.clone())
                .unwrap_or_else(|| p.source_label.clone());
            let original_code = optional(&r.raw, "source_code")
                .map(|s| s.trim_matches(' ').to_owned())
                .filter(|s| !s.is_empty());
            let raw = merged(
                &r.raw,
                &serde_json::json!({"answer":target_label,"code":target_code,"source_value":source,
                "source_code":target_code,"original_source_code":original_code,"review_required":false,
                "master_review_required":review,"mapping_status":"mapped","resolution_action":action,
                "classification_note":reason,"classified_by":actor,"classified_at":now}),
            );
            let before = serde_json::json!({"source_label":source,"source_code":original_code,"response_label":r.label,
                "response_code":r.code,"mapping_status":r.raw["mapping_status"],"review_status":"pending"});
            let after = serde_json::json!({"answer":target_label,"code":target_code,"source_label_preserved":source,
                "source_code_original":original_code,"mapping_status":"mapped","review_status":"classified","classification_note":reason});
            write_response(
                &mut tx,
                actor,
                r,
                &profile,
                ResponseClassification {
                    label: Some(target_label),
                    code: Some(target_code),
                    raw: &raw,
                    reason,
                    now: &now,
                },
            )
            .await?;
            audit_bulk(
                &mut tx,
                actor,
                &p,
                r,
                ReconciliationAudit {
                    action: if action == "auto_exact" {
                        "response_auto_mapped"
                    } else {
                        "response_manually_mapped"
                    },
                    source: &source,
                    source_code: original_code.as_deref(),
                    target: Some(target_label),
                    code: Some(target_code),
                    reason,
                    before,
                    after,
                    deleted: false,
                },
            )
            .await?;
        }
        tx.commit().await?;
        Ok(
            serde_json::json!({"success":true,"action":action,"affected_count":rows.len(),
            "indicator_code":profile.code,"target_label":target_label,"target_code":target_code}),
        )
    }

    pub async fn reconciliation_classify_source_bulk(
        &self,
        actor: Uuid,
        p: BulkScope,
        mapping: &str,
        choice: &str,
    ) -> Result<Value> {
        let exclude = choice == "exclude";
        let code = if exclude {
            None
        } else {
            Some(
                choice
                    .parse::<i16>()
                    .ok()
                    .filter(|v| (1..=3).contains(v))
                    .ok_or(RpcError::Invalid)?,
            )
        };
        if !matches!(choice, "1" | "2" | "3" | "exclude")
            || (!exclude && p.source_label.trim().is_empty())
            || mapping.is_empty()
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let profile = scope(&mut tx, actor, &p, true).await?;
        let n = match code {
            Some(c) => numerator(&profile, c)?,
            None => false,
        };
        let rows = pending(&mut tx, &p, &profile, Some(mapping)).await?;
        if rows.iter().any(|r| !writable(r)) {
            return Err(RpcError::Conflict);
        }
        let reason = p.reason.trim_matches(' ');
        let now = timestamp(&mut tx).await?;
        let label = (!p.source_label.is_empty()).then_some(p.source_label.as_str());
        for r in &rows {
            let source = field(&r.raw, "source_value")
                .or_else(|| r.label.clone())
                .unwrap_or_else(|| p.source_label.clone());
            let original =
                field(&r.raw, "original_source_code").or_else(|| field(&r.raw, "source_code"));
            let raw = merged(
                &merged(&r.embedded, &r.raw),
                &serde_json::json!({"answer":p.source_label,"code":code,
                "source_value":source,"original_source_code":original,"eligible":!exclude,"denominator_excluded":exclude,
                "numerator":n,"denominator":!exclude,"review_status":"classified","review_required":false,
                "master_review_required":false,"mapping_status":"mapped",
                "resolution_action":if exclude{"source_text_exclusion"}else{"source_text_code"},
                "classification_note":reason,"classified_by":actor,"classified_at":now}),
            );
            let before = serde_json::json!({"response_label":r.label,"response_code":r.code,"review_status":"pending","raw_value":r.raw});
            write_response(
                &mut tx,
                actor,
                r,
                &profile,
                ResponseClassification {
                    label,
                    code,
                    raw: &raw,
                    reason,
                    now: &now,
                },
            )
            .await?;
            audit_bulk(
                &mut tx,
                actor,
                &p,
                r,
                ReconciliationAudit {
                    action: "response_manually_mapped",
                    source: &p.source_label,
                    source_code: p.source_code.as_deref(),
                    target: label,
                    code,
                    reason,
                    before,
                    after: raw,
                    deleted: false,
                },
            )
            .await?;
        }
        tx.commit().await?;
        Ok(
            serde_json::json!({"success":true,"affected_count":rows.len(),"indicator_code":profile.code,
            "target_label":p.source_label,"target_code":code,"exclusion":exclude,"numerator":n,"denominator":!exclude}),
        )
    }

    pub async fn reconciliation_delete_bulk(
        &self,
        actor: Uuid,
        p: BulkScope,
        mapping: &str,
        expected: usize,
    ) -> Result<Value> {
        if expected == 0 || mapping.is_empty() {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let profile = scope(&mut tx, actor, &p, false).await?;
        let active = sqlx::query_scalar::<_, i64>(
            "SELECT id FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
        )
        .bind(p.room_id)
        .fetch_optional(&mut *tx)
        .await?
        .is_some();
        if !active {
            return Err(RpcError::Conflict);
        }
        let rows = pending(&mut tx, &p, &profile, Some(mapping)).await?;
        if rows.len() != expected || rows.iter().any(|r| !writable(r) || !r.key_exists) {
            return Err(RpcError::Conflict);
        }
        for r in &rows {
            let n=sqlx::query("UPDATE aureka_quality.quality_records SET core_data=jsonb_set(core_data,'{indicator_values}',
                (core_data->'indicator_values')-$2::text,false),updated_at=now() WHERE id=$1::text::uuid")
                .bind(&r.record).bind(&profile.code).execute(&mut *tx).await?.rows_affected();
            let m=sqlx::query("DELETE FROM aureka_quality.quality_record_responses WHERE id=$1::text::uuid AND review_status='pending'")
                .bind(&r.response).execute(&mut *tx).await?.rows_affected();
            if n != 1 || m != 1 {
                return Err(RpcError::Conflict);
            }
            let before = serde_json::json!({"response_id":r.response,"response_label":r.label,"response_code":r.code,
                "raw_value":r.raw,"embedded":r.embedded,"review_status":"pending"});
            let after = serde_json::json!({"indicator_code":profile.code,"response_deleted":true,"logbook_retained":true});
            audit_bulk(
                &mut tx,
                actor,
                &p,
                r,
                ReconciliationAudit {
                    action: "response_deleted",
                    source: &p.source_label,
                    source_code: p.source_code.as_deref(),
                    target: None,
                    code: None,
                    reason: p.reason.trim_matches(' '),
                    before,
                    after,
                    deleted: true,
                },
            )
            .await?;
        }
        tx.commit().await?;
        Ok(
            serde_json::json!({"success":true,"affected_count":rows.len(),"indicator_code":profile.code}),
        )
    }
}
