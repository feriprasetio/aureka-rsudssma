//! Deterministic synthetic Clinical Pathway workspace. No chart or patient input.
use aureka_engine::clinical_pathway as cp;
use leptos::prelude::*;

#[derive(Clone, Copy)]
struct Diagnosis {
    slug: &'static str,
    label: &'static str,
    href: &'static str,
    counts: [usize; 8],
}

const LIST: &str = "#/peningkatan-kinerja-klinis/clinical-pathway";
const DIAGNOSES: [Diagnosis; 2] = [
    Diagnosis {
        slug: "stroke",
        label: "Stroke — contoh sintetis",
        href: "#/peningkatan-kinerja-klinis/clinical-pathway/stroke",
        counts: [8, 2, 1, 1, 9, 1, 4, 1],
    },
    Diagnosis {
        slug: "mastektomi",
        label: "Mastektomi — contoh sintetis",
        href: "#/peningkatan-kinerja-klinis/clinical-pathway/mastektomi",
        counts: [3, 2, 2, 0, 4, 1, 2, 2],
    },
];

pub fn diagnosis_slug(hash: &str) -> Option<&str> {
    let path = hash.strip_prefix("#/")?.trim_end_matches('/');
    let mut parts = path.split('/');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (
            Some("peningkatan-kinerja-klinis" | "mutu-klinis"),
            Some("clinical-pathway"),
            Some(slug),
            None,
        ) if !slug.is_empty() => Some(slug),
        _ => None,
    }
}

fn aggregate(diagnosis: Diagnosis) -> [(cp::Rate, &'static str); 3] {
    let [
        pass,
        fail,
        pending,
        excluded,
        complete,
        incomplete,
        ok,
        not_ok,
    ] = diagnosis.counts;
    let service = |status, exclusion_validated| cp::ServiceObservation {
        status,
        exclusion_validated,
    };
    let component = |status| cp::ComponentObservation {
        required: true,
        status,
        validated: true,
        clinically_excluded: false,
        exclusion_validated: false,
    };
    let episode = |compliance| cp::EpisodeObservation {
        eligibility: cp::Eligibility::Eligible,
        compliance,
    };
    let result = cp::calculate(&cp::PathwayInput {
        ppa_service_observations: [
            vec![service(cp::ServiceStatus::Compliant, false); pass],
            vec![service(cp::ServiceStatus::NonCompliant, false); fail],
            vec![service(cp::ServiceStatus::Pending, false); pending],
            vec![service(cp::ServiceStatus::Excluded, true); excluded],
        ]
        .concat(),
        required_components: [
            vec![component(cp::ComponentStatus::Complete); complete],
            vec![component(cp::ComponentStatus::Incomplete); incomplete],
        ]
        .concat(),
        patient_episodes: [
            vec![episode(cp::Compliance::Compliant); ok],
            vec![episode(cp::Compliance::NonCompliant); not_ok],
        ]
        .concat(),
    });
    [
        (result.official_inm_ppa.rate, "INM PPA"),
        (
            result.required_component_completeness,
            "Kelengkapan komponen wajib",
        ),
        (result.patient_episode_compliance, "Kepatuhan episode"),
    ]
}

#[component]
pub fn ClinicalWorkspace(slug: Option<String>) -> impl IntoView {
    let diagnosis = slug
        .as_deref()
        .and_then(|slug| DIAGNOSES.into_iter().find(|item| item.slug == slug));
    match (slug, diagnosis) {
        (None, _) => view! {
            <section id="cp-diagnosis-list">
                <h2>"Daftar diagnosis Clinical Pathway"</h2>
                <p>"Pilih contoh agregat sintetis. Tidak ada rekam medis maupun penyimpanan hasil."</p>
                <ul class="portal-grid">
                    {DIAGNOSES.into_iter().map(|item| view! {
                        <li class="portal-card">
                            <a class="workspace-shortcut" href=item.href>{item.label}</a>
                        </li>
                    }).collect_view()}
                </ul>
            </section>
        }
        .into_any(),
        (Some(_), None) => view! {
            <section id="cp-diagnosis-missing">
                <h2>"Contoh diagnosis tidak ditemukan"</h2>
                <p>"Tidak ada hasil yang ditampilkan untuk rute ini."</p>
                <a class="workspace-shortcut" href=LIST>"Kembali ke daftar diagnosis"</a>
            </section>
        }
        .into_any(),
        (_, Some(item)) => view! {
            <section id="cp-diagnosis-detail" data-diagnosis=item.slug>
                <p><a class="workspace-shortcut" href=LIST>"Kembali ke daftar diagnosis"</a></p>
                <h2>{item.label}</h2>
                <p>"Ringkasan ini hanya untuk uji navigasi dan kalkulasi dengan angka sintetis."</p>
                <div class="portal-grid">
                    {aggregate(item).into_iter().map(|(rate, label)| view! {
                        <article class="portal-card">
                            <h3>{label}</h3>
                            <p class="portal-value">{rate.percentage.map_or_else(
                                || "Belum dapat dinilai".to_owned(),
                                |value| format!("{value:.2}%"),
                            )}</p>
                            <p>{format!("{} / {} · Pending {} · Eksklusi {}",
                                rate.numerator, rate.denominator, rate.pending, rate.excluded)}</p>
                        </article>
                    }).collect_view()}
                </div>
            </section>
        }
        .into_any(),
    }
}
