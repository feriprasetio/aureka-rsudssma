//! Native PostgreSQL candidate for canonical Quality RPCs.
//! Not registered as HTTP routes. Actor UUID must be supplied by a verified server
//! session, never deserialized from a client request. Existing forced RLS/no grants
//! are intentionally unchanged. Do not use an owner/BYPASSRLS pool in production.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{PgPool, Postgres, Transaction};
use std::collections::HashSet;
use uuid::Uuid;
mod admin_rooms;
mod bulk_validation;
mod canonical_encounter;
mod clinical_audit;
mod clinical_event;
mod document_approvals;
mod document_knowledge;
mod education_certificates;
mod governance_actions;
mod governance_program;
mod governance_proposals;
mod governance_rpc;
mod identity_admin;
mod import_batch;
mod indicator_review;
mod inm_repository;
mod legacy_prepared_import;
mod legacy_unit_import;
mod meeting_minutes;
mod monthly_reporting;
mod nara_sessions;
mod outpatient_import;
mod patient_directory;
mod patient_index;
mod patient_safety;
mod performance;
mod profile_maintenance;
mod public_portal;
mod realcost_repository;
mod reconciliation;
mod reconciliation_bulk;
mod risk_workflow;
mod scoped_read_analytics;
mod specialty_import;
mod spm_repository;
mod spo_references;
mod staff_assignment;
mod system_capabilities;
mod unit_transfers;
mod workbook_mapping;
pub use admin_rooms::RoomInput;
pub use clinical_event::ClinicalEventInput;
pub use document_approvals::ArtifactVerification;
pub use education_certificates::EducationVerification;
pub use identity_admin::UnusedAccountMaintenance;
pub use identity_admin::{AdminUserList, PublicAuthThrottle, PublicReportLookup};
pub use import_batch::StageRow;
pub use inm_repository::InmSourceRepository;
pub use legacy_prepared_import::LegacyPreparedUnit;
pub use legacy_unit_import::LegacyLogbookRow;
pub use nara_sessions::{NaraOriginal, NaraTurn};
pub use outpatient_import::OutpatientImportRow;
pub use patient_directory::PatientIndexSearch;
pub use public_portal::PublicSnapshotReader;
pub use reconciliation::WarningReview;
pub use reconciliation_bulk::BulkScope;
pub use risk_workflow::RiskRatingInput;
pub use scoped_read_analytics::{NaraIcd10Mapping, PatientDirectoryPage};
pub use spm_repository::SpmImportRow;
pub use workbook_mapping::{HeaderMappingDelete, ImportSummaryWorker};

#[derive(Debug)]
pub enum RpcError {
    Invalid,
    Forbidden,
    Conflict,
    Database,
}
impl From<sqlx::Error> for RpcError {
    fn from(_: sqlx::Error) -> Self {
        Self::Database
    }
}
type Result<T> = std::result::Result<T, RpcError>;

#[derive(Clone)]
pub struct QualityRepository {
    pool: PgPool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveLogbook {
    pub record_id: Option<Uuid>,
    pub payload: Value,
    #[serde(default)]
    pub responses: Vec<Value>,
    #[serde(default)]
    pub attributions: Vec<Value>,
}
#[derive(Serialize)]
pub struct SavedRecord {
    pub record_id: Uuid,
}

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}
fn field(v: &Value, key: &str) -> Option<String> {
    match v.get(key)? {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        x => Some(x.to_string()),
    }
}
fn integer(v: &Value, key: &str) -> Option<i64> {
    let s = field(v, key)?;
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}
fn optional(v: &Value, key: &str) -> Option<String> {
    field(v, key).filter(|s| !s.is_empty())
}
fn object(v: &Value, key: &str) -> Result<String> {
    match v.get(key) {
        None => Ok("{}".into()),
        Some(x) if x.is_object() => Ok(x.to_string()),
        _ => Err(RpcError::Invalid),
    }
}
fn id(v: &Value, key: &str) -> Result<Uuid> {
    text(v, key)
        .and_then(|s| Uuid::parse_str(s).ok())
        .filter(|u| !u.is_nil())
        .ok_or(RpcError::Invalid)
}
fn allowed_grain(grain: &str) -> bool {
    matches!(
        grain,
        "patient_episode" | "provider_day" | "daily_metric" | "event" | "activity" | "aggregate"
    )
}
fn date(v: &Value, key: &str) -> Result<Option<String>> {
    let Some(s) = optional(v, key) else {
        return Ok(None);
    };
    if s.len() != 10 || aureka_engine::encounter_trace::history_iso_day(&s).is_none() {
        return Err(RpcError::Invalid);
    }
    Ok(Some(s))
}

