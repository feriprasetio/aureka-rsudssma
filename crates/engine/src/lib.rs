#![forbid(unsafe_code)]

//! Pure computation kernels adapted from the verified Rust engine at source
//! 2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311. No database or authorization access.

pub mod catalog_rules;
pub mod catalog_workflow;
pub mod clinical_contracts;
pub mod clinical_diagnoses;
pub mod clinical_pathway;
pub mod clinical_pathway_audit;
pub mod clinical_pathway_catalog;
pub mod clinical_pathway_soap;
pub mod clinical_pathway_templates;
pub mod emesys_parser;
pub mod encounter_cohort;
pub mod encounter_trace;
pub mod episode;
pub mod governance;
pub mod incident_grading;
pub mod indicator;
pub mod inm_source_projection;
pub mod logbook;
pub mod logbook_form;
pub mod logbook_layout;
pub mod mapped_workbook;
pub mod nara_artifacts;
pub mod nara_guidance;
pub mod nara_summary;
pub mod native_session;
pub mod official_docs;
pub mod oppe_score;
pub mod patient_analytics;
pub mod pharmacy;
pub mod phi_redactor;
pub mod preview;
pub mod profile_versions;
pub mod public_feed;
pub mod publication;
pub mod quality_results;
pub mod realcost;
pub mod risk_workflow;
pub mod safety_survey;
pub mod soap_cp_mapper;
pub mod source_snapshot;
pub mod spm;
pub mod spm_import;
pub mod spm_v2;
pub mod staff_enrollment;
pub mod tabular;
pub mod workbook;
pub mod workbook_routing;
pub mod workforce_contracts;

pub const SPM_MONTH_VALUES: usize = 12 * 6;

/// Preserve IEEE-754 addition order, including cancellation and nonfinite values.
pub fn ordered_sum(values: &[f64]) -> f64 {
    values.iter().fold(0.0, |sum, value| sum + value)
}

/// Accumulate the six monthly SPM metrics across profiles in source order.
pub fn rollup_spm(profiles: &[[f64; SPM_MONTH_VALUES]]) -> [f64; SPM_MONTH_VALUES] {
    let mut totals = [0.0; SPM_MONTH_VALUES];
    for profile in profiles {
        for (total, value) in totals.iter_mut().zip(profile) {
            *total += *value;
        }
    }
    totals
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_numeric_semantics() {
        assert_eq!(ordered_sum(&[]).to_bits(), 0.0_f64.to_bits());
        assert_eq!(ordered_sum(&[1e16, 1.0, -1e16]), 0.0);
        assert!(ordered_sum(&[f64::INFINITY, f64::NEG_INFINITY]).is_nan());
        assert_eq!(ordered_sum(&[1.25, 2.5, -0.5]), 3.25);
    }

    #[test]
    fn rollup_preserves_order_and_slots() {
        assert_eq!(rollup_spm(&[]), [0.0; SPM_MONTH_VALUES]);
        let mut profile = [0.0; SPM_MONTH_VALUES];
        profile[71] = 3.25;
        assert_eq!(rollup_spm(&[profile, profile])[71], 6.5);
        assert_eq!(rollup_spm(&[profile, profile])[0], 0.0);
    }
}
pub mod care_patterns_engine;
pub mod icd10_deterministic;
pub mod medical_audit;
pub mod medical_audit_xlsx;
pub mod visite_casemix_engine;
