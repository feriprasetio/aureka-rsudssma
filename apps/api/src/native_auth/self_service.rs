//! Native self-service profile RPC candidates. A caller cannot choose an
//! unrelated primary room; role and assignment management is administrative.
use super::*;

async fn lock_self(
    tx: &mut Transaction<'_, Postgres>,
    token: &str,
) -> Result<(String, Option<i64>)> {
    if !token_valid(token) {
        return Err(NativeAuthError::Unauthenticated);
    }
    Ok(sqlx::query_as::<_,(String,Option<i64>)>(
        "SELECT p.user_id::text,p.primary_room_id FROM aureka_auth.access_sessions s
        JOIN aureka_auth.auth_users u ON u.id=s.user_id
        JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
        WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now()
        AND s.created_at<=now() AND u.disabled_at IS NULL AND p.is_active AND p.deactivated_at IS NULL AND r.is_active
        AND NOT p.must_change_password FOR UPDATE OF p FOR SHARE OF s,u,r")
        .bind(token).fetch_optional(&mut **tx).await?.ok_or(NativeAuthError::Unauthenticated)?)
}

impl NativeAuth {
    pub async fn set_my_username(&self, token: &str, raw: &str) -> Result<String> {
        let normalized = aureka_engine::catalog_rules::normalize_username(Some(raw))
            .ok_or(NativeAuthError::Invalid)?;
        let normalized = username(&normalized)?;
        let mut tx = self.pool.begin().await?;
        let (user, _) = lock_self(&mut tx, token).await?;
        sqlx::query("UPDATE aureka_system.user_profiles SET username=$2,updated_at=now() WHERE user_id=$1::text::uuid")
            .bind(&user).bind(&normalized).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(normalized)
    }

    pub async fn sync_my_email(&self, token: &str) -> Result<Option<String>> {
        let mut tx = self.pool.begin().await?;
        let (user, _) = lock_self(&mut tx, token).await?;
        let changed=sqlx::query_scalar::<_,Option<String>>("UPDATE aureka_system.user_profiles p
            SET email=u.email,updated_at=now() FROM aureka_auth.auth_users u
            WHERE p.user_id=$1::text::uuid AND u.id=p.user_id AND p.email IS DISTINCT FROM u.email RETURNING p.email")
            .bind(user).fetch_optional(&mut *tx).await?.flatten();
        tx.commit().await?;
        Ok(changed)
    }

    /// Unlike the source, changing primary_room_id cannot grant a new room.
    pub async fn update_my_profile(
        &self,
        token: &str,
        full_name: &str,
        room: Option<i64>,
    ) -> Result<bool> {
        let name = full_name.trim_matches(' ');
        if !(1..=255).contains(&name.chars().count()) || room.is_some_and(|r| r <= 0) {
            return Err(NativeAuthError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let (user, old_room) = lock_self(&mut tx, token).await?;
        if let Some(room) = room {
            let active = sqlx::query_scalar::<_, i64>(
                "SELECT id FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
            )
            .bind(room)
            .fetch_optional(&mut *tx)
            .await?;
            if active.is_none() {
                return Err(NativeAuthError::Forbidden);
            }
            if old_room != Some(room) {
                let assignment = sqlx::query_scalar::<_, String>(
                    "SELECT id::text FROM aureka_system.user_room_assignments
                    WHERE user_id=$1::text::uuid AND room_id=$2 AND is_active FOR SHARE",
                )
                .bind(&user)
                .bind(room)
                .fetch_optional(&mut *tx)
                .await?;
                if assignment.is_none() {
                    return Err(NativeAuthError::Forbidden);
                }
            }
        }
        sqlx::query("UPDATE aureka_system.user_profiles SET full_name=$2,primary_room_id=$3,updated_at=now()
            WHERE user_id=$1::text::uuid").bind(user).bind(name).bind(room).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(true)
    }
}
