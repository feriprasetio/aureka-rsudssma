//! Test-only fixed loopback HTTP harness; not a production HTTP implementation.
use crate::{
    access_token::SyntheticHs256AccessVerifier,
    quality::{ReadError, read_bundle},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::{
    collections::BTreeMap,
    net::SocketAddr,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
use tokio_postgres::Client;

// Public synthetic vectors, never real credentials.
const KEY: &[u8; 32] = &[0x2a; 32];
const ISSUER: &str = "https://quality-fixture.invalid/auth/v1";
const AUDIENCE: &str = "authenticated";
const USER: &str = "00000000-0000-4000-8000-000000000010";
const ROTATING_USER: &str = "00000000-0000-4000-8000-000000000011";
const SESSION: &str = "00000000-0000-4000-8000-000000000030";
const REVOKED: &str = "00000000-0000-4000-8000-000000000031";
const ROTATING: &str = "00000000-0000-4000-8000-000000000032";
const CURSOR: &str = "00000000-0000-4000-8000-000000000001";

fn fixture_token(subject: &str, session: &str, now: u64) -> String {
    let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256","typ":"JWT"}"#);
    let claims = URL_SAFE_NO_PAD.encode(
        json!({"iss":ISSUER,"aud":AUDIENCE,"role":"authenticated","is_anonymous":false,
               "sub":subject,"session_id":session,"iat":now,"exp":now+100})
        .to_string(),
    );
    let msg = format!("{header}.{claims}");
    let mut mac = Hmac::<Sha256>::new_from_slice(KEY).unwrap();
    mac.update(msg.as_bytes());
    format!(
        "{msg}.{}",
        URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
    )
}

fn error(status: u16, code: &str) -> (u16, Value) {
    (status, json!({"error":code}))
}

async fn dispatch(client: &mut Client, head: &str, now: u64) -> (u16, Value) {
    let mut lines = head.split("\r\n");
    let Some(first_line) = lines.next() else {
        return error(400, "invalid_request");
    };
    let Some(uri) = first_line
        .strip_prefix("GET ")
        .and_then(|s| s.strip_suffix(" HTTP/1.1"))
    else {
        return error(404, "not_found");
    };
    let Some(query) = uri.strip_prefix("/__ci/quality?") else {
        return error(404, "not_found");
    };
    let mut params = BTreeMap::new();
    for pair in query.split('&') {
        let Some((key, value)) = pair.split_once('=') else {
            return error(400, "invalid_request");
        };
        if !matches!(key, "room_id" | "year" | "limit" | "after")
            || params.insert(key, value).is_some()
        {
            return error(400, "invalid_request");
        }
    }
    let (Some(room), Some(year), Some(limit)) = (
        params.get("room_id").and_then(|s| s.parse::<i64>().ok()),
        params.get("year").and_then(|s| s.parse::<i32>().ok()),
        params.get("limit").and_then(|s| s.parse::<u16>().ok()),
    ) else {
        return error(400, "invalid_request");
    };
    let mut auth = lines.filter_map(|line| {
        let (name, value) = line.split_once(':')?;
        if !name.eq_ignore_ascii_case("authorization") {
            return None;
        }
        value.trim_start().strip_prefix("Bearer ")
    });
    let Some(token) = auth.next() else {
        return error(401, "unauthenticated");
    };
    if auth.next().is_some() {
        return error(401, "unauthenticated");
    }
    let verifier = SyntheticHs256AccessVerifier::new(ISSUER, AUDIENCE, None, KEY, 900).unwrap();
    let Ok(claims) = verifier.verify(token, now) else {
        return error(401, "unauthenticated");
    };
    match read_bundle(
        client,
        &claims,
        room,
        year,
        params.get("after").copied(),
        limit,
    )
    .await
    {
        Ok(body) => (200, serde_json::to_value(body).unwrap()),
        Err(ReadError::InvalidScope) => error(400, "invalid_request"),
        Err(ReadError::Denied) => error(403, "forbidden"),
        Err(ReadError::Unavailable) => error(503, "unavailable"),
    }
}

async fn serve_n(listener: TcpListener, mut client: Client, now: u64, count: usize) {
    for _ in 0..count {
        let (mut socket, peer) = listener.accept().await.unwrap();
        assert!(peer.ip().is_loopback());
        let mut header = Vec::new();
        while header.len() < 4_096 && !header.ends_with(b"\r\n\r\n") {
            header.push(socket.read_u8().await.unwrap());
        }
        let (status, resp) =
            dispatch(&mut client, std::str::from_utf8(&header).unwrap(), now).await;
        let body = resp.to_string();
        let reason = match status {
            200 => "OK",
            400 => "Bad Request",
            401 => "Unauthorized",
            403 => "Forbidden",
            404 => "Not Found",
            _ => "Service Unavailable",
        };
        let wire = format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len(),
        );
        socket.write_all(wire.as_bytes()).await.unwrap();
        socket.shutdown().await.unwrap();
        let scope: String = client
            .query_one(
                "SELECT coalesce(current_setting('app.current_unit_id',true),'') || coalesce(current_setting('app.current_user_id',true),'') || coalesce(current_setting('app.current_session_id',true),'')",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert!(
            scope.is_empty(),
            "scope must not survive transaction rollback"
        );
    }
}

async fn get(address: SocketAddr, query: &str, token: Option<&str>) -> (u16, Value) {
    assert!(address.ip().is_loopback());
    let mut socket = TcpStream::connect(address).await.unwrap();
    let auth = token
        .map(|s| format!("Authorization: Bearer {s}\r\n"))
        .unwrap_or_default();
    let wire = format!(
        "GET /__ci/quality?{query} HTTP/1.1\r\nHost: {address}\r\n{auth}Connection: close\r\n\r\n"
    );
    socket.write_all(wire.as_bytes()).await.unwrap();
    let mut response = Vec::new();
    socket.read_to_end(&mut response).await.unwrap();
    let parsed = std::str::from_utf8(&response).unwrap();
    let (header, json) = parsed.split_once("\r\n\r\n").unwrap();
    assert!(header.contains("Cache-Control: no-store"));
    let status = header
        .split_ascii_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    (status, serde_json::from_str(json).unwrap())
}

#[test]
#[ignore = "requires disposable synthetic PostgreSQL supplied by CI"]
fn native_loopback_preserves_verified_scope_in_real_postgresql() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            tokio::time::timeout(Duration::from_secs(15), async {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs();
                let (client, connection) = tokio_postgres::Config::new()
                    .host("127.0.0.1")
                    .user("aureka_ci_worker_runtime")
                    .password("ci-worker-fixture-only")
                    .dbname("aureka_ci")
                    .connect(tokio_postgres::NoTls)
                    .await
                    .unwrap();
                tokio::spawn(async move { connection.await.unwrap() });
                let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
                let address = listener.local_addr().unwrap();
                let server = tokio::spawn(serve_n(listener, client, now, 8));
                let valid = fixture_token(USER, SESSION, now);
                let base = "room_id=30&year=2027&limit=1";
                let (status, page) = get(address, base, Some(&valid)).await;
                assert_eq!(status, 200);
                assert_eq!(page["room_id"], 30);
                assert_eq!(page["year"], 2027);
                assert_eq!(page["profiles"]["items"][0]["code"], "SYN-A");
                assert_eq!(page["profiles"]["next_cursor"], CURSOR);
                assert_eq!(page["month_counts"]["items"][0]["total"], 3);
                assert_eq!(
                    page["reporting_status"]["items"][0]["latest_period"],
                    "2027-01-01"
                );
                let (status, next) =
                    get(address, &format!("{base}&after={CURSOR}"), Some(&valid)).await;
                assert_eq!(status, 200);
                assert_eq!(next["profiles"]["items"][0]["code"], "SYN-B");
                assert!(next["profiles"]["next_cursor"].is_null());
                assert_eq!(
                    get(address, "room_id=31&year=2027&limit=1", Some(&valid)).await,
                    error(403, "forbidden")
                );
                for bad in [
                    fixture_token(USER, REVOKED, now),
                    fixture_token(ROTATING_USER, ROTATING, now),
                ] {
                    assert_eq!(
                        get(address, base, Some(&bad)).await,
                        error(403, "forbidden")
                    );
                }
                assert_eq!(
                    get(address, base, None).await,
                    error(401, "unauthenticated")
                );
                assert_eq!(
                    get(address, base, Some("invalid-synthetic-token")).await,
                    error(401, "unauthenticated")
                );
                assert_eq!(
                    get(address, "room_id=30&year=1900&limit=1", Some(&valid)).await,
                    error(400, "invalid_request")
                );
                server.await.unwrap();
                println!("8/8 loopback HTTP transactions passed with real synthetic PostgreSQL");
            })
            .await
            .expect("synthetic HTTP timeout");
        });
}

