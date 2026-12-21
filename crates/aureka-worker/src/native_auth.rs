//! Native Cloudflare Worker username authentication over a dedicated Neon
//! Hyperdrive binding. No Supabase HTTP or JWT dependency. Not enabled by default.
use aureka_engine::native_session::SESSION_SECONDS;
pub use aureka_engine::native_session::{Login, Session, valid_token};
use serde::Deserialize;
use tokio_postgres::{Client, types::Type};

#[derive(Debug)]
pub enum AuthError {
    Invalid,
    Denied,
    Limited,
    Unavailable,
}
type Result<T> = std::result::Result<T, AuthError>;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}
fn username(raw: &str) -> Result<String> {
    let s = raw.trim().to_ascii_lowercase();
    if !(3..=30).contains(&s.len())
        || !s.as_bytes()[0].is_ascii_alphanumeric()
        || !s
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    {
        return Err(AuthError::Invalid);
    }
    Ok(s)
}
fn decode(row: &tokio_postgres::Row) -> Result<Session> {
    let role: String = row.try_get(1).map_err(|_| AuthError::Unavailable)?;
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
        return Err(AuthError::Denied);
    }
    Ok(Session {
        user_id: row.try_get(0).map_err(|_| AuthError::Unavailable)?,
        role_code: role,
        primary_room_id: row.try_get(2).map_err(|_| AuthError::Unavailable)?,
        must_change_password: row.try_get(3).map_err(|_| AuthError::Unavailable)?,
    })
}
/// Fail closed if the deployment accidentally uses an owner, superuser,
/// BYPASSRLS role, or a database not configured with forced RLS.
async fn verify_role(client: &Client) -> Result<()> {
    let row=client.query_one("SELECT current_user='aureka_native_auth_runtime' AND NOT r.rolsuper AND NOT r.rolbypassrls AND NOT r.rolcreaterole AND NOT r.rolcreatedb AND NOT r.rolreplication
        AND (SELECT count(*)=7 AND bool_and(c.relrowsecurity AND c.relforcerowsecurity AND NOT pg_has_role(current_user,c.relowner,'MEMBER'))
        FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE (n.nspname,c.relname) IN
        (('aureka_auth','auth_users'),('aureka_auth','access_sessions'),('aureka_auth','login_rate_windows'),('aureka_auth','sessions'),('aureka_auth','native_security_events'),('aureka_system','user_profiles'),('aureka_system','app_roles')))
        FROM pg_roles r WHERE r.rolname=current_user",&[]).await.map_err(|_|AuthError::Unavailable)?;
    if row.try_get::<_, bool>(0).ok() != Some(true) {
        return Err(AuthError::Unavailable);
    }
    Ok(())
}
pub async fn login(client: &mut Client, p: Credentials) -> Result<Login> {
    let name = username(&p.username)?;
    if p.password.is_empty() || p.password.len() > 72 || p.password.contains('\0') {
        return Err(AuthError::Denied);
    }
    verify_role(client).await?;
    // A global bound in addition to username limit. Dedicated edge/IP
    // throttling remains required before enabling this route.
    let count=client.query_one("INSERT INTO aureka_auth.login_rate_windows AS w(key_digest,attempts)
        VALUES(sha256(convert_to('global:login','UTF8')),1) ON CONFLICT(key_digest) DO UPDATE SET
        attempts=CASE WHEN w.window_started_at<=now()-interval '1 minute' THEN 1 ELSE least(w.attempts+1,1000000) END,
        window_started_at=CASE WHEN w.window_started_at<=now()-interval '1 minute' THEN now() ELSE w.window_started_at END
        RETURNING attempts",&[]).await.map_err(|_|AuthError::Unavailable)?;
    if count
        .try_get::<_, i32>(0)
        .map_err(|_| AuthError::Unavailable)?
        > 120
    {
        return Err(AuthError::Limited);
    }
    let count=client.query_one("INSERT INTO aureka_auth.login_rate_windows AS w(key_digest,attempts)
        VALUES(sha256(convert_to($1,'UTF8')),1) ON CONFLICT(key_digest) DO UPDATE SET
        attempts=CASE WHEN w.window_started_at<=now()-interval '15 minutes' THEN 1 ELSE least(w.attempts+1,1000000) END,
        window_started_at=CASE WHEN w.window_started_at<=now()-interval '15 minutes' THEN now() ELSE w.window_started_at END RETURNING attempts",
        &[&name]).await.map_err(|_|AuthError::Unavailable)?;
    if count
        .try_get::<_, i32>(0)
        .map_err(|_| AuthError::Unavailable)?
        > 8
    {
        return Err(AuthError::Limited);
    }
    let tx = client
        .transaction()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    // Always evaluate one bcrypt operation, including unknown users.
    // Legacy hash compatibility and timing parity remain release gates.
    let row=tx.query_one("WITH candidate AS MATERIALIZED (
        SELECT u.id::text uid,r.code,p.primary_room_id,p.must_change_password,u.password_hash
        FROM aureka_system.user_profiles p JOIN aureka_auth.auth_users u ON u.id=p.user_id
        JOIN aureka_system.app_roles r ON r.id=p.role_id
        WHERE lower(p.username)=$1 AND p.is_active AND p.deactivated_at IS NULL AND u.disabled_at IS NULL AND r.is_active
        FOR UPDATE OF u FOR SHARE OF p,r)
        SELECT c.uid,c.code,c.primary_room_id,c.must_change_password,
        coalesce(c.password_hash ~ '^[$]2a[$](10|11|12|13|14)[$][./A-Za-z0-9]{53}$',false)
        AND extensions.crypt($2,CASE WHEN c.password_hash ~ '^[$]2a[$](10|11|12|13|14)[$][./A-Za-z0-9]{53}$' THEN c.password_hash ELSE '$2a$12$abcdefghijklmnopqrstuu' END)=c.password_hash
        FROM (SELECT 1) x LEFT JOIN candidate c ON true",&[&name,&p.password]).await.map_err(|_|AuthError::Unavailable)?;
    if row.try_get::<_, Option<bool>>(4).ok().flatten() != Some(true) {
        return Err(AuthError::Denied);
    }
    let session = decode(&row)?;
    let token: String = tx
        .query_one("SELECT encode(extensions.gen_random_bytes(32),'hex')", &[])
        .await
        .map_err(|_| AuthError::Unavailable)?
        .try_get(0)
        .map_err(|_| AuthError::Unavailable)?;
    if !valid_token(&token) {
        return Err(AuthError::Unavailable);
    }
    tx.execute(
        "INSERT INTO aureka_auth.access_sessions(user_id,token_digest,expires_at)
        VALUES($1::text::uuid,sha256(convert_to($2,'UTF8')),now()+interval '15 minutes')",
        &[&session.user_id, &token],
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(Login {
        access_token: token,
        session,
        expires_in: SESSION_SECONDS,
    })
}
pub async fn session(client: &Client, token: &str) -> Result<Session> {
    if !valid_token(token) {
        return Err(AuthError::Denied);
    }
    verify_role(client).await?;
    let row=client.query_opt("SELECT u.id::text,r.code,p.primary_room_id,p.must_change_password FROM aureka_auth.access_sessions s
        JOIN aureka_auth.auth_users u ON u.id=s.user_id JOIN aureka_system.user_profiles p ON p.user_id=u.id
        JOIN aureka_system.app_roles r ON r.id=p.role_id WHERE s.token_digest=sha256(convert_to($1,'UTF8'))
        AND s.revoked_at IS NULL AND s.created_at<=now() AND s.expires_at>now() AND u.disabled_at IS NULL
        AND p.is_active AND p.deactivated_at IS NULL AND r.is_active",&[&token]).await.map_err(|_|AuthError::Unavailable)?.ok_or(AuthError::Denied)?;
    decode(&row)
}
async fn verify_managed_role(client: &Client) -> Result<()> {
    const CHECK: &str = "SELECT current_user='aureka_managed_auth_runtime'
         AND NOT r.rolsuper AND NOT r.rolbypassrls AND NOT r.rolcreaterole
         AND NOT r.rolcreatedb AND NOT r.rolreplication
         AND (SELECT count(*)=5 AND bool_and(c.relrowsecurity AND c.relforcerowsecurity
              AND NOT pg_has_role(current_user,c.relowner,'MEMBER'))
              FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace
              WHERE (n.nspname,c.relname) IN
              (('aureka_auth','external_identity_links'),('aureka_auth','auth_users'),('aureka_auth','access_sessions'),
               ('aureka_system','user_profiles'),('aureka_system','app_roles')))
         FROM pg_roles r WHERE r.rolname=current_user";
    if !crate::static_check(client, CHECK).await {
        worker::console_error!("AUREKA managed auth unavailable at role_check");
        return Err(AuthError::Unavailable);
    }
    Ok(())
}

fn managed_error(stage: &str) -> AuthError {
    worker::console_error!("AUREKA managed session unavailable at {}", stage);
    AuthError::Unavailable
}

// Typed parameters keep values off the SQL text and avoid named statements
// across Hyperdrive round trips.
pub(crate) async fn managed_session(
    client: &mut Client,
    issuer: &str,
    subject: &str,
) -> Result<Session> {
    verify_managed_role(client).await?;
    let tx = client
        .transaction()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    tx.query_typed_one(
        "SELECT set_config('app.managed_issuer',$1,true),set_config('app.managed_subject',$2,true)",
        &[(&issuer, Type::TEXT), (&subject, Type::TEXT)],
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let row = tx
        .query_typed_opt(
            "SELECT u.id::text,r.code,p.primary_room_id,p.must_change_password
         FROM aureka_auth.external_identity_links m
         JOIN aureka_auth.auth_users u ON u.id=m.user_id
         JOIN aureka_system.user_profiles p ON p.user_id=u.id
         JOIN aureka_system.app_roles r ON r.id=p.role_id
         WHERE m.issuer=$1 AND m.subject=$2 AND m.disabled_at IS NULL
           AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND r.is_active",
            &[(&issuer, Type::TEXT), (&subject, Type::TEXT)],
        )
        .await
        .map_err(|_| AuthError::Unavailable)?
        .ok_or(AuthError::Denied)?;
    let session = decode(&row)?;
    if !session.valid() {
        return Err(AuthError::Denied);
    }
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(session)
}

pub(crate) async fn managed_login(
    client: &mut Client,
    issuer: &str,
    subject: &str,
    lifetime: u32,
) -> Result<Login> {
    if !(1..=300).contains(&lifetime) {
        return Err(AuthError::Denied);
    }
    let session = managed_session(client, issuer, subject).await?;
    if session.must_change_password {
        return Err(AuthError::Denied);
    }
    let tx = client
        .transaction()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    tx.query_typed_one(
        "SELECT set_config('app.managed_issuer',$1,true),set_config('app.managed_subject',$2,true)",
        &[(&issuer, Type::TEXT), (&subject, Type::TEXT)],
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let token: String = tx
        .query_typed_one("SELECT encode(extensions.gen_random_bytes(32),'hex')", &[])
        .await
        .map_err(|_| AuthError::Unavailable)?
        .try_get(0)
        .map_err(|_| AuthError::Unavailable)?;
    if !valid_token(&token) {
        return Err(AuthError::Unavailable);
    }
    let seconds = i32::try_from(lifetime).map_err(|_| AuthError::Denied)?;
    tx.execute_typed("INSERT INTO aureka_auth.access_sessions(user_id,token_digest,expires_at,provider_issuer,provider_subject)
        VALUES($1::text::uuid,sha256(convert_to($2,'UTF8')),statement_timestamp()+make_interval(secs=>$3::int),$4,$5)",
        &[(&session.user_id, Type::TEXT), (&token, Type::TEXT), (&seconds, Type::INT4), (&issuer, Type::TEXT), (&subject, Type::TEXT)]).await.map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(Login {
        access_token: token,
        session,
        expires_in: lifetime,
    })
}

pub(crate) async fn managed_active(client: &mut Client, token: &str) -> Result<Session> {
    if !valid_token(token) {
        return Err(AuthError::Denied);
    }
    verify_managed_role(client).await?;
    let tx = client
        .transaction()
        .await
        .map_err(|_| managed_error("begin"))?;
    tx.query_typed_one("SELECT set_config('app.current_access_digest',encode(sha256(convert_to($1,'UTF8')),'hex'),true)", &[(&token, Type::TEXT)])
        .await.map_err(|_| managed_error("digest"))?;
    let row = tx.query_typed_opt("SELECT user_id::text,provider_issuer,provider_subject FROM aureka_auth.access_sessions
        WHERE token_digest=sha256(convert_to($1,'UTF8')) AND provider_issuer IS NOT NULL AND revoked_at IS NULL
        AND created_at<=statement_timestamp() AND expires_at>statement_timestamp()", &[(&token, Type::TEXT)])
        .await.map_err(|_| managed_error("lookup"))?.ok_or(AuthError::Denied)?;
    let user: String = row.try_get(0).map_err(|_| AuthError::Unavailable)?;
    let issuer: String = row.try_get(1).map_err(|_| AuthError::Unavailable)?;
    let subject: String = row.try_get(2).map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    let session = managed_session(client, &issuer, &subject).await?;
    if session.user_id != user || session.must_change_password {
        return Err(AuthError::Denied);
    }
    Ok(session)
}

pub(crate) async fn managed_logout(client: &mut Client, token: &str) -> Result<()> {
    if !valid_token(token) {
        return Err(AuthError::Denied);
    }
    verify_managed_role(client).await?;
    let tx = client
        .transaction()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    tx.query_typed_one("SELECT set_config('app.current_access_digest',encode(sha256(convert_to($1,'UTF8')),'hex'),true)", &[(&token, Type::TEXT)])
        .await.map_err(|_| AuthError::Unavailable)?;
    tx.execute_typed("UPDATE aureka_auth.access_sessions SET revoked_at=statement_timestamp()
        WHERE token_digest=sha256(convert_to($1,'UTF8')) AND provider_issuer IS NOT NULL AND revoked_at IS NULL", &[(&token, Type::TEXT)])
        .await.map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(())
}

pub async fn logout(client: &Client, token: &str) -> Result<()> {
    if !valid_token(token) {
        return Err(AuthError::Denied);
    }
    verify_role(client).await?;
    client.execute("UPDATE aureka_auth.access_sessions SET revoked_at=now() WHERE token_digest=sha256(convert_to($1,'UTF8')) AND revoked_at IS NULL",&[&token]).await.map_err(|_|AuthError::Unavailable)?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResetPassword {
    pub user_id: String,
    pub new_password: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangePassword {
    pub current_password: String,
    pub new_password: String,
}
fn uuid_ok(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
fn strong(s: &str) -> bool {
    (12..=72).contains(&s.len()) && !s.contains('\0')
}
async fn revoke(tx: &tokio_postgres::Transaction<'_>, user: &str) -> Result<()> {
    for sql in [
        "UPDATE aureka_auth.access_sessions SET revoked_at=now() WHERE user_id=$1::text::uuid AND revoked_at IS NULL",
        "UPDATE aureka_auth.sessions SET revoked_at=now() WHERE user_id=$1::text::uuid AND revoked_at IS NULL",
    ] {
        tx.execute(sql, &[&user])
            .await
            .map_err(|_| AuthError::Unavailable)?;
    }
    Ok(())
}
async fn locked_session(tx: &tokio_postgres::Transaction<'_>, token: &str) -> Result<Session> {
    if !valid_token(token) {
        return Err(AuthError::Denied);
    }
    let row=tx.query_opt("SELECT u.id::text,r.code,p.primary_room_id,p.must_change_password,s.id::text FROM aureka_auth.access_sessions s
        JOIN aureka_auth.auth_users u ON u.id=s.user_id JOIN aureka_system.user_profiles p ON p.user_id=u.id
        JOIN aureka_system.app_roles r ON r.id=p.role_id WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL
        AND s.created_at<=now() AND s.expires_at>now() AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND r.is_active
        FOR UPDATE OF u,p FOR SHARE OF s,r",&[&token]).await.map_err(|_|AuthError::Unavailable)?.ok_or(AuthError::Denied)?;
    let decoded = decode(&row)?;
    let sid: String = row.try_get(4).map_err(|_| AuthError::Unavailable)?;
    tx.query_one(
        "SELECT set_config('app.current_user_id',$1,true),set_config('app.current_session_id',$2,true)",
        &[&decoded.user_id, &sid],
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    Ok(decoded)
}
pub async fn reset_password(client: &mut Client, token: &str, p: ResetPassword) -> Result<String> {
    if !uuid_ok(&p.user_id) || !strong(&p.new_password) {
        return Err(AuthError::Invalid);
    }
    verify_role(client).await?;
    let actor = session(client, token).await?;
    if actor.role_code != "ADMIN"
        || actor.must_change_password
        || actor.user_id.eq_ignore_ascii_case(&p.user_id)
    {
        return Err(AuthError::Denied);
    }
    // Quota commits independently of a failing reset.
    let count=client.query_one("INSERT INTO aureka_auth.login_rate_windows AS w(key_digest,attempts)
        VALUES(sha256(convert_to('admin-reset:'||$1,'UTF8')),1) ON CONFLICT(key_digest) DO UPDATE SET
        attempts=CASE WHEN w.window_started_at<=now()-interval '10 minutes' THEN 1 ELSE least(w.attempts+1,1000000) END,
        window_started_at=CASE WHEN w.window_started_at<=now()-interval '10 minutes' THEN now() ELSE w.window_started_at END RETURNING attempts",
        &[&actor.user_id]).await.map_err(|_|AuthError::Unavailable)?;
    if count
        .try_get::<_, i32>(0)
        .map_err(|_| AuthError::Unavailable)?
        > 10
    {
        return Err(AuthError::Limited);
    }
    let tx = client
        .transaction()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended('aureka.admin.identity',0))",
        &[],
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let actual = locked_session(&tx, token).await?;
    if actual.user_id != actor.user_id || actual.role_code != "ADMIN" || actual.must_change_password
    {
        return Err(AuthError::Denied);
    }
    let row=tx.query_opt("SELECT p.username FROM aureka_system.user_profiles p JOIN aureka_auth.auth_users u ON u.id=p.user_id
        WHERE p.user_id=$1::text::uuid AND p.is_active AND p.deactivated_at IS NULL AND u.disabled_at IS NULL FOR UPDATE OF p,u",
        &[&p.user_id]).await.map_err(|_|AuthError::Unavailable)?.ok_or(AuthError::Denied)?;
    let name: Option<String> = row.try_get(0).map_err(|_| AuthError::Unavailable)?;
    if tx.execute("UPDATE aureka_auth.auth_users SET password_hash=extensions.crypt($2,extensions.gen_salt('bf',12)),updated_at=now()
        WHERE id=$1::text::uuid",&[&p.user_id,&p.new_password]).await.map_err(|_|AuthError::Unavailable)?!=1{return Err(AuthError::Unavailable);}
    if tx.execute("UPDATE aureka_system.user_profiles SET must_change_password=true,must_change_password_at=now(),updated_at=now()
        WHERE user_id=$1::text::uuid",&[&p.user_id]).await.map_err(|_|AuthError::Unavailable)?!=1{return Err(AuthError::Unavailable);}
    revoke(&tx, &p.user_id).await?;
    // Dedicated security audit contains no passwords, hashes or token values.
    tx.execute("INSERT INTO aureka_auth.native_security_events(actor_id,target_id,event_kind) VALUES($1::text::uuid,$2::text::uuid,'admin_password_reset')",
        &[&actor.user_id,&p.user_id]).await.map_err(|_|AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(name.unwrap_or_default())
}
pub async fn change_password(client: &mut Client, token: &str, p: ChangePassword) -> Result<()> {
    if !strong(&p.new_password)
        || p.current_password.is_empty()
        || p.current_password.len() > 72
        || p.current_password.contains('\0')
        || p.current_password == p.new_password
    {
        return Err(AuthError::Invalid);
    }
    verify_role(client).await?;
    let actor = session(client, token).await?;
    let count=client.query_one("INSERT INTO aureka_auth.login_rate_windows AS w(key_digest,attempts)
        VALUES(sha256(convert_to('password-change:'||$1,'UTF8')),1) ON CONFLICT(key_digest) DO UPDATE SET
        attempts=CASE WHEN w.window_started_at<=now()-interval '10 minutes' THEN 1 ELSE least(w.attempts+1,1000000) END,
        window_started_at=CASE WHEN w.window_started_at<=now()-interval '10 minutes' THEN now() ELSE w.window_started_at END RETURNING attempts",
        &[&actor.user_id]).await.map_err(|_|AuthError::Unavailable)?;
    if count
        .try_get::<_, i32>(0)
        .map_err(|_| AuthError::Unavailable)?
        > 5
    {
        return Err(AuthError::Limited);
    }
    let tx = client
        .transaction()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let actual = locked_session(&tx, token).await?;
    if actual.user_id != actor.user_id {
        return Err(AuthError::Denied);
    }
    let row=tx.query_one("SELECT CASE WHEN password_hash ~ '^[$]2a[$](10|11|12|13|14)[$][./A-Za-z0-9]{53}$'
        THEN extensions.crypt($2,password_hash)=password_hash ELSE false END FROM aureka_auth.auth_users WHERE id=$1::text::uuid",
        &[&actor.user_id,&p.current_password]).await.map_err(|_|AuthError::Unavailable)?;
    if row.try_get::<_, bool>(0).ok() != Some(true) {
        return Err(AuthError::Denied);
    }
    if tx.execute("UPDATE aureka_auth.auth_users SET password_hash=extensions.crypt($2,extensions.gen_salt('bf',12)),updated_at=now() WHERE id=$1::text::uuid",
        &[&actor.user_id,&p.new_password]).await.map_err(|_|AuthError::Unavailable)?!=1{return Err(AuthError::Unavailable);}
    tx.execute("UPDATE aureka_system.user_profiles SET must_change_password=false,must_change_password_at=NULL,updated_at=now() WHERE user_id=$1::text::uuid",&[&actor.user_id]).await.map_err(|_|AuthError::Unavailable)?;
    revoke(&tx, &actor.user_id).await?;
    tx.execute("INSERT INTO aureka_auth.native_security_events(actor_id,target_id,event_kind) VALUES($1::text::uuid,$1::text::uuid,'password_change')",&[&actor.user_id]).await.map_err(|_|AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(())
}
