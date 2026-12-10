//! Native authorization predicates; pure role checks are not session validation.
use super::governance_rpc::me;
use super::*;
pub(super) fn can_approve_documents(role: &str) -> bool {
    matches!(
        role,
        "ADMIN" | "PMKP" | "MANAGEMENT" | "KABID" | "DIREKTUR" | "DEWAN_PENGAWAS"
    )
}
pub(super) fn can_manage_assets(role: &str) -> bool {
    matches!(role, "ADMIN" | "MANAGEMENT" | "KABID")
}
pub(super) fn can_manage_controlled_documents(role: &str) -> bool {
    matches!(role, "ADMIN" | "PMKP")
}
pub(super) fn can_manage_education(role: &str) -> bool {
    matches!(role, "ADMIN" | "PMKP" | "MANAGEMENT" | "KABID")
}
pub(super) fn can_manage_pmkp_workspace(role: &str) -> bool {
    matches!(role, "ADMIN" | "PMKP" | "MANAGEMENT")
}
pub(super) fn can_process_spo(role: &str) -> bool {
    matches!(role, "ADMIN" | "PMKP" | "MANAGEMENT" | "KABID" | "DIREKTUR")
}
impl QualityRepository {
    pub async fn can_access_room_or_global(&self, actor: Uuid, room: Option<i64>) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let ok = match room {
            None => can_approve_documents(&c.role),
            Some(r) => match room_access(&mut tx, actor, &c.role, c.primary, r).await {
                Ok(()) => true,
                Err(RpcError::Forbidden | RpcError::Invalid) => false,
                Err(e) => return Err(e),
            },
        };
        tx.commit().await?;
        Ok(ok)
    }
    pub async fn system_capabilities(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let role = &c.role;
        let result = serde_json::json!({"can_approve_documents":can_approve_documents(role),
            "can_manage_assets":can_manage_assets(role),"can_manage_controlled_documents":can_manage_controlled_documents(role),
            "can_manage_education":can_manage_education(role),"can_manage_pmkp_workspace":can_manage_pmkp_workspace(role),
            "can_process_spo":can_process_spo(role)});
        tx.commit().await?;
        Ok(result)
    }
    pub async fn list_active_roles(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        me(&mut tx, actor).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY array_position(
            ARRAY['ADMIN','PMKP','DIREKTUR','MANAGEMENT','KABID','DEWAN_PENGAWAS','VALIDATOR','PIC'],code) NULLS LAST,name,id),'[]'::jsonb)::text
            FROM (SELECT id,code,name,description FROM aureka_system.app_roles WHERE is_active)x").fetch_one(&mut *tx).await?;
        tx.commit().await?;
        serde_json::from_str(&raw).map_err(|_| RpcError::Database)
    }
    pub async fn list_assignable_staff(&self, actor: Uuid, room: i64) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP" | "PIC" | "VALIDATOR") {
            return Err(RpcError::Forbidden);
        }
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY lower(display_name),employee_code),'[]'::jsonb)::text
            FROM (SELECT d.id,d.employee_code,d.display_name,d.normalized_name,d.profession_group,d.position_title,d.source_unit,d.staff_group,
            d.directory_status,(a.staff_id IS NOT NULL) already_locked_here FROM aureka_quality.staff_directory d
            LEFT JOIN aureka_quality.staff_team_assignments a ON a.staff_id=d.id AND a.assignment_status='active' AND a.is_locked AND a.room_id=$1
            WHERE d.directory_status='available' AND (a.staff_id IS NOT NULL OR NOT EXISTS(
            SELECT 1 FROM aureka_quality.staff_team_assignments o WHERE o.staff_id=d.id AND o.assignment_status='active' AND o.is_locked)))x")
            .bind(room).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        serde_json::from_str(&raw).map_err(|_| RpcError::Database)
    }
}