#[test]
#[ignore = "requires isolated PostgreSQL, static quality-ci build and Chromium"]
fn browser_quality_loopback_renders_authorized_postgresql_response() {
    let driver = std::env::var("AUREKA_QUALITY_BROWSER_DRIVER")
        .expect("explicit CI browser driver required");
    let frontend = std::env::var("AUREKA_QUALITY_BROWSER_FRONTEND_URL")
        .expect("explicit CI frontend listener required");
    assert!(frontend.starts_with("http://127.0.0.1:"));
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            tokio::time::timeout(Duration::from_secs(90), async {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs();
                let (client, connection) = tokio_postgres::Config::new()
                    .host("127.0.0.1")
                    .user("aureka_ci_worker_runtime")
                    .password("ci-worker-fixture-only")
                    .dbname("aureka_ci")
                    .connect(tokio_postgres::NoTls)
                    .await
                    .unwrap();
                tokio::spawn(async move { connection.await.unwrap() });
                let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
                let address = listener.local_addr().unwrap();
                let server = tokio::spawn(serve_n(listener, client, now, 1));
                let token = fixture_token(USER, SESSION, now);
                let status = tokio::task::spawn_blocking(move || {
                    std::process::Command::new("node")
                        .arg(driver)
                        .env("AUREKA_QUALITY_BROWSER_FRONTEND_URL", frontend)
                        .env(
                            "AUREKA_QUALITY_BROWSER_HARNESS_URL",
                            format!("http://{address}/__ci/quality?room_id=30&year=2027&limit=1"),
                        )
                        .env("AUREKA_QUALITY_BROWSER_SYNTHETIC_TOKEN", token)
                        .status()
                        .expect("run isolated browser driver")
                })
                .await
                .unwrap();
                assert!(status.success(), "browser driver failed");
                server.await.unwrap();
                println!("AUREKA_BROWSER_NATIVE_POSTGRES=authorized synthetic response verified");
            })
            .await
            .expect("browser integration timeout");
        });
}
