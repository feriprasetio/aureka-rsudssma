//! Source-compatible Clinical Pathway measurement. Cohort and exception authorization
//! must be established upstream; this module only calculates already-scoped observations.
use serde::{Deserialize, Serialize};

pub const INM_TARGET_PCT: f64 = 80.0;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceStatus {
    Compliant,
    NonCompliant,
    Pending,
    Excluded,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceObservation {
    pub status: ServiceStatus,
    #[serde(default)]
    pub exclusion_validated: bool,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentStatus {
    Complete,
    Incomplete,
    Pending,
    NotApplicable,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentObservation {
    pub required: bool,
    pub status: ComponentStatus,
    pub validated: bool,
    #[serde(default)]
    pub clinically_excluded: bool,
    #[serde(default)]
    pub exclusion_validated: bool,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Eligibility {
    Eligible,
    Excluded,
    Pending,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Compliance {
    Compliant,
    NonCompliant,
    Pending,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct EpisodeObservation {
    pub eligibility: Eligibility,
    pub compliance: Compliance,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathwayInput {
    #[serde(default)]
    pub ppa_service_observations: Vec<ServiceObservation>,
    #[serde(default)]
    pub required_components: Vec<ComponentObservation>,
    #[serde(default)]
    pub patient_episodes: Vec<EpisodeObservation>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Rate {
    pub numerator: usize,
    pub denominator: usize,
    pub pending: usize,
    pub excluded: usize,
    pub percentage: Option<f64>,
}

impl Rate {
    fn finish(mut self) -> Self {
        self.percentage = (self.denominator > 0)
            .then(|| (self.numerator as f64 / self.denominator as f64 * 10000.0).round() / 100.0);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InmRate {
    #[serde(flatten)]
    pub rate: Rate,
    pub target_pct: f64,
    pub achieved: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathwayMetrics {
    pub official_inm_ppa: InmRate,
    pub required_component_completeness: Rate,
    pub patient_episode_compliance: Rate,
}

pub fn calculate(input: &PathwayInput) -> PathwayMetrics {
    let mut ppa = Rate::default();
    for service in &input.ppa_service_observations {
        match service.status {
            ServiceStatus::Excluded if service.exclusion_validated => ppa.excluded += 1,
            ServiceStatus::Compliant => {
                ppa.denominator += 1;
                ppa.numerator += 1;
            }
            ServiceStatus::NonCompliant => ppa.denominator += 1,
            _ => ppa.pending += 1,
        }
    }

    let mut component = Rate::default();
    for row in input.required_components.iter().filter(|row| row.required) {
        if row.clinically_excluded && row.exclusion_validated {
            component.excluded += 1;
            continue;
        }
        component.denominator += 1;
        if matches!(row.status, ComponentStatus::Complete) && row.validated {
            component.numerator += 1;
        } else if !row.validated
            || matches!(
                row.status,
                ComponentStatus::Pending | ComponentStatus::NotApplicable
            )
        {
            component.pending += 1;
        }
    }

    let mut episode = Rate::default();
    for row in &input.patient_episodes {
        match (row.eligibility, row.compliance) {
            (Eligibility::Excluded, _) => episode.excluded += 1,
            (Eligibility::Eligible, Compliance::Compliant) => {
                episode.numerator += 1;
                episode.denominator += 1;
            }
            (Eligibility::Eligible, Compliance::NonCompliant) => episode.denominator += 1,
            _ => episode.pending += 1,
        }
    }

    let ppa = ppa.finish();
    let achieved = ppa.percentage.map(|pct| pct >= INM_TARGET_PCT);
    PathwayMetrics {
        official_inm_ppa: InmRate {
            rate: ppa,
            target_pct: INM_TARGET_PCT,
            achieved,
        },
        required_component_completeness: component.finish(),
        patient_episode_compliance: episode.finish(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_measurement_is_not_zero_percent() {
        let result = calculate(&PathwayInput::default());
        assert_eq!(result.official_inm_ppa.rate.percentage, None);
        assert_eq!(result.official_inm_ppa.achieved, None);
        assert_eq!(result.required_component_completeness.percentage, None);
        assert_eq!(result.patient_episode_compliance.percentage, None);
    }
}
