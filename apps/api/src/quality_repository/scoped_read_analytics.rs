//! Transitional native analytics adapter. No public routes or raw SQL input.
//! Actor is derived from a verified server session, permissions are read from
//! the live native authorization catalog; never deserialize context from clients.
use super::canonical_encounter::{clinical_access, granted, require, scoped_rooms};
use super::governance_rpc::{Caller, me};
use super::*;
async fn context(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    room: Option<i64>,
) -> Result<(Vec<i64>, Vec<String>)> {
    let rooms = scoped_rooms(tx, actor, c, room).await?;
    let mut perms = Vec::new();
    for p in [
        "quality.read.aggregate",
        "patient.read.identifiable",
        "patient.read.clinical_detail",
        "patient.read.quality_profile",
        "hr.read.performance",
        "hr.read.directory",
        "risk.read",
        "incident.read.investigation_detail",
        "dashboard.read.infographics",
        "incident.read",
        "hr.read.pic_performance",
    ] {
        if granted(tx, c, p).await? {
            perms.push(p.to_owned());
        }
    }
    Ok((rooms, perms))
}
/// Validated request parameters for the repository operation; actor is supplied separately.
pub struct PatientDirectoryPage<'a> {
    pub room: Option<i64>,
    pub from: Option<&'a str>,
    pub to: Option<&'a str>,
    pub invalid: bool,
    pub query: Option<&'a str>,
    pub limit: i64,
    pub offset: i64,
}

/// Validated request parameters for the repository operation; actor is supplied separately.
pub struct NaraIcd10Mapping<'a> {
    pub diagnosis: &'a str,
    pub code: Option<&'a str>,
    pub title: Option<&'a str>,
    pub status: &'a str,
    pub reference: Option<&'a str>,
    pub note: Option<&'a str>,
}

