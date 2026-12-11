//! Native NARA session repository candidates. Actor and generated assistant
//! response must be server-authenticated; no client-supplied trusted output.
use super::*;
fn session_ok(s: &str) -> Result<()> {
    if (8..=40).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    {
        Ok(())
    } else {
        Err(RpcError::Invalid)
    }
}
fn digest_ok(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn mime_ok(s: &str) -> bool {
    matches!(
        s,
        "text/csv"
            | "text/tab-separated-values"
            | "text/plain"
            | "application/json"
            | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
            | "application/pdf"
    )
}
fn body_ok(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= 50000
}
async fn session_lock(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    session: &str,
    allow_deleting: bool,
) -> Result<()> {
    let row = sqlx::query_scalar::<_, bool>(
        "SELECT deleting_at IS NOT NULL FROM public.nara_sessions
        WHERE user_id=$1::text::uuid AND id=$2 FOR UPDATE",
    )
    .bind(actor.to_string())
    .bind(session)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(RpcError::Forbidden)?;
    if row && !allow_deleting {
        return Err(RpcError::Conflict);
    }
    Ok(())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NaraTurn {
    pub session_id: String,
    pub turn_id: Uuid,
    pub module_slug: Option<String>,
    pub unit_scope: String,
    pub period_scope: String,
    pub question: String,
    pub answer: String,
    pub artifact: Option<Value>,
    pub engine: String,
    pub prompt_tokens: i32,
    pub completion_tokens: i32,
    pub saved_tokens: i32,
    pub attachment: Option<Value>,
    pub distilled_tokens: i32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NaraOriginal {
    pub session_id: String,
    pub turn_id: Uuid,
    pub file_name: String,
    pub file_hash: String,
    pub mime_type: String,
    pub original_bytes: i32,
}
impl QualityRepository {
    pub async fn nara_persist_turn(&self, actor: Uuid, p: NaraTurn) -> Result<()> {
        session_ok(&p.session_id)?;
        if p.turn_id.is_nil()
            || !body_ok(&p.question)
            || !body_ok(&p.answer)
            || p.engine.is_empty()
            || p.engine.len() > 80
            || p.unit_scope.len() > 200
            || p.period_scope.len() > 100
            || p.module_slug.as_ref().is_some_and(|s| s.len() > 100)
            || [
                p.prompt_tokens,
                p.completion_tokens,
                p.saved_tokens,
                p.distilled_tokens,
            ]
            .iter()
            .any(|n| *n < 0 || *n > 2_000_000)
            || p.attachment
                .as_ref()
                .is_some_and(|v| !v.is_object() || v.to_string().len() > 2_000_000)
            || p.artifact
                .as_ref()
                .is_some_and(|v| v.to_string().len() > 2_000_000)
            || (p.attachment.is_none() && p.distilled_tokens != 0)
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        actor_role(&mut tx, actor).await?;
        let who = actor.to_string();
        let turn = p.turn_id.to_string();
        sqlx::query(
            "INSERT INTO public.nara_sessions(user_id,id,title,module_slug,unit_scope,period_scope)
            VALUES($1::text::uuid,$2,left($3,80),$4,$5,$6) ON CONFLICT(user_id,id) DO NOTHING",
        )
        .bind(&who)
        .bind(&p.session_id)
        .bind(&p.question)
        .bind(&p.module_slug)
        .bind(&p.unit_scope)
        .bind(&p.period_scope)
        .execute(&mut *tx)
        .await?;
        session_lock(&mut tx, actor, &p.session_id, false).await?;
        let n=sqlx::query("INSERT INTO public.nara_messages(user_id,session_id,turn_id,role,content,prompt_tokens)
            VALUES($1::text::uuid,$2,$3::text::uuid,'user',$4,$5) ON CONFLICT(user_id,session_id,turn_id,role) DO NOTHING")
            .bind(&who).bind(&p.session_id).bind(&turn).bind(&p.question).bind(p.prompt_tokens).execute(&mut *tx).await?.rows_affected();
        if n == 0 {
            let same=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM public.nara_messages u JOIN public.nara_messages a
                ON a.user_id=u.user_id AND a.session_id=u.session_id AND a.turn_id=u.turn_id AND a.role='assistant'
                WHERE u.user_id=$1::text::uuid AND u.session_id=$2 AND u.turn_id=$3::text::uuid AND u.role='user'
                AND u.content=$4 AND a.content=$5 AND u.prompt_tokens=$6 AND a.completion_tokens=$7
                AND a.artifact_json IS NOT DISTINCT FROM $8::text::jsonb AND a.api_engine_used=$9)")
                .bind(&who).bind(&p.session_id).bind(&turn).bind(&p.question).bind(&p.answer).bind(p.prompt_tokens)
                .bind(p.completion_tokens).bind(p.artifact.as_ref().map(Value::to_string)).bind(&p.engine).fetch_one(&mut *tx).await?;
            if !same {
                return Err(RpcError::Conflict);
            }
            tx.commit().await?;
            return Ok(());
        }
        sqlx::query("INSERT INTO public.nara_messages(user_id,session_id,turn_id,role,content,artifact_json,api_engine_used,completion_tokens)
            VALUES($1::text::uuid,$2,$3::text::uuid,'assistant',$4,$5::text::jsonb,$6,$7)")
            .bind(&who).bind(&p.session_id).bind(&turn).bind(&p.answer).bind(p.artifact.as_ref().map(Value::to_string))
            .bind(&p.engine).bind(p.completion_tokens).execute(&mut *tx).await?;
        if let Some(attachment) = p.attachment {
            sqlx::query("INSERT INTO public.nara_attachments(user_id,session_id,turn_id,distilled_context,distilled_tokens)
                VALUES($1::text::uuid,$2,$3::text::uuid,$4::text::jsonb,$5)")
                .bind(&who).bind(&p.session_id).bind(&turn).bind(attachment.to_string()).bind(p.distilled_tokens).execute(&mut *tx).await?;
        }
        sqlx::query("UPDATE public.nara_sessions SET total_tokens_used=total_tokens_used+$3::bigint+$4,
            total_tokens_saved=total_tokens_saved+$5,updated_at=now() WHERE user_id=$1::text::uuid AND id=$2")
            .bind(&who).bind(&p.session_id).bind(p.prompt_tokens).bind(p.completion_tokens).bind(p.saved_tokens).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn nara_lookup_response(&self, actor: Uuid, key: &str) -> Result<Option<Value>> {
        if !digest_ok(key) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        actor_role(&mut tx, actor).await?;
        sqlx::query("DELETE FROM public.nara_response_cache WHERE user_id=$1::text::uuid AND expires_at<=now()")
            .bind(actor.to_string()).execute(&mut *tx).await?;
        let raw=sqlx::query_scalar::<_,String>("UPDATE public.nara_response_cache c SET hit_count=hit_count+1
            WHERE user_id=$1::text::uuid AND cache_key=$2 AND expires_at>now()
            RETURNING jsonb_build_object('response_text',response_text,'artifact_json',artifact_json,'saved_tokens',saved_tokens,'hit_count',hit_count)::text")
            .bind(actor.to_string()).bind(key).fetch_optional(&mut *tx).await?;
        let result = raw
            .map(|s| serde_json::from_str(&s).map_err(|_| RpcError::Database))
            .transpose()?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn nara_reserve_original(
        &self,
        actor: Uuid,
        p: NaraOriginal,
    ) -> Result<Option<String>> {
        session_ok(&p.session_id)?;
        if p.turn_id.is_nil()
            || !digest_ok(&p.file_hash)
            || !mime_ok(&p.mime_type)
            || !(1..=5242880).contains(&p.original_bytes)
            || !(1..=160).contains(&p.file_name.chars().count())
            || p.file_name.chars().any(char::is_control)
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        actor_role(&mut tx, actor).await?;
        session_lock(&mut tx, actor, &p.session_id, false).await?;
        let path = format!("{}/{}/{}/{}", actor, p.session_id, p.turn_id, p.file_hash);
        let saved=sqlx::query_scalar::<_,String>("UPDATE public.nara_attachments SET file_name=$4,file_hash=$5,mime_type=$6,original_bytes=$7,storage_path=$8
            WHERE user_id=$1::text::uuid AND session_id=$2 AND turn_id=$3::text::uuid AND
            (storage_path IS NULL OR (file_name,file_hash,mime_type,original_bytes,storage_path)=($4,$5,$6,$7,$8))
            RETURNING storage_path").bind(actor.to_string()).bind(&p.session_id).bind(p.turn_id.to_string())
            .bind(p.file_name).bind(p.file_hash).bind(p.mime_type).bind(p.original_bytes).bind(&path).fetch_optional(&mut *tx).await?;
        if saved.is_some() {
            sqlx::query("INSERT INTO public.nara_original_lifecycle(user_id,session_id,turn_id,storage_path)
                VALUES($1::text::uuid,$2,$3::text::uuid,$4) ON CONFLICT(user_id,session_id,turn_id) DO NOTHING")
                .bind(actor.to_string()).bind(&p.session_id).bind(p.turn_id.to_string()).bind(&path).execute(&mut *tx).await?;
            let valid=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM public.nara_original_lifecycle
                WHERE user_id=$1::text::uuid AND session_id=$2 AND turn_id=$3::text::uuid AND storage_path=$4 AND state IN ('reserved','uploading','stored'))")
                .bind(actor.to_string()).bind(&p.session_id).bind(p.turn_id.to_string()).bind(&path).fetch_one(&mut *tx).await?;
            if !valid {
                return Err(RpcError::Conflict);
            }
        }
        tx.commit().await?;
        Ok(saved)
    }
    pub async fn nara_can_write_original(&self, actor: Uuid, path: &str) -> Result<bool> {
        if path.len() > 200 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        actor_role(&mut tx, actor).await?;
        let allowed=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM public.nara_original_lifecycle l JOIN public.nara_sessions s
            ON s.user_id=l.user_id AND s.id=l.session_id WHERE l.user_id=$1::text::uuid AND l.storage_path=$2
            AND l.state='reserved' AND s.deleting_at IS NULL)").bind(actor.to_string()).bind(path).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        Ok(allowed)
    }
    /// Only the trusted object-service adapter may claim and finish uploads.
    /// R2 upload must match the reserved digest/byte count; never issue a
    /// reusable presigned write URL which could outlive session deletion.
    pub async fn claim_nara_upload(
        &self,
        actor: Uuid,
        session: &str,
        path: &str,
        operation: Uuid,
    ) -> Result<Value> {
        session_ok(session)?;
        if operation.is_nil() {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        actor_role(&mut tx, actor).await?;
        session_lock(&mut tx, actor, session, false).await?;
        let raw=sqlx::query_scalar::<_,String>("UPDATE public.nara_original_lifecycle l SET state='uploading',operation_id=$4::text::uuid,updated_at=now()
            FROM public.nara_attachments a WHERE l.user_id=$1::text::uuid AND l.session_id=$2 AND l.storage_path=$3
            AND l.state='reserved' AND (a.user_id,a.session_id,a.turn_id)=(l.user_id,l.session_id,l.turn_id)
            RETURNING jsonb_build_object('path',l.storage_path,'sha256',a.file_hash,'bytes',a.original_bytes,'mime',a.mime_type)::text")
            .bind(actor.to_string()).bind(session).bind(path).bind(operation.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn finish_nara_upload(
        &self,
        actor: Uuid,
        session: &str,
        path: &str,
        operation: Uuid,
    ) -> Result<()> {
        session_ok(session)?;
        let mut tx = self.pool.begin().await?;
        actor_role(&mut tx, actor).await?;
        session_lock(&mut tx, actor, session, true).await?;
        if sqlx::query("UPDATE public.nara_original_lifecycle SET state='stored',operation_id=NULL,updated_at=now()
            WHERE user_id=$1::text::uuid AND session_id=$2 AND storage_path=$3 AND state='uploading' AND operation_id=$4::text::uuid")
            .bind(actor.to_string()).bind(session).bind(path).bind(operation.to_string()).execute(&mut *tx).await?.rows_affected()!=1{
            return Err(RpcError::Conflict);}
        tx.commit().await?;
        Ok(())
    }
    pub async fn nara_list_originals(&self, actor: Uuid, session: &str) -> Result<Value> {
        session_ok(session)?;
        let mut tx = self.pool.begin().await?;
        actor_role(&mut tx, actor).await?;
        session_lock(&mut tx, actor, session, false).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(jsonb_build_object('file_name',a.file_name,'storage_path',l.storage_path)
            ORDER BY l.updated_at DESC),'[]'::jsonb)::text FROM public.nara_original_lifecycle l JOIN public.nara_attachments a
            USING(user_id,session_id,turn_id) WHERE l.user_id=$1::text::uuid AND l.session_id=$2 AND l.state='stored'")
            .bind(actor.to_string()).bind(session).fetch_one(&mut *tx).await?;
        let result = serde_json::from_str(&raw).map_err(|_| RpcError::Database)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn nara_prepare_session_delete(
        &self,
        actor: Uuid,
        session: &str,
    ) -> Result<Vec<String>> {
        session_ok(session)?;
        let mut tx = self.pool.begin().await?;
        actor_role(&mut tx, actor).await?;
        session_lock(&mut tx, actor, session, true).await?;
        if sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM public.nara_original_lifecycle WHERE user_id=$1::text::uuid AND session_id=$2 AND state='uploading')")
            .bind(actor.to_string()).bind(session).fetch_one(&mut *tx).await?{return Err(RpcError::Conflict);}
        sqlx::query("UPDATE public.nara_sessions SET deleting_at=coalesce(deleting_at,now()) WHERE user_id=$1::text::uuid AND id=$2")
            .bind(actor.to_string()).bind(session).execute(&mut *tx).await?;
        let paths=sqlx::query_scalar::<_,String>("SELECT storage_path FROM public.nara_original_lifecycle
            WHERE user_id=$1::text::uuid AND session_id=$2 AND state<>'deleted' ORDER BY storage_path")
            .bind(actor.to_string()).bind(session).fetch_all(&mut *tx).await?;
        tx.commit().await?;
        Ok(paths)
    }
    /// Internal R2 deletion claim. Retrying uses the same operation UUID.
    pub async fn claim_nara_delete(
        &self,
        actor: Uuid,
        session: &str,
        path: &str,
        operation: Uuid,
    ) -> Result<()> {
        session_ok(session)?;
        if operation.is_nil() {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        actor_role(&mut tx, actor).await?;
        session_lock(&mut tx, actor, session, true).await?;
        if sqlx::query("UPDATE public.nara_original_lifecycle l SET state='deleting',operation_id=$4::text::uuid,updated_at=now()
            WHERE user_id=$1::text::uuid AND session_id=$2 AND storage_path=$3
            AND (state IN ('reserved','stored') OR (state='deleting' AND operation_id=$4::text::uuid))
            AND EXISTS(SELECT 1 FROM public.nara_sessions s WHERE s.user_id=l.user_id AND s.id=l.session_id AND s.deleting_at IS NOT NULL)")
            .bind(actor.to_string()).bind(session).bind(path).bind(operation.to_string()).execute(&mut *tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
        tx.commit().await?;
        Ok(())
    }
    /// Call only after the trusted R2 service has confirmed object deletion.
    pub async fn finish_nara_delete(
        &self,
        actor: Uuid,
        session: &str,
        path: &str,
        operation: Uuid,
    ) -> Result<()> {
        session_ok(session)?;
        let mut tx = self.pool.begin().await?;
        actor_role(&mut tx, actor).await?;
        session_lock(&mut tx, actor, session, true).await?;
        if sqlx::query("UPDATE public.nara_original_lifecycle SET state='deleted',operation_id=NULL,updated_at=now()
            WHERE user_id=$1::text::uuid AND session_id=$2 AND storage_path=$3 AND state='deleting' AND operation_id=$4::text::uuid")
            .bind(actor.to_string()).bind(session).bind(path).bind(operation.to_string()).execute(&mut *tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
        tx.commit().await?;
        Ok(())
    }
    pub async fn nara_delete_session(&self, actor: Uuid, session: &str) -> Result<()> {
        session_ok(session)?;
        let mut tx = self.pool.begin().await?;
        actor_role(&mut tx, actor).await?;
        session_lock(&mut tx, actor, session, true).await?;
        let unsafe_original=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM public.nara_attachments a
            LEFT JOIN public.nara_original_lifecycle l USING(user_id,session_id,turn_id)
            WHERE a.user_id=$1::text::uuid AND a.session_id=$2 AND a.storage_path IS NOT NULL
            AND (l.state IS DISTINCT FROM 'deleted' OR l.storage_path IS DISTINCT FROM a.storage_path))")
            .bind(actor.to_string()).bind(session).fetch_one(&mut *tx).await?;
        if unsafe_original {
            return Err(RpcError::Conflict);
        }
        if sqlx::query("DELETE FROM public.nara_sessions WHERE user_id=$1::text::uuid AND id=$2 AND deleting_at IS NOT NULL")
            .bind(actor.to_string()).bind(session).execute(&mut *tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
        sqlx::query("DELETE FROM public.nara_response_cache WHERE user_id=$1::text::uuid")
            .bind(actor.to_string())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}
