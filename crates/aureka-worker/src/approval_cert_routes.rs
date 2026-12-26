//! Engine 5 (Certificate Issuance), Engine 6 (Tiered E-Approval, SPO Expiry Radar, R2 Guard),
//! and Engine 7 (NARA RAG Search & Document Chunk Indexing).
use crate::workspace_rpc::{RpcSpec, execute};
use worker::{Env, Method, Request, Response, Result};

pub(crate) fn handles(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/certificates/issue"
            | "/api/v1/approvals/queue"
            | "/api/v1/approvals/decide"
            | "/api/v1/spo/expiry-radar"
            | "/api/v1/storage/r2-guard"
            | "/api/v1/nara/rag/search"
            | "/api/v1/nara/rag/index"
    )
}

fn spec_for(method: Method, path: &str) -> Option<RpcSpec> {
    if method != Method::Post {
        return None;
    }
    Some(match path {
        "/api/v1/certificates/issue" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_certificate_issue($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/approvals/queue" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_approval_queue_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/approvals/decide" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_approval_decide($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/spo/expiry-radar" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_spo_expiry_radar($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/storage/r2-guard" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_r2_quota_check_and_reserve($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/nara/rag/search" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_nara_rag_search($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/nara/rag/index" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_nara_document_index_chunk($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        _ => return None,
    })
}

pub(crate) async fn dispatch(req: Request, env: &Env) -> Result<Response> {
    execute(req, env, spec_for).await
}
