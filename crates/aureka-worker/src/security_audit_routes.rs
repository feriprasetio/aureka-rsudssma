//! Pilar 1 (HIPAA/STARKES Security Audit, Export Watermark Registry, 3-Platform Health)
//! and Pilar 5 (Manual Superadmin Cron Escalation Digest Trigger).
use crate::workspace_rpc::{RpcSpec, execute, execute_with_query};
use worker::{Env, Method, Request, Response, Result};

pub(crate) fn handles(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/security/phi-access"
            | "/api/v1/security/export-log"
            | "/api/v1/security/audit-dashboard"
            | "/api/v1/cron/alerts/run"
            | "/api/v1/session/keepalive"
    )
}

fn spec_for(method: Method, path: &str) -> Option<RpcSpec> {
    match (method, path) {
        (Method::Post, "/api/v1/security/phi-access") => Some(RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_security_log_phi_access($1::text,$2::text::jsonb)::text",
            read_only: false,
        }),
        (Method::Post, "/api/v1/security/export-log") => Some(RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_security_log_export($1::text,$2::text::jsonb)::text",
            read_only: false,
        }),
        (Method::Get | Method::Post, "/api/v1/security/audit-dashboard") => Some(RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_security_audit_dashboard($1::text,$2::text::jsonb)::text",
            read_only: true,
        }),
        (Method::Post, "/api/v1/cron/alerts/run") => Some(RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_cron_generate_alerts_authed($1::text,$2::text::jsonb)::text",
            read_only: false,
        }),
        (Method::Post, "/api/v1/session/keepalive") => Some(RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_session_keepalive($1::text,$2::text::jsonb)::text",
            read_only: false,
        }),
        _ => None,
    }
}

pub(crate) async fn dispatch(req: Request, env: &Env) -> Result<Response> {
    if req.path() == "/api/v1/security/audit-dashboard" {
        execute_with_query(req, env, spec_for).await
    } else {
        execute(req, env, spec_for).await
    }
}
