//! Exact-match Superadmin reconciliation candidate. Eligibility is calculated
//! in Rust from source-shaped, bounded snapshots; stale rows are rejected.
use super::*;
use std::collections::BTreeSet;

const MAX_PENDING: i64 = 50_000;
const SOURCE:&str="SELECT rr.id::text,q.id::text,ip.id::text,q.room_id,ip.code,
    rr.response_label,rr.response_code,rr.raw_value::text,
    (q.core_data->'indicator_values'->ip.code)::text,ip.options_json::text,
    rr.updated_at::text,q.updated_at::text,ip.updated_at::text
    FROM aureka_quality.quality_record_responses rr
    JOIN aureka_quality.quality_records q ON q.id=rr.record_id
    JOIN aureka_quality.indicator_profiles ip ON ip.id=rr.indicator_id AND ip.room_id=q.room_id
        AND ip.profile_year=q.profile_year AND ip.measurement_grain=q.measurement_grain
    WHERE q.profile_year=$1 AND ($2::bigint IS NULL OR q.room_id=$2)
    AND ($3::text IS NULL OR q.id=$3::text::uuid)
    AND q.archived_at IS NULL AND q.status IN ('draft','ready','reopened')
    AND rr.review_status='pending' AND ip.status='published' AND ip.is_active
    AND (rr.raw_value IS NULL OR jsonb_typeof(rr.raw_value)='object')
    AND (q.core_data->'indicator_values' IS NULL OR jsonb_typeof(q.core_data->'indicator_values')='object')
    AND (q.core_data->'indicator_values'->ip.code IS NULL OR jsonb_typeof(q.core_data->'indicator_values'->ip.code)='object')
    AND (SELECT count(*) FROM aureka_quality.indicator_profiles p WHERE p.room_id=ip.room_id
         AND p.profile_year=ip.profile_year AND p.code=ip.code AND p.status='published' AND p.is_active)=1
    AND NOT EXISTS(SELECT 1 FROM aureka_quality.quality_record_responses x
         JOIN aureka_quality.indicator_profiles p ON p.id=x.indicator_id
         WHERE x.record_id=q.id AND p.code=ip.code AND x.id<>rr.id)
    ORDER BY q.id,rr.id LIMIT $4";

