//! Deterministic synthetic Clinical Pathway workspace. No chart or patient input.
use aureka_engine::clinical_pathway as cp;
use leptos::prelude::*;

#[derive(Clone, Copy)]
struct Diagnosis {
    slug: &'static str,
    label: &'static str,
    code: &'static str,
    icd10: &'static str,
    href: &'static str,
    counts: [usize; 8],
}

const LIST: &str = "#/peningkatan-kinerja-klinis/clinical-pathway";
// This fixed example catalog is alphabetic, as in the legacy diagnosis picker.
const DIAGNOSES: [Diagnosis; 2] = [
    Diagnosis {
        slug: "mastektomi",
        label: "Mastektomi — contoh",
        code: "SIM-CP-02",
        icd10: "C50",
        href: "#/peningkatan-kinerja-klinis/clinical-pathway/mastektomi",
        counts: [3, 2, 2, 0, 4, 1, 2, 2],
    },
    Diagnosis {
        slug: "stroke",
        label: "Stroke — contoh",
        code: "SIM-CP-01",
        icd10: "I63",
        href: "#/peningkatan-kinerja-klinis/clinical-pathway/stroke",
        counts: [8, 2, 1, 1, 9, 1, 4, 1],
    },
];

pub fn diagnosis_slug(hash: &str) -> Option<&str> {
    let path = hash.strip_prefix('#')?;
    let path = path.strip_prefix('/').unwrap_or(path).trim_end_matches('/');
    let mut parts = path.split('/');
    let root = parts.next()?;
    let section = parts.next()?;
    let slug = parts.next()?;
    (["peningkatan-kinerja-klinis", "mutu-klinis"]
        .iter()
        .any(|legacy_root| root.eq_ignore_ascii_case(legacy_root))
        && section.eq_ignore_ascii_case("clinical-pathway")
        && !slug.is_empty()
        && parts.next().is_none())
    .then_some(slug)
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
fn DiagnosisLibrary(search: RwSignal<String>) -> impl IntoView {
    view! {
        <section id="cp-diagnosis-list" class="workspace-form">
            <h2>"Daftar diagnosis Clinical Pathway"</h2>
            <p>"Pilih diagnosis. Data contoh; hasil tidak tersimpan."</p>
            <label for="cp-diagnosis-search">"Cari nama, kode pathway, atau ICD-10 contoh"</label>
            <input id="cp-diagnosis-search" type="search" maxlength="100"
                prop:value=move || search.get()
                on:input=move |event| search.set(event_target_value(&event))/>
            <button type="button" class="secondary" id="cp-diagnosis-clear"
                disabled=move || search.get().is_empty()
                on:click=move |_| search.set(String::new())>"Hapus pencarian"</button>
            {move || {
                let query = search.get().trim().to_lowercase();
                let rows: Vec<_> = DIAGNOSES.into_iter()
                    .filter(|item| {
                        // Match the active source's name, ICD-10 and pathway-code search.
                        format!("{} {} {}", item.label, item.icd10, item.code)
                            .to_lowercase()
                            .contains(&query)
                    })
                    .collect();
                let total = rows.len();
                view! {
                    <p id="cp-diagnosis-result-count" role="status">
                        {if total == 0 {
                            "Tidak ada diagnosis contoh yang cocok.".to_owned()
                        } else {
                            format!("{total} diagnosis contoh ditemukan.")
                        }}
                    </p>
                    <ul class="portal-grid">
                        {rows.into_iter().map(|item| view! {
                            <li class="portal-card" data-cp-code=item.code>
                                <a class="workspace-shortcut" href=item.href>{item.label}</a>
                                <p>{format!("Kode contoh: {} · ICD-10 contoh: {}", item.code, item.icd10)}</p>
                            </li>
                        }).collect_view()}
                    </ul>
                }
            }}
        </section>
    }
}

#[component]
pub fn ClinicalWorkspace(slug: Option<String>, search: RwSignal<String>) -> impl IntoView {
    let diagnosis = slug.as_deref().and_then(|slug| {
        DIAGNOSES
            .into_iter()
            .find(|item| item.slug.eq_ignore_ascii_case(slug))
    });
    let library_open = RwSignal::new(false);
    match (slug, diagnosis) {
        (None, _) => view! { <DiagnosisLibrary search=search/> }.into_any(),
        (Some(_), None) => view! {
            <section id="cp-diagnosis-missing">
                <h2>"Contoh diagnosis tidak ditemukan"</h2>
                <p>"Tidak ada hasil yang ditampilkan untuk rute ini."</p>
                <a class="workspace-shortcut" href=LIST>"Kembali ke daftar diagnosis"</a>
            </section>
        }
        .into_any(),
        (_, Some(item)) => view! {
            <div class="cp-adaptive-layout" data-library-open=move || library_open.get().to_string()>
            {move || library_open.get().then(|| view! {
                <aside class="cp-context-library" aria-label="Daftar diagnosis">
                    <DiagnosisLibrary search=search/>
                </aside>
            })}
            <section id="cp-diagnosis-detail" data-diagnosis=item.slug>
                <div class="cp-detail-actions">
                    <a class="workspace-shortcut" href=LIST>"Kembali ke daftar diagnosis"</a>
                    <button type="button" class="secondary" id="cp-library-toggle"
                        aria-expanded=move || library_open.get().to_string()
                        on:click=move |_| library_open.update(|open| *open = !*open)>
                        {move || if library_open.get() { "Tutup daftar diagnosis" } else { "Tampilkan daftar diagnosis" }}
                    </button>
                </div>
                <h2>{item.label}</h2>
                <p>"Data contoh. Hasil bukan audit pasien."</p>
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
            </div>
        }
        .into_any(),
    }
}
