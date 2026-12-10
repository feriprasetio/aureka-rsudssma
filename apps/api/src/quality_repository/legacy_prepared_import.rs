//! Transitional importer bridge: exact source-specific preparation is read-only
//! PostgreSQL; authentication, authorization, transaction and all writes are Rust.
//! Not exposed as production routes. Raw patient payloads must not be logged.
use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub enum LegacyPreparedUnit {
    Gizi,
    Icu,
    Igd,
    Isolasi,
    Laboratorium,
    Nicu,
    Nifas,
    Anak,
    PenyakitDalam,
    Perinatologi,
    Farmasi,
    Ponek,
    Pengaduan,
    Saraf,
    Bedah,
    Timkordik,
}
struct Contract {
    room: i64,
    max: usize,
    query: &'static str,
    output: Output,
}
#[derive(Clone, Copy)]
enum Output {
    Counts,
    Imported,
    Mappings,
}
impl LegacyPreparedUnit {
    fn contract(self) -> Contract {
        let (room, max, query, output) = match self {
            Self::Gizi => (
                7,
                500,
                "SELECT aureka_quality.native_prepare_gizi_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Imported,
            ),
            Self::Icu => (
                14,
                20,
                "SELECT aureka_quality.native_prepare_icu_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Counts,
            ),
            Self::Igd => (
                6,
                500,
                "SELECT aureka_quality.native_prepare_igd_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Mappings,
            ),
            Self::Isolasi => (
                24,
                20,
                "SELECT aureka_quality.native_prepare_isolasi_inpatient_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Counts,
            ),
            Self::Laboratorium => (
                9,
                500,
                "SELECT aureka_quality.native_prepare_laboratorium_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Imported,
            ),
            Self::Nicu => (
                18,
                20,
                "SELECT aureka_quality.native_prepare_nicu_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Counts,
            ),
            Self::Nifas => (
                19,
                20,
                "SELECT aureka_quality.native_prepare_nifas_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Counts,
            ),
            Self::Anak => (
                22,
                20,
                "SELECT aureka_quality.native_prepare_pediatric_inpatient_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Counts,
            ),
            Self::PenyakitDalam => (
                25,
                20,
                "SELECT aureka_quality.native_prepare_penyakit_dalam_inpatient_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Counts,
            ),
            Self::Perinatologi => (
                20,
                20,
                "SELECT aureka_quality.native_prepare_perinatology_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Counts,
            ),
            Self::Farmasi => (
                5,
                25,
                "SELECT aureka_quality.native_prepare_pharmacy_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Counts,
            ),
            Self::Ponek => (
                33,
                20,
                "SELECT aureka_quality.native_prepare_ponek_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Counts,
            ),
            Self::Pengaduan => (
                1,
                500,
                "SELECT aureka_quality.native_prepare_quality_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Imported,
            ),
            Self::Saraf => (
                26,
                20,
                "SELECT aureka_quality.native_prepare_saraf_inpatient_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Counts,
            ),
            Self::Bedah => (
                23,
                20,
                "SELECT aureka_quality.native_prepare_surgical_inpatient_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Counts,
            ),
            Self::Timkordik => (
                30,
                50,
                "SELECT aureka_quality.native_prepare_timkordik_logbook_batch($1::text::uuid,$2::text::jsonb)::text",
                Output::Imported,
            ),
        };
        Contract {
            room,
            max,
            query,
            output,
        }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    received_count: usize,
    prepared: Vec<LegacyLogbookRow>,
    skipped_existing_count: usize,
    #[serde(default)]
    existing_mappings: Vec<Mapping>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Mapping {
    subject_key: String,
    record_id: Uuid,
}
fn scope(row: &LegacyLogbookRow, room: i64) -> Result<(&str, &str)> {
    let p = &row.payload;
    if !p.is_object()
        || integer(p, "room_id") != Some(room)
        || integer(p, "profile_year") != Some(2026)
        || text(p, "status") != Some("ready")
        || row.responses.len() > 1000
        || row.attributions.len() > 1000
    {
        return Err(RpcError::Invalid);
    }
    let grain = text(p, "measurement_grain")
        .filter(|g| allowed_grain(g))
        .ok_or(RpcError::Invalid)?;
    let key = text(p, "subject_key")
        .filter(|s| !s.trim().is_empty() && s.len() <= 1024)
        .ok_or(RpcError::Invalid)?;
    Ok((key, grain))
}
impl QualityRepository {
    pub async fn import_prepared_legacy_unit(
        &self,
        actor: Uuid,
        unit: LegacyPreparedUnit,
        rows: Vec<LegacyLogbookRow>,
    ) -> Result<Value> {
        let contract = unit.contract();
        if !(1..=contract.max).contains(&rows.len()) {
            return Err(RpcError::Invalid);
        }
        let mut keys = BTreeMap::new();
        let mut order = Vec::with_capacity(rows.len());
        for row in &rows {
            let (key, grain) = scope(row, contract.room)?;
            if keys.insert(key.to_owned(), grain.to_owned()).is_some() {
                return Err(RpcError::Invalid);
            }
            order.push(key.to_owned());
        }
        let raw = serde_json::to_string(
            &rows
                .iter()
                .map(|r| {
                    serde_json::json!({
                        "payload":&r.payload,"responses":&r.responses,"attributions":&r.attributions
                    })
                })
                .collect::<Vec<_>>(),
        )
        .map_err(|_| RpcError::Invalid)?;
        if raw.len() > 16_000_000 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let (role, primary) = actor_role(&mut tx, actor).await?;
        if !matches!(role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        room_access(&mut tx, actor, &role, primary, contract.room).await?;
        if sqlx::query_scalar::<_, i64>(
            "SELECT id FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
        )
        .bind(contract.room)
        .fetch_optional(&mut *tx)
        .await?
        .is_none()
        {
            return Err(RpcError::Forbidden);
        }
        lock_profile_year(&mut tx, 2026).await?;
        // Serializes this import family, including source-key checks. Other
        // direct writers must still respect the unique constraints and locks.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
            .bind(format!("aureka.legacy_logbook:2026:{}", contract.room))
            .execute(&mut *tx)
            .await?;
        let result = sqlx::query_scalar::<_, String>(contract.query)
            .bind(actor.to_string())
            .bind(raw)
            .fetch_one(&mut *tx)
            .await?;
        let plan: Plan = serde_json::from_str(&result).map_err(|_| RpcError::Database)?;
        if plan.received_count != rows.len()
            || plan.prepared.len().checked_add(plan.skipped_existing_count) != Some(rows.len())
        {
            return Err(RpcError::Conflict);
        }
        let mut seen = HashSet::new();
        for row in &plan.prepared {
            let (key, grain) = scope(row, contract.room)?;
            if keys.get(key).map(String::as_str) != Some(grain) || !seen.insert(key.to_owned()) {
                return Err(RpcError::Conflict);
            }
        }
        let mut mappings = BTreeMap::new();
        if matches!(contract.output, Output::Mappings) {
            if plan.existing_mappings.len() != plan.skipped_existing_count {
                return Err(RpcError::Conflict);
            }
            for mapping in plan.existing_mappings {
                if !keys.contains_key(&mapping.subject_key)
                    || !seen.insert(mapping.subject_key.clone())
                    || mapping.record_id.is_nil()
                {
                    return Err(RpcError::Conflict);
                }
                let verified=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_quality.quality_records
                    WHERE id=$1::text::uuid AND room_id=$2 AND profile_year=2026 AND subject_key=$3)")
                    .bind(mapping.record_id.to_string()).bind(contract.room).bind(&mapping.subject_key).fetch_one(&mut *tx).await?;
                if !verified {
                    return Err(RpcError::Conflict);
                }
                mappings.insert(mapping.subject_key.clone(), mapping);
            }
        } else if !plan.existing_mappings.is_empty() {
            return Err(RpcError::Conflict);
        }
        let mut imported = Vec::new();
        for row in plan.prepared {
            let key = text(&row.payload, "subject_key")
                .ok_or(RpcError::Invalid)?
                .to_owned();
            let saved = Self::save_logbook_in_transaction(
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
            let mapping = Mapping {
                subject_key: key.clone(),
                record_id: saved.record_id,
            };
            if matches!(contract.output, Output::Mappings) {
                mappings.insert(
                    key,
                    Mapping {
                        subject_key: mapping.subject_key.clone(),
                        record_id: mapping.record_id,
                    },
                );
            }
            imported.push(mapping);
        }
        let mut response = serde_json::json!({"received_count":rows.len(),"imported_count":imported.len(),"skipped_existing_count":plan.skipped_existing_count});
        match contract.output {
            Output::Counts => {}
            Output::Imported => {
                response["imported_records"] =
                    serde_json::to_value(imported).map_err(|_| RpcError::Database)?;
            }
            Output::Mappings => {
                let ordered = order
                    .into_iter()
                    .map(|key| mappings.remove(&key).ok_or(RpcError::Conflict))
                    .collect::<Result<Vec<_>>>()?;
                response["record_mappings"] =
                    serde_json::to_value(ordered).map_err(|_| RpcError::Database)?;
            }
        }
        tx.commit().await?;
        Ok(response)
    }
}
