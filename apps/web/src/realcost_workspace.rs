//! Local numerical reconciliation using the existing Rust Realcost engine.
use aureka_engine::realcost::{self, COMPONENTS, EpisodeFacts};
use leptos::prelude::*;
const LABELS: [&str; COMPONENTS] = [
    "Prosedur non-bedah",
    "Prosedur bedah",
    "Konsultasi",
    "Tenaga ahli",
    "Keperawatan",
    "Penunjang",
    "Radiologi",
    "Laboratorium",
    "Pelayanan darah",
    "Rehabilitasi",
    "Kamar akomodasi",
    "Rawat intensif",
    "Obat",
    "Alat kesehatan",
    "Bahan medis habis pakai",
    "Sewa alat",
    "Obat kronis",
    "Obat kemoterapi",
];
const MAX_CENTS: i64 = 100_000_000_000_000;

// Parse decimal rupiah exactly before adapting to the legacy f64 engine.
// No grouping, exponent notation, negative amounts or silent rounding.
fn amount_cents(s: &str) -> Option<i64> {
    let normalized = s.trim().replace(',', ".");
    let (whole, fraction) = normalized.split_once('.').unwrap_or((&normalized, ""));
    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || fraction.len() > 2
        || !fraction.bytes().all(|b| b.is_ascii_digit())
        || (normalized.contains('.') && fraction.is_empty())
    {
        return None;
    }
    let whole = whole.parse::<i64>().ok()?;
    let fraction_cents = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<i64>().ok()?.checked_mul(10)?,
        _ => fraction.parse::<i64>().ok()?,
    };
    let cents = whole.checked_mul(100)?.checked_add(fraction_cents)?;
    (cents <= MAX_CENTS).then_some(cents)
}

fn amount(s: &str) -> Option<f64> {
    amount_cents(s).map(|cents| cents as f64 / 100.0)
}

fn optional_billing(s: &str, available: bool) -> Option<Option<f64>> {
    if !available || s.trim().is_empty() {
        Some(None)
    } else {
        amount(s).map(Some)
    }
}

fn format_cents(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let magnitude = cents.unsigned_abs();
    format!("Rp {sign}{}.{:02}", magnitude / 100, magnitude % 100)
}

