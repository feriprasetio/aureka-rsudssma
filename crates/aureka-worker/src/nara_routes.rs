//! Private authenticated NARA gateway. No raw clinical, staff or document
//! reads; no caller-supplied context or assistant messages trusted.
use crate::{
    nara_provider,
    native_auth::AuthError,
    native_auth_routes::{bounded_body, connect_binding, fail, respond, token},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_postgres::{Client, Transaction};
use worker::{Env, Method, Request, Response};
#[derive(Deserialize)]
struct Input {
    question: Option<String>,
    session_id: Option<String>,
    turn_id: Option<String>,
    module_slug: Option<String>,
    room_id: Option<i64>,
    period_scope: Option<String>,
    preferred_provider: Option<String>,
    warmup: Option<bool>,
    routing_status: Option<bool>,
    #[serde(rename = "task")]
    _task: Option<String>,
    #[serde(rename = "clinical_workspace")]
    _clinical_workspace: Option<bool>,
    attachment_summary: Option<Value>,
    attachment_file_hash: Option<String>,
    #[serde(rename = "history")]
    _history: Option<Vec<Value>>,
    #[serde(rename = "page")]
    _page: Option<String>,
    #[serde(rename = "privacy_confirmed")]
    _privacy_confirmed: Option<bool>,
    use_operational_context: Option<bool>,
    profile_year: Option<i32>,
}
type R<T> = std::result::Result<T, AuthError>;
pub fn handles(p: &str) -> bool {
    p == aureka_engine::nara_summary::PATH
        || matches!(
            p,
            "/functions/v1/nara-ai" | "/functions/v1/aureka-tanya" | "/api/v1/nara/chat"
        )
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
fn secret_free(s: &str) -> bool {
    if s.is_empty()
        || s.chars().count() > 12000
        || s.contains('\0')
        || s.contains("KIRIM_PENGINGAT")
    {
        return false;
    }
    let lower = s.to_lowercase();
    ![
        "api_key",
        "api key",
        "bearer ",
        "password:",
        "-----begin private key",
    ]
    .iter()
    .any(|x| lower.contains(x))
}

fn sanitize_module_slug(m: Option<&str>) -> R<String> {
    let raw = m.unwrap_or("").trim().to_lowercase();
    if raw.is_empty() {
        return Ok("all-modules".to_string());
    }
    if raw.len() > 64
        || !raw
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
    {
        return Err(AuthError::Invalid);
    }
    Ok(raw)
}

fn module_prompt(slug: &str) -> (&'static str, i32) {
    match slug {
        "clinical-pathway" | "clinical_pathway" | "clinical-audit" | "clinical-ppk" => (
            "Konteks kinerja klinis: Clinical Pathway, PPK, audit medis/mortalitas, dan OPPE/FPPE.",
            1400,
        ),
        "safety" | "ikp_keselamatan" | "risk" => (
            "Konteks keselamatan pasien, IKP, investigasi RCA, budaya keselamatan HSOPSC, Risk Register, dan FMEA.",
            1400,
        ),
        "regulasi-sk" | "regulasi-spo" | "regulasi-profil" | "akreditasi" => (
            "Konteks tata kelola, regulasi SK/SPO, dan kesiapan akreditasi STARKES (PMKP, SKP, TKRS, KPS, PPI, MRMIK).",
            1400,
        ),
        "realcost" | "spm" | "staff" => (
            "Konteks operasional rumah sakit: SPM 38 unit, analisis Realcost vs INA-CBG, eMesys, dan manajemen SDM.",
            1400,
        ),
        "icd10_coding" => (
            "Konteks koding ICD-10 dan telaah diagnosis klinis; sertakan catatan verifikasi terhadap kamus internal.",
            1200,
        ),
        "riset_statistik" => (
            "Konteks biostatistik, analisis tren indikator mutu, dan metodologi evaluasi rumah sakit.",
            1400,
        ),
        _ => (
            "Konteks lintas seluruh 32 modul rumah sakit: mutu, klinis, keselamatan, risiko, akreditasi STARKES, regulasi/draf surat/SPO, SDM, diklat, operasional, dan realcost.",
            1400,
        ),
    }
}
struct Principal {
    user: String,
    session: String,
    role: String,
    primary: Option<i64>,
}
async fn authorize(tx: &Transaction<'_>, token: &str) -> R<Principal> {
    tx.batch_execute(include_str!("clear_probe_context.sql"))
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let safe=tx.query_one("SELECT current_user='aureka_nara_runtime' AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreaterole
        AND (SELECT count(*)=7 AND bool_and(c.relrowsecurity AND c.relforcerowsecurity AND NOT pg_has_role(current_user,c.relowner,'MEMBER'))
        FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE (n.nspname,c.relname) IN
        (('aureka_auth','access_sessions'),('aureka_auth','auth_users'),('aureka_system','user_profiles'),('aureka_system','app_roles'),
        ('public','nara_sessions'),('public','nara_messages'),('aureka_auth','login_rate_windows')))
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
    let r=tx.query_opt("SELECT s.user_id::text,s.id::text,r.code,p.primary_room_id
        FROM aureka_auth.access_sessions s JOIN aureka_auth.auth_users u ON u.id=s.user_id
        JOIN aureka_system.user_profiles p ON p.user_id=u.id JOIN aureka_system.app_roles r ON r.id=p.role_id
        WHERE s.token_digest=sha256(convert_to($1,'UTF8')) AND s.revoked_at IS NULL AND s.expires_at>now() AND s.created_at<=now()
        AND p.is_active AND p.deactivated_at IS NULL AND NOT p.must_change_password AND u.disabled_at IS NULL AND r.is_active",
        &[&token]).await.map_err(|_|AuthError::Unavailable)?.ok_or(AuthError::Denied)?;
    let who = Principal {
        user: r.try_get(0).map_err(|_| AuthError::Unavailable)?,
        session: r.try_get(1).map_err(|_| AuthError::Unavailable)?,
        role: r.try_get(2).map_err(|_| AuthError::Unavailable)?,
        primary: r.try_get(3).map_err(|_| AuthError::Unavailable)?,
    };
    if !matches!(
        who.role.as_str(),
        "ADMIN"
            | "PMKP"
            | "MANAGEMENT"
            | "KABID"
            | "DIREKTUR"
            | "DEWAN_PENGAWAS"
            | "PIC"
            | "VALIDATOR"
    ) {
        return Err(AuthError::Denied);
    }
    tx.query_one("SELECT set_config('app.current_user_id',$1,true),set_config('app.current_session_id',$2,true)",&[&who.user,&who.session]).await.map_err(|_|AuthError::Unavailable)?;
    Ok(who)
}
async fn permitted_room(tx: &Transaction<'_>, p: &Principal, room: Option<i64>) -> R<()> {
    if let Some(room) = room {
        if room <= 0 {
            return Err(AuthError::Invalid);
        }
        let row=tx.query_one("SELECT EXISTS(SELECT 1 FROM public.master_rooms m WHERE m.id=$1 AND m.is_active AND
            ($2 IN ('ADMIN','PMKP') OR m.id=$3 OR EXISTS(SELECT 1 FROM aureka_system.user_room_assignments a
             WHERE a.user_id=$4::text::uuid AND a.room_id=m.id AND a.is_active)))",&[&room,&p.role,&p.primary,&p.user])
            .await.map_err(|_|AuthError::Unavailable)?;
        if row.try_get::<_, bool>(0).ok() != Some(true) {
            return Err(AuthError::Denied);
        }
    }
    Ok(())
}
/// One explicitly requested, approved unit-year quality aggregate. Never
/// exports names, unit IDs, free text, record IDs, diagnoses or row-level data.
/// Whole partition is suppressed on any positive cell below five. No
/// arbitrary SQL, no provider-side retrieval or cache of live data.
async fn scoped_quality_context(
    tx: &Transaction<'_>,
    p: &Principal,
    room: i64,
    year: i32,
) -> R<Option<Value>> {
    if !(2000..=2099).contains(&year) {
        return Err(AuthError::Invalid);
    }
    permitted_room(tx, p, Some(room)).await?;
    let allowed=tx.query_one("SELECT EXISTS(SELECT 1 FROM aureka_governance.role_permissions WHERE role_code=$1 AND permission='quality.read.aggregate' AND granted)",&[&p.role]).await.map_err(|_|AuthError::Unavailable)?;
    if allowed.try_get::<_, bool>(0).ok() != Some(true) {
        return Err(AuthError::Denied);
    }
    tx.query_one(
        "SELECT set_config('app.current_unit_id',$1,true)",
        &[&room.to_string()],
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let r=tx.query_one("SELECT coalesce(jsonb_agg(jsonb_build_object('month',month,'count',n) ORDER BY month),'[]'::jsonb)::text FROM (
        SELECT extract(month from record_date)::integer month,count(*) n
        FROM aureka_quality.quality_records WHERE room_id=$1 AND profile_year=$2 AND status='validated' AND archived_at IS NULL
        AND record_date>=make_date($2,1,1) AND record_date<least(make_date($2+1,1,1),date_trunc('month',now() AT TIME ZONE 'Asia/Pontianak')::date)
        GROUP BY 1)q",&[&room,&year]).await.map_err(|_|AuthError::Unavailable)?;
    let raw: String = r.try_get(0).map_err(|_| AuthError::Unavailable)?;
    let rows: Vec<Value> = serde_json::from_str(&raw).map_err(|_| AuthError::Unavailable)?;
    if rows.len() > 12 {
        return Err(AuthError::Unavailable);
    }
    let mut counts = Vec::new();
    for row in rows {
        let month = row["month"]
            .as_i64()
            .filter(|m| (1..=12).contains(m))
            .ok_or(AuthError::Unavailable)?;
        let count = row["count"].as_f64().ok_or(AuthError::Unavailable)?;
        counts.push(aureka_engine::publication::PublicCount {
            label: format!("{month:02}"),
            count,
        });
    }
    let safe = aureka_engine::publication::safe_partition(&counts);
    if safe.is_empty() {
        return Ok(None);
    }
    Ok(Some(
        json!({"year":year,"basis":"validated_logbook_closed_months","monthly":safe}),
    ))
}
async fn quota(tx: &Transaction<'_>, who: &Principal) -> R<bool> {
    let r=tx.query_one("INSERT INTO aureka_auth.login_rate_windows AS w(key_digest,attempts)
        VALUES(sha256(convert_to('nara:'||$1,'UTF8')),1) ON CONFLICT(key_digest) DO UPDATE SET
        attempts=CASE WHEN w.window_started_at<=now()-interval '1 minute' THEN 1 ELSE least(w.attempts+1,1000000) END,
        window_started_at=CASE WHEN w.window_started_at<=now()-interval '1 minute' THEN now() ELSE w.window_started_at END RETURNING attempts",
        &[&who.user]).await.map_err(|_|AuthError::Unavailable)?;
    Ok(r.try_get::<_, i32>(0).map_err(|_| AuthError::Unavailable)? <= 8)
}
async fn run(client: &mut Client, env: &Env, token: &str, input: Input) -> R<Value> {
    let tx = client
        .transaction()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let principal = authorize(&tx, token).await?;
    if input.warmup == Some(true) || input.routing_status == Some(true) {
        tx.commit().await.map_err(|_| AuthError::Unavailable)?;
        return Ok(
            json!({"ok":true,"routing":nara_provider::status(env),"enabled":true,"external_ai_enabled":nara_provider::free_ai_enabled(env) || (nara_provider::flag(env,"NARA_ALLOW_EXTERNAL_AI") && nara_provider::flag(env,"NARA_ALLOW_LEGACY_PROVIDER_BILLING"))}),
        );
    }
    if input.attachment_summary.is_some() || input.attachment_file_hash.is_some() {
        return Err(AuthError::Invalid);
    }
    let raw_question = input.question.as_deref().unwrap_or("").trim();
    if !secret_free(raw_question) || raw_question.chars().count() > 6000 {
        return Err(AuthError::Invalid);
    }
    // MANDATORY HIPAA/UU PDP PHI Redaction Proxy before any LLM egress or persistence.
    let redaction = aureka_engine::phi_redactor::redact_phi(raw_question);
    let question_owned = redaction.redacted_text;
    let question = question_owned.as_str();
    let phi_redacted = redaction.redacted_count > 0;
    let module_slug = sanitize_module_slug(input.module_slug.as_deref())?;
    let (instruction, max) = module_prompt(&module_slug);
    let session = input.session_id.as_deref().ok_or(AuthError::Invalid)?;
    let turn = input.turn_id.as_deref().ok_or(AuthError::Invalid)?;
    if !(8..=40).contains(&session.len())
        || !session
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        || !uuid_ok(turn)
    {
        return Err(AuthError::Invalid);
    }
    permitted_room(&tx, &principal, input.room_id).await?;
    let scope = input
        .room_id
        .map_or_else(|| "general".to_owned(), |r| r.to_string());
    let period = input.period_scope.as_deref().unwrap_or("general");
    if period.len() > 100
        || !period
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_/ ".contains(&b))
    {
        return Err(AuthError::Invalid);
    }
    // Only use turns created by this gateway, never replay unreviewed legacy
    // history or user-supplied assistant messages to a provider.
    let existing=tx.query_opt("SELECT u.content,a.content,a.api_engine_used FROM public.nara_messages u
        JOIN public.nara_messages a ON (a.user_id,a.session_id,a.turn_id)=(u.user_id,u.session_id,u.turn_id) AND a.role='assistant'
        JOIN public.nara_sessions s ON (s.user_id,s.id)=(u.user_id,u.session_id)
        WHERE u.user_id=$1::text::uuid AND u.session_id=$2 AND u.turn_id=$3::text::uuid AND u.role='user' AND s.deleting_at IS NULL
        AND a.artifact_json->>'gateway'='native-general-v1' AND coalesce(a.artifact_json->>'context','none')='none'",
        &[&principal.user,&session,&turn]).await.map_err(|_|AuthError::Unavailable)?;
    if let Some(row) = existing {
        if input.use_operational_context == Some(true) {
            return Err(AuthError::Invalid);
        }
        let old: String = row.try_get(0).map_err(|_| AuthError::Unavailable)?;
        if old != question {
            return Err(AuthError::Invalid);
        }
        let answer: String = row.try_get(1).map_err(|_| AuthError::Unavailable)?;
        let model: Option<String> = row.try_get(2).map_err(|_| AuthError::Unavailable)?;
        tx.commit().await.map_err(|_| AuthError::Unavailable)?;
        return Ok(
            json!({"answer":answer,"model":model,"phi_redacted":phi_redacted,"module_slug":module_slug,"intelligence":{"snapshot_status":"not_required","replayed":true}}),
        );
    }
    let operational = if input.use_operational_context == Some(true) {
        if env
            .var("NARA_ALLOW_APPROVED_AGGREGATES")
            .map(|v| v.to_string())
            .ok()
            .as_deref()
            != Some("1")
        {
            return Err(AuthError::Denied);
        }
        scoped_quality_context(
            &tx,
            &principal,
            input.room_id.ok_or(AuthError::Invalid)?,
            input.profile_year.ok_or(AuthError::Invalid)?,
        )
        .await?
    } else {
        None
    };
    let ok = quota(&tx, &principal).await?;
    let free_topic = if ok && operational.is_none() && nara_provider::free_ai_enabled(env) {
        nara_provider::free_ai_topic(question)
    } else {
        None
    };
    // Atomic, global UTC quota (not per isolate). Reserve before inference.
    // Missing grant or table must fail closed; use local mode unless fully configured.
    let free_reserved = if free_topic.is_some() {
        tx.batch_execute("SAVEPOINT nara_free_quota")
            .await
            .map_err(|_| AuthError::Unavailable)?;
        let reservation = tx.query_opt("INSERT INTO aureka_automation.nara_daily_quota(quota_day,calls) VALUES((now() AT TIME ZONE 'UTC')::date,1)
        ON CONFLICT(quota_day) DO UPDATE SET calls=aureka_automation.nara_daily_quota.calls+1
        WHERE aureka_automation.nara_daily_quota.calls<10 RETURNING calls",&[]).await;
        let reserved = match reservation {
            Ok(row) => row.is_some(),
            Err(_) => {
                tx.batch_execute("ROLLBACK TO SAVEPOINT nara_free_quota")
                    .await
                    .map_err(|_| AuthError::Unavailable)?;
                false
            }
        };
        tx.batch_execute("RELEASE SAVEPOINT nara_free_quota")
            .await
            .map_err(|_| AuthError::Unavailable)?;
        reserved
    } else {
        false
    };
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    if !ok {
        return Err(AuthError::Limited);
    }
    // Retrieve verified RSUD SSMA SK/SPO/PPK RAG snippets & check daily quota via WORKSHEET_HYPERDRIVE
    let rag_chunks: Vec<Value> =
        if let Ok(ws_client) = connect_binding(env, "WORKSHEET_HYPERDRIVE").await {
            let digest = crate::native_auth_routes::session_digest(token);
            let rag_payload =
                json!({"query": question, "room_id": input.room_id, "limit": 5}).to_string();
            let rag_res = ws_client
                .query_one(
                    "SELECT aureka_worksheets.rpc_nara_rag_search($1::text,$2::text::jsonb)::text",
                    &[&digest, &rag_payload],
                )
                .await;
            if let Ok(row) = rag_res
                && let Ok(raw) = row.try_get::<_, &str>(0)
                && let Ok(parsed) = serde_json::from_str::<Value>(raw)
            {
                let calls = parsed["daily_calls"].as_i64().unwrap_or(0);
                let limit = parsed["daily_limit"].as_i64().unwrap_or(200);
                if calls >= limit {
                    return Err(AuthError::Limited);
                }
                parsed["chunks"].as_array().cloned().unwrap_or_default()
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

    // Unrestricted cross-module analytical system prompt (no PDSA-only lock, zero PHI egress)
    let system_base = format!(
        "{instruction} Jawab secara analitis, objektif, terstruktur, dan akurat dalam bahasa Indonesia sesuai peran pengguna ({}) dan konteks modul aktif ({module_slug}). Bedakan fakta agregat terverifikasi dari penalaran umum. Jangan meminta atau mengulang identitas pasien (PHI sudah disamarkan secara otomatis).",
        principal.role
    );
    let system_with_ops = if let Some(v) = &operational {
        format!(
            "{system_base}\nAgregat terverifikasi unit terpilih (tanpa identitas): {v}. Jangan rekonstruksi sel kecil."
        )
    } else {
        system_base
    };
    let system_raw = if !rag_chunks.is_empty() {
        let mut refs = String::from(
            "\nPustaka Dokumen Resmi RSUD SSMA Terverifikasi (cantumkan nomor dokumen SK/SPO/PPK bila relevan):",
        );
        for c in &rag_chunks {
            let code = c["document_code"].as_str().unwrap_or("DOK");
            let title = c["title"].as_str().unwrap_or("");
            let snip = c["snippet"].as_str().unwrap_or("");
            refs.push_str(&format!("\n- [{code}] {title}: {snip}"));
        }
        format!("{system_with_ops}{refs}")
    } else {
        system_with_ops
    };
    // Double-guard Zero-PHI egress across the entire system prompt as well.
    let system = aureka_engine::phi_redactor::redact_phi(&system_raw).redacted_text;
    let messages = [json!({"role":"user","content":question})];
    let local = || nara_provider::local_answer(question, Some(&module_slug), operational.as_ref());
    let mut answer = if free_reserved {
        match nara_provider::ask_free_ai(env, free_topic.ok_or(AuthError::Invalid)?).await {
            Ok(ans) if secret_free(&ans.text) => ans,
            _ => local(),
        }
    } else if nara_provider::flag(env, "NARA_ALLOW_LEGACY_PROVIDER_BILLING") {
        nara_provider::ask(
            env,
            &system,
            &messages,
            input.preferred_provider.as_deref(),
            Some(&module_slug),
            max,
        )
        .await
        .unwrap_or_else(|_| local())
    } else {
        local()
    };
    answer.text = aureka_engine::phi_redactor::redact_phi(&answer.text).redacted_text;
    if !secret_free(&answer.text) {
        return Err(AuthError::Invalid);
    }
    // Recheck the session before recording output. No provider retry or cached
    // response can bypass a revoked session/role or deletion marker.
    let tx = client
        .transaction()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let current = authorize(&tx, token).await?;
    if current.user != principal.user
        || current.session != principal.session
        || current.role != principal.role
        || current.primary != principal.primary
    {
        return Err(AuthError::Denied);
    }
    permitted_room(&tx, &current, input.room_id).await?;
    if input.use_operational_context == Some(true) {
        let latest = scoped_quality_context(
            &tx,
            &current,
            input.room_id.ok_or(AuthError::Invalid)?,
            input.profile_year.ok_or(AuthError::Invalid)?,
        )
        .await?;
        if latest != operational {
            return Err(AuthError::Unavailable);
        }
    }
    tx.execute(
        "INSERT INTO public.nara_sessions(user_id,id,title,module_slug,unit_scope,period_scope)
        VALUES($1::text::uuid,$2,left($3,80),$4,$5,$6) ON CONFLICT(user_id,id) DO NOTHING",
        &[
            &current.user,
            &session,
            &question,
            &module_slug,
            &scope,
            &period,
        ],
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let row=tx.query_opt("SELECT id FROM public.nara_sessions WHERE user_id=$1::text::uuid AND id=$2 AND deleting_at IS NULL FOR UPDATE",
        &[&current.user,&session]).await.map_err(|_|AuthError::Unavailable)?;
    if row.is_none() {
        return Err(AuthError::Denied);
    }
    let inserted=tx.execute("INSERT INTO public.nara_messages(user_id,session_id,turn_id,role,content,prompt_tokens)
        VALUES($1::text::uuid,$2,$3::text::uuid,'user',$4,$5) ON CONFLICT(user_id,session_id,turn_id,role) DO NOTHING",
        &[&current.user,&session,&turn,&question,&answer.prompt_tokens]).await.map_err(|_|AuthError::Unavailable)?;
    if inserted != 1 {
        return Err(AuthError::Invalid);
    }
    let citations_json = serde_json::to_string(&rag_chunks).unwrap_or_else(|_| "[]".to_string());
    tx.execute("INSERT INTO public.nara_messages(user_id,session_id,turn_id,role,content,artifact_json,api_engine_used,completion_tokens)
        VALUES($1::text::uuid,$2,$3::text::uuid,'assistant',$4,jsonb_build_object('gateway','native-general-v1','context',$7::text,'phi_redacted',$8::boolean,'module_slug',$9::text,'citations',$10::text::jsonb),$5,$6)",
        &[&current.user,&session,&turn,&answer.text,&answer.model,&answer.completion_tokens,&if input.use_operational_context==Some(true){"quality"}else{"none"},&phi_redacted,&module_slug,&citations_json]).await.map_err(|_|AuthError::Unavailable)?;
    tx.execute("UPDATE public.nara_sessions SET total_tokens_used=total_tokens_used+$3::integer+$4::integer,updated_at=now()
        WHERE user_id=$1::text::uuid AND id=$2",&[&current.user,&session,&answer.prompt_tokens,&answer.completion_tokens]).await.map_err(|_|AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(
        json!({"answer":answer.text,"model":answer.model,"phi_redacted":phi_redacted,"module_slug":module_slug,"citations":rag_chunks,"intelligence":{"snapshot_status":if operational.is_some(){"available"}else if input.use_operational_context==Some(true){"unavailable"}else{"not_required"},"source":if operational.is_some(){"Agregat logbook tervalidasi"}else{"Lintas 32 modul & Pustaka RAG RSUD SSMA"},"route":"native-neon","skills":[],"domains":if operational.is_some(){vec!["quality"]}else{vec![module_slug.as_str()]}}}),
    )
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SummaryInput {
    topic: String,
}

// Separate read-only identity: never grant the general NARA session role
// access to the underlying PMKP snapshot or its exact counts.
async fn fetch_summary(env: &Env, topic: &str) -> R<Value> {
    let mut client = connect_binding(env, "NARA_REPORT_HYPERDRIVE").await?;
    let tx = client
        .build_transaction()
        .read_only(true)
        .start()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    tx.batch_execute("SET LOCAL statement_timeout = '5s'; SET LOCAL lock_timeout = '2s'")
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let role = tx
        .query_one(
            "SELECT current_user='aureka_nara_report_runtime'
             AND session_user=current_user
             AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreaterole
             AND NOT rolcreatedb AND NOT rolreplication
             AND NOT EXISTS(SELECT 1 FROM pg_auth_members m WHERE m.member=r.oid)
             AND NOT has_any_column_privilege(current_user,
                 'aureka_automation.daily_reports','SELECT')
             AND has_table_privilege(current_user,'aureka_automation.nara_reports','SELECT')
             FROM pg_roles r WHERE rolname=current_user",
            &[],
        )
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if role.try_get::<_, bool>(0).ok() != Some(true) {
        return Err(AuthError::Unavailable);
    }
    let row = tx
        .query_opt(
            "SELECT period_start::text,report::text
             FROM aureka_automation.nara_reports
             WHERE as_of_date >= (now() AT TIME ZONE 'Asia/Pontianak')::date-2
             ORDER BY as_of_date DESC LIMIT 1",
            &[],
        )
        .await
        .map_err(|_| AuthError::Unavailable)?
        .ok_or(AuthError::Unavailable)?;
    let period: &str = row.try_get(0).map_err(|_| AuthError::Unavailable)?;
    let raw: &str = row.try_get(1).map_err(|_| AuthError::Unavailable)?;
    if raw.len() > 8192 {
        return Err(AuthError::Unavailable);
    }
    let report: Value = serde_json::from_str(raw).map_err(|_| AuthError::Unavailable)?;
    let summary = aureka_engine::nara_summary::from_banded_report(topic, period, &report)
        .ok_or(AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(summary)
}

async fn run_summary(client: &mut Client, env: &Env, token: &str, input: SummaryInput) -> R<Value> {
    if !nara_provider::flag(env, "NARA_SUMMARY_ENABLED") {
        return Err(AuthError::Unavailable);
    }
    if aureka_engine::nara_summary::fields(&input.topic).is_none() {
        return Err(AuthError::Invalid);
    }
    let tx = client
        .transaction()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let principal = authorize(&tx, token).await?;
    if !matches!(principal.role.as_str(), "ADMIN" | "PMKP") {
        return Err(AuthError::Denied);
    }
    let permitted = quota(&tx, &principal).await?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    if !permitted {
        return Err(AuthError::Limited);
    }
    let summary = fetch_summary(env, &input.topic).await?;
    // Re-check session and role after the separate report read; no stale authorization.
    let tx = client
        .transaction()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let current = authorize(&tx, token).await?;
    if current.user != principal.user
        || current.session != principal.session
        || current.role != principal.role
    {
        return Err(AuthError::Denied);
    }
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(summary)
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
        .var("AUREKA_NARA_ENABLED")
        .map(|v| v.to_string())
        .ok()
        .as_deref()
        != Some("1")
    {
        return fail(AuthError::Unavailable, cors);
    }
    let result: R<Value> = async {
        let token = token(&req)?;
        if req.path() == aureka_engine::nara_summary::PATH {
            if !nara_provider::flag(env, "NARA_SUMMARY_ENABLED") {
                return Err(AuthError::Unavailable);
            }
            let input: SummaryInput = bounded_body(&mut req, 512).await?;
            let mut client = connect_binding(env, "NARA_HYPERDRIVE").await?;
            return run_summary(&mut client, env, &token, input).await;
        }
        let input: Input = bounded_body(&mut req, 32768).await?;
        let mut client = connect_binding(env, "NARA_HYPERDRIVE").await?;
        run(&mut client, env, &token, input).await
    }
    .await;
    match result {
        Ok(v) => respond(v, 200, cors),
        Err(e) => fail(e, cors),
    }
}
