//! Scoped indicator-profile replacement. Candidate only; preserve source history
//! mappings and abort on ambiguous mappings or JSON key collisions.
use super::*;
use std::collections::HashMap;

pub(super) fn validate_profiles(b: &Batch) -> Result<()> {
    let profiles = b.profiles.as_array().ok_or(RpcError::Invalid)?;
    if !(1..=500).contains(&profiles.len()) {
        return Err(RpcError::Invalid);
    }
    let mut codes = HashSet::new();
    let mut ids = HashSet::new();
    for p in profiles {
        let code = text(p, "code")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or(RpcError::Invalid)?;
        if !codes.insert(code.to_uppercase())
            || !text(p, "title").is_some_and(|s| !s.trim().is_empty())
            || integer(p, "room_id") != Some(b.room)
            || !text(p, "measurement_grain").is_some_and(allowed_grain)
            || !p.get("schema_json").is_some_and(Value::is_object)
            || !p.get("options_json").is_some_and(Value::is_array)
        {
            return Err(RpcError::Invalid);
        }
        for o in p["options_json"].as_array().ok_or(RpcError::Invalid)? {
            if optional(o, "code").is_some_and(|s| !matches!(s.as_str(), "1" | "2" | "3")) {
                return Err(RpcError::Invalid);
            }
        }
        if let Some(source) = text(p, "source_id")
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let id = Uuid::parse_str(source).map_err(|_| RpcError::Invalid)?;
            if !ids.insert(id) {
                return Err(RpcError::Conflict);
            }
        }
    }
    Ok(())
}

fn trimmed(p: &Value, key: &str) -> Option<String> {
    field(p, key)
        .map(|s| s.trim_matches(' ').to_owned())
        .filter(|s| !s.is_empty())
}

