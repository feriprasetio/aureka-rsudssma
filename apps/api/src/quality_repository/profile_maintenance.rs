//! Superadmin profile maintenance candidates. All mutations share the year lock.
use super::*;
async fn admin_scope(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    room: i64,
    year: i32,
) -> Result<String> {
    let (role, _) = actor_role(tx, actor).await?;
    if role != "ADMIN" {
        return Err(RpcError::Forbidden);
    }
    if !(1900..=2200).contains(&year) || room <= 0 {
        return Err(RpcError::Invalid);
    }
    lock_profile_year(tx, year).await?;
    sqlx::query_scalar::<_, String>(
        "SELECT name FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
    )
    .bind(room)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(RpcError::Conflict)
}
fn normalized(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase()
}
fn clean(p: &Value, k: &str) -> Option<String> {
    field(p, k)
        .map(|s| s.trim_matches(' ').to_owned())
        .filter(|s| !s.is_empty())
}
fn valid_profile(
    p: &Value,
    room: i64,
    year: i32,
    autofill: bool,
) -> Result<(String, String, String)> {
    let code = clean(p, "code")
        .filter(|s| s.chars().count() <= 120)
        .ok_or(RpcError::Invalid)?;
    let title = clean(p, "title")
        .filter(|s| s.chars().count() <= 500)
        .ok_or(RpcError::Invalid)?;
    let grain = clean(p, "measurement_grain").unwrap_or_else(|| "activity".into());
    if integer(p, "room_id") != Some(room)
        || integer(p, "profile_year") != Some(i64::from(year))
        || !allowed_grain(&grain)
        || !p["schema_json"].is_object()
        || !p["options_json"].is_array()
    {
        return Err(RpcError::Invalid);
    }
    let op = clean(p, "target_operator").unwrap_or_else(|| "=".into());
    if !matches!(op.as_str(), "=" | ">=" | "<=" | ">" | "<") {
        return Err(RpcError::Invalid);
    }
    if let Some(s) = clean(p, "target_value")
        && (s.len() > 128
            || !s.bytes().any(|b| b.is_ascii_digit())
            || !s
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-')))
    {
        return Err(RpcError::Invalid);
    }
    if autofill {
        if grain != "patient_episode" {
            return Err(RpcError::Invalid);
        }
        if let Some((prefix, _)) = code.split_once('.')
            && prefix.bytes().all(|b| b.is_ascii_digit())
            && prefix.parse::<i64>().ok() != Some(room)
        {
            return Err(RpcError::Invalid);
        }
    } else if !matches!(
        text(&p["schema_json"], "measurement_type"),
        Some("ratio" | "compliance" | "visit" | "door" | "minutes" | "numeric" | "occurrence")
    ) || !matches!(
        text(&p["schema_json"], "indicator_direction"),
        Some("positive" | "negative")
    ) {
        return Err(RpcError::Invalid);
    }
    Ok((code, title, grain))
}
struct ProfileInsert<'a> {
    room: i64,
    year: i32,
    unit: &'a str,
    payload: &'a Value,
    version: i32,
    code: &'a str,
    title: &'a str,
    grain: &'a str,
}

