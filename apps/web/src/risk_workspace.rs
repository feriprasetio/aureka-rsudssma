//! Source risk matrix preview, for synthetic inputs only.

const MATRIX: [[u8; 5]; 5] = [
    [1, 3, 6, 12, 20],
    [2, 7, 11, 15, 21],
    [4, 9, 13, 18, 22],
    [5, 10, 16, 19, 24],
    [8, 14, 17, 23, 25],
];

fn score(likelihood: u8, impact: u8) -> Option<u8> {
    let row = usize::from(likelihood.checked_sub(1)?);
    let col = usize::from(impact.checked_sub(1)?);
    MATRIX.get(row)?.get(col).copied()
}

fn level(score: u8) -> &'static str {
    match score {
        20.. => "Sangat Tinggi",
        15..=19 => "Tinggi",
        10..=14 => "Sedang",
        5..=9 => "Rendah",
        _ => "Sangat Rendah",
    }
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
    pub fn RiskWorkspace() -> impl IntoView {
        let likelihood = RwSignal::new(3_u8);
        let impact = RwSignal::new(3_u8);
        let residual_likelihood = RwSignal::new(0_u8);
        let residual_impact = RwSignal::new(0_u8);
        let inherent = move || score(likelihood.get(), impact.get());
        let residual = move || score(residual_likelihood.get(), residual_impact.get());
        view! {
            <section id="risk-workspace" class="portal workspace-form" aria-label="Simulasi matriks risiko">
                <h2>"Matriks penilaian risiko"</h2>
                <p class="notice">"Contoh sintetis; tidak menyimpan register atau menetapkan risiko klinis."</p>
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
pub use ui::RiskWorkspace;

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
