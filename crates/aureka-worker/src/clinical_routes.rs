//! Kinerja Klinis routes: Clinical Pathways, PPK, Audit Medis/Klinis/Mortalitas, OPPE, FPPE.
use crate::workspace_rpc::{RpcSpec, execute};
use worker::{Env, Method, Request, Response, Result};

pub(crate) fn handles(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/clinical/pathways/list"
            | "/api/v1/clinical/pathways/save"
            | "/api/v1/clinical/ppk/list"
            | "/api/v1/clinical/ppk/save"
            | "/api/v1/clinical/audits/list"
            | "/api/v1/clinical/audits/save"
            | "/api/v1/clinical/oppe/list"
            | "/api/v1/clinical/oppe/save"
            | "/api/v1/clinical/fppe/list"
            | "/api/v1/clinical/fppe/save"
    )
}

fn spec_for(method: Method, path: &str) -> Option<RpcSpec> {
    if method != Method::Post {
        return None;
    }
    Some(match path {
        "/api/v1/clinical/pathways/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_clinical_pathways_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/clinical/pathways/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_clinical_pathways_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/clinical/ppk/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_clinical_ppk_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/clinical/ppk/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_clinical_ppk_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/clinical/audits/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_clinical_audits_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/clinical/audits/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_clinical_audits_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/clinical/oppe/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_clinical_oppe_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/clinical/oppe/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_clinical_oppe_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/clinical/fppe/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_clinical_fppe_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/clinical/fppe/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_clinical_fppe_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        _ => return None,
    })
}

pub(crate) async fn dispatch(req: Request, env: &Env) -> Result<Response> {
    execute(req, env, spec_for).await
}
