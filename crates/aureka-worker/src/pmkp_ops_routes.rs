//! PMKP (Secretariat, Safety RCA/SKP, Risk 3-tabs) and Operasional & SDM (SPM, Staff, Assignments) routes.
use crate::workspace_rpc::{RpcSpec, execute};
use worker::{Env, Method, Request, Response, Result};

pub(crate) fn handles(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/secretariat/meetings/list"
            | "/api/v1/secretariat/meetings/save"
            | "/api/v1/secretariat/correspondence/list"
            | "/api/v1/secretariat/correspondence/save"
            | "/api/v1/safety/skp-signals"
            | "/api/v1/safety/investigations/list"
            | "/api/v1/safety/investigations/save"
            | "/api/v1/risk/register/list"
            | "/api/v1/risk/register/save"
            | "/api/v1/risk/connections/list"
            | "/api/v1/risk/connections/link"
            | "/api/v1/risk/mitigation/list"
            | "/api/v1/risk/mitigation/save"
            | "/api/v1/ops/spm/list"
            | "/api/v1/ops/spm/save"
            | "/api/v1/ops/spm/import"
            | "/api/v1/ops/spm/sync-config"
            | "/api/v1/ops/staff/list"
            | "/api/v1/ops/staff/save"
            | "/api/v1/ops/staff/import"
            | "/api/v1/ops/staff/assignments/list"
            | "/api/v1/ops/staff/assignments/save"
    )
}

fn spec_for(method: Method, path: &str) -> Option<RpcSpec> {
    if method != Method::Post {
        return None;
    }
    Some(match path {
        "/api/v1/secretariat/meetings/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_secretariat_meetings_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/secretariat/meetings/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_secretariat_meetings_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/secretariat/correspondence/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_secretariat_correspondence_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/secretariat/correspondence/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_secretariat_correspondence_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/safety/skp-signals" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_safety_skp_signals($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/safety/investigations/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_safety_investigations_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/safety/investigations/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_safety_investigations_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/risk/register/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_risk_register_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/risk/register/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_risk_register_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/risk/connections/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_risk_connections_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/risk/connections/link" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_risk_connections_link($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/risk/mitigation/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_risk_mitigation_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/risk/mitigation/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_risk_mitigation_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/ops/spm/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_ops_spm_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/ops/spm/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_ops_spm_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/ops/spm/import" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_ops_spm_import($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/ops/spm/sync-config" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_ops_spm_sync_config($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/ops/staff/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_ops_staff_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/ops/staff/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_ops_staff_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/ops/staff/import" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_ops_staff_import($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/ops/staff/assignments/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_ops_staff_assignments_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/ops/staff/assignments/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_ops_staff_assignments_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        _ => return None,
    })
}

pub(crate) async fn dispatch(req: Request, env: &Env) -> Result<Response> {
    execute(req, env, spec_for).await
}
