//! Native legacy workbook adapter: Rawat Jalan provider-day rows.
use super::*;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutpatientImportRow {
    pub payload: Value,
    #[serde(default)]
    pub responses: Vec<Value>,
    #[serde(default)]
    pub attributions: Vec<Value>,
}
fn validate(row: &OutpatientImportRow) -> Result<(i32, String)> {
    let p = &row.payload;
    if !p.is_object()
        || integer(p, "room_id") != Some(11)
        || text(p, "measurement_grain") != Some("provider_day")
        || text(p, "status") != Some("ready")
        || p["review_required"] != false
    {
        return Err(RpcError::Invalid);
    }
    let year = integer(p, "profile_year")
        .filter(|y| (2020..=2100).contains(y))
        .ok_or(RpcError::Invalid)? as i32;
    let day = date(p, "record_date")?.ok_or(RpcError::Invalid)?;
    if day.get(..4).and_then(|y| y.parse::<i32>().ok()) != Some(year) {
        return Err(RpcError::Invalid);
    }
    let f = &p["core_data"]["form_fields"];
    let clinic = text(f, "Klinik")
        .map(|s| s.trim_matches(' '))
        .filter(|s| !s.is_empty())
        .ok_or(RpcError::Invalid)?;
    let doctor = text(f, "Dokter")
        .map(|s| s.trim_matches(' '))
        .filter(|s| !s.is_empty())
        .ok_or(RpcError::Invalid)?;
    let minutes = field(f, "Waktu Tunggu Rawat Jalan (Menit)").ok_or(RpcError::Invalid)?;
    let valid = minutes.split_once('.').map_or_else(
        || !minutes.is_empty() && minutes.bytes().all(|b| b.is_ascii_digit()),
        |(a, b)| {
            !a.is_empty()
                && !b.is_empty()
                && a.bytes().all(|b| b.is_ascii_digit())
                && b.bytes().all(|b| b.is_ascii_digit())
        },
    );
    if !valid
        || minutes.len() > 128
        || !minutes
            .parse::<f64>()
            .is_ok_and(|v| v.is_finite() && (0.0..=1440.0).contains(&v))
    {
        return Err(RpcError::Invalid);
    }
    let key = format!("11:{day}:{clinic}:{doctor}");
    if text(p, "subject_key") != Some(key.as_str()) {
        return Err(RpcError::Invalid);
    }
    Ok((year, key))
}
impl QualityRepository {
    pub async fn import_outpatient_logbook_batch(
        &self,
        actor: Uuid,
        rows: Vec<OutpatientImportRow>,
    ) -> Result<Value> {
        if !(1..=100).contains(&rows.len()) {
            return Err(RpcError::Invalid);
        }
        let mut prepared = Vec::new();
        let mut years = std::collections::BTreeSet::new();
        for row in rows {
            let (year, key) = validate(&row)?;
            years.insert(year);
            prepared.push((year, key, row));
        }
        let mut tx = self.pool.begin().await?;
        let (role, primary) = actor_role(&mut tx, actor).await?;
        if !matches!(role.as_str(), "ADMIN" | "PMKP" | "PIC") {
            return Err(RpcError::Forbidden);
        }
        room_access(&mut tx, actor, &role, primary, 11).await?;
        for year in years {
            lock_profile_year(&mut tx, year).await?;
        }
        let received = prepared.len();
        let mut imported = 0;
        let mut skipped = 0;
        for (year, key, row) in prepared {
            let exists=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_quality.quality_records
                WHERE room_id=11 AND profile_year=$1 AND measurement_grain='provider_day' AND subject_key=$2 AND status<>'archived')")
                .bind(year).bind(&key).fetch_one(&mut *tx).await?;
            if exists {
                skipped += 1;
                continue;
            }
            // Concurrent uniqueness conflicts fail closed and roll back this batch;
            // do not swallow unrelated constraint failures as successful skips.
            Self::save_logbook_in_transaction(
                &mut tx,
                actor,
                SaveLogbook {
                    record_id: None,
                    payload: row.payload,
                    responses: row.responses,
                    attributions: row.attributions,
                },
            )
            .await?;
            imported += 1;
        }
        tx.commit().await?;
        Ok(
            serde_json::json!({"received_count":received,"imported_count":imported,"skipped_existing_count":skipped}),
        )
    }
}