pub(super) async fn replace_profiles(
    tx: &mut Transaction<'_, Postgres>,
    b: &Batch,
    actor: Uuid,
) -> Result<Value> {
    validate_profiles(b)?;
    let active = sqlx::query_as::<_, (String, String, i32)>(
        "SELECT id::text,code,version
        FROM aureka_quality.indicator_profiles WHERE profile_year=$1 AND room_id=$2
        AND is_active AND status IN ('published','draft') ORDER BY version DESC,id FOR UPDATE",
    )
    .bind(b.year)
    .bind(b.room)
    .fetch_all(&mut **tx)
    .await?;
    let profiles = b.profiles.as_array().ok_or(RpcError::Invalid)?;
    let mut prepared = Vec::new();
    let mut matched = HashSet::new();
    let mut matched_codes = HashSet::new();
    let mut code_map = HashMap::new();
    for p in profiles {
        let code = trimmed(p, "code").ok_or(RpcError::Invalid)?;
        let source_id = trimmed(p, "source_id")
            .and_then(|s| Uuid::parse_str(&s).ok())
            .map(|u| u.to_string());
        let source_code = trimmed(p, "source_code").unwrap_or_else(|| code.clone());
        let prior = source_id
            .as_ref()
            .and_then(|id| active.iter().find(|a| &a.0 == id))
            .or_else(|| active.iter().find(|a| a.1 == source_code))
            .or_else(|| active.iter().find(|a| a.1 == code));
        if let Some(old) = prior {
            if !matched.insert(old.0.clone()) || !matched_codes.insert(old.1.clone()) {
                return Err(RpcError::Conflict);
            }
            if old.1 != code && code_map.insert(old.1.clone(), code.clone()).is_some() {
                return Err(RpcError::Conflict);
            }
        }
        prepared.push((p, code, prior.map(|a| a.1.clone())));
    }
    let map_json = serde_json::to_string(&code_map).map_err(|_| RpcError::Database)?;
    // Check the original JSON key set, including archived rows. A chain/cycle is
    // allowed only when every destination already present will itself be moved.
    let collision=sqlx::query_scalar::<_,bool>("SELECT EXISTS(
        SELECT 1 FROM aureka_quality.quality_records q
        CROSS JOIN LATERAL (VALUES(q.core_data->'indicator_values'),(q.subject_json->'indicator_values')) v(obj)
        CROSS JOIN LATERAL jsonb_each_text($3::text::jsonb) m(old_key,new_key)
        WHERE q.room_id=$1 AND q.profile_year=$2 AND jsonb_typeof(v.obj)='object'
        AND v.obj ? m.old_key AND v.obj ? m.new_key AND NOT ($3::text::jsonb ? m.new_key))")
        .bind(b.room).bind(b.year).bind(&map_json).fetch_one(&mut **tx).await?;
    if collision {
        return Err(RpcError::Conflict);
    }
    let retired = sqlx::query(
        "UPDATE aureka_quality.indicator_profiles SET status='retired',is_active=false,
        updated_by=$3::text::uuid,updated_at=now() WHERE room_id=$1 AND profile_year=$2
        AND is_active AND status IN ('published','draft')",
    )
    .bind(b.room)
    .bind(b.year)
    .bind(actor.to_string())
    .execute(&mut **tx)
    .await?
    .rows_affected();
    let mut id_map = Vec::new();
    for (p, code, prior_code) in prepared {
        let version = sqlx::query_scalar::<_, i32>(
            "SELECT coalesce(max(version),0)+1 FROM aureka_quality.indicator_profiles
            WHERE profile_year=$1 AND code=$2",
        )
        .bind(b.year)
        .bind(&code)
        .fetch_one(&mut **tx)
        .await?;
        let target = match p.get("target_value") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) if s.is_empty() => None,
            Some(Value::String(s))
                if s.len() <= 128
                    && s.bytes().any(|b| b.is_ascii_digit())
                    && s.bytes().all(|b| {
                        b.is_ascii_digit() || matches!(b, b'.' | b'+' | b'-' | b'e' | b'E')
                    }) =>
            {
                Some(s.as_str())
            }
            _ => return Err(RpcError::Invalid),
        };
        // Capture historical IDs before inserting any replacement, avoiding remapping
        // new IDs during a code rename cycle.
        let historical = if let Some(old_code) = prior_code {
            sqlx::query_scalar::<_, String>(
                "SELECT id::text FROM aureka_quality.indicator_profiles
                WHERE room_id=$1 AND profile_year=$2 AND code=$3 AND NOT is_active ORDER BY id",
            )
            .bind(b.room)
            .bind(b.year)
            .bind(old_code)
            .fetch_all(&mut **tx)
            .await?
        } else {
            Vec::new()
        };
        let new_id=sqlx::query_scalar::<_,String>("INSERT INTO aureka_quality.indicator_profiles
            (profile_year,code,room_id,unit_name,title,indicator_type,category,unit_of_measure,target_text,
             target_operator,target_value,numerator_definition,denominator_definition,measurement_grain,
             schema_json,options_json,version,status,is_active,created_by,updated_by)
            VALUES($1,$2,$3,coalesce($4,(SELECT name FROM public.master_rooms WHERE id=$3)),$5,$6,$7,$8,$9,$10,
                   $11::text::numeric,$12,$13,$14,$15::text::jsonb,$16::text::jsonb,$17,'published',true,$18::text::uuid,$18::text::uuid)
            RETURNING id::text")
            .bind(b.year).bind(&code).bind(b.room).bind(trimmed(p,"unit_name")).bind(trimmed(p,"title"))
            .bind(trimmed(p,"indicator_type")).bind(trimmed(p,"category")).bind(trimmed(p,"unit_of_measure"))
            .bind(trimmed(p,"target_text")).bind(trimmed(p,"target_operator").unwrap_or_else(|| "=".into()))
            .bind(target).bind(trimmed(p,"numerator_definition")).bind(trimmed(p,"denominator_definition"))
            .bind(text(p,"measurement_grain")).bind(p["schema_json"].to_string()).bind(p["options_json"].to_string())
            .bind(version).bind(actor.to_string()).fetch_one(&mut **tx).await?;
        for old_id in historical {
            id_map.push(serde_json::json!({"old_id":old_id,"new_id":new_id}));
        }
    }
    let relinked=sqlx::query("UPDATE aureka_quality.quality_record_responses rr SET
        indicator_id=(m->>'new_id')::uuid,updated_at=now()
        FROM jsonb_array_elements($3::text::jsonb) m
        WHERE rr.indicator_id=(m->>'old_id')::uuid AND EXISTS(SELECT 1 FROM aureka_quality.quality_records q
        WHERE q.id=rr.record_id AND q.room_id=$1 AND q.profile_year=$2)")
        .bind(b.room).bind(b.year).bind(serde_json::to_string(&id_map).map_err(|_| RpcError::Database)?)
        .execute(&mut **tx).await?.rows_affected();
    let rekeyed = if code_map.is_empty() {
        0
    } else {
        sqlx::query("UPDATE aureka_quality.quality_records q SET
            core_data=CASE WHEN jsonb_typeof(q.core_data->'indicator_values')='object' THEN
                jsonb_set(q.core_data,'{indicator_values}',(SELECT coalesce(jsonb_object_agg(
                coalesce($3::text::jsonb->>e.key,e.key),e.value),'{}'::jsonb)
                FROM jsonb_each(q.core_data->'indicator_values') e),true) ELSE q.core_data END,
            subject_json=CASE WHEN jsonb_typeof(q.subject_json->'indicator_values')='object' THEN
                jsonb_set(q.subject_json,'{indicator_values}',(SELECT coalesce(jsonb_object_agg(
                coalesce($3::text::jsonb->>e.key,e.key),e.value),'{}'::jsonb)
                FROM jsonb_each(q.subject_json->'indicator_values') e),true) ELSE q.subject_json END,
            updated_at=now() WHERE q.room_id=$1 AND q.profile_year=$2 AND EXISTS(
                SELECT 1 FROM jsonb_object_keys($3::text::jsonb) k WHERE
                (jsonb_typeof(q.core_data->'indicator_values')='object' AND (q.core_data->'indicator_values') ? k)
                OR (jsonb_typeof(q.subject_json->'indicator_values')='object' AND (q.subject_json->'indicator_values') ? k))")
            .bind(b.room).bind(b.year).bind(&map_json).execute(&mut **tx).await?.rows_affected()
    };
    Ok(
        serde_json::json!({"profile_year":b.year,"scope_room_id":b.room,"imported_profiles":profiles.len(),
        "retired_profiles":retired,"relinked_responses":relinked,"rekeyed_audit_records":rekeyed}),
    )
}
