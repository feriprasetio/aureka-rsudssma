//! Pilar 3 (Akreditasi STARKES Evidence Vault & 1-Click Surveyor Bundle)
//! and Pilar 4 (Standard External Exports: INM Kemenkes, IKP KNKP, SPM Dinkes, Dewas).
use crate::workspace_rpc::{RpcSpec, execute};
use worker::{Env, Method, Request, Response, Result};

pub(crate) fn handles(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/accreditation/matrix"
            | "/api/v1/accreditation/ep-update"
            | "/api/v1/accreditation/export-bundle"
            | "/api/v1/exports/external"
    )
}

fn spec_for(method: Method, path: &str) -> Option<RpcSpec> {
    if method != Method::Post {
        return None;
    }
    Some(match path {
        "/api/v1/accreditation/matrix" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_accreditation_matrix($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/accreditation/ep-update" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_accreditation_ep_update($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/accreditation/export-bundle" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_accreditation_export_bundle($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/exports/external" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_export_external_report($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        _ => return None,
    })
}

pub(crate) async fn dispatch(req: Request, env: &Env) -> Result<Response> {
    execute(req, env, spec_for).await
}
