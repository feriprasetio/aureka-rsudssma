//! Native SPM repository candidates. Shared source rows are calculator-only.
//! No production routes or grants; verified actor is supplied by the server.
use super::canonical_encounter::require;
use super::governance_rpc::{Caller, me};
use super::*;
fn allowed(c: &Caller) -> bool {
    matches!(
        c.role.as_str(),
        "ADMIN"
            | "PMKP"
            | "MANAGEMENT"
            | "KABID"
            | "DIREKTUR"
            | "DEWAN_PENGAWAS"
            | "PIC"
            | "VALIDATOR"
    )
}
fn year_ok(y: i32) -> Result<()> {
    if (1900..=2200).contains(&y) {
        Ok(())
    } else {
        Err(RpcError::Invalid)
    }
}
fn parse(s: String) -> Result<Value> {
    serde_json::from_str(&s).map_err(|_| RpcError::Database)
}
async fn shared(tx: &mut Transaction<'_, Postgres>, actor: Uuid, year: i32) -> Result<bool> {
    year_ok(year)?;
    let c = me(tx, actor).await?;
    if !allowed(&c) {
        return Ok(false);
    }
    require(tx, &c, "quality.read.aggregate").await?;
    Ok(
        sqlx::query_scalar::<_, bool>("SELECT aureka_quality.spm_shared_policy($1,$2::text::uuid)")
            .bind(year)
            .bind(actor.to_string())
            .fetch_one(&mut **tx)
            .await?,
    )
}
async fn audit_spm(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    kind: &str,
    id: &str,
    before: Option<&str>,
    after: &str,
) -> Result<()> {
    sqlx::query("INSERT INTO aureka_quality.spm_audit_log(entity_type,entity_id,action,before_json,after_json,actor_id)
        VALUES($1,$2::text::uuid,$3,$4::text::jsonb,$5::text::jsonb,$6::text::uuid)")
        .bind(kind).bind(id).bind(if before.is_some(){"UPDATE"}else{"INSERT"}).bind(before.unwrap_or("{}"))
        .bind(after).bind(actor.to_string()).execute(&mut **tx).await?;
    Ok(())
}
const VISITE: &str = r#"SELECT (WITH source_profiles(room_id,indicator_code) AS (
    VALUES
      (14::bigint,'14.4'::text),
      (18::bigint,'18.4'::text),
      (19::bigint,'19.8'::text),
      (20::bigint,'20.8'::text),
      (22::bigint,'22.7'::text),
      (23::bigint,'23.5'::text),
      (24::bigint,'24.8'::text),
      (25::bigint,'25.12'::text),
      (26::bigint,'26.7'::text),
      (27::bigint,'27.9'::text),
      (37::bigint,'37.6'::text)
  ),
  monthly AS (
    SELECT
      EXTRACT(MONTH FROM qr.record_date)::integer AS month,
      COUNT(*)::integer AS denominator,
      COUNT(*) FILTER (
        WHERE response.value->>'code'='1'
          AND (response.value->>'answer'='Visite Hari Kerja (06.00-14.00)' OR (response.value->>'resolution_action'='source_text_code' AND response.value->>'review_status'='classified' AND response.value->>'numerator'='true'))
          AND COALESCE(response.value->>'mapping_status','mapped')
            NOT IN ('source_code_conflict','ambiguous_master','not_in_master')
      )::integer AS numerator
    FROM aureka_quality.quality_records qr
    JOIN source_profiles s ON s.room_id=qr.room_id
    CROSS JOIN LATERAL (
      SELECT qr.core_data->'indicator_values'->s.indicator_code AS value
    ) response
    WHERE qr.profile_year=$1
      AND qr.record_date >= make_date($1,1,1)
      AND qr.record_date < make_date($1+1,1,1)
      AND qr.status IN ('ready','validated')
      AND qr.measurement_grain='patient_episode'
      AND response.value IS NOT NULL
      AND NOT (coalesce(response.value->>'resolution_action','')='source_text_exclusion' AND coalesce(response.value->>'review_status','')='classified' AND coalesce(response.value->>'eligible','')='false' AND coalesce(response.value->>'denominator','')='false')
    GROUP BY EXTRACT(MONTH FROM qr.record_date)
  )
  SELECT COALESCE(jsonb_agg(
    jsonb_build_object(
      'month',m.month,
      'numerator',COALESCE(x.numerator,0),
      'denominator',COALESCE(x.denominator,0)
    ) ORDER BY m.month
  ),'[]'::jsonb) FROM generate_series(1,12) AS m(month)
  LEFT JOIN monthly x ON x.month=m.month)::text"#;
