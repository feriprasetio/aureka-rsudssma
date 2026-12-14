//! Offline managed account operator. Never expose owner credentials through HTTP.
//! Every mutation requires a current application ADMIN session and explicit target.
use sqlx::{
    ConnectOptions, Connection, PgConnection,
    postgres::{PgConnectOptions, PgSslMode},
};
use std::{env, process::ExitCode};

fn setting(key: &str) -> Result<String, &'static str> {
    env::var(key).map_err(|_| "Missing protected operator setting")
}

fn valid_subject(subject: &str) -> bool {
    (1..=128).contains(&subject.len())
        && subject
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

fn valid_issuer(issuer: &str) -> bool {
    issuer.strip_prefix("https://").is_some_and(|host| {
        host.ends_with(".neon.tech")
            && host
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b".-".contains(&b))
    })
}

async fn connect(key: &str, host: &str, database: &str) -> Result<PgConnection, &'static str> {
    let options = setting(key)?
        .parse::<PgConnectOptions>()
        .map_err(|_| "Invalid protected database URL")?;
    if options.get_host() != host
        || options.get_database() != Some(database)
        || options.get_username() != "neondb_owner"
        || !host.ends_with(".neon.tech")
    {
        return Err("Database connection differs from approved direct endpoint");
    }
    PgConnection::connect_with(
        &options
            .ssl_mode(PgSslMode::VerifyFull)
            .disable_statement_logging(),
    )
    .await
    .map_err(|_| "Protected database connection failed")
}

