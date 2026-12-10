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
fn amount(s: &str) -> Option<f64> {
    s.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0 && *v <= 1e12)
}
#[component]
fn Amount(label: &'static str, value: RwSignal<String>) -> impl IntoView {
    view! {<label>{label}<input type="number" min="0" max="1000000000000" step="any" prop:value=move||value.get() on:input=move|ev|value.set(event_target_value(&ev))/></label>}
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
        let mut c = [0.0; COMPONENTS];
        let mut b = [None; COMPONENTS];
        for i in 0..COMPONENTS {
            c[i] = amount(&costs[i].get())?;
            let raw = billing[i].get();
            if !raw.trim().is_empty() {
                b[i] = Some(amount(&raw)?);
            }
        }
        let raw = billing_total.get();
        Some(EpisodeFacts {
            tarif_rs: amount(&hospital.get())?,
            tariff_inacbg: amount(&package.get())?,
            total_tarif: amount(&total.get())?,
            tarif_poli_eks: amount(&extra.get())?,
            billing_group_total_tarif_rs: if raw.trim().is_empty() {
                None
            } else {
                Some(amount(&raw)?)
            },
            has_billing_group: has_billing.get(),
            costs: c,
            billing: b,
        })
    };
    view! {
        <section id="realcost-workspace" class="panel portal workspace-form">
            <h2>"Realcost · Rekonsiliasi biaya"</h2>
            <p class="hint">"Simulasi angka sintetis satu episode; jangan masukkan identitas atau tagihan pasien. Tidak ada akses, impor, atau penyimpanan data produksi."</p>
            <div class="portal-grid">
                <Amount label="Tarif rumah sakit (Rp)" value=hospital/><Amount label="Tarif INA-CBG (Rp)" value=package/>
                <Amount label="Total tarif (Rp)" value=total/><Amount label="Tarif poli eks (Rp)" value=extra/>
                <Amount label="Total tarif RS pada billing group (kosong = tidak tersedia)" value=billing_total/>
                <label class="form-check"><input type="checkbox" prop:checked=move||has_billing.get() on:change=move|ev|has_billing.set(event_target_checked(&ev))/>"Billing group tersedia"</label>
            </div>
            {move||match facts(){
                None=>view!{<p role="status">"Nominal wajib valid, nonnegatif dan maksimal Rp 1 triliun. Billing kosong berarti tidak tersedia."</p>}.into_any(),
                Some(row)=>{let r=realcost::reconcile_episodes(std::slice::from_ref(&row));view!{
                    <div class="portal-grid"><article class="portal-card"><h3>"Selisih tarif RS − INA-CBG"</h3><strong class="portal-value">{format!("Rp {:.2}",row.tarif_rs-row.tariff_inacbg)}</strong></article>
                    <article class="portal-card"><h3>"Total 18 komponen"</h3><strong class="portal-value">{format!("Rp {:.2}",row.costs.iter().sum::<f64>())}</strong></article></div>
                    <h3>"Temuan rekonsiliasi (toleransi Rp 1)"</h3>
                    <ul><li>{format!("Ketidaksesuaian total komponen: {} · selisih Rp {:.2}",r.component_total_mismatch_count,r.component_total_mismatch_amount)}</li>
                    <li>{format!("Ketidaksesuaian komponen billing C2: {}",r.c2_billing_group_mismatch_count)}</li>
                    <li>{format!("Ketidaksesuaian total tarif RS C2: {}",r.c2_total_tarif_mismatch_count)}</li>
                    <li>{format!("Ketidaksesuaian total tarif dan paket: {}",r.total_tarif_vs_package_mismatch_count)}</li></ul>
                }.into_any()}
            }}
            <h3>"Komponen biaya"</h3>
            <div class="table-scroll"><table class="portal-table"><thead><tr><th scope="col">"Komponen"</th><th scope="col">"Biaya (Rp)"</th><th scope="col">"Billing C2 (Rp)"</th></tr></thead><tbody>
            {LABELS.into_iter().enumerate().map(|(i,label)|{let c=costs[i];let b=billing[i];view!{<tr><th scope="row">{label}</th><td><input aria-label=format!("Biaya {label}") type="number" min="0" step="any" prop:value=move||c.get() on:input=move|ev|c.set(event_target_value(&ev))/></td><td><input aria-label=format!("Billing {label}") type="number" min="0" step="any" prop:value=move||b.get() on:input=move|ev|b.set(event_target_value(&ev))/></td></tr>}}).collect_view()}
            </tbody></table></div>
            <p>"Impor XLSX, episode pasien, INA-CBG, diagnosis, dan linkage klinis memerlukan integrasi server yang terotorisasi."</p>
        </section>
    }
}