const FALLS: &str = r#"SELECT (WITH monthly AS (
    SELECT
      EXTRACT(MONTH FROM qr.record_date)::integer AS month,
      COUNT(*)::integer AS denominator
    FROM aureka_quality.quality_records qr
    WHERE qr.profile_year=$1
      AND qr.record_date >= make_date($1,1,1)
      AND qr.record_date < make_date($1+1,1,1)
      AND qr.room_id = ANY(ARRAY[14,18,19,20,22,23,24,25,26,27,37]::bigint[])
      AND qr.status IN ('ready','validated')
      AND qr.measurement_grain='patient_episode'
    GROUP BY EXTRACT(MONTH FROM qr.record_date)
  )
  SELECT COALESCE(jsonb_agg(
    jsonb_build_object(
      'month',m.month,
      'denominator',COALESCE(x.denominator,0)
    ) ORDER BY m.month
  ),'[]'::jsonb) FROM generate_series(1,12) AS m(month)
  LEFT JOIN monthly x ON x.month=m.month)::text"#;
const PAGE: &str = r#"SELECT (with profiles as materialized(select id,code,room_id from aureka_quality.spm_shared_profiles($1)),
 src as materialized(select r.id,r.room_id,r.record_date,r.status,r.created_at,r.updated_at,r.core_data from aureka_quality.spm_shared_records($1) r order by r.id limit $3 offset $2),
 projected as(
 select s.id,s.room_id,s.record_date,s.status,s.created_at,s.updated_at,
 jsonb_build_object('record_date',s.core_data->'record_date','admission_at',s.core_data->'admission_at',
 'source_import',jsonb_build_object('exclude_from_profile_year_metrics',s.core_data->'source_import'->'exclude_from_profile_year_metrics'),
 'form_fields',(select coalesce(jsonb_object_agg(key,value),'{}') from jsonb_each(case when jsonb_typeof(coalesce(s.core_data->'form_fields',s.core_data->'form_data'))='object' then coalesce(s.core_data->'form_fields',s.core_data->'form_data') else '{}'::jsonb end) where key in ('Tanggal pengamatan','Tanggal Masuk','Tanggal Audit','Tanggal Aduan','Tanggal Dilayani','Tanggal Permintaan')),
 'indicator_values',(select coalesce(jsonb_object_agg(v.key,aureka_quality.spm_project_response(v.value)),'{}') from jsonb_each(case when jsonb_typeof(s.core_data->'indicator_values')='object' then s.core_data->'indicator_values' else '{}'::jsonb end) v
 where exists(select 1 from profiles p where p.room_id=s.room_id and v.key in (p.code,p.id::text)))) as core_data
 from src s),
 reviews as(select x.record_id,x.indicator_id,x.review_status,x.response_code,x.response_label,aureka_quality.spm_project_response(x.raw_value) as raw_value from aureka_quality.quality_record_responses x join src s on s.id=x.record_id join profiles p on p.id=x.indicator_id and p.room_id=s.room_id)
 select jsonb_build_object('rows',(select coalesce(jsonb_agg(to_jsonb(projected) order by id),'[]') from projected),'reviews',(select coalesce(jsonb_agg(to_jsonb(reviews) order by record_id,indicator_id),'[]') from reviews)))::text"#;
