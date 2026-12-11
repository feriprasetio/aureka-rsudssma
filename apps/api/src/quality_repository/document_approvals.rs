//! Document approval and signature record candidates. These are not certified
//! digital signatures. No raw signature image is exposed by a public endpoint.
use super::governance_rpc::{Caller, me};
use super::system_capabilities::can_approve_documents;
use super::*;
async fn approver(tx: &mut Transaction<'_, Postgres>, actor: Uuid) -> Result<Caller> {
    let c = me(tx, actor).await?;
    if !can_approve_documents(&c.role) {
        return Err(RpcError::Forbidden);
    }
    Ok(c)
}
async fn artifact(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    key: Uuid,
) -> Result<Option<String>> {
    let (room,sha)=sqlx::query_as::<_,(Option<i64>,Option<String>)>("SELECT room_id,sha256 FROM aureka_system.generated_artifacts WHERE id=$1::text::uuid FOR UPDATE")
        .bind(key.to_string()).fetch_optional(&mut **tx).await?.ok_or(RpcError::Forbidden)?;
    if let Some(room) = room {
        room_access(tx, actor, &c.role, c.primary, room).await?;
    } else if !can_approve_documents(&c.role) {
        return Err(RpcError::Forbidden);
    }
    Ok(sha)
}
fn parse(raw: String) -> Result<Value> {
    serde_json::from_str(&raw).map_err(|_| RpcError::Database)
}
fn digest(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
const NOTICE: &str =
    "Bukti persetujuan elektronik AUREKA; bukan tanda tangan elektronik tersertifikasi PSrE.";
impl QualityRepository {
    pub async fn document_approval_decide(
        &self,
        actor: Uuid,
        request: Uuid,
        decision: &str,
        note: &str,
    ) -> Result<Value> {
        if !matches!(decision, "approved" | "rejected" | "returned")
            || note.chars().count() > 4000
            || (decision != "approved" && note.trim().chars().count() < 8)
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = approver(&mut tx, actor).await?;
        let parent=sqlx::query_scalar::<_,String>("SELECT artifact_id::text FROM aureka_system.document_approval_requests WHERE id=$1::text::uuid")
            .bind(request.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        let key = Uuid::parse_str(&parent).map_err(|_| RpcError::Database)?;
        artifact(&mut tx, actor, &c, key).await?;
        let (step,role,assigned,creator)=sqlx::query_as::<_,(i32,String,Option<String>,String)>("SELECT approval_step,required_role,assigned_user_id::text,created_by::text
            FROM aureka_system.document_approval_requests WHERE id=$1::text::uuid AND artifact_id=$2::text::uuid AND status='pending' FOR UPDATE")
            .bind(request.to_string()).bind(&parent).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        if assigned.as_ref().is_some_and(|s| s != &actor.to_string())
            || role != c.role
            || creator == actor.to_string()
        {
            return Err(RpcError::Forbidden);
        }
        if sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM aureka_system.document_approval_requests
            WHERE artifact_id=$1::text::uuid AND approval_step<$2 AND status<>'approved')",
        )
        .bind(&parent)
        .bind(step)
        .fetch_one(&mut *tx)
        .await?
        {
            return Err(RpcError::Conflict);
        }
        let raw=sqlx::query_scalar::<_,String>("UPDATE aureka_system.document_approval_requests SET status=$2,decision_note=$3,decided_by=$4::text::uuid,decided_at=now()
            WHERE id=$1::text::uuid AND status='pending' RETURNING jsonb_build_object('success',true,'request_id',id,'artifact_id',artifact_id,
            'decision',status,'decision_step',approval_step,'decided_by',decided_by,'decided_at',decided_at)::text")
            .bind(request.to_string()).bind(decision).bind(note).bind(actor.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        sqlx::query("INSERT INTO aureka_system.document_approval_events(request_id,artifact_id,previous_status,new_status,decision_note,actor_id,actor_role)
            VALUES($1::text::uuid,$2::text::uuid,'pending',$3,$4,$5::text::uuid,$6)")
            .bind(request.to_string()).bind(parent).bind(decision).bind(note).bind(actor.to_string()).bind(&c.role).execute(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
    /// The hash must be verified by the trusted object service against the
    /// actual immutable stored file, not merely supplied by a browser.
    pub async fn sign_document_artifact(
        &self,
        actor: Uuid,
        key: Uuid,
        verified_hash: &str,
    ) -> Result<Value> {
        if !digest(verified_hash) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = approver(&mut tx, actor).await?;
        let stored = artifact(&mut tx, actor, &c, key)
            .await?
            .ok_or(RpcError::Conflict)?;
        let hash = verified_hash.to_ascii_lowercase();
        if stored.to_ascii_lowercase() != hash {
            return Err(RpcError::Conflict);
        }
        let (total,pending,own)=sqlx::query_as::<_,(i64,i64,i64)>("SELECT count(*),count(*) FILTER(WHERE status<>'approved'),
            count(*) FILTER(WHERE decided_by=$2::text::uuid AND status='approved' AND required_role=$3)
            FROM aureka_system.document_approval_requests WHERE artifact_id=$1::text::uuid")
            .bind(key.to_string()).bind(actor.to_string()).bind(&c.role).fetch_one(&mut *tx).await?;
        if total == 0 || pending != 0 || own == 0 {
            return Err(RpcError::Forbidden);
        }
        let name = c
            .name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .ok_or(RpcError::Forbidden)?;
        let assets=sqlx::query_scalar::<_,String>("SELECT id::text FROM aureka_system.legal_signature_assets
            WHERE authorized_user_id=$1::text::uuid AND required_role=$2 AND status='active'
            AND lower(btrim(signer_name))=lower(btrim($3)) ORDER BY authorized_at DESC LIMIT 2 FOR SHARE")
            .bind(actor.to_string()).bind(&c.role).bind(name).fetch_all(&mut *tx).await?;
        if assets.len() > 1 {
            return Err(RpcError::Conflict);
        }
        let inserted=sqlx::query_scalar::<_,String>("INSERT INTO aureka_system.document_signatures(artifact_id,signer_user_id,signer_display_name,signer_role,signed_file_sha256,signature_asset_id)
            VALUES($1::text::uuid,$2::text::uuid,$3,$4,$5,$6::text::uuid) ON CONFLICT(artifact_id,signer_user_id) DO NOTHING RETURNING id::text")
            .bind(key.to_string()).bind(actor.to_string()).bind(name).bind(&c.role).bind(&hash).bind(assets.first()).fetch_optional(&mut *tx).await?;
        if let Some(id) = inserted {
            sqlx::query("INSERT INTO aureka_system.document_signature_events(signature_id,event_type,note,actor_id)
                VALUES($1::text::uuid,'created','Persetujuan elektronik dicatat.',$2::text::uuid)")
                .bind(id).bind(actor.to_string()).execute(&mut *tx).await?;
        }
        let raw=sqlx::query_scalar::<_,String>("SELECT jsonb_build_object('success',true,'signature_id',id,'verification_code',verification_code,
            'signer',signer_display_name,'signer_role',signer_role,'signed_at',signed_at,'signature_type',signature_type)::text
            FROM aureka_system.document_signatures WHERE artifact_id=$1::text::uuid AND signer_user_id=$2::text::uuid AND revoked_at IS NULL
            AND signed_file_sha256=$3 AND signer_role=$4").bind(key.to_string()).bind(actor.to_string()).bind(hash).bind(&c.role)
            .fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        let mut result = parse(raw)?;
        result["legal_notice"] = Value::String(NOTICE.into());
        tx.commit().await?;
        Ok(result)
    }
    pub async fn revoke_document_signature(
        &self,
        actor: Uuid,
        key: Uuid,
        reason: &str,
    ) -> Result<Value> {
        let reason = reason.trim();
        if !(8..=1000).contains(&reason.chars().count()) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = approver(&mut tx, actor).await?;
        let (parent, signer) = sqlx::query_as::<_, (String, String)>(
            "SELECT artifact_id::text,signer_user_id::text FROM aureka_system.document_signatures
            WHERE id=$1::text::uuid AND revoked_at IS NULL",
        )
        .bind(key.to_string())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Conflict)?;
        if c.role != "ADMIN" && signer != actor.to_string() {
            return Err(RpcError::Forbidden);
        }
        artifact(
            &mut tx,
            actor,
            &c,
            Uuid::parse_str(&parent).map_err(|_| RpcError::Database)?,
        )
        .await?;
        let raw=sqlx::query_scalar::<_,String>("UPDATE aureka_system.document_signatures SET revoked_at=now(),revoke_reason=$2
            WHERE id=$1::text::uuid AND revoked_at IS NULL RETURNING jsonb_build_object('success',true,'signature_id',id,
            'revoked_at',revoked_at,'verification_code',verification_code)::text").bind(key.to_string()).bind(reason)
            .fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        sqlx::query("INSERT INTO aureka_system.document_signature_events(signature_id,event_type,note,actor_id)
            VALUES($1::text::uuid,'revoked',$2,$3::text::uuid)").bind(key.to_string()).bind(reason).bind(actor.to_string()).execute(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
    /// Metadata only: never return base64 reusable handwritten signature assets.
    pub async fn list_legal_signature_assets(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        approver(&mut tx, actor).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY required_role,created_at,id),'[]'::jsonb)::text FROM (
            SELECT id asset_id,id,asset_code,signer_name,signer_position,required_role,status,image_mime_type,image_sha256,authorized_at,authorized_user_id,created_at
            FROM aureka_system.legal_signature_assets)x").fetch_one(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn list_legal_artifacts(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = approver(&mut tx, actor).await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY created_at DESC,artifact_id),'[]'::jsonb)::text FROM (
            SELECT a.id artifact_id,a.artifact_code,a.title,a.artifact_type,a.created_at,a.sha256,
            coalesce((SELECT jsonb_agg(jsonb_build_object('signer',s.signer_display_name,'role',s.signer_role,'signed_at',s.signed_at,
            'verification_code',s.verification_code,'signature_asset_id',s.signature_asset_id,'signature_type',s.signature_type) ORDER BY s.signed_at)
            FROM aureka_system.document_signatures s WHERE s.artifact_id=a.id AND s.revoked_at IS NULL),'[]'::jsonb) signatures
            FROM aureka_system.generated_artifacts a WHERE a.room_id IS NULL OR $2 IN ('ADMIN','PMKP') OR a.room_id=$3 OR EXISTS(
            SELECT 1 FROM aureka_system.user_room_assignments r WHERE r.user_id=$1::text::uuid AND r.room_id=a.room_id AND r.is_active)
            ORDER BY a.created_at DESC,a.id LIMIT 250)x").bind(actor.to_string()).bind(&c.role).bind(c.primary).fetch_one(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn revoke_legal_signature_asset(
        &self,
        actor: Uuid,
        key: Uuid,
        reason: &str,
    ) -> Result<Value> {
        let reason = reason.trim();
        if !(8..=1000).contains(&reason.chars().count()) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = approver(&mut tx, actor).await?;
        let raw=sqlx::query_scalar::<_,String>("UPDATE aureka_system.legal_signature_assets SET status='revoked',revoked_at=now(),revoke_reason=$2,updated_at=now()
            WHERE id=$1::text::uuid AND status='active' AND ($3='ADMIN' OR (authorized_user_id=$4::text::uuid AND required_role=$3))
            RETURNING jsonb_build_object('success',true,'status',status,'asset_code',asset_code)::text")
            .bind(key.to_string()).bind(reason).bind(&c.role).bind(actor.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        sqlx::query("INSERT INTO aureka_system.legal_signature_asset_events(asset_id,event_type,actor_id,actor_role,note)
            VALUES($1::text::uuid,'revoked',$2::text::uuid,$3,$4)").bind(key.to_string()).bind(actor.to_string()).bind(&c.role).bind(reason).execute(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
}
/// Dedicated public verification pool, with only an approved projection and
/// external rate limits. Never expose image bytes or storage object paths.
pub struct ArtifactVerification {
    pool: PgPool,
}
impl ArtifactVerification {
    pub fn new_internal(pool: PgPool) -> Self {
        Self { pool }
    }
    pub async fn verify_artifact_signature(&self, code: &str) -> Result<Option<Value>> {
        let code = code.trim();
        if code.len() != 35
            || !code.starts_with("AUR-VERIFY-")
            || !code[11..].bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(RpcError::Invalid);
        }
        let raw=sqlx::query_scalar::<_,String>("SELECT jsonb_build_object('valid',true,'artifact_code',a.artifact_code,'title',a.title,
            'artifact_type',a.artifact_type,'sha256',s.signed_file_sha256,'signer',s.signer_display_name,'signer_role',s.signer_role,
            'signed_at',s.signed_at,'signature_type',s.signature_type,'note',$2::text)::text
            FROM aureka_system.document_signatures s JOIN aureka_system.generated_artifacts a ON a.id=s.artifact_id
            WHERE s.verification_code=$1 AND s.revoked_at IS NULL").bind(code).bind(NOTICE).fetch_optional(&self.pool).await?;
        raw.map(parse).transpose()
    }
}

impl QualityRepository {
    pub async fn activate_legal_signature_asset(&self, actor: Uuid, code: &str) -> Result<Value> {
        let code = code.trim().to_ascii_uppercase();
        if !(1..=120).contains(&code.len())
            || !code
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = approver(&mut tx, actor).await?;
        let name = c
            .name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .ok_or(RpcError::Forbidden)?;
        let (id,status,owner)=sqlx::query_as::<_,(String,String,Option<String>)>("SELECT id::text,status,authorized_user_id::text FROM aureka_system.legal_signature_assets
            WHERE asset_code=$1 AND required_role=$2 AND lower(btrim(signer_name))=lower(btrim($3)) FOR UPDATE")
            .bind(&code).bind(&c.role).bind(name).fetch_optional(&mut *tx).await?.ok_or(RpcError::Forbidden)?;
        if status == "active" && owner.as_deref() == Some(&actor.to_string()) {
            tx.commit().await?;
            return Ok(
                serde_json::json!({"success":true,"status":"active","asset_code":code,"already_authorized":true}),
            );
        }
        if status != "pending_authorization" {
            return Err(RpcError::Conflict);
        }
        // Never automatically replace a distinct active asset.
        let exists=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_system.legal_signature_assets
            WHERE id<>$1::text::uuid AND status='active' AND required_role=$2 AND lower(btrim(signer_name))=lower(btrim($3)))")
            .bind(&id).bind(&c.role).bind(name).fetch_one(&mut *tx).await?;
        if exists {
            return Err(RpcError::Conflict);
        }
        let at=sqlx::query_scalar::<_,String>("UPDATE aureka_system.legal_signature_assets SET status='active',authorized_user_id=$2::text::uuid,authorized_at=now(),updated_at=now()
            WHERE id=$1::text::uuid AND status='pending_authorization' RETURNING authorized_at::text")
            .bind(&id).bind(actor.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        sqlx::query("INSERT INTO aureka_system.legal_signature_asset_events(asset_id,event_type,actor_id,actor_role,note)
            VALUES($1::text::uuid,'authorized',$2::text::uuid,$3,'Pemilik aset mengaktifkan tanda tangan melalui akun terautentikasi.')")
            .bind(id).bind(actor.to_string()).bind(&c.role).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(
            serde_json::json!({"success":true,"status":"active","asset_code":code,"authorized_at":at}),
        )
    }
    /// Metadata only. Rendering service must retrieve the asset by a separate
    /// trusted object channel after verifying signature and immutable file hash.
    pub async fn artifact_signature_stamp_metadata(&self, actor: Uuid, key: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = approver(&mut tx, actor).await?;
        let hash = artifact(&mut tx, actor, &c, key)
            .await?
            .ok_or(RpcError::Conflict)?;
        let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY signed_at,signature_id),'[]')::text FROM(
            SELECT s.id signature_id,s.signer_display_name signer_name,a.signer_position,s.signer_role,s.signed_at,s.verification_code,
            a.id asset_id,a.image_mime_type,a.image_sha256 FROM aureka_system.document_signatures s
            JOIN aureka_system.legal_signature_assets a ON a.id=s.signature_asset_id
            WHERE s.artifact_id=$1::text::uuid AND s.revoked_at IS NULL AND s.signed_file_sha256=$2 AND a.status='active'
            AND a.authorized_user_id=s.signer_user_id)x").bind(key.to_string()).bind(hash).fetch_one(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
}

impl QualityRepository {
    /// Trusted rendering boundary only. Never serialize this response to a
    /// browser, client RPC, log, cache or AI provider.
    pub(crate) async fn get_artifact_signature_stamps_internal(
        &self,
        actor: Uuid,
        key: Uuid,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = approver(&mut tx, actor).await?;
        let hash = artifact(&mut tx, actor, &c, key)
            .await?
            .ok_or(RpcError::Conflict)?;
        let raw=sqlx::query_scalar::<_,String>("SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY signed_at,signature_id),'[]')::text FROM(
            SELECT s.id signature_id,s.signer_display_name signer_name,a.signer_position,s.signer_role,s.signed_at,s.verification_code,
            a.image_mime_type,a.image_data_base64,a.image_sha256 FROM aureka_system.document_signatures s
            JOIN aureka_system.legal_signature_assets a ON a.id=s.signature_asset_id
            WHERE s.artifact_id=$1::text::uuid AND s.revoked_at IS NULL AND s.signed_file_sha256=$2 AND a.status='active'
            AND a.authorized_user_id=s.signer_user_id AND a.image_mime_type IN ('image/png','image/webp')
            AND length(a.image_data_base64) BETWEEN 16 AND 350000
            AND encode(sha256(decode(a.image_data_base64,'base64')),'hex')=a.image_sha256)x")
            .bind(key.to_string()).bind(hash).fetch_one(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
    /// Caller must be trusted image ingestion service. Fully decode, reject
    /// malformed/polyglot images, bound dimensions and strip metadata before
    /// passing a fresh sanitized PNG/WebP here.
    pub(crate) async fn replace_quarantined_signature_asset(
        &self,
        actor: Uuid,
        code: &str,
        mime: &str,
        base64: &str,
        file: &str,
    ) -> Result<Value> {
        if code.is_empty()
            || code.len() > 120
            || !matches!(mime, "image/png" | "image/webp")
            || !(16..=350000).contains(&base64.len())
            || !(1..=120).contains(&file.chars().count())
            || file
                .chars()
                .any(|c| c.is_control() || c == '/' || c == '\\')
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP" | "DIREKTUR") {
            return Err(RpcError::Forbidden);
        }
        sqlx::query(
            "SELECT pg_advisory_xact_lock(hashtextextended('aureka.signature_asset_recovery',0))",
        )
        .execute(&mut *tx)
        .await?;
        let raw=sqlx::query_scalar::<_,String>("SELECT aureka_private.native_replace_quarantined_signature_asset($1::text::uuid,$2,$3,$4,$5,$6)::text")
            .bind(actor.to_string()).bind(&c.role).bind(code).bind(mime).bind(base64).bind(file).fetch_one(&mut *tx).await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
}
