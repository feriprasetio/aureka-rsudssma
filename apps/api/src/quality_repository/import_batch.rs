//! Workbook import transactions. Child of quality_repository so all write paths
//! share a single transaction; no independent commits or HTTP exposure.
use super::*;
mod profile_set;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageRow {
    pub source_key: String,
    pub source_sheet: String,
    pub source_row: i32,
    pub row_payload: Value,
}

struct Batch {
    room: i64,
    year: i32,
    importer: String,
    sha: String,
    mode: String,
    data_mode: String,
    expected: i32,
    profiles: Value,
    status: String,
    summary: Value,
}

async fn load_batch(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    batch: Uuid,
) -> Result<(Batch, String)> {
    let (role, primary) = actor_role(tx, actor).await?;
    if !matches!(role.as_str(), "ADMIN" | "PMKP" | "PIC") {
        return Err(RpcError::Forbidden);
    }
    let row=sqlx::query_as::<_,(i64,i32,String,String,String,String,i32,String,String,String)>(
        "SELECT room_id,profile_year,importer_key,file_sha256,import_mode,data_mode,expected_rows,
                profile_payload::text,status,summary_json::text
         FROM aureka_quality.quality_import_batches WHERE id=$1::text::uuid AND created_by=$2::text::uuid FOR UPDATE")
        .bind(batch.to_string()).bind(actor.to_string()).fetch_optional(&mut **tx).await?.ok_or(RpcError::Forbidden)?;
    room_access(tx, actor, &role, primary, row.0).await?;
    Ok((
        Batch {
            room: row.0,
            year: row.1,
            importer: row.2,
            sha: row.3,
            mode: row.4,
            data_mode: row.5,
            expected: row.6,
            profiles: serde_json::from_str(&row.7).map_err(|_| RpcError::Database)?,
            status: row.8,
            summary: serde_json::from_str(&row.9).map_err(|_| RpcError::Database)?,
        },
        role,
    ))
}

async fn event(
    tx: &mut Transaction<'_, Postgres>,
    batch: Uuid,
    actor: Uuid,
    kind: &str,
    detail: Value,
) -> Result<()> {
    sqlx::query("INSERT INTO aureka_quality.quality_import_batch_events(batch_id,event_type,actor_id,detail)
        VALUES($1::text::uuid,$2,$3::text::uuid,$4::text::jsonb)")
        .bind(batch.to_string()).bind(kind).bind(actor.to_string()).bind(detail.to_string())
        .execute(&mut **tx).await?;
    Ok(())
}

async fn scope_lock(tx: &mut Transaction<'_, Postgres>, b: &Batch) -> Result<()> {
    lock_profile_year(tx, b.year).await?;
    let key = format!("aureka_quality.workbook_import:{}:{}", b.room, b.year);
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
        .bind(key)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn fingerprint(tx: &mut Transaction<'_, Postgres>, b: &Batch) -> Result<String> {
    sqlx::query(
        "SELECT id FROM aureka_quality.indicator_profiles WHERE room_id=$1 AND profile_year=$2
        AND is_active AND status='published' ORDER BY id FOR SHARE",
    )
    .bind(b.room)
    .bind(b.year)
    .execute(&mut **tx)
    .await?;
    Ok(sqlx::query_scalar::<_,String>("SELECT md5(coalesce(jsonb_agg(jsonb_build_array(
        id,version,updated_at,options_json,schema_json) ORDER BY id),'[]'::jsonb)::text)
        FROM aureka_quality.indicator_profiles WHERE room_id=$1 AND profile_year=$2 AND is_active AND status='published'")
        .bind(b.room).bind(b.year).fetch_one(&mut **tx).await?)
}
fn profile_count(b: &Batch) -> Result<usize> {
    b.profiles
        .as_array()
        .map(Vec::len)
        .ok_or(RpcError::Database)
}

