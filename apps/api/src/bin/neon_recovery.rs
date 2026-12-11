//! Offline replacement for legacy destructive quality reset/restore.
//! Never compiled into the public API router. Only creates a new Neon branch;
//! does not truncate a table, disable a trigger, move computes, delete a
//! branch, or finalize a restore. No API key/response body is printed.
use reqwest::{Client, redirect::Policy};
use serde_json::{Value, json};
use std::{env, process::ExitCode, time::Duration};

const API: &str = "https://console.neon.tech/api/v2";
const MAX_REPLY: usize = 1_000_000;
fn identifier(s: &str) -> bool {
    (1..=60).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
fn branch_id(s: &str) -> bool {
    s.starts_with("br-") && identifier(s)
}
fn request_name(s: &str) -> bool {
    (16..=64).contains(&s.len())
        && s.starts_with("aureka-isolated-")
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
async fn request(
    client: &Client,
    key: &str,
    method: reqwest::Method,
    path: &str,
    body: Option<Value>,
) -> Result<Value, &'static str> {
    let mut req = client
        .request(method, format!("{API}{path}"))
        .bearer_auth(key)
        .header("Accept", "application/json");
    if let Some(body) = body {
        req = req.json(&body);
    }
    let mut response = req
        .send()
        .await
        .map_err(|_| "Neon request outcome unknown; inspect console before retrying")?;
    if !response.status().is_success() {
        return Err("Neon rejected request; inspect console without logging response");
    }
    if response
        .content_length()
        .is_some_and(|x| x > MAX_REPLY as u64)
    {
        return Err("Neon response exceeds limit");
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Neon response incomplete; inspect console before retrying")?
    {
        if bytes
            .len()
            .checked_add(chunk.len())
            .is_none_or(|n| n > MAX_REPLY)
        {
            return Err("Neon response exceeds limit");
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| "Neon returned an unexpected response")
}
async fn run() -> Result<(), &'static str> {
    // Arguments are identifiers only. API key is injected through a protected
    // offline environment, never CLI flags, Worker secrets or repository.
    let a: Vec<String> = env::args().skip(1).collect();
    let execute = a.last().is_some_and(|v| v == "--execute-isolated");
    let a = &a[..a.len() - usize::from(execute)];
    if a.len() < 4 {
        return Err(
            "Usage: neon_recovery reset PROJECT SOURCE_BRANCH aureka-isolated-NAME [--execute-isolated] OR neon_recovery restore PROJECT SOURCE_BRANCH aureka-isolated-NAME SNAPSHOT [--execute-isolated]",
        );
    }
    let (op, project, source, name) = (&a[0], &a[1], &a[2], &a[3]);
    if !identifier(project)
        || !branch_id(source)
        || !request_name(name)
        || !matches!(op.as_str(), "reset" | "restore")
    {
        return Err("Invalid identifiers");
    }
    if (op == "reset" && a.len() != 4) || (op == "restore" && (a.len() != 5 || !identifier(&a[4])))
    {
        return Err("Invalid arguments");
    }
    let allowed = env::var("AUREKA_OFFLINE_NEON_PROJECT")
        .map_err(|_| "Configure the approved offline project")?;
    if &allowed != project {
        return Err("Project outside offline allowlist");
    }
    let key = env::var("NEON_API_KEY").map_err(|_| "Missing offline API credential")?;
    let client = Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| "Cannot initialize client")?;
    let base = format!("/projects/{project}");
    let branch = request(
        &client,
        &key,
        reqwest::Method::GET,
        &format!("{base}/branches/{source}"),
        None,
    )
    .await?;
    if branch["branch"]["id"].as_str() != Some(source.as_str())
        || branch["branch"]["project_id"].as_str() != Some(project.as_str())
    {
        return Err("Source branch identity could not be confirmed");
    }
    // A reset is a CLEAN schema-only environment. Source data and all audit
    // history remain on the original branch; no unrelated data is copied.
    // Production seeding/cutover is intentionally a separate approved process.
    let (path, payload) = if op == "reset" {
        (
            format!("{base}/branches"),
            json!({"branch":{"name":name,"parent_id":source,"init_source":"schema-only"}}),
        )
    } else {
        let snapshot = &a[4];
        let list = request(
            &client,
            &key,
            reqwest::Method::GET,
            &format!("{base}/snapshots"),
            None,
        )
        .await?;
        let rows = list["snapshots"]
            .as_array()
            .ok_or("Unexpected snapshot inventory")?;
        if rows
            .iter()
            .filter(|s| {
                s["id"].as_str() == Some(snapshot.as_str())
                    && s["source_branch_id"].as_str() == Some(source.as_str())
            })
            .count()
            != 1
        {
            return Err("Snapshot does not belong to specified source branch");
        }
        (
            format!("{base}/snapshots/{snapshot}/restore"),
            json!({"name":name,"target_branch_id":source,"finalize_restore":false}),
        )
    };
    println!(
        "{}",
        json!({"operation":op,"project_id":project,"source_branch_id":source,"new_branch_name":name,"execute":execute,"finalize":false,"source_mutation":false})
    );
    if !execute {
        return Ok(());
    }
    let result = request(&client, &key, reqwest::Method::POST, &path, Some(payload)).await?;
    let id = result["branch"]["id"]
        .as_str()
        .filter(|s| branch_id(s) && *s != source)
        .ok_or("New isolated branch ID unavailable; inspect console before retrying")?;
    if result["branch"]["name"].as_str() != Some(name.as_str())
        || result["branch"]["default"].as_bool() != Some(false)
    {
        return Err("Unexpected branch metadata; inspect console; do not use this branch");
    }
    if op == "reset"
        && !matches!(
            result["branch"]["init_source"].as_str(),
            Some("schema-only" | "parent-schema")
        )
    {
        return Err("Schema-only initialization unconfirmed; do not use this branch");
    }
    println!(
        "{}",
        json!({"status":"isolated_branch_created_unverified","branch_id":id,"original_branch_id":source,"requires_verification":true,"finalized":false})
    );
    Ok(())
}
#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
