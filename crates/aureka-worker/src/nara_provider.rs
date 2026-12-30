//! NARA provider gateway. Fixed HTTPS endpoints, secrets never serialized.
use futures_util::{
    StreamExt,
    future::{Either, select},
    pin_mut,
};
use serde_json::{Value, json};
use std::time::Duration;
use worker::{
    AbortController, Delay, Env, Fetch, Headers, Method, Request, RequestInit, RequestRedirect,
};

const PROVIDERS: [(&str, &str, &str, &str, &str); 5] = [
    (
        "groq",
        "GROQ_API_KEY",
        "GROQ_MODEL",
        "openai/gpt-oss-120b",
        "https://api.groq.com/openai/v1/chat/completions",
    ),
    (
        "nvidia",
        "NVIDIA_API_KEY",
        "NVIDIA_MODEL",
        "meta/llama-3.3-70b-instruct",
        "https://integrate.api.nvidia.com/v1/chat/completions",
    ),
    (
        "gemini",
        "GEMINI_API_KEY",
        "GEMINI_MODEL",
        "gemini-flash-lite-latest",
        "https://generativelanguage.googleapis.com/v1beta/models/",
    ),
    (
        "deepseek",
        "DEEPSEEK_API_KEY",
        "DEEPSEEK_MODEL",
        "deepseek-chat",
        "https://api.deepseek.com/chat/completions",
    ),
    (
        "llm7",
        "LLM7_API_KEY",
        "LLM7_MODEL",
        "default",
        "https://api.llm7.io/v1/chat/completions",
    ),
];
#[derive(Clone)]
struct Provider {
    id: &'static str,
    model: String,
    url: String,
    keys: Vec<String>,
}
#[derive(Debug)]
pub enum ProviderError {
    Unavailable,
    Limited,
    InvalidOutput,
}
pub struct Answer {
    pub text: String,
    pub model: String,
    pub prompt_tokens: i32,
    pub completion_tokens: i32,
}
pub(crate) fn flag(env: &Env, name: &str) -> bool {
    env.var(name).map(|v| v.to_string()).ok().as_deref() == Some("1")
}
fn agent_provider_order(preferred: Option<&str>, module: Option<&str>) -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = match module.unwrap_or("") {
        "regulasi" | "akreditasi" | "sop" | "pustaka_spo" => {
            vec!["gemini", "groq", "nvidia", "deepseek", "llm7"]
        }
        "clinical-pathway" | "clinical_pathway" | "safety" | "ikp_keselamatan" | "icd10_coding" => {
            vec!["nvidia", "deepseek", "gemini", "groq", "llm7"]
        }
        "quality" | "mutu_indikator" | "realcost" | "riset_statistik" => {
            vec!["deepseek", "groq", "nvidia", "gemini", "llm7"]
        }
        "all-modules" | "eksekutif_pdsa" | "executive" => {
            vec!["groq", "gemini", "nvidia", "deepseek", "llm7"]
        }
        _ => vec!["gemini", "nvidia", "deepseek", "groq", "llm7"],
    };
    if let Some(pref) = preferred
        && let Some(pos) = ids.iter().position(|id| *id == pref)
    {
        let chosen = ids.remove(pos);
        ids.insert(0, chosen);
    }
    ids
}

