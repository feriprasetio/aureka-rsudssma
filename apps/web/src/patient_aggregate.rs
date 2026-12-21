//! Patient analytics aggregate preview; no patient rows, credentials or API calls.
use aureka_engine::patient_analytics::{ValidationError, coverage, validate};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scenario {
    Standard,
    Empty,
    Denied,
    WrongScope,
}

fn fixture(scenario: Scenario) -> Value {
    if scenario == Scenario::Denied {
        return json!({"allowed":false});
    }
    let has_data = scenario != Scenario::Empty;
    let n = |value: u64| if has_data { value } else { 0 };
    json!({
        "allowed": true, "year": 2027,
        "scope_room_id": if scenario == Scenario::WrongScope { 31 } else { 30 },
        "episodes": n(12), "unique_patients": n(10), "inpatient_episodes": n(8),
        "discharged_inpatients": n(6), "active_inpatients": n(2),
        "valid_mrn": n(11), "invalid_mrn": n(1),
        "diagnosis_available": n(10), "diagnosis_missing": n(2),
        "icd10_coded": n(8), "diagnosis_uncoded": n(2),
        "los_count": n(5), "average_los": has_data.then_some(3.4),
        "top_icd10": if has_data {json!([{"code":"SYN-A","diagnosis":"Diagnosis contoh A","count":5},{"code":"SYN-B","diagnosis":"Diagnosis contoh B","count":3}])} else {json!([])},
        "los_bands": if has_data {json!([{"label":"1–3 hari","count":3},{"label":"4–7 hari","count":2}])} else {json!([])},
        "units": [],
        "monthly": (1..=12).map(|month| json!({"month":month,"count":if month == 1 {n(12)} else {0}})).collect::<Vec<_>>()
    })
}

fn validated(scenario: Scenario) -> Result<Value, ValidationError> {
    let value = fixture(scenario);
    validate(&value, 2027, Some(30))?;
    Ok(value)
}

fn coverage_label(value: &Value, numerator: &str, denominator: &str) -> String {
    value[numerator]
        .as_f64()
        .zip(value[denominator].as_f64())
        .and_then(|(observed, eligible)| coverage(observed, eligible))
        .map_or_else(|| "—".to_owned(), |v| format!("{v:.1}%"))
}

#[cfg(target_arch = "wasm32")]
mod ui {
    use super::*;
    use leptos::prelude::*;

    #[component]
    pub fn PatientAggregate() -> impl IntoView {
        let scenario = RwSignal::new(Scenario::Standard);
        view! {
            <section id="patient-aggregate" class="portal workspace-form">
                <h2>"Analitik agregat pasien"</h2>
                <p class="notice">"Data contoh · Unit 30 · 2027."</p>
                <label for="patient-scenario" hidden=!crate::staging_session::local_origin()>"Skenario data"</label>
                <select id="patient-scenario" hidden=!crate::staging_session::local_origin() on:change=move |ev| {
                    scenario.set(match event_target_value(&ev).as_str() {
                        "empty" => Scenario::Empty,
                        "denied" => Scenario::Denied,
                        "wrong" => Scenario::WrongScope,
                        _ => Scenario::Standard,
                    });
                }>
                    <option value="standard">"Agregat tersedia"</option>
                    <option value="empty">"Tidak ada episode"</option>
                    <option value="denied">"Akses ditolak"</option>
                    <option value="wrong">"Lingkup tidak sesuai"</option>
                </select>
                {move || match validated(scenario.get()) {
                    Err(_) => view! {
                        <p id="patient-unavailable" role="status">"Agregat tidak tersedia untuk lingkup ini. Periksa hak akses dan unit Anda."</p>
                    }.into_any(),
                    Ok(value) => {
                        let los = value["average_los"].as_f64().map_or_else(|| "—".to_owned(), |n| format!("{n:.1} hari"));
                        let cards = [
                            ("Episode", value["episodes"].to_string()),
                            ("Pasien unik", value["unique_patients"].to_string()),
                            ("Cakupan diagnosis", coverage_label(&value, "diagnosis_available", "episodes")),
                            ("Cakupan kode ICD-10", coverage_label(&value, "icd10_coded", "diagnosis_available")),
                        ];
                        let months = value["monthly"].as_array().cloned().unwrap_or_default();
                        let codes = value["top_icd10"].as_array().cloned().unwrap_or_default();
                        view! {
                            <div id="patient-ready">
                                <div class="portal-grid">
                                    {cards.into_iter().map(|(label, value)|view!{
                                        <article class="portal-card"><h4>{label}</h4><strong class="portal-value">{value}</strong></article>
                                    }).collect_view()}
                                    <article class="portal-card"><h4>"Rerata LOS"</h4><strong id="patient-los" class="portal-value">{los}</strong></article>
                                </div>
                                <div class="table-scroll">
                                    <table id="patient-months" class="portal-table">
                                        <caption>"Episode per bulan"</caption>
                                        <thead><tr><th scope="col">"Bulan"</th><th scope="col">"Episode"</th></tr></thead>
                                        <tbody>{months.into_iter().map(|row|view!{
                                            <tr><th scope="row">{row["month"].to_string()}</th><td>{row["count"].to_string()}</td></tr>
                                        }).collect_view()}</tbody>
                                    </table>
                                </div>
                                <div class="table-scroll">
                                    <table id="patient-codes" class="portal-table">
                                        <caption>"Kode diagnosis contoh"</caption>
                                        <thead><tr><th scope="col">"Kode"</th><th scope="col">"Diagnosis"</th><th scope="col">"Jumlah"</th></tr></thead>
                                        <tbody>{codes.into_iter().map(|row|view!{
                                            <tr><th scope="row">{row["code"].as_str().unwrap_or_default().to_owned()}</th><td>{row["diagnosis"].as_str().unwrap_or_default().to_owned()}</td><td>{row["count"].to_string()}</td></tr>
                                        }).collect_view()}</tbody>
                                    </table>
                                </div>
                            </div>
                        }.into_any()
                    }
                }}
            </section>
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use ui::PatientAggregate;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_validation_and_missing_coverage() {
        let standard = validated(Scenario::Standard).unwrap();
        assert_eq!(
            coverage_label(&standard, "icd10_coded", "diagnosis_available"),
            "80.0%"
        );
        let empty = validated(Scenario::Empty).unwrap();
        assert_eq!(
            coverage_label(&empty, "icd10_coded", "diagnosis_available"),
            "—"
        );
        assert!(empty["average_los"].is_null());
        assert_eq!(validated(Scenario::Denied), Err(ValidationError::Denied));
        assert_eq!(
            validated(Scenario::WrongScope),
            Err(ValidationError::InvalidScopeOrShape)
        );
    }

    #[test]
    fn invalid_count_is_distinct_from_zero() {
        for invalid in [Value::Null, json!("0"), json!(9_007_199_254_740_992_u64)] {
            assert_eq!(
                coverage_label(
                    &json!({"observed": invalid, "eligible": 10}),
                    "observed",
                    "eligible"
                ),
                "—"
            );
        }
        assert_eq!(
            coverage_label(
                &json!({"observed": 0, "eligible": 10}),
                "observed",
                "eligible"
            ),
            "0.0%"
        );
    }
}
