//! Education attendance and certificate issuance candidates.
//! PDF completion is an internal operation after trusted object verification.
use super::governance_rpc::{Caller, me};
use super::system_capabilities::can_manage_education;
use super::*;
fn parse(s: String) -> Result<Value> {
    serde_json::from_str(&s).map_err(|_| RpcError::Database)
}
async fn manager(tx: &mut Transaction<'_, Postgres>, actor: Uuid) -> Result<Caller> {
    let c = me(tx, actor).await?;
    if !can_manage_education(&c.role) {
        return Err(RpcError::Forbidden);
    }
    Ok(c)
}
async fn event(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &Caller,
    key: Uuid,
    orientation: bool,
) -> Result<Value> {
    let raw=sqlx::query_scalar::<_,String>("SELECT to_jsonb(e)::text FROM aureka_system.education_events e
        WHERE id=$1::text::uuid AND event_type=$2 AND status IN ('published','ongoing','completed') FOR UPDATE")
        .bind(key.to_string()).bind(if orientation{"orientasi_mahasiswa"}else{"in_house_training"})
        .fetch_optional(&mut **tx).await?.ok_or(RpcError::Forbidden)?;
    let v = parse(raw)?;
    if orientation && integer(&v, "room_id") != Some(30) {
        return Err(RpcError::Forbidden);
    }
    if let Some(room) = integer(&v, "room_id") {
        room_access(tx, actor, &c.role, c.primary, room).await?;
    }
    Ok(v)
}
async fn eligible(
    tx: &mut Transaction<'_, Postgres>,
    event_id: Uuid,
    participant: Uuid,
    orientation: bool,
) -> Result<Value> {
    let raw=sqlx::query_scalar::<_,String>("SELECT to_jsonb(p)::text FROM aureka_system.education_participants p
        JOIN aureka_system.education_events e ON e.id=p.event_id WHERE p.id=$1::text::uuid AND p.event_id=$2::text::uuid
        AND (($3::boolean AND p.participant_type='student' AND p.status<>'cancelled' AND p.signed_date IS NOT NULL
        AND cardinality(p.materials) BETWEEN 1 AND 7 AND btrim(p.activity_name)<>'' AND btrim(p.period_label)<>''
        AND EXISTS(SELECT 1 FROM aureka_quality.quality_records q WHERE q.id=p.source_quality_record_id AND q.room_id=30
        AND q.measurement_grain='activity' AND q.profile_year=extract(year FROM e.start_at AT TIME ZONE 'Asia/Pontianak')
        AND q.archived_at IS NULL AND q.status<>'archived' AND nullif(btrim(coalesce(q.core_data->'form_fields',q.core_data->'form_data')->>'Nama Mahasiswa'),'') IS NOT NULL))
        OR (NOT $3::boolean AND p.participant_type='staff' AND p.staff_id IS NOT NULL AND p.status='completed'
        AND EXISTS(SELECT 1 FROM aureka_system.education_attendance a WHERE a.event_id=p.event_id AND a.participant_id=p.id AND a.attendance_status='hadir')))
        FOR UPDATE OF p")
        .bind(participant.to_string()).bind(event_id.to_string()).bind(orientation)
        .fetch_optional(&mut **tx).await?.ok_or(RpcError::Conflict)?;
    parse(raw)
}
const CERT_SELECT: &str = "jsonb_build_object('id',id,'certificate_number',certificate_number,'verification_code',verification_code,'issue_date',issue_date,'object_path',object_path,'file_sha256',file_sha256)::text";
fn project(v: &Value, keys: &[&str]) -> Value {
    Value::Object(
        keys.iter()
            .map(|k| ((*k).to_owned(), v.get(*k).cloned().unwrap_or(Value::Null)))
            .collect(),
    )
}
impl QualityRepository {
    pub async fn confirm_iht_attendance(
        &self,
        actor: Uuid,
        event_id: Uuid,
        participant: Uuid,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = manager(&mut tx, actor).await?;
        event(&mut tx, actor, &c, event_id, false).await?;
        let started = sqlx::query_scalar::<_, bool>(
            "SELECT start_at<=now() FROM aureka_system.education_events WHERE id=$1::text::uuid",
        )
        .bind(event_id.to_string())
        .fetch_one(&mut *tx)
        .await?;
        if !started {
            return Err(RpcError::Conflict);
        }
        if sqlx::query_scalar::<_,String>("SELECT id::text FROM aureka_system.education_participants WHERE id=$1::text::uuid
            AND event_id=$2::text::uuid AND participant_type='staff' AND staff_id IS NOT NULL AND status<>'cancelled' FOR UPDATE")
            .bind(participant.to_string()).bind(event_id.to_string()).fetch_optional(&mut *tx).await?.is_none(){return Err(RpcError::Forbidden);}
        if sqlx::query("INSERT INTO aureka_system.education_attendance(event_id,participant_id,attendance_status,attended_minutes,checked_by,session_label)
            VALUES($1::text::uuid,$2::text::uuid,'hadir',0,$3::text::uuid,'Kegiatan utama')
            ON CONFLICT(participant_id,session_label) DO UPDATE SET attendance_status='hadir',checked_by=excluded.checked_by,checked_at=now()
            WHERE education_attendance.event_id=excluded.event_id")
            .bind(event_id.to_string()).bind(participant.to_string()).bind(actor.to_string()).execute(&mut *tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
        sqlx::query("UPDATE aureka_system.education_participants SET status='completed' WHERE id=$1::text::uuid AND event_id=$2::text::uuid")
            .bind(participant.to_string()).bind(event_id.to_string()).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(serde_json::json!({"success":true}))
    }
    pub async fn reserve_in_house_training_certificate(
        &self,
        actor: Uuid,
        event: Uuid,
        participant: Uuid,
    ) -> Result<Value> {
        self.reserve_certificate(actor, event, participant, false)
            .await
    }
    pub async fn reserve_student_orientation_certificate(
        &self,
        actor: Uuid,
        event: Uuid,
        participant: Uuid,
    ) -> Result<Value> {
        self.reserve_certificate(actor, event, participant, true)
            .await
    }
    async fn reserve_certificate(
        &self,
        actor: Uuid,
        event_id: Uuid,
        participant: Uuid,
        orientation: bool,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = manager(&mut tx, actor).await?;
        event(&mut tx, actor, &c, event_id, orientation).await?;
        eligible(&mut tx, event_id, participant, orientation).await?;
        let sql = format!(
            "SELECT {CERT_SELECT} FROM aureka_system.education_certificates WHERE event_id=$1::text::uuid AND participant_id=$2::text::uuid AND revoked_at IS NULL FOR UPDATE"
        );
        if let Some(raw) = sqlx::query_scalar::<_, String>(&sql)
            .bind(event_id.to_string())
            .bind(participant.to_string())
            .fetch_optional(&mut *tx)
            .await?
        {
            let result = parse(raw)?;
            tx.commit().await?;
            return Ok(result);
        }
        // Revoked records retain their unique participant binding; never overwrite.
        if sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_system.education_certificates WHERE event_id=$1::text::uuid AND participant_id=$2::text::uuid)")
            .bind(event_id.to_string()).bind(participant.to_string()).fetch_one(&mut *tx).await?{return Err(RpcError::Conflict);}
        let (year,day)=sqlx::query_as::<_,(i32,String)>("SELECT CASE WHEN $3 THEN extract(year FROM p.signed_date)::integer ELSE extract(year FROM e.start_at AT TIME ZONE 'Asia/Pontianak')::integer END,
            CASE WHEN $3 THEN p.signed_date::text ELSE (now() AT TIME ZONE 'Asia/Pontianak')::date::text END
            FROM aureka_system.education_events e JOIN aureka_system.education_participants p ON p.event_id=e.id
            WHERE e.id=$1::text::uuid AND p.id=$2::text::uuid")
            .bind(event_id.to_string()).bind(participant.to_string()).bind(orientation).fetch_one(&mut *tx).await?;
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let n=sqlx::query_scalar::<_,i32>("INSERT INTO aureka_system.education_certificate_counters AS c(certificate_year,last_number) VALUES($1,1)
            ON CONFLICT(certificate_year) DO UPDATE SET last_number=c.last_number+1 WHERE c.last_number<99999999 RETURNING last_number")
            .bind(year).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        let number = format!("{}/{year}/{n:04}", if orientation { "OM" } else { "IHT" });
        let sql=format!("INSERT INTO aureka_system.education_certificates(event_id,participant_id,certificate_number,issue_date,competency_result,issued_by)
            VALUES($1::text::uuid,$2::text::uuid,$3,$4::text::date,$5,$6::text::uuid) RETURNING {CERT_SELECT}");
        let raw = sqlx::query_scalar::<_, String>(&sql)
            .bind(event_id.to_string())
            .bind(participant.to_string())
            .bind(number)
            .bind(day)
            .bind(if orientation {
                "Orientasi Mahasiswa"
            } else {
                "In House Training"
            })
            .bind(actor.to_string())
            .fetch_one(&mut *tx)
            .await?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
    /// Server-owned layout and data snapshot; do not accept arbitrary browser
    /// layouts without a trusted template registry match.
    pub async fn freeze_browser_certificate_snapshot(
        &self,
        actor: Uuid,
        key: Uuid,
        kind: &str,
        layout: Value,
    ) -> Result<Value> {
        let orientation = match kind {
            "student_orientation" => true,
            "in_house_training" => false,
            _ => return Err(RpcError::Invalid),
        };
        if !layout.is_object() || layout.to_string().len() > 32768 {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = manager(&mut tx, actor).await?;
        let (ev, pa) = sqlx::query_as::<_, (String, String)>(
            "SELECT event_id::text,participant_id::text FROM aureka_system.education_certificates
            WHERE id=$1::text::uuid AND issued_by=$2::text::uuid AND revoked_at IS NULL",
        )
        .bind(key.to_string())
        .bind(actor.to_string())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Forbidden)?;
        let ev = Uuid::parse_str(&ev).map_err(|_| RpcError::Database)?;
        let pa = Uuid::parse_str(&pa).map_err(|_| RpcError::Database)?;
        let e = event(&mut tx, actor, &c, ev, orientation).await?;
        let p = eligible(&mut tx, ev, pa, orientation).await?;
        let (old,hash)=sqlx::query_as::<_,(Option<String>,Option<String>)>("SELECT render_snapshot::text,render_snapshot_sha256 FROM aureka_system.education_certificates
            WHERE id=$1::text::uuid AND issued_by=$2::text::uuid AND revoked_at IS NULL FOR UPDATE")
            .bind(key.to_string()).bind(actor.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        if let Some(old) = old {
            let result = serde_json::json!({"snapshot":parse(old)?,"sha256":hash.ok_or(RpcError::Conflict)?,"already_frozen":true});
            tx.commit().await?;
            return Ok(result);
        }
        // Only registered layout may be frozen, with exact JSON equality.
        let template=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_system.education_certificate_templates WHERE template_key=$1 AND layout=$2::text::jsonb)")
            .bind(kind).bind(layout.to_string()).fetch_one(&mut *tx).await?;
        if !template {
            return Err(RpcError::Forbidden);
        }
        let data = if orientation {
            let mut saved = project(
                &p,
                &[
                    "id",
                    "event_id",
                    "participant_type",
                    "source_quality_record_id",
                    "full_name",
                    "institution",
                    "profession_or_program",
                    "participant_role",
                    "activity_name",
                    "period_label",
                    "signed_date",
                    "materials",
                    "status",
                ],
            );
            saved["orientation_notes"] = Value::String(String::new());
            serde_json::json!({"name":p["full_name"],"profession":p["profession_or_program"],"campus":p["institution"],"saved":saved})
        } else {
            serde_json::json!({"event":project(&e,&["id","event_code","title","topic","organizer","room_id","start_at","end_at","venue","instructor_json","learning_objectives","status"]),
            "participant":project(&p,&["id","event_id","participant_type","staff_id","full_name","participant_code","profession_or_program","room_id","status"])})
        };
        let snap = serde_json::json!({"kind":kind,"event_id":ev,"participant_id":pa,"layout":layout,"data":data,
            "verification_event_title":e["title"],"verification_event_date":e["start_at"]});
        let raw = snap.to_string();
        if raw.len() > 65536 {
            return Err(RpcError::Invalid);
        }
        let result=sqlx::query_scalar::<_,String>("UPDATE aureka_system.education_certificates SET render_snapshot=$2::text::jsonb,
            render_snapshot_sha256=encode(sha256(convert_to(($2::text::jsonb)::text,'UTF8')),'hex'),object_path=NULL,file_sha256=NULL
            WHERE id=$1::text::uuid AND render_snapshot IS NULL AND revoked_at IS NULL
            RETURNING jsonb_build_object('snapshot',render_snapshot,'sha256',render_snapshot_sha256,'already_frozen',false)::text")
            .bind(key.to_string()).bind(raw).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        let result = parse(result)?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn complete_in_house_training_certificate(
        &self,
        actor: Uuid,
        key: Uuid,
        path: &str,
        hash: &str,
    ) -> Result<Value> {
        self.complete_certificate(actor, key, path, hash, false)
            .await
    }
    pub async fn complete_student_orientation_certificate(
        &self,
        actor: Uuid,
        key: Uuid,
        path: &str,
        hash: &str,
    ) -> Result<Value> {
        self.complete_certificate(actor, key, path, hash, true)
            .await
    }
    async fn complete_certificate(
        &self,
        actor: Uuid,
        key: Uuid,
        path: &str,
        hash: &str,
        orientation: bool,
    ) -> Result<Value> {
        // Canonical immutable object key; hash is verified out-of-band by the trusted R2 adapter.
        if hash.len() != 64
            || !hash
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || path != format!("{actor}/certificates/{key}/{hash}.pdf")
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = manager(&mut tx, actor).await?;
        let (ev, pa) = sqlx::query_as::<_, (String, String)>(
            "SELECT event_id::text,participant_id::text FROM aureka_system.education_certificates
            WHERE id=$1::text::uuid AND issued_by=$2::text::uuid AND revoked_at IS NULL",
        )
        .bind(key.to_string())
        .bind(actor.to_string())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Forbidden)?;
        let ev = Uuid::parse_str(&ev).map_err(|_| RpcError::Database)?;
        let pa = Uuid::parse_str(&pa).map_err(|_| RpcError::Database)?;
        event(&mut tx, actor, &c, ev, orientation).await?;
        eligible(&mut tx, ev, pa, orientation).await?;
        let sql=format!("UPDATE aureka_system.education_certificates SET bucket_id='aureka-exports',object_path=$2,file_sha256=$3
            WHERE id=$1::text::uuid AND issued_by=$4::text::uuid AND revoked_at IS NULL AND render_snapshot IS NOT NULL AND render_snapshot_sha256 IS NOT NULL
            AND ((object_path IS NULL AND file_sha256 IS NULL) OR (object_path=$2 AND file_sha256=$3)) RETURNING {CERT_SELECT}");
        let raw = sqlx::query_scalar::<_, String>(&sql)
            .bind(key.to_string())
            .bind(path)
            .bind(hash)
            .bind(actor.to_string())
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(RpcError::Conflict)?;
        let result = parse(raw)?;
        tx.commit().await?;
        Ok(result)
    }
}
/// Dedicated public verification projection, no object paths or raw manifests.
pub struct EducationVerification {
    pool: PgPool,
}
impl EducationVerification {
    pub fn new_internal(pool: PgPool) -> Self {
        Self { pool }
    }
    pub async fn verify_education_certificate(&self, code: &str) -> Result<Value> {
        let code = code.trim().to_ascii_uppercase();
        if !(25..=70).contains(&code.len())
            || !code.starts_with("CERT-")
            || !code[5..]
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            return Ok(serde_json::json!({"status":"not_found","valid":false}));
        }
        let raw=sqlx::query_scalar::<_,String>("SELECT CASE WHEN c.revoked_at IS NOT NULL THEN jsonb_build_object('status','revoked','valid',false,'certificate_number',c.certificate_number)
            WHEN c.render_snapshot IS NULL OR c.render_snapshot_sha256 IS NULL OR c.file_sha256 IS NULL OR c.object_path IS NULL OR p.id IS NULL OR e.id IS NULL
            THEN jsonb_build_object('status','not_ready','valid',false)
            ELSE jsonb_build_object('status','valid','valid',true,'certificate_number',c.certificate_number,
            'recipient_name',coalesce(c.render_snapshot#>>'{data,participant,full_name}',c.render_snapshot#>>'{data,name}'),
            'event_title',c.render_snapshot->>'verification_event_title','event_type',e.event_type,'event_date',c.render_snapshot->>'verification_event_date',
            'issue_date',c.issue_date,'issued_at',c.issued_at,'manifest_sha256',c.render_snapshot_sha256,
            'issuer','UPT RSUD Sultan Syarif Mohamad Alkadrie Kota Pontianak','signature_type','AUREKA register verification (not a certified electronic signature)') END::text
            FROM aureka_system.education_certificates c LEFT JOIN aureka_system.education_participants p ON p.id=c.participant_id AND p.event_id=c.event_id
            LEFT JOIN aureka_system.education_events e ON e.id=c.event_id WHERE c.verification_code=$1")
            .bind(code).fetch_optional(&self.pool).await?;
        match raw {
            Some(s) => parse(s),
            None => Ok(serde_json::json!({"status":"not_found","valid":false})),
        }
    }
}

impl QualityRepository {
    pub async fn sync_orientation_participants(&self, actor: Uuid, year: i32) -> Result<Value> {
        if !(2000..=2100).contains(&year) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = manager(&mut tx, actor).await?;
        room_access(&mut tx, actor, &c.role, c.primary, 30).await?;
        sqlx::query("SELECT pg_advisory_xact_lock(63030,$1)")
            .bind(year)
            .execute(&mut *tx)
            .await?;
        let found=sqlx::query_as::<_,(String,String)>("SELECT id::text,title FROM aureka_system.education_events WHERE event_type='orientasi_mahasiswa'
            AND room_id=30 AND extract(year FROM start_at AT TIME ZONE 'Asia/Pontianak')=$1 AND status<>'cancelled' ORDER BY start_at,id LIMIT 2 FOR UPDATE")
            .bind(year).fetch_all(&mut *tx).await?;
        if found.len() > 1 {
            return Err(RpcError::Conflict);
        }
        let (key,title)=match found.into_iter().next(){
            Some(e)=>e,
            None=>sqlx::query_as::<_,(String,String)>("INSERT INTO aureka_system.education_events(event_type,title,topic,organizer,room_id,start_at,end_at,venue,status,certificate_template,created_by)
                VALUES('orientasi_mahasiswa','Orientasi Mahasiswa '||$1::integer,'Orientasi mahasiswa praktik','Tim Koordinasi Pendidikan',30,
                make_timestamptz($1,1,1,0,0,0,'Asia/Pontianak'),make_timestamptz($1+1,1,1,0,0,0,'Asia/Pontianak')-interval '1 second',
                'UPT RSUD Sultan Syarif Mohamad Alkadrie Kota Pontianak','published',jsonb_build_object('title','SERTIFIKAT ORIENTASI MAHASISWA','page','A4-landscape'),$2::text::uuid)
                RETURNING id::text,title").bind(year).bind(actor.to_string()).fetch_one(&mut *tx).await?
        };
        let n=sqlx::query("INSERT INTO aureka_system.education_participants(event_id,participant_type,source_quality_record_id,participant_code,full_name,institution,
            profession_or_program,room_id,participant_role,activity_name,period_label,status,created_by)
            SELECT $1::text::uuid,'student',q.id,q.id::text,btrim(f->>'Nama Mahasiswa'),coalesce(btrim(f->>'Kampus'),''),
            coalesce(nullif(btrim(f->>'Profesi/Prodi'),''),nullif(btrim(f->>'Profesi'),''),nullif(btrim(f->>'Prodi'),''),''),
            30,'Peserta',$2,coalesce(nullif(concat_ws(' s.d. ',nullif(btrim(coalesce(f->>'Tanggal Mulai Praktek',f->>'Tanggal Mulai Praktik')),''),
            nullif(btrim(coalesce(f->>'Tanggal Selesai Praktek',f->>'Tanggal Selesai Praktik')),'')),''),q.record_date::text,''),'registered',$4::text::uuid
            FROM aureka_quality.quality_records q CROSS JOIN LATERAL(SELECT coalesce(q.core_data->'form_fields',q.core_data->'form_data','{}'::jsonb) f)s
            WHERE q.room_id=30 AND q.profile_year=$3 AND q.measurement_grain='activity' AND q.status<>'archived' AND q.archived_at IS NULL
            AND nullif(btrim(f->>'Nama Mahasiswa'),'') IS NOT NULL ON CONFLICT(event_id,source_quality_record_id) DO NOTHING")
            .bind(&key).bind(title).bind(year).bind(actor.to_string()).execute(&mut *tx).await?.rows_affected();
        tx.commit().await?;
        Ok(serde_json::json!({"event_id":key,"inserted":n}))
    }
}
