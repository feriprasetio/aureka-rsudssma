//! Internal Worker session/quality permission resolver. No HTTP routes.
//! Accepts only freshly verified claims; no route or provider is registered.
use crate::access_token::VerifiedAccessClaims;
use tokio_postgres::{Client, Transaction};

const QUERY: &str = include_str!("identity/resolve.sql");
const CHECK_ROLE: &str = include_str!("identity/check_runtime_role.sql");

#[derive(Debug, PartialEq, Eq)]
pub enum ResolveError {
    Denied,
    Unavailable,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedSession {
    pub role: String,
    pub primary_room_id: Option<i64>,
    pub must_change_password: bool,
    quality_room: Option<i64>,
}

impl ResolvedSession {
    /// Only for the exact checked room and quality read, never another module.
    pub fn can_read_quality(&self, room: i64) -> bool {
        self.quality_room == Some(room)
    }
}

/// Resolve newly verified claims for this request. Do not cache the proof or
/// rely on its permission for a later business transaction.
pub async fn resolve_verified(
    client: &mut Client,
    claims: &VerifiedAccessClaims,
    requested_room: Option<i64>,
) -> Result<ResolvedSession, ResolveError> {
    let tx = client
        .build_transaction()
        .read_only(true)
        .start()
        .await
        .map_err(|_| ResolveError::Unavailable)?;
    let result = resolve_in_tx(&tx, claims, requested_room).await;
    tx.rollback().await.map_err(|_| ResolveError::Unavailable)?;
    result
}

pub(crate) async fn resolve_in_tx(
    tx: &Transaction<'_>,
    claims: &VerifiedAccessClaims,
    requested_room: Option<i64>,
) -> Result<ResolvedSession, ResolveError> {
    if requested_room.is_some_and(|id| !(1..=9_007_199_254_740_991).contains(&id)) {
        return Err(ResolveError::Denied);
    }
    let verified_subject = claims.subject();
    let verified_session_id = claims.session_id();
    tx.batch_execute(include_str!("clear_probe_context.sql"))
        .await
        .map_err(|_| ResolveError::Unavailable)?;
    let allowed = tx
        .query_one(CHECK_ROLE, &[])
        .await
        .map_err(|_| ResolveError::Unavailable)?;
    if !matches!(allowed.try_get::<_, bool>(0), Ok(true)) {
        return Err(ResolveError::Unavailable);
    }
    let room_context = requested_room.map_or_else(String::new, |v| v.to_string());
    tx.query_one(
        "SELECT set_config('app.current_user_id', $1, true),
                set_config('app.current_session_id', $2, true),
                set_config('app.current_unit_id', $3, true)",
        &[&verified_subject, &verified_session_id, &room_context],
    )
    .await
    .map_err(|_| ResolveError::Unavailable)?;
    let row = tx
        .query_opt(
            QUERY,
            &[&verified_subject, &verified_session_id, &requested_room],
        )
        .await
        .map_err(|_| ResolveError::Unavailable)?
        .ok_or(ResolveError::Denied)?;
    Ok(ResolvedSession {
        role: row.try_get(0).map_err(|_| ResolveError::Unavailable)?,
        primary_room_id: row.try_get(1).map_err(|_| ResolveError::Unavailable)?,
        must_change_password: row.try_get(2).map_err(|_| ResolveError::Unavailable)?,
        quality_room: if row.try_get(3).map_err(|_| ResolveError::Unavailable)? {
            requested_room
        } else {
            None
        },
    })
}
