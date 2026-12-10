//! Native Cloudflare Worker username authentication over a dedicated Neon
//! Hyperdrive binding. No Supabase HTTP or JWT dependency. Not enabled by default.
use serde::{Deserialize,Serialize};
use tokio_postgres::Client;

#[derive(Debug)]
pub enum AuthError { Invalid, Denied, Limited, Unavailable }
type Result<T>=std::result::Result<T,AuthError>;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credentials {pub username:String,pub password:String}
#[derive(Serialize)]
pub struct Session {pub user_id:String,pub role_code:String,pub primary_room_id:Option<i64>,pub must_change_password:bool}
#[derive(Serialize)]
pub struct Login {pub access_token:String,pub session:Session,pub expires_in:u32}
fn username(raw:&str)->Result<String>{
    let s=raw.trim().to_ascii_lowercase();
    if !(3..=30).contains(&s.len())||!s.as_bytes()[0].is_ascii_alphanumeric()||!s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b"._-".contains(&b)){return Err(AuthError::Invalid);}
    Ok(s)
}
pub fn valid_token(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
fn decode(row:&tokio_postgres::Row)->Result<Session>{
    let role:String=row.try_get(1).map_err(|_|AuthError::Unavailable)?;
    if !matches!(role.as_str(),"ADMIN"|"PMKP"|"MANAGEMENT"|"KABID"|"DIREKTUR"|"DEWAN_PENGAWAS"|"PIC"|"VALIDATOR"){return Err(AuthError::Denied);}
    Ok(Session{user_id:row.try_get(0).map_err(|_|AuthError::Unavailable)?,role_code:role,primary_room_id:row.try_get(2).map_err(|_|AuthError::Unavailable)?,must_change_password:row.try_get(3).map_err(|_|AuthError::Unavailable)?})
}
/// Fail closed if the deployment accidentally uses an owner, superuser,
/// BYPASSRLS role, or a database not configured with forced RLS.
async fn verify_role(client:&Client)->Result<()>{
    let row=client.query_one("SELECT current_user='aureka_native_auth_runtime' AND NOT r.rolsuper AND NOT r.rolbypassrls
        AND (SELECT count(*)=5 AND bool_and(c.relrowsecurity AND c.relforcerowsecurity AND NOT pg_has_role(current_user,c.relowner,'MEMBER'))
        FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE (n.nspname,c.relname) IN
        (('aureka_auth','auth_users'),('aureka_auth','access_sessions'),('aureka_auth','login_rate_windows'),('aureka_system','user_profiles'),('aureka_system','app_roles')))
        FROM pg_roles r WHERE r.rolname=current_user",&[]).await.map_err(|_|AuthError::Unavailable)?;
    if row.try_get::<_,bool>(0).ok()!=Some(true){return Err(AuthError::Unavailable);}Ok(())
}
pub async fn login(client:&mut Client,p:Credentials)->Result<Login>{
    let name=username(&p.username)?;
    if p.password.is_empty()||p.password.len()>72||p.password.contains('\0'){return Err(AuthError::Denied);}
    verify_role(client).await?;
    // A global bound in addition to username limit. Dedicated edge/IP
    // throttling remains required before enabling this route.
    let count=client.query_one("INSERT INTO aureka_auth.login_rate_windows AS w(key_digest,attempts)
        VALUES(sha256(convert_to('global:login','UTF8')),1) ON CONFLICT(key_digest) DO UPDATE SET
        attempts=CASE WHEN w.window_started_at<=now()-interval '1 minute' THEN 1 ELSE least(w.attempts+1,1000000) END,
        window_started_at=CASE WHEN w.window_started_at<=now()-interval '1 minute' THEN now() ELSE w.window_started_at END
        RETURNING attempts",&[]).await.map_err(|_|AuthError::Unavailable)?;
    if count.try_get::<_,i32>(0).map_err(|_|AuthError::Unavailable)?>120{return Err(AuthError::Limited);}
    let count=client.query_one("INSERT INTO aureka_auth.login_rate_windows AS w(key_digest,attempts)
        VALUES(sha256(convert_to($1,'UTF8')),1) ON CONFLICT(key_digest) DO UPDATE SET
        attempts=CASE WHEN w.window_started_at<=now()-interval '15 minutes' THEN 1 ELSE least(w.attempts+1,1000000) END,
        window_started_at=CASE WHEN w.window_started_at<=now()-interval '15 minutes' THEN now() ELSE w.window_started_at END RETURNING attempts",
        &[&name]).await.map_err(|_|AuthError::Unavailable)?;
    if count.try_get::<_,i32>(0).map_err(|_|AuthError::Unavailable)?>8{return Err(AuthError::Limited);}
    let tx=client.transaction().await.map_err(|_|AuthError::Unavailable)?;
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
    if row.try_get::<_,Option<bool>>(4).ok().flatten()!=Some(true){return Err(AuthError::Denied);}
    let session=decode(&row)?;
    let token:String=tx.query_one("SELECT encode(extensions.gen_random_bytes(32),'hex')",&[]).await.map_err(|_|AuthError::Unavailable)?.try_get(0).map_err(|_|AuthError::Unavailable)?;
    if !valid_token(&token){return Err(AuthError::Unavailable);}
    tx.execute("INSERT INTO aureka_auth.access_sessions(user_id,token_digest,expires_at)
        VALUES($1::text::uuid,sha256(convert_to($2,'UTF8')),now()+interval '15 minutes')",&[&session.user_id,&token]).await.map_err(|_|AuthError::Unavailable)?;
    tx.commit().await.map_err(|_|AuthError::Unavailable)?;
    Ok(Login{access_token:token,session,expires_in:900})
}
pub async fn session(client:&Client,token:&str)->Result<Session>{
    if !valid_token(token){return Err(AuthError::Denied);}
    verify_role(client).await?;
    let row=client.query_opt("SELECT u.id::text,r.code,p.primary_room_id,p.must_change_password FROM aureka_auth.access_sessions s
        JOIN aureka_auth.auth_users u ON u.id=s.user_id JOIN aureka_system.user_profiles p ON p.user_id=u.id
        JOIN aureka_system.app_roles r ON r.id=p.role_id WHERE s.token_digest=sha256(convert_to($1,'UTF8'))
        AND s.revoked_at IS NULL AND s.created_at<=now() AND s.expires_at>now() AND u.disabled_at IS NULL
        AND p.is_active AND p.deactivated_at IS NULL AND r.is_active",&[&token]).await.map_err(|_|AuthError::Unavailable)?.ok_or(AuthError::Denied)?;
    decode(&row)
}
pub async fn logout(client:&Client,token:&str)->Result<()>{
    if !valid_token(token){return Err(AuthError::Denied);}
    verify_role(client).await?;
    client.execute("UPDATE aureka_auth.access_sessions SET revoked_at=now() WHERE token_digest=sha256(convert_to($1,'UTF8')) AND revoked_at IS NULL",&[&token]).await.map_err(|_|AuthError::Unavailable)?;
    Ok(())
}
