//! Internal Worker session/quality permission resolver. No HTTP routes.
//! Cryptographic verification of access tokens is an external prerequisite.
use tokio_postgres::Client;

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

fn non_nil_uuid(s: &str) -> bool {
    s.len() == 36
        && s != "00000000-0000-0000-0000-000000000000"
        && s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
            }
        })
}

/// Only call after cryptographic token validation, including signature,
/// issuer, audience, expiry and protected claims. This does not validate a
/// token by itself, mint sessions, or authorize a later business transaction.
pub async fn resolve_preverified(
    client: &mut Client,
    verified_subject: &str,
    verified_session_id: &str,
    requested_room: Option<i64>,
) -> Result<ResolvedSession, ResolveError> {
    if !non_nil_uuid(verified_subject)
        || !non_nil_uuid(verified_session_id)
        || requested_room.is_some_and(|id| !(1..=9_007_199_254_740_991).contains(&id))
    {
        return Err(ResolveError::Denied);
    }
    let tx = client
        .build_transaction()
        .read_only(true)
        .start()
        .await
        .map_err(|_| ResolveError::Unavailable)?;
    let result = async {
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
    .await;
    tx.rollback().await.map_err(|_| ResolveError::Unavailable)?;
    result
}
