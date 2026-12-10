//! Worker-side read model. This module is not registered as an HTTP route.
//! Only server-verified authorization may supply the effective room.
use tokio_postgres::{Client, Row, Transaction};

const PROFILES: &str = include_str!("quality/profiles.sql");
const COUNTS: &str = include_str!("quality/month_counts.sql");
const REPORTING: &str = include_str!("quality/reporting.sql");
const MAX_ROOM: i64 = 9_007_199_254_740_991;

#[derive(Debug, PartialEq, Eq)]
pub enum ReadError {
    InvalidScope,
    Unavailable,
}

pub struct ReadPage {
    pub items_json: Vec<String>,
    pub next_cursor: Option<String>,
}

fn valid_scope(room: i64, year: i32) -> bool {
    (1..=MAX_ROOM).contains(&room) && (2000..=2100).contains(&year)
}

fn valid_cursor(cursor: &str) -> bool {
    cursor.len() == 36
        && cursor != "00000000-0000-0000-0000-000000000000"
        && cursor.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
            }
        })
}

async fn scoped_tx(client: &mut Client, room: i64) -> Result<Transaction<'_>, ReadError> {
    let tx = client
        .build_transaction()
        .read_only(true)
        .start()
        .await
        .map_err(|_| ReadError::Unavailable)?;
    // Reset legacy request settings through the existing implementation, then
    // bind the canonical effective scope locally; no settings escape rollback.
    tx.batch_execute(include_str!("clear_probe_context.sql"))
        .await
        .map_err(|_| ReadError::Unavailable)?;
    let safe = tx
        .query_one(
            "SELECT NOT r.rolsuper AND NOT r.rolbypassrls AND count(c.oid) = 3
               AND bool_and(c.relrowsecurity AND c.relforcerowsecurity
                            AND NOT pg_has_role(current_user, c.relowner, 'MEMBER'))
             FROM pg_roles r
             JOIN pg_class c ON c.relname IN ('indicator_profile','month_count','reporting_status')
             JOIN pg_namespace n ON n.oid = c.relnamespace AND n.nspname = 'aureka_quality_v1'
             WHERE r.rolname = current_user AND c.relkind = 'r'
             GROUP BY r.rolsuper, r.rolbypassrls",
            &[],
        )
        .await;
    if !matches!(safe, Ok(row) if matches!(row.try_get::<_, bool>(0), Ok(true))) {
        return Err(ReadError::Unavailable);
    }
    tx.query_one(
        "SELECT set_config('aureka.verified_room_id', $1, true)",
        &[&room.to_string()],
    )
    .await
    .map_err(|_| ReadError::Unavailable)?;
    Ok(tx)
}

fn json_items(rows: &[Row]) -> Result<Vec<String>, ReadError> {
    rows.iter()
        .map(|row| row.try_get(0).map_err(|_| ReadError::Unavailable))
        .collect()
}

/// `verified_room` must come from server authorization, not browser input.
pub async fn profiles(
    client: &mut Client,
    verified_room: i64,
    year: i32,
    after: Option<&str>,
    limit: u16,
) -> Result<ReadPage, ReadError> {
    if !valid_scope(verified_room, year)
        || !(1..=100).contains(&limit)
        || after.is_some_and(|cursor| !valid_cursor(cursor))
    {
        return Err(ReadError::InvalidScope);
    }
    let tx = scoped_tx(client, verified_room).await?;
    let result = tx
        .query(
            PROFILES,
            &[
                &verified_room,
                &year,
                &after.unwrap_or(""),
                &(i64::from(limit) + 1),
            ],
        )
        .await;
    tx.rollback().await.map_err(|_| ReadError::Unavailable)?;
    let mut rows = result.map_err(|_| ReadError::Unavailable)?;
    let next_cursor = if rows.len() > usize::from(limit) {
        rows.truncate(usize::from(limit));
        Some(
            rows.last()
                .ok_or(ReadError::Unavailable)?
                .try_get(1)
                .map_err(|_| ReadError::Unavailable)?,
        )
    } else {
        None
    };
    Ok(ReadPage {
        items_json: json_items(&rows)?,
        next_cursor,
    })
}

#[derive(Clone, Copy)]
pub enum AggregateKind {
    MonthlyCounts,
    ReportingStatus,
}

/// Treat response bounds as errors, not silently truncated business data.
pub async fn aggregates(
    client: &mut Client,
    verified_room: i64,
    year: i32,
    kind: AggregateKind,
) -> Result<Vec<String>, ReadError> {
    if !valid_scope(verified_room, year) {
        return Err(ReadError::InvalidScope);
    }
    let (sql, max_rows) = match kind {
        AggregateKind::MonthlyCounts => (COUNTS, 768),
        AggregateKind::ReportingStatus => (REPORTING, 12),
    };
    let tx = scoped_tx(client, verified_room).await?;
    let result = tx.query(sql, &[&verified_room, &year]).await;
    tx.rollback().await.map_err(|_| ReadError::Unavailable)?;
    let rows = result.map_err(|_| ReadError::Unavailable)?;
    if rows.len() > max_rows {
        return Err(ReadError::Unavailable);
    }
    json_items(&rows)
}