fn valid_username(name: &str) -> bool {
    (3..=30).contains(&name.len())
        && name
            .as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

fn allowed_role(role: &str) -> bool {
    matches!(
        role,
        "ADMIN"
            | "PMKP"
            | "MANAGEMENT"
            | "KABID"
            | "DIREKTUR"
            | "DEWAN_PENGAWAS"
            | "PIC"
            | "VALIDATOR"
    )
}

async fn run() -> Result<(), &'static str> {
    let args: Vec<_> = env::args().skip(1).collect();
    let (action, execute) = match args.as_slice() {
        [action] => (action.as_str(), false),
        [action, flag] if flag == "--execute" => (action.as_str(), true),
        _ => return Err("Usage: managed_account_operator approve|update|disable [--execute]"),
    };
    if !matches!(action, "approve" | "update" | "disable") {
        return Err("Unknown account operation");
    }
    let host = setting("AUREKA_OFFLINE_ADMIN_EXPECTED_HOST")?;
    let issuer = setting("AUREKA_MANAGED_ADMIN_EXPECTED_ISSUER")?;
    let subject = setting("AUREKA_MANAGED_TARGET_SUBJECT")?;
    let bearer = setting("AUREKA_MANAGED_OPERATOR_ACCESS_TOKEN")?;
    if !valid_issuer(&issuer)
        || !valid_subject(&subject)
        || !aureka_engine::native_session::valid_token(&bearer)
    {
        return Err("Invalid protected identity or operator session");
    }
    let mut app = connect("AUREKA_OFFLINE_ADMIN_DATABASE_URL", &host, "neondb").await?;
    let mut tx = app.begin().await.map_err(|_| "Cannot start transaction")?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('aureka.admin.identity',0))")
        .execute(&mut *tx)
        .await
        .map_err(|_| "Cannot lock identity operation")?;
    let actor: String = sqlx::query_scalar(
        "SELECT u.id::text FROM aureka_auth.access_sessions s
         JOIN aureka_auth.external_identity_links l
         ON l.issuer=s.provider_issuer AND l.subject=s.provider_subject AND l.user_id=s.user_id
         JOIN aureka_auth.auth_users u ON u.id=s.user_id
         JOIN aureka_system.user_profiles p ON p.user_id=u.id
         JOIN aureka_system.app_roles r ON r.id=p.role_id
         WHERE s.token_digest=sha256(convert_to($1,'UTF8'))
         AND s.provider_issuer=$2 AND s.revoked_at IS NULL
         AND s.created_at<=statement_timestamp() AND s.expires_at>statement_timestamp()
         AND l.disabled_at IS NULL AND u.disabled_at IS NULL AND p.is_active
         AND p.deactivated_at IS NULL AND NOT p.must_change_password
         AND r.code='ADMIN' AND r.is_active FOR UPDATE OF s,l,u,p",
    )
    .bind(&bearer)
    .bind(&issuer)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| "Operator session verification failed")?
    .ok_or("Current managed Super Admin session required")?;
    let existing: Option<String> = sqlx::query_scalar(
        "SELECT user_id::text FROM aureka_auth.external_identity_links
         WHERE issuer=$1 AND subject=$2 FOR UPDATE",
    )
    .bind(&issuer)
    .bind(&subject)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| "Target identity lookup failed")?;
    if existing.as_deref() == Some(actor.as_str()) {
        return Err("This operator cannot change its own role or activation");
    }
    if (action == "approve") != existing.is_none() {
        return Err("Target state conflicts with requested operation");
    }
    let mut email = String::new();
    let mut name = String::new();
    let mut username = String::new();
    let mut role = String::new();
    let mut room: Option<i64> = None;
    if action != "disable" {
        email = setting("AUREKA_MANAGED_TARGET_EMAIL")?;
        name = setting("AUREKA_MANAGED_TARGET_NAME")?;
        username = setting("AUREKA_MANAGED_TARGET_USERNAME")?
            .trim()
            .to_ascii_lowercase();
        role = setting("AUREKA_MANAGED_TARGET_ROLE")?;
        room = match env::var("AUREKA_MANAGED_TARGET_ROOM") {
            Ok(raw) if !raw.is_empty() => Some(raw.parse().map_err(|_| "Invalid room ID")?),
            _ => None,
        };
        if email.is_empty()
            || email.len() > 254
            || !email.contains('@')
            || email.chars().any(char::is_whitespace)
            || name.trim().is_empty()
            || name.len() > 150
            || name.chars().any(char::is_control)
            || !valid_username(&username)
            || !allowed_role(&role)
            || room.is_some_and(|id| !(1..=9_007_199_254_740_991).contains(&id))
            || (matches!(role.as_str(), "PIC" | "VALIDATOR") && room.is_none())
        {
            return Err("Invalid explicitly approved profile");
        }
        let mut provider = connect(
            "AUREKA_OFFLINE_PROVIDER_DATABASE_URL",
            &host,
            "aureka_identity",
        )
        .await?;
        let verified: bool = sqlx::query_scalar(
            "SELECT count(*)=1 FROM neon_auth.\"user\"
             WHERE id::text=$1 AND lower(email)=lower($2)
             AND \"emailVerified\" IS TRUE AND banned IS NOT TRUE",
        )
        .bind(&subject)
        .bind(&email)
        .fetch_one(&mut provider)
        .await
        .map_err(|_| "Provider directory verification failed")?;
        if !verified {
            return Err("Explicit target must have verified provider identity");
        }
        let allowed: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM aureka_system.app_roles WHERE code=$1 AND is_active)
             AND ($2::bigint IS NULL OR EXISTS(SELECT 1 FROM public.master_rooms
             WHERE id=$2 AND is_active))
             AND NOT EXISTS(SELECT 1 FROM aureka_auth.auth_users
             WHERE lower(email)=lower($3) AND id::text IS DISTINCT FROM $4::text)
             AND NOT EXISTS(SELECT 1 FROM aureka_system.user_profiles
             WHERE lower(username)=$5 AND user_id::text IS DISTINCT FROM $4::text)",
        )
        .bind(&role)
        .bind(room)
        .bind(&email)
        .bind(existing.as_deref())
        .bind(&username)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| "Role, room or email conflict verification failed")?;
        if !allowed {
            return Err("Role, room, email or username conflicts with another identity");
        }
    }
    if !execute {
        tx.rollback().await.map_err(|_| "Cannot close dry run")?;
        println!("Operator preflight passed. No account modified.");
        return Ok(());
    }
    let target = if let Some(id) = existing {
        id
    } else {
        sqlx::query_scalar(
            "INSERT INTO aureka_auth.auth_users(email,email_confirmed_at)
             VALUES($1,statement_timestamp()) RETURNING id::text",
        )
        .bind(&email)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| "Cannot create approved internal identity")?
    };
    if action == "disable" {
        sqlx::query(
            "UPDATE aureka_auth.external_identity_links SET disabled_at=statement_timestamp()
             WHERE issuer=$1 AND subject=$2",
        )
        .bind(&issuer)
        .bind(&subject)
        .execute(&mut *tx)
        .await
        .map_err(|_| "Cannot disable provider link")?;
        sqlx::query(
            "UPDATE aureka_system.user_profiles SET is_active=false,
             deactivated_at=statement_timestamp(),updated_at=statement_timestamp()
             WHERE user_id=$1::text::uuid",
        )
        .bind(&target)
        .execute(&mut *tx)
        .await
        .map_err(|_| "Cannot deactivate target profile")?;
    } else {
        let role_id: String = sqlx::query_scalar(
            "SELECT id::text FROM aureka_system.app_roles WHERE code=$1 AND is_active FOR SHARE",
        )
        .bind(&role)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| "Approved role no longer active")?;
        if action == "approve" {
            sqlx::query(
                "INSERT INTO aureka_system.user_profiles
                 (user_id,full_name,email,role_id,primary_room_id,is_active,must_change_password,username)
                 VALUES($1::text::uuid,$2,$3,$4::text::uuid,$5,true,false,$6)",
            )
            .bind(&target)
            .bind(&name)
            .bind(&email)
            .bind(&role_id)
            .bind(room)
            .bind(&username)
            .execute(&mut *tx)
            .await
            .map_err(|_| "Cannot create approved profile")?;
            sqlx::query(
                "INSERT INTO aureka_auth.external_identity_links(issuer,subject,user_id)
                 VALUES($1,$2,$3::text::uuid)",
            )
            .bind(&issuer)
            .bind(&subject)
            .bind(&target)
            .execute(&mut *tx)
            .await
            .map_err(|_| "Cannot create approved provider link")?;
        } else {
            let updated = sqlx::query(
                "UPDATE aureka_system.user_profiles p SET full_name=$2,email=$3,
                 role_id=$4::text::uuid,primary_room_id=$5,is_active=true,deactivated_at=NULL,username=$6,
                 updated_at=statement_timestamp() FROM aureka_auth.auth_users u
                 WHERE p.user_id=$1::text::uuid AND u.id=p.user_id
                 AND u.disabled_at IS NULL AND lower(u.email)=lower($3)
                 AND NOT p.must_change_password",
            )
            .bind(&target)
            .bind(&name)
            .bind(&email)
            .bind(&role_id)
            .bind(room)
            .bind(&username)
            .execute(&mut *tx)
            .await
            .map_err(|_| "Cannot update approved profile")?;
            if updated.rows_affected() != 1 {
                return Err("Profile requires separate recovery or identity reconciliation");
            }
            sqlx::query(
                "UPDATE aureka_auth.external_identity_links SET disabled_at=NULL
                 WHERE issuer=$1 AND subject=$2",
            )
            .bind(&issuer)
            .bind(&subject)
            .execute(&mut *tx)
            .await
            .map_err(|_| "Cannot reactivate provider link")?;
        }
    }
    sqlx::query(
        "UPDATE aureka_system.user_room_assignments SET is_active=false,is_primary=false
         WHERE user_id=$1::text::uuid",
    )
    .bind(&target)
    .execute(&mut *tx)
    .await
    .map_err(|_| "Cannot reconcile prior room assignments")?;
    if let Some(room_id) = room
        && action != "disable"
    {
        sqlx::query(
            "INSERT INTO aureka_system.user_room_assignments(user_id,room_id,is_active,is_primary)
             VALUES($1::text::uuid,$2,true,true)
             ON CONFLICT(user_id,room_id) DO UPDATE SET is_active=true,is_primary=true",
        )
        .bind(&target)
        .bind(room_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| "Cannot assign approved room")?;
    }
    for table in [
        "UPDATE aureka_auth.access_sessions SET revoked_at=statement_timestamp()
         WHERE user_id=$1::text::uuid AND revoked_at IS NULL",
        "UPDATE aureka_auth.sessions SET revoked_at=statement_timestamp()
         WHERE user_id=$1::text::uuid AND revoked_at IS NULL",
    ] {
        sqlx::query(table)
            .bind(&target)
            .execute(&mut *tx)
            .await
            .map_err(|_| "Cannot revoke prior sessions")?;
    }
    sqlx::query(
        "INSERT INTO aureka_governance.audit_log
         (actor_user_id,actor_role,action,object_type,object_id,detail)
         VALUES($1::text::uuid,'ADMIN',$2,'user_profile',$3,
         jsonb_build_object('role',$4::text,'room_id',$5::bigint,'operator','managed_account'))",
    )
    .bind(&actor)
    .bind(format!("managed_account_{action}"))
    .bind(&target)
    .bind(&role)
    .bind(room)
    .execute(&mut *tx)
    .await
    .map_err(|_| "Cannot record administrator audit event")?;
    tx.commit()
        .await
        .map_err(|_| "Commit outcome unknown; verify audit before retry")?;
    println!("Approved operator operation committed.");
    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restricts_provider_subject_and_role() {
        assert!(valid_subject("provider-subject-1"));
        assert!(!valid_subject("email@example.invalid"));
        assert!(valid_issuer("https://example.neon.tech"));
        assert!(!valid_issuer("https://example.neon.tech.evil.invalid"));
        assert!(valid_username("pic.isolasi"));
        assert!(!valid_username("PIC.ISOLASI"));
        assert!(!valid_username("ab"));
        assert!(!valid_username("user@example.invalid"));
        assert!(allowed_role("PIC"));
        assert!(allowed_role("ADMIN"));
        assert!(!allowed_role("SUPERUSER"));
    }
}
