//! Compile-gated, local Workerd R2 fixture. Never use a production binding.
use sha2::{Digest, Sha256};
use worker::{Bucket, Conditional, Env, Error, Request, Response, Result};

pub(super) const PATH: &str = "/__ci/workerd-r2";
const MARKER: &str = "aureka-ci-workerd-r2-v1";
const KEY: &str = "_aureka_ci_fixture/immutable-object.txt";
const DATA: &[u8] = b"AUREKA synthetic immutable R2 fixture";

fn failure() -> Error {
    Error::RustError("R2 fixture failed".into())
}

fn absent() -> Conditional {
    Conditional {
        etag_does_not_match: Some("*".into()),
        ..Conditional::default()
    }
}

async fn check(bucket: &Bucket) -> Result<()> {
    let digest = Sha256::digest(DATA).to_vec();
    let first = bucket
        .put(KEY, DATA.to_vec())
        .only_if(absent())
        .sha256(digest.clone())
        .execute()
        .await?
        .ok_or_else(failure)?;
    if first.size() != DATA.len() as u64 {
        return Err(failure());
    }
    let duplicate = bucket
        .put(KEY, b"must not overwrite".to_vec())
        .only_if(absent())
        .execute()
        .await?;
    if duplicate.is_some() {
        return Err(failure());
    }
    let read = bucket.get(KEY).execute().await?.ok_or_else(failure)?;
    let body = read.body().ok_or_else(failure)?.bytes().await?;
    if body != DATA || read.etag() != first.etag() || Sha256::digest(&body)[..] != digest {
        return Err(failure());
    }
    Ok(())
}

pub(super) async fn post(req: &Request, env: &Env) -> Result<Response> {
    let reply = super::edge::reply;
    let url = req.url()?;
    if url.host_str() != Some("127.0.0.1")
        || url.query().is_some()
        || env
            .var("AUREKA_CI_WORKERD_R2")
            .ok()
            .map(|v| v.to_string())
            .as_deref()
            != Some(MARKER)
    {
        return reply(r#"{"error":"not_found"}"#, 404);
    }
    // No route-controlled object key, no uploaded body, and no production binding.
    let Ok(bucket) = env.bucket("CI_R2_FIXTURE") else {
        return reply(r#"{"error":"unavailable"}"#, 503);
    };
    if !matches!(bucket.head(KEY).await, Ok(None)) {
        return reply(r#"{"error":"unavailable"}"#, 503);
    }
    let result = check(&bucket).await;
    let deleted = bucket.delete(KEY).await.is_ok();
    let empty = matches!(bucket.head(KEY).await, Ok(None));
    if result.is_ok() && deleted && empty {
        reply(r#"{"status":"ok"}"#, 200)
    } else {
        reply(r#"{"error":"unavailable"}"#, 503)
    }
}
