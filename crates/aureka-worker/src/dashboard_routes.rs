//! Dashboard overviews, Monitoring (3 tabs), Quality Achievements (INM/IMPRS/IMPU), and unified modal mutation routes.
use crate::workspace_rpc::{RpcSpec, execute};
use worker::{Env, Method, Request, Response, Result};

pub(crate) fn handles(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/dashboard/overview"
            | "/api/v1/dashboard/monitoring"
            | "/api/v1/monitoring/unit-compliance"
            | "/api/v1/monitoring/unit-reminder"
            | "/api/v1/monitoring/ikp-nihil"
            | "/api/v1/patients/icd10-synonyms/list"
            | "/api/v1/patients/icd10-synonyms/save"
            | "/api/v1/patients/pola-perawatan/diagnosis"
            | "/api/v1/patients/pola-perawatan/los"
            | "/api/v1/patients/pola-perawatan/readmisi"
            | "/api/v1/patients/pola-perawatan/discharge"
            | "/api/v1/patients/pola-perawatan/visite-oppe"
            | "/api/v1/patients/pola-perawatan/biaya-riil"
            | "/api/v1/patients/directory-360"
            | "/api/v1/patients/detail-360"
            | "/api/v1/patients/eklaim/upsert"
            | "/api/v1/quality/achievements"
            | "/api/v1/quality/cross-unit-comparison"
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
        "/api/v1/monitoring/unit-compliance" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_unit_reporting_compliance($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/monitoring/unit-reminder" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_unit_reminder_send($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/monitoring/ikp-nihil" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_ikp_nihil_submit($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/patients/icd10-synonyms/list" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_patients_icd10_synonyms_list($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/patients/icd10-synonyms/save" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_patients_icd10_synonyms_save($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/patients/pola-perawatan/diagnosis" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_pola_perawatan_diagnosis($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/patients/pola-perawatan/los" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_pola_perawatan_los($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/patients/pola-perawatan/readmisi" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_pola_perawatan_readmisi($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/patients/pola-perawatan/discharge" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_pola_perawatan_discharge($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/patients/pola-perawatan/visite-oppe" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_pola_perawatan_visite_oppe($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/patients/pola-perawatan/biaya-riil" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_pola_perawatan_biaya_riil($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/patients/directory-360" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_patients_directory_360($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/patients/detail-360" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_patients_detail_360($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/patients/eklaim/upsert" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_upsert_eklaim_episodes($1::text,$2::text::jsonb)::text",
            read_only: false,
        },
        "/api/v1/quality/achievements" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_quality_achievements($1::text,$2::text::jsonb)::text",
            read_only: true,
        },
        "/api/v1/quality/cross-unit-comparison" => RpcSpec {
            sql: "SELECT aureka_worksheets.rpc_quality_cross_unit_comparison($1::text,$2::text::jsonb)::text",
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