async fn lock_profile_year(tx: &mut Transaction<'_, Postgres>, year: i32) -> Result<()> {
    let key = format!("aureka_quality.indicator_profile_set:{year}");
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
        .bind(key)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn actor_role(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
) -> Result<(String, Option<i64>)> {
    if actor.is_nil() {
        return Err(RpcError::Forbidden);
    }
    sqlx::query_as::<_, (String, Option<i64>)>(
        "SELECT r.code,p.primary_room_id FROM aureka_system.user_profiles p
         JOIN aureka_system.app_roles r ON r.id=p.role_id
         JOIN aureka_auth.auth_users u ON u.id=p.user_id
         WHERE p.user_id=$1::text::uuid AND p.is_active AND p.deactivated_at IS NULL
         AND NOT p.must_change_password AND r.is_active AND u.disabled_at IS NULL
         FOR SHARE OF p,r,u",
    )
    .bind(actor.to_string())
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(RpcError::Forbidden)
}
async fn room_access(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    role: &str,
    primary: Option<i64>,
    room: i64,
) -> Result<()> {
    if room <= 0 {
        return Err(RpcError::Invalid);
    }
    if matches!(role, "ADMIN" | "PMKP") || primary == Some(room) {
        return Ok(());
    }
    let assignment = sqlx::query_scalar::<_, String>(
        "SELECT id::text FROM aureka_system.user_room_assignments
         WHERE user_id=$1::text::uuid AND room_id=$2 AND is_active FOR SHARE",
    )
    .bind(actor.to_string())
    .bind(room)
    .fetch_optional(&mut **tx)
    .await?;
    if assignment.is_some() {
        Ok(())
    } else {
        Err(RpcError::Forbidden)
    }
}
async fn record_lock(
    tx: &mut Transaction<'_, Postgres>,
    record: Uuid,
) -> Result<(i64, String, String)> {
    sqlx::query_as::<_, (i64, String, String)>(
        "SELECT room_id,entered_by::text,status FROM aureka_quality.quality_records
         WHERE id=$1::text::uuid FOR UPDATE",
    )
    .bind(record.to_string())
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(RpcError::Forbidden)
}
async fn audit(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    record: Uuid,
    action: &str,
    before: Value,
    after: Value,
) -> Result<()> {
    sqlx::query("INSERT INTO aureka_quality.audit_log(actor_id,action,table_name,record_id,before_json,after_json)
        VALUES($1::text::uuid,$2,'quality_records',$3::text::uuid,$4::text::jsonb,$5::text::jsonb)")
        .bind(actor.to_string()).bind(action).bind(record.to_string()).bind(before.to_string()).bind(after.to_string())
        .execute(&mut **tx).await?;
    Ok(())
}

impl QualityRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Source save_quality_logbook candidate. All record/response/attribution mutations
    /// and audit succeed or roll back together. Validated rows require explicit reopening.
    pub async fn save_quality_logbook(
        &self,
        verified_actor: Uuid,
        input: SaveLogbook,
    ) -> Result<SavedRecord> {
        let mut tx = self.pool.begin().await?;
        let result = Self::save_logbook_in_transaction(&mut tx, verified_actor, input).await?;
        tx.commit().await?;
        Ok(result)
    }

    async fn save_logbook_in_transaction(
        tx: &mut Transaction<'_, Postgres>,
        verified_actor: Uuid,
        input: SaveLogbook,
    ) -> Result<SavedRecord> {
        let p = &input.payload;
        if !p.is_object() || input.responses.len() > 1000 || input.attributions.len() > 1000 {
            return Err(RpcError::Invalid);
        }
        let room = integer(p, "room_id")
            .filter(|n| *n > 0)
            .ok_or(RpcError::Invalid)?;
        let year = i32::try_from(integer(p, "profile_year").ok_or(RpcError::Invalid)?)
            .map_err(|_| RpcError::Invalid)?;
        let grain = text(p, "measurement_grain")
            .filter(|s| allowed_grain(s))
            .ok_or(RpcError::Invalid)?;
        let status = text(p, "status")
            .filter(|s| matches!(*s, "draft" | "ready" | "reopened"))
            .ok_or(RpcError::Invalid)?;
        let record_date = date(p, "record_date")?;
        let subject = object(p, "subject_json")?;
        let core = object(p, "core_data")?;
        let review = match p.get("review_required") {
            None => false,
            Some(v) => v.as_bool().ok_or(RpcError::Invalid)?,
        };
        if room == 11 && grain == "provider_day" {
            let form = &p["core_data"]["form_fields"];
            if ["Klinik", "Dokter"]
                .iter()
                .any(|k| !text(form, k).is_some_and(|s| !s.trim().is_empty()))
            {
                return Err(RpcError::Invalid);
            }
            let wait = field(form, "Waktu Tunggu Rawat Jalan (Menit)").ok_or(RpcError::Invalid)?;
            let valid = wait.split_once('.').map_or_else(
                || !wait.is_empty() && wait.bytes().all(|b| b.is_ascii_digit()),
                |(a, b)| {
                    !a.is_empty()
                        && !b.is_empty()
                        && a.bytes().all(|x| x.is_ascii_digit())
                        && b.bytes().all(|x| x.is_ascii_digit())
                },
            );
            if !valid
                || !wait
                    .parse::<f64>()
                    .is_ok_and(|n| n.is_finite() && (0.0..=1440.0).contains(&n))
            {
                return Err(RpcError::Invalid);
            }
        }
        let (role, primary) = actor_role(tx, verified_actor).await?;
        if !matches!(role.as_str(), "ADMIN" | "PMKP" | "PIC") {
            return Err(RpcError::Forbidden);
        }
        room_access(tx, verified_actor, &role, primary, room).await?;
        let actor = verified_actor.to_string();
        let prior = if let Some(record) = input.record_id {
            let (old_room, owner, old_status) = record_lock(tx, record).await?;
            if old_room != room
                || !matches!(old_status.as_str(), "draft" | "ready" | "reopened")
                || (role == "PIC" && owner != actor)
            {
                return Err(RpcError::Forbidden);
            }
            Some(old_status)
        } else {
            None
        };
        reconciliation::guard_source_reconciliation_decision(tx, &role, &input).await?;
        let mut indicators = HashSet::new();
        for response in &input.responses {
            let indicator = id(response, "indicator_id")?;
            if !indicators.insert(indicator) {
                return Err(RpcError::Invalid);
            }
            let active=sqlx::query_scalar::<_,String>("SELECT id::text FROM aureka_quality.indicator_profiles
                WHERE id=$1::text::uuid AND room_id=$2 AND profile_year=$3 AND is_active AND status='published' FOR SHARE")
                .bind(indicator.to_string()).bind(room).bind(year).fetch_optional(&mut **tx).await?;
            if active.is_none() {
                return Err(RpcError::Invalid);
            }
            if let Some(code) = optional(response, "response_code")
                && !matches!(code.as_str(), "1" | "2" | "3")
            {
                return Err(RpcError::Invalid);
            }
            if !response.is_object() {
                return Err(RpcError::Invalid);
            }
        }
        let mut fields = HashSet::new();
        for attr in &input.attributions {
            let staff = id(attr, "staff_id")?;
            let key = text(attr, "field_key")
                .filter(|s| !s.trim().is_empty())
                .ok_or(RpcError::Invalid)?;
            if !fields.insert(key) {
                return Err(RpcError::Invalid);
            }
            let active = sqlx::query_scalar::<_, String>(
                "SELECT d.id::text FROM aureka_quality.staff_directory d
                JOIN aureka_quality.staff_team_assignments a ON a.staff_id=d.id
                WHERE d.id=$1::text::uuid AND a.room_id=$2 AND d.directory_status='available'
                AND a.assignment_status='active' AND a.is_locked FOR SHARE OF d,a",
            )
            .bind(staff.to_string())
            .bind(room)
            .fetch_optional(&mut **tx)
            .await?;
            if active.is_none() {
                return Err(RpcError::Invalid);
            }
        }
        let record = if let Some(record) = input.record_id {
            sqlx::query("UPDATE aureka_quality.quality_records SET profile_year=$2,measurement_grain=$3,
                record_date=$4::text::date,subject_key=$5,subject_json=$6::text::jsonb,core_data=$7::text::jsonb,
                status=$8,review_required=$9,validation_note=NULL,validated_by=NULL,validated_at=NULL,updated_at=now()
                WHERE id=$1::text::uuid")
                .bind(record.to_string()).bind(year).bind(grain).bind(record_date.as_deref()).bind(optional(p,"subject_key"))
                .bind(&subject).bind(&core).bind(status).bind(review).execute(&mut **tx).await?;
            record
        } else {
            let value=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.quality_records
                (room_id,profile_year,measurement_grain,record_date,subject_key,subject_json,core_data,status,review_required,entered_by)
                VALUES($1,$2,$3,$4::text::date,$5,$6::text::jsonb,$7::text::jsonb,$8,$9,$10::text::uuid) RETURNING id::text")
                .bind(room).bind(year).bind(grain).bind(record_date.as_deref()).bind(optional(p,"subject_key"))
                .bind(&subject).bind(&core).bind(status).bind(review).bind(&actor).fetch_one(&mut **tx).await?;
            Uuid::parse_str(&value).map_err(|_| RpcError::Database)?
        };
        patient_index::sync_patient_index(
            tx,
            record,
            room,
            grain,
            p.get("core_data").unwrap_or(&Value::Null),
            prior.is_none(),
        )
        .await?;
        let record_text = record.to_string();
        sqlx::query(
            "DELETE FROM aureka_quality.quality_record_responses WHERE record_id=$1::text::uuid",
        )
        .bind(&record_text)
        .execute(&mut **tx)
        .await?;
        for response in &input.responses {
            let review_status = text(response, "review_status")
                .filter(|s| matches!(*s, "not_required" | "pending" | "classified"))
                .unwrap_or("not_required");
            let raw = response
                .get("raw_value")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({}));
            sqlx::query("INSERT INTO aureka_quality.quality_record_responses
                (record_id,indicator_id,response_label,response_code,raw_value,other_text,review_status)
                VALUES($1::text::uuid,$2::text::uuid,$3,$4::text::smallint,$5::text::jsonb,$6,$7)")
                .bind(&record_text).bind(id(response,"indicator_id")?.to_string()).bind(optional(response,"response_label"))
                .bind(optional(response,"response_code")).bind(raw.to_string()).bind(optional(response,"other_text")).bind(review_status)
                .execute(&mut **tx).await?;
        }
        sqlx::query("DELETE FROM aureka_quality.quality_record_staff_attributions WHERE record_id=$1::text::uuid")
            .bind(&record_text).execute(&mut **tx).await?;
        for attr in &input.attributions {
            let attribution_type = text(attr, "attribution_type")
                .filter(|s| matches!(*s, "responsible_provider" | "related_provider"))
                .unwrap_or("related_provider");
            sqlx::query(
                "INSERT INTO aureka_quality.quality_record_staff_attributions
                (record_id,staff_id,field_key,attribution_type,created_by,updated_by)
                VALUES($1::text::uuid,$2::text::uuid,$3,$4,$5::text::uuid,$5::text::uuid)",
            )
            .bind(&record_text)
            .bind(id(attr, "staff_id")?.to_string())
            .bind(text(attr, "field_key"))
            .bind(attribution_type)
            .bind(&actor)
            .execute(&mut **tx)
            .await?;
        }
        audit(
            tx,
            verified_actor,
            record,
            if prior.is_some() {
                "LOGBOOK_UPDATED"
            } else {
                "LOGBOOK_CREATED"
            },
            serde_json::json!({"status":prior}),
            serde_json::json!({"status":status,"room_id":room}),
        )
        .await?;
        Ok(SavedRecord { record_id: record })
    }

    pub async fn archive_quality_logbook(
        &self,
        verified_actor: Uuid,
        record: Uuid,
    ) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let (role, primary) = actor_role(&mut tx, verified_actor).await?;
        if !matches!(
            role.as_str(),
            "ADMIN" | "PMKP" | "PIC" | "MANAGEMENT" | "KABID" | "DIREKTUR" | "DEWAN_PENGAWAS"
        ) {
            return Err(RpcError::Forbidden);
        }
        let (room, owner, status) = record_lock(&mut tx, record).await?;
        room_access(&mut tx, verified_actor, &role, primary, room).await?;
        if !matches!(status.as_str(), "draft" | "ready" | "reopened")
            || (role == "PIC" && owner != verified_actor.to_string())
        {
            return Err(RpcError::Forbidden);
        }
        sqlx::query("UPDATE aureka_quality.quality_records SET status='archived',archived_at=now(),updated_at=now() WHERE id=$1::text::uuid")
            .bind(record.to_string()).execute(&mut *tx).await?;
        audit(
            &mut tx,
            verified_actor,
            record,
            "LOGBOOK_ARCHIVED",
            serde_json::json!({"status":status}),
            serde_json::json!({"status":"archived","room_id":room}),
        )
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    pub async fn validator_review_quality_record(
        &self,
        verified_actor: Uuid,
        record: Uuid,
        decision: &str,
        note: Option<&str>,
    ) -> Result<bool> {
        if !matches!(decision, "validated" | "reopened") {
            return Err(RpcError::Invalid);
        }
        let note = note.map(|s| s.trim_matches(' ')).filter(|s| !s.is_empty());
        let mut tx = self.pool.begin().await?;
        let (role, primary) = actor_role(&mut tx, verified_actor).await?;
        if !matches!(role.as_str(), "VALIDATOR" | "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        let (room, owner, status) = record_lock(&mut tx, record).await?;
        room_access(&mut tx, verified_actor, &role, primary, room).await?;
        if status == "archived" || (role == "VALIDATOR" && owner == verified_actor.to_string()) {
            return Err(RpcError::Forbidden);
        }
        sqlx::query("UPDATE aureka_quality.quality_records SET status=$2,review_required=($2<>'validated'),
            validated_by=$3::text::uuid,validated_at=now(),validation_note=$4,updated_at=now() WHERE id=$1::text::uuid")
            .bind(record.to_string()).bind(decision).bind(verified_actor.to_string()).bind(note).execute(&mut *tx).await?;
        audit(
            &mut tx,
            verified_actor,
            record,
            if decision == "validated" {
                "UNIT_VALIDATED"
            } else {
                "UNIT_RETURNED_FOR_CORRECTION"
            },
            serde_json::json!({"status":status}),
            serde_json::json!({"status":decision,"validation_note":note,"room_id":room}),
        )
        .await?;
        tx.commit().await?;
        Ok(true)
    }
}

impl QualityRepository {
    /// Source publish_indicator_profile_version. Numeric target is passed as text
    /// directly to PostgreSQL numeric rather than converting it to an f64.
    pub async fn publish_indicator_profile_version(
        &self,
        verified_actor: Uuid,
        prior: Uuid,
        p: Value,
    ) -> Result<Uuid> {
        if prior.is_nil() || !p.is_object() {
            return Err(RpcError::Invalid);
        }
        let code = text(&p, "code")
            .filter(|s| !s.is_empty())
            .ok_or(RpcError::Invalid)?;
        let title = text(&p, "title")
            .filter(|s| !s.is_empty())
            .ok_or(RpcError::Invalid)?;
        let room = integer(&p, "room_id")
            .filter(|n| *n > 0)
            .ok_or(RpcError::Invalid)?;
        let year_text = field(&p, "profile_year").ok_or(RpcError::Invalid)?;
        if year_text.len() != 4 || !year_text.bytes().all(|b| b.is_ascii_digit()) {
            return Err(RpcError::Invalid);
        }
        let year = year_text.parse::<i32>().map_err(|_| RpcError::Invalid)?;
        let version = i32::try_from(integer(&p, "version").ok_or(RpcError::Invalid)?)
            .map_err(|_| RpcError::Invalid)?;
        if text(&p, "status") != Some("published")
            || p.get("is_active").and_then(Value::as_bool) != Some(true)
            || !p.get("schema_json").is_some_and(Value::is_object)
            || !p.get("options_json").is_some_and(Value::is_array)
        {
            return Err(RpcError::Invalid);
        }
        let grain = text(&p, "measurement_grain")
            .filter(|s| !s.is_empty())
            .unwrap_or("activity");
        if !allowed_grain(grain) {
            return Err(RpcError::Invalid);
        }
        // Require numeric input as a string to prevent serde_json rounding prior to the DB cast.
        let target = match p.get("target_value") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) if s.is_empty() => None,
            Some(Value::String(s))
                if s.len() <= 128
                    && s.bytes().any(|b| b.is_ascii_digit())
                    && s.bytes().all(|b| {
                        b.is_ascii_digit() || matches!(b, b'.' | b'+' | b'-' | b'e' | b'E')
                    }) =>
            {
                Some(s.as_str())
            }
            _ => return Err(RpcError::Invalid),
        };
        let mut tx = self.pool.begin().await?;
        let (role, _) = actor_role(&mut tx, verified_actor).await?;
        if role != "ADMIN" {
            return Err(RpcError::Forbidden);
        }
        lock_profile_year(&mut tx, year).await?;
        let (old_version, old_year, old_room, old_code) =
            sqlx::query_as::<_, (i32, i32, i64, String)>(
                "SELECT version,profile_year,room_id,code FROM aureka_quality.indicator_profiles
             WHERE id=$1::text::uuid AND status IN ('published','draft') FOR UPDATE",
            )
            .bind(prior.to_string())
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(RpcError::Conflict)?;
        // Retiring a profile must not move its identity to a different room/year/code.
        if old_version.checked_add(1) != Some(version)
            || old_year != year
            || old_room != room
            || old_code != code
        {
            return Err(RpcError::Conflict);
        }
        let actor = verified_actor.to_string();
        sqlx::query(
            "UPDATE aureka_quality.indicator_profiles SET status='retired',is_active=false,
            updated_by=$2::text::uuid,updated_at=now() WHERE id=$1::text::uuid",
        )
        .bind(prior.to_string())
        .bind(&actor)
        .execute(&mut *tx)
        .await?;
        let new_id=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.indicator_profiles
            (profile_year,code,room_id,unit_name,title,indicator_type,category,unit_of_measure,target_text,
             target_operator,target_value,numerator_definition,denominator_definition,measurement_grain,
             schema_json,options_json,version,status,is_active,created_by,updated_by)
            VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11::text::numeric,$12,$13,$14,
                   $15::text::jsonb,$16::text::jsonb,$17,'published',true,$18::text::uuid,$18::text::uuid)
            RETURNING id::text")
            .bind(year).bind(code).bind(room).bind(field(&p,"unit_name").unwrap_or_default()).bind(title)
            .bind(optional(&p,"indicator_type")).bind(optional(&p,"category")).bind(optional(&p,"unit_of_measure"))
            .bind(optional(&p,"target_text")).bind(optional(&p,"target_operator").unwrap_or_else(|| "=".into()))
            .bind(target).bind(optional(&p,"numerator_definition")).bind(optional(&p,"denominator_definition"))
            .bind(grain).bind(p["schema_json"].to_string()).bind(p["options_json"].to_string()).bind(version)
            .bind(&actor).fetch_one(&mut *tx).await?;
        let id = Uuid::parse_str(&new_id).map_err(|_| RpcError::Database)?;
        sqlx::query("INSERT INTO aureka_quality.audit_log(actor_id,action,table_name,record_id,before_json,after_json)
            VALUES($1::text::uuid,'INDICATOR_VERSION_PUBLISHED','indicator_profiles',$2::text::uuid,$3::text::jsonb,$4::text::jsonb)")
            .bind(&actor).bind(&new_id)
            .bind(serde_json::json!({"id":prior,"version":old_version}).to_string())
            .bind(serde_json::json!({"id":id,"version":version,"room_id":room}).to_string())
            .execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(id)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateImportBatch {
    pub room_id: i64,
    pub profile_year: i32,
    pub importer_key: String,
    pub file_name: String,
    pub file_sha256: String,
    pub import_mode: String,
    pub data_mode: String,
    pub profiles: Vec<Value>,
    pub expected_rows: i32,
}

impl QualityRepository {
    pub async fn create_quality_import_batch(
        &self,
        verified_actor: Uuid,
        p: CreateImportBatch,
    ) -> Result<Value> {
        let importer = p.importer_key.trim_matches(' ');
        let file = p.file_name.trim_matches(' ');
        if p.room_id <= 0
            || !(2000..=2100).contains(&p.profile_year)
            || !(1..=80).contains(&importer.chars().count())
            || !(1..=255).contains(&file.chars().count())
            || p.file_sha256.len() != 64
            || !p
                .file_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || !matches!(
                p.import_mode.as_str(),
                "profiles_and_data" | "profiles_only" | "data_only"
            )
            || !matches!(p.data_mode.as_str(), "append" | "upsert")
            || !(0..=10000).contains(&p.expected_rows)
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let (role, primary) = actor_role(&mut tx, verified_actor).await?;
        if !matches!(role.as_str(), "ADMIN" | "PMKP" | "PIC") {
            return Err(RpcError::Forbidden);
        }
        room_access(&mut tx, verified_actor, &role, primary, p.room_id).await?;
        if matches!(
            p.import_mode.as_str(),
            "profiles_and_data" | "profiles_only"
        ) {
            if role != "ADMIN" {
                return Err(RpcError::Forbidden);
            }
            if !(1..=500).contains(&p.profiles.len()) {
                return Err(RpcError::Invalid);
            }
        } else if !p.profiles.is_empty() {
            return Err(RpcError::Invalid);
        }
        if (p.import_mode == "profiles_only" && p.expected_rows != 0)
            || (p.import_mode != "profiles_only" && p.expected_rows < 1)
        {
            return Err(RpcError::Invalid);
        }
        let actor = verified_actor.to_string();
        let profile_count = p.profiles.len();
        let payload = serde_json::to_string(&p.profiles).map_err(|_| RpcError::Invalid)?;
        let batch=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.quality_import_batches
            (room_id,profile_year,importer_key,file_name,file_sha256,import_mode,data_mode,expected_rows,profile_payload,created_by)
            VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9::text::jsonb,$10::text::uuid) RETURNING id::text")
            .bind(p.room_id).bind(p.profile_year).bind(importer).bind(file).bind(&p.file_sha256)
            .bind(&p.import_mode).bind(&p.data_mode).bind(p.expected_rows).bind(payload).bind(&actor)
            .fetch_one(&mut *tx).await?;
        let detail = serde_json::json!({"room_id":p.room_id,"profile_year":p.profile_year,"import_mode":p.import_mode,
            "data_mode":p.data_mode,"expected_rows":p.expected_rows,"profile_count":profile_count});
        sqlx::query("INSERT INTO aureka_quality.quality_import_batch_events(batch_id,event_type,actor_id,detail)
            VALUES($1::text::uuid,'created',$2::text::uuid,$3::text::jsonb)")
            .bind(&batch).bind(&actor).bind(detail.to_string()).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(serde_json::json!({"success":true,"batch_id":batch,"status":"staging"}))
    }

    pub async fn cancel_quality_import_batch(
        &self,
        verified_actor: Uuid,
        batch: Uuid,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let _ = actor_role(&mut tx, verified_actor).await?;
        let actor = verified_actor.to_string();
        let batch = batch.to_string();
        let status = sqlx::query_scalar::<_, String>(
            "SELECT status FROM aureka_quality.quality_import_batches
            WHERE id=$1::text::uuid AND created_by=$2::text::uuid FOR UPDATE",
        )
        .bind(&batch)
        .bind(&actor)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Forbidden)?;
        if !matches!(status.as_str(), "staging" | "validated") {
            return Err(RpcError::Forbidden);
        }
        sqlx::query("UPDATE aureka_quality.quality_import_batches SET status='cancelled',updated_at=now() WHERE id=$1::text::uuid")
            .bind(&batch).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO aureka_quality.quality_import_batch_events(batch_id,event_type,actor_id,detail)
            VALUES($1::text::uuid,'cancelled',$2::text::uuid,$3::text::jsonb)")
            .bind(&batch).bind(&actor).bind(serde_json::json!({"reason":"Cancelled by owner"}).to_string())
            .execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(serde_json::json!({"success":true,"status":"cancelled"}))
    }
}
