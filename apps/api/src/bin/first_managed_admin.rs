//! Offline managed first ADMIN bootstrap. Never exposed through HTTP.
//! Require a separately verified provider subject and directory email verification.
use sqlx::{
    ConnectOptions, Connection, PgConnection,
    postgres::{PgConnectOptions, PgSslMode},
};
use std::{env, process::ExitCode};

fn setting(key: &str) -> Result<String, &'static str> {
    env::var(key).map_err(|_| "Missing protected operator setting")
}

fn valid_subject(subject: &str) -> bool {
    (1..=256).contains(&subject.len())
        && subject
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._~:@-".contains(&b))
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

async fn run() -> Result<(), &'static str> {
    let args: Vec<_> = env::args().skip(1).collect();
    let execute = match args.as_slice() {
        [] => false,
        [flag] if flag == "--execute-first-managed-admin" => true,
        _ => return Err("Usage: first_managed_admin [--execute-first-managed-admin]"),
    };
    let host = setting("AUREKA_OFFLINE_ADMIN_EXPECTED_HOST")?;
    let issuer = setting("AUREKA_MANAGED_ADMIN_EXPECTED_ISSUER")?;
    let subject = setting("AUREKA_MANAGED_ADMIN_VERIFIED_SUBJECT")?;
    let email = setting("AUREKA_MANAGED_ADMIN_EMAIL")?;
    let name = setting("AUREKA_MANAGED_ADMIN_NAME")?;
    if !valid_issuer(&issuer)
        || !valid_subject(&subject)
        || email.is_empty()
        || email.len() > 254
        || !email.contains('@')
        || email.chars().any(char::is_whitespace)
        || name.trim().is_empty()
        || name.len() > 150
        || name.chars().any(char::is_control)
    {
        return Err("Invalid approved identity metadata");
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
        return Err("Approved provider subject or verified email not found");
    }

    let mut app = connect("AUREKA_OFFLINE_ADMIN_DATABASE_URL", &host, "neondb").await?;
    let mut tx = app.begin().await.map_err(|_| "Cannot start transaction")?;
    let safe: bool = sqlx::query_scalar(
        "SELECT (r.rolsuper OR r.rolbypassrls)
         AND (SELECT count(*)=4 AND bool_and(c.relrowsecurity AND c.relforcerowsecurity)
              FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace
              WHERE (n.nspname,c.relname) IN (('aureka_auth','auth_users'),
              ('aureka_auth','external_identity_links'),('aureka_system','user_profiles'),
              ('aureka_system','app_roles')))
         FROM pg_roles r WHERE r.rolname=current_user",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| "Managed identity preflight failed")?;
    if !safe {
        return Err("Operator visibility or forced-RLS preflight failed");
    }
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('aureka.admin.identity',0))")
        .execute(&mut *tx)
        .await
        .map_err(|_| "Cannot lock first-admin bootstrap")?;
    sqlx::query(
        "LOCK TABLE aureka_auth.auth_users,aureka_auth.external_identity_links,
         aureka_system.user_profiles,aureka_system.app_roles IN SHARE ROW EXCLUSIVE MODE",
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| "Cannot lock identity tables")?;
    let empty: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS(SELECT 1 FROM aureka_auth.auth_users)
         AND NOT EXISTS(SELECT 1 FROM aureka_auth.external_identity_links)
         AND NOT EXISTS(SELECT 1 FROM aureka_system.user_profiles)
         AND (SELECT count(*)=1 FROM aureka_system.app_roles WHERE code='ADMIN' AND is_active)",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| "Cannot verify empty identity store")?;
    if !empty {
        return Err("Managed bootstrap requires an empty identity store and one active ADMIN role");
    }
    if !execute {
        tx.rollback().await.map_err(|_| "Cannot close dry run")?;
        println!("Managed first-admin preflight passed. No identity created.");
        return Ok(());
    }
    let created: i64 = sqlx::query_scalar(
        "WITH identity AS (
           INSERT INTO aureka_auth.auth_users(email,email_confirmed_at)
           VALUES($1,statement_timestamp()) RETURNING id
         ), profile AS (
           INSERT INTO aureka_system.user_profiles
           (user_id,full_name,email,username,role_id,is_active,must_change_password)
           SELECT identity.id,$2,$1,'superadmin',r.id,true,false
           FROM identity CROSS JOIN aureka_system.app_roles r
           WHERE r.code='ADMIN' AND r.is_active RETURNING user_id
         ), link AS (
           INSERT INTO aureka_auth.external_identity_links(issuer,subject,user_id)
           SELECT $3,$4,user_id FROM profile RETURNING user_id
         ) SELECT count(*) FROM link",
    )
    .bind(&email)
    .bind(&name)
    .bind(&issuer)
    .bind(&subject)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| "Managed first-admin transaction rejected")?;
    if created != 1 {
        return Err("Unexpected identity count; transaction not committed");
    }
    tx.commit()
        .await
        .map_err(|_| "Commit outcome unknown; verify counts before retrying")?;
    println!("First managed ADMIN profile and provider link created.");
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
    fn rejects_unapproved_identity_metadata() {
        assert!(valid_issuer("https://example.neon.tech"));
        assert!(!valid_issuer("https://example.neon.tech.evil.invalid"));
        assert!(!valid_issuer("https://example.neon.tech/path"));
        assert!(!valid_issuer("http://example.neon.tech"));
        assert!(valid_subject("provider-subject-1"));
        assert!(!valid_subject(""));
        assert!(!valid_subject("an email address"));
    }
}
