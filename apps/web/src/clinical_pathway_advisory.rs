//! Independent synthetic aggregates; no patient records or clinical authorization.
use aureka_engine::clinical_pathway as cp;

#[derive(Clone, Copy)]
enum Measure {
    Ppa,
    Component,
    Episode,
}

fn parse_count(raw: &str) -> Option<usize> {
    raw.trim().parse::<usize>().ok().filter(|n| *n <= 1000)
}

fn calculate(measure: Measure, counts: [usize; 4]) -> cp::Rate {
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
                input.ppa_service_observations.extend(
                    std::iter::repeat_n(
                        cp::ServiceObservation {
                            status,
                            exclusion_validated: i == 3,
                        },
                        count,
                    ),
                );
            }
            Measure::Component => {
                let status = [
                    cp::ComponentStatus::Complete,
                    cp::ComponentStatus::Incomplete,
                    cp::ComponentStatus::Pending,
                    cp::ComponentStatus::NotApplicable,
                ][i];
                input.required_components.extend(
                    std::iter::repeat_n(
                        cp::ComponentObservation {
                            required: true,
                            status,
                            validated: i < 2,
                            clinically_excluded: i == 3,
                            exclusion_validated: i == 3,
                        },
                        count,
                    ),
                );
            }
            Measure::Episode => {
                let (eligibility, compliance) = [
                    (cp::Eligibility::Eligible, cp::Compliance::Compliant),
                    (cp::Eligibility::Eligible, cp::Compliance::NonCompliant),
                    (cp::Eligibility::Pending, cp::Compliance::Pending),
                    (cp::Eligibility::Excluded, cp::Compliance::Pending),
                ][i];
                input.patient_episodes.extend(
                    std::iter::repeat_n(
                        cp::EpisodeObservation {
                            eligibility,
                            compliance,
                        },
                        count,
                    ),
                );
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

#[cfg(target_arch = "wasm32")]
mod ui {
    use super::*;
    use leptos::prelude::*;

    #[component]
    fn Metric(
        measure: Measure,
        label: &'static str,
        key: &'static str,
        fields: [&'static str; 4],
    ) -> impl IntoView {
        let counts: [RwSignal<String>; 4] =
            std::array::from_fn(|_| RwSignal::new(String::new()));
        view! {
            <section class="workspace-form" data-cp-measure=key>
                <h3>{label}</h3>
                <div class="portal-grid">
                    {fields.into_iter().enumerate().map(|(i, title)| {
                        let count = counts[i];
                        view! {
                            <label>{title}
                                <input type="number" min="0" max="1000" step="1"
                                    prop:value=move || count.get()
                                    on:input=move |ev| count.set(event_target_value(&ev))/>
                            </label>
                        }
                    }).collect_view()}
                </div>
                <p class="cp-advisory-result" role="status">{move || {
                    let raw = counts.map(|count| count.get());
                    describe(measure, raw.each_ref().map(String::as_str))
                }}</p>
                <button type="button" class="secondary" on:click=move |_| {
                    for count in counts {
                        count.set(String::new());
                    }
                }>"Reset simulasi"</button>
            </section>
        }
    }

    #[component]
    pub fn PathwayAdvisory() -> impl IntoView {
        view! {
            <section id="cp-advisory" class="portal workspace-form">
                <h2>"Simulasi tiga ukuran Clinical Pathway"</h2>
                <p class="hint">"Gunakan jumlah sintetis tanpa identitas pasien. Setiap kelompok berbeda satuan analisisnya. Tidak disimpan, tidak dikirim ke server, dan bukan hasil audit resmi."</p>
                <Metric measure=Measure::Ppa label="Kepatuhan PPA (INM)" key="ppa"
                    fields=["Observasi patuh", "Observasi tidak patuh", "Pending / eksklusi belum disahkan", "Eksklusi tervalidasi"]/>
                <Metric measure=Measure::Component label="Kelengkapan komponen wajib" key="component"
                    fields=["Lengkap tervalidasi", "Tidak lengkap tervalidasi", "Pending / belum tervalidasi", "Eksklusi klinis tervalidasi"]/>
                <Metric measure=Measure::Episode label="Kepatuhan episode" key="episode"
                    fields=["Episode eligible patuh", "Episode eligible tidak patuh", "Pending kelayakan / kepatuhan", "Episode dikecualikan"]/>
                <p class="hint">"Pending komponen wajib tetap masuk penyebut; pending PPA dan episode tidak masuk penyebut. Eksklusi dalam simulasi mengandaikan validasi telah dilakukan pada data sintetis. Tidak menetapkan kelayakan, eksklusi, atau status klinis."</p>
            </section>
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use ui::PathwayAdvisory;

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
