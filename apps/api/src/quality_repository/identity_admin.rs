//! Native administrator and rate-limit candidates. No public routes.
//! The unauthenticated rate limiter requires a dedicated, tightly scoped pool.
use super::governance_rpc::{me, write_audit};
use super::*;
fn normalize_username(raw: &str) -> Result<String> {
    let s = raw.trim().to_ascii_lowercase();
    if !(3..=30).contains(&s.len())
        || !s.as_bytes()[0].is_ascii_alphanumeric()
        || !s
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    {
        return Err(RpcError::Invalid);
    }
    Ok(s)
}
#[derive(Clone, Copy)]
pub enum AdminUserList {
    Profiles,
    V2,
    V3,
}
impl QualityRepository {
    pub async fn admin_list_user_profiles(
        &self,
        actor: Uuid,
        version: AdminUserList,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if c.role != "ADMIN" {
            return Err(RpcError::Forbidden);
        }
        let query=match version{
            AdminUserList::Profiles=>"SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY lower(full_name),user_id),'[]'::jsonb)::text FROM (
                SELECT p.user_id,p.full_name,p.email,p.primary_room_id,p.role_id,p.is_active,p.created_at,r.code role_code,r.name role_name
                FROM aureka_system.user_profiles p LEFT JOIN aureka_system.app_roles r ON r.id=p.role_id)x",
            AdminUserList::V2=>"SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY is_active,lower(full_name),user_id),'[]'::jsonb)::text FROM (
                SELECT user_id,full_name,email,primary_room_id,role_id,is_active,created_at,deactivated_at FROM aureka_system.user_profiles)x",
            AdminUserList::V3=>"SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY is_active,lower(full_name),user_id),'[]'::jsonb)::text FROM (
                SELECT user_id,full_name,email,username,primary_room_id,role_id,is_active,created_at,deactivated_at,must_change_password FROM aureka_system.user_profiles)x",
        };
        let raw = sqlx::query_scalar::<_, String>(query)
            .fetch_one(&mut *tx)
            .await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn admin_update_user_profile(
        &self,
        actor: Uuid,
        user: Uuid,
        name: &str,
        room: Option<i64>,
        role: Uuid,
        active: bool,
    ) -> Result<bool> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 200 || user.is_nil() || role.is_nil() {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        // Global admin mutation lock precedes actor/target row locks.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('aureka.admin.identity',0))")
            .execute(&mut *tx)
            .await?;
        let c = me(&mut tx, actor).await?;
        if c.role != "ADMIN" {
            return Err(RpcError::Forbidden);
        }
        let next_role=sqlx::query_scalar::<_,String>("SELECT code FROM aureka_system.app_roles WHERE id=$1::text::uuid AND is_active FOR SHARE")
            .bind(role.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Invalid)?;
        if user == actor && (!active || next_role != "ADMIN") {
            return Err(RpcError::Forbidden);
        }
        if let Some(room) = room
            && sqlx::query_scalar::<_, i64>(
                "SELECT id FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
            )
            .bind(room)
            .fetch_optional(&mut *tx)
            .await?
            .is_none()
        {
            return Err(RpcError::Invalid);
        }
        let before=sqlx::query_scalar::<_,String>("SELECT jsonb_build_object('full_name',p.full_name,'primary_room_id',p.primary_room_id,
            'role_id',p.role_id,'is_active',p.is_active,'deactivated_at',p.deactivated_at)::text FROM aureka_system.user_profiles p
            JOIN aureka_auth.auth_users u ON u.id=p.user_id WHERE p.user_id=$1::text::uuid AND (NOT $2 OR u.disabled_at IS NULL) FOR UPDATE OF p,u")
            .bind(user.to_string()).bind(active).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        let old: Value = serde_json::from_str(&before).map_err(|_| RpcError::Database)?;
        let changed = old["role_id"] != serde_json::json!(role)
            || old["primary_room_id"] != serde_json::json!(room)
            || old["is_active"] != serde_json::json!(active);
        let after=sqlx::query_scalar::<_,String>("UPDATE aureka_system.user_profiles SET full_name=$2,primary_room_id=$3,role_id=$4::text::uuid,
            is_active=$5,deactivated_at=CASE WHEN $5 THEN NULL ELSE coalesce(deactivated_at,now()) END,updated_at=now()
            WHERE user_id=$1::text::uuid RETURNING jsonb_build_object('full_name',full_name,'primary_room_id',primary_room_id,
            'role_id',role_id,'is_active',is_active,'deactivated_at',deactivated_at)::text")
            .bind(user.to_string()).bind(name).bind(room).bind(role.to_string()).bind(active).fetch_one(&mut *tx).await?;
        if changed {
            for sql in [
                "UPDATE aureka_auth.access_sessions SET revoked_at=now() WHERE user_id=$1::text::uuid AND revoked_at IS NULL",
                "UPDATE aureka_auth.sessions SET revoked_at=now() WHERE user_id=$1::text::uuid AND revoked_at IS NULL",
            ] {
                sqlx::query(sql)
                    .bind(user.to_string())
                    .execute(&mut *tx)
                    .await?;
            }
            // Fail closed on a room change: old grants are never silently inherited.
            if old["primary_room_id"] != serde_json::json!(room) || !active {
                sqlx::query("UPDATE aureka_system.user_room_assignments SET is_active=false,is_primary=false WHERE user_id=$1::text::uuid")
                    .bind(user.to_string()).execute(&mut *tx).await?;
                if let Some(room) = room.filter(|_| active) {
                    sqlx::query("INSERT INTO aureka_system.user_room_assignments(user_id,room_id,is_active,is_primary) VALUES($1::text::uuid,$2,true,true)
                        ON CONFLICT(user_id,room_id) DO UPDATE SET is_active=true,is_primary=true")
                        .bind(user.to_string()).bind(room).execute(&mut *tx).await?;
                }
            }
        }
        let after: Value = serde_json::from_str(&after).map_err(|_| RpcError::Database)?;
        write_audit(
            &mut tx,
            actor,
            &c,
            "admin_update_user_profile",
            "user_profile",
            Some(&user.to_string()),
            serde_json::json!({"before":old,"after":after}),
        )
        .await?;
        tx.commit().await?;
        Ok(true)
    }
    /// Authenticated ADMIN-only availability probe; never public enumeration.
    pub async fn username_available(&self, actor: Uuid, raw: &str) -> Result<bool> {
        let name = normalize_username(raw)?;
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if c.role != "ADMIN" {
            return Err(RpcError::Forbidden);
        }
        let available = sqlx::query_scalar::<_, bool>(
            "SELECT NOT EXISTS(SELECT 1 FROM aureka_system.user_profiles WHERE lower(username)=$1)",
        )
        .bind(name)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(available)
    }
    /// Internal rate limit returns true when over quota, matching the source.
    pub async fn consume_user_rate_limit(&self, actor: Uuid, bucket: &str) -> Result<bool> {
        let (limit, seconds) = match bucket {
            "tanya" => (20, 600),
            "document_ingest" => (5, 60),
            "admin_password_reset" => (10, 600),
            _ => return Err(RpcError::Invalid),
        };
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if bucket == "admin_password_reset" && c.role != "ADMIN" {
            return Err(RpcError::Forbidden);
        }
        let hits=sqlx::query_scalar::<_,i32>("INSERT INTO aureka_private.edge_rate_limit_windows AS w(user_id,bucket,window_start,hit_count,updated_at)
            VALUES($1::text::uuid,$2,to_timestamp(floor(extract(epoch FROM statement_timestamp())/$3::integer)*$3::integer),1,clock_timestamp())
            ON CONFLICT(user_id,bucket) DO UPDATE SET window_start=excluded.window_start,
            hit_count=CASE WHEN w.window_start=excluded.window_start THEN least(w.hit_count+1,1000000) ELSE 1 END,updated_at=clock_timestamp()
            RETURNING hit_count").bind(actor.to_string()).bind(bucket).bind(seconds).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        Ok(hits > limit)
    }
    /// Structured, deliberately redacted telemetry. Do not store arbitrary UI
    /// messages, URLs, stacks, identifiers, patient data or request bodies.
    pub async fn log_client_error(
        &self,
        actor: Uuid,
        module: &str,
        code: &str,
        build: &str,
    ) -> Result<()> {
        let safe = |s: &str, max: usize| {
            !s.is_empty()
                && s.len() <= max
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        };
        if !safe(module, 80) || !safe(code, 80) || !safe(build, 60) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
            .bind(format!("aureka.client_error:{actor}"))
            .execute(&mut *tx)
            .await?;
        let hits=sqlx::query_scalar::<_,i64>("SELECT count(*) FROM aureka_governance.audit_log WHERE actor_user_id=$1::text::uuid AND action='client_error' AND created_at>now()-interval '1 hour'")
            .bind(actor.to_string()).fetch_one(&mut *tx).await?;
        if hits < 30 {
            write_audit(
                &mut tx,
                actor,
                &c,
                "client_error",
                "ui_error",
                Some(module),
                serde_json::json!({"code":code,"build":build}),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}
/// Dedicated pre-auth service; subject supplied by server-normalized login
/// workflow, not caller-selected arbitrary strings. Edge/IP throttle required.
pub struct PublicAuthThrottle {
    pool: PgPool,
}
impl PublicAuthThrottle {
    pub fn new_internal(pool: PgPool) -> Self {
        Self { pool }
    }
    pub async fn consume(&self, action: &str, subject: &str) -> Result<bool> {
        let (seconds, global, per_subject) = match action {
            "login" => (300, 600, 20),
            "recover" | "resend" => (600, 100, 3),
            _ => return Err(RpcError::Invalid),
        };
        let subject = subject.trim().to_lowercase();
        if !(3..=128).contains(&subject.chars().count()) || subject.contains('\0') {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let window=sqlx::query_scalar::<_,String>("SELECT to_timestamp(floor(extract(epoch FROM statement_timestamp())/$1::integer)*$1::integer)::text")
            .bind(seconds).fetch_one(&mut *tx).await?;
        let sql="INSERT INTO aureka_private.public_auth_rate_windows AS w(bucket,subject_hash,window_start,hit_count)
            VALUES($1,$2,$3::text::timestamptz,1) ON CONFLICT(bucket,subject_hash) DO UPDATE SET window_start=excluded.window_start,
            hit_count=CASE WHEN w.window_start=excluded.window_start THEN least(w.hit_count+1,1000000) ELSE 1 END RETURNING hit_count";
        let count = sqlx::query_scalar::<_, i32>(sql)
            .bind(action)
            .bind("global")
            .bind(&window)
            .fetch_one(&mut *tx)
            .await?;
        if count > global {
            tx.commit().await?;
            return Ok(true);
        }
        let hash =
            sqlx::query_scalar::<_, String>("SELECT encode(sha256(convert_to($1,'UTF8')),'hex')")
                .bind(subject)
                .fetch_one(&mut *tx)
                .await?;
        let hits = sqlx::query_scalar::<_, i32>(sql)
            .bind(action)
            .bind(hash)
            .bind(window)
            .fetch_one(&mut *tx)
            .await?;
        // Cleanup is a separate maintenance task to avoid cross-bucket deadlocks.
        tx.commit().await?;
        Ok(hits > per_subject)
    }
}

impl QualityRepository {
    /// Internal version digest; PostgreSQL byte-level SHA-256 retains the
    /// historical concatenation contract, including null version semantics.
    pub async fn document_version_hash(
        &self,
        actor: Uuid,
        summary: Option<&str>,
        content: Option<&str>,
        url: Option<&str>,
        version: Option<i32>,
    ) -> Result<Option<String>> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP") {
            return Err(RpcError::Forbidden);
        }
        let hash=sqlx::query_scalar::<_,Option<String>>("SELECT encode(sha256(convert_to(coalesce($1::text,'')||chr(10)||coalesce($2::text,'')||chr(10)||coalesce($3::text,'')||chr(10)||$4::integer::text,'UTF8')),'hex')")
            .bind(summary).bind(content).bind(url).bind(version).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        Ok(hash)
    }
}
/// Public link lookup requires its own restricted role and edge rate limit.
/// Only the room name is returned; tokens must never appear in logs.
pub struct PublicReportLookup {
    pool: PgPool,
}
impl PublicReportLookup {
    pub fn new_internal(pool: PgPool) -> Self {
        Self { pool }
    }
    pub async fn public_report_link_info(&self, token: &str) -> Result<Option<Value>> {
        if !(16..=64).contains(&token.len()) || token.contains('\0') {
            return Err(RpcError::Invalid);
        }
        let raw=sqlx::query_scalar::<_,String>("SELECT jsonb_build_object('room_name',r.name)::text
            FROM aureka_patient_safety.public_report_links l JOIN public.master_rooms r ON r.id=l.room_id
            WHERE l.token=$1 AND l.is_active AND r.is_active LIMIT 1")
            .bind(token).fetch_optional(&self.pool).await?;
        raw.map(|s| serde_json::from_str(&s).map_err(|_| RpcError::Database))
            .transpose()
    }
}

impl QualityRepository {
    /// Internal administrator provisioning: create an inactive, passwordless
    /// account and profile together. Activation and password enrollment require
    /// a separate verified workflow. Never trust signup role or room metadata.
    pub async fn create_inactive_account(
        &self,
        actor: Uuid,
        email: &str,
        username: &str,
        name: &str,
    ) -> Result<Uuid> {
        let username = normalize_username(username)?;
        let email = email.trim().to_ascii_lowercase();
        let name = name.trim();
        if email.len() > 254
            || email.split('@').count() != 2
            || email.split('@').any(str::is_empty)
            || email.chars().any(|c| c.is_control() || c.is_whitespace())
            || !(1..=200).contains(&name.chars().count())
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('aureka.admin.identity',0))")
            .execute(&mut *tx)
            .await?;
        let c = me(&mut tx, actor).await?;
        if c.role != "ADMIN" {
            return Err(RpcError::Forbidden);
        }
        let role = sqlx::query_scalar::<_, String>(
            "SELECT id::text FROM aureka_system.app_roles WHERE code='PIC' AND is_active FOR SHARE",
        )
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Conflict)?;
        let id=sqlx::query_scalar::<_,String>("INSERT INTO aureka_auth.auth_users(email,password_hash) VALUES($1,NULL) RETURNING id::text")
            .bind(&email).fetch_one(&mut *tx).await?;
        sqlx::query("INSERT INTO aureka_system.user_profiles(user_id,full_name,email,username,role_id,primary_room_id,is_active,must_change_password,must_change_password_at)
            VALUES($1::text::uuid,$2,$3,$4,$5::text::uuid,NULL,false,true,now())")
            .bind(&id).bind(name).bind(&email).bind(username).bind(role).execute(&mut *tx).await?;
        write_audit(
            &mut tx,
            actor,
            &c,
            "create_inactive",
            "user_profile",
            Some(&id),
            serde_json::json!({"role":"PIC","active":false}),
        )
        .await?;
        tx.commit().await?;
        Uuid::parse_str(&id).map_err(|_| RpcError::Database)
    }
    pub async fn send_mass_room_announcement(&self, actor: Uuid, body: &str) -> Result<i32> {
        let body = body.trim();
        if !(1..=4000).contains(&body.chars().count()) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if c.role != "ADMIN" {
            return Err(RpcError::Forbidden);
        }
        let count=sqlx::query_scalar::<_,i32>("WITH created AS(
            INSERT INTO aureka_system.support_conversations(room_id,created_by,subject)
            SELECT r.id,$1::text::uuid,'Pengumuman Massal' FROM public.master_rooms r WHERE r.is_active ORDER BY r.sort_order,r.id RETURNING id
        ), messages AS(
            INSERT INTO aureka_system.support_messages(conversation_id,sender_id,body)
            SELECT id,$1::text::uuid,$2 FROM created RETURNING id
        ) SELECT count(*)::integer FROM messages").bind(actor.to_string()).bind(body).fetch_one(&mut *tx).await?;
        if count == 0 {
            return Err(RpcError::Conflict);
        }
        write_audit(
            &mut tx,
            actor,
            &c,
            "mass_announcement",
            "support_conversation",
            None,
            serde_json::json!({"recipient_rooms":count}),
        )
        .await?;
        tx.commit().await?;
        Ok(count)
    }
}

/// Separate maintenance pool, never the application pool. The session-bound
/// identity must already be authenticated; session ID is internal metadata.
pub struct UnusedAccountMaintenance {
    pool: PgPool,
}
impl UnusedAccountMaintenance {
    pub fn new_internal(pool: PgPool) -> Self {
        Self { pool }
    }
    pub async fn admin_delete_user(
        &self,
        actor: Uuid,
        session: Uuid,
        target: Uuid,
    ) -> Result<bool> {
        if actor == target || actor.is_nil() || session.is_nil() || target.is_nil() {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT set_config('app.current_user_id',$1,true),set_config('app.current_session_id',$2,true)")
            .bind(actor.to_string()).bind(session.to_string()).execute(&mut *tx).await?;
        let c = me(&mut tx, actor).await?;
        if c.role != "ADMIN" {
            return Err(RpcError::Forbidden);
        }
        let ok = sqlx::query_scalar::<_, bool>(
            "SELECT aureka_private.native_delete_unused_account($1::text::uuid,$2::text::uuid)",
        )
        .bind(actor.to_string())
        .bind(target.to_string())
        .fetch_one(&mut *tx)
        .await?;
        if !ok {
            return Err(RpcError::Conflict);
        }
        write_audit(
            &mut tx,
            actor,
            &c,
            "delete_unused_account",
            "user_profile",
            Some(&target.to_string()),
            serde_json::json!({"inactive":true}),
        )
        .await?;
        tx.commit().await?;
        Ok(true)
    }
}
