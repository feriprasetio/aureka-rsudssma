//! Native administrative room RPC candidates. No routes or production grants.
//! Actor identity must originate from a verified server session.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomInput {
    pub id: Option<i64>,
    pub name: String,
    pub code: Option<String>,
    pub is_active: Option<bool>,
}

fn normalize_room_code(source: &str) -> String {
    let mut out = String::new();
    let mut separator = false;
    for c in source.chars() {
        if c.is_ascii_alphanumeric() {
            if separator {
                out.push('_');
                separator = false;
            }
            out.push(c.to_ascii_uppercase());
        } else {
            separator = true;
        }
        if out.len() >= 40 {
            break;
        }
    }
    let out = out.chars().take(40).collect::<String>();
    let out = out.trim_matches('_');
    if out.is_empty() {
        "UNIT".into()
    } else {
        out.into()
    }
}
fn parse_json(s: &str) -> Result<Value> {
    serde_json::from_str(s).map_err(|_| RpcError::Database)
}

async fn require_admin(tx: &mut Transaction<'_, Postgres>, actor: Uuid) -> Result<()> {
    let (role, _) = actor_role(tx, actor).await?;
    if role != "ADMIN" {
        return Err(RpcError::Forbidden);
    }
    Ok(())
}

impl QualityRepository {
    /// Native replacement for public.aureka_is_admin.
    pub async fn is_admin(&self, actor: Uuid) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let role = actor_role(&mut tx, actor).await;
        let result = match role {
            Ok((r, _)) => Ok(r == "ADMIN"),
            Err(RpcError::Forbidden) => Ok(false),
            Err(e) => Err(e),
        };
        tx.rollback().await?;
        result
    }

    pub async fn admin_list_rooms(&self, actor: Uuid) -> Result<Vec<Value>> {
        let mut tx = self.pool.begin().await?;
        require_admin(&mut tx, actor).await?;
        let rows = sqlx::query_scalar::<_, String>(
            "SELECT to_jsonb(r)::text FROM public.master_rooms r ORDER BY sort_order,id",
        )
        .fetch_all(&mut *tx)
        .await?;
        let result = rows
            .iter()
            .map(|s| parse_json(s))
            .collect::<Result<Vec<_>>>()?;
        tx.commit().await?;
        Ok(result)
    }

    pub async fn admin_save_room(&self, actor: Uuid, input: RoomInput) -> Result<Value> {
        let name = input.name.trim_matches(' ');
        if name.is_empty() || name.chars().count() > 255 || input.id.is_some_and(|id| id <= 0) {
            return Err(RpcError::Invalid);
        }
        let code = normalize_room_code(
            input
                .code
                .as_deref()
                .map(|s| s.trim_matches(' '))
                .filter(|s| !s.is_empty())
                .unwrap_or(name),
        );
        let mut tx = self.pool.begin().await?;
        require_admin(&mut tx, actor).await?;
        // Serialize sort-order allocation for concurrent inserts.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('aureka.master_rooms',0))")
            .execute(&mut *tx)
            .await?;
        let result = if let Some(id) = input.id {
            let old = sqlx::query_scalar::<_, String>(
                "SELECT name FROM public.master_rooms WHERE id=$1 FOR UPDATE",
            )
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(RpcError::Conflict)?;
            let row=sqlx::query_scalar::<_,String>("UPDATE public.master_rooms r SET name=$2,code=$3,
                is_active=coalesce($4,r.is_active),updated_at=now() WHERE id=$1 RETURNING to_jsonb(r)::text")
                .bind(id).bind(name).bind(&code).bind(input.is_active).fetch_one(&mut *tx).await?;
            if old != name {
                sqlx::query("UPDATE aureka_risk.risk_register SET unit_name=$2 WHERE unit_id=$1 AND unit_name=$3")
                    .bind(id).bind(name).bind(old).execute(&mut *tx).await?;
            }
            row
        } else {
            sqlx::query_scalar::<_, String>(
                "INSERT INTO public.master_rooms AS r(code,name,is_active,sort_order)
                VALUES($1,$2,$3,(SELECT coalesce(max(sort_order),0)+1 FROM public.master_rooms))
                RETURNING to_jsonb(r)::text",
            )
            .bind(&code)
            .bind(name)
            .bind(input.is_active.unwrap_or(true))
            .fetch_one(&mut *tx)
            .await?
        };
        let result = parse_json(&result)?;
        tx.commit().await?;
        Ok(result)
    }
}
