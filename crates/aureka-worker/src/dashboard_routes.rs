//! Dashboard overviews, Monitoring (3 tabs), Quality Achievements (INM/IMPRS/IMPU), and unified modal mutation routes.
use crate::workspace_rpc::{RpcSpec, execute};
use worker::{Env, Method, Request, Response, Result};

pub(crate) fn handles(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/dashboard/overview"
            | "/api/v1/dashboard/monitoring"
            | "/api/v1/quality/achievements"
            | "/api/v1/workspaces/mutate"
    )
}

fn spec_for(method: Method, path: &str) -> Option<RpcSpec> {
    if method != Method::Post {
        return None;
    }
    Some(match path {
        "/api/v1/dashboard/overview" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_dashboard_overview($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/dashboard/monitoring" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_dashboard_monitoring($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/quality/achievements" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_quality_achievements($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/workspaces/mutate" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_workspaces_mutate($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        _ => return None,
    })
}

pub(crate) async fn dispatch(req: Request, env: &Env) -> Result<Response> {
    execute(req, env, spec_for).await
}
