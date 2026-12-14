//! Source risk matrix preview and stateless, advisory hosted calculators.

fn score(likelihood: u8, impact: u8) -> Option<u8> {
    aureka_engine::catalog_rules::calculate_risk_score(i32::from(likelihood), i32::from(impact))
        .and_then(|score| u8::try_from(score).ok())
}

fn level(score: u8) -> &'static str {
    aureka_engine::catalog_rules::risk_level(i32::from(score))
}

#[cfg(target_arch = "wasm32")]
mod ui {
    use super::*;
    use leptos::prelude::*;

    const LIKELIHOOD: [&str; 5] = [
        "Jarang",
        "Kemungkinan kecil",
        "Kemungkinan sedang",
        "Kemungkinan besar",
        "Hampir pasti terjadi",
    ];
    const IMPACT: [&str; 5] = [
        "Tidak signifikan",
        "Kecil",
        "Sedang",
        "Besar",
        "Katastropik",
    ];

    #[component]
    fn AdvisoryFactor(label: &'static str, value: RwSignal<i32>) -> impl IntoView {
        view! {
            <label>{label}
                <select prop:value=move || value.get().to_string()
                    on:change=move |ev| value.set(event_target_value(&ev).parse().unwrap_or(0))>
                    <option value="0">"Belum dinilai"</option>
                    {(1..=5).map(|n| view! { <option value=n.to_string()>{n}</option> }).collect_view()}
                </select>
            </label>
        }
    }

    /// No record IDs, free-text clinical input, persistence, or approval actions.
    /// The published register remains unavailable until its authorized adapter exists.
    #[component]
    pub fn RiskAdvisory(fmea: bool) -> impl IntoView {
        let first = RwSignal::new(0_i32);
        let second = RwSignal::new(0_i32);
        let third = RwSignal::new(0_i32);
        let residual_likelihood = RwSignal::new(0_i32);
        let residual_impact = RwSignal::new(0_i32);
        let assessment = move || {
            use aureka_engine::risk_workflow::{recalculate_fmea, recalculate_risk_register};
            if fmea {
                return recalculate_fmea(first.get(), second.get(), third.get())
                    .map(|r| format!("RPN {} · Prioritas {}", r.rpn, r.priority))
                    .unwrap_or_else(|_| "Lengkapi ketiga faktor (1–5).".into());
            }
            recalculate_risk_register(
                first.get(),
                second.get(),
                (residual_likelihood.get() != 0).then(|| residual_likelihood.get()),
                (residual_impact.get() != 0).then(|| residual_impact.get()),
                "Open",
            )
            .map(|r| {
                let residual = r.residual_score.zip(r.residual_level).map_or_else(
                    || "Belum dinilai".to_owned(),
                    |(score, level)| format!("{score} — {level}"),
                );
                format!(
                    "Inheren: {} — {} · Residual: {residual}",
                    r.risk_score, r.risk_level
                )
            })
            .unwrap_or_else(|_| {
                "Lengkapi skor inheren dan kedua faktor residual bila dinilai.".into()
            })
        };
        view! {
            <section id="risk-advisory" class="portal workspace-form">
                <h2>{if fmea { "Kalkulator prioritas FMEA" } else { "Kalkulator matriks risiko" }}</h2>
                <p class="hint">"Alat bantu perhitungan, bukan register atau laporan resmi. Tidak disimpan dan tidak dikirim ke server. Jangan masukkan data pasien."</p>
                <div class="portal-grid">
                    <AdvisoryFactor label=if fmea {"Severity (1–5)"} else {"Kemungkinan (1–5)"} value=first/>
                    <AdvisoryFactor label=if fmea {"Occurrence (1–5)"} else {"Dampak (1–5)"} value=second/>
                    {fmea.then(|| view! { <AdvisoryFactor label="Detection (1–5)" value=third/> })}
                    {(!fmea).then(|| view! {
                        <AdvisoryFactor label="Kemungkinan residual (opsional)" value=residual_likelihood/>
                        <AdvisoryFactor label="Dampak residual (opsional)" value=residual_impact/>
                    })}
                </div>
                <p id="risk-advisory-result" role="status">{assessment}</p>
                <p class="hint">"Gunakan kriteria penilaian yang disahkan rumah sakit. Skor rendah tidak membuktikan efektivitas pengendalian atau persetujuan penutupan risiko."</p>
                <button type="button" class="secondary" on:click=move |_| {
                    for value in [first, second, third, residual_likelihood, residual_impact] {
                        value.set(0);
                    }
                }>"Reset penilaian"</button>
            </section>
        }
    }

