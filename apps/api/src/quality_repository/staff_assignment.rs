//! Staff assignment and attribution candidates. Stable room IDs replace mutable
//! display-name joins; legacy records with no room ID are denied.
use super::canonical_encounter::require;
use super::governance_rpc::{Caller, me};
use super::*;
async fn entity_room(
    tx: &mut Transaction<'_, Postgres>,
    kind: &str,
    entity: Uuid,
) -> Result<Option<i64>> {
    let sql = match kind {
        "patient_safety_incident" => {
            "SELECT room_id FROM aureka_patient_safety.incidents WHERE id=$1::text::uuid FOR SHARE"
        }
        "patient_safety_investigation" => {
            "SELECT i.room_id FROM aureka_patient_safety.investigations v JOIN aureka_patient_safety.incidents i ON i.id=v.incident_id WHERE v.id=$1::text::uuid FOR SHARE OF v,i"
        }
        "clinical_pathway_audit" => {
            "SELECT room_id FROM aureka_quality.clinical_pathway_audits WHERE id=$1::text::uuid FOR SHARE"
        }
        "clinical_death_audit" => {
            "SELECT room_id FROM aureka_quality.clinical_death_audits WHERE id=$1::text::uuid FOR SHARE"
        }
        _ => return Err(RpcError::Invalid),
    };
    Ok(sqlx::query_scalar::<_, Option<i64>>(sql)
        .bind(entity.to_string())
        .fetch_optional(&mut **tx)
        .await?
        .flatten())
}
async fn authorized_entity_room(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    kind: &str,
    entity: Uuid,
    requested: Option<i64>,
) -> Result<i64> {
    let room = entity_room(tx, kind, entity)
        .await?
        .ok_or(RpcError::Forbidden)?;
    if requested.is_some_and(|r| r != room) {
        return Err(RpcError::Forbidden);
    }
    room_access(tx, actor, &c.role, c.primary, room).await?;
    let domain = if kind == "patient_safety_incident" {
        "incident.read"
    } else if kind == "patient_safety_investigation" {
        "incident.read.investigation_detail"
    } else {
        "patient.read.clinical_detail"
    };
    require(tx, c, domain).await?;
    Ok(room)
}
async fn active_room(tx: &mut Transaction<'_, Postgres>, room: i64) -> Result<()> {
    if sqlx::query_scalar::<_, i64>(
        "SELECT id FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
    )
    .bind(room)
    .fetch_optional(&mut **tx)
    .await?
    .is_none()
    {
        return Err(RpcError::Conflict);
    }
    Ok(())
}
struct AssignmentChange<'a> {
    assignment: &'a str,
    staff: Uuid,
    old_room: Option<i64>,
    room: i64,
    old_status: Option<&'a str>,
    status: &'a str,
    note: &'a str,
}

