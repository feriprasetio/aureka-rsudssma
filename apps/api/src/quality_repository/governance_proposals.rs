//! Indicator proposal workflow. Explicit identity fields replace auth.uid defaults.
use super::governance_rpc::{me, source_role, write_audit};
use super::*;

async fn log_event(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    c: &super::governance_rpc::Caller,
    id: Uuid,
    event: &str,
    note: &str,
    detail: Value,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO aureka_governance.indicator_proposal_events
        (proposal_id,event_type,actor_user_id,actor_name,actor_role,note,detail)
        VALUES($1::text::uuid,$2,$3::text::uuid,$4,$5,$6,$7::text::jsonb)",
    )
    .bind(id.to_string())
    .bind(event)
    .bind(actor.to_string())
    .bind(c.name.as_deref())
    .bind(&c.role)
    .bind(note)
    .bind(detail.to_string())
    .execute(&mut **tx)
    .await?;
    let mut audit = detail.as_object().cloned().ok_or(RpcError::Invalid)?;
    audit.insert("note".into(), Value::String(note.into()));
    write_audit(
        tx,
        actor,
        c,
        event,
        "indicator_proposal",
        Some(&id.to_string()),
        Value::Object(audit),
    )
    .await
}
fn required(p: &Value, key: &str, min: usize) -> Result<String> {
    let s = text(p, key).unwrap_or("").trim_matches(' ');
    if s.chars().count() < min || s.chars().count() > 10000 {
        return Err(RpcError::Invalid);
    }
    Ok(s.to_owned())
}
fn opt_id(p: &Value) -> Result<Option<Uuid>> {
    match optional(p, "id") {
        None => Ok(None),
        Some(s) => Uuid::parse_str(&s).map(Some).map_err(|_| RpcError::Invalid),
    }
}
fn decimal(p: &Value) -> Result<Option<String>> {
    let Some(s) = optional(p, "target_value") else {
        return Ok(None);
    };
    if s.len() > 128
        || !s.bytes().any(|b| b.is_ascii_digit())
        || !s
            .bytes()
            .all(|b| b.is_ascii_digit() || b".+-eE".contains(&b))
    {
        return Err(RpcError::Invalid);
    }
    Ok(Some(s))
}
impl QualityRepository {
    pub async fn gov_indicator_proposal_list(&self, actor: Uuid) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(
            c.role.as_str(),
            "ADMIN"
                | "PMKP"
                | "MANAGEMENT"
                | "KABID"
                | "PIC"
                | "DEWAN_PENGAWAS"
                | "DIREKTUR"
                | "VALIDATOR"
        ) {
            return Err(RpcError::Forbidden);
        }
        let raw=sqlx::query_scalar::<_,String>("SELECT jsonb_build_object('role',$1::text,
            'can_review',$1 IN ('ADMIN','PMKP'),'can_activate',$1 IN ('ADMIN','PMKP'),
            'rows',coalesce((SELECT jsonb_agg(to_jsonb(p)||jsonb_build_object('room_name',mr.name) ORDER BY p.submitted_at DESC,p.id)
            FROM aureka_governance.indicator_proposals p JOIN public.master_rooms mr ON mr.id=p.room_id
            WHERE $1 IN ('ADMIN','PMKP','MANAGEMENT','DEWAN_PENGAWAS','DIREKTUR')
            OR ($1 IN ('KABID','VALIDATOR') AND p.room_id=$2)
            OR ($1='PIC' AND p.submitted_by=$3::text::uuid)),'[]'::jsonb))::text")
            .bind(&c.role).bind(c.primary).bind(actor.to_string()).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        serde_json::from_str(&raw).map_err(|_| RpcError::Database)
    }
    pub async fn gov_indicator_proposal_save(&self, actor: Uuid, p: Value) -> Result<Uuid> {
        if !p.is_object() {
            return Err(RpcError::Invalid);
        }
        let id = opt_id(&p)?;
        let room = integer(&p, "room_id")
            .filter(|n| *n > 0)
            .ok_or(RpcError::Invalid)?;
        let year = integer(&p, "profile_year")
            .filter(|n| (2024..=2200).contains(n))
            .ok_or(RpcError::Invalid)? as i32;
        let title = required(&p, "title", 5)?;
        let rationale = required(&p, "rationale", 20)?;
        let unit = required(&p, "unit_of_measure", 1)?;
        let num = required(&p, "numerator_definition", 5)?;
        let den = required(&p, "denominator_definition", 5)?;
        let grain = text(&p, "measurement_grain")
            .filter(|g| allowed_grain(g))
            .ok_or(RpcError::Invalid)?;
        let direction = text(&p, "indicator_direction")
            .filter(|d| matches!(*d, "positive" | "negative"))
            .ok_or(RpcError::Invalid)?;
        let measurement = text(&p, "measurement_type")
            .filter(|d| {
                matches!(
                    *d,
                    "ratio"
                        | "compliance"
                        | "visit"
                        | "door"
                        | "minutes"
                        | "numeric"
                        | "occurrence"
                )
            })
            .ok_or(RpcError::Invalid)?;
        let operator = text(&p, "target_operator").unwrap_or("=");
        if !matches!(operator, ">=" | "<=" | "=" | ">" | "<") {
            return Err(RpcError::Invalid);
        }
        let target = decimal(&p)?;
        let proposed = optional(&p, "proposed_code")
            .map(|s| s.trim_matches(' ').to_owned())
            .filter(|s| !s.is_empty());
        if proposed.as_ref().is_some_and(|s| s.chars().count() > 40) {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        if !matches!(c.role.as_str(), "ADMIN" | "PMKP" | "PIC") {
            return Err(RpcError::Forbidden);
        }
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        if c.role == "PIC" && c.primary != Some(room) {
            return Err(RpcError::Forbidden);
        }
        let active = sqlx::query_scalar::<_, i64>(
            "SELECT id FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
        )
        .bind(room)
        .fetch_optional(&mut *tx)
        .await?;
        if active.is_none() {
            return Err(RpcError::Conflict);
        }
        let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_governance.indicator_proposals AS t
            (id,room_id,profile_year,proposed_code,title,indicator_type,category,rationale,unit_of_measure,target_text,target_operator,target_value,
             numerator_definition,denominator_definition,measurement_grain,indicator_direction,measurement_type,submitted_by,submitter_name)
            SELECT coalesce($1::text::uuid,gen_random_uuid()),$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12::text::numeric,
            $13,$14,$15,$16,$17,$18::text::uuid,$19
            WHERE $1::text IS NULL OR EXISTS(SELECT 1 FROM aureka_governance.indicator_proposals WHERE id=$1::text::uuid)
            ON CONFLICT(id) DO UPDATE SET profile_year=excluded.profile_year,proposed_code=excluded.proposed_code,
            title=excluded.title,indicator_type=excluded.indicator_type,category=excluded.category,rationale=excluded.rationale,
            unit_of_measure=excluded.unit_of_measure,target_text=excluded.target_text,target_operator=excluded.target_operator,target_value=excluded.target_value,
            numerator_definition=excluded.numerator_definition,denominator_definition=excluded.denominator_definition,
            measurement_grain=excluded.measurement_grain,indicator_direction=excluded.indicator_direction,measurement_type=excluded.measurement_type,
            status='diajukan',review_note='',reviewed_by=NULL,reviewer_name=NULL,reviewed_at=NULL,updated_at=now()
            WHERE t.submitted_by=excluded.submitted_by AND t.room_id=excluded.room_id AND t.status='perlu_revisi'
            RETURNING id::text")
            .bind(id.map(|i|i.to_string())).bind(room).bind(year).bind(proposed).bind(title)
            .bind(optional(&p,"indicator_type").unwrap_or_else(||"IMP-Unit".into())).bind(text(&p,"category").unwrap_or(""))
            .bind(rationale).bind(unit).bind(text(&p,"target_text").unwrap_or("")).bind(operator).bind(target)
            .bind(num).bind(den).bind(grain).bind(direction).bind(measurement).bind(actor.to_string()).bind(c.name.as_deref().unwrap_or("Pengguna AUREKA"))
            .fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        let key = Uuid::parse_str(&key).map_err(|_| RpcError::Database)?;
        log_event(
            &mut tx,
            actor,
            &c,
            key,
            if id.is_some() {
                "diperbarui"
            } else {
                "diajukan"
            },
            if id.is_some() {
                "Usulan direvisi dan diajukan ulang."
            } else {
                "Usulan indikator diajukan untuk telaah Komite PMKP."
            },
            serde_json::json!({"room_id":room,"profile_year":year}),
        )
        .await?;
        tx.commit().await?;
        Ok(key)
    }
    pub async fn gov_indicator_proposal_review(
        &self,
        actor: Uuid,
        id: Uuid,
        decision: &str,
        note: &str,
    ) -> Result<()> {
        let next = match decision {
            "setujui" => "disetujui",
            "revisi" => "perlu_revisi",
            "tolak" => "ditolak",
            _ => return Err(RpcError::Invalid),
        };
        if (decision != "setujui" && note.trim_matches(' ').chars().count() < 10)
            || note.chars().count() > 10000
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        source_role(&c)?;
        let n=sqlx::query("UPDATE aureka_governance.indicator_proposals SET status=$2,reviewed_by=$3::text::uuid,
            reviewer_name=$4,review_note=$5,reviewed_at=now(),updated_at=now()
            WHERE id=$1::text::uuid AND submitted_by<>$3::text::uuid AND status IN ('diajukan','perlu_revisi')")
            .bind(id.to_string()).bind(next).bind(actor.to_string()).bind(c.name.as_deref()).bind(note)
            .execute(&mut *tx).await?.rows_affected();
        if n != 1 {
            return Err(RpcError::Conflict);
        }
        log_event(
            &mut tx,
            actor,
            &c,
            id,
            next,
            note,
            serde_json::json!({"decision":decision}),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn gov_indicator_proposal_activate(
        &self,
        actor: Uuid,
        id: Uuid,
        code: &str,
    ) -> Result<Uuid> {
        let code = code.trim_matches(' ');
        if !(1..=40).contains(&code.len())
            || !code.as_bytes()[0].is_ascii_alphanumeric()
            || !code
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err(RpcError::Invalid);
        }
        let mut tx = self.pool.begin().await?;
        let c = me(&mut tx, actor).await?;
        source_role(&c)?;
        let year=sqlx::query_scalar::<_,i32>("SELECT profile_year FROM aureka_governance.indicator_proposals WHERE id=$1::text::uuid AND status='disetujui'")
            .bind(id.to_string()).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        lock_profile_year(&mut tx, year).await?;
        let room = sqlx::query_scalar::<_, i64>(
            "SELECT room_id FROM aureka_governance.indicator_proposals
            WHERE id=$1::text::uuid AND status='disetujui' AND profile_year=$2 FOR UPDATE",
        )
        .bind(id.to_string())
        .bind(year)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Conflict)?;
        room_access(&mut tx, actor, &c.role, c.primary, room).await?;
        let name = sqlx::query_scalar::<_, String>(
            "SELECT name FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
        )
        .bind(room)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Conflict)?;
        let exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM aureka_quality.indicator_profiles
            WHERE profile_year=$1 AND lower(code)=lower($2) AND is_active AND status='published')",
        )
        .bind(year)
        .bind(code)
        .fetch_one(&mut *tx)
        .await?;
        if exists {
            return Err(RpcError::Conflict);
        }
        let version = sqlx::query_scalar::<_, i32>(
            "SELECT coalesce(max(version),0)+1 FROM aureka_quality.indicator_profiles
            WHERE profile_year=$1 AND lower(code)=lower($2)",
        )
        .bind(year)
        .bind(code)
        .fetch_one(&mut *tx)
        .await?;
        let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.indicator_profiles
            (profile_year,code,room_id,unit_name,title,indicator_type,category,unit_of_measure,target_text,target_operator,target_value,
            numerator_definition,denominator_definition,measurement_grain,schema_json,options_json,version,status,is_active,created_by,updated_by)
            SELECT profile_year,$2,room_id,$3,title,indicator_type,nullif(category,''),unit_of_measure,nullif(target_text,''),target_operator,target_value,
            numerator_definition,denominator_definition,measurement_grain,jsonb_build_object('indicator_direction',indicator_direction,'measurement_type',measurement_type),
            '[]'::jsonb,$4,'published',true,$5::text::uuid,$5::text::uuid FROM aureka_governance.indicator_proposals WHERE id=$1::text::uuid
            RETURNING id::text").bind(id.to_string()).bind(code).bind(name).bind(version).bind(actor.to_string()).fetch_one(&mut *tx).await?;
        let key = Uuid::parse_str(&key).map_err(|_| RpcError::Database)?;
        sqlx::query("UPDATE aureka_governance.indicator_proposals SET status='aktif',activated_by=$2::text::uuid,
            activated_at=now(),activated_profile_id=$3::text::uuid,updated_at=now() WHERE id=$1::text::uuid")
            .bind(id.to_string()).bind(actor.to_string()).bind(key.to_string()).execute(&mut *tx).await?;
        log_event(
            &mut tx,
            actor,
            &c,
            id,
            "diaktifkan",
            "Profil indikator baru berhasil diaktifkan ke katalog mutu.",
            serde_json::json!({"profile_id":key,"code":code,"version":version}),
        )
        .await?;
        tx.commit().await?;
        Ok(key)
    }
}