fn configured(env: &Env, preferred: Option<&str>, module: Option<&str>) -> Vec<Provider> {
    // Free-first: do not silently use an existing billable credential.
    if !flag(env, "NARA_ALLOW_LEGACY_PROVIDER_BILLING") {
        return Vec::new();
    }
    let mut ids: Vec<&'static str> = agent_provider_order(preferred, module);
    if let Ok(custom_order) = env.var("AI_PROVIDER_ORDER") {
        let custom = custom_order.to_string();
        for id in custom.split(',').map(str::trim) {
            if let Some((known, _, _, _, _)) = PROVIDERS.iter().copied().find(|p| p.0 == id)
                && !ids.contains(&known)
            {
                ids.push(known);
            }
        }
    }
    for p in PROVIDERS {
        if !ids.contains(&p.0) {
            ids.push(p.0);
        }
    }
    let mut out = Vec::new();
    for id in ids {
        if out.iter().any(|p: &Provider| p.id == id) {
            continue;
        }
        if id == "deepseek" && !flag(env, "AI_ENABLE_DEEPSEEK")
            || id == "llm7" && !flag(env, "AI_ENABLE_LLM7")
        {
            continue;
        }
        let Some((id, secret, model_var, default, url)) =
            PROVIDERS.iter().copied().find(|p| p.0 == id)
        else {
            continue;
        };
        let mut keys = env
            .secret(secret)
            .map(|v| v.to_string())
            .unwrap_or_default()
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|s| {
                (20..=200).contains(&s.len())
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            })
            .take(3)
            .map(str::to_owned)
            .collect::<Vec<_>>();
        keys.dedup();
        if keys.is_empty() {
            continue;
        }
        let model = env
            .var(model_var)
            .map(|v| v.to_string())
            .unwrap_or_else(|_| default.into());
        if model.is_empty()
            || model.len() > 120
            || !model
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
            || model.contains("..")
            || (id == "gemini" && model.contains('/'))
        {
            continue;
        }
        let url = if id == "gemini" {
            format!("{url}{model}:generateContent")
        } else {
            url.to_owned()
        };
        out.push(Provider {
            id,
            model,
            url,
            keys,
        });
    }
    out
}
pub fn status(env: &Env) -> Value {
    let mut providers = vec![
        json!({"id":"local","model":"aureka-rule-engine-v1","configured":true}),
        json!({"id":"workers-ai","model":"llama-3.1-8b-instruct-fp8-fast","configured":free_ai_enabled(env)}),
    ];
    providers.extend(
        configured(env, None, None)
            .iter()
            .map(|p| json!({"id":p.id,"model":p.model,"configured":true})),
    );
    json!({"providers":providers})
}
fn tokens(v: &Value) -> i32 {
    v.as_i64()
        .filter(|n| (0..=2_000_000).contains(n))
        .unwrap_or(0) as i32
}
fn remove_reasoning(raw: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(i) = rest.find("<think>") {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 7..];
        let end = tail.find("</think>")?;
        rest = &tail[end + 8..];
    }
    if rest.contains("</think>") {
        return None;
    }
    out.push_str(rest);
    let out = out.trim().to_owned();
    (!out.is_empty() && out.chars().count() <= 50000).then_some(out)
}
async fn attempt(
    p: &Provider,
    key: &str,
    system: &str,
    messages: &[Value],
    max: i32,
) -> Result<Answer, ProviderError> {
    let h = Headers::new();
    h.set("Content-Type", "application/json")
        .map_err(|_| ProviderError::Unavailable)?;
    let payload = if p.id == "gemini" {
        h.set("x-goog-api-key", key)
            .map_err(|_| ProviderError::Unavailable)?;
        json!({"systemInstruction":{"parts":[{"text":system}]},"contents":messages.iter().map(|m|json!({"role":if m["role"]=="assistant"{"model"}else{"user"},"parts":[{"text":m["content"]}]})).collect::<Vec<_>>(),"generationConfig":{"temperature":0.4,"maxOutputTokens":max}})
    } else {
        h.set("Authorization", &format!("Bearer {key}"))
            .map_err(|_| ProviderError::Unavailable)?;
        let mut all = vec![json!({"role":"system","content":system})];
        all.extend_from_slice(messages);
        json!({"model":p.model,"messages":all,"temperature":0.4,"max_tokens":max})
    };
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(h)
        .with_redirect(RequestRedirect::Error)
        .with_body(Some(payload.to_string().into()));
    let req = Request::new_with_init(&p.url, &init).map_err(|_| ProviderError::Unavailable)?;
    let controller = AbortController::default();
    let signal = controller.signal();
    let fetch = async {
        let mut response = Fetch::Request(req)
            .send_with_signal(&signal)
            .await
            .map_err(|_| ProviderError::Unavailable)?;
        if response.status_code() == 429 {
            return Err(ProviderError::Limited);
        }
        if !(200..300).contains(&response.status_code()) {
            return Err(ProviderError::Unavailable);
        }
        let mut bytes = Vec::new();
        let stream = response.stream().map_err(|_| ProviderError::Unavailable)?;
        pin_mut!(stream);
        while let Some(part) = stream.next().await {
            let part = part.map_err(|_| ProviderError::Unavailable)?;
            if bytes
                .len()
                .checked_add(part.len())
                .is_none_or(|n| n > 512_000)
            {
                return Err(ProviderError::InvalidOutput);
            }
            bytes.extend_from_slice(&part);
        }
        let v: Value = serde_json::from_slice(&bytes).map_err(|_| ProviderError::InvalidOutput)?;
        let (text, prompt, completion) = if p.id == "gemini" {
            let parts = v["candidates"][0]["content"]["parts"]
                .as_array()
                .ok_or(ProviderError::InvalidOutput)?;
            let text = parts
                .iter()
                .filter(|x| x["thought"] != true)
                .filter_map(|x| x["text"].as_str())
                .collect::<Vec<_>>()
                .join("");
            (
                text,
                tokens(&v["usageMetadata"]["promptTokenCount"]),
                tokens(&v["usageMetadata"]["candidatesTokenCount"]),
            )
        } else {
            (
                v["choices"][0]["message"]["content"]
                    .as_str()
                    .unwrap_or("")
                    .to_owned(),
                tokens(&v["usage"]["prompt_tokens"]),
                tokens(&v["usage"]["completion_tokens"]),
            )
        };
        Ok(Answer {
            text: remove_reasoning(&text).ok_or(ProviderError::InvalidOutput)?,
            model: format!("{}:{}", p.id, p.model),
            prompt_tokens: prompt,
            completion_tokens: completion,
        })
    };
    let timer = Delay::from(Duration::from_secs(12));
    pin_mut!(fetch, timer);
    match select(fetch, timer).await {
        Either::Left((r, _)) => r,
        Either::Right((_, _)) => {
            controller.abort();
            Err(ProviderError::Unavailable)
        }
    }
}
pub async fn ask(
    env: &Env,
    system: &str,
    messages: &[Value],
    preferred: Option<&str>,
    module: Option<&str>,
    max: i32,
) -> Result<Answer, ProviderError> {
    if !flag(env, "NARA_ALLOW_EXTERNAL_AI") {
        return Err(ProviderError::Unavailable);
    }
    let mut last = ProviderError::Unavailable;
    // Give every configured provider one attempt in the requested order.
    // One attempt per provider bounds total latency and ensures LLM7 is not
    // silently skipped by the former four-attempt global cap.
    for p in configured(env, preferred, module) {
        let Some(key) = p.keys.first() else { continue };
        match attempt(&p, key, system, messages, max).await {
            Ok(a) => return Ok(a),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Approved document embedding only. Caller supplies text after a content-
/// bound approval check; no other provider is tried for document content.
pub async fn embed_document(
    env: &Env,
    title: &str,
    code: &str,
    parts: &[String],
) -> Result<Vec<Vec<f32>>, ProviderError> {
    if !flag(env, "NARA_ALLOW_EXTERNAL_AI")
        || !flag(env, "NARA_ALLOW_LEGACY_PROVIDER_BILLING")
        || parts.is_empty()
        || parts.len() > 120
    {
        return Err(ProviderError::Unavailable);
    }
    let key = env
        .secret("GEMINI_API_KEY")
        .map_err(|_| ProviderError::Unavailable)?
        .to_string();
    let key = key
        .split(|c: char| c == ',' || c.is_whitespace())
        .find(|s| {
            (20..=200).contains(&s.len())
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
        .ok_or(ProviderError::Unavailable)?;
    let mut output = Vec::new();
    for (i, page) in parts.chunks(16).enumerate() {
        let requests=page.iter().enumerate().map(|(j,text)|json!({"model":"models/gemini-embedding-2","content":{"parts":[{"text":format!("title: {title}\ndocument_code: {code}\nchunk: {}\ncontent:\n{text}",i*16+j+1)}]},"outputDimensionality":768})).collect::<Vec<_>>();
        let h = Headers::new();
        h.set("Content-Type", "application/json")
            .map_err(|_| ProviderError::Unavailable)?;
        h.set("x-goog-api-key", key)
            .map_err(|_| ProviderError::Unavailable)?;
        let mut init = RequestInit::new();
        init.with_method(Method::Post)
            .with_headers(h)
            .with_redirect(RequestRedirect::Error)
            .with_body(Some(json!({"requests":requests}).to_string().into()));
        let req=Request::new_with_init("https://generativelanguage.googleapis.com/v1beta/models/gemini-embedding-2:batchEmbedContents",&init).map_err(|_|ProviderError::Unavailable)?;
        let controller = AbortController::default();
        let signal = controller.signal();
        let job = async {
            let mut r = Fetch::Request(req)
                .send_with_signal(&signal)
                .await
                .map_err(|_| ProviderError::Unavailable)?;
            if !(200..300).contains(&r.status_code()) {
                return Err(ProviderError::Unavailable);
            }
            let stream = r.stream().map_err(|_| ProviderError::Unavailable)?;
            pin_mut!(stream);
            let mut bytes = Vec::new();
            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|_| ProviderError::Unavailable)?;
                if bytes
                    .len()
                    .checked_add(chunk.len())
                    .is_none_or(|n| n > 1_000_000)
                {
                    return Err(ProviderError::InvalidOutput);
                }
                bytes.extend_from_slice(&chunk);
            }
            let parsed: Value =
                serde_json::from_slice(&bytes).map_err(|_| ProviderError::InvalidOutput)?;
            let arr = parsed["embeddings"]
                .as_array()
                .filter(|a| a.len() == page.len())
                .ok_or(ProviderError::InvalidOutput)?;
            let mut result = Vec::new();
            for e in arr {
                let v: Vec<f32> = serde_json::from_value(e["values"].clone())
                    .map_err(|_| ProviderError::InvalidOutput)?;
                if v.len() != 768 || v.iter().any(|n| !n.is_finite()) || v.iter().all(|n| *n == 0.0)
                {
                    return Err(ProviderError::InvalidOutput);
                }
                result.push(v);
            }
            Ok(result)
        };
        let timer = Delay::from(Duration::from_secs(15));
        pin_mut!(job, timer);
        let mut batch = match select(job, timer).await {
            Either::Left((r, _)) => r?,
            Either::Right((_, _)) => {
                controller.abort();
                return Err(ProviderError::Unavailable);
            }
        };
        output.append(&mut batch);
    }
    Ok(output)
}

/// Bounded, public educational topic only. Never pass caller text or operational data.
pub(crate) fn free_ai_topic(question: &str) -> Option<&'static str> {
    aureka_engine::nara_guidance::lookup(question)
        .filter(|topic| {
            matches!(
                topic.prompt,
                "panduan pdsa" | "panduan pareto" | "panduan fmea" | "panduan spc"
            )
        })
        .map(|topic| topic.title)
}

pub(crate) fn free_ai_enabled(env: &Env) -> bool {
    flag(env, "NARA_ALLOW_WORKERS_AI") && flag(env, "NARA_FREE_PLAN_VERIFIED")
}

pub(crate) fn local_answer(
    question: &str,
    module: Option<&str>,
    operational: Option<&Value>,
) -> Answer {
    let guidance = aureka_engine::nara_guidance::lookup(question).map(|topic| topic.text);
    let guidance = guidance.unwrap_or(match module {
        Some("mutu_indikator") => {
            "Periksa definisi operasional, numerator, denominator, periode, serta validasi sumber. Jangan menyamakan jumlah entri dengan capaian indikator."
        }
        Some("ikp_keselamatan") => {
            "Pisahkan pelaporan insiden, investigasi, dan pemantauan efektivitas tindak lanjut; klasifikasi mengikuti pedoman internal."
        }
        Some("icd10_coding") => {
            "Validasi koding melalui dokumentasi dan kamus resmi. Mode ini tidak menetapkan kode klinis."
        }
        Some("clinical_pathway") => {
            "Gunakan kriteria inklusi, deviasi yang terdokumentasi, dan audit klinis oleh tim berwenang."
        }
        Some("riset_statistik") => {
            "Tentukan desain, skala variabel, asumsi, dan kualitas data sebelum memilih uji statistik."
        }
        Some("eksekutif_pdsa") => {
            "Tetapkan masalah, indikator keberhasilan, uji perubahan kecil, evaluasi hasil, dan tindak lanjut."
        }
        _ => {
            "Gunakan modul mutu, risiko, keselamatan, atau pelaporan untuk memperoleh data terverifikasi."
        }
    });
    let mut text = format!("Mode analitik lokal tanpa LLM. {guidance}");
    if let Some(value) = operational {
        text.push_str("\nAgregat logbook yang telah diizinkan: ");
        text.push_str(&value.to_string());
        text.push_str("\nJumlah entri bukan jumlah pasien atau capaian indikator.");
    } else {
        text.push_str(" Tidak ada snapshot operasional dalam jawaban ini.");
    }
    text.push_str(
        " Ini panduan umum, bukan interpretasi bebas atas pertanyaan atau keputusan klinis.",
    );
    Answer {
        text,
        model: "aureka:local-rules-v1".into(),
        prompt_tokens: 0,
        completion_tokens: 0,
    }
}

pub(crate) async fn ask_free_ai(env: &Env, topic: &'static str) -> Result<Answer, ProviderError> {
    if !free_ai_enabled(env) {
        return Err(ProviderError::Unavailable);
    }
    // Fixed prompts only; caller cannot set model, token cap or input.
    let ai = env.ai("AI").map_err(|_| ProviderError::Unavailable)?;
    let response: Value = ai
        .run("@cf/meta/llama-3.1-8b-instruct-fp8-fast", json!({
        "messages":[{"role":"system","content":"Jelaskan metode administrasi mutu secara umum dalam bahasa Indonesia. Jangan mengarang data atau memberikan saran klinis."},{"role":"user","content":format!("Jelaskan langkah dasar {topic}, maksimal 5 langkah.")}],
        "max_tokens":256,
        "temperature":0.1
        }))
        .await
        .map_err(|_| ProviderError::Unavailable)?;
    let raw = response["response"]
        .as_str()
        .ok_or(ProviderError::InvalidOutput)?;
    let text = remove_reasoning(raw)
        .filter(|s| s.chars().count() <= 2500)
        .ok_or(ProviderError::InvalidOutput)?;
    Ok(Answer {
        text,
        model: "workers-ai:llama-3.1-8b-instruct-fp8-fast".into(),
        prompt_tokens: tokens(&response["usage"]["prompt_tokens"]),
        completion_tokens: tokens(&response["usage"]["completion_tokens"]),
    })
}