// Inputs were bounded to exact cents before conversion to f64. Recover
// those cents for presentation, without changing the engine's tolerance.
fn input_cents(amount: f64) -> i64 {
    (amount * 100.0).round() as i64
}
#[component]
fn Amount(
    label: &'static str,
    value: RwSignal<String>,
    #[prop(optional)] billing_available: Option<RwSignal<bool>>,
) -> impl IntoView {
    view! {<label>{label}<input type="number" min="0" max="1000000000000" step="0.01" disabled=move||billing_available.is_some_and(|flag|!flag.get()) prop:value=move||value.get() on:input=move|ev|value.set(event_target_value(&ev))/></label>}
}
#[component]
pub fn RealcostWorkspace() -> impl IntoView {
    let hospital = RwSignal::new("1000000".to_owned());
    let package = RwSignal::new("900000".to_owned());
    let total = RwSignal::new("900000".to_owned());
    let extra = RwSignal::new("0".to_owned());
    let billing_total = RwSignal::new("1000000".to_owned());
    let has_billing = RwSignal::new(true);
    let costs: [RwSignal<String>; COMPONENTS] =
        std::array::from_fn(|i| RwSignal::new(if i == 0 { "1000000".into() } else { "0".into() }));
    let billing: [RwSignal<String>; COMPONENTS] =
        std::array::from_fn(|i| RwSignal::new(if i == 0 { "1000000".into() } else { "0".into() }));
    let facts = move || {
        let available = has_billing.get();
        let mut c = [0.0; COMPONENTS];
        let mut b = [None; COMPONENTS];
        for i in 0..COMPONENTS {
            c[i] = amount(&costs[i].get())?;
            b[i] = optional_billing(&billing[i].get(), available)?;
        }
        let raw = billing_total.get();
        Some(EpisodeFacts {
            tarif_rs: amount(&hospital.get())?,
            tariff_inacbg: amount(&package.get())?,
            total_tarif: amount(&total.get())?,
            tarif_poli_eks: amount(&extra.get())?,
            billing_group_total_tarif_rs: optional_billing(&raw, available)?,
            has_billing_group: available,
            costs: c,
            billing: b,
        })
    };
    view! {
        <section id="realcost-workspace" class="panel portal workspace-form">
            <h2>"Realcost · Rekonsiliasi biaya"</h2>
            <p class="hint">"Data contoh satu episode. Jangan masukkan identitas atau tagihan pasien."</p>
            <div class="portal-grid">
                <Amount label="Tarif rumah sakit (Rp)" value=hospital/><Amount label="Tarif INA-CBG (Rp)" value=package/>
                <Amount label="Total tarif (Rp)" value=total/><Amount label="Tarif poli eks (Rp)" value=extra/>
                <Amount label="Total tarif RS pada billing group (kosong = tidak tersedia)" value=billing_total billing_available=has_billing/>
                <label class="form-check"><input type="checkbox" prop:checked=move||has_billing.get() on:change=move|ev|has_billing.set(event_target_checked(&ev))/>"Billing group tersedia"</label>
            </div>
            {move||match facts(){
                None=>view!{<p role="status">"Nominal wajib valid, nonnegatif, maksimal Rp 1 triliun, dengan maksimal dua angka desimal. Billing kosong berarti tidak tersedia."</p>}.into_any(),
                Some(row)=>{let r=realcost::reconcile_episodes(std::slice::from_ref(&row));view!{
                    <div class="portal-grid"><article class="portal-card"><h3>"Selisih tarif RS − INA-CBG"</h3><strong class="portal-value">{format_cents(input_cents(row.tarif_rs)-input_cents(row.tariff_inacbg))}</strong></article>
                    <article class="portal-card"><h3>"Total 18 komponen"</h3><strong class="portal-value">{format_cents(row.costs.iter().copied().map(input_cents).sum::<i64>())}</strong></article></div>
                    <h3>"Cakupan data billing"</h3>
                    <p role="status">{if row.has_billing_group {format!("{} dari {} komponen billing tersedia. Total tarif billing: {}.",row.billing.iter().filter(|v|v.is_some()).count(),COMPONENTS,if row.billing_group_total_tarif_rs.is_some(){"tersedia"}else{"belum tersedia"})}else{"Billing group tidak tersedia; perbandingan komponen C2 tidak dapat dinilai.".to_owned()}}</p>
                    <h3>"Temuan rekonsiliasi (toleransi Rp 1)"</h3>
                    <p class="hint">"Hitungan engine legacy mencakup total billing yang hilang sebagai temuan; nol temuan komponen tidak berarti cocok jika billing tidak tersedia."</p>
                    <ul><li>{format!("Ketidaksesuaian total komponen: {} · selisih Rp {:.2}",r.component_total_mismatch_count,r.component_total_mismatch_amount)}</li>
                    <li>{format!("Ketidaksesuaian komponen billing C2: {}",r.c2_billing_group_mismatch_count)}</li>
                    <li>{format!("Ketidaksesuaian total tarif RS C2: {}",r.c2_total_tarif_mismatch_count)}</li>
                    <li>{format!("Ketidaksesuaian total tarif dan paket: {}",r.total_tarif_vs_package_mismatch_count)}</li></ul>
                }.into_any()}
            }}
            <h3>"Komponen biaya"</h3>
            <div class="table-scroll"><table class="portal-table"><thead><tr><th scope="col">"Komponen"</th><th scope="col">"Biaya (Rp)"</th><th scope="col">"Billing C2 (Rp)"</th></tr></thead><tbody>
            {LABELS.into_iter().enumerate().map(|(i,label)|{let c=costs[i];let b=billing[i];view!{<tr><th scope="row">{label}</th><td><input aria-label=format!("Biaya {label}") type="number" min="0" max="1000000000000" step="0.01" prop:value=move||c.get() on:input=move|ev|c.set(event_target_value(&ev))/></td><td><input aria-label=format!("Billing {label}") type="number" min="0" max="1000000000000" step="0.01" disabled=move||!has_billing.get() prop:value=move||b.get() on:input=move|ev|b.set(event_target_value(&ev))/></td></tr>}}).collect_view()}
            </tbody></table></div>
            <p>"Impor XLSX, episode pasien, INA-CBG, diagnosis, dan linkage klinis memerlukan integrasi server yang terotorisasi."</p>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exact_cents_without_rounding() {
        assert_eq!(amount_cents("0"), Some(0));
        assert_eq!(amount_cents("12,3"), Some(1230));
        assert_eq!(amount_cents("12.34"), Some(1234));
        assert_eq!(amount_cents("1000000000000.00"), Some(MAX_CENTS));
    }

    #[test]
    fn rejects_invalid_and_out_of_bounds_amounts() {
        for value in [
            "",
            "-1",
            "1e3",
            "NaN",
            "1.001",
            "1.",
            "1,000.00",
            "1000000000000.01",
        ] {
            assert_eq!(amount_cents(value), None, "{value}");
        }
    }

    #[test]
    fn billing_absence_is_distinct_from_zero_and_invalid_input() {
        assert_eq!(optional_billing("99", false), Some(None));
        assert_eq!(optional_billing("invalid", false), Some(None));
        assert_eq!(optional_billing("", true), Some(None));
        assert_eq!(optional_billing("0", true), Some(Some(0.0)));
        assert_eq!(optional_billing("invalid", true), None);
    }

    #[test]
    fn presentation_uses_exact_signed_cents() {
        assert_eq!(format_cents(-101), "Rp -1.01");
        assert_eq!(format_cents(0), "Rp 0.00");
        assert_eq!(
            input_cents(amount("999999999999.99").unwrap()),
            MAX_CENTS - 1
        );
    }
}
