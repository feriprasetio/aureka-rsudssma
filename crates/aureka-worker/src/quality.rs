//! Worker-side read model. This module is not registered as an HTTP route.
//! Only server-verified authorization may supply the effective room.
use crate::{access_token::VerifiedAccessClaims, identity};
use serde::Serialize;
use serde_json::Value;
use tokio_postgres::{Client, IsolationLevel, Row, Transaction};

const PROFILES: &str = include_str!("quality/profiles.sql");
const COUNTS: &str = include_str!("quality/month_counts.sql");
const REPORTING: &str = include_str!("quality/reporting.sql");
const MAX_ROOM: i64 = 9_007_199_254_740_991;

#[derive(Debug, PartialEq, Eq)]
pub enum ReadError {
    InvalidScope,
    Denied,
    Unavailable,
}

#[derive(Serialize)]
pub struct ReadPage {
    pub room_id: i64,
    pub year: i32,
    pub items: Vec<Value>,
    pub next_cursor: Option<String>,
}

#[derive(Serialize)]
pub struct ReadAggregate {
    pub room_id: i64,
    pub year: i32,
    pub items: Vec<Value>,
}

#[derive(Serialize)]
pub struct QualityBundle {
    pub room_id: i64,
    pub year: i32,
    pub profiles: ReadPage,
    pub month_counts: ReadAggregate,
    pub reporting_status: ReadAggregate,
}

pub(crate) fn valid_scope(room: i64, year: i32) -> bool {
    (1..=MAX_ROOM).contains(&room) && (2000..=2100).contains(&year)
}

pub(crate) fn valid_cursor(cursor: &str) -> bool {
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

async fn verify_quality_runtime(tx: &Transaction<'_>) -> Result<(), ReadError> {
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
    Ok(())
}

fn json_items(rows: &[Row]) -> Result<Vec<Value>, ReadError> {
    rows.iter()
        .map(|row| {
            let value: &str = row.try_get(0).map_err(|_| ReadError::Unavailable)?;
            serde_json::from_str(value).map_err(|_| ReadError::Unavailable)
        })
        .collect()
}

async fn profiles_in_tx(
    tx: &Transaction<'_>,
    verified_room: i64,
    year: i32,
    after: Option<&str>,
    limit: u16,
) -> Result<ReadPage, ReadError> {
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
        room_id: verified_room,
        year,
        items: json_items(&rows)?,
        next_cursor,
    })
}

#[derive(Clone, Copy)]
pub enum AggregateKind {
    MonthlyCounts,
    ReportingStatus,
}

async fn aggregates_in_tx(
    tx: &Transaction<'_>,
    verified_room: i64,
    year: i32,
    kind: AggregateKind,
) -> Result<ReadAggregate, ReadError> {
    let (sql, max_rows) = match kind {
        AggregateKind::MonthlyCounts => (COUNTS, 768),
        AggregateKind::ReportingStatus => (REPORTING, 12),
    };
    let result = tx.query(sql, &[&verified_room, &year]).await;
    let rows = result.map_err(|_| ReadError::Unavailable)?;
    if rows.len() > max_rows {
        return Err(ReadError::Unavailable);
    }
    Ok(ReadAggregate {
        room_id: verified_room,
        year,
        items: json_items(&rows)?,
    })
}

/// One freshly verified session, one read-only snapshot, one permitted room.
/// No route is registered; the authorized room stays transaction-local.
pub async fn read_bundle(
    client: &mut Client,
    claims: &VerifiedAccessClaims,
    room: i64,
    year: i32,
    after: Option<&str>,
    limit: u16,
) -> Result<QualityBundle, ReadError> {
    if !valid_scope(room, year)
        || !(1..=100).contains(&limit)
        || after.is_some_and(|cursor| !valid_cursor(cursor))
    {
        return Err(ReadError::InvalidScope);
    }
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .map_err(|_| ReadError::Unavailable)?;
    let result = async {
        let session = identity::resolve_in_tx(&tx, claims, Some(room))
            .await
            .map_err(|err| match err {
                identity::ResolveError::Denied => ReadError::Denied,
                identity::ResolveError::Unavailable => ReadError::Unavailable,
            })?;
        if !session.can_read_quality(room) {
            return Err(ReadError::Denied);
        }
        verify_quality_runtime(&tx).await?;
        let profiles = profiles_in_tx(&tx, room, year, after, limit).await?;
        let month_counts = aggregates_in_tx(&tx, room, year, AggregateKind::MonthlyCounts).await?;
        let reporting_status =
            aggregates_in_tx(&tx, room, year, AggregateKind::ReportingStatus).await?;
        Ok(QualityBundle {
            room_id: room,
            year,
            profiles,
            month_counts,
            reporting_status,
        })
    }
    .await;
    tx.rollback().await.map_err(|_| ReadError::Unavailable)?;
    result
}

/// Candidate native opaque-session read bundle. No HTTP route yet.
pub async fn read_bundle_opaque(
    client: &mut Client,
    token: &str,
    room: i64,
    year: i32,
    after: Option<&str>,
    limit: u16,
) -> Result<QualityBundle, ReadError> {
    if !valid_scope(room, year)
        || !(1..=100).contains(&limit)
        || after.is_some_and(|cursor| !valid_cursor(cursor))
    {
        return Err(ReadError::InvalidScope);
    }
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .map_err(|_| ReadError::Unavailable)?;
    let result = async {
        let session = identity::resolve_opaque_in_tx(&tx, token, Some(room))
            .await
            .map_err(|err| match err {
                identity::ResolveError::Denied => ReadError::Denied,
                identity::ResolveError::Unavailable => ReadError::Unavailable,
            })?;
        if !session.can_read_quality(room) {
            return Err(ReadError::Denied);
        }
        verify_quality_runtime(&tx).await?;
        let profiles = profiles_in_tx(&tx, room, year, after, limit).await?;
        let month_counts = aggregates_in_tx(&tx, room, year, AggregateKind::MonthlyCounts).await?;
        let reporting_status =
            aggregates_in_tx(&tx, room, year, AggregateKind::ReportingStatus).await?;
        Ok(QualityBundle {
            room_id: room,
            year,
            profiles,
            month_counts,
            reporting_status,
        })
    }
    .await;
    tx.rollback().await.map_err(|_| ReadError::Unavailable)?;
    result
}
