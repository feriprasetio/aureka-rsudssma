//! Native document ingestion and knowledge retrieval candidates.
//! All input document bytes and provider calls belong to a trusted worker.
use super::governance_rpc::{Caller, me};
use super::system_capabilities::{can_manage_controlled_documents, can_process_spo};
use super::*;
async fn version_scope(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    version: Uuid,
) -> Result<()> {
    let room = sqlx::query_scalar::<_, Option<i64>>(
        "SELECT d.owner_room_id FROM aureka_system.controlled_document_versions v
        JOIN aureka_system.controlled_documents d ON d.id=v.document_id WHERE v.id=$1::text::uuid
        AND d.status<>'retired' FOR SHARE OF d",
    )
    .bind(version.to_string())
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(RpcError::Forbidden)?;
    if let Some(room) = room {
        room_access(tx, actor, &c.role, c.primary, room).await?;
    } else if !can_process_spo(&c.role) {
        return Err(RpcError::Forbidden);
    }
    Ok(())
}
fn parse(raw: String) -> Result<Value> {
    serde_json::from_str(&raw).map_err(|_| RpcError::Database)
}
impl QualityRepository {
    /// Explicit enqueue operation for a newly registered immutable version.
    /// Existing active or completed jobs are not reset by a repeated request.
    pub async fn enqueue_document_knowledge_ingestion(
        &self,
        actor: Uuid,
        version: Uuid,
    ) -> Result<Uuid> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !can_manage_controlled_documents(&c.role) {
            return Err(RpcError::Forbidden);
        }
        version_scope(&mut tx, actor, &c, version).await?;
        let key = sqlx::query_scalar::<_, String>(
            "INSERT INTO aureka_system.knowledge_ingestion_jobs(document_version_id)
            VALUES($1::text::uuid) ON CONFLICT(document_version_id) DO NOTHING RETURNING id::text",
        )
        .bind(version.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        let key=match key{Some(s)=>s,None=>sqlx::query_scalar::<_,String>("SELECT id::text FROM aureka_system.knowledge_ingestion_jobs WHERE document_version_id=$1::text::uuid")
            .bind(version.to_string()).fetch_one(&mut *tx).await?};
        tx.commit().await?;
        Uuid::parse_str(&key).map_err(|_| RpcError::Database)
    }
    /// Claims are fenced by the job attempt and a server-generated operation
    /// ID. Expired workers must never publish chunks after reassignment.
    pub async fn claim_document_ingestion_job(
        &self,
        actor: Uuid,
        version: Uuid,
        operation: Uuid,
    ) -> Result<Value> {
        if operation.is_nil() {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !can_process_spo(&c.role) {
            return Err(RpcError::Forbidden);
        }
        version_scope(&mut tx, actor, &c, version).await?;
        let raw=sqlx::query_scalar::<_,String>("WITH candidate AS (
            SELECT id FROM aureka_system.knowledge_ingestion_jobs WHERE document_version_id=$1::text::uuid
            AND attempts<max_attempts AND available_at<=now() AND (status IN ('queued','failed')
            OR (status='processing' AND locked_at<now()-interval '10 minutes')) FOR UPDATE SKIP LOCKED
        ) UPDATE aureka_system.knowledge_ingestion_jobs j SET status='processing',attempts=j.attempts+1,locked_at=now(),
            locked_by=$2,last_error=NULL,updated_at=now() FROM candidate c WHERE j.id=c.id
            RETURNING jsonb_build_object('claimed',true,'job_id',j.id,'attempts',j.attempts,'max_attempts',j.max_attempts,
            'locked_at',j.locked_at,'operation_id',$3::text)::text")
            .bind(version.to_string()).bind(format!("{actor}:{operation}")).bind(operation.to_string()).fetch_optional(&mut *tx).await?;
        let Some(raw) = raw else {
            tx.commit().await?;
            return Ok(
                serde_json::json!({"claimed":false,"reason":"not_available_or_already_claimed"}),
            );
        };
        if sqlx::query("UPDATE aureka_system.controlled_document_versions SET analysis_status='processing',analysis_error=NULL WHERE id=$1::text::uuid")
            .bind(version.to_string()).execute(&mut *tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
    /// Trusted worker only. An old attempt cannot complete a newer claim.
    pub async fn finish_document_ingestion_failure(
        &self,
        actor: Uuid,
        version: Uuid,
        operation: Uuid,
        attempt: i32,
    ) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !can_process_spo(&c.role) {
            return Err(RpcError::Forbidden);
        }
        version_scope(&mut tx, actor, &c, version).await?;
        if sqlx::query("UPDATE aureka_system.knowledge_ingestion_jobs SET status='failed',last_error='ingestion_failed',
            available_at=now()+interval '1 minute',locked_at=NULL,locked_by=NULL,updated_at=now()
            WHERE document_version_id=$1::text::uuid AND status='processing' AND attempts=$2 AND locked_by=$3")
            .bind(version.to_string()).bind(attempt).bind(format!("{actor}:{operation}")).execute(&mut *tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
        sqlx::query("UPDATE aureka_system.controlled_document_versions SET analysis_status='failed',analysis_error='ingestion_failed' WHERE id=$1::text::uuid")
            .bind(version.to_string()).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }
    /// Internal retrieval only. Require active published version, completed
    /// analysis, allowed room and a bounded embedding; no caller-supplied SQL.
    pub async fn search_knowledge_hybrid(
        &self,
        actor: Uuid,
        query: &str,
        embedding: Option<Vec<f32>>,
        room: Option<i64>,
        limit: i64,
    ) -> Result<Value> {
        if query.chars().count() > 2000
            || !(1..=30).contains(&limit)
            || embedding.as_ref().is_some_and(|v| {
                v.len() != 768 || v.iter().any(|n| !n.is_finite()) || v.iter().all(|n| *n == 0.0)
            })
        {
            return Err(RpcError::Invalid);
        }
        if query.trim().is_empty() && embedding.is_none() {
            return Ok(serde_json::json!([]));
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !can_process_spo(&c.role) {
            return Err(RpcError::Forbidden);
        }
        let rooms = super::canonical_encounter::scoped_rooms(&mut tx, actor, &c, room).await?;
        let vector = embedding.map(|v| {
            format!(
                "[{}]",
                v.iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            )
        });
        let raw=sqlx::query_scalar::<_,String>(r#"WITH visible AS MATERIALIZED(
            SELECT k.*,d.document_code,d.title document_title,v.version_no FROM aureka_system.knowledge_chunks k
            JOIN aureka_system.controlled_documents d ON d.id=k.document_id
            JOIN aureka_system.controlled_document_versions v ON v.id=k.document_version_id AND v.document_id=d.id
            WHERE d.status='published' AND v.version_no=d.current_version AND v.analysis_status='completed'
            AND k.room_id IS NOT DISTINCT FROM d.owner_room_id AND (k.room_id IS NULL OR k.room_id=ANY($3::bigint[]))
        ), keyword AS (
            SELECT id,row_number() OVER(ORDER BY ts_rank_cd(search_vector,websearch_to_tsquery('simple',$1)) DESC,id) rank_no
            FROM visible WHERE btrim($1)<>'' AND search_vector@@websearch_to_tsquery('simple',$1)
            ORDER BY rank_no LIMIT $4*3
        ), semantic AS (
            SELECT id,row_number() OVER(ORDER BY embedding OPERATOR(extensions.<=>) $2::text::extensions.vector,id) rank_no
            FROM visible WHERE $2::text IS NOT NULL AND embedding IS NOT NULL ORDER BY rank_no LIMIT $4*3
        ), fused AS(
            SELECT coalesce(k.id,s.id) id,coalesce(1.0/(60+k.rank_no),0)+coalesce(1.0/(60+s.rank_no),0) score
            FROM keyword k FULL JOIN semantic s ON s.id=k.id
        ), result AS(
            SELECT v.id chunk_id,v.document_id,v.document_version_id,v.document_code,v.document_title,v.chunk_no,
            v.content,v.version_no source_version,f.score FROM fused f JOIN visible v ON v.id=f.id
            ORDER BY f.score DESC,v.id LIMIT $4
        ) SELECT coalesce(jsonb_agg(to_jsonb(r) ORDER BY score DESC,chunk_id),'[]'::jsonb)::text FROM result r"#)
            .bind(query).bind(vector).bind(rooms).bind(limit).fetch_one(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
}

const EMBEDDING_MODEL: &str = "gemini-embedding-2";
const EMBEDDING_DIMENSIONS: usize = 768;
const MAX_EXTRACTED: usize = 500000;
const MAX_CHUNKS: usize = 120;
fn chunks(input: &str) -> Result<Vec<String>> {
    if input.chars().count() > MAX_EXTRACTED || input.contains('\0') {
        return Err(RpcError::Invalid);
    }
    let clean = input.replace("\r\n", "\n").replace('\r', "\n");
    let clean = clean
        .lines()
        .map(|s| s.trim_end_matches([' ', '\t']))
        .collect::<Vec<_>>()
        .join("\n");
    let chars: Vec<char> = clean.trim().chars().collect();
    let mut out = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        if out.len() == MAX_CHUNKS {
            return Err(RpcError::Invalid);
        }
        let mut end = (start + 3500).min(chars.len());
        if end < chars.len() {
            if let Some(n) = chars[start + 1800..end].iter().rposition(|x| *x == '\n') {
                end = start + 1800 + n;
            }
        }
        let value = chars[start..end].iter().collect::<String>();
        let value = value.trim();
        if value.chars().count() >= 30 {
            out.push(value.to_owned());
        }
        if end == chars.len() {
            break;
        }
        start = (end.saturating_sub(350)).max(start + 1);
    }
    if out.is_empty() {
        return Err(RpcError::Invalid);
    }
    Ok(out)
}
async fn embed(
    client: &reqwest::Client,
    key: &str,
    title: &str,
    code: &str,
    parts: &[String],
) -> Result<Vec<Vec<f32>>> {
    let mut result = Vec::with_capacity(parts.len());
    for (offset, page) in parts.chunks(16).enumerate() {
        let requests=page.iter().enumerate().map(|(i,s)|serde_json::json!({
            "model":format!("models/{EMBEDDING_MODEL}"),
            "content":{"parts":[{"text":format!("title: {title}\ndocument_code: {code}\nchunk: {}\ncontent:\n{s}",offset*16+i+1)}]},
            "outputDimensionality":EMBEDDING_DIMENSIONS
        })).collect::<Vec<_>>();
        let mut response=client.post("https://generativelanguage.googleapis.com/v1beta/models/gemini-embedding-2:batchEmbedContents")
            .header("x-goog-api-key",key).json(&serde_json::json!({"requests":requests})).send().await.map_err(|_|RpcError::Database)?;
        if !response.status().is_success()
            || response.content_length().is_some_and(|n| n > 1_000_000)
        {
            return Err(RpcError::Database);
        }
        let mut bytes = Vec::new();
        while let Some(part) = response.chunk().await.map_err(|_| RpcError::Database)? {
            if bytes
                .len()
                .checked_add(part.len())
                .is_none_or(|n| n > 1_000_000)
            {
                return Err(RpcError::Database);
            }
            bytes.extend_from_slice(&part);
        }
        let body: Value = serde_json::from_slice(&bytes).map_err(|_| RpcError::Database)?;
        let embeddings = body["embeddings"]
            .as_array()
            .filter(|v| v.len() == page.len())
            .ok_or(RpcError::Database)?;
        for item in embeddings {
            let vector: Vec<f32> =
                serde_json::from_value(item["values"].clone()).map_err(|_| RpcError::Database)?;
            if vector.len() != EMBEDDING_DIMENSIONS
                || vector.iter().any(|v| !v.is_finite())
                || vector.iter().all(|v| *v == 0.0)
            {
                return Err(RpcError::Database);
            }
            result.push(vector);
        }
    }
    Ok(result)
}
impl QualityRepository {
    /// A replacement for aureka-document-ingest. No files, only reviewed text.
    /// Provider use is blocked unless an independent approval binds the exact
    /// text and metadata digest to the approved provider/model. Internal worker
    /// only; this method is not registered as a public or client-callable route.
    pub(crate) async fn ingest_reviewed_document(
        &self,
        actor: Uuid,
        version: Uuid,
        operation: Uuid,
        gemini_key: &str,
    ) -> Result<Value> {
        if operation.is_nil() || version.is_nil() || gemini_key.is_empty() {
            return Err(RpcError::Invalid);
        }
        if std::env::var("AUREKA_ALLOW_APPROVED_DOCUMENT_EMBEDDING")
            .ok()
            .as_deref()
            != Some("1")
        {
            return Err(RpcError::Forbidden);
        }
        if self
            .consume_user_rate_limit(actor, "document_ingest")
            .await?
        {
            return Err(RpcError::Conflict);
        }
        let claim = self
            .claim_document_ingestion_job(actor, version, operation)
            .await?;
        if claim["claimed"] != true {
            return Err(RpcError::Conflict);
        }
        let attempt = claim["attempts"]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or(RpcError::Database)?;
        let outcome = self
            .ingest_claimed(actor, version, operation, attempt, gemini_key)
            .await;
        if outcome.is_err() {
            let _ = self
                .finish_document_ingestion_failure(actor, version, operation, attempt)
                .await;
        }
        outcome
    }
    async fn ingest_claimed(
        &self,
        actor: Uuid,
        version: Uuid,
        operation: Uuid,
        attempt: i32,
        gemini_key: &str,
    ) -> Result<Value> {
        let owner = format!("{actor}:{operation}");
        // Read only an explicitly approved, content-bound version; no provider
        // request occurs while a DB transaction is held.
        let (document, title, code, room, text, digest) = {
            let mut tx = self.pool.begin().await?;
            let c = me(&mut tx, actor).await?;
            if !can_process_spo(&c.role) {
                return Err(RpcError::Forbidden);
            }
            version_scope(&mut tx, actor, &c, version).await?;
            let row=sqlx::query_as::<_,(String,String,String,Option<i64>,String,String)>("SELECT d.id::text,d.title,d.document_code,d.owner_room_id,
                v.extracted_text,a.content_sha256 FROM aureka_system.controlled_document_versions v
                JOIN aureka_system.controlled_documents d ON d.id=v.document_id
                JOIN aureka_system.knowledge_ingestion_jobs j ON j.document_version_id=v.id
                JOIN aureka_system.document_embedding_approvals a ON a.version_id=v.id
                WHERE v.id=$1::text::uuid AND j.status='processing' AND j.attempts=$2 AND j.locked_by=$3
                AND j.locked_at>now()-interval '10 minutes' AND a.revoked_at IS NULL AND a.approved_by<>$4::text::uuid
                AND a.model='gemini-embedding-2'
                AND a.content_sha256=encode(sha256(convert_to(jsonb_build_array(v.extracted_text,d.title,d.document_code,d.owner_room_id)::text,'UTF8')),'hex')
                AND length(v.extracted_text) BETWEEN 30 AND 500000")
                .bind(version.to_string()).bind(attempt).bind(&owner).bind(actor.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
            tx.commit().await?;
            row
        };
        let parts = chunks(&text)?;
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .map_err(|_| RpcError::Database)?;
        let vectors = embed(&client, gemini_key, &title, &code, &parts).await?;
        if vectors.len() != parts.len() {
            return Err(RpcError::Database);
        }
        // Fenced commit: old attempts cannot overwrite a newer successful run.
        // Keep previous chunks until all new vectors are ready.
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !can_process_spo(&c.role) {
            return Err(RpcError::Forbidden);
        }
        version_scope(&mut tx, actor, &c, version).await?;
        let valid=sqlx::query_scalar::<_,String>("SELECT j.id::text FROM aureka_system.knowledge_ingestion_jobs j
            JOIN aureka_system.controlled_document_versions v ON v.id=j.document_version_id
            JOIN aureka_system.controlled_documents d ON d.id=v.document_id
            JOIN aureka_system.document_embedding_approvals a ON a.version_id=v.id
            WHERE v.id=$1::text::uuid AND j.status='processing' AND j.attempts=$2 AND j.locked_by=$3
            AND j.locked_at>now()-interval '10 minutes' AND a.revoked_at IS NULL AND a.approved_by<>$4::text::uuid
            AND a.model='gemini-embedding-2' AND a.content_sha256=$5 AND a.content_sha256=
            encode(sha256(convert_to(jsonb_build_array(v.extracted_text,d.title,d.document_code,d.owner_room_id)::text,'UTF8')),'hex')
            FOR UPDATE OF j,v FOR SHARE OF a,d")
            .bind(version.to_string()).bind(attempt).bind(&owner).bind(actor.to_string()).bind(&digest).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        sqlx::query(
            "DELETE FROM aureka_system.knowledge_chunks WHERE document_version_id=$1::text::uuid",
        )
        .bind(version.to_string())
        .execute(&mut *tx)
        .await?;
        for (i, (part, vector)) in parts.iter().zip(vectors).enumerate() {
            let vector = format!(
                "[{}]",
                vector
                    .iter()
                    .map(|v| v.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            );
            sqlx::query("INSERT INTO aureka_system.knowledge_chunks(document_id,document_version_id,chunk_no,title,content,embedding,embedding_model,room_id,metadata)
                VALUES($1::text::uuid,$2::text::uuid,$3,$4,$5,$6::text::extensions.vector,$7,$8,$9::text::jsonb)")
                .bind(&document).bind(version.to_string()).bind((i+1) as i32).bind(&title).bind(part).bind(vector).bind(EMBEDDING_MODEL)
                .bind(room).bind(serde_json::json!({"document_code":code,"chunk_index":i+1,"chunk_total":parts.len()}).to_string()).execute(&mut *tx).await?;
        }
        let analysis = serde_json::json!({"extraction_method":"aureka-browser-structured-text","embedding_model":EMBEDDING_MODEL,
            "embedding_dimensions":EMBEDDING_DIMENSIONS,"chunk_count":parts.len(),"truncated":false,"extracted_characters":text.chars().count()});
        let sections = parts
            .iter()
            .enumerate()
            .map(|(i, s)| serde_json::json!({"chunk_no":i,"characters":s.chars().count()}))
            .collect::<Vec<_>>();
        sqlx::query("UPDATE aureka_system.controlled_document_versions SET structured_sections=$2::text::jsonb,ai_analysis=$3::text::jsonb,
            analysis_status='completed',analysis_model=$4,analysis_error=NULL WHERE id=$1::text::uuid")
            .bind(version.to_string()).bind(serde_json::to_string(&sections).map_err(|_|RpcError::Database)?).bind(analysis.to_string())
            .bind(format!("aureka-browser-structured-text + {EMBEDDING_MODEL}")).execute(&mut *tx).await?;
        if sqlx::query("UPDATE aureka_system.knowledge_ingestion_jobs SET status='completed',locked_at=NULL,locked_by=NULL,last_error=NULL,updated_at=now()
            WHERE id=$1::text::uuid AND attempts=$2 AND locked_by=$3 AND status='processing'")
            .bind(valid).bind(attempt).bind(owner).execute(&mut *tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
        tx.commit().await?;
        Ok(
            serde_json::json!({"success":true,"document_version_id":version,"document_code":code,"chunk_count":parts.len(),"embedding_model":EMBEDDING_MODEL,"embedding_dimensions":EMBEDDING_DIMENSIONS,"truncated":false}),
        )
    }
}