fn responses(v: &Value) -> Result<&Vec<Value>> {
    v.get("responses")
        .and_then(Value::as_array)
        .filter(|r| !r.is_empty() && r.len() <= 1000)
        .ok_or(RpcError::Invalid)
}
fn check_row(v: &Value, b: &Batch) -> Result<()> {
    let p = v
        .get("record_payload")
        .filter(|p| p.is_object())
        .ok_or(RpcError::Invalid)?;
    if integer(p, "room_id") != Some(b.room)
        || integer(p, "profile_year") != Some(i64::from(b.year))
        || !text(p, "measurement_grain").is_some_and(allowed_grain)
        || !matches!(
            text(p, "status").unwrap_or("ready"),
            "draft" | "ready" | "reopened"
        )
    {
        return Err(RpcError::Invalid);
    }
    if let Some(a) = v.get("attributions") {
        if !a.is_array() || a.as_array().is_some_and(|x| x.len() > 1000) {
            return Err(RpcError::Invalid);
        }
    }
    let mut seen = HashSet::new();
    for r in responses(v)? {
        let code = text(r, "indicator_code")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or(RpcError::Invalid)?;
        if !seen.insert(code)
            || optional(r, "response_code").is_some_and(|s| !matches!(s.as_str(), "1" | "2" | "3"))
        {
            return Err(RpcError::Invalid);
        }
    }
    Ok(())
}

