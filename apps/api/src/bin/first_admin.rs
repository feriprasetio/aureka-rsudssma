//! Offline first-admin provisioning; never exposed through the HTTP router.
//! Reads a locally generated bcrypt hash from stdin only when explicitly executed.
use sqlx::{
    ConnectOptions, Connection, PgConnection,
    postgres::{PgConnectOptions, PgSslMode},
};
use std::{env, io::Read, process::ExitCode};

fn username_ok(value: &str) -> bool {
    (3..=30).contains(&value.len())
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

fn hash_ok(value: &str) -> bool {
    value.len() == 60
        && value.starts_with("$2a$12$")
        && value.as_bytes()[7..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b"./".contains(b))
}

async fn run() -> Result<(), &'static str> {
    let args: Vec<_> = env::args().skip(1).collect();
    let execute = match args.as_slice() {
        [] => false,
        [flag, username, name]
            if flag == "--execute-first-admin"
                && username_ok(username)
                && !name.trim().is_empty()
                && name.len() <= 150
                && !name.chars().any(char::is_control) =>
        {
            true
        }
        _ => {
            return Err(
                "Usage: first_admin (dry run) or first_admin --execute-first-admin USERNAME FULL_NAME",
            );
        }
    };
    let connection = env::var("AUREKA_OFFLINE_ADMIN_DATABASE_URL")
        .map_err(|_| "Missing protected database URL")?;
    let expected_host = env::var("AUREKA_OFFLINE_ADMIN_EXPECTED_HOST")
        .map_err(|_| "Missing approved endpoint host")?;
    let expected_database = env::var("AUREKA_OFFLINE_ADMIN_EXPECTED_DATABASE")
        .map_err(|_| "Missing approved database name")?;
    let mut options = connection
        .parse::<PgConnectOptions>()
        .map_err(|_| "Invalid connection configuration")?;
    if options.get_host() != expected_host || options.get_database() != Some(&expected_database) {
        return Err("Connection differs from approved endpoint/database");
    }
    let synthetic = expected_host == "127.0.0.1"
        && expected_database == "aureka_synthetic"
        && options.get_username() == "aureka_ci";
    if !synthetic {
        if !expected_host.ends_with(".neon.tech")
            || expected_database != "neondb"
            || options.get_username() != "neondb_owner"
        {
            return Err("Unsupported production endpoint or operator role");
        }
        options = options.ssl_mode(PgSslMode::VerifyFull);
    }
    let mut connection = PgConnection::connect_with(&options.disable_statement_logging())
        .await
        .map_err(|_| "Connection failed; check protected operator settings")?;
    let mut tx = connection
        .begin()
        .await
        .map_err(|_| "Cannot start transaction")?;
    let safe: bool = sqlx::query_scalar(
        "SELECT current_database()=$1 AND (r.rolsuper OR r.rolbypassrls)
         AND (SELECT count(*)=3 AND bool_and(c.relrowsecurity AND c.relforcerowsecurity)
              FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace
              WHERE (n.nspname,c.relname) IN (('aureka_auth','auth_users'),
              ('aureka_system','user_profiles'),('aureka_system','app_roles')))
         FROM pg_roles r WHERE r.rolname=current_user",
    )
    .bind(&expected_database)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| "Identity preflight failed")?;
    if !safe {
        return Err("Operator visibility or forced-RLS preflight failed");
    }
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('aureka.admin.identity',0))")
        .execute(&mut *tx)
        .await
        .map_err(|_| "Cannot lock identity bootstrap")?;
    sqlx::query(
        "LOCK TABLE aureka_auth.auth_users,aureka_system.user_profiles,
         aureka_system.app_roles IN SHARE ROW EXCLUSIVE MODE",
    )
    .execute(&mut *tx)
    .await
    .map_err(|_| "Cannot lock identity tables")?;
    let empty: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS(SELECT 1 FROM aureka_auth.auth_users)
         AND NOT EXISTS(SELECT 1 FROM aureka_system.user_profiles)
         AND (SELECT count(*)=1 FROM aureka_system.app_roles WHERE code='ADMIN' AND is_active)",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| "Cannot verify empty identity store")?;
    if !empty {
        return Err("Bootstrap requires empty identities and exactly one active ADMIN role");
    }
    if !execute {
        tx.rollback().await.map_err(|_| "Cannot close dry run")?;
        println!("First-admin preflight passed. No identity created.");
        return Ok(());
    }
    let mut hash = String::new();
    std::io::stdin()
        .take(80)
        .read_to_string(&mut hash)
        .map_err(|_| "Cannot read local bcrypt hash")?;
    let hash = hash.trim_end_matches(['\r', '\n']);
    if !hash_ok(hash) {
        return Err("A locally generated bcrypt 2a cost-12 hash is required");
    }
    let created: i64 = sqlx::query_scalar(
        "WITH identity AS (
           INSERT INTO aureka_auth.auth_users(password_hash) VALUES($1) RETURNING id
         ), profile AS (
           INSERT INTO aureka_system.user_profiles
           (user_id,full_name,username,role_id,is_active,must_change_password,must_change_password_at)
           SELECT identity.id,$2,$3,r.id,true,true,now()
           FROM identity CROSS JOIN aureka_system.app_roles r
           WHERE r.code='ADMIN' AND r.is_active RETURNING user_id
         ) SELECT count(*) FROM profile",
    )
    .bind(hash)
    .bind(&args[2])
    .bind(&args[1])
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| "First-admin transaction rejected; no credentials logged")?;
    if created != 1 {
        return Err("Unexpected identity count; transaction not committed");
    }
    tx.commit()
        .await
        .map_err(|_| "Commit outcome unknown; verify account count before retrying")?;
    println!("First ADMIN identity created; mandatory password rotation enabled.");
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
    fn rejects_unapproved_login_and_hash_formats() {
        assert!(username_ok("superadmin"));
        assert!(!username_ok("a"));
        assert!(!username_ok("Admin"));
        assert!(!username_ok("admin@example.org"));
        assert!(hash_ok(&format!("$2a$12${}", "a".repeat(53))));
        assert!(!hash_ok("plaintext-password"));
        assert!(!hash_ok(&format!("$2b$12${}", "a".repeat(53))));
    }
}
