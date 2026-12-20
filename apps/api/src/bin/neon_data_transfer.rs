//! Offline, operator-controlled source-to-Neon migration. Never part of the
//! Worker API. No credentials, patient rows, password hashes or raw errors
//! are written to logs. Source writes are forbidden by a read-only snapshot.
//! Target changes are atomic, insert-only and equality-verified.
//! Run on an authorized institutional machine after freezing source writes.
#[path = "neon_data_transfer/clinical.rs"]
mod clinical;
use clinical::Action;
use sqlx::{
    ConnectOptions, Connection, PgConnection, Row,
    postgres::{PgConnectOptions, PgSslMode},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    process::ExitCode,
};

const SCHEMAS: &str = "('aureka_governance','aureka_patient_safety','aureka_private','aureka_quality','aureka_risk','aureka_system','nara_legacy_reconciliation','public')";
const CATALOG: &str = "SELECT n.nspname::text schema_name,c.relname::text table_name,a.attname::text column_name,tn.nspname::text type_schema,t.typname::text type_name,a.attgenerated<>'' generated,a.attidentity<>'' identity FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace JOIN pg_attribute a ON a.attrelid=c.oid JOIN pg_type t ON t.oid=a.atttypid JOIN pg_namespace tn ON tn.oid=t.typnamespace WHERE c.relkind IN ('r','p') AND a.attnum>0 AND NOT a.attisdropped AND n.nspname IN ";
type Key = (String, String);
type Result<T> = std::result::Result<T, String>;
#[derive(Clone, Debug, PartialEq, Eq)]
struct Column {
    name: String,
    ty_schema: String,
    ty: String,
    generated: bool,
    identity: bool,
}
fn ident(s: &str) -> Result<String> {
    if s.is_empty()
        || s.len() > 63
        || (!matches!(
            s,
            "User" | "createdAt" | "updatedAt" | "passwordHash" | "mustChangePassword"
        ) && !s
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'))
    {
        return Err("unreviewed catalog identifier".into());
    }
    Ok(format!("\"{s}\""))
}
fn table(k: &Key) -> Result<String> {
    Ok(format!("{}.{}", ident(&k.0)?, ident(&k.1)?))
}
fn error(stage: &str) -> String {
    format!("{stage}: database operation failed (details intentionally withheld)")
}
async fn exec(c: &mut PgConnection, q: &str, stage: &str) -> Result<()> {
    sqlx::query(q).execute(c).await.map_err(|_| error(stage))?;
    Ok(())
}
async fn catalog(c: &mut PgConnection, clinical: bool) -> Result<BTreeMap<Key, Vec<Column>>> {
    let q = format!("{CATALOG}{SCHEMAS} ORDER BY 1,2,a.attnum");
    let rows = sqlx::query(&q)
        .fetch_all(c)
        .await
        .map_err(|_| error("catalog"))?;
    let mut m: BTreeMap<Key, Vec<Column>> = BTreeMap::new();
    for r in rows {
        let schema: String = r.get("schema_name");
        let name: String = r.get("table_name");
        let col = Column {
            name: r.get("column_name"),
            ty_schema: r.get("type_schema"),
            ty: r.get("type_name"),
            generated: r.get("generated"),
            identity: r.get("identity"),
        };
        if (name.bytes().any(|b| b.is_ascii_uppercase())
            || col.name.bytes().any(|b| b.is_ascii_uppercase()))
            && !(clinical && schema == "public" && name == "User")
        {
            return Err("unreviewed mixed-case identifier".into());
        }
        ident(&schema)?;
        ident(&name)?;
        ident(&col.name)?;
        m.entry((schema, name)).or_default().push(col);
    }
    // Transfer, JSON equality and generated/identity handling use explicit
    // column names: physical heap order is intentionally not part of parity.
    for columns in m.values_mut() {
        canonicalize_columns(columns);
    }
    Ok(m)
}
fn canonicalize_columns(columns: &mut [Column]) {
    columns.sort_unstable_by(|a, b| a.name.cmp(&b.name));
}
fn config(var: &str, host_var: &str) -> Result<PgConnectOptions> {
    let value = env::var(var).map_err(|_| format!("missing {var}"))?;
    let allowed = env::var(host_var).map_err(|_| format!("missing {host_var}"))?;
    let cfg = value
        .parse::<PgConnectOptions>()
        .map_err(|_| format!("invalid {var}"))?;
    if allowed.is_empty() || cfg.get_host() != allowed {
        return Err(format!("{var} does not match explicit approved host"));
    }
    Ok(cfg
        .ssl_mode(PgSslMode::VerifyFull)
        .disable_statement_logging())
}
async fn verify_auth(source: &mut PgConnection) -> Result<()> {
    let count:i64=sqlx::query_scalar("SELECT count(*) FROM auth.users WHERE is_anonymous OR deleted_at IS NOT NULL OR banned_until>now() OR email_confirmed_at IS NULL OR encrypted_password IS NULL OR encrypted_password!~'^[$]2a[$](10|11|12|13|14)[$][./A-Za-z0-9]{53}$' OR created_at IS NULL OR updated_at IS NULL")
        .fetch_one(source).await.map_err(|_|error("auth compatibility"))?;
    if count != 0 {
        return Err(
            "source contains unsupported authentication states; explicit migration policy required"
                .into(),
        );
    }
    Ok(())
}
async fn order(target: &mut PgConnection, keys: &BTreeSet<Key>) -> Result<Vec<Key>> {
    let rows=sqlx::query_as::<_,(String,String,String,String)>("SELECT DISTINCT n.nspname::text,c.relname::text,pn.nspname::text,p.relname::text FROM pg_constraint k JOIN pg_class c ON c.oid=k.conrelid JOIN pg_namespace n ON n.oid=c.relnamespace JOIN pg_class p ON p.oid=k.confrelid JOIN pg_namespace pn ON pn.oid=p.relnamespace WHERE k.contype='f'")
        .fetch_all(target).await.map_err(|_|error("foreign key graph"))?;
    let mut deps: BTreeMap<Key, BTreeSet<Key>> = BTreeMap::new();
    for (ns, t, pns, pt) in rows {
        let child = (ns, t);
        let parent = (pns, pt);
        if keys.contains(&child) && child != parent {
            if !keys.contains(&parent) {
                return Err(format!(
                    "unreviewed external dependency for {}",
                    table(&child)?
                ));
            }
            deps.entry(child).or_default().insert(parent);
        }
    }
    let mut remaining = keys.clone();
    let mut completed = BTreeSet::new();
    let mut result = Vec::new();
    while !remaining.is_empty() {
        let next = remaining
            .iter()
            .find(|k| deps.get(*k).is_none_or(|d| d.is_subset(&completed)))
            .cloned()
            .ok_or("foreign-key cycle requires explicit plan")?;
        remaining.remove(&next);
        completed.insert(next.clone());
        result.push(next);
    }
    Ok(result)
}
async fn transfer(
    source: &mut PgConnection,
    target: &mut PgConnection,
    k: &Key,
    columns: &[Column],
    auth: bool,
    reference: bool,
) -> Result<i64> {
    let name = table(k)?;
    let cols = columns
        .iter()
        .filter(|c| !c.generated)
        .map(|c| ident(&c.name))
        .collect::<Result<Vec<_>>>()?
        .join(",");
    if cols.is_empty() {
        return Err(format!("no transferable columns: {name}"));
    }
    let all_cols = columns
        .iter()
        .map(|c| ident(&c.name))
        .collect::<Result<Vec<_>>>()?
        .join(",");
    let source_query = if auth {
        "SELECT id,email::text AS email,email_confirmed_at,encrypted_password::text AS password_hash,created_at,updated_at,NULL::timestamptz AS disabled_at FROM auth.users".to_owned()
    } else {
        format!("SELECT {all_cols} FROM {name}")
    };
    // A server-side cursor holds a fixed source snapshot; data is sent
    // directly between two TLS database connections in bounded pages.
    exec(source,&format!("DECLARE aureka_transfer_cursor NO SCROLL CURSOR FOR SELECT to_jsonb(x)::text FROM ({source_query}) x"),"source cursor").await?;
    exec(target,&format!("CREATE TEMP TABLE aureka_transfer_rows ON COMMIT DROP AS SELECT {all_cols} FROM {name} WITH NO DATA"),"temporary buffer").await?;
    let mut count = 0i64;
    loop {
        let rows = sqlx::query_scalar::<_, String>("FETCH FORWARD 50 FROM aureka_transfer_cursor")
            .fetch_all(&mut *source)
            .await
            .map_err(|_| error("source page"))?;
        if rows.is_empty() {
            break;
        }
        let bytes = rows
            .iter()
            .try_fold(2usize, |n, r| n.checked_add(r.len() + 1))
            .ok_or("source page exceeds limit")?;
        if bytes > 32_000_000 {
            return Err("source page exceeds approved 32 MB cap".into());
        }
        let payload = format!("[{}]", rows.join(","));
        // Compare each source page before accepting casts performed by PostgreSQL.
        // A comparison only against the typed staging table would miss lossy casts.
        let q = format!(
            "WITH inserted AS (
                INSERT INTO pg_temp.aureka_transfer_rows ({all_cols})
                SELECT {all_cols} FROM jsonb_populate_recordset(NULL::{name},$1::text::jsonb)
                RETURNING *
             )
             SELECT NOT EXISTS (
                (SELECT jsonb_array_elements($1::text::jsonb))
                EXCEPT ALL (SELECT to_jsonb(i) FROM inserted i)
             ) AND (SELECT count(*) FROM inserted) = jsonb_array_length($1::text::jsonb)"
        );
        let equal: bool = sqlx::query_scalar(&q)
            .bind(payload)
            .fetch_one(&mut *target)
            .await
            .map_err(|_| error(&format!("buffer {name}")))?;
        if !equal {
            return Err(format!("source page content mismatch: {name}"));
        }
        count = count
            .checked_add(rows.len() as i64)
            .ok_or("count overflow")?;
    }
    exec(
        source,
        "CLOSE aureka_transfer_cursor",
        "source cursor close",
    )
    .await?;
    let override_identity = if columns.iter().any(|c| c.identity) {
        "OVERRIDING SYSTEM VALUE"
    } else {
        ""
    };
    // Single statement per table preserves self-referencing FK relationships.
    // Existing exact reference rows are allowed; conflicting rows abort later.
    if !reference {
        let insert = format!(
            "INSERT INTO {name} ({cols}) {override_identity}
             SELECT {cols} FROM pg_temp.aureka_transfer_rows ON CONFLICT DO NOTHING"
        );
        exec(target, &insert, &format!("insert {name}")).await?;
    }
    let check = format!(
        "SELECT NOT EXISTS((SELECT to_jsonb(s) FROM pg_temp.aureka_transfer_rows s) EXCEPT ALL (SELECT to_jsonb(t) FROM {name} t)) AND NOT EXISTS((SELECT to_jsonb(t) FROM {name} t) EXCEPT ALL (SELECT to_jsonb(s) FROM pg_temp.aureka_transfer_rows s))"
    );
    let equal: bool = sqlx::query_scalar(&check)
        .fetch_one(&mut *target)
        .await
        .map_err(|_| error(&format!("equality {name}")))?;
    let actual: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM {name}"))
        .fetch_one(&mut *target)
        .await
        .map_err(|_| error("target count"))?;
    if !equal || actual != count {
        return Err(format!("source/target equality mismatch: {name}"));
    }
    // Sequences advance transactionally through ALTER rather than setval.
    for col in columns.iter().filter(|c| c.identity && !reference) {
        let id = ident(&col.name)?;
        let next: Option<i64> =
            sqlx::query_scalar(&format!("SELECT max({id})::bigint FROM {name}"))
                .fetch_one(&mut *target)
                .await
                .map_err(|_| error("identity max"))?;
        if let Some(v) = next {
            let next = v.checked_add(1).ok_or("identity overflow")?;
            exec(
                target,
                &format!("ALTER TABLE {name} ALTER COLUMN {id} RESTART WITH {next}"),
                "identity sequence",
            )
            .await?;
        }
    }
    exec(
        target,
        "DROP TABLE pg_temp.aureka_transfer_rows",
        "temporary buffer cleanup",
    )
    .await?;
    println!("verified table {}: {} rows", name, count);
    Ok(count)
}
async fn run() -> Result<()> {
    let execute = env::args().skip(1).collect::<Vec<_>>();
    let (apply, clinical) = match execute
        .as_slice()
        .first()
        .map(String::as_str)
        .filter(|_| execute.len() == 1)
    {
        Some("--verify-only") => (false, false),
        Some("--execute-production") => (true, false),
        Some("--verify-clinical") => (false, true),
        Some("--execute-clinical") => (true, true),
        _ => return Err("choose one documented transfer mode".into()),
    };
    if apply
        && env::var("AUREKA_SOURCE_WRITE_FREEZE_CONFIRMED")
            .ok()
            .as_deref()
            != Some("1")
    {
        return Err("source write freeze and approved backup required".into());
    }
    let src = config("AUREKA_SOURCE_DATABASE_URL", "AUREKA_SOURCE_HOST")?;
    let dst = config("AUREKA_TARGET_DATABASE_URL", "AUREKA_TARGET_HOST")?;
    if src.get_host() == dst.get_host() {
        return Err("source and target must be distinct".into());
    }
    let mut source = PgConnection::connect_with(&src)
        .await
        .map_err(|_| error("source connection"))?;
    let mut target = PgConnection::connect_with(&dst)
        .await
        .map_err(|_| error("target connection"))?;
    exec(
        &mut source,
        "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY",
        "source transaction",
    )
    .await?;
    exec(&mut source, "SET LOCAL TIME ZONE 'UTC'", "source timezone").await?;
    // Verification must be protected from writes by PostgreSQL, not only by control flow.
    let target_tx = if apply {
        "BEGIN ISOLATION LEVEL SERIALIZABLE"
    } else {
        "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY"
    };
    exec(&mut target, target_tx, "target transaction").await?;
    exec(&mut target, "SET LOCAL TIME ZONE 'UTC'", "target timezone").await?;
    exec(
        &mut target,
        "SET LOCAL lock_timeout='5s'",
        "target lock timeout",
    )
    .await?;
    exec(
        &mut target,
        "SET LOCAL statement_timeout='180s'",
        "target statement timeout",
    )
    .await?;
    let safe: bool = sqlx::query_scalar(include_str!(
        "../../../../db/verification/offline_transfer_target_guard.sql"
    ))
    .fetch_one(&mut target)
    .await
    .map_err(|_| error("target identity and disabled service roles"))?;
    if !safe {
        return Err("target not in approved closed maintenance state".into());
    }
    let src_catalog = catalog(&mut source, clinical).await?;
    let dst_catalog = catalog(&mut target, clinical).await?;
    if src_catalog.len() != 140 || src_catalog != dst_catalog {
        return Err("140-table source/target catalog mismatch".into());
    }
    let plan = if clinical {
        let path = env::var_os("AUREKA_CLINICAL_PLAN").ok_or("missing AUREKA_CLINICAL_PLAN")?;
        let contents =
            std::fs::read_to_string(path).map_err(|_| "cannot read clinical inventory")?;
        let plan = clinical::parse(&contents, &src_catalog)?;
        clinical::check_counts(&mut source, &mut target, &plan).await?;
        Some(plan)
    } else {
        verify_auth(&mut source).await?;
        None
    };
    let auth_key = ("aureka_auth".to_owned(), "auth_users".to_owned());
    let mut keys: BTreeSet<Key> = src_catalog.keys().cloned().collect();
    keys.insert(auth_key.clone());
    let mut sequence = order(&mut target, &keys).await?;
    if let Some(plan) = &plan {
        sequence.retain(|k| plan.get(k).is_some_and(|e| e.action != Action::Nonclinical));
    }
    println!(
        "catalog preflight passed: {} source tables",
        src_catalog.len()
    );
    if !apply {
        exec(
            &mut target,
            "ROLLBACK",
            "target read-only preflight rollback",
        )
        .await?;
        exec(&mut source, "ROLLBACK", "source snapshot close").await?;
        return Ok(());
    }
    exec(
        &mut target,
        "SELECT pg_advisory_xact_lock(hashtextextended('aureka.production.full_data_copy',0))",
        "migration lock",
    )
    .await?;
    let auth_cols = [
        "id",
        "email",
        "email_confirmed_at",
        "password_hash",
        "created_at",
        "updated_at",
        "disabled_at",
    ]
    .iter()
    .map(|n| Column {
        name: (*n).to_owned(),
        ty_schema: String::new(),
        ty: String::new(),
        generated: false,
        identity: false,
    })
    .collect::<Vec<_>>();
    // Lock all tables before copying; no live target writers may interleave.
    for k in &sequence {
        exec(
            &mut target,
            &format!("LOCK TABLE {} IN SHARE ROW EXCLUSIVE MODE", table(k)?),
            "target table lock",
        )
        .await?;
    }
    if let Some(plan) = &plan {
        clinical::check_counts(&mut source, &mut target, plan).await?;
    }
    let mut total = 0i64;
    for k in &sequence {
        let auth = !clinical && k == &auth_key;
        let reference = plan.as_ref().is_some_and(|p| p[k].action != Action::Copy);
        let cols = if auth {
            &auth_cols
        } else {
            src_catalog.get(k).ok_or("catalog entry disappeared")?
        };
        total = total
            .checked_add(transfer(&mut source, &mut target, k, cols, auth, reference).await?)
            .ok_or("total overflow")?;
    }
    if let Some(plan) = &plan {
        clinical::check_counts(&mut source, &mut target, plan).await?;
    }
    // Source snapshot is read-only; no session tokens copied. Target commit
    // occurs only if every table has passed two-way equality.
    exec(&mut source, "ROLLBACK", "source snapshot close").await?;
    exec(
        &mut target,
        "COMMIT",
        "verified target commit (if connection lost, inspect before retry)",
    )
    .await?;
    println!(
        "verified committed tables: {}; rows: {total}; runtime remains disabled",
        sequence.len()
    );
    Ok(())
}
#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_names_stay_quoted() {
        assert_eq!(
            table(&("public".into(), "User".into())).unwrap(),
            r#""public"."User""#
        );
        for v in [
            "createdAt",
            "updatedAt",
            "passwordHash",
            "mustChangePassword",
        ] {
            assert_eq!(ident(v).unwrap(), format!("\"{v}\""));
        }
        for v in ["Other", "User;", "x.y", "x\"", ""] {
            assert!(ident(v).is_err());
        }
    }

    fn column(name: &str, ty: &str, generated: bool, identity: bool) -> Column {
        Column {
            name: name.into(),
            ty_schema: "pg_catalog".into(),
            ty: ty.into(),
            generated,
            identity,
        }
    }

    #[test]
    fn compare_named_columns_without_weakening_transfer_checks() {
        let mut source = vec![
            column("a_id", "int8", false, true),
            column("z_derived", "text", true, false),
        ];
        let mut reordered = vec![source[1].clone(), source[0].clone()];
        canonicalize_columns(&mut source);
        canonicalize_columns(&mut reordered);
        assert_eq!(source, reordered);

        let mut changed = reordered.clone();
        changed[0].identity = false;
        assert_ne!(source, changed);
        changed = reordered.clone();
        changed[1].generated = false;
        assert_ne!(source, changed);
        changed[1] = column("z_derived", "varchar", true, false);
        assert_ne!(source, changed);
        reordered.pop();
        assert_ne!(source, reordered);
    }
}