const INVALID_INPUT: &str = r#"SELECT EXISTS(SELECT 1 FROM jsonb_to_recordset($1::text::jsonb) x(indicator_id uuid,period_month smallint,room_id bigint,input_json jsonb,notes text) JOIN aureka_quality.spm_indicators i ON i.id=x.indicator_id WHERE EXISTS(SELECT 1 FROM jsonb_each(x.input_json) v WHERE CASE WHEN jsonb_typeof(v.value)='number' THEN (v.value#>>'{}')::numeric<0 ELSE true END) OR NOT coalesce(CASE
 WHEN i.source_mode='quality_denominator_linked' THEN x.input_json ? 'numerator' AND (x.input_json-'numerator')='{}'::jsonb AND x.room_id IS NULL
 WHEN i.calculation_config->>'method'='manual_value' THEN x.input_json ? 'value' AND (x.input_json-'value')='{}'::jsonb
 WHEN i.calculation_config->>'method'='score_to_percent' THEN x.input_json ?& ARRAY['score_mean','respondents'] AND (x.input_json-ARRAY['score_mean','respondents'])='{}'::jsonb AND (x.input_json->>'respondents')::numeric>0 AND (x.input_json->>'score_mean')::numeric<=coalesce((i.calculation_config->>'scale_max')::numeric,4)
 WHEN i.calculation_config->>'method' IN ('ratio','time_average','no_event_rate') THEN x.input_json ?& ARRAY['numerator','denominator'] AND (x.input_json-ARRAY['numerator','denominator'])='{}'::jsonb AND ((x.input_json->>'denominator')::numeric>0 OR ((x.input_json->>'denominator')::numeric=0 AND (x.input_json->>'numerator')::numeric=0)) AND (i.calculation_config->>'method'<>'no_event_rate' OR (x.input_json->>'numerator')::numeric<=(x.input_json->>'denominator')::numeric)
 ELSE false END,false))"#;
