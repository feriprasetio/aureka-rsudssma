//! Stateless manual proportion simulation, not an official SPM indicator record.
use aureka_engine::spm::{self, Monthly, Status};
use serde_json::{Value, json};

fn indicator() -> Value {
    json!({
        "source_mode": "standalone",
        "calculation_config": {
            "method": "ratio", "multiplier": 100, "result_unit": "%",
            "aggregation": "weighted_ratio"
        }
    })
}

fn count(raw: &str) -> Result<Option<u64>, ()> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    raw.parse::<u64>()
        .ok()
        .filter(|n| *n <= 9_007_199_254_740_991)
        .map(Some)
        .ok_or(())
}

pub(crate) fn monthly(month: u8, numerator: &str, denominator: &str) -> Result<Monthly, ()> {
    let input = json!({
        "numerator": count(numerator)?,
        "denominator": count(denominator)?
    });
    Ok(spm::calculate_month(
        &indicator(),
        &input,
        &Value::Null,
        month,
    ))
}

pub(crate) fn month_text(month: &Result<Monthly, ()>) -> String {
    match month {
        Ok(row) if row.totals.status != Status::Invalid => row
            .totals
            .value
            .map_or_else(|| "Belum dapat dihitung".into(), |v| format!("{v:.2}%")),
        _ => "Masukan tidak valid".into(),
    }
}

pub(crate) fn annual_text(rows: &[Result<Monthly, ()>]) -> String {
    if rows.iter().any(|row| {
        !row.as_ref()
            .is_ok_and(|m| m.totals.status != Status::Invalid)
    }) {
        return "Perbaiki masukan tidak valid sebelum menghitung ringkasan.".into();
    }
    let monthly: Vec<_> = rows
        .iter()
        .filter_map(|row| row.as_ref().ok())
        .cloned()
        .collect();
    let measured = monthly.iter().filter(|m| m.totals.value.is_some()).count();
    let totals = spm::aggregate_months(&indicator(), &monthly);
    if totals.status == Status::Invalid {
        return "Ringkasan tidak valid.".into();
    }
    totals.value.map_or_else(
        || "Belum dapat dihitung".into(),
        |value| format!("{value:.2}% · {measured}/12 bulan terukur"),
    )
}

#[cfg(target_arch = "wasm32")]
mod ui {
    use super::*;
    use leptos::prelude::*;

    #[component]
    pub fn SpmAdvisory() -> impl IntoView {
        let numerators: [RwSignal<String>; 12] =
            std::array::from_fn(|_| RwSignal::new(String::new()));
        let denominators: [RwSignal<String>; 12] =
            std::array::from_fn(|_| RwSignal::new(String::new()));
        let months = [
            "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
        ];
        view! {
            <section id="spm-advisory" class="portal workspace-form">
                <h2>"Simulasi SPM — proporsi manual"</h2>
                <p class="hint">"Hanya untuk metode proporsi manual. Tidak menggunakan profil resmi atau data mutu terhubung. Masukkan jumlah agregat sintetis, bukan data pasien. Tidak disimpan atau dikirim ke server."</p>
                <p class="hint">"Ringkasan memakai total pembilang dibagi total penyebut bulan terukur, bukan rerata persentase bulanan. Penyebut nol atau data kosong tidak dianggap capaian nol."</p>
                <div class="table-scroll">
                    <table class="portal-table">
                        <thead><tr><th scope="col">"Bulan"</th><th scope="col">"Pembilang"</th><th scope="col">"Penyebut"</th><th scope="col">"Hasil simulasi"</th></tr></thead>
                        <tbody>
                            {months.into_iter().enumerate().map(|(i, label)| {
                                let n = numerators[i];
                                let d = denominators[i];
                                view! {
                                    <tr>
                                        <th scope="row">{label}</th>
                                        <td><input id=format!("spm-n-{}", i+1) aria-label=format!("Pembilang {label}") type="number" min="0" step="1" max="9007199254740991" prop:value=move || n.get() on:input=move |ev| n.set(event_target_value(&ev))/></td>
                                        <td><input id=format!("spm-d-{}", i+1) aria-label=format!("Penyebut {label}") type="number" min="0" step="1" max="9007199254740991" prop:value=move || d.get() on:input=move |ev| d.set(event_target_value(&ev))/></td>
                                        <td id=format!("spm-month-{}", i+1)>{move || month_text(&monthly((i+1) as u8, &n.get(), &d.get()))}</td>
                                    </tr>
                                }
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
                <p id="spm-advisory-result" role="status">{move || {
                    let rows: Vec<_> = (0..12).map(|i| monthly((i+1) as u8, &numerators[i].get(), &denominators[i].get())).collect();
                    annual_text(&rows)
                }}</p>
                <p class="hint">"Bulan kosong dikecualikan; ringkasan parsial bukan capaian tahunan resmi. Gunakan profil dan target yang disahkan untuk penilaian resmi."</p>
                <button type="button" class="secondary" on:click=move |_| {
                    for signal in numerators.into_iter().chain(denominators) {
                        signal.set(String::new());
                    }
                }>"Reset simulasi"</button>
            </section>
        }
    }
}
#[cfg(target_arch = "wasm32")]
pub use ui::SpmAdvisory;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_proportion_uses_pooled_denominators_and_keeps_missing_distinct() {
        let rows = [
            monthly(1, "1", "1"),
            monthly(2, "0", "9"),
            monthly(3, "", ""),
        ];
        assert_eq!(month_text(&rows[1]), "0.00%");
        assert_eq!(month_text(&rows[2]), "Belum dapat dihitung");
        assert_eq!(annual_text(&rows), "10.00% · 2/12 bulan terukur");
        assert_eq!(month_text(&monthly(4, "0", "0")), "Belum dapat dihitung");
    }

    #[test]
    fn invalid_counts_block_summary_instead_of_silently_discarding() {
        for (n, d) in [
            ("-1", "10"),
            ("11", "10"),
            ("1.5", "10"),
            ("9007199254740992", "10"),
        ] {
            let rows = [monthly(1, "1", "1"), monthly(2, n, d)];
            assert_eq!(month_text(&rows[1]), "Masukan tidak valid");
            assert!(annual_text(&rows).starts_with("Perbaiki"));
        }
    }
}
