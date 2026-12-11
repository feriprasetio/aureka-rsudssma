//! Native workbook mapping and import summary job controls.
//! No background worker is registered; this module only owns queue operations.
use super::governance_rpc::{Caller, me};
use super::*;
fn parse(s: String) -> Result<Value> {
    serde_json::from_str(&s).map_err(|_| RpcError::Database)
}
fn bounded(s: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&s.trim_matches(' ').chars().count())
}
async fn mapping_scope(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    room: i64,
    year: i32,
) -> Result<Caller> {
    if room <= 0 || !(2000..=2100).contains(&year) {
        return Err(RpcError::Invalid);
    }
    let c = me(tx, actor).await?;
    if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
        return Err(RpcError::Forbidden);
    }
    room_access(tx, actor, &c.role, c.primary, room).await?;
    lock_profile_year(tx, year).await?;
    Ok(c)
}
struct MappingAudit<'a> {
    room: i64,
    year: i32,
    importer: &'a str,
    kind: &'a str,
    key: &'a str,
    action: &'a str,
    before: Option<&'a str>,
    after: Option<&'a str>,
    note: &'a str,
}

async fn audit_mapping(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    input: MappingAudit<'_>,
) -> Result<()> {
    let MappingAudit {
        room,
        year,
        importer,
        kind,
        key,
        action,
        before,
        after,
        note,
    } = input;
    sqlx::query("INSERT INTO aureka_quality.quality_excel_mapping_audit(room_id,profile_year,importer_key,target_type,target_key,action_type,before_json,after_json,decision_note,actor_id)
        VALUES($1,$2,$3,$4,$5,$6,$7::text::jsonb,$8::text::jsonb,$9,$10::text::uuid)")
        .bind(room).bind(year).bind(importer).bind(kind).bind(key).bind(action).bind(before.unwrap_or("{}")).bind(after.unwrap_or("{}"))
        .bind(note).bind(actor.to_string()).execute(&mut **tx).await?;
    Ok(())
}
/// Validated request parameters for the repository operation; actor is supplied separately.
pub struct HeaderMappingDelete<'a> {
    pub room: i64,
    pub year: i32,
    pub importer: &'a str,
    pub kind: &'a str,
    pub key: &'a str,
    pub note: &'a str,
}