    #[component]
    pub fn RiskWorkspace() -> impl IntoView {
        let likelihood = RwSignal::new(3_u8);
        let impact = RwSignal::new(3_u8);
        let residual_likelihood = RwSignal::new(0_u8);
        let residual_impact = RwSignal::new(0_u8);
        let inherent = move || score(likelihood.get(), impact.get());
        let residual = move || score(residual_likelihood.get(), residual_impact.get());
        view! {
            <section id="risk-workspace" class="portal workspace-form" aria-label="Matriks risiko">
                <h2>"Matriks penilaian risiko"</h2>
                <p class="notice">"Data contoh. Hasil tidak menetapkan tingkat risiko resmi."</p>
                <div class="portal-grid">
                    <article class="portal-card">
                        <h4>"Risiko inheren"</h4>
                        <label for="risk-likelihood">"Kemungkinan"</label>
                        <select id="risk-likelihood" prop:value=move || likelihood.get().to_string()
                            on:change=move |ev| likelihood.set(event_target_value(&ev).parse().unwrap_or(0))>
                            {LIKELIHOOD.into_iter().enumerate().map(|(i, text)| view! {
                                <option value=(i+1).to_string()>{format!("{} — {text}",i+1)}</option>
                            }).collect_view()}
                        </select>
                        <label for="risk-impact">"Dampak"</label>
                        <select id="risk-impact" prop:value=move || impact.get().to_string()
                            on:change=move |ev| impact.set(event_target_value(&ev).parse().unwrap_or(0))>
                            {IMPACT.into_iter().enumerate().map(|(i, text)| view! {
                                <option value=(i+1).to_string()>{format!("{} — {text}",i+1)}</option>
                            }).collect_view()}
                        </select>
                        <p id="risk-inherent" role="status">{move || inherent().map_or_else(
                            || "Belum dinilai".to_owned(), |value| format!("{value} — {}",level(value)))}</p>
                    </article>
                    <article class="portal-card">
                        <h4>"Risiko residual"</h4>
                        <label for="risk-residual-likelihood">"Kemungkinan residual"</label>
                        <select id="risk-residual-likelihood" prop:value=move || residual_likelihood.get().to_string()
                            on:change=move |ev| residual_likelihood.set(event_target_value(&ev).parse().unwrap_or(0))>
                            <option value="0">"Belum dinilai"</option>
                            {LIKELIHOOD.into_iter().enumerate().map(|(i, text)| view! {
                                <option value=(i+1).to_string()>{format!("{} — {text}",i+1)}</option>
                            }).collect_view()}
                        </select>
                        <label for="risk-residual-impact">"Dampak residual"</label>
                        <select id="risk-residual-impact" prop:value=move || residual_impact.get().to_string()
                            on:change=move |ev| residual_impact.set(event_target_value(&ev).parse().unwrap_or(0))>
                            <option value="0">"Belum dinilai"</option>
                            {IMPACT.into_iter().enumerate().map(|(i, text)| view! {
                                <option value=(i+1).to_string()>{format!("{} — {text}",i+1)}</option>
                            }).collect_view()}
                        </select>
                        <p id="risk-residual" role="status">{move || residual().map_or_else(
                            || "Belum dinilai".to_owned(), |value| format!("{value} — {}",level(value)))}</p>
                    </article>
                </div>
                <div class="table-scroll">
                    <table class="portal-table">
                        <caption>"Skor sumber: baris kemungkinan, kolom dampak"</caption>
                        <thead><tr><th scope="col">"Kemungkinan"</th>{(1..=5).map(|i|view!{<th scope="col">{i}</th>}).collect_view()}</tr></thead>
                        <tbody>{(1_u8..=5).rev().map(|row|view!{
                            <tr><th scope="row">{row}</th>{(1_u8..=5).map(|col|view!{
                                <td title=level(score(row,col).unwrap_or(0))>{score(row,col)}</td>
                            }).collect_view()}</tr>
                        }).collect_view()}</tbody>
                    </table>
                </div>
            </section>
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use ui::{RiskAdvisory, RiskWorkspace};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_matrix_scores_are_unique_and_match_source_rows() {
        let mut values = Vec::new();
        for row in 1..=5 {
            for col in 1..=5 {
                values.push(score(row, col).unwrap());
            }
        }
        assert_eq!(
            values,
            vec![
                1, 3, 6, 12, 20, 2, 7, 11, 15, 21, 4, 9, 13, 18, 22, 5, 10, 16, 19, 24, 8, 14, 17,
                23, 25
            ]
        );
        values.sort_unstable();
        assert_eq!(values, (1..=25).collect::<Vec<_>>());
        assert_eq!(score(0, 1), None);
        assert_eq!(score(1, 0), None);
        assert_eq!(score(6, 1), None);
        assert_eq!(score(1, 6), None);
    }

    #[test]
    fn risk_level_boundaries_match_source() {
        for (value, expected) in [
            (1, "Sangat Rendah"),
            (4, "Sangat Rendah"),
            (5, "Rendah"),
            (9, "Rendah"),
            (10, "Sedang"),
            (14, "Sedang"),
            (15, "Tinggi"),
            (19, "Tinggi"),
            (20, "Sangat Tinggi"),
            (25, "Sangat Tinggi"),
        ] {
            assert_eq!(level(value), expected);
        }
    }
}