type SourceRow = (
    String,
    String,
    String,
    i64,
    String,
    Option<String>,
    Option<i16>,
    String,
    Option<String>,
    String,
    String,
    String,
    String,
);
struct Candidate {
    pending: Pending,
    indicator: Uuid,
    room: i64,
    profile: Profile,
    source: String,
    source_code: Option<String>,
    target: String,
    target_code: i16,
    version: (String, String, String),
}
fn clean(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim_matches(' ').to_owned())
        .filter(|s| !s.is_empty())
}
fn exact(row: SourceRow) -> Result<Option<Candidate>> {
    let raw: Value = serde_json::from_str(&row.7).map_err(|_| RpcError::Database)?;
    let embedded: Value = row
        .8
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| RpcError::Database)?
        .unwrap_or_else(|| serde_json::json!({}));
    let options: Value = serde_json::from_str(&row.9).map_err(|_| RpcError::Database)?;
    let Some(source) = clean(field(&raw, "source_value")).or_else(|| clean(row.5.clone())) else {
        return Ok(None);
    };
    let source_code = clean(field(&raw, "source_code"));
    let normalized = normalize(Some(&source));
    if normalized.is_empty() {
        return Ok(None);
    }
    let Some(opts) = options.as_array() else {
        return Ok(None);
    };
    let matches: Vec<_> = opts
        .iter()
        .filter(|o| option_code(o).is_some() && normalize(text(o, "label")) == normalized)
        .collect();
    if matches.len() != 1 {
        return Ok(None);
    }
    let o = matches[0];
    let Some(target) = text(o, "label") else {
        return Ok(None);
    };
    let Some(code) = option_code(o) else {
        return Ok(None);
    };
    if field(o, "review_required").as_deref().unwrap_or("false") != "false"
        || [&raw, &embedded].iter().any(|v| {
            field(v, "review_required").as_deref().unwrap_or("false") != "false"
                || field(v, "mapping_status").as_deref().unwrap_or("mapped") != "mapped"
        })
        || row.6.is_some_and(|c| c != code)
    {
        return Ok(None);
    }
    let expected = code.to_string();
    let codes = [
        source_code.clone(),
        field(&raw, "code"),
        field(&embedded, "code"),
        field(&embedded, "source_code"),
    ];
    if codes.into_iter().filter_map(clean).any(|v| v != expected) {
        return Ok(None);
    }
    let labels = [
        row.5.clone(),
        field(&raw, "answer"),
        field(&embedded, "answer"),
        field(&embedded, "source_value"),
    ];
    if labels
        .into_iter()
        .filter_map(clean)
        .any(|v| normalize(Some(&v)) != normalized)
    {
        return Ok(None);
    }
    Ok(Some(Candidate {
        pending: Pending {
            response: row.0,
            record: row.1,
            label: row.5,
            code: row.6,
            raw,
            embedded,
            status: "ready".into(),
            archived: false,
            key_exists: true,
            shared: false,
        },
        indicator: Uuid::parse_str(&row.2).map_err(|_| RpcError::Database)?,
        room: row.3,
        profile: Profile {
            code: row.4,
            schema: Value::Null,
            options: Value::Null,
        },
        source,
        source_code,
        target: target.to_owned(),
        target_code: code,
        version: (row.10, row.11, row.12),
    }))
}
async fn collect(
    tx: &mut Transaction<'_, Postgres>,
    year: i32,
    room: Option<i64>,
    record: Option<&str>,
    lock: bool,
) -> Result<Vec<Candidate>> {
    let sql = if lock {
        format!("{SOURCE} FOR UPDATE OF q,rr FOR SHARE OF ip")
    } else {
        SOURCE.to_owned()
    };
    let rows = sqlx::query_as::<_, SourceRow>(&sql)
        .bind(year)
        .bind(room)
        .bind(record)
        .bind(MAX_PENDING + 1)
        .fetch_all(&mut **tx)
        .await?;
    if rows.len() > MAX_PENDING as usize {
        return Err(RpcError::Conflict);
    }
    let mut out = Vec::new();
    for row in rows {
        if let Some(c) = exact(row)? {
            out.push(c);
        }
    }
    Ok(out)
}
async fn authorize(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    year: i32,
    room: Option<i64>,
) -> Result<()> {
    if !(2000..=2100).contains(&year) || room.is_some_and(|r| r <= 0) {
        return Err(RpcError::Invalid);
    }
    let (role, primary) = actor_role(tx, actor).await?;
    if role != "ADMIN" {
        return Err(RpcError::Forbidden);
    }
    if let Some(room) = room {
        room_access(tx, actor, &role, primary, room).await?;
    }
    lock_profile_year(tx, year).await?;
    sqlx::query("SELECT pg_advisory_xact_lock(175029,$1)")
        .bind(year)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
fn count_records(rows: &[Candidate]) -> usize {
    rows.iter()
        .map(|r| r.pending.record.as_str())
        .collect::<BTreeSet<_>>()
        .len()
}
impl QualityRepository {
    pub async fn superadmin_exact_reconciliation_preview(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
    ) -> Result<Value> {
        self.exact_preview_internal(actor, year, room, false).await
    }

    pub(in crate::quality_repository) async fn exact_preview_internal(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
        owner_only: bool,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        authorize(&mut tx, actor, year, room).await?;
        if owner_only
            && !crate::quality_repository::bulk_validation::mass_owner(&mut tx, actor).await?
        {
            return Err(RpcError::Forbidden);
        }
        let rows = collect(&mut tx, year, room, None, false).await?;
        let result = serde_json::json!({"year":year,"room_id":room,"eligible_responses":rows.len(),"eligible_records":count_records(&rows)});
        tx.rollback().await?;
        Ok(result)
    }
    pub async fn superadmin_exact_reconciliation_batch(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
        limit: usize,
        reason: &str,
    ) -> Result<Value> {
        self.exact_batch_internal(actor, year, room, limit, reason, false)
            .await
    }

    pub(in crate::quality_repository) async fn exact_batch_internal(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
        limit: usize,
        reason: &str,
        owner_only: bool,
    ) -> Result<Value> {
        let reason = reason.trim_matches(' ');
        if !(1..=150).contains(&limit) || !(10..=500).contains(&reason.chars().count()) {
            return Err(RpcError::Invalid);
        }
        let reason = format!("Kecocokan unik sumber dan master tanpa konflik; {reason}");
        let mut tx = self.pool.begin().await?;
        authorize(&mut tx, actor, year, room).await?;
        if owner_only
            && !crate::quality_repository::bulk_validation::mass_owner(&mut tx, actor).await?
        {
            return Err(RpcError::Forbidden);
        }
        let snapshot = collect(&mut tx, year, room, None, false).await?;
        let selected: BTreeSet<_> = snapshot
            .iter()
            .map(|c| c.pending.record.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .take(limit)
            .collect();
        let now = timestamp(&mut tx).await?;
        let mut changed = 0usize;
        let mut records = 0usize;
        for record in &selected {
            let current = collect(&mut tx, year, room, Some(record), true).await?;
            let old: Vec<_> = snapshot
                .iter()
                .filter(|c| &c.pending.record == record)
                .collect();
            // No partial application to a changed record. Recheck whole eligible group.
            if current.len() != old.len()
                || current.iter().any(|c| {
                    !old.iter().any(|o| {
                        o.pending.response == c.pending.response
                            && o.version == c.version
                            && o.target == c.target
                            && o.target_code == c.target_code
                    })
                })
            {
                return Err(RpcError::Conflict);
            }
            for c in current {
                let r = &c.pending;
                let raw = merged(
                    &merged(&r.embedded, &r.raw),
                    &serde_json::json!({"answer":c.target,"code":c.target_code,
                    "source_value":c.source,"original_source_code":c.source_code,"review_required":false,
                    "master_review_required":false,"mapping_status":"mapped","resolution_action":"auto_exact",
                    "classification_note":reason,"classified_by":actor,"classified_at":now}),
                );
                let p = BulkScope {
                    room_id: c.room,
                    profile_year: year,
                    indicator_id: c.indicator,
                    source_label: c.source.clone(),
                    source_code: c.source_code.clone(),
                    reason: reason.clone(),
                };
                let before = serde_json::json!({"source_label":c.source,"source_code":c.source_code,
                    "response_label":r.label,"response_code":r.code,"review_status":"pending"});
                let after = serde_json::json!({"answer":c.target,"code":c.target_code,"source_label_preserved":c.source,
                    "source_code_original":c.source_code,"review_status":"classified","mapping_status":"mapped"});
                write_response(
                    &mut tx,
                    actor,
                    r,
                    &c.profile,
                    ResponseClassification {
                        label: Some(&c.target),
                        code: Some(c.target_code),
                        raw: &raw,
                        reason: &reason,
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
                        action: "response_auto_mapped",
                        source: &c.source,
                        source_code: c.source_code.as_deref(),
                        target: Some(&c.target),
                        code: Some(c.target_code),
                        reason: &reason,
                        before,
                        after,
                        deleted: false,
                    },
                )
                .await?;
                changed += 1;
            }
            records += 1;
        }
        let remaining = collect(&mut tx, year, room, None, false).await?;
        let result = serde_json::json!({"year":year,"room_id":room,"responses_changed":changed,"records_changed":records,
            "remaining_responses":remaining.len(),"remaining_records":count_records(&remaining)});
        tx.commit().await?;
        Ok(result)
    }
}
