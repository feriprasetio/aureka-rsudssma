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

/// Native opaque session resolver, in the same transaction as business reads.
/// No client-provided actor/session UUID or fallback to legacy JWT.
pub(crate) async fn resolve_opaque_in_tx(
    tx: &Transaction<'_>,
    token: &str,
    requested_room: Option<i64>,
) -> Result<ResolvedSession, ResolveError> {
    if token.len() != 64
        || !token
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        || requested_room.is_some_and(|r| !(1..=9_007_199_254_740_991).contains(&r))
    {
        return Err(ResolveError::Denied);
    }
    tx.batch_execute(include_str!("clear_probe_context.sql"))
        .await
        .map_err(|_| ResolveError::Unavailable)?;
    let safe=tx.query_one("SELECT current_user='aureka_native_quality_runtime' AND NOT r.rolsuper AND NOT r.rolbypassrls AND NOT r.rolcreaterole
        AND (SELECT count(*)=7 AND bool_and(c.relrowsecurity AND c.relforcerowsecurity AND NOT pg_has_role(current_user,c.relowner,'MEMBER'))
        FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE (n.nspname,c.relname) IN
        (('aureka_auth','auth_users'),('aureka_auth','access_sessions'),('aureka_system','user_profiles'),
        ('aureka_system','app_roles'),('aureka_system','user_room_assignments'),('public','master_rooms'),('aureka_governance','role_permissions')))
        FROM pg_roles r WHERE r.rolname=current_user",&[]).await.map_err(|_|ResolveError::Unavailable)?;
    if safe.try_get::<_, bool>(0).ok() != Some(true) {
        return Err(ResolveError::Unavailable);
    }
    tx.query_one(
        "SELECT set_config('app.current_access_digest',encode(sha256(convert_to($1,'UTF8')),'hex'),true)",
        &[&token],
    )
    .await
    .map_err(|_| ResolveError::Unavailable)?;
    let row=tx.query_opt("SELECT s.user_id::text,s.id::text,r.code,p.primary_room_id,p.must_change_password
        FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id
        JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
        WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL
        AND s.created_at<=statement_timestamp() AND s.expires_at>statement_timestamp() AND u.disabled_at IS NULL
        AND p.is_active AND p.deactivated_at IS NULL AND r.is_active",&[&token])
        .await.map_err(|_|ResolveError::Unavailable)?.ok_or(ResolveError::Denied)?;
    let subject: String = row.try_get(0).map_err(|_| ResolveError::Unavailable)?;
    let session_id: String = row.try_get(1).map_err(|_| ResolveError::Unavailable)?;
    let role: String = row.try_get(2).map_err(|_| ResolveError::Unavailable)?;
    let primary: Option<i64> = row.try_get(3).map_err(|_| ResolveError::Unavailable)?;
    let rotation: bool = row.try_get(4).map_err(|_| ResolveError::Unavailable)?;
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
        return Err(ResolveError::Denied);
    }
    let unit = requested_room.map_or_else(String::new, |v| v.to_string());
    tx.query_one("SELECT set_config('app.current_user_id',$1,true),set_config('app.current_session_id',$2,true),set_config('app.current_unit_id',$3,true)",
        &[&subject,&session_id,&unit]).await.map_err(|_|ResolveError::Unavailable)?;
    let quality_room = if !rotation {
        if let Some(room) = requested_room {
            let allowed=tx.query_one("SELECT EXISTS(SELECT 1 FROM public.master_rooms m WHERE m.id=$1 AND m.is_active AND
                ($2 IN ('ADMIN','PMKP') OR m.id=$3 OR EXISTS(SELECT 1 FROM aureka_system.user_room_assignments a
                WHERE a.user_id=$4::text::uuid AND a.room_id=m.id AND a.is_active)))
                AND EXISTS(SELECT 1 FROM aureka_governance.role_permissions p WHERE p.role_code=$2 AND p.permission='quality.read.aggregate' AND p.granted)",
                &[&room,&role,&primary,&subject]).await.map_err(|_|ResolveError::Unavailable)?;
            if allowed.try_get::<_, bool>(0).ok() == Some(true) {
                Some(room)
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };
    Ok(ResolvedSession {
        role,
        primary_room_id: primary,
        must_change_password: rotation,
        quality_room,
    })
}
