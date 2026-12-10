//! Action creation and editing. Verified actions may not be silently modified.
use super::governance_rpc::{me, scoped, source_role, write_audit};
use super::*;
const CYCLE: &[&str] = &["cycle_plan", "cycle_do", "cycle_study_check", "cycle_act"];
const ADMIN_FIELDS: &[&str] = &[
    "recommendation_id",
    "parent_action_id",
    "title",
    "description",
    "responsible_level",
    "assigned_to_name",
    "assigned_room_id",
    "due_date",
    "expected_output",
    "improvement_method",
    "cycle_plan",
    "cycle_do",
    "cycle_study_check",
    "cycle_act",
];
fn cycle_valid(p: &Value) -> bool {
    CYCLE
        .iter()
        .all(|k| text(p, k).is_some_and(|s| s.trim_matches(' ').chars().count() >= 5))
}
fn valid(p: &Value) -> bool {
    text(p, "title").is_some_and(|s| s.trim_matches(' ').chars().count() >= 5)
        && matches!(
            text(p, "responsible_level"),
            Some("DEWAN_PENGAWAS" | "DIREKTUR" | "KABID" | "UNIT")
        )
        && matches!(text(p, "improvement_method"), Some("PDSA" | "PDCA"))
        && matches!(
            text(p, "status"),
            Some("terbuka" | "berjalan" | "selesai" | "terverifikasi" | "dibatalkan")
        )
}
fn nullable_room(p: &Value) -> Result<Option<i64>> {
    if optional(p, "assigned_room_id").is_none() {
        return Ok(None);
    }
    integer(p, "assigned_room_id")
        .filter(|n| *n > 0)
        .map(Some)
        .ok_or(RpcError::Invalid)
}
impl QualityRepository {
    pub async fn gov_save_action(&self, actor: Uuid, input: Value) -> Result<Uuid> {
        let fields = input.as_object().ok_or(RpcError::Invalid)?;
        let id = optional(&input, "id")
            .map(|s| Uuid::parse_str(&s).map_err(|_| RpcError::Invalid))
            .transpose()?;
        if fields.keys().any(|k| {
            k != "id"
                && k != "status"
                && k != "progress_note"
                && k != "evidence_url"
                && !ADMIN_FIELDS.contains(&k.as_str())
        }) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let managed = matches!(c.role.as_str(), "ADMIN" | "PMKP");
        let old = if let Some(id) = id {
            let raw=sqlx::query_scalar::<_,String>("SELECT to_jsonb(a)::text FROM aureka_governance.actions a WHERE id=$1::text::uuid FOR UPDATE")
                .bind(id.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
            Some(serde_json::from_str::<Value>(&raw).map_err(|_| RpcError::Database)?)
        } else {
            None
        };
        let mut merged=old.clone().unwrap_or_else(||serde_json::json!({"status":"terbuka","improvement_method":"PDSA",
            "description":"","expected_output":"","progress_note":"","cycle_plan":"","cycle_do":"","cycle_study_check":"","cycle_act":""}));
        if let Some(old) = old.as_ref() {
            let old_room = nullable_room(old)?;
            scoped(&mut tx, actor, &c, old_room).await?;
            let responsible = text(old, "responsible_level").ok_or(RpcError::Database)?;
            if !managed
                && !(responsible == c.role
                    || (responsible == "UNIT"
                        && matches!(c.role.as_str(), "PIC" | "VALIDATOR")
                        && old_room.is_some()
                        && old_room == c.primary))
            {
                return Err(RpcError::Forbidden);
            }
            if !managed
                && (ADMIN_FIELDS.iter().any(|k| fields.contains_key(*k))
                    || text(&input, "status")
                        .is_some_and(|s| !matches!(s, "" | "berjalan" | "selesai")))
            {
                return Err(RpcError::Forbidden);
            }
            if text(&input, "status") == Some("terverifikasi")
                && text(old, "status") != Some("terverifikasi")
            {
                return Err(RpcError::Forbidden);
            }
            if text(old, "status") == Some("terverifikasi") {
                // Reopening is a dedicated management-only step; no evidence edits
                // in the same request, and no implicit reopening by assignees.
                if !managed
                    || !matches!(text(&input, "status"), Some("berjalan" | "terbuka"))
                    || fields
                        .keys()
                        .any(|k| !matches!(k.as_str(), "id" | "status" | "progress_note"))
                {
                    return Err(RpcError::Conflict);
                }
            }
        } else {
            source_role(&c)?;
            if text(&input, "status").is_some_and(|s| s != "terbuka") {
                return Err(RpcError::Invalid);
            }
        }
        let map = merged.as_object_mut().ok_or(RpcError::Database)?;
        for (k, v) in fields {
            if k == "id" {
                continue;
            }
            if matches!(
                k.as_str(),
                "status" | "title" | "responsible_level" | "improvement_method"
            ) && (v.is_null() || v.as_str() == Some(""))
            {
                continue;
            }
            map.insert(k.clone(), v.clone());
        }
        if !valid(&merged)
            || (old.is_none()
                || CYCLE.iter().any(|k| fields.contains_key(*k))
                || fields.contains_key("improvement_method"))
                && !cycle_valid(&merged)
        {
            return Err(RpcError::Invalid);
        }
        let room = nullable_room(&merged)?;
        scoped(&mut tx, actor, &c, room).await?;
        if let Some(room) = room {
            let found = sqlx::query_scalar::<_, i64>(
                "SELECT id FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
            )
            .bind(room)
            .fetch_optional(&mut *tx)
            .await?;
            if found.is_none() {
                return Err(RpcError::Conflict);
            }
        }
        let parent = optional(&merged, "parent_action_id")
            .map(|s| Uuid::parse_str(&s).map_err(|_| RpcError::Invalid))
            .transpose()?;
        if parent.is_some() && parent == id {
            return Err(RpcError::Invalid);
        }
        if let Some(parent) = parent {
            // Serialize edits to action hierarchy among participating writers.
            sqlx::query(
                "SELECT pg_advisory_xact_lock(hashtextextended('aureka.action_hierarchy',0))",
            )
            .execute(&mut *tx)
            .await?;
            let found=sqlx::query_scalar::<_,bool>("WITH RECURSIVE chain AS (
                SELECT id,parent_action_id FROM aureka_governance.actions WHERE id=$1::text::uuid
                UNION SELECT a.id,a.parent_action_id FROM aureka_governance.actions a JOIN chain c ON a.id=c.parent_action_id)
                SELECT EXISTS(SELECT 1 FROM chain WHERE id=$2::text::uuid)")
                .bind(parent.to_string()).bind(id.map(|i|i.to_string())).fetch_one(&mut *tx).await?;
            if found {
                return Err(RpcError::Conflict);
            }
        }
        let due = date(&merged, "due_date")?;
        let recommendation = optional(&merged, "recommendation_id")
            .map(|s| Uuid::parse_str(&s).map_err(|_| RpcError::Invalid))
            .transpose()?;
        // Fixed field projection; no dynamically constructed SQL or caller-supplied actor.
        let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_governance.actions AS a
            (id,recommendation_id,parent_action_id,title,description,responsible_level,assigned_to_name,assigned_room_id,due_date,
            expected_output,improvement_method,cycle_plan,cycle_do,cycle_study_check,cycle_act,status,progress_note,evidence_url,created_by)
            VALUES(coalesce($1::text::uuid,gen_random_uuid()),$2::text::uuid,$3::text::uuid,$4,$5,$6,$7,$8,$9::text::date,
            $10,$11,$12,$13,$14,$15,$16,$17,$18,$19::text::uuid)
            ON CONFLICT(id) DO UPDATE SET recommendation_id=excluded.recommendation_id,parent_action_id=excluded.parent_action_id,
            title=excluded.title,description=excluded.description,responsible_level=excluded.responsible_level,assigned_to_name=excluded.assigned_to_name,
            assigned_room_id=excluded.assigned_room_id,due_date=excluded.due_date,expected_output=excluded.expected_output,
            improvement_method=excluded.improvement_method,cycle_plan=excluded.cycle_plan,cycle_do=excluded.cycle_do,
            cycle_study_check=excluded.cycle_study_check,cycle_act=excluded.cycle_act,status=excluded.status,
            progress_note=excluded.progress_note,evidence_url=excluded.evidence_url,updated_at=now() RETURNING id::text")
            .bind(id.map(|i|i.to_string())).bind(recommendation.map(|i|i.to_string())).bind(parent.map(|i|i.to_string()))
            .bind(text(&merged,"title")).bind(text(&merged,"description").unwrap_or("")).bind(text(&merged,"responsible_level"))
            .bind(optional(&merged,"assigned_to_name")).bind(room).bind(due).bind(text(&merged,"expected_output").unwrap_or(""))
            .bind(text(&merged,"improvement_method")).bind(text(&merged,"cycle_plan").unwrap_or(""))
            .bind(text(&merged,"cycle_do").unwrap_or("")).bind(text(&merged,"cycle_study_check").unwrap_or(""))
            .bind(text(&merged,"cycle_act").unwrap_or("")).bind(text(&merged,"status"))
            .bind(text(&merged,"progress_note").unwrap_or("")).bind(optional(&merged,"evidence_url")).bind(actor.to_string())
            .fetch_one(&mut *tx).await?;
        write_audit(
            &mut tx,
            actor,
            &c,
            if old.is_some() { "update" } else { "create" },
            "action",
            Some(&key),
            input,
        )
        .await?;
        tx.commit().await?;
        Uuid::parse_str(&key).map_err(|_| RpcError::Database)
    }
}
