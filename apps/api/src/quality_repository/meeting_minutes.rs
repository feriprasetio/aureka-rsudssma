//! PMKP minutes and in-app meeting invitations. No email is sent here.
use super::governance_rpc::{Caller, me, write_audit};
use super::system_capabilities::can_manage_pmkp_workspace;
use super::*;
use aureka_engine::catalog_rules::minutes_decisions_valid;
fn parse(s: String) -> Result<Value> {
    serde_json::from_str(&s).map_err(|_| RpcError::Database)
}
async fn meeting(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    key: Uuid,
    minutes: bool,
) -> Result<Option<i64>> {
    if !can_manage_pmkp_workspace(&c.role)
        || (minutes && !matches!(c.role.as_str(), "ADMIN" | "PMKP"))
    {
        return Err(RpcError::Forbidden);
    }
    let (room, status) = sqlx::query_as::<_, (Option<i64>, String)>(
        "SELECT room_id,status FROM aureka_system.pmkp_meetings WHERE id=$1::text::uuid FOR UPDATE",
    )
    .bind(key.to_string())
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(RpcError::Forbidden)?;
    if status == "cancelled" {
        return Err(RpcError::Conflict);
    }
    if let Some(room) = room {
        room_access(tx, actor, &c.role, c.primary, room).await?;
    }
    Ok(room)
}
async fn event(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    meeting: Uuid,
    kind: &str,
    payload: Value,
) -> Result<()> {
    sqlx::query("INSERT INTO aureka_system.pmkp_meeting_events(meeting_id,event_type,event_payload,actor_id)
        VALUES($1::text::uuid,$2,$3::text::jsonb,$4::text::uuid)")
        .bind(meeting.to_string()).bind(kind).bind(payload.to_string()).bind(actor.to_string()).execute(&mut **tx).await?;
    Ok(())
}
impl QualityRepository {
    pub async fn minutes_access(&self, actor: Uuid, key: Uuid) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let allowed = match meeting(&mut tx, actor, &c, key, true).await {
            Ok(_) => true,
            Err(RpcError::Forbidden | RpcError::Conflict) => false,
            Err(e) => return Err(e),
        };
        tx.commit().await?;
        Ok(allowed)
    }
    pub async fn minutes_save(
        &self,
        actor: Uuid,
        key: Uuid,
        command: &str,
        summary: Option<&str>,
        decisions: Option<Value>,
        expected: Option<&str>,
    ) -> Result<Uuid> {
        if !matches!(command, "save" | "finalize" | "revise") {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        meeting(&mut tx, actor, &c, key, true).await?;
        let old = sqlx::query_as::<_, (String, bool, bool, String, String)>(
            "SELECT id::text,finalized_at IS NOT NULL,
            updated_at IS NOT DISTINCT FROM $2::text::timestamptz,summary,decisions_json::text
            FROM aureka_system.pmkp_meeting_minutes WHERE meeting_id=$1::text::uuid FOR UPDATE",
        )
        .bind(key.to_string())
        .bind(expected)
        .fetch_optional(&mut *tx)
        .await?;
        if old.as_ref().is_some_and(|x| !x.2) || (old.is_none() && expected.is_some()) {
            return Err(RpcError::Conflict);
        }
        let id = match command {
            "save" => {
                let summary = summary.unwrap_or("").trim_matches(' ');
                let decisions = decisions.ok_or(RpcError::Invalid)?;
                if !(5..=16000).contains(&summary.chars().count())
                    || !minutes_decisions_valid(&decisions)
                    || old.as_ref().is_some_and(|x| x.1)
                {
                    return Err(RpcError::Invalid);
                }
                sqlx::query_scalar::<_,String>("INSERT INTO aureka_system.pmkp_meeting_minutes AS m(meeting_id,summary,decisions_json,created_by)
                    VALUES($1::text::uuid,$2,$3::text::jsonb,$4::text::uuid) ON CONFLICT(meeting_id) DO UPDATE SET
                    summary=excluded.summary,decisions_json=excluded.decisions_json,updated_at=clock_timestamp()
                    WHERE m.finalized_at IS NULL AND m.updated_at IS NOT DISTINCT FROM $5::text::timestamptz RETURNING id::text")
                    .bind(key.to_string()).bind(summary).bind(decisions.to_string()).bind(actor.to_string()).bind(expected)
                    .fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?
            }
            "finalize" => {
                let (id, finalized, _, summary, decisions) = old.ok_or(RpcError::Conflict)?;
                if finalized
                    || summary.trim_matches(' ').chars().count() < 5
                    || !minutes_decisions_valid(&parse(decisions)?)
                {
                    return Err(RpcError::Conflict);
                }
                sqlx::query("UPDATE aureka_system.pmkp_meeting_minutes SET finalized_at=clock_timestamp(),finalized_by=$2::text::uuid,updated_at=clock_timestamp()
                    WHERE id=$1::text::uuid AND finalized_at IS NULL").bind(&id).bind(actor.to_string()).execute(&mut *tx).await?;
                sqlx::query("INSERT INTO aureka_system.pmkp_minutes_revisions(meeting_id,minutes_id,revision_no,summary,discussion_json,decisions_json,action_items_json,finalized_by,finalized_at)
                    SELECT m.meeting_id,m.id,(SELECT coalesce(max(revision_no),0)+1 FROM aureka_system.pmkp_minutes_revisions WHERE meeting_id=m.meeting_id),
                    m.summary,m.discussion_json,m.decisions_json,m.action_items_json,m.finalized_by,m.finalized_at FROM aureka_system.pmkp_meeting_minutes m WHERE id=$1::text::uuid")
                    .bind(&id).execute(&mut *tx).await?;
                id
            }
            "revise" => {
                let (id, finalized, _, _, _) = old.ok_or(RpcError::Conflict)?;
                if !finalized {
                    return Err(RpcError::Conflict);
                }
                if sqlx::query("UPDATE aureka_system.pmkp_meeting_minutes m SET finalized_at=NULL,finalized_by=NULL,updated_at=clock_timestamp()
                    WHERE m.id=$1::text::uuid AND EXISTS(SELECT 1 FROM aureka_system.pmkp_minutes_revisions r WHERE r.minutes_id=m.id AND r.finalized_at=m.finalized_at)")
                    .bind(&id).execute(&mut *tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
                id
            }
            _ => return Err(RpcError::Invalid),
        };
        write_audit(
            &mut tx,
            actor,
            &c,
            command,
            "meeting_minutes",
            Some(&id),
            serde_json::json!({"meeting_id":key}),
        )
        .await?;
        tx.commit().await?;
        Uuid::parse_str(&id).map_err(|_| RpcError::Database)
    }
    pub async fn minutes_link_decision(
        &self,
        actor: Uuid,
        key: Uuid,
        revision: Uuid,
        no: i32,
        action: Uuid,
    ) -> Result<bool> {
        if !(1..=50).contains(&no) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        meeting(&mut tx, actor, &c, key, true).await?;
        let valid=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_system.pmkp_minutes_revisions r
            JOIN aureka_system.pmkp_meeting_minutes m ON m.id=r.minutes_id AND m.finalized_at=r.finalized_at
            WHERE r.id=$1::text::uuid AND r.meeting_id=$2::text::uuid AND $3 BETWEEN 1 AND jsonb_array_length(r.decisions_json))")
            .bind(revision.to_string()).bind(key.to_string()).bind(no).fetch_one(&mut *tx).await?;
        if !valid {
            return Err(RpcError::Conflict);
        }
        let room=sqlx::query_scalar::<_,Option<i64>>("SELECT a.assigned_room_id FROM aureka_governance.actions a
            JOIN aureka_governance.action_source_links l ON l.action_id=a.id AND l.source_kind='meeting' AND l.source_id=$2::text::uuid AND l.unlinked_at IS NULL
            WHERE a.id=$1::text::uuid AND a.status<>'dibatalkan' FOR SHARE OF a,l")
            .bind(action.to_string()).bind(key.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        if let Some(room) = room {
            room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        }
        let existing=sqlx::query_scalar::<_,String>("SELECT action_id::text FROM aureka_system.pmkp_minutes_decision_links WHERE revision_id=$1::text::uuid AND decision_no=$2")
            .bind(revision.to_string()).bind(no).fetch_optional(&mut *tx).await?;
        if let Some(existing) = existing {
            if existing != action.to_string() {
                return Err(RpcError::Conflict);
            }
        } else {
            sqlx::query("INSERT INTO aureka_system.pmkp_minutes_decision_links(revision_id,decision_no,action_id,linked_by)
                VALUES($1::text::uuid,$2,$3::text::uuid,$4::text::uuid)").bind(revision.to_string()).bind(no).bind(action.to_string()).bind(actor.to_string()).execute(&mut *tx).await?;
            write_audit(
                &mut tx,
                actor,
                &c,
                "link",
                "meeting_decision",
                Some(&revision.to_string()),
                serde_json::json!({"decision_no":no,"action_id":action}),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(true)
    }
    pub async fn minutes_workspace(&self, actor: Uuid, key: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        meeting(&mut tx, actor, &c, key, true).await?;
        let rooms = super::canonical_encounter::scoped_rooms(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"WITH m AS MATERIALIZED(
            SELECT id,summary,decisions_json,finalized_at,updated_at FROM aureka_system.pmkp_meeting_minutes WHERE meeting_id=$1::text::uuid
        ), acts AS MATERIALIZED(
            SELECT a.id,a.title,a.status FROM aureka_governance.actions a JOIN aureka_governance.action_source_links l
            ON l.action_id=a.id AND l.source_kind='meeting' AND l.source_id=$1::text::uuid AND l.unlinked_at IS NULL
            WHERE a.assigned_room_id IS NULL OR a.assigned_room_id=ANY($2::bigint[])
        ), revisions AS(
            SELECT r.id,r.revision_no,r.summary,r.decisions_json,r.finalized_at,coalesce(r.finalized_at=(SELECT finalized_at FROM m),false) current_final,
            coalesce((SELECT jsonb_agg(jsonb_build_object('decision_no',l.decision_no,
                'action_id',CASE WHEN a.assigned_room_id IS NULL OR a.assigned_room_id=ANY($2::bigint[]) THEN a.id END,
                'title',CASE WHEN a.assigned_room_id IS NULL OR a.assigned_room_id=ANY($2::bigint[]) THEN a.title END,
                'status',CASE WHEN a.assigned_room_id IS NULL OR a.assigned_room_id=ANY($2::bigint[]) THEN a.status END,
                'active',EXISTS(SELECT 1 FROM acts t WHERE t.id=a.id)) ORDER BY l.decision_no)
                FROM aureka_system.pmkp_minutes_decision_links l JOIN aureka_governance.actions a ON a.id=l.action_id WHERE l.revision_id=r.id),'[]'::jsonb) links
            FROM aureka_system.pmkp_minutes_revisions r WHERE r.meeting_id=$1::text::uuid ORDER BY r.revision_no DESC LIMIT 30
        ) SELECT jsonb_build_object('meeting_id',$1::text::uuid,'minutes',(SELECT to_jsonb(m) FROM m),
            'revisions',coalesce((SELECT jsonb_agg(to_jsonb(r) ORDER BY revision_no DESC) FROM revisions r),'[]'::jsonb),
            'actions',coalesce((SELECT jsonb_agg(to_jsonb(a) ORDER BY title,id) FROM (SELECT * FROM acts WHERE status<>'dibatalkan' ORDER BY title,id LIMIT 100)a),'[]'::jsonb))::text"#)
            .bind(key.to_string()).bind(rooms).fetch_one(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn send_meeting_invitation(
        &self,
        actor: Uuid,
        key: Uuid,
        user: Uuid,
        note: &str,
    ) -> Result<Value> {
        if note.chars().count() > 1000 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let room = meeting(&mut tx, actor, &c, key, false).await?;
        let (name,email,invite_room)=sqlx::query_as::<_,(String,Option<String>,Option<i64>)>("SELECT p.full_name,coalesce(p.email,u.email),coalesce($2::bigint,p.primary_room_id)
            FROM aureka_system.user_profiles p JOIN aureka_auth.auth_users u ON u.id=p.user_id JOIN aureka_system.app_roles r ON r.id=p.role_id
            WHERE p.user_id=$1::text::uuid AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND u.disabled_at IS NULL
            AND r.is_active AND r.code='PIC' AND ($2::bigint IS NULL OR p.primary_room_id=$2 OR EXISTS(SELECT 1 FROM aureka_system.user_room_assignments a
            WHERE a.user_id=p.user_id AND a.room_id=$2 AND a.is_active)) FOR SHARE OF p,u,r")
            .bind(user.to_string()).bind(room).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        let found=sqlx::query_scalar::<_,String>("SELECT id::text FROM aureka_system.pmkp_meeting_invitees WHERE meeting_id=$1::text::uuid AND invited_user_id=$2::text::uuid
            ORDER BY created_at DESC,id LIMIT 2 FOR UPDATE").bind(key.to_string()).bind(user.to_string()).fetch_all(&mut *tx).await?;
        if found.len() > 1 {
            return Err(RpcError::Conflict);
        }
        let id = if let Some(id) = found.first() {
            sqlx::query("UPDATE aureka_system.pmkp_meeting_invitees SET invited_room_id=$2,invitee_name=$3,invitee_email=$4,invitee_role='PIC',
                delivery_status='sent',invitation_note=$5,sent_at=now() WHERE id=$1::text::uuid")
                .bind(id).bind(invite_room).bind(name).bind(email).bind(note).execute(&mut *tx).await?;
            id.clone()
        } else {
            sqlx::query_scalar::<_,String>("INSERT INTO aureka_system.pmkp_meeting_invitees(meeting_id,invited_user_id,invited_room_id,invitee_name,invitee_email,invitee_role,
                delivery_status,invitation_note,sent_at,created_by) VALUES($1::text::uuid,$2::text::uuid,$3,$4,$5,'PIC','sent',$6,now(),$7::text::uuid) RETURNING id::text")
                .bind(key.to_string()).bind(user.to_string()).bind(invite_room).bind(name).bind(email).bind(note).bind(actor.to_string()).fetch_one(&mut *tx).await?
        };
        event(
            &mut tx,
            actor,
            key,
            "invitation_sent",
            serde_json::json!({"invitee_id":id,"invited_user_id":user,"delivery_channel":"in_app"}),
        )
        .await?;
        tx.commit().await?;
        Ok(
            serde_json::json!({"success":true,"invitee_id":id,"delivery_status":"sent","channel":"in_app"}),
        )
    }
    pub async fn respond_meeting_invitation(
        &self,
        actor: Uuid,
        invitee: Uuid,
        response: &str,
        note: &str,
    ) -> Result<Value> {
        if !matches!(response, "accepted" | "declined") || note.chars().count() > 1000 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        actor_role(&mut tx, actor).await?;
        let meeting_id=sqlx::query_scalar::<_,String>("SELECT meeting_id::text FROM aureka_system.pmkp_meeting_invitees WHERE id=$1::text::uuid AND invited_user_id=$2::text::uuid")
            .bind(invitee.to_string()).bind(actor.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        let status = sqlx::query_scalar::<_, String>(
            "SELECT status FROM aureka_system.pmkp_meetings WHERE id=$1::text::uuid FOR UPDATE",
        )
        .bind(&meeting_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Forbidden)?;
        if status == "cancelled" {
            return Err(RpcError::Conflict);
        }
        let raw=sqlx::query_scalar::<_,String>("UPDATE aureka_system.pmkp_meeting_invitees SET response_status=$3,response_note=$4,responded_at=now()
            WHERE id=$1::text::uuid AND invited_user_id=$2::text::uuid AND delivery_status IN ('sent','delivered')
            RETURNING jsonb_build_object('success',true,'response_status',response_status,'responded_at',responded_at)::text")
            .bind(invitee.to_string()).bind(actor.to_string()).bind(response).bind(note).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        event(
            &mut tx,
            actor,
            Uuid::parse_str(&meeting_id).map_err(|_| RpcError::Database)?,
            "invitation_response",
            serde_json::json!({"invitee_id":invitee,"response":response,"note":note}),
        )
        .await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
}

async fn attendance_scope(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    key: Uuid,
    attendance: Uuid,
) -> Result<(String, String, String)> {
    meeting(tx, actor, c, key, true).await?;
    super::canonical_encounter::require(tx, c, "hr.read.directory").await?;
    let (room,name,status,digest)=sqlx::query_as::<_,(Option<i64>,String,String,String)>("SELECT a.attendee_room_id,a.attendee_name,a.attendance_status,encode(sha256(convert_to(jsonb_build_array(a.meeting_id,a.invitee_id,a.attendee_user_id,a.attendee_name,a.attendee_room_id,a.attendance_status,extract(epoch from a.attendance_at))::text,'UTF8')),'hex')
        FROM aureka_system.pmkp_meeting_attendance a WHERE a.meeting_id=$1::text::uuid AND a.id=$2::text::uuid FOR UPDATE")
        .bind(key.to_string()).bind(attendance.to_string()).fetch_optional(&mut **tx).await?.ok_or(RpcError::Forbidden)?;
    if let Some(room) = room {
        room_access(tx, actor, &c.role, c.primary, room).await?;
    }
    Ok((name, status, digest))
}
impl QualityRepository {
    pub async fn link_meeting_attendance_staff(
        &self,
        actor: Uuid,
        key: Uuid,
        attendance: Uuid,
        employee: &str,
        expected_staff: Option<Uuid>,
        expected_digest: Option<&str>,
    ) -> Result<Value> {
        let employee = employee.trim();
        if employee.is_empty() || employee.len() > 100 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        let (attendee, status, digest) =
            attendance_scope(&mut tx, actor, &c, key, attendance).await?;
        if status != "hadir" {
            return Err(RpcError::Conflict);
        }
        let (staff, name, code) = sqlx::query_as::<_, (String, String, String)>(
            "SELECT id::text,display_name,employee_code FROM aureka_quality.staff_directory
            WHERE employee_code=$1 AND directory_status='available' FOR SHARE",
        )
        .bind(employee)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Invalid)?;
        let linked = expected_staff.is_some();
        if let Some(expected) = expected_staff {
            if expected.to_string() != staff || expected_digest != Some(digest.as_str()) {
                return Err(RpcError::Conflict);
            }
            if sqlx::query("INSERT INTO aureka_system.meeting_attendance_staff_links AS l(attendance_id,staff_id,source_digest,linked_by)
                VALUES($1::text::uuid,$2::text::uuid,$3,$4::text::uuid) ON CONFLICT(attendance_id) DO UPDATE SET
                source_digest=excluded.source_digest,linked_by=excluded.linked_by,linked_at=now() WHERE l.staff_id=excluded.staff_id")
                .bind(attendance.to_string()).bind(&staff).bind(&digest).bind(actor.to_string()).execute(&mut *tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
            write_audit(
                &mut tx,
                actor,
                &c,
                "link",
                "meeting_attendance",
                Some(&attendance.to_string()),
                serde_json::json!({"meeting_id":key,"staff_id":staff}),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(
            serde_json::json!({"attendance_id":attendance,"staff_id":staff,"display_name":name,"employee_code":code,"source_digest":digest,"attendee_name":attendee,"linked":linked}),
        )
    }
    pub async fn unlink_meeting_attendance_staff(
        &self,
        actor: Uuid,
        key: Uuid,
        attendance: Uuid,
    ) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        attendance_scope(&mut tx, actor, &c, key, attendance).await?;
        let staff=sqlx::query_scalar::<_,String>("DELETE FROM aureka_system.meeting_attendance_staff_links WHERE attendance_id=$1::text::uuid RETURNING staff_id::text")
            .bind(attendance.to_string()).fetch_optional(&mut *tx).await?;
        if let Some(staff) = staff {
            write_audit(
                &mut tx,
                actor,
                &c,
                "unlink",
                "meeting_attendance",
                Some(&attendance.to_string()),
                serde_json::json!({"meeting_id":key,"staff_id":staff}),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(true)
    }
    pub async fn meeting_evidence(&self, actor: Uuid, key: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        meeting(&mut tx, actor, &c, key, true).await?;
        super::canonical_encounter::require(&mut tx, &c, "hr.read.directory").await?;
        let rooms = super::canonical_encounter::scoped_rooms(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"WITH invitees AS MATERIALIZED(
            SELECT id,response_status,delivery_status FROM aureka_system.pmkp_meeting_invitees WHERE meeting_id=$1::text::uuid
            AND (invited_room_id IS NULL OR invited_room_id=ANY($2::bigint[]))
        ), attendance AS MATERIALIZED(
            SELECT a.id,a.attendee_name,a.attendance_status,a.attendance_at,a.invitee_id,l.staff_id,
            coalesce(l.source_digest=encode(sha256(convert_to(jsonb_build_array(a.meeting_id,a.invitee_id,a.attendee_user_id,a.attendee_name,a.attendee_room_id,a.attendance_status,extract(epoch from a.attendance_at))::text,'UTF8')),'hex') AND a.attendance_status='hadir' AND a.attendance_at IS NOT NULL,false) live
            FROM aureka_system.pmkp_meeting_attendance a LEFT JOIN aureka_system.meeting_attendance_staff_links l ON l.attendance_id=a.id
            WHERE a.meeting_id=$1::text::uuid AND (a.attendee_room_id IS NULL OR a.attendee_room_id=ANY($2::bigint[]))
        ), acts AS MATERIALIZED(
            SELECT DISTINCT a.id,a.status FROM aureka_governance.action_source_links l JOIN aureka_governance.actions a ON a.id=l.action_id
            WHERE l.source_kind='meeting' AND l.source_id=$1::text::uuid AND l.unlinked_at IS NULL AND (a.assigned_room_id IS NULL OR a.assigned_room_id=ANY($2::bigint[]))
        ) SELECT jsonb_build_object('meeting_id',$1::text::uuid,'basis','meeting_evidence_v1',
            'invited',(SELECT count(*) FROM invitees WHERE delivery_status<>'cancelled'),
            'accepted',(SELECT count(*) FROM invitees WHERE delivery_status<>'cancelled' AND response_status='accepted'),
            'attendance_records',(SELECT count(*) FROM attendance),'present_records',(SELECT count(*) FROM attendance WHERE attendance_status='hadir' AND attendance_at IS NOT NULL),
            'present_invitees',(SELECT count(DISTINCT i.id) FROM invitees i JOIN attendance a ON a.invitee_id=i.id WHERE i.delivery_status<>'cancelled' AND a.attendance_status='hadir' AND a.attendance_at IS NOT NULL),
            'linked_staff_records',(SELECT count(*) FROM attendance WHERE live),'stale_links',(SELECT count(*) FROM attendance WHERE staff_id IS NOT NULL AND NOT live),
            'finalized_minutes',EXISTS(SELECT 1 FROM aureka_system.pmkp_meeting_minutes WHERE meeting_id=$1::text::uuid AND finalized_at IS NOT NULL),
            'actions',(SELECT count(*) FROM acts),'verified_actions',(SELECT count(*) FROM acts WHERE status='terverifikasi'),
            'rows',coalesce((SELECT jsonb_agg(to_jsonb(x) ORDER BY attendance_at DESC NULLS LAST,id) FROM (SELECT * FROM attendance ORDER BY attendance_at DESC NULLS LAST,id LIMIT 100)x),'[]'::jsonb))::text"#)
            .bind(key.to_string()).bind(rooms).fetch_one(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn staff_meeting_history(&self, actor: Uuid, staff: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        super::canonical_encounter::require(&mut tx, &c, "hr.read.directory").await?;
        let rooms = super::canonical_encounter::scoped_rooms(&mut tx, actor, &c, None).await?;
        let raw=sqlx::query_scalar::<_,String>(r#"WITH rows AS MATERIALIZED(
            SELECT DISTINCT m.id,m.meeting_code,m.title,m.meeting_date
            FROM aureka_system.meeting_attendance_staff_links l JOIN aureka_system.pmkp_meeting_attendance a ON a.id=l.attendance_id
            JOIN aureka_system.pmkp_meetings m ON m.id=a.meeting_id WHERE l.staff_id=$1::text::uuid AND a.attendance_status='hadir'
            AND a.attendance_at IS NOT NULL AND l.source_digest=encode(sha256(convert_to(jsonb_build_array(a.meeting_id,a.invitee_id,a.attendee_user_id,a.attendee_name,a.attendee_room_id,a.attendance_status,extract(epoch from a.attendance_at))::text,'UTF8')),'hex')
            AND (m.room_id IS NULL OR m.room_id=ANY($2::bigint[])) AND (a.attendee_room_id IS NULL OR a.attendee_room_id=ANY($2::bigint[]))
        ) SELECT jsonb_build_object('staff_id',$1::text::uuid,'total',(SELECT count(*) FROM rows),
            'rows',coalesce((SELECT jsonb_agg(to_jsonb(x) ORDER BY meeting_date DESC,id) FROM (SELECT * FROM rows ORDER BY meeting_date DESC,id LIMIT 100)x),'[]'::jsonb))::text"#)
            .bind(staff.to_string()).bind(rooms).fetch_one(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
}
