//! Settings routes (Account & 3-Zone System Configuration).
use crate::workspace_rpc::{RpcSpec, execute};
use worker::{Env, Method, Request, Response, Result};

pub(crate) fn handles(path: &str) -> bool {
    matches!(path, "/api/v1/settings/account" | "/api/v1/settings/system")
}

fn spec_for(method: Method, path: &str) -> Option<RpcSpec> {
    Some(match (method, path) {
        (Method::Get, "/api/v1/settings/account") => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_settings_account_get($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        (Method::Post, "/api/v1/settings/account") => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_settings_account_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        (Method::Get, "/api/v1/settings/system") => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_settings_system_get($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        (Method::Post, "/api/v1/settings/system") => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_settings_system_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        _ => return None,
    })
}

pub(crate) async fn dispatch(req: Request, env: &Env) -> Result<Response> {
    execute(req, env, spec_for).await
}
