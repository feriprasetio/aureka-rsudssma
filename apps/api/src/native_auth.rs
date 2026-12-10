//! Native Neon authentication candidate. Not wired into production.
//! TLS with verified server identity and a dedicated least-privilege pool are
//! required before activation; database logs must never include bound values.
pub mod http;
mod self_service;
use serde::Serialize;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone, Copy)]
pub enum NativeAuthError {
    Invalid,
    Unauthenticated,
    Forbidden,
    RateLimited,
    Unavailable,
}
impl From<sqlx::Error> for NativeAuthError {
    fn from(_: sqlx::Error) -> Self {
        Self::Unavailable
    }
}
type Result<T> = std::result::Result<T, NativeAuthError>;

#[derive(Serialize)]
pub struct NativeSession {
    pub user_id: Uuid,
    pub role_code: String,
    pub primary_room_id: Option<i64>,
    pub must_change_password: bool,
}
#[derive(Serialize)]
pub struct NativeLogin {
    pub access_token: String,
    pub session: NativeSession,
    pub expires_in: u32,
}
#[derive(Clone)]
pub struct NativeAuth {
    pool: PgPool,
}

const SESSION_SECONDS: u32 = 900;
const USERNAME_LIMIT: usize = 30;

fn username(raw: &str) -> Result<String> {
    let s = raw.trim().to_ascii_lowercase();
    if !(3..=USERNAME_LIMIT).contains(&s.len())
        || !s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        || !s
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    {
        return Err(NativeAuthError::Invalid);
    }
    Ok(s)
}
fn password_valid(s: &str) -> bool {
    !s.is_empty() && s.len() <= 72 && !s.contains('\0')
}
fn token_valid(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn parse_session(
    id: String,
    role: String,
    room: Option<i64>,
    rotation: bool,
) -> Result<NativeSession> {
    if !matches!(
        role.as_str(),
        "ADMIN"
            | "PMKP"
            | "MANAGEMENT"
            | "KABID"
            | "DIREKTUR"
            | "DEWAN_PENGAWAS"
            | "PIC"
            | "VALIDATOR"
    ) {
        return Err(NativeAuthError::Forbidden);
    }
    Ok(NativeSession {
        user_id: Uuid::parse_str(&id).map_err(|_| NativeAuthError::Unavailable)?,
        role_code: role,
        primary_room_id: room,
        must_change_password: rotation,
    })
}
async fn new_token(tx: &mut Transaction<'_, Postgres>, user: Uuid) -> Result<String> {
    let token =
        sqlx::query_scalar::<_, String>("SELECT encode(extensions.gen_random_bytes(32),'hex')")
            .fetch_one(&mut **tx)
            .await?;
    if !token_valid(&token) {
        return Err(NativeAuthError::Unavailable);
    }
    sqlx::query("INSERT INTO aureka_auth.access_sessions(user_id,token_digest,expires_at)
        VALUES($1::text::uuid,sha256(convert_to($2,'UTF8')),now()+make_interval(secs=>$3::double precision))")
        .bind(user.to_string()).bind(&token).bind(f64::from(SESSION_SECONDS)).execute(&mut **tx).await?;
    Ok(token)
}

impl NativeAuth {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Per-username persistent throttle. Additional trusted edge/IP limits are
    /// required to bound account enumeration and password-hashing workload.
    /// Rate window is committed before attempting password verification.
    pub async fn login(&self, raw_username: &str, password: &str) -> Result<NativeLogin> {
        let username = username(raw_username)?;
        if !password_valid(password) {
            return Err(NativeAuthError::Unauthenticated);
        }
        let attempts=sqlx::query_scalar::<_,i32>("INSERT INTO aureka_auth.login_rate_windows AS w
            (key_digest,attempts) VALUES(sha256(convert_to($1,'UTF8')),1)
            ON CONFLICT(key_digest) DO UPDATE SET
            attempts=CASE WHEN w.window_started_at<=now()-interval '15 minutes' THEN 1 ELSE least(w.attempts+1,1000000) END,
            window_started_at=CASE WHEN w.window_started_at<=now()-interval '15 minutes' THEN now() ELSE w.window_started_at END
            RETURNING attempts").bind(&username).fetch_one(&self.pool).await?;
        if attempts > 8 {
            return Err(NativeAuthError::RateLimited);
        }
        let mut tx = self.pool.begin().await?;
        // pgcrypto documents bcrypt variant 2a. Other legacy hash variants
        // require a verified import/rehash adapter, not automatic prefix rewriting.
        let row = sqlx::query_as::<_, (String, String, Option<i64>, bool, bool)>(
            "SELECT u.id::text,r.code,p.primary_room_id,p.must_change_password,
             CASE WHEN u.password_hash ~ '^[$]2a[$](10|11|12|13|14)[$][./A-Za-z0-9]{53}
             FROM aureka_system.user_profiles p JOIN aureka_auth.auth_users u ON u.id=p.user_id
             JOIN aureka_system.app_roles r ON r.id=p.role_id
             WHERE lower(p.username)=$1 AND p.is_active AND p.deactivated_at IS NULL
             AND u.disabled_at IS NULL AND r.is_active FOR UPDATE OF u FOR SHARE OF p,r")
            .bind(&username).bind(password).fetch_optional(&mut *tx).await?;
        let Some((id,role,room,rotation,true))=row else {
            // Dummy computation for missing/unsupported identities to reduce timing leakage.
            // Known wrong credentials may incur additional work; timing parity is pending.
            sqlx::query_scalar::<_,bool>("SELECT length(extensions.crypt($1,'$2a$12$abcdefghijklmnopqrstuu'))=0")
                .bind(password).fetch_one(&mut *tx).await?;
            return Err(NativeAuthError::Unauthenticated);
        };
        let session=parse_session(id,role,room,rotation)?;
        let token=new_token(&mut tx,session.user_id).await?;
        tx.commit().await?;
        Ok(NativeLogin{access_token:token,session,expires_in:SESSION_SECONDS})
    }

    pub async fn session(&self,token:&str)->Result<NativeSession> {
        if !token_valid(token) {return Err(NativeAuthError::Unauthenticated);}
        let (id,role,room,rotation)=sqlx::query_as::<_,(String,String,Option<i64>,bool)>(
            "SELECT u.id::text,r.code,p.primary_room_id,p.must_change_password
            FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id
            JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
            WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now() AND s.created_at<=now()
            AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND r.is_active")
            .bind(token).fetch_optional(&self.pool).await?.ok_or(NativeAuthError::Unauthenticated)?;
        parse_session(id,role,room,rotation)
    }

    pub async fn logout(&self,token:&str)->Result<()> {
        if !token_valid(token){return Err(NativeAuthError::Unauthenticated);}
        sqlx::query("UPDATE aureka_auth.access_sessions SET revoked_at=now()
            WHERE token_digest=sha256(convert_to($1,'UTF8')) AND revoked_at IS NULL")
            .bind(token).execute(&self.pool).await?;
        Ok(())
    }

    /// Rotation requires current password and valid session. All existing access
    /// and refresh sessions are revoked in the same transaction.
    pub async fn change_password(&self,token:&str,current:&str,new:&str)->Result<()> {
        if !token_valid(token)||!password_valid(current)||!password_valid(new)||new.chars().count()<12||new==current {
            return Err(NativeAuthError::Invalid);
        }
        let attempts=sqlx::query_scalar::<_,i32>("INSERT INTO aureka_auth.login_rate_windows AS w
            (key_digest,attempts) SELECT sha256(convert_to('password-change:'||s.user_id::text,'UTF8')),1
            FROM aureka_auth.access_sessions s
            WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now()
            ON CONFLICT(key_digest) DO UPDATE SET
            attempts=CASE WHEN w.window_started_at<=now()-interval '15 minutes' THEN 1 ELSE least(w.attempts+1,1000000) END,
            window_started_at=CASE WHEN w.window_started_at<=now()-interval '15 minutes' THEN now() ELSE w.window_started_at END
            RETURNING attempts").bind(token).fetch_optional(&self.pool).await?.ok_or(NativeAuthError::Unauthenticated)?;
        if attempts>8 {return Err(NativeAuthError::RateLimited);}
        let mut tx=self.pool.begin().await?;
        let user=sqlx::query_scalar::<_,String>("SELECT u.id::text
            FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id
            JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
            WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now()
            AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND r.is_active
            AND CASE WHEN u.password_hash ~ '^[$]2a[$](10|11|12|13|14)[$][./A-Za-z0-9]{53}$'
                THEN extensions.crypt($2,u.password_hash)=u.password_hash ELSE false END
            FOR UPDATE OF u,p,s FOR SHARE OF r").bind(token).bind(current)
            .fetch_optional(&mut *tx).await?.ok_or(NativeAuthError::Unauthenticated)?;
        sqlx::query("UPDATE aureka_auth.auth_users SET password_hash=extensions.crypt($2,extensions.gen_salt('bf',12)),
            updated_at=now() WHERE id=$1::text::uuid").bind(&user).bind(new).execute(&mut *tx).await?;
        sqlx::query("UPDATE aureka_system.user_profiles SET must_change_password=false,must_change_password_at=NULL,updated_at=now()
            WHERE user_id=$1::text::uuid").bind(&user).execute(&mut *tx).await?;
        sqlx::query("UPDATE aureka_auth.access_sessions SET revoked_at=now() WHERE user_id=$1::text::uuid AND revoked_at IS NULL")
            .bind(&user).execute(&mut *tx).await?;
        sqlx::query("UPDATE aureka_auth.sessions SET revoked_at=now() WHERE user_id=$1::text::uuid AND revoked_at IS NULL")
            .bind(&user).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }
}

#[derive(Serialize)]
pub struct AccountInfo {
    pub username: Option<String>,
    pub email: Option<String>,
}
#[derive(Serialize)]
pub struct ProfileInfo {
    pub user_id: Uuid,
    pub full_name: String,
    pub email: Option<String>,
    pub primary_room_id: Option<i64>,
    pub role_id: Uuid,
    pub is_active: bool,
    pub role_code: String,
    pub role_name: String,
    pub role_description: Option<String>,
    pub username: Option<String>,
    pub must_change_password: bool,
}
impl NativeAuth {
    /// Native replacement of aureka_get_my_account. No arbitrary user lookup.
    pub async fn get_my_account(&self,token:&str)->Result<AccountInfo> {
        if !token_valid(token) {return Err(NativeAuthError::Unauthenticated);}
        let (username,email)=sqlx::query_as::<_,(Option<String>,Option<String>)>(
            "SELECT p.username,coalesce(u.email,p.email)
             FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id
             JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
             WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now()
             AND s.created_at<=now() AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND r.is_active")
            .bind(token).fetch_optional(&self.pool).await?.ok_or(NativeAuthError::Unauthenticated)?;
        Ok(AccountInfo{username,email})
    }

    /// Native replacement of aureka_get_my_profile. Password rotation is visible
    /// to the caller but cannot grant access to quality or sensitive operations.
    pub async fn get_my_profile(&self,token:&str)->Result<ProfileInfo> {
        if !token_valid(token) {return Err(NativeAuthError::Unauthenticated);}
        let r=sqlx::query_as::<_,(String,String,Option<String>,Option<i64>,String,bool,String,String,Option<String>,Option<String>,bool)>(
            "SELECT p.user_id::text,p.full_name,p.email,p.primary_room_id,p.role_id::text,p.is_active,
             r.code,r.name,r.description,p.username,p.must_change_password
             FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id
             JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
             WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now()
             AND s.created_at<=now() AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND r.is_active")
            .bind(token).fetch_optional(&self.pool).await?.ok_or(NativeAuthError::Unauthenticated)?;
        let session=parse_session(r.0,r.6,r.3,r.10)?;
        Ok(ProfileInfo{user_id:session.user_id,full_name:r.1,email:r.2,primary_room_id:session.primary_room_id,
            role_id:Uuid::parse_str(&r.4).map_err(|_|NativeAuthError::Unavailable)?,is_active:r.5,
            role_code:session.role_code,role_name:r.7,role_description:r.8,username:r.9,must_change_password:r.10})
    }

    /// Native replacement of quality_read_room_ids, restricted to active rooms.
    /// This read is informational; authorization must be repeated inside writes.
    pub async fn quality_read_room_ids(&self,token:&str)->Result<Vec<i64>> {
        if !token_valid(token) {return Err(NativeAuthError::Unauthenticated);}
        Ok(sqlx::query_scalar::<_,i64>(
            "WITH caller AS (
               SELECT p.user_id,p.primary_room_id,r.code FROM aureka_auth.access_sessions s
               JOIN aureka_auth.auth_users u ON u.id=s.user_id JOIN aureka_system.user_profiles p ON p.user_id=u.id
               JOIN aureka_system.app_roles r ON r.id=p.role_id
               WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now()
               AND s.created_at<=now() AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL
               AND NOT p.must_change_password AND r.is_active
             )
             SELECT m.id FROM public.master_rooms m CROSS JOIN caller c WHERE m.is_active
             AND (c.code IN ('ADMIN','PMKP') OR c.primary_room_id=m.id OR EXISTS(
                 SELECT 1 FROM aureka_system.user_room_assignments a WHERE a.user_id=c.user_id
                 AND a.room_id=m.id AND a.is_active)) ORDER BY m.id")
            .bind(token).fetch_all(&self.pool).await?)
    }

    /// Native replacement of aureka_has_permission. Explicit grant only; no
    /// implicit ADMIN override. This is not resource-level authorization.
    pub async fn has_permission(&self,token:&str,permission:&str)->Result<bool> {
        if !token_valid(token) {return Err(NativeAuthError::Unauthenticated);}
        if permission.is_empty() || permission.len()>160 || !permission.bytes().all(|b|
            b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b)) {
            return Err(NativeAuthError::Invalid);
        }
        Ok(sqlx::query_scalar::<_,bool>("SELECT EXISTS(
            SELECT 1 FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id
            JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
            JOIN aureka_governance.role_permissions rp ON rp.role_code=r.code
            JOIN aureka_governance.permissions gp ON gp.code=rp.permission
            WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now()
            AND s.created_at<=now() AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL
            AND NOT p.must_change_password AND r.is_active AND rp.permission=$2 AND rp.granted)")
            .bind(token).bind(permission).fetch_one(&self.pool).await?)
    }
}

                  THEN extensions.crypt($2,u.password_hash)=u.password_hash ELSE false END
             FROM aureka_system.user_profiles p JOIN aureka_auth.auth_users u ON u.id=p.user_id
             JOIN aureka_system.app_roles r ON r.id=p.role_id
             WHERE lower(p.username)=$1 AND p.is_active AND p.deactivated_at IS NULL
             AND u.disabled_at IS NULL AND r.is_active FOR UPDATE OF u FOR SHARE OF p,r")
            .bind(&username).bind(password).fetch_optional(&mut *tx).await?;
        let Some((id,role,room,rotation,true))=row else {
            // Dummy computation for missing/unsupported identities to reduce timing leakage.
            // Known wrong credentials may incur additional work; timing parity is pending.
            sqlx::query_scalar::<_,bool>("SELECT length(extensions.crypt($1,'$2a$12$abcdefghijklmnopqrstuu'))=0")
                .bind(password).fetch_one(&mut *tx).await?;
            return Err(NativeAuthError::Unauthenticated);
        };
        let session=parse_session(id,role,room,rotation)?;
        let token=new_token(&mut tx,session.user_id).await?;
        tx.commit().await?;
        Ok(NativeLogin{access_token:token,session,expires_in:SESSION_SECONDS})
    }

    pub async fn session(&self,token:&str)->Result<NativeSession> {
        if !token_valid(token) {return Err(NativeAuthError::Unauthenticated);}
        let (id,role,room,rotation)=sqlx::query_as::<_,(String,String,Option<i64>,bool)>(
            "SELECT u.id::text,r.code,p.primary_room_id,p.must_change_password
            FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id
            JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
            WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now() AND s.created_at<=now()
            AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND r.is_active")
            .bind(token).fetch_optional(&self.pool).await?.ok_or(NativeAuthError::Unauthenticated)?;
        parse_session(id,role,room,rotation)
    }

    pub async fn logout(&self,token:&str)->Result<()> {
        if !token_valid(token){return Err(NativeAuthError::Unauthenticated);}
        sqlx::query("UPDATE aureka_auth.access_sessions SET revoked_at=now()
            WHERE token_digest=sha256(convert_to($1,'UTF8')) AND revoked_at IS NULL")
            .bind(token).execute(&self.pool).await?;
        Ok(())
    }

    /// Rotation requires current password and valid session. All existing access
    /// and refresh sessions are revoked in the same transaction.
    pub async fn change_password(&self,token:&str,current:&str,new:&str)->Result<()> {
        if !token_valid(token)||!password_valid(current)||!password_valid(new)||new.chars().count()<12||new==current {
            return Err(NativeAuthError::Invalid);
        }
        let attempts=sqlx::query_scalar::<_,i32>("INSERT INTO aureka_auth.login_rate_windows AS w
            (key_digest,attempts) SELECT sha256(convert_to('password-change:'||s.user_id::text,'UTF8')),1
            FROM aureka_auth.access_sessions s
            WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now()
            ON CONFLICT(key_digest) DO UPDATE SET
            attempts=CASE WHEN w.window_started_at<=now()-interval '15 minutes' THEN 1 ELSE least(w.attempts+1,1000000) END,
            window_started_at=CASE WHEN w.window_started_at<=now()-interval '15 minutes' THEN now() ELSE w.window_started_at END
            RETURNING attempts").bind(token).fetch_optional(&self.pool).await?.ok_or(NativeAuthError::Unauthenticated)?;
        if attempts>8 {return Err(NativeAuthError::RateLimited);}
        let mut tx=self.pool.begin().await?;
        let user=sqlx::query_scalar::<_,String>("SELECT u.id::text
            FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id
            JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
            WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now()
            AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND r.is_active
            AND CASE WHEN u.password_hash ~ '^[$]2a[$](10|11|12|13|14)[$][./A-Za-z0-9]{53}$'
                THEN extensions.crypt($2,u.password_hash)=u.password_hash ELSE false END
            FOR UPDATE OF u,p,s FOR SHARE OF r").bind(token).bind(current)
            .fetch_optional(&mut *tx).await?.ok_or(NativeAuthError::Unauthenticated)?;
        sqlx::query("UPDATE aureka_auth.auth_users SET password_hash=extensions.crypt($2,extensions.gen_salt('bf',12)),
            updated_at=now() WHERE id=$1::text::uuid").bind(&user).bind(new).execute(&mut *tx).await?;
        sqlx::query("UPDATE aureka_system.user_profiles SET must_change_password=false,must_change_password_at=NULL,updated_at=now()
            WHERE user_id=$1::text::uuid").bind(&user).execute(&mut *tx).await?;
        sqlx::query("UPDATE aureka_auth.access_sessions SET revoked_at=now() WHERE user_id=$1::text::uuid AND revoked_at IS NULL")
            .bind(&user).execute(&mut *tx).await?;
        sqlx::query("UPDATE aureka_auth.sessions SET revoked_at=now() WHERE user_id=$1::text::uuid AND revoked_at IS NULL")
            .bind(&user).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }
}

#[derive(Serialize)]
pub struct AccountInfo {
    pub username: Option<String>,
    pub email: Option<String>,
}
#[derive(Serialize)]
pub struct ProfileInfo {
    pub user_id: Uuid,
    pub full_name: String,
    pub email: Option<String>,
    pub primary_room_id: Option<i64>,
    pub role_id: Uuid,
    pub is_active: bool,
    pub role_code: String,
    pub role_name: String,
    pub role_description: Option<String>,
    pub username: Option<String>,
    pub must_change_password: bool,
}
impl NativeAuth {
    /// Native replacement of aureka_get_my_account. No arbitrary user lookup.
    pub async fn get_my_account(&self,token:&str)->Result<AccountInfo> {
        if !token_valid(token) {return Err(NativeAuthError::Unauthenticated);}
        let (username,email)=sqlx::query_as::<_,(Option<String>,Option<String>)>(
            "SELECT p.username,coalesce(u.email,p.email)
             FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id
             JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
             WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now()
             AND s.created_at<=now() AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND r.is_active")
            .bind(token).fetch_optional(&self.pool).await?.ok_or(NativeAuthError::Unauthenticated)?;
        Ok(AccountInfo{username,email})
    }

    /// Native replacement of aureka_get_my_profile. Password rotation is visible
    /// to the caller but cannot grant access to quality or sensitive operations.
    pub async fn get_my_profile(&self,token:&str)->Result<ProfileInfo> {
        if !token_valid(token) {return Err(NativeAuthError::Unauthenticated);}
        let r=sqlx::query_as::<_,(String,String,Option<String>,Option<i64>,String,bool,String,String,Option<String>,Option<String>,bool)>(
            "SELECT p.user_id::text,p.full_name,p.email,p.primary_room_id,p.role_id::text,p.is_active,
             r.code,r.name,r.description,p.username,p.must_change_password
             FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id
             JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
             WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now()
             AND s.created_at<=now() AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND r.is_active")
            .bind(token).fetch_optional(&self.pool).await?.ok_or(NativeAuthError::Unauthenticated)?;
        let session=parse_session(r.0,r.6,r.3,r.10)?;
        Ok(ProfileInfo{user_id:session.user_id,full_name:r.1,email:r.2,primary_room_id:session.primary_room_id,
            role_id:Uuid::parse_str(&r.4).map_err(|_|NativeAuthError::Unavailable)?,is_active:r.5,
            role_code:session.role_code,role_name:r.7,role_description:r.8,username:r.9,must_change_password:r.10})
    }

    /// Native replacement of quality_read_room_ids, restricted to active rooms.
    /// This read is informational; authorization must be repeated inside writes.
    pub async fn quality_read_room_ids(&self,token:&str)->Result<Vec<i64>> {
        if !token_valid(token) {return Err(NativeAuthError::Unauthenticated);}
        Ok(sqlx::query_scalar::<_,i64>(
            "WITH caller AS (
               SELECT p.user_id,p.primary_room_id,r.code FROM aureka_auth.access_sessions s
               JOIN aureka_auth.auth_users u ON u.id=s.user_id JOIN aureka_system.user_profiles p ON p.user_id=u.id
               JOIN aureka_system.app_roles r ON r.id=p.role_id
               WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now()
               AND s.created_at<=now() AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL
               AND NOT p.must_change_password AND r.is_active
             )
             SELECT m.id FROM public.master_rooms m CROSS JOIN caller c WHERE m.is_active
             AND (c.code IN ('ADMIN','PMKP') OR c.primary_room_id=m.id OR EXISTS(
                 SELECT 1 FROM aureka_system.user_room_assignments a WHERE a.user_id=c.user_id
                 AND a.room_id=m.id AND a.is_active)) ORDER BY m.id")
            .bind(token).fetch_all(&self.pool).await?)
    }

    /// Native replacement of aureka_has_permission. Explicit grant only; no
    /// implicit ADMIN override. This is not resource-level authorization.
    pub async fn has_permission(&self,token:&str,permission:&str)->Result<bool> {
        if !token_valid(token) {return Err(NativeAuthError::Unauthenticated);}
        if permission.is_empty() || permission.len()>160 || !permission.bytes().all(|b|
            b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b)) {
            return Err(NativeAuthError::Invalid);
        }
        Ok(sqlx::query_scalar::<_,bool>("SELECT EXISTS(
            SELECT 1 FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id
            JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
            JOIN aureka_governance.role_permissions rp ON rp.role_code=r.code
            JOIN aureka_governance.permissions gp ON gp.code=rp.permission
            WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now()
            AND s.created_at<=now() AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL
            AND NOT p.must_change_password AND r.is_active AND rp.permission=$2 AND rp.granted)")
            .bind(token).bind(permission).fetch_one(&self.pool).await?)
    }
}