const INVALID_DENOMINATOR: &str = r#"SELECT EXISTS(SELECT 1 FROM jsonb_to_recordset($1::text::jsonb) x(indicator_id uuid,period_month smallint,room_id bigint,input_json jsonb,notes text) JOIN aureka_quality.spm_indicators i ON i.id=x.indicator_id WHERE i.source_mode='quality_denominator_linked' AND (x.input_json->>'numerator')::numeric > (SELECT count(*) FROM aureka_quality.quality_records r WHERE r.profile_year=$2 AND r.archived_at IS NULL AND r.status IN ('ready','validated') AND r.measurement_grain='patient_episode' AND extract(month from r.record_date)=x.period_month AND r.room_id IN (SELECT (j#>>'{}')::bigint FROM jsonb_array_elements(i.source_config->'source_room_ids') j)))"#;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SpmImportRow {
    pub indicator_id: Uuid,
    pub period_month: i16,
    pub room_id: Option<i64>,
    pub input_json: Value,
    pub notes: Option<String>,
}
impl QualityRepository {
    pub async fn ensure_spm_profile(&self, actor: Uuid, year: i32) -> Result<Value> {
        year_ok(year)?;
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !allowed(&c) {
            return Err(RpcError::Forbidden);
        }
        sqlx::query("SELECT pg_advisory_xact_lock(175030,$1)")
            .bind(year)
            .execute(&mut *tx)
            .await?;
        let expected=sqlx::query_scalar::<_,i64>("SELECT count(*) FROM aureka_quality.spm_indicators WHERE profile_year=2026 AND is_active")
            .fetch_one(&mut *tx).await?;
        if expected == 0 {
            return Err(RpcError::Conflict);
        }
        let rows=sqlx::query_as::<_,(String,String)>("WITH inserted AS (
            INSERT INTO aureka_quality.spm_indicators(profile_year,code,group_name,group_order,indicator_order,title,
            target_operator,target_value,target_text,unit_of_measure,numerator_definition,denominator_definition,owner_room_id,
            source_mode,source_config,calculation_config,is_active,created_by,updated_by)
            SELECT $1,code,group_name,group_order,indicator_order,title,target_operator,target_value,target_text,unit_of_measure,
            numerator_definition,denominator_definition,owner_room_id,source_mode,source_config,calculation_config,is_active,$2::text::uuid,$2::text::uuid
            FROM aureka_quality.spm_indicators WHERE profile_year=2026 AND is_active ON CONFLICT(profile_year,code) DO NOTHING RETURNING *)
            SELECT id::text,to_jsonb(i)::text FROM inserted i").bind(year).bind(actor.to_string()).fetch_all(&mut *tx).await?;
        let total=sqlx::query_scalar::<_,i64>("SELECT count(*) FROM aureka_quality.spm_indicators WHERE profile_year=$1 AND is_active")
            .bind(year).fetch_one(&mut *tx).await?;
        if total != expected {
            return Err(RpcError::Conflict);
        }
        for (id, row) in &rows {
            audit_spm(&mut tx, actor, "indicator_config", id, None, row).await?;
        }
        tx.commit().await?;
        Ok(
            serde_json::json!({"year":year,"inserted":rows.len(),"indicators":total,"source_year":2026,"ready":true}),
        )
    }
    pub async fn spm_shared_source_access(&self, actor: Uuid, year: i32) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let allowed = shared(&mut tx, actor, year).await?;
        tx.commit().await?;
        Ok(allowed)
    }
    pub async fn spm_shared_source_manifest(&self, actor: Uuid, year: i32) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        if !shared(&mut tx, actor, year).await? {
            return Err(RpcError::Forbidden);
        }
        let raw =
            sqlx::query_scalar::<_, String>("SELECT aureka_quality.spm_shared_manifest($1)::text")
                .bind(year)
                .fetch_one(&mut *tx)
                .await?;
        tx.commit().await?;
        parse(raw)
    }
    pub async fn spm_shared_source_page(
        &self,
        actor: Uuid,
        year: i32,
        offset: i64,
        limit: i64,
    ) -> Result<Value> {
        if !(0..=100000).contains(&offset) || !(1..=400).contains(&limit) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        if !shared(&mut tx, actor, year).await? {
            return Err(RpcError::Forbidden);
        }
        let raw = sqlx::query_scalar::<_, String>(PAGE)
            .bind(year)
            .bind(offset)
            .bind(limit)
            .fetch_one(&mut *tx)
            .await?;
        tx.commit().await?;
        parse(raw)
    }
    pub async fn spm_quality_source_summary(&self, actor: Uuid, year: i32) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *tx)
            .await?;
        if !shared(&mut tx, actor, year).await? {
            return Err(RpcError::Forbidden);
        }
        let visite = parse(
            sqlx::query_scalar::<_, String>(VISITE)
                .bind(year)
                .fetch_one(&mut *tx)
                .await?,
        )?;
        let falls = parse(
            sqlx::query_scalar::<_, String>(FALLS)
                .bind(year)
                .fetch_one(&mut *tx)
                .await?,
        )?;
        tx.commit().await?;
        Ok(serde_json::json!({"visite":visite,"falls":falls}))
    }
    pub async fn unified_spm_import(
        &self,
        actor: Uuid,
        year: i32,
        file_sha: &str,
        rows: Vec<SpmImportRow>,
    ) -> Result<Value> {
        year_ok(year)?;
        if rows.is_empty()
            || rows.len() > 5000
            || file_sha.len() != 64
            || !file_sha
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(RpcError::Invalid);
        }
        let mut keys = HashSet::new();
        for row in &rows {
            if row.indicator_id.is_nil()
                || !(1..=12).contains(&row.period_month)
                || row.room_id.is_some_and(|r| r <= 0)
                || !row.input_json.is_object()
                || row.notes.as_ref().is_some_and(|s| s.chars().count() > 2000)
                || !keys.insert((row.indicator_id, row.period_month, row.room_id))
            {
                return Err(RpcError::Invalid);
            }
        }
        let payload = serde_json::to_string(&rows).map_err(|_| RpcError::Invalid)?;
        if payload.len() > 4_000_000 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(
            c.role.as_str(),
            "ADMIN" | "PMKP" | "PIC" | "MANAGEMENT" | "KABID" | "DIREKTUR"
        ) {
            return Err(RpcError::Forbidden);
        }
        sqlx::query("SELECT pg_advisory_xact_lock(175030,$1)")
            .bind(year)
            .execute(&mut *tx)
            .await?;
        for r in &rows {
            let (mode, owner) = sqlx::query_as::<_, (String, Option<i64>)>(
                "SELECT source_mode,owner_room_id FROM aureka_quality.spm_indicators
                WHERE id=$1::text::uuid AND profile_year=$2 AND is_active FOR SHARE",
            )
            .bind(r.indicator_id.to_string())
            .bind(year)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(RpcError::Forbidden)?;
            if !matches!(mode.as_str(), "standalone" | "quality_denominator_linked") {
                return Err(RpcError::Forbidden);
            }
            if let Some(room) = r.room_id
                && sqlx::query_scalar::<_, i64>(
                    "SELECT id FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
                )
                .bind(room)
                .fetch_optional(&mut *tx)
                .await?
                .is_none()
            {
                return Err(RpcError::Forbidden);
            }
            if c.role == "PIC" {
                room_access(
                    &mut tx,
                    actor,
                    &c.role,
                    c.primary,
                    r.room_id.or(owner).ok_or(RpcError::Forbidden)?,
                )
                .await?;
            }
        }
        if sqlx::query_scalar::<_, bool>(INVALID_INPUT)
            .bind(&payload)
            .fetch_one(&mut *tx)
            .await?
            || sqlx::query_scalar::<_, bool>(INVALID_DENOMINATOR)
                .bind(&payload)
                .bind(year)
                .fetch_one(&mut *tx)
                .await?
        {
            return Err(RpcError::Invalid);
        }
        let hash=sqlx::query_scalar::<_,String>("SELECT encode(sha256(convert_to(jsonb_agg(to_jsonb(x) ORDER BY x.indicator_id,x.period_month,x.room_id)::text,'UTF8')),'hex')
            FROM jsonb_to_recordset($1::text::jsonb) x(indicator_id uuid,period_month smallint,room_id bigint,input_json jsonb,notes text)")
            .bind(&payload).fetch_one(&mut *tx).await?;
        if let Some(raw)=sqlx::query_scalar::<_,String>("SELECT jsonb_build_object('batch_id',id,'written',expected_rows,
            'inserted',inserted_rows,'updated',updated_rows,'unchanged',unchanged_rows,'replayed',true)::text
            FROM aureka_quality.unified_import_receipts WHERE actor_id=$1::text::uuid AND module_key='spm' AND profile_year=$2
            AND file_sha256=$3 AND payload_sha256=$4").bind(actor.to_string()).bind(year).bind(file_sha).bind(&hash).fetch_optional(&mut *tx).await?{
            tx.commit().await?;return parse(raw);
        }
        let (mut inserted, mut updated, mut unchanged) = (0i32, 0i32, 0i32);
        let mut sorted = rows;
        sorted.sort_unstable_by_key(|r| (r.indicator_id, r.period_month, r.room_id));
        for r in sorted {
            let old=sqlx::query_as::<_,(String,String,bool,String)>("SELECT id::text,status,input_json=$5::text::jsonb,to_jsonb(m)::text
                FROM aureka_quality.spm_monthly_measurements m WHERE indicator_id=$1::text::uuid AND profile_year=$2
                AND period_month=$3 AND room_id IS NOT DISTINCT FROM $4::bigint FOR UPDATE")
                .bind(r.indicator_id.to_string()).bind(year).bind(r.period_month).bind(r.room_id).bind(r.input_json.to_string())
                .fetch_optional(&mut *tx).await?;
            let (key, after, before) = if let Some((key, status, same, before)) = old {
                if same {
                    unchanged += 1;
                    continue;
                }
                if status == "validated" {
                    return Err(RpcError::Conflict);
                }
                let after=sqlx::query_scalar::<_,String>("UPDATE aureka_quality.spm_monthly_measurements m SET input_json=$2::text::jsonb,
                    status='submitted',notes=$3,updated_by=$4::text::uuid,updated_at=now() WHERE id=$1::text::uuid AND status<>'validated' RETURNING to_jsonb(m)::text")
                    .bind(&key).bind(r.input_json.to_string()).bind(r.notes).bind(actor.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
                updated += 1;
                (key, after, Some(before))
            } else {
                let (key,after)=sqlx::query_as::<_,(String,String)>("INSERT INTO aureka_quality.spm_monthly_measurements AS m
                    (indicator_id,profile_year,period_month,room_id,input_json,status,notes,entered_by,updated_by)
                    VALUES($1::text::uuid,$2,$3,$4,$5::text::jsonb,'submitted',$6,$7::text::uuid,$7::text::uuid) RETURNING id::text,to_jsonb(m)::text")
                    .bind(r.indicator_id.to_string()).bind(year).bind(r.period_month).bind(r.room_id).bind(r.input_json.to_string())
                    .bind(r.notes).bind(actor.to_string()).fetch_one(&mut *tx).await?;
                inserted += 1;
                (key, after, None)
            };
            audit_spm(
                &mut tx,
                actor,
                "monthly_measurement",
                &key,
                before.as_deref(),
                &after,
            )
            .await?;
        }
        let total = inserted + updated + unchanged;
        let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.unified_import_receipts(actor_id,module_key,profile_year,file_sha256,
            payload_sha256,expected_rows,inserted_rows,updated_rows,unchanged_rows)
            VALUES($1::text::uuid,'spm',$2,$3,$4,$5,$6,$7,$8) RETURNING id::text")
            .bind(actor.to_string()).bind(year).bind(file_sha).bind(hash).bind(total).bind(inserted).bind(updated).bind(unchanged).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        Ok(
            serde_json::json!({"batch_id":key,"written":total,"inserted":inserted,"updated":updated,"unchanged":unchanged,"replayed":false}),
        )
    }
}

impl QualityRepository {
    /// Complete SPM shared source computation in one repeatable-read source
    /// snapshot. No raw record, review, or profile payload leaves the service.
    pub async fn calculate_spm_shared_source(&self, actor: Uuid, year: i32) -> Result<Value> {
        year_ok(year)?;
        let mut tx = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *tx)
            .await?;
        if !shared(&mut tx, actor, year).await? {
            return Err(RpcError::Forbidden);
        }
        let manifest = parse(
            sqlx::query_scalar::<_, String>("SELECT aureka_quality.spm_shared_manifest($1)::text")
                .bind(year)
                .fetch_one(&mut *tx)
                .await?,
        )?;
        let count = manifest["records"]
            .as_u64()
            .filter(|n| *n <= 100000)
            .ok_or(RpcError::Conflict)?;
        let profiles = manifest["profiles"]
            .as_array()
            .filter(|a| a.len() == 11)
            .ok_or(RpcError::Conflict)?;
        let falls = manifest["falls"]
            .as_array()
            .filter(|a| a.len() == 12)
            .ok_or(RpcError::Conflict)?;
        let mut rows = Vec::new();
        let mut reviews = Vec::new();
        for offset in (0..count).step_by(400) {
            let limit = (count - offset).min(400);
            let page = parse(
                sqlx::query_scalar::<_, String>(PAGE)
                    .bind(year)
                    .bind(offset as i64)
                    .bind(limit as i64)
                    .fetch_one(&mut *tx)
                    .await?,
            )?;
            let page_rows = page["rows"]
                .as_array()
                .filter(|a| a.len() == limit as usize)
                .ok_or(RpcError::Conflict)?;
            let page_reviews = page["reviews"].as_array().ok_or(RpcError::Conflict)?;
            rows.extend(page_rows.iter().cloned());
            reviews.extend(page_reviews.iter().cloned());
            if reviews.len() > 2_000_000 {
                return Err(RpcError::Conflict);
            }
        }
        if rows.len() != count as usize {
            return Err(RpcError::Conflict);
        }
        let hydrated = aureka_engine::quality_results::hydrate(profiles, &rows, &reviews)
            .map_err(|_| RpcError::Conflict)?;
        let visite = aureka_engine::quality_results::spm_visite(profiles, &hydrated, year)
            .map_err(|_| RpcError::Conflict)?;
        let result = serde_json::json!({"year":year,"basis":"shared_quality_results_v1_candidate","source_statuses":["ready","validated"],"record_count":count,"profile_count":11,"visite":visite,"falls":falls});
        tx.commit().await?;
        Ok(result)
    }
}
