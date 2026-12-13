//! Fixed-origin Firebase Email/Password exchange. Credentials are never persisted.
use crate::{native_auth::AuthError, request_body::JsonBody};
use futures_util::{StreamExt, future};
use serde::Deserialize;
use worker::{
    AbortController, Delay, Fetch, Headers, Method, Request, RequestInit, RequestRedirect,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Credentials {
    email: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignIn {
    id_token: String,
}

pub(crate) async fn exchange(p: Credentials, key: &str) -> Result<String, AuthError> {
    exchange_at(p, key, false).await
}

pub(crate) async fn register(p: Credentials, key: &str) -> Result<String, AuthError> {
    if p.password.len() < 12 {
        return Err(AuthError::Invalid);
    }
    exchange_at(p, key, true).await
}

async fn exchange_at(p: Credentials, key: &str, signup: bool) -> Result<String, AuthError> {
    let email = p.email.trim();
    if email.is_empty()
        || email.len() > 254
        || !email.contains('@')
        || p.password.is_empty()
        || p.password.len() > 4096
        || p.password.contains('\0')
    {
        return Err(AuthError::Invalid);
    }
    if key.is_empty()
        || key.len() > 128
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(AuthError::Unavailable);
    }
    let headers = Headers::new();
    headers
        .set("Content-Type", "application/json")
        .map_err(|_| AuthError::Unavailable)?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_redirect(RequestRedirect::Error)
        .with_body(Some(
            serde_json::json!({
                "email": email, "password": p.password, "returnSecureToken": true
            })
            .to_string()
            .into(),
        ));
    let action = if signup {
        "signUp"
    } else {
        "signInWithPassword"
    };
    let req = Request::new_with_init(
        &format!("https://identitytoolkit.googleapis.com/v1/accounts:{action}?key={key}"),
        &init,
    )
    .map_err(|_| AuthError::Unavailable)?;
    let controller = AbortController::default();
    let signal = controller.signal();
    let fetch = async {
        let mut res = Fetch::Request(req)
            .send_with_signal(&signal)
            .await
            .map_err(|_| AuthError::Unavailable)?;
        match res.status_code() {
            200 => (),
            400 | 401 | 403 => return Err(AuthError::Denied),
            429 => return Err(AuthError::Limited),
            _ => return Err(AuthError::Unavailable),
        }
        let stream = res.stream().map_err(|_| AuthError::Unavailable)?;
        futures_util::pin_mut!(stream);
        let mut body = JsonBody::new(None, 32 * 1024).map_err(|_| AuthError::Unavailable)?;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|_| AuthError::Unavailable)?;
            body.push(&chunk).map_err(|_| AuthError::Unavailable)?;
        }
        let response = body
            .finish::<SignIn>()
            .map_err(|_| AuthError::Unavailable)?;
        if response.id_token.is_empty() || response.id_token.len() > 8192 {
            return Err(AuthError::Unavailable);
        }
        Ok(response.id_token)
    };
    let timeout = Delay::from(std::time::Duration::from_secs(6));
    futures_util::pin_mut!(fetch, timeout);
    match future::select(fetch, timeout).await {
        future::Either::Left((outcome, _)) => outcome,
        future::Either::Right(_) => {
            controller.abort();
            Err(AuthError::Unavailable)
        }
    }
}

/// Send only to the address bound to a freshly authenticated Firebase token.
/// This response never creates an application session or returns provider data.
pub(crate) async fn send_verification(token: &str, key: &str) -> Result<(), AuthError> {
    let headers = Headers::new();
    headers
        .set("Content-Type", "application/json")
        .map_err(|_| AuthError::Unavailable)?;
    headers
        .set("X-Firebase-Locale", "id")
        .map_err(|_| AuthError::Unavailable)?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_redirect(RequestRedirect::Error)
        .with_body(Some(
            serde_json::json!({"requestType": "VERIFY_EMAIL", "idToken": token})
                .to_string()
                .into(),
        ));
    let req = Request::new_with_init(
        &format!("https://identitytoolkit.googleapis.com/v1/accounts:sendOobCode?key={key}"),
        &init,
    )
    .map_err(|_| AuthError::Unavailable)?;
    let controller = AbortController::default();
    let signal = controller.signal();
    let request = async {
        let response = Fetch::Request(req)
            .send_with_signal(&signal)
            .await
            .map_err(|_| AuthError::Unavailable)?;
        match response.status_code() {
            200 => Ok(()),
            400 | 401 | 403 => Err(AuthError::Denied),
            429 => Err(AuthError::Limited),
            _ => Err(AuthError::Unavailable),
        }
    };
    let timeout = Delay::from(std::time::Duration::from_secs(6));
    futures_util::pin_mut!(request, timeout);
    match future::select(request, timeout).await {
        future::Either::Left((outcome, _)) => outcome,
        future::Either::Right(_) => {
            controller.abort();
            Err(AuthError::Unavailable)
        }
    }
}
