//! Engine 9: Settings 3-Zona Final, Role Policy Cascading, Delegasi Plt/Cuti,
//! Audit Rollback & Maintenance Mode. Every response carries `X-Aureka-Settings-Version`.
use crate::workspace_rpc::{RpcSpec, execute_settings};
use worker::{Env, Method, Request, Response, Result};

pub(crate) fn handles(path: &str) -> bool {
    matches!(
        path,
        "/api/settings/effective"
            | "/api/settings/preferences"
            | "/api/settings/system"
            | "/api/settings/rollback"
            | "/api/settings/delegations"
    )
}

fn spec_for(method: Method, path: &str) -> Option<RpcSpec> {
    Some(match (method, path) {
        (Method::Get, "/api/settings/effective") => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_settings_effective($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        (Method::Post, "/api/settings/preferences") => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_settings_preferences_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        (Method::Post, "/api/settings/system") => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_settings_update_system($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        (Method::Post, "/api/settings/rollback") => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_settings_rollback($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        (Method::Post, "/api/settings/delegations") => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_settings_delegation_manage($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        _ => return None,
    })
}

pub(crate) async fn dispatch(req: Request, env: &Env) -> Result<Response> {
    execute_settings(req, env, spec_for).await
}
