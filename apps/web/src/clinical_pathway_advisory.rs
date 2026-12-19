//! Independent synthetic aggregates; no patient records or clinical authorization.
use aureka_engine::clinical_pathway as cp;

#[derive(Clone, Copy)]
pub(crate) enum Measure {
    Ppa,
    Component,
    Episode,
}

fn parse_count(raw: &str) -> Option<usize> {
    raw.trim().parse::<usize>().ok().filter(|n| *n <= 1000)
}

pub(crate) fn calculate(measure: Measure, counts: [usize; 4]) -> cp::Rate {
    let mut input = cp::PathwayInput::default();
    for (i, count) in counts.into_iter().enumerate() {
        match measure {
            Measure::Ppa => {
                let status = [
                    cp::ServiceStatus::Compliant,
                    cp::ServiceStatus::NonCompliant,
                    cp::ServiceStatus::Pending,
                    cp::ServiceStatus::Excluded,
                ][i];
                input.ppa_service_observations.extend(std::iter::repeat_n(
                    cp::ServiceObservation {
                        status,
                        exclusion_validated: i == 3,
                    },
                    count,
                ));
            }
            Measure::Component => {
                let status = [
                    cp::ComponentStatus::Complete,
                    cp::ComponentStatus::Incomplete,
                    cp::ComponentStatus::Pending,
                    cp::ComponentStatus::NotApplicable,
                ][i];
                input.required_components.extend(std::iter::repeat_n(
                    cp::ComponentObservation {
                        required: true,
                        status,
                        validated: i < 2,
                        clinically_excluded: i == 3,
                        exclusion_validated: i == 3,
                    },
                    count,
                ));
            }
            Measure::Episode => {
                let (eligibility, compliance) = [
                    (cp::Eligibility::Eligible, cp::Compliance::Compliant),
                    (cp::Eligibility::Eligible, cp::Compliance::NonCompliant),
                    (cp::Eligibility::Pending, cp::Compliance::Pending),
                    (cp::Eligibility::Excluded, cp::Compliance::Pending),
                ][i];
                input.patient_episodes.extend(std::iter::repeat_n(
                    cp::EpisodeObservation {
                        eligibility,
                        compliance,
                    },
                    count,
                ));
            }
        }
    }
    let result = cp::calculate(&input);
    match measure {
        Measure::Ppa => result.official_inm_ppa.rate,
        Measure::Component => result.required_component_completeness,
        Measure::Episode => result.patient_episode_compliance,
    }
}

fn describe(measure: Measure, raw: [&str; 4]) -> String {
    if raw.iter().any(|v| v.trim().is_empty()) {
        return "Lengkapi keempat jumlah; masukkan 0 bila tidak ada.".into();
    }
    let [Some(a), Some(b), Some(c), Some(d)] = raw.map(parse_count) else {
        return "Masukan tidak valid; gunakan bilangan bulat 0–1000.".into();
    };
    let rate = calculate(measure, [a, b, c, d]);
    let value = rate.percentage.map_or_else(
        || "Belum dapat dihitung".into(),
        |value| format!("{value:.2}%"),
    );
    format!(
        "{value} · {}/{} · Pending {} · Eksklusi {}",
        rate.numerator, rate.denominator, rate.pending, rate.excluded
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_grains_keep_distinct_denominators() {
        let ppa = calculate(Measure::Ppa, [8, 2, 1, 1]);
        let component = calculate(Measure::Component, [8, 2, 1, 1]);
        let episode = calculate(Measure::Episode, [8, 2, 1, 1]);
        assert_eq!((ppa.numerator, ppa.denominator), (8, 10));
        assert_eq!((component.numerator, component.denominator), (8, 11));
        assert_eq!((episode.numerator, episode.denominator), (8, 10));
        assert_eq!(component.percentage, Some(72.73));
        assert_eq!(ppa.percentage, Some(80.0));
    }

    #[test]
    fn missing_and_invalid_are_not_zero() {
        for measure in [Measure::Ppa, Measure::Component, Measure::Episode] {
            assert!(describe(measure, ["", "0", "0", "0"]).starts_with("Lengkapi"));
            assert!(describe(measure, ["1001", "0", "0", "0"]).starts_with("Masukan"));
            assert!(describe(measure, ["-1", "0", "0", "0"]).starts_with("Masukan"));
            assert!(describe(measure, ["0", "0", "0", "0"]).starts_with("Belum"));
            assert!(describe(measure, ["0", "1", "0", "0"]).starts_with("0.00%"));
        }
    }
}
