//! Engine 3 (QR Anonymous IKP + KPRS Triage), Engine 5 (Public Certificate Verify),
//! and Engine 8 (Public Quality Transparency Portal).
use crate::workspace_rpc::{RpcSpec, execute, execute_public};
use worker::{Env, Method, Request, Response, Result};

fn is_public(path: &str) -> bool {
    matches!(
        path,
        "/api/public/ikp/submit" | "/api/public/verify-certificate" | "/api/public/portal-mutu"
    )
}

pub(crate) fn handles(path: &str) -> bool {
    is_public(path)
        || matches!(
            path,
            "/api/v1/safety/public-links/list"
                | "/api/v1/safety/public-links/rotate"
                | "/api/v1/safety/public-triage/list"
                | "/api/v1/safety/public-triage/decide"
                | "/api/v1/public-portal/publish"
        )
}

fn public_spec_for(method: Method, path: &str) -> Option<RpcSpec> {
    Some(match (method, path) {
        (Method::Post, "/api/public/ikp/submit") => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_public_ikp_submit($1::text::jsonb)::text",
            read_only: false,
        },
        (Method::Get | Method::Post, "/api/public/verify-certificate") => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_public_certificate_verify($1::text::jsonb)::text",
            read_only: true,
        },
        (Method::Get, "/api/public/portal-mutu") => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_public_portal_get($1::text::jsonb)::text",
            read_only: true,
        },
        _ => return None,
    })
}

fn authed_spec_for(method: Method, path: &str) -> Option<RpcSpec> {
    if method != Method::Post {
        return None;
    }
    Some(match path {
        "/api/v1/safety/public-links/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_public_ikp_links_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/safety/public-links/rotate" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_public_ikp_link_rotate($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/safety/public-triage/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_public_ikp_triage($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/safety/public-triage/decide" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_public_ikp_triage($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/public-portal/publish" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_public_portal_publish($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        _ => return None,
    })
}

pub(crate) async fn dispatch(req: Request, env: &Env) -> Result<Response> {
    if is_public(&req.path()) {
        execute_public(req, env, public_spec_for).await
    } else {
        execute(req, env, authed_spec_for).await
    }
}
