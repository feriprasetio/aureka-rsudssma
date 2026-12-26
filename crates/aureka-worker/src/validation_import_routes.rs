//! Engine 1 (Monthly Validations), Engine 2 (Import Center & Staff Alias Merge),
//! and Engine 4 (Clinical Pathway SOAP-to-CP Templates & Save Mapped).
use crate::workspace_rpc::{RpcSpec, execute};
use worker::{Env, Method, Request, Response, Result};

pub(crate) fn handles(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/quality/validations/status"
            | "/api/v1/quality/validations/submit"
            | "/api/v1/imports/batches/list"
            | "/api/v1/imports/batches/stage-commit"
            | "/api/v1/staff/aliases/candidates"
            | "/api/v1/staff/aliases/merge"
            | "/api/v1/clinical/pathways/templates"
            | "/api/v1/clinical/pathways/save-mapped"
    )
}

fn spec_for(method: Method, path: &str) -> Option<RpcSpec> {
    if method != Method::Post {
        return None;
    }
    Some(match path {
        "/api/v1/quality/validations/status" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_monthly_validation_status($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/quality/validations/submit" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_monthly_validation_submit($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/imports/batches/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_import_batches_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/imports/batches/stage-commit" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_import_batch_stage_commit($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/staff/aliases/candidates" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_staff_alias_candidates($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/staff/aliases/merge" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_staff_alias_merge($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/clinical/pathways/templates" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_cp_templates_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/clinical/pathways/save-mapped" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_cp_audit_save_mapped($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        _ => return None,
    })
}

pub(crate) async fn dispatch(req: Request, env: &Env) -> Result<Response> {
    execute(req, env, spec_for).await
}