impl QualityRepository {
    pub async fn enqueue_import_summary_job(
        &self,
        actor: Uuid,
        room: i64,
        year: i32,
        request: Uuid,
    ) -> Result<Uuid> {
        if room <= 0 || !(2000..=2100).contains(&year) || request.is_nil() {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        actor_role(&mut tx, actor).await?;
        if sqlx::query_scalar::<_, Option<String>>(
            "SELECT aureka_private.quality_import_summary_role($1::text::uuid,$2)",
        )
        .bind(actor.to_string())
        .bind(room)
        .fetch_one(&mut *tx)
        .await?
        .is_none()
        {
            return Err(RpcError::Forbidden);
        }
        sqlx::query(
            "SELECT pg_advisory_xact_lock(hashtextextended('aureka-import-summary:'||$1,0))",
        )
        .bind(actor.to_string())
        .execute(&mut *tx)
        .await?;
        let existing=sqlx::query_as::<_,(String,i64,i32)>("SELECT id::text,room_id,profile_year FROM aureka_private.quality_import_summary_jobs WHERE owner_id=$1::text::uuid AND request_id=$2::text::uuid")
            .bind(actor.to_string()).bind(request.to_string()).fetch_optional(&mut *tx).await?;
        let key = if let Some((id, r, y)) = existing {
            if r != room || y != year {
                return Err(RpcError::Conflict);
            }
            id
        } else {
            let allowed=sqlx::query_scalar::<_,bool>("SELECT count(*) FILTER(WHERE created_at>=now()-interval '24 hours')<10
                AND count(*) FILTER(WHERE status='queued')<3 FROM aureka_private.quality_import_summary_jobs WHERE owner_id=$1::text::uuid")
                .bind(actor.to_string()).fetch_one(&mut *tx).await?;
            if !allowed {
                return Err(RpcError::Conflict);
            }
            sqlx::query_scalar::<_,String>("INSERT INTO aureka_private.quality_import_summary_jobs(owner_id,request_id,room_id,profile_year)
                VALUES($1::text::uuid,$2::text::uuid,$3,$4) RETURNING id::text")
                .bind(actor.to_string()).bind(request.to_string()).bind(room).bind(year).fetch_one(&mut *tx).await?
        };
        tx.commit().await?;
        Uuid::parse_str(&key).map_err(|_| RpcError::Database)
    }
    pub async fn cancel_import_summary_job(&self, actor: Uuid, id: Uuid) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        actor_role(&mut tx, actor).await?;
        let (room, status) = sqlx::query_as::<_, (i64, String)>(
            "SELECT room_id,status FROM aureka_private.quality_import_summary_jobs
            WHERE id=$1::text::uuid AND owner_id=$2::text::uuid FOR UPDATE",
        )
        .bind(id.to_string())
        .bind(actor.to_string())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Forbidden)?;
        let role = sqlx::query_scalar::<_, Option<String>>(
            "SELECT aureka_private.quality_import_summary_role($1::text::uuid,$2)",
        )
        .bind(actor.to_string())
        .bind(room)
        .fetch_one(&mut *tx)
        .await?;
        if role.is_none() {
            return Err(RpcError::Forbidden);
        }
        let changed = if status == "queued" {
            sqlx::query("UPDATE aureka_private.quality_import_summary_jobs SET status='cancelled',finished_at=now()
                WHERE id=$1::text::uuid AND status='queued'").bind(id.to_string()).execute(&mut *tx).await?.rows_affected()==1
        } else {
            status == "cancelled"
        };
        tx.commit().await?;
        Ok(changed)
    }
    pub async fn quality_excel_header_mapping_delete(
        &self,
        actor: Uuid,
        input: HeaderMappingDelete<'_>,
    ) -> Result<Value> {
        let HeaderMappingDelete {
            room,
            year,
            importer,
            kind,
            key,
            note,
        } = input;
        if !bounded(importer, 1, 80)
            || !bounded(key, 1, 160)
            || !bounded(note, 10, 2000)
            || !matches!(kind, "indicator" | "field")
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        mapping_scope(&mut tx, actor, room, year).await?;
        let old=sqlx::query_scalar::<_,String>("DELETE FROM aureka_quality.quality_excel_header_mappings m
            WHERE room_id=$1 AND profile_year=$2 AND importer_key=$3 AND target_type=$4 AND target_key=$5 RETURNING to_jsonb(m)::text")
            .bind(room).bind(year).bind(importer).bind(kind).bind(key).fetch_optional(&mut *tx).await?;
        if let Some(before) = &old {
            audit_mapping(
                &mut tx,
                actor,
                MappingAudit {
                    room,
                    year,
                    importer,
                    kind,
                    key,
                    action: "deleted",
                    before: Some(before),
                    after: None,
                    note: note.trim_matches(' '),
                },
            )
            .await?;
        }
        tx.commit().await?;
        Ok(serde_json::json!({"success":true,"deleted_count":usize::from(old.is_some())}))
    }
    pub async fn quality_excel_header_mapping_upsert_bulk(
        &self,
        actor: Uuid,
        room: i64,
        year: i32,
        importer: &str,
        rules: Vec<Value>,
        note: Option<&str>,
    ) -> Result<Value> {
        let note = note
            .unwrap_or("Pemetaan sumber disimpan dari Pusat Rekonsiliasi.")
            .trim_matches(' ');
        if !bounded(importer, 1, 80)
            || !bounded(note, 10, 2000)
            || !(1..=250).contains(&rules.len())
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        mapping_scope(&mut tx, actor, room, year).await?;
        let mut seen = HashSet::new();
        for r in &rules {
            let kind = text(r, "target_type").unwrap_or("indicator");
            let key = text(r, "target_key").unwrap_or("").trim_matches(' ');
            let label = text(r, "target_label").unwrap_or("").trim_matches(' ');
            let header = text(r, "source_header").unwrap_or("").trim_matches(' ');
            let occurrence = if r.get("occurrence").is_none() || r["occurrence"].is_null() {
                1
            } else {
                integer(r, "occurrence").ok_or(RpcError::Invalid)?
            };
            if !r.is_object()
                || !matches!(kind, "indicator" | "field")
                || !bounded(key, 1, 160)
                || !bounded(label, 1, 240)
                || !bounded(header, 1, 240)
                || !(1..=20).contains(&occurrence)
            {
                return Err(RpcError::Invalid);
            }
            let key = if kind == "indicator" {
                let code = text(r, "indicator_code")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| key.strip_prefix("indicator:").unwrap_or(key));
                let ids=sqlx::query_scalar::<_,String>("SELECT id::text FROM aureka_quality.indicator_profiles WHERE room_id=$1 AND profile_year=$2 AND code=$3 AND is_active AND status IN ('published','draft') FOR SHARE")
                    .bind(room).bind(year).bind(code).fetch_all(&mut *tx).await?;
                if ids.len() != 1 {
                    return Err(RpcError::Conflict);
                }
                format!("indicator:{code}")
            } else {
                key.to_owned()
            };
            if !bounded(&key, 1, 160) || !seen.insert((kind.to_owned(), key.clone())) {
                return Err(RpcError::Invalid);
            }
            let transform = r
                .get("transform_json")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({}));
            if !transform.is_object() || transform.to_string().len() > 32768 {
                return Err(RpcError::Invalid);
            }
            let confidence = field(r, "ai_confidence").filter(|s| {
                s.len() <= 32
                    && s.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                    && s.parse::<f64>().is_ok_and(|n| (0.0..=1.0).contains(&n))
            });
            let rationale = text(r, "ai_rationale").filter(|s| !s.is_empty());
            if rationale.is_some_and(|s| s.chars().count() > 4000) {
                return Err(RpcError::Invalid);
            }
            let status = match r.get("requires_review") {
                None | Some(Value::Null) | Some(Value::Bool(false)) => "approved",
                Some(Value::Bool(true)) => "needs_review",
                _ => return Err(RpcError::Invalid),
            };
            let before=sqlx::query_scalar::<_,String>("SELECT to_jsonb(m)::text FROM aureka_quality.quality_excel_header_mappings m
                WHERE room_id=$1 AND profile_year=$2 AND importer_key=$3 AND target_type=$4 AND target_key=$5 FOR UPDATE")
                .bind(room).bind(year).bind(importer).bind(kind).bind(&key).fetch_optional(&mut *tx).await?;
            let after=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.quality_excel_header_mappings AS m(room_id,profile_year,importer_key,target_type,target_key,target_label,
                source_header,occurrence,transform_json,ai_confidence,ai_rationale,mapping_status,created_by,updated_by,updated_at)
                VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9::text::jsonb,$10::text::numeric,$11,$12,$13::text::uuid,$13::text::uuid,now())
                ON CONFLICT(room_id,profile_year,importer_key,target_type,target_key) DO UPDATE SET target_label=excluded.target_label,
                source_header=excluded.source_header,occurrence=excluded.occurrence,transform_json=excluded.transform_json,ai_confidence=excluded.ai_confidence,
                ai_rationale=excluded.ai_rationale,mapping_status=excluded.mapping_status,updated_by=excluded.updated_by,updated_at=now()
                RETURNING to_jsonb(m)::text")
                .bind(room).bind(year).bind(importer).bind(kind).bind(&key).bind(label).bind(header).bind(occurrence as i32).bind(transform.to_string())
                .bind(confidence).bind(rationale).bind(status).bind(actor.to_string()).fetch_one(&mut *tx).await?;
            audit_mapping(
                &mut tx,
                actor,
                MappingAudit {
                    room,
                    year,
                    importer,
                    kind,
                    key: &key,
                    action: if before.is_some() {
                        "updated"
                    } else {
                        "created"
                    },
                    before: before.as_deref(),
                    after: Some(&after),
                    note,
                },
            )
            .await?;
        }
        tx.commit().await?;
        Ok(serde_json::json!({"success":true,"saved_count":rules.len(),"importer_key":importer}))
    }
    pub async fn quality_excel_indicator_profile_update(
        &self,
        actor: Uuid,
        profile: Uuid,
        patch: Value,
        note: &str,
    ) -> Result<Value> {
        let allowed = [
            "title",
            "category",
            "unit_of_measure",
            "target_text",
            "numerator_definition",
            "denominator_definition",
            "schema_json",
            "options_json",
        ];
        if !bounded(note, 10, 2000)
            || patch
                .as_object()
                .is_none_or(|o| o.is_empty() || o.keys().any(|k| !allowed.contains(&k.as_str())))
            || patch.to_string().len() > 500000
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let (room,year)=sqlx::query_as::<_,(i64,i32)>("SELECT room_id,profile_year FROM aureka_quality.indicator_profiles WHERE id=$1::text::uuid")
            .bind(profile.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        mapping_scope(&mut tx, actor, room, year).await?;
        let before=sqlx::query_scalar::<_,String>("SELECT to_jsonb(p)::text FROM aureka_quality.indicator_profiles p WHERE id=$1::text::uuid AND room_id=$2 AND profile_year=$3 AND is_active FOR UPDATE")
            .bind(profile.to_string()).bind(room).bind(year).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        let old = parse(before.clone())?;
        // Never rewrite a published definition in place: use the versioned
        // batch publication workflow for published profiles.
        if text(&old, "status") != Some("draft") {
            return Err(RpcError::Conflict);
        }
        let schema = patch.get("schema_json").unwrap_or(&old["schema_json"]);
        let options = patch.get("options_json").unwrap_or(&old["options_json"]);
        let title = text(&patch, "title")
            .filter(|s| !s.trim().is_empty())
            .or_else(|| text(&old, "title"))
            .ok_or(RpcError::Invalid)?;
        if !bounded(title, 1, 300)
            || !schema.is_object()
            || options.as_array().is_none_or(|a| {
                a.len() > 150
                    || a.iter().any(|o| {
                        !o.is_object()
                            || field(o, "code")
                                .is_some_and(|s| !matches!(s.as_str(), "1" | "2" | "3"))
                    })
            })
        {
            return Err(RpcError::Invalid);
        }
        let code = text(&old, "code").ok_or(RpcError::Database)?;
        let after=sqlx::query_scalar::<_,String>("UPDATE aureka_quality.indicator_profiles p SET title=$2,category=coalesce(nullif(btrim($3::text::jsonb->>'category'),''),category),
            unit_of_measure=coalesce(nullif(btrim($3::text::jsonb->>'unit_of_measure'),''),unit_of_measure),target_text=coalesce(nullif(btrim($3::text::jsonb->>'target_text'),''),target_text),
            numerator_definition=coalesce(nullif(btrim($3::text::jsonb->>'numerator_definition'),''),numerator_definition),
            denominator_definition=coalesce(nullif(btrim($3::text::jsonb->>'denominator_definition'),''),denominator_definition),
            schema_json=$4::text::jsonb,options_json=$5::text::jsonb,version=coalesce(version,1)+1,updated_by=$6::text::uuid,updated_at=now()
            WHERE id=$1::text::uuid AND status='draft' RETURNING to_jsonb(p)::text")
            .bind(profile.to_string()).bind(title).bind(patch.to_string()).bind(schema.to_string()).bind(options.to_string())
            .bind(actor.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        sqlx::query("INSERT INTO aureka_quality.quality_excel_profile_audit(profile_id,room_id,profile_year,indicator_code,before_json,after_json,decision_note,actor_id)
            VALUES($1::text::uuid,$2,$3,$4,$5::text::jsonb,$6::text::jsonb,$7,$8::text::uuid)")
            .bind(profile.to_string()).bind(room).bind(year).bind(code).bind(before).bind(&after).bind(note.trim_matches(' ')).bind(actor.to_string()).execute(&mut *tx).await?;
        let version = parse(after)?["version"].clone();
        sqlx::query("SELECT pg_notify('aureka_indicator_profiles_updated',jsonb_build_object('room_id',$1::bigint,'year',$2::integer,'code',$3::text)::text)")
            .bind(room).bind(year).bind(code).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(
            serde_json::json!({"success":true,"profile_id":profile,"indicator_code":code,"version":version}),
        )
    }
}

/// Dedicated maintenance worker. Do not instantiate with general API pool or
/// expose as a user endpoint. Runtime grants must limit access to summary fields.
pub struct ImportSummaryWorker {
    pool: PgPool,
}
impl ImportSummaryWorker {
    pub fn new_internal(pool: PgPool) -> Self {
        Self { pool }
    }
    pub async fn run_quality_import_summary_jobs(&self) -> Result<usize> {
        let mut completed = 0;
        for _ in 0..5 {
            let mut tx = self.pool.begin().await?;
            let job=sqlx::query_as::<_,(String,String,i64,i32)>("SELECT id::text,owner_id::text,room_id,profile_year FROM aureka_private.quality_import_summary_jobs
                WHERE status='queued' ORDER BY created_at,id LIMIT 1 FOR UPDATE SKIP LOCKED").fetch_optional(&mut *tx).await?;
            let Some((id, owner, room, year)) = job else {
                tx.commit().await?;
                break;
            };
            let role = sqlx::query_scalar::<_, Option<String>>(
                "SELECT aureka_private.quality_import_summary_role($1::text::uuid,$2)",
            )
            .bind(&owner)
            .bind(room)
            .fetch_one(&mut *tx)
            .await?;
            let result = if let Some(role) = role {
                // Job owner visibility is reevaluated when processing. The
                // restricted worker must never return underlying source data.
                let raw=sqlx::query_scalar::<_,String>("SELECT jsonb_build_object('scope',CASE WHEN $4='ADMIN' THEN 'all_modes' ELSE 'data_only' END,
                    'sample_limit',50,'sample_count',count(*),'staging',count(*) FILTER(WHERE b.status='staging'),
                    'validated',count(*) FILTER(WHERE b.status='validated'),'committed',count(*) FILTER(WHERE b.status='committed'),
                    'cancelled',count(*) FILTER(WHERE b.status='cancelled'),'snapshot_at',clock_timestamp())::text FROM(
                    SELECT status FROM aureka_quality.quality_import_batches WHERE created_by=$1::text::uuid AND room_id=$2 AND profile_year=$3
                    AND (import_mode='data_only' OR $4='ADMIN') ORDER BY created_at DESC,id DESC LIMIT 50)b")
                    .bind(&owner).bind(room).bind(year).bind(role).fetch_one(&mut *tx).await?;
                Some(raw)
            } else {
                None
            };
            let status = if result.is_some() {
                "completed"
            } else {
                "failed"
            };
            if sqlx::query("UPDATE aureka_private.quality_import_summary_jobs SET status=$2,finished_at=now(),result=$3::text::jsonb
                WHERE id=$1::text::uuid AND status='queued'").bind(id).bind(status).bind(result).execute(&mut *tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
            tx.commit().await?;
            completed += 1;
        }
        Ok(completed)
    }
}