async fn insert_profile(
    tx: &mut Transaction<'_, Postgres>,
    actor: Uuid,
    input: ProfileInsert<'_>,
) -> Result<Uuid> {
    let ProfileInsert {
        room,
        year,
        unit,
        payload: p,
        version,
        code,
        title,
        grain,
    } = input;
    let key=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.indicator_profiles
        (profile_year,code,room_id,unit_name,title,indicator_type,category,unit_of_measure,target_text,target_operator,target_value,
        numerator_definition,denominator_definition,measurement_grain,schema_json,options_json,version,status,is_active,created_by,updated_by)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11::text::numeric,$12,$13,$14,$15::text::jsonb,$16::text::jsonb,$17,'published',true,$18::text::uuid,$18::text::uuid)
        RETURNING id::text")
        .bind(year).bind(code).bind(room).bind(unit).bind(title).bind(clean(p,"indicator_type")).bind(clean(p,"category"))
        .bind(clean(p,"unit_of_measure")).bind(clean(p,"target_text")).bind(clean(p,"target_operator").unwrap_or_else(||"=".into()))
        .bind(clean(p,"target_value")).bind(clean(p,"numerator_definition")).bind(clean(p,"denominator_definition")).bind(grain)
        .bind(p["schema_json"].to_string()).bind(p["options_json"].to_string()).bind(version).bind(actor.to_string()).fetch_one(&mut **tx).await?;
    Uuid::parse_str(&key).map_err(|_| RpcError::Database)
}
impl QualityRepository {
    pub async fn autofill_missing_indicator_profiles(
        &self,
        actor: Uuid,
        room: i64,
        year: i32,
        profiles: Vec<Value>,
    ) -> Result<Value> {
        if !(2000..=2100).contains(&year) || !(1..=250).contains(&profiles.len()) {
            return Err(RpcError::Invalid);
        }
        let mut seen = HashSet::new();
        for p in &profiles {
            let (code, _, _) = valid_profile(p, room, year, true)?;
            if !seen.insert(normalized(&code)) {
                return Err(RpcError::Invalid);
            }
        }
        let mut tx = self.pool.begin().await?;
        let unit = admin_scope(&mut tx, actor, room, year).await?;
        let mut inserted = 0;
        let mut skipped = 0;
        for p in &profiles {
            let (code, title, grain) = valid_profile(p, room, year, true)?;
            let active=sqlx::query_scalar::<_,i64>("SELECT room_id FROM aureka_quality.indicator_profiles
                WHERE profile_year=$1 AND code=$2 AND is_active AND status IN ('published','draft') FOR SHARE")
                .bind(year).bind(&code).fetch_all(&mut *tx).await?;
            if active.iter().any(|r| *r != room) || active.len() > 1 {
                return Err(RpcError::Conflict);
            }
            if !active.is_empty() {
                skipped += 1;
                continue;
            }
            let version=sqlx::query_scalar::<_,i32>("SELECT coalesce(max(version),0)+1 FROM aureka_quality.indicator_profiles WHERE profile_year=$1 AND code=$2")
                .bind(year).bind(&code).fetch_one(&mut *tx).await?;
            insert_profile(
                &mut tx,
                actor,
                ProfileInsert {
                    room,
                    year,
                    unit: &unit,
                    payload: p,
                    version,
                    code: &code,
                    title: &title,
                    grain: &grain,
                },
            )
            .await?;
            inserted += 1;
        }
        tx.commit().await?;
        Ok(
            serde_json::json!({"success":true,"room_id":room,"profile_year":year,"inserted_profiles":inserted,"skipped_existing":skipped}),
        )
    }
    pub async fn publish_indicator_profile_batch(
        &self,
        actor: Uuid,
        room: i64,
        year: i32,
        profiles: Vec<Value>,
    ) -> Result<Value> {
        if !(1..=250).contains(&profiles.len()) {
            return Err(RpcError::Invalid);
        }
        let mut ids = HashSet::new();
        let mut codes = HashSet::new();
        let mut tx = self.pool.begin().await?;
        let unit = admin_scope(&mut tx, actor, room, year).await?;
        let mut prepared = Vec::new();
        for p in &profiles {
            let prior = id(p, "prior_id")?;
            let (code, title, grain) = valid_profile(p, room, year, false)?;
            if !ids.insert(prior)
                || !codes.insert(normalized(&code))
                || text(p, "status") != Some("published")
                || p["is_active"] != true
            {
                return Err(RpcError::Invalid);
            }
            let (old,version)=sqlx::query_as::<_,(String,i32)>("SELECT code,version FROM aureka_quality.indicator_profiles
                WHERE id=$1::text::uuid AND room_id=$2 AND profile_year=$3 AND status='published' AND is_active FOR UPDATE")
                .bind(prior.to_string()).bind(room).bind(year).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
            let next = version.checked_add(1).ok_or(RpcError::Conflict)?;
            if old != code || integer(p, "version") != Some(i64::from(next)) {
                return Err(RpcError::Conflict);
            }
            prepared.push((prior, code, title, grain, next, p));
        }
        let mut results = Vec::new();
        for (prior, code, title, grain, version, p) in prepared {
            if sqlx::query("UPDATE aureka_quality.indicator_profiles SET status='retired',is_active=false,updated_by=$2::text::uuid,updated_at=now()
                WHERE id=$1::text::uuid AND status='published' AND is_active").bind(prior.to_string()).bind(actor.to_string()).execute(&mut *tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
            let key = insert_profile(
                &mut tx,
                actor,
                ProfileInsert {
                    room,
                    year,
                    unit: &unit,
                    payload: p,
                    version,
                    code: &code,
                    title: &title,
                    grain: &grain,
                },
            )
            .await?;
            results
                .push(serde_json::json!({"prior_id":prior,"id":key,"code":code,"version":version}));
        }
        tx.commit().await?;
        Ok(
            serde_json::json!({"profile_year":year,"room_id":room,"updated_profiles":results.len(),"profiles":results}),
        )
    }
    /// Explicit administrative action, not invoked by migration. References
    /// are checked under the shared profile lock and FK constraints remain required.
    pub async fn delete_unused_indicator_profile(
        &self,
        actor: Uuid,
        profile: Uuid,
    ) -> Result<Value> {
        let mut tx = self.pool.begin().await?;
        let (role, _) = actor_role(&mut tx, actor).await?;
        if role != "ADMIN" {
            return Err(RpcError::Forbidden);
        }
        let year = sqlx::query_scalar::<_, i32>(
            "SELECT profile_year FROM aureka_quality.indicator_profiles WHERE id=$1::text::uuid",
        )
        .bind(profile.to_string())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RpcError::Conflict)?;
        lock_profile_year(&mut tx, year).await?;
        let (room,code,title)=sqlx::query_as::<_,(i64,String,String)>("SELECT room_id,code,title FROM aureka_quality.indicator_profiles
            WHERE id=$1::text::uuid AND profile_year=$2 AND NOT is_active AND status IN ('retired','draft') FOR UPDATE")
            .bind(profile.to_string()).bind(year).fetch_optional(&mut *tx).await?.ok_or(RpcError::Conflict)?;
        let key = profile.to_string();
        let used=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_quality.quality_record_responses WHERE indicator_id=$1::text::uuid)
            OR EXISTS(SELECT 1 FROM aureka_quality.oppe_indicator_rules WHERE profile_id=$1::text::uuid)
            OR EXISTS(SELECT 1 FROM aureka_governance.indicator_proposals WHERE activated_profile_id=$1::text::uuid)
            OR EXISTS(SELECT 1 FROM aureka_quality.quality_records WHERE profile_year=$2 AND room_id=$3 AND (
                (jsonb_typeof(core_data->'indicator_values')='object' AND (core_data->'indicator_values') ?| ARRAY[$4,$1])
                OR (jsonb_typeof(subject_json->'indicator_values')='object' AND (subject_json->'indicator_values') ?| ARRAY[$4,$1])))")
            .bind(&key).bind(year).bind(room).bind(&code).fetch_one(&mut *tx).await?;
        if used {
            return Err(RpcError::Conflict);
        }
        if sqlx::query("DELETE FROM aureka_quality.indicator_profiles WHERE id=$1::text::uuid AND NOT is_active AND status IN ('retired','draft')")
            .bind(&key).execute(&mut *tx).await?.rows_affected()!=1{return Err(RpcError::Conflict);}
        tx.commit().await?;
        Ok(
            serde_json::json!({"deleted":true,"id":profile,"code":code,"title":title,"room_id":room,"profile_year":year}),
        )
    }
}

impl QualityRepository {
    /// Trusted maintenance path. Source is pinned to a commit; expected SHA
    /// comes from an independently reviewed immutable import manifest.
    /// Existing published definitions are never overwritten.
    pub(crate) async fn import_quality_profile_chunk(
        &self,
        actor: Uuid,
        filename: &str,
        expected_sha: &str,
    ) -> Result<usize> {
        const LIMIT: usize = 4_000_000;
        if !(6..=120).contains(&filename.len())
            || !filename.ends_with(".json")
            || filename.contains("..")
            || !filename
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            || expected_sha.len() != 64
            || !expected_sha
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(RpcError::Invalid);
        }
        {
            let mut tx = self.pool.begin().await?;
            let (role, _) = actor_role(&mut tx, actor).await?;
            if role != "ADMIN" {
                return Err(RpcError::Forbidden);
            }
            tx.commit().await?;
        }
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .map_err(|_| RpcError::Database)?;
        let url = format!(
            "https://raw.githubusercontent.com/feriprasetio/AUREKA-Hospital-Quality-Intelligence/2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311/data/quality-profile-2026/{filename}"
        );
        let mut response = client
            .get(url)
            .send()
            .await
            .map_err(|_| RpcError::Database)?;
        if response.status() != reqwest::StatusCode::OK
            || response.content_length().is_some_and(|n| n > LIMIT as u64)
        {
            return Err(RpcError::Conflict);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| RpcError::Database)? {
            if bytes
                .len()
                .checked_add(chunk.len())
                .is_none_or(|n| n > LIMIT)
            {
                return Err(RpcError::Invalid);
            }
            bytes.extend_from_slice(&chunk);
        }
        let mut tx = self.pool.begin().await?;
        let (role, _) = actor_role(&mut tx, actor).await?;
        if role != "ADMIN" {
            return Err(RpcError::Forbidden);
        }
        let actual = sqlx::query_scalar::<_, String>("SELECT encode(sha256($1::bytea),'hex')")
            .bind(&bytes)
            .fetch_one(&mut *tx)
            .await?;
        if actual != expected_sha {
            return Err(RpcError::Conflict);
        }
        let profiles: Vec<Value> = serde_json::from_slice(&bytes).map_err(|_| RpcError::Invalid)?;
        if !(1..=500).contains(&profiles.len()) {
            return Err(RpcError::Invalid);
        }
        lock_profile_year(&mut tx, 2026).await?;
        let mut seen = HashSet::new();
        let mut n = 0;
        for p in &profiles {
            let room = integer(p, "room_id")
                .filter(|n| *n > 0)
                .ok_or(RpcError::Invalid)?;
            let (code, title, grain) = valid_profile(p, room, 2026, false)?;
            if !seen.insert(normalized(&code)) {
                return Err(RpcError::Invalid);
            }
            let unit = sqlx::query_scalar::<_, String>(
                "SELECT name FROM public.master_rooms WHERE id=$1 AND is_active FOR SHARE",
            )
            .bind(room)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(RpcError::Conflict)?;
            if sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM aureka_quality.indicator_profiles WHERE profile_year=2026 AND code=$1)")
                .bind(&code).fetch_one(&mut *tx).await?{return Err(RpcError::Conflict);}
            insert_profile(
                &mut tx,
                actor,
                ProfileInsert {
                    room,
                    year: 2026,
                    unit: &unit,
                    payload: p,
                    version: 1,
                    code: &code,
                    title: &title,
                    grain: &grain,
                },
            )
            .await?;
            n += 1;
        }
        tx.commit().await?;
        Ok(n)
    }
}
