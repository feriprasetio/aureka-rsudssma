//! Transitional specialty imports. No endpoints, no user-supplied SQL.
use super::canonical_encounter::{clinical_access, scoped_rooms};
use super::governance_rpc::{me, write_audit};
use super::*;
#[derive(Clone, Copy)]
enum SpecialtyImport {
    Icu,
    Igd,
    Staff,
}
impl QualityRepository {
    pub async fn backfill_icu_logbook_bhp_linen_batch(
        &self,
        actor: Uuid,
        rows: Vec<Value>,
    ) -> Result<Value> {
        self.specialty_import(actor, SpecialtyImport::Icu, rows)
            .await
    }
    pub async fn import_igd_consultation_audit_batch(
        &self,
        actor: Uuid,
        rows: Vec<Value>,
    ) -> Result<Value> {
        self.specialty_import(actor, SpecialtyImport::Igd, rows)
            .await
    }
    pub async fn import_staff_directory_atomic(
        &self,
        actor: Uuid,
        rows: Vec<Value>,
    ) -> Result<Value> {
        self.specialty_import(actor, SpecialtyImport::Staff, rows)
            .await
    }
    async fn specialty_import(
        &self,
        actor: Uuid,
        kind: SpecialtyImport,
        rows: Vec<Value>,
    ) -> Result<Value> {
        let (room, max, sql, name) = match kind {
            SpecialtyImport::Icu => (
                Some(14),
                20,
                "SELECT aureka_private.native_backfill_icu_logbook_bhp_linen_batch($1::text::uuid,$2,$3::bigint[],$4::text::jsonb)::text",
                "icu_backfill",
            ),
            SpecialtyImport::Igd => (
                Some(6),
                500,
                "SELECT aureka_private.native_import_igd_consultation_audit_batch($1::text::uuid,$2,$3::bigint[],$4::text::jsonb)::text",
                "igd_consultation",
            ),
            SpecialtyImport::Staff => (
                None,
                5000,
                "SELECT aureka_private.native_import_staff_directory_atomic($1::text::uuid,$2,$3::bigint[],$4::text::jsonb)::text",
                "staff_directory",
            ),
        };
        if !(1..=max).contains(&rows.len()) || rows.iter().any(|r| !r.is_object()) {
            return Err(RpcError::Invalid);
        }
        let payload = serde_json::to_string(&rows).map_err(|_| RpcError::Invalid)?;
        if payload.len() > 12_000_000 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") || room.is_none() && c.role != "ADMIN" {
            return Err(RpcError::Forbidden);
        }
        if room.is_some() {
            clinical_access(&mut tx, &c).await?;
            lock_profile_year(&mut tx, 2026).await?;
        }
        let rooms = scoped_rooms(&mut tx, actor, &c, room).await?;
        let raw = sqlx::query_scalar::<_, String>(sql)
            .bind(actor.to_string())
            .bind(&c.role)
            .bind(rooms)
            .bind(payload)
            .fetch_one(&mut *tx)
            .await?;
        let result: Value = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        write_audit(
            &mut tx,
            actor,
            &c,
            "specialty_import",
            name,
            None,
            serde_json::json!({"received":rows.len(),"room_id":room}),
        )
        .await?;
        tx.commit().await?;
        Ok(result)
    }
}
