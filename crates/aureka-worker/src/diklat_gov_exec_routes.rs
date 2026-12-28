//! Diklat & Kompetensi, Tata Kelola & Regulasi, and Direksi & Dewas Worker routes.
use crate::workspace_rpc::{RpcSpec, execute};
use worker::{Env, Method, Request, Response, Result};

pub(crate) fn handles(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/diklat/events/list"
            | "/api/v1/diklat/events/save"
            | "/api/v1/diklat/students/list"
            | "/api/v1/diklat/students/save"
            | "/api/v1/diklat/certificates/list"
            | "/api/v1/gov/documents/list"
            | "/api/v1/gov/documents/save"
            | "/api/v1/gov/spo/list"
            | "/api/v1/gov/spo/save"
            | "/api/v1/gov/spo-v2/list"
            | "/api/v1/gov/spo-v2/save"
            | "/api/v1/gov/spo-v2/audit"
            | "/api/v1/gov/spo-v2/mark-revision"
            | "/api/v1/gov/sk-v2/list"
            | "/api/v1/gov/sk-v2/save"
            | "/api/v1/gov/sk-v2/audit"
            | "/api/v1/gov/sk-v2/clone-next-year"
            | "/api/v1/gov/profiles"
            | "/api/v1/exec/recommendations/list"
            | "/api/v1/exec/recommendations/save"
            | "/api/v1/exec/actions/list"
            | "/api/v1/exec/actions/save"
            | "/api/v1/exec/evaluations/list"
            | "/api/v1/exec/evaluations/save"
    )
}

fn spec_for(method: Method, path: &str) -> Option<RpcSpec> {
    if method != Method::Post {
        return None;
    }
    Some(match path {
        "/api/v1/diklat/events/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_diklat_events_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/diklat/events/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_diklat_events_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/diklat/students/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_diklat_students_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/diklat/students/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_diklat_students_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/diklat/certificates/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_diklat_certificates_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/gov/documents/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_gov_documents_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/gov/documents/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_gov_documents_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/gov/spo/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_gov_spo_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/gov/spo/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_gov_spo_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/gov/spo-v2/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_spo_documents_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/gov/spo-v2/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_spo_documents_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/gov/spo-v2/audit" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_spo_documents_audit($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/gov/spo-v2/mark-revision" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_spo_mark_revision($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/gov/sk-v2/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_sk_documents_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/gov/sk-v2/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_sk_documents_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/gov/sk-v2/audit" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_sk_documents_audit($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/gov/sk-v2/clone-next-year" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_sk_clone_next_year($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/gov/profiles" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_gov_profiles($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/exec/recommendations/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_exec_recommendations_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/exec/recommendations/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_exec_recommendations_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/exec/actions/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_exec_actions_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/exec/actions/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_exec_actions_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/exec/evaluations/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_exec_evaluations_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/exec/evaluations/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_exec_evaluations_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        _ => return None,
    })
}

pub(crate) async fn dispatch(req: Request, env: &Env) -> Result<Response> {
    execute(req, env, spec_for).await
}
