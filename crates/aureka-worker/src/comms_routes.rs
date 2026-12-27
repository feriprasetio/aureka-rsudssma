//! Pilar 6: Unified Communications Center (Official Announcements + Read Receipts,
//! Secretariat Meeting Invitations + 1-Click RSVP, and 2-Way PHI-Guarded Chat).
use crate::workspace_rpc::{RpcSpec, execute, execute_with_query};
use worker::{Env, Method, Request, Response, Result};

pub(crate) fn handles(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/comms/inbox"
            | "/api/v1/comms/announce"
            | "/api/v1/comms/message"
            | "/api/v1/comms/mark-read"
            | "/api/v1/comms/read-receipts"
            | "/api/v1/comms/invitations/dispatch"
            | "/api/v1/comms/invitations/rsvp"
    )
}

fn spec_for(method: Method, path: &str) -> Option<RpcSpec> {
    match (method, path) {
        (Method::Get | Method::Post, "/api/v1/comms/inbox") => Some(RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_comms_inbox_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        }),
        (Method::Post, "/api/v1/comms/announce") => Some(RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_comms_send_announcement($1::text,$2::text::jsonb)::text",
            read_only: false,
        }),
        (Method::Post, "/api/v1/comms/message") => Some(RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_comms_send_message($1::text,$2::text::jsonb)::text",
            read_only: false,
        }),
        (Method::Post, "/api/v1/comms/mark-read") => Some(RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_comms_mark_read($1::text,$2::text::jsonb)::text",
            read_only: false,
        }),
        (Method::Post, "/api/v1/comms/read-receipts") => Some(RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_comms_announcement_read_receipts($1::text,$2::text::jsonb)::text",
            read_only: true,
        }),
        (Method::Post, "/api/v1/comms/invitations/dispatch") => Some(RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_comms_dispatch_meeting_invitations($1::text,$2::text::jsonb)::text",
            read_only: false,
        }),
        (Method::Post, "/api/v1/comms/invitations/rsvp") => Some(RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_comms_rsvp_invitation($1::text,$2::text::jsonb)::text",
            read_only: false,
        }),
        _ => None,
    }
}

pub(crate) async fn dispatch(req: Request, env: &Env) -> Result<Response> {
    if req.path() == "/api/v1/comms/inbox" {
        execute_with_query(req, env, spec_for).await
    } else {
        execute(req, env, spec_for).await
    }
}
