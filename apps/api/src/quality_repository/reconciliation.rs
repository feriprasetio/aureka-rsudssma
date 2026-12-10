//! Source-warning reconciliation and protected classification candidates.
//! No source values are edited or synthesized. Warning review writes and audit
//! events commit together; all matching rows are locked before verification.
use super::*;

fn protected(v: &Value) -> bool {
    matches!(
        text(v, "resolution_action"),
        Some("source_text_code" | "source_text_exclusion")
    )
}
pub(super) async fn guard_source_reconciliation_decision(
    tx: &mut Transaction<'_, Postgres>,
    role: &str,
    input: &SaveLogbook,
) -> Result<()> {
    if matches!(role, "ADMIN" | "PMKP") {
        return Ok(());
    }
    if input.payload["core_data"]["indicator_values"]
        .as_object()
        .is_some_and(|o| o.values().any(protected))
        || input.responses.iter().any(|r| protected(&r["raw_value"]))
    {
        return Err(RpcError::Forbidden);
    }
    // Replacement deletes child rows; reject any edit that would erase a protected
    // decision. Stricter than source trigger, which only compares changed values.
    if let Some(record) = input.record_id {
        let found=sqlx::query_scalar::<_,bool>("SELECT EXISTS(
            SELECT 1 FROM aureka_quality.quality_records q
            CROSS JOIN LATERAL jsonb_each(CASE WHEN jsonb_typeof(q.core_data->'indicator_values')='object'
                THEN q.core_data->'indicator_values' ELSE '{}'::jsonb END) v
            WHERE q.id=$1::text::uuid AND v.value->>'resolution_action' IN ('source_text_code','source_text_exclusion')
            UNION ALL SELECT 1 FROM aureka_quality.quality_record_responses x
            WHERE x.record_id=$1::text::uuid AND x.raw_value->>'resolution_action' IN ('source_text_code','source_text_exclusion'))")
            .bind(record.to_string()).fetch_one(&mut **tx).await?;
        if found {
            return Err(RpcError::Forbidden);
        }
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WarningReview {
    pub room_id: i64,
    pub profile_year: i32,
    pub warning_hash: String,
    pub warning_text: String,
    pub reason: String,
}
const ICU_WARNING: &str =
    "Kolom gabungan BHP/Linen kosong; tidak ada asumsi pemetaan ke indikator 14.1 atau 14.10.";

async fn review_warning(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    p: &WarningReview,
    action: &str,
) -> Result<Value> {
    let warning = p.warning_text.trim_matches(' ');
    let reason = p.reason.trim_matches(' ');
    if p.room_id <= 0
        || !(2000..=2100).contains(&p.profile_year)
        || warning.is_empty()
        || reason.chars().count() < 10
        || p.warning_hash.len() != 32
    {
        return Err(RpcError::Invalid);
    }
    let (role, primary) = actor_role(tx, actor).await?;
    if !matches!(role.as_str(), "ADMIN" | "PMKP") {
        return Err(RpcError::Forbidden);
    }
    room_access(tx, actor, &role, primary, p.room_id).await?;
    let (hash, derived) = sqlx::query_as::<_, (String, bool)>(
        "SELECT md5($1::text),
        ($1 ~* '(cache formula|formula.*error|los.*berbeda|nilai.*los.*sumber)'
        AND $1 ~* '(dihitung ulang|nilai turunan|memakai tanggal)')",
    )
    .bind(warning)
    .fetch_one(&mut **tx)
    .await?;
    if hash != p.warning_hash {
        return Err(RpcError::Invalid);
    }
    let (state, audit_action) = match action {
        "accept_derived_value" if derived => ("resolved", "warning_accepted_derived_value"),
        "needs_source_correction" => (
            "needs_source_correction",
            "warning_marked_source_correction",
        ),
        "accept_verified_existing_data"
            if p.room_id == 14 && p.profile_year == 2026 && p.warning_text == ICU_WARNING =>
        {
            ("resolved", "warning_accepted_existing_data")
        }
        _ => return Err(RpcError::Invalid),
    };
    let rows=sqlx::query_as::<_,(String,bool)>("SELECT q.id::text,
        coalesce(nullif(btrim(q.core_data->'indicator_values'->'14.1'->>'source_value'),'') IS NOT NULL
        AND nullif(btrim(q.core_data->'form_fields'->>'Kekosongan BHP/Linen'),'') IS NOT NULL
        AND nullif(btrim(q.core_data->'source_import'->'source_bhp_linen'->>'source_value'),'') IS NOT NULL
        AND nullif(btrim(q.core_data->'source_import'->>'source_excel_row'),'') ~ '^[0-9]+$'
        AND nullif(btrim(q.core_data->'source_import'->'source_indicator_columns'->>'14.1'),'') IS NOT NULL,false)
        FROM aureka_quality.quality_records q WHERE q.room_id=$1 AND q.profile_year=$2 AND q.status<>'archived'
        AND EXISTS(SELECT 1 FROM jsonb_array_elements_text(CASE WHEN jsonb_typeof(q.core_data->'source_import'->'source_warnings')='array'
            THEN q.core_data->'source_import'->'source_warnings' ELSE '[]'::jsonb END) w(value) WHERE btrim(w.value)=$3)
        ORDER BY q.id FOR UPDATE OF q")
        .bind(p.room_id).bind(p.profile_year).bind(warning).fetch_all(&mut **tx).await?;
    if rows.is_empty() || (action == "accept_verified_existing_data" && rows.iter().any(|r| !r.1)) {
        return Err(RpcError::Conflict);
    }
    for (record, _) in &rows {
        let before = sqlx::query_scalar::<_, String>(
            "SELECT review_state FROM aureka_quality.quality_reconciliation_warning_reviews
            WHERE record_id=$1::text::uuid AND warning_hash=$2 FOR UPDATE",
        )
        .bind(record)
        .bind(&p.warning_hash)
        .fetch_optional(&mut **tx)
        .await?
        .unwrap_or_else(|| "pending".into());
        sqlx::query("INSERT INTO aureka_quality.quality_reconciliation_warning_reviews
            (room_id,profile_year,record_id,warning_hash,warning_text,review_state,action_type,decision_note,reviewed_by,reviewed_at)
            VALUES($1,$2,$3::text::uuid,$4,$5,$6,$7,$8,$9::text::uuid,now())
            ON CONFLICT(record_id,warning_hash) DO UPDATE SET review_state=excluded.review_state,
            action_type=excluded.action_type,decision_note=excluded.decision_note,reviewed_by=excluded.reviewed_by,reviewed_at=excluded.reviewed_at")
            .bind(p.room_id).bind(p.profile_year).bind(record).bind(&p.warning_hash).bind(warning)
            .bind(state).bind(action).bind(reason).bind(actor.to_string()).execute(&mut **tx).await?;
        let after = if action == "accept_verified_existing_data" {
            serde_json::json!({"review_state":state,"verified_indicator":"14.1","source_workbook_retained":true})
        } else {
            serde_json::json!({"review_state":state,"action_type":action})
        };
        sqlx::query("INSERT INTO aureka_quality.quality_reconciliation_audit
            (room_id,profile_year,record_id,action_type,issue_key,source_label,decision_note,before_json,after_json,actor_id,created_at)
            VALUES($1,$2,$3::text::uuid,$4,$5,$6,$7,$8::text::jsonb,$9::text::jsonb,$10::text::uuid,now())")
            .bind(p.room_id).bind(p.profile_year).bind(record).bind(audit_action).bind(&p.warning_hash).bind(warning)
            .bind(reason).bind(serde_json::json!({"review_state":before}).to_string()).bind(after.to_string()).bind(actor.to_string())
            .execute(&mut **tx).await?;
    }
    if action == "accept_verified_existing_data" {
        Ok(
            serde_json::json!({"success":true,"affected_count":rows.len(),"verified_count":rows.len(),"review_state":state}),
        )
    } else {
        Ok(
            serde_json::json!({"success":true,"action":action,"review_state":state,"affected_count":rows.len()}),
        )
    }
}

impl QualityRepository {
    pub async fn reconciliation_review_warning(
        &self,
        actor: Uuid,
        p: WarningReview,
        action: &str,
    ) -> Result<Value> {
        if !matches!(action, "accept_derived_value" | "needs_source_correction") {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let result = review_warning(&mut tx, actor, &p, action).await?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn reconciliation_accept_verified_warning(
        &self,
        actor: Uuid,
        p: WarningReview,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let result = review_warning(&mut tx, actor, &p, "accept_verified_existing_data").await?;
        tx.commit().await?;
        Ok(result)
    }
}
