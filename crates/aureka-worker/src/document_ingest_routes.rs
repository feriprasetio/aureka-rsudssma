//! Native document ingestion route. Zero-file policy: only reviewed extracted
//! text may leave the database; no object reads, no uploaded binary data.
use crate::{
    nara_provider,
    native_auth::AuthError,
    native_auth_routes::{bounded_body, connect_binding, fail, respond, token},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_postgres::{Client, Transaction};
use worker::{Env, Method, Request, Response};
type R<T> = std::result::Result<T, AuthError>;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    document_version_id: String,
}
pub fn handles(p: &str) -> bool {
    p == "/functions/v1/aureka-document-ingest"
}
fn uuid_ok(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
struct Actor {
    user: String,
    sid: String,
    role: String,
    room: Option<i64>,
}
async fn actor(tx: &Transaction<'_>, token: &str) -> R<Actor> {
    tx.batch_execute(include_str!("clear_probe_context.sql"))
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let safe=tx.query_one("SELECT current_user='aureka_document_ingest_runtime' AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreaterole
        AND (SELECT count(*)=5 AND bool_and(c.relrowsecurity AND c.relforcerowsecurity AND NOT pg_has_role(current_user,c.relowner,'MEMBER'))
        FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='aureka_system' AND c.relname IN
        ('controlled_documents','controlled_document_versions','knowledge_ingestion_jobs','knowledge_chunks','document_embedding_approvals'))
        FROM pg_roles WHERE rolname=current_user",&[]).await.map_err(|_|AuthError::Unavailable)?;
    if safe.try_get::<_, bool>(0).ok() != Some(true) {
        return Err(AuthError::Unavailable);
    }
    tx.query_one(
        "SELECT set_config('app.current_access_digest',encode(sha256(convert_to($1,'UTF8')),'hex'),true)",
        &[&token],
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let row=tx.query_opt("SELECT s.user_id::text,s.id::text,r.code,p.primary_room_id
        FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id
        JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
        WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.created_at<=now() AND s.expires_at>now()
        AND p.is_active AND NOT p.must_change_password AND p.deactivated_at IS NULL AND u.disabled_at IS NULL AND r.is_active",
        &[&token]).await.map_err(|_|AuthError::Unavailable)?.ok_or(AuthError::Denied)?;
    let a = Actor {
        user: row.try_get(0).map_err(|_| AuthError::Unavailable)?,
        sid: row.try_get(1).map_err(|_| AuthError::Unavailable)?,
        role: row.try_get(2).map_err(|_| AuthError::Unavailable)?,
        room: row.try_get(3).map_err(|_| AuthError::Unavailable)?,
    };
    if !matches!(
        a.role.as_str(),
        "ADMIN" | "PMKP" | "MANAGEMENT" | "KABID" | "DIREKTUR"
    ) {
        return Err(AuthError::Denied);
    }
    tx.query_one("SELECT set_config('app.current_user_id',$1,true),set_config('app.current_session_id',$2,true)",&[&a.user,&a.sid]).await.map_err(|_|AuthError::Unavailable)?;
    Ok(a)
}
fn chunks(input: &str) -> R<Vec<String>> {
    if input.chars().count() > 500000 || input.contains('\0') {
        return Err(AuthError::Invalid);
    }
    let clean = input.replace("\r\n", "\n").replace('\r', "\n");
    let clean = clean
        .lines()
        .map(|s| s.trim_end_matches([' ', '\t']))
        .collect::<Vec<_>>()
        .join("\n");
    let chars = clean.trim().chars().collect::<Vec<char>>();
    let mut out = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        if out.len() >= 120 {
            return Err(AuthError::Invalid);
        }
        let mut end = (start + 3500).min(chars.len());
        if end < chars.len()
            && let Some(n) = chars[start + 1800..end].iter().rposition(|c| *c == '\n')
        {
            end = start + 1800 + n;
        }
        let text = chars[start..end].iter().collect::<String>();
        let text = text.trim();
        if text.chars().count() >= 30 {
            out.push(text.to_owned());
        }
        if end == chars.len() {
            break;
        }
        start = end.saturating_sub(350).max(start + 1);
    }
    if out.is_empty() {
        return Err(AuthError::Invalid);
    }
    Ok(out)
}
struct Claim {
    actor: Actor,
    version: String,
    doc: String,
    title: String,
    code: String,
    room: Option<i64>,
    text: String,
    digest: String,
    job: String,
    owner: String,
    attempt: i32,
}
const APPROVED: &str = r#"SELECT d.id::text,d.title,d.document_code,d.owner_room_id,v.extracted_text,a.content_sha256,j.id::text,j.status,v.analysis_status
 FROM aureka_system.controlled_document_versions v JOIN aureka_system.controlled_documents d ON d.id=v.document_id
 JOIN aureka_system.knowledge_ingestion_jobs j ON j.document_version_id=v.id
 JOIN aureka_system.document_embedding_approvals a ON a.version_id=v.id
 WHERE v.id=$1::text::uuid AND d.status<>'retired' AND a.revoked_at IS NULL AND a.approved_by<>$2::text::uuid
 AND a.model='gemini-embedding-2' AND a.content_sha256=encode(sha256(convert_to(jsonb_build_array(v.extracted_text,d.title,d.document_code,d.owner_room_id)::text,'UTF8')),'hex')
 AND length(v.extracted_text) BETWEEN 30 AND 500000 AND
 (d.owner_room_id IS NULL OR $3 IN ('ADMIN','PMKP') OR EXISTS(SELECT 1 FROM public.master_rooms m WHERE m.id=d.owner_room_id AND m.is_active
 AND (m.id=$4 OR EXISTS(SELECT 1 FROM aureka_system.user_room_assignments ar WHERE ar.user_id=$2::text::uuid AND ar.room_id=m.id AND ar.is_active))))
 FOR UPDATE OF v,j FOR SHARE OF a,d"#;
async fn claim(c: &mut Client, token: &str, version: &str) -> R<Option<Claim>> {
    let tx = c.transaction().await.map_err(|_| AuthError::Unavailable)?;
    let a = actor(&tx, token).await?;
    let q=tx.query_one("INSERT INTO aureka_auth.login_rate_windows AS w(key_digest,attempts) VALUES(sha256(convert_to('document:'||$1,'UTF8')),1)
        ON CONFLICT(key_digest) DO UPDATE SET attempts=CASE WHEN w.window_started_at<=now()-interval '1 minute' THEN 1 ELSE least(w.attempts+1,1000000) END,
        window_started_at=CASE WHEN w.window_started_at<=now()-interval '1 minute' THEN now() ELSE w.window_started_at END RETURNING attempts",
        &[&a.user]).await.map_err(|_|AuthError::Unavailable)?;
    if q.try_get::<_, i32>(0).map_err(|_| AuthError::Unavailable)? > 5 {
        tx.commit().await.map_err(|_| AuthError::Unavailable)?;
        return Err(AuthError::Limited);
    }
    let row = tx
        .query_opt(APPROVED, &[&version, &a.user, &a.role, &a.room])
        .await
        .map_err(|_| AuthError::Unavailable)?
        .ok_or(AuthError::Denied)?;
    let status: String = row.try_get(7).map_err(|_| AuthError::Unavailable)?;
    let analysis: String = row.try_get(8).map_err(|_| AuthError::Unavailable)?;
    if status == "completed" && analysis == "completed" {
        tx.commit().await.map_err(|_| AuthError::Unavailable)?;
        return Ok(None);
    }
    let job: String = row.try_get(6).map_err(|_| AuthError::Unavailable)?;
    let op: String = tx
        .query_one("SELECT gen_random_uuid()::text", &[])
        .await
        .map_err(|_| AuthError::Unavailable)?
        .try_get(0)
        .map_err(|_| AuthError::Unavailable)?;
    let owner = format!("{}:{op}", a.user);
    let claimed=tx.query_opt("UPDATE aureka_system.knowledge_ingestion_jobs SET status='processing',attempts=attempts+1,locked_at=now(),locked_by=$2,last_error=NULL,updated_at=now()
        WHERE id=$1::text::uuid AND attempts<max_attempts AND available_at<=now() AND
        (status IN ('queued','failed') OR (status='processing' AND locked_at<now()-interval '10 minutes')) RETURNING attempts",
        &[&job,&owner]).await.map_err(|_|AuthError::Unavailable)?.ok_or(AuthError::Unavailable)?;
    let attempt: i32 = claimed.try_get(0).map_err(|_| AuthError::Unavailable)?;
    tx.execute("UPDATE aureka_system.controlled_document_versions SET analysis_status='processing',analysis_error=NULL WHERE id=$1::text::uuid",
        &[&version]).await.map_err(|_|AuthError::Unavailable)?;
    let output = Claim {
        actor: a,
        version: version.into(),
        doc: row.try_get(0).map_err(|_| AuthError::Unavailable)?,
        title: row.try_get(1).map_err(|_| AuthError::Unavailable)?,
        code: row.try_get(2).map_err(|_| AuthError::Unavailable)?,
        room: row.try_get(3).map_err(|_| AuthError::Unavailable)?,
        text: row.try_get(4).map_err(|_| AuthError::Unavailable)?,
        digest: row.try_get(5).map_err(|_| AuthError::Unavailable)?,
        job,
        owner,
        attempt,
    };
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(Some(output))
}
async fn failure(c: &mut Client, token: &str, j: &Claim) -> R<()> {
    let tx = c.transaction().await.map_err(|_| AuthError::Unavailable)?;
    let a = actor(&tx, token).await?;
    if a.user != j.actor.user || a.sid != j.actor.sid {
        return Err(AuthError::Denied);
    }
    let changed=tx.execute("UPDATE aureka_system.knowledge_ingestion_jobs SET status='failed',locked_at=NULL,locked_by=NULL,last_error='ingestion_failed',
        available_at=now()+make_interval(mins=>least(60,1<<least(attempts,6))),updated_at=now()
        WHERE id=$1::text::uuid AND status='processing' AND attempts=$2 AND locked_by=$3",
        &[&j.job,&j.attempt,&j.owner]).await.map_err(|_|AuthError::Unavailable)?;
    if changed == 1 {
        tx.execute("UPDATE aureka_system.controlled_document_versions SET analysis_status='failed',analysis_error='ingestion_failed' WHERE id=$1::text::uuid",&[&j.version]).await.map_err(|_|AuthError::Unavailable)?;
    }
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(())
}
async fn finish(
    c: &mut Client,
    token: &str,
    j: &Claim,
    parts: &[String],
    vectors: Vec<Vec<f32>>,
) -> R<Value> {
    let tx = c.transaction().await.map_err(|_| AuthError::Unavailable)?;
    let a = actor(&tx, token).await?;
    if a.user != j.actor.user
        || a.sid != j.actor.sid
        || a.role != j.actor.role
        || a.room != j.actor.room
    {
        return Err(AuthError::Denied);
    }
    let row = tx
        .query_opt(APPROVED, &[&j.version, &a.user, &a.role, &a.room])
        .await
        .map_err(|_| AuthError::Unavailable)?
        .ok_or(AuthError::Denied)?;
    let digest: String = row.try_get(5).map_err(|_| AuthError::Unavailable)?;
    let same=tx.query_one("SELECT EXISTS(SELECT 1 FROM aureka_system.knowledge_ingestion_jobs WHERE id=$1::text::uuid AND status='processing' AND attempts=$2 AND locked_by=$3 AND locked_at>now()-interval '10 minutes')",
        &[&j.job,&j.attempt,&j.owner]).await.map_err(|_|AuthError::Unavailable)?;
    if digest != j.digest
        || same.try_get::<_, bool>(0).ok() != Some(true)
        || parts.len() != vectors.len()
    {
        return Err(AuthError::Unavailable);
    }
    tx.execute(
        "DELETE FROM aureka_system.knowledge_chunks WHERE document_version_id=$1::text::uuid",
        &[&j.version],
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    for (i, (text, vector)) in parts.iter().zip(vectors).enumerate() {
        let vector = format!(
            "[{}]",
            vector
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(",")
        );
        let metadata =
            json!({"document_code":j.code,"chunk_index":i+1,"chunk_total":parts.len()}).to_string();
        tx.execute("INSERT INTO aureka_system.knowledge_chunks(document_id,document_version_id,chunk_no,title,content,embedding,embedding_model,room_id,metadata)
            VALUES($1::text::uuid,$2::text::uuid,$3,$4,$5,$6::text::extensions.vector,'gemini-embedding-2',$7,$8::text::jsonb)",
            &[&j.doc,&j.version,&((i+1)as i32),&j.title,&text,&vector,&j.room,&metadata]).await.map_err(|_|AuthError::Unavailable)?;
    }
    let sections = parts
        .iter()
        .enumerate()
        .map(|(i, s)| json!({"chunk_no":i,"characters":s.chars().count()}))
        .collect::<Vec<_>>();
    let analysis = json!({"extraction_method":"aureka-browser-structured-text","embedding_model":"gemini-embedding-2","embedding_dimensions":768,"chunk_count":parts.len(),"truncated":false});
    tx.execute("UPDATE aureka_system.controlled_document_versions SET structured_sections=$2::text::jsonb,ai_analysis=$3::text::jsonb,
        analysis_status='completed',analysis_model='aureka-browser-structured-text + gemini-embedding-2',analysis_error=NULL WHERE id=$1::text::uuid",
        &[&j.version,&json!(sections).to_string(),&analysis.to_string()]).await.map_err(|_|AuthError::Unavailable)?;
    if tx.execute("UPDATE aureka_system.knowledge_ingestion_jobs SET status='completed',locked_at=NULL,locked_by=NULL,last_error=NULL,updated_at=now()
        WHERE id=$1::text::uuid AND status='processing' AND attempts=$2 AND locked_by=$3",&[&j.job,&j.attempt,&j.owner]).await.map_err(|_|AuthError::Unavailable)?!=1{return Err(AuthError::Unavailable);}
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(
        json!({"success":true,"document_version_id":j.version,"document_code":j.code,"chunk_count":parts.len(),"embedding_model":"gemini-embedding-2","embedding_dimensions":768,"truncated":false}),
    )
}
async fn ingest(c: &mut Client, env: &Env, token: &str, version: &str) -> R<Value> {
    if !uuid_ok(version) {
        return Err(AuthError::Invalid);
    }
    let Some(j) = claim(c, token, version).await? else {
        return Ok(json!({"success":true,"already_processed":true,"document_version_id":version}));
    };
    let result = async {
        let parts = chunks(&j.text)?;
        let vectors = nara_provider::embed_document(env, &j.title, &j.code, &parts)
            .await
            .map_err(|_| AuthError::Unavailable)?;
        finish(c, token, &j, &parts, vectors).await
    }
    .await;
    if result.is_err() {
        let _ = failure(c, token, &j).await;
    }
    result
}
pub async fn dispatch(mut req: Request, env: &Env) -> worker::Result<Response> {
    let origin = req.headers().get("Origin")?;
    let cors = origin.as_deref() == Some("https://aureka-rsudssma.pages.dev");
    if origin.is_some() && !cors {
        return respond(json!({"error":"origin_not_allowed"}), 403, false);
    }
    if req.method() == Method::Options {
        return respond(json!({}), 200, cors);
    }
    if req.method() != Method::Post {
        return respond(json!({"error":"method_not_allowed"}), 405, cors);
    }
    if env
        .var("AUREKA_DOCUMENT_INGEST_ENABLED")
        .map(|v| v.to_string())
        .ok()
        .as_deref()
        != Some("1")
        || env
            .var("NARA_ALLOW_EXTERNAL_AI")
            .map(|v| v.to_string())
            .ok()
            .as_deref()
            != Some("1")
    {
        return fail(AuthError::Unavailable, cors);
    }
    let result: R<Value> = async {
        let token = token(&req)?;
        let input: Input = bounded_body(&mut req, 4096).await?;
        let mut c = connect_binding(env, "DOCUMENT_HYPERDRIVE").await?;
        ingest(&mut c, env, &token, &input.document_version_id).await
    }
    .await;
    match result {
        Ok(v) => respond(v, 200, cors),
        Err(e) => fail(e, cors),
    }
}