async fn assignment_event(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    change: AssignmentChange<'_>,
) -> Result<()> {
    let AssignmentChange {
        assignment,
        staff,
        old_room,
        room,
        old_status,
        status,
        note,
    } = change;
    let event = match old_status {
        None => "assigned",
        Some("active") if status == "released" => "released",
        _ if old_room != Some(room) => "reassigned",
        _ => "assignment_updated",
    };
    sqlx::query("INSERT INTO aureka_quality.staff_team_assignment_events
        (assignment_id,staff_id,event_type,from_room_id,to_room_id,from_status,to_status,actor_id,note)
        VALUES($1::text::uuid,$2::text::uuid,$3,$4,$5,$6,$7,$8::text::uuid,$9)")
        .bind(assignment).bind(staff.to_string()).bind(event).bind(old_room).bind(room).bind(old_status)
        .bind(status).bind(actor.to_string()).bind(note).execute(&mut **tx).await?;
    Ok(())
}
impl QualityRepository {
    pub async fn staff_entity_has_room_access(
        &self,
        actor: Uuid,
        kind: &str,
        entity: Uuid,
        room: Option<i64>,
    ) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let allowed = match authorized_entity_room(&mut tx, actor, &c, kind, entity, room).await {
            Ok(_) => true,
            Err(RpcError::Forbidden | RpcError::Invalid) => false,
            Err(e) => return Err(e),
        };
        tx.commit().await?;
        Ok(allowed)
    }
    pub async fn assign_staff_team(&self, actor: Uuid, staff: Uuid, room: i64) -> Result<Uuid> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP" | "PIC" | "VALIDATOR") {
            return Err(RpcError::Forbidden);
        }
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        active_room(&mut tx, room).await?;
        let found = sqlx::query_scalar::<_, String>(
            "SELECT id::text FROM aureka_quality.staff_directory
            WHERE id=$1::text::uuid AND directory_status='available' FOR UPDATE",
        )
        .bind(staff.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        if found.is_none() {
            return Err(RpcError::Conflict);
        }
        let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.staff_team_assignments
            (staff_id,room_id,assigned_user_id,assigned_by,assignment_status,is_locked)
            VALUES($1::text::uuid,$2,$3::text::uuid,$3::text::uuid,'active',true) RETURNING id::text")
            .bind(staff.to_string()).bind(room).bind(actor.to_string()).fetch_one(&mut *tx).await?;
        assignment_event(
            &mut tx,
            actor,
            AssignmentChange {
                assignment: &key,
                staff,
                old_room: None,
                room,
                old_status: None,
                status: "active",
                note: "Penetapan tim awal; identitas dikunci.",
            },
        )
        .await?;
        tx.commit().await?;
        Uuid::parse_str(&key).map_err(|_| RpcError::Database)
    }
    /// Explicit release/reassignment; preserve original staff and assignment IDs.
    pub async fn change_staff_team(
        &self,
        actor: Uuid,
        assignment: Uuid,
        new_room: Option<i64>,
        note: &str,
    ) -> Result<()> {
        let note = note.trim_matches(' ');
        if !(10..=2000).contains(&note.chars().count()) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        let staff = sqlx::query_scalar::<_, String>(
            "SELECT staff_id::text FROM aureka_quality.staff_team_assignments
            WHERE id=$1::text::uuid",
        )
        .bind(assignment.to_string())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Conflict)?;
        let directory = sqlx::query_scalar::<_, String>(
            "SELECT directory_status FROM aureka_quality.staff_directory
            WHERE id=$1::text::uuid FOR UPDATE",
        )
        .bind(&staff)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Conflict)?;
        let (room, status) = sqlx::query_as::<_, (i64, String)>(
            "SELECT room_id,assignment_status FROM aureka_quality.staff_team_assignments
            WHERE id=$1::text::uuid AND staff_id=$2::text::uuid FOR UPDATE",
        )
        .bind(assignment.to_string())
        .bind(&staff)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Conflict)?;
        if status != "active" {
            return Err(RpcError::Conflict);
        }
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        let (target, next) = if let Some(target) = new_room {
            if target == room || directory != "available" {
                return Err(RpcError::Invalid);
            }
            room_access(&mut tx, actor, &c.role, c.primary, target).await?;
            active_room(&mut tx, target).await?;
            (target, "active")
        } else {
            (room, "released")
        };
        sqlx::query("UPDATE aureka_quality.staff_team_assignments SET room_id=$2,assignment_status=$3,
            is_locked=($3='active'),release_note=$4,released_by=CASE WHEN $3='released' THEN $5::text::uuid END,
            released_at=CASE WHEN $3='released' THEN now() END,updated_at=now()
            WHERE id=$1::text::uuid").bind(assignment.to_string()).bind(target).bind(next).bind(note)
            .bind(actor.to_string()).execute(&mut *tx).await?;
        assignment_event(
            &mut tx,
            actor,
            AssignmentChange {
                assignment: &assignment.to_string(),
                staff: Uuid::parse_str(&staff).map_err(|_| RpcError::Database)?,
                old_room: Some(room),
                room: target,
                old_status: Some(&status),
                status: next,
                note,
            },
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
    /// Only trusted domain workflows should invoke this operation. Entity edit
    /// authorization and field semantics are checked; no arbitrary entity SQL.
    pub async fn set_staff_entity_attribution(
        &self,
        actor: Uuid,
        kind: &str,
        entity: Uuid,
        key: &str,
        staff: Option<Uuid>,
        attribution: &str,
    ) -> Result<()> {
        if key.is_empty()
            || key.len() > 200
            || !matches!(attribution, "responsible_provider" | "involved_person")
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        require(&mut tx, &c, "hr.read.performance").await?;
        let room = authorized_entity_room(&mut tx, actor, &c, kind, entity, None).await?;
        let valid = match kind {
            "clinical_death_audit" => key == "dpjp" && attribution == "responsible_provider",
            "clinical_pathway_audit" => {
                (key.starts_with("ppa:") && attribution == "responsible_provider")
                    || (key.starts_with("performer:") && attribution == "involved_person")
            }
            _ => false, // Incident/investigation field contracts remain unported.
        };
        if !valid {
            return Err(RpcError::Invalid);
        }
        // Parent audit writers must coordinate through the same parent row lock;
        // validated and archived audits cannot be changed via attribution only.
        let sql = if kind == "clinical_pathway_audit" {
            "SELECT status FROM aureka_quality.clinical_pathway_audits WHERE id=$1::text::uuid FOR UPDATE"
        } else {
            "SELECT status FROM aureka_quality.clinical_death_audits WHERE id=$1::text::uuid FOR UPDATE"
        };
        let status = sqlx::query_scalar::<_, String>(sql)
            .bind(entity.to_string())
            .fetch_one(&mut *tx)
            .await?;
        if !matches!(status.as_str(), "draft" | "reopened") {
            return Err(RpcError::Conflict);
        }
        if let Some(staff) = staff {
            let found=sqlx::query_scalar::<_,String>("SELECT a.id::text FROM aureka_quality.staff_team_assignments a
                JOIN aureka_quality.staff_directory d ON d.id=a.staff_id WHERE a.staff_id=$1::text::uuid AND a.room_id=$2
                AND a.assignment_status='active' AND a.is_locked AND d.directory_status='available' FOR SHARE OF a,d")
                .bind(staff.to_string()).bind(room).fetch_optional(&mut *tx).await?;
            if found.is_none() {
                return Err(RpcError::Forbidden);
            }
        }
        sqlx::query("DELETE FROM aureka_quality.staff_entity_attributions WHERE entity_type=$1 AND entity_id=$2::text::uuid AND field_key=$3")
            .bind(kind).bind(entity.to_string()).bind(key).execute(&mut *tx).await?;
        if let Some(staff) = staff {
            sqlx::query("INSERT INTO aureka_quality.staff_entity_attributions
                (entity_type,entity_id,staff_id,field_key,attribution_type,created_by,updated_by,updated_at)
                VALUES($1,$2::text::uuid,$3::text::uuid,$4,$5,$6::text::uuid,$6::text::uuid,now())")
                .bind(kind).bind(entity.to_string()).bind(staff.to_string()).bind(key).bind(attribution).bind(actor.to_string())
                .execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }
}