impl QualityRepository {
    pub async fn historical_dpjp_for_scope(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        require(&mut tx, &c, "quality.read.aggregate").await?;
        clinical_access(&mut tx, &c).await?;
        require(&mut tx, &c, "hr.read.performance").await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT coalesce(jsonb_agg(to_jsonb(r)),'[]'::jsonb)::text FROM aureka_private.native_read_historical_dpjp_for_scope($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6) r"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(year).bind(room).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn historical_reconciliation(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        require(&mut tx, &c, "quality.read.aggregate").await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_historical_reconciliation($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(year).bind(room).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn clinical_journey_summary(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        require(&mut tx, &c, "quality.read.aggregate").await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_clinical_journey_summary($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(year).bind(room).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn care_pattern_summary(
        &self,
        actor: Uuid,
        room: Option<i64>,
        year: i32,
        include_ready: bool,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        require(&mut tx, &c, "quality.read.aggregate").await?;
        // Named attribution requires both clinical and HR privileges.
        let (rooms, mut permissions) = context(&mut tx, actor, &c, room).await?;
        if ![
            "patient.read.identifiable",
            "patient.read.clinical_detail",
            "patient.read.quality_profile",
        ]
        .iter()
        .all(|p| permissions.iter().any(|x| x == p))
        {
            permissions.retain(|x| x != "hr.read.performance");
        }
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_care_pattern_summary($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6,$7)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(room).bind(year).bind(include_ready).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn multidiagnosis_case_mix(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        require(&mut tx, &c, "quality.read.aggregate").await?;
        clinical_access(&mut tx, &c).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_multidiagnosis_case_mix($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(year).bind(room).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn patient_record_analytics(
        &self,
        actor: Uuid,
        room: Option<i64>,
        year: i32,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        require(&mut tx, &c, "quality.read.aggregate").await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_patient_record_analytics($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(room).bind(year).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn dpjp_icd10_workspace(
        &self,
        actor: Uuid,
        room: Option<i64>,
        year: i32,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        require(&mut tx, &c, "quality.read.aggregate").await?;
        clinical_access(&mut tx, &c).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_dpjp_icd10_workspace($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(room).bind(year).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn risk_control_effectiveness(&self, actor: Uuid, risk_id: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_risk_control_effectiveness($1::text::uuid,$2,$3::bigint[],$4::text[],$5::text::uuid)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(risk_id.to_string()).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn staff_education_summary(&self, actor: Uuid, staff_id: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_staff_education_summary($1::text::uuid,$2,$3::bigint[],$4::text[],$5::text::uuid)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(staff_id.to_string()).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn staff_learning_evidence(&self, actor: Uuid, staff_id: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_staff_learning_evidence($1::text::uuid,$2,$3::bigint[],$4::text[],$5::text::uuid)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(staff_id.to_string()).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn signature_asset_recovery_status(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT coalesce(jsonb_agg(to_jsonb(r)),'[]'::jsonb)::text FROM aureka_private.native_read_signature_asset_recovery_status($1::text::uuid,$2,$3::bigint[],$4::text[]) r"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn quality_excel_header_mapping_list(
        &self,
        actor: Uuid,
        room: i64,
        year: i32,
        importer: Option<&str>,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        if importer.is_some_and(|s| !(1..=80).contains(&s.trim().chars().count())) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, Some(room)).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_quality_excel_header_mapping_list($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6,$7)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(room).bind(year).bind(importer).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn quality_excel_mapping_ai_context(
        &self,
        actor: Uuid,
        room: i64,
        year: i32,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, Some(room)).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_quality_excel_mapping_ai_context($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(room).bind(year).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn quality_import_operation_history(
        &self,
        actor: Uuid,
        room: i64,
        year: i32,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, Some(room)).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_quality_import_operation_history($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(room).bind(year).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn unified_import_history(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_unified_import_history($1::text::uuid,$2,$3::bigint[],$4::text[])::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn list_import_summary_jobs(
        &self,
        actor: Uuid,
        room: i64,
        year: i32,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, Some(room)).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_list_import_summary_jobs($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(room).bind(year).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn pmkp_list_pic_recipients(&self, actor: Uuid, room: Option<i64>) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT coalesce(jsonb_agg(to_jsonb(r)),'[]'::jsonb)::text FROM aureka_private.native_read_pmkp_list_pic_recipients($1::text::uuid,$2,$3::bigint[],$4::text[],$5) r"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(room).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn indicator_result_read_page(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
        after: Option<&str>,
        after_id: Option<Uuid>,
        limit: i32,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        if !(1..=500).contains(&limit) || after.is_some() != after_id.is_some() {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        require(&mut tx, &c, "quality.read.aggregate").await?;
        clinical_access(&mut tx, &c).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT aureka_private.native_read_indicator_result_read_page($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6,$7::text::timestamptz,$8::text::uuid,$9)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(year).bind(room).bind(after).bind(after_id.map(|x|x.to_string())).bind(limit).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
}

impl QualityRepository {
    pub async fn quality_reconciliation_list(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
    ) -> Result<Value> {
        self.reconciliation_read(actor, year, room, false).await
    }
    pub async fn quality_reconciliation_list_v2(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
    ) -> Result<Value> {
        self.reconciliation_read(actor, year, room, true).await
    }
    async fn reconciliation_read(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
        v2: bool,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        // Source labels and warning text can include clinical information.
        require(&mut tx, &c, "quality.read.aggregate").await?;
        clinical_access(&mut tx, &c).await?;
        let rooms = scoped_rooms(&mut tx, actor, &c, room).await?;
        let sql = if v2 {
            "SELECT aureka_private.native_read_quality_reconciliation_list_v2($1::text::uuid,$2,$3::bigint[],$4,$5)::text"
        } else {
            "SELECT aureka_private.native_read_quality_reconciliation_list($1::text::uuid,$2,$3::bigint[],$4,$5)::text"
        };
        let raw = sqlx::query_scalar::<_, String>(sql)
            .bind(actor.to_string())
            .bind(&c.role)
            .bind(rooms)
            .bind(year)
            .bind(room)
            .fetch_one(&mut *tx)
            .await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
}

impl QualityRepository {
    pub async fn patient_directory_detail(
        &self,
        actor: Uuid,
        id: Uuid,
        room: Option<i64>,
        invalid: bool,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        clinical_access(&mut tx, &c).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT coalesce(aureka_private.native_read_patient_directory_detail($1::text::uuid,$2,$3::bigint[],$4::text[],$5::text::uuid,$6,$7),'null'::jsonb)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(id.to_string()).bind(room).bind(invalid).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn patient_directory_page(
        &self,
        actor: Uuid,
        input: PatientDirectoryPage<'_>,
    ) -> Result<Value> {
        let PatientDirectoryPage {
            room,
            from,
            to,
            invalid,
            query,
            limit,
            offset,
        } = input;
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        clinical_access(&mut tx, &c).await?;
        if !(1..=200).contains(&limit)
            || !(0..=100000).contains(&offset)
            || query.is_some_and(|s| s.chars().count() > 200)
            || from.zip(to).is_some_and(|(a, b)| a > b)
        {
            return Err(RpcError::Invalid);
        }
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY x.last_seen DESC NULLS LAST,x.id),'[]'::jsonb)::text FROM (SELECT * FROM aureka_private.native_read_patient_directory_page($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6::text::date,$7::text::date,$8,$9) ORDER BY last_seen DESC NULLS LAST,id LIMIT $10 OFFSET $11)x"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(room).bind(from).bind(to).bind(invalid).bind(query).bind(limit).bind(offset).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn patient_cross_module_history(
        &self,
        actor: Uuid,
        mrn: &str,
        room: Option<i64>,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        clinical_access(&mut tx, &c).await?;
        if mrn.len() > 12 {
            return Err(RpcError::Invalid);
        }
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT coalesce(aureka_private.native_read_patient_cross_module_history($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6),'null'::jsonb)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(mrn).bind(room).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn patient_episode_stats(&self, actor: Uuid, room: i64, year: i32) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        clinical_access(&mut tx, &c).await?;
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        require(&mut tx, &c, "quality.read.aggregate").await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, Some(room)).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT coalesce(aureka_private.native_read_patient_episode_stats($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6),'null'::jsonb)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(room).bind(year).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn staff_cross_module_profile(&self, actor: Uuid, staff: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT coalesce(aureka_private.native_read_staff_cross_module_profile($1::text::uuid,$2,$3::bigint[],$4::text[],$5::text::uuid),'null'::jsonb)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(staff.to_string()).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn pic_performance_dashboard(&self, actor: Uuid, days: i32) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        require(&mut tx, &c, "hr.read.pic_performance").await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT coalesce(aureka_private.native_read_pic_performance_dashboard($1::text::uuid,$2,$3::bigint[],$4::text[],$5),'null'::jsonb)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(days).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn actionable_pic_month(
        &self,
        actor: Uuid,
        month: &str,
        room: Option<i64>,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        require(&mut tx, &c, "hr.read.pic_performance").await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"SELECT coalesce(aureka_private.native_read_actionable_pic_month($1::text::uuid,$2,$3::bigint[],$4::text[],$5::text::date,$6),'null'::jsonb)::text"#).bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(month).bind(room).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn patient_linked_history(&self, actor: Uuid, mrn: &str) -> Result<Value> {
        self.patient_cross_module_history(actor, mrn, None).await
    }
}

impl QualityRepository {
    pub async fn patient_detail_bundle(
        &self,
        actor: Uuid,
        patient: Uuid,
        purpose: &str,
    ) -> Result<Value> {
        let purpose = purpose.trim();
        if !(8..=500).contains(&purpose.chars().count()) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        clinical_access(&mut tx, &c).await?;
        let (rooms, mut permissions) = context(&mut tx, actor, &c, None).await?;
        for p in ["realcost.read.detail", "realcost.read.aggregate"] {
            if granted(&mut tx, &c, p).await? {
                permissions.push(p.to_owned());
            }
        }
        let raw=sqlx::query_scalar::<_,String>("SELECT aureka_private.native_patient_detail_bundle($1::text::uuid,$2,$3::bigint[],$4::text[],$5::text::uuid,$6)::text")
            .bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(patient.to_string()).bind(purpose).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    /// Internal clinical analytics, not a provider-facing prompt builder.
    pub async fn nara_clinical_summary(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
        limit: i32,
    ) -> Result<Value> {
        self.audited_nara_read(actor, year, room, limit, false)
            .await
    }
    pub async fn nara_icd10_review_queue(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
        limit: i32,
    ) -> Result<Value> {
        self.audited_nara_read(actor, year, room, limit, true).await
    }
    async fn audited_nara_read(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
        limit: i32,
        queue: bool,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) || !(1..=if queue { 200 } else { 10 }).contains(&limit) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        require(&mut tx, &c, "quality.read.aggregate").await?;
        // Free-text source diagnoses remain sensitive even after small-cell filtering.
        clinical_access(&mut tx, &c).await?;
        if queue && !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let query = if queue {
            "SELECT coalesce(jsonb_agg(to_jsonb(r)),'[]'::jsonb)::text FROM aureka_private.native_nara_icd10_review_queue($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6,$7) r"
        } else {
            "SELECT aureka_private.native_nara_clinical_summary($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6,$7)::text"
        };
        let raw = sqlx::query_scalar::<_, String>(query)
            .bind(actor.to_string())
            .bind(&c.role)
            .bind(rooms)
            .bind(permissions)
            .bind(year)
            .bind(room)
            .bind(limit)
            .fetch_one(&mut *tx)
            .await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
}

impl QualityRepository {
    pub async fn clinical_pathway_patient_candidates(
        &self,
        actor: Uuid,
        template: &str,
        room: Option<i64>,
    ) -> Result<Value> {
        if template.is_empty() || template.len() > 100 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        clinical_access(&mut tx, &c).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(to_jsonb(r)),'[]'::jsonb)::text FROM aureka_private.native_read_clinical_pathway_patient_candidates($1::text::uuid,$2,$3::bigint[],$4::text[],$5,$6) r")
            .bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(template).bind(room).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn indicator_review_workspace(
        &self,
        actor: Uuid,
        indicator: Uuid,
        search: &str,
    ) -> Result<Value> {
        if search.chars().count() > 200 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        require(&mut tx, &c, "quality.read.aggregate").await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT aureka_private.native_read_indicator_review_workspace($1::text::uuid,$2,$3::bigint[],$4::text[],$5::text::uuid,$6)::text")
            .bind(actor.to_string()).bind(&c.role).bind(rooms).bind(permissions).bind(indicator.to_string()).bind(search).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
}

impl QualityRepository {
    pub async fn gov_infographics_summary(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
    ) -> Result<Value> {
        self.infographics(actor, year, room, false).await
    }
    pub async fn gov_infographics_summary_secure(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
    ) -> Result<Value> {
        self.infographics(actor, year, room, true).await
    }
    async fn infographics(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
        secure: bool,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        // Legacy unscoped aggregates are only allowed for global ADMIN/PMKP
        // with all domain permissions. Other roles use scoped operational signals.
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        for p in [
            "dashboard.read.infographics",
            "quality.read.aggregate",
            "incident.read",
            "risk.read",
        ] {
            require(&mut tx, &c, p).await?;
        }
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let query = if secure {
            "SELECT aureka_private.native_read_gov_infographics_summary_secure($1::text::uuid,$2,$3::bigint,$4::bigint[],$5::text[],$6,$7)::text"
        } else {
            "SELECT aureka_private.native_read_gov_infographics_summary($1::text::uuid,$2,$3::bigint,$4::bigint[],$5::text[],$6,$7)::text"
        };
        let raw = sqlx::query_scalar::<_, String>(query)
            .bind(actor.to_string())
            .bind(&c.role)
            .bind(c.primary)
            .bind(rooms)
            .bind(permissions)
            .bind(year)
            .bind(room)
            .fetch_one(&mut *tx)
            .await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn operational_signals(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
    ) -> Result<Value> {
        self.operational_signals_scoped(actor, year, room, true)
            .await
    }
    pub async fn operational_signals_scoped(
        &self,
        actor: Uuid,
        year: i32,
        room: Option<i64>,
        include_episode: bool,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let (rooms, permissions) = context(&mut tx, actor, &c, room).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT aureka_private.native_read_operational_signals_scoped($1::text::uuid,$2,$3::bigint,$4::bigint[],$5::text[],$6,$7,$8)::text")
            .bind(actor.to_string()).bind(&c.role).bind(c.primary).bind(rooms).bind(permissions).bind(year).bind(room).bind(include_episode).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
}

impl QualityRepository {
    pub async fn nara_icd10_upsert_mapping(
        &self,
        actor: Uuid,
        input: NaraIcd10Mapping<'_>,
    ) -> Result<Value> {
        let NaraIcd10Mapping {
            diagnosis,
            code,
            title,
            status,
            reference,
            note,
        } = input;
        let key = aureka_engine::catalog_rules::nara_normalize_diagnosis(diagnosis)
            .ok_or(RpcError::Invalid)?;
        if !(2..=120).contains(&key.chars().count())
            || diagnosis.chars().count() > 160
            || diagnosis.chars().any(char::is_control)
            || !matches!(status, "proposed" | "validated" | "rejected")
            || [title, reference, note]
                .iter()
                .flatten()
                .any(|s| s.chars().count() > 1000)
        {
            return Err(RpcError::Invalid);
        }
        // Do not persist obvious identifiers as reusable dictionary keys.
        let identifiers = regex::Regex::new(
            r"(?i)[0-9]{6,}|@|\b(?:nik|mrn|no[. ]*rm|nomor rekam medis|telp|telepon|email)\b",
        )
        .map_err(|_| RpcError::Database)?;
        if identifiers.is_match(diagnosis) {
            return Err(RpcError::Invalid);
        }
        let code = code
            .map(|s| s.trim_matches(' ').to_ascii_uppercase())
            .filter(|s| !s.is_empty());
        let grammar = regex::Regex::new(r"^[A-Z][0-9]{2}(\.[0-9A-Z]{1,4})?$")
            .map_err(|_| RpcError::Database)?;
        if code.as_ref().is_some_and(|s| !grammar.is_match(s))
            || status == "validated"
                && (code.is_none()
                    || title.is_none_or(|s| s.trim().is_empty())
                    || reference.is_none_or(|s| s.trim().is_empty()))
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        clinical_access(&mut tx, &c).await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('aureka.icd10:'||$1,0))")
            .bind(&key)
            .execute(&mut *tx)
            .await?;
        // Use exact PostgreSQL normalization to preserve dictionary identity.
        let db_key =
            sqlx::query_scalar::<_, String>("SELECT aureka_quality.nara_normalize_diagnosis($1)")
                .bind(diagnosis)
                .fetch_one(&mut *tx)
                .await?;
        if db_key != key {
            return Err(RpcError::Conflict);
        }
        let prior=sqlx::query_as::<_,(String,String)>("SELECT mapping_status,updated_by::text FROM aureka_quality.nara_icd10_dictionary WHERE diagnosis_key=$1 FOR UPDATE")
            .bind(&key).fetch_optional(&mut *tx).await?;
        if status == "validated"
            && prior
                .as_ref()
                .is_none_or(|(s, by)| s != "proposed" || by == &actor.to_string())
        {
            return Err(RpcError::Forbidden);
        }
        if prior.as_ref().is_some_and(|(s, _)| s == "validated") {
            return Err(RpcError::Conflict);
        }
        sqlx::query("INSERT INTO aureka_quality.nara_icd10_dictionary AS d(diagnosis_key,diagnosis_label,icd10_code,icd10_title,code_set,mapping_status,
            validation_reference,review_note,created_by,updated_by,validated_by,validated_at)
            VALUES($1,upper(btrim($2)),$3,nullif(btrim($4),''),'WHO ICD-10 2019',$5,nullif(btrim($6),''),nullif(btrim($7),''),$8::text::uuid,$8::text::uuid,
            CASE WHEN $5='validated' THEN $8::text::uuid END,CASE WHEN $5='validated' THEN now() END)
            ON CONFLICT(diagnosis_key) DO UPDATE SET diagnosis_label=excluded.diagnosis_label,icd10_code=excluded.icd10_code,icd10_title=excluded.icd10_title,
            mapping_status=excluded.mapping_status,validation_reference=excluded.validation_reference,review_note=excluded.review_note,
            updated_by=excluded.updated_by,updated_at=now(),validated_by=excluded.validated_by,validated_at=excluded.validated_at")
            .bind(&key).bind(diagnosis).bind(code).bind(title).bind(status).bind(reference).bind(note).bind(actor.to_string()).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(serde_json::json!({"diagnosis_key":key,"status":status,"updated":true}))
    }
}