async fn staged_rows(
    tx: &mut Transaction<'_, Postgres>,
    batch: Uuid,
) -> Result<Vec<(String, String, i32, String)>> {
    Ok(sqlx::query_as::<_,(String,String,i32,String)>("SELECT source_key,source_sheet,source_row,row_payload::text
        FROM aureka_quality.quality_import_batch_rows WHERE batch_id=$1::text::uuid ORDER BY source_row,id")
        .bind(batch.to_string()).fetch_all(&mut **tx).await?)
}

async fn existing_source(
    tx: &mut Transaction<'_, Postgres>,
    b: &Batch,
    source_key: &str,
) -> Result<Option<Option<String>>> {
    Ok(sqlx::query_scalar::<_, Option<String>>(
        "SELECT record_id::text FROM aureka_quality.quality_import_source_rows
        WHERE room_id=$1 AND profile_year=$2 AND importer_key=$3 AND source_key=$4 FOR UPDATE",
    )
    .bind(b.room)
    .bind(b.year)
    .bind(&b.importer)
    .bind(source_key)
    .fetch_optional(&mut **tx)
    .await?)
}

async fn resolve_profile(
    tx: &mut Transaction<'_, Postgres>,
    b: &Batch,
    code: &str,
    grain: &str,
) -> Result<String> {
    sqlx::query_scalar::<_, String>(
        "SELECT id::text FROM aureka_quality.indicator_profiles
        WHERE room_id=$1 AND profile_year=$2 AND code=$3 AND measurement_grain=$4
        AND is_active AND status='published' FOR SHARE",
    )
    .bind(b.room)
    .bind(b.year)
    .bind(code)
    .bind(grain)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(RpcError::Invalid)
}

impl QualityRepository {
    pub async fn stage_quality_import_batch_rows(
        &self,
        actor: Uuid,
        batch: Uuid,
        rows: Vec<StageRow>,
    ) -> Result<Value> {
        if !(1..=250).contains(&rows.len()) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let (b, _) = load_batch(&mut tx, actor, batch).await?;
        if b.status != "staging" {
            return Err(RpcError::Forbidden);
        }
        if b.mode == "profiles_only" {
            return Err(RpcError::Invalid);
        }
        let mut added = 0_i32;
        let mut unchanged = 0_i32;
        for row in rows {
            let sheet = row.source_sheet.trim_matches(' ');
            if row.source_key.len() != 64
                || !row
                    .source_key
                    .bytes()
                    .all(|x| x.is_ascii_digit() || (b'a'..=b'f').contains(&x))
                || !(1..=120).contains(&sheet.chars().count())
                || row.source_row < 1
                || !row.row_payload.is_object()
                || !row
                    .row_payload
                    .get("record_payload")
                    .is_some_and(Value::is_object)
                || responses(&row.row_payload).is_err()
            {
                return Err(RpcError::Invalid);
            }
            let payload = row.row_payload.to_string();
            let old=sqlx::query_as::<_,(String,i32,bool)>("SELECT source_sheet,source_row,row_payload=$3::text::jsonb
                FROM aureka_quality.quality_import_batch_rows WHERE batch_id=$1::text::uuid AND source_key=$2")
                .bind(batch.to_string()).bind(&row.source_key).bind(&payload).fetch_optional(&mut *tx).await?;
            if let Some((old_sheet, old_row, same)) = old {
                if old_sheet != sheet || old_row != row.source_row || !same {
                    return Err(RpcError::Conflict);
                }
                unchanged += 1;
                continue;
            }
            sqlx::query("INSERT INTO aureka_quality.quality_import_batch_rows(batch_id,source_key,source_sheet,source_row,row_payload,row_checksum)
                VALUES($1::text::uuid,$2,$3,$4,$5::text::jsonb,md5(($5::text::jsonb)::text))")
                .bind(batch.to_string()).bind(&row.source_key).bind(sheet).bind(row.source_row).bind(&payload)
                .execute(&mut *tx).await?;
            added += 1;
        }
        let count=sqlx::query_scalar::<_,i64>("SELECT count(*) FROM aureka_quality.quality_import_batch_rows WHERE batch_id=$1::text::uuid")
            .bind(batch.to_string()).fetch_one(&mut *tx).await?;
        if count > i64::from(b.expected) {
            return Err(RpcError::Invalid);
        }
        sqlx::query("UPDATE aureka_quality.quality_import_batches SET updated_at=now(),
            summary_json=summary_json||jsonb_build_object('staged_rows',$2::bigint) WHERE id=$1::text::uuid")
            .bind(batch.to_string()).bind(count).execute(&mut *tx).await?;
        event(
            &mut tx,
            batch,
            actor,
            "rows_staged",
            serde_json::json!({"added_rows":added,"unchanged_rows":unchanged}),
        )
        .await?;
        tx.commit().await?;
        Ok(
            serde_json::json!({"success":true,"staged_count":added+unchanged,"added_count":added,"unchanged_count":unchanged}),
        )
    }

    /// Validate staged data and optional scoped master replacement.
    pub async fn validate_quality_import_batch(&self, actor: Uuid, batch: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let (b, role) = load_batch(&mut tx, actor, batch).await?;
        if !matches!(b.status.as_str(), "staging" | "validated") {
            return Err(RpcError::Forbidden);
        }
        let nprofiles = profile_count(&b)?;
        if b.mode == "data_only" {
            if nprofiles != 0 {
                return Err(RpcError::Invalid);
            }
        } else {
            if role != "ADMIN" {
                return Err(RpcError::Forbidden);
            }
            profile_set::validate_profiles(&b)?;
        }
        if b.status == "validated" {
            return Ok(
                serde_json::json!({"success":true,"batch_id":batch,"status":"validated",
                "staged_rows":b.expected,"profile_count":nprofiles,"replayed":true}),
            );
        }
        scope_lock(&mut tx, &b).await?;
        let rows = staged_rows(&mut tx, batch).await?;
        if rows.len() != b.expected as usize {
            return Err(RpcError::Invalid);
        }
        for (key, _, _, payload) in &rows {
            let v: Value = serde_json::from_str(payload).map_err(|_| RpcError::Database)?;
            check_row(&v, &b)?;
            let grain = text(&v["record_payload"], "measurement_grain").ok_or(RpcError::Invalid)?;
            for r in responses(&v)? {
                let code = text(r, "indicator_code").ok_or(RpcError::Invalid)?.trim();
                if b.mode == "profiles_and_data" {
                    if !b
                        .profiles
                        .as_array()
                        .ok_or(RpcError::Invalid)?
                        .iter()
                        .any(|p| {
                            text(p, "code").map(str::trim) == Some(code)
                                && text(p, "measurement_grain") == Some(grain)
                        })
                    {
                        return Err(RpcError::Invalid);
                    }
                } else {
                    resolve_profile(&mut tx, &b, code, grain).await?;
                }
            }
            if let Some(existing) = existing_source(&mut tx, &b, key).await? {
                if b.data_mode == "append" {
                    return Err(RpcError::Conflict);
                }
                if let Some(existing) = existing {
                    let id = Uuid::parse_str(&existing).map_err(|_| RpcError::Database)?;
                    let (room, _, status) = record_lock(&mut tx, id).await?;
                    if room != b.room || !matches!(status.as_str(), "draft" | "ready" | "reopened")
                    {
                        return Err(RpcError::Conflict);
                    }
                }
            }
        }
        let master = fingerprint(&mut tx, &b).await?;
        sqlx::query("UPDATE aureka_quality.quality_import_batches SET status='validated',updated_at=now(),
            summary_json=summary_json||jsonb_build_object('staged_rows',$2::integer,'profile_count',$4::integer,
            'validated_at',now(),'master_fingerprint',$3::text) WHERE id=$1::text::uuid")
            .bind(batch.to_string()).bind(b.expected).bind(master).bind(nprofiles as i32).execute(&mut *tx).await?;
        event(
            &mut tx,
            batch,
            actor,
            "validated",
            serde_json::json!({"rows":b.expected}),
        )
        .await?;
        tx.commit().await?;
        Ok(
            serde_json::json!({"success":true,"batch_id":batch,"status":"validated","staged_rows":b.expected,"profile_count":nprofiles}),
        )
    }

    /// Entire scoped workbook commit is atomic. Retries return the recorded outcome.
    pub async fn commit_quality_import_batch(&self, actor: Uuid, batch: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let (b, role) = load_batch(&mut tx, actor, batch).await?;
        if !matches!(b.status.as_str(), "validated" | "committed") {
            return Err(RpcError::Forbidden);
        }
        let nprofiles = profile_count(&b)?;
        if b.mode == "data_only" {
            if nprofiles != 0 {
                return Err(RpcError::Invalid);
            }
        } else {
            if role != "ADMIN" {
                return Err(RpcError::Forbidden);
            }
            profile_set::validate_profiles(&b)?;
        }
        if b.status == "committed" {
            return Ok(
                serde_json::json!({"success":true,"batch_id":batch,"status":"committed",
                "imported_rows":b.summary.get("committed_rows").and_then(Value::as_i64).unwrap_or(i64::from(b.expected)),
                "profile_count":nprofiles,"profile_result":b.summary.get("profile_result").cloned().unwrap_or_else(|| serde_json::json!({})),"replayed":true}),
            );
        }
        scope_lock(&mut tx, &b).await?;
        let master = fingerprint(&mut tx, &b).await?;
        if text(&b.summary, "master_fingerprint") != Some(master.as_str()) {
            return Err(RpcError::Conflict);
        }
        let rows = staged_rows(&mut tx, batch).await?;
        if rows.len() != b.expected as usize {
            return Err(RpcError::Conflict);
        }
        let profile_result = if b.mode == "data_only" {
            serde_json::json!({})
        } else {
            profile_set::replace_profiles(&mut tx, &b, actor).await?
        };
        for (key, sheet, number, payload) in rows {
            let v: Value = serde_json::from_str(&payload).map_err(|_| RpcError::Database)?;
            check_row(&v, &b)?;
            let existing = existing_source(&mut tx, &b, &key).await?;
            if existing.is_some() && b.data_mode == "append" {
                return Err(RpcError::Conflict);
            }
            let record_id = existing
                .as_ref()
                .and_then(Option::as_ref)
                .map(|s| Uuid::parse_str(s))
                .transpose()
                .map_err(|_| RpcError::Database)?;
            let mut p = v["record_payload"].clone();
            p["room_id"] = serde_json::json!(b.room);
            p["profile_year"] = serde_json::json!(b.year);
            if p.get("status").is_none() {
                p["status"] = serde_json::json!("ready");
            }
            let grain = text(&p, "measurement_grain").ok_or(RpcError::Invalid)?;
            let mut mapped = Vec::new();
            for r in responses(&v)? {
                let profile = resolve_profile(
                    &mut tx,
                    &b,
                    text(r, "indicator_code").ok_or(RpcError::Invalid)?.trim(),
                    grain,
                )
                .await?;
                let mut r = r.as_object().ok_or(RpcError::Invalid)?.clone();
                r.remove("indicator_code");
                r.insert("indicator_id".to_owned(), Value::String(profile));
                mapped.push(Value::Object(r));
            }
            let mut attrs = v
                .get("attributions")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if let Some(id) = record_id {
                let (room, _, status) = record_lock(&mut tx, id).await?;
                if room != b.room || !matches!(status.as_str(), "draft" | "ready" | "reopened") {
                    return Err(RpcError::Conflict);
                }
                if attrs.is_empty() {
                    let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(jsonb_build_object(
                        'staff_id',staff_id,'field_key',field_key,'attribution_type',attribution_type)
                        ORDER BY field_key,staff_id),'[]'::jsonb)::text FROM aureka_quality.quality_record_staff_attributions
                        WHERE record_id=$1::text::uuid").bind(id.to_string()).fetch_one(&mut *tx).await?;
                    attrs = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
                }
            }
            let saved = Self::save_logbook_in_transaction(
                &mut tx,
                actor,
                SaveLogbook {
                    record_id,
                    payload: p,
                    responses: mapped,
                    attributions: attrs,
                },
            )
            .await?;
            sqlx::query("INSERT INTO aureka_quality.quality_import_source_rows
                (room_id,profile_year,importer_key,source_key,source_sheet,source_row,file_sha256,record_id,batch_id)
                VALUES($1,$2,$3,$4,$5,$6,$7,$8::text::uuid,$9::text::uuid)
                ON CONFLICT(room_id,profile_year,importer_key,source_key) DO UPDATE SET
                record_id=excluded.record_id,batch_id=excluded.batch_id,source_sheet=excluded.source_sheet,
                source_row=excluded.source_row,file_sha256=excluded.file_sha256,updated_at=now()
                WHERE $10::boolean")
                .bind(b.room).bind(b.year).bind(&b.importer).bind(key).bind(sheet).bind(number).bind(&b.sha)
                .bind(saved.record_id.to_string()).bind(batch.to_string()).bind(b.data_mode=="upsert")
                .execute(&mut *tx).await.and_then(|r| if r.rows_affected()==1 {Ok(r)} else {Err(sqlx::Error::RowNotFound)})?;
        }
        sqlx::query("UPDATE aureka_quality.quality_import_batches SET status='committed',committed_by=$2::text::uuid,
            committed_at=now(),updated_at=now(),summary_json=summary_json||jsonb_build_object(
            'committed_rows',$3::integer,'committed_at',now(),'profile_result',$4::text::jsonb) WHERE id=$1::text::uuid")
            .bind(batch.to_string()).bind(actor.to_string()).bind(b.expected).bind(profile_result.to_string()).execute(&mut *tx).await?;
        event(
            &mut tx,
            batch,
            actor,
            "committed",
            serde_json::json!({"rows":b.expected,"profiles":nprofiles,"data_mode":b.data_mode}),
        )
        .await?;
        tx.commit().await?;
        Ok(
            serde_json::json!({"success":true,"batch_id":batch,"status":"committed","imported_rows":b.expected,"profile_count":nprofiles,"profile_result":profile_result}),
        )
    }
}
