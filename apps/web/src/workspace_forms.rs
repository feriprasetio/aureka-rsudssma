//! Structured, local-only simulation of already migrated business functions.
use aureka_engine::{clinical_pathway as cp, incident_grading as ig, spm, tabular, workbook};
use leptos::prelude::*;
use serde_json::{Value, json};

fn count(text: &str) -> Option<usize> {
    text.parse::<usize>().ok().filter(|n| *n <= 500)
}
fn number(text: &str) -> Option<f64> {
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && n.abs() <= 1e12)
}
fn percent(n: Option<f64>) -> String {
    n.map(|n| format!("{n:.2}%"))
        .unwrap_or_else(|| "Belum dapat dinilai".into())
}

#[component]
fn CountField(id: &'static str, label: &'static str, value: RwSignal<String>) -> impl IntoView {
    view! {<label>{label}<input id=id type="number" min="0" max="500" step="1" prop:value=move||value.get() on:input=move|ev|value.set(event_target_value(&ev))/></label>}
}
#[component]
fn RateSummary(label: &'static str, rate: cp::Rate) -> impl IntoView {
    view! {<article class="portal-card"><small>{label}</small><p class="portal-value">{percent(rate.percentage)}</p><p>{format!("{} / {} · Pending {} · Eksklusi {}",rate.numerator,rate.denominator,rate.pending,rate.excluded)}</p></article>}
}

#[component]
pub fn ClinicalForm() -> impl IntoView {
    let ppa = RwSignal::new("8".to_owned());
    let ppa_fail = RwSignal::new("2".to_owned());
    let ppa_pending = RwSignal::new("1".to_owned());
    let ppa_excluded = RwSignal::new("1".to_owned());
    let complete = RwSignal::new("9".to_owned());
    let incomplete = RwSignal::new("1".to_owned());
    let episode_ok = RwSignal::new("4".to_owned());
    let episode_fail = RwSignal::new("1".to_owned());
    let result = move || {
        let ppa = count(&ppa.get())?;
        let ppa_fail = count(&ppa_fail.get())?;
        let ppa_pending = count(&ppa_pending.get())?;
        let ppa_excluded = count(&ppa_excluded.get())?;
        let complete = count(&complete.get())?;
        let incomplete = count(&incomplete.get())?;
        let episode_ok = count(&episode_ok.get())?;
        let episode_fail = count(&episode_fail.get())?;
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
        Some(cp::calculate(&cp::PathwayInput {
            ppa_service_observations: [
                vec![service(cp::ServiceStatus::Compliant, false); ppa],
                vec![service(cp::ServiceStatus::NonCompliant, false); ppa_fail],
                vec![service(cp::ServiceStatus::Pending, false); ppa_pending],
                vec![service(cp::ServiceStatus::Excluded, true); ppa_excluded],
            ]
            .concat(),
            required_components: [
                vec![component(cp::ComponentStatus::Complete); complete],
                vec![component(cp::ComponentStatus::Incomplete); incomplete],
            ]
            .concat(),
            patient_episodes: [
                vec![episode(cp::Compliance::Compliant); episode_ok],
                vec![episode(cp::Compliance::NonCompliant); episode_fail],
            ]
            .concat(),
        }))
    };
    view! {
        <section id="clinical-form" class="panel portal workspace-form">
            <h2>"Clinical Pathway — simulasi audit"</h2><p class="hint">"Jumlah sintetis per kategori, bukan episode pasien. Eksklusi dianggap sudah tervalidasi untuk simulasi saja."</p>
            <div class="portal-grid">
                <CountField id="cp-pass" label="PPA patuh" value=ppa/>
                <CountField id="cp-fail" label="PPA tidak patuh" value=ppa_fail/>
                <CountField id="cp-pending" label="PPA pending" value=ppa_pending/>
                <CountField id="cp-excluded" label="Eksklusi PPA tervalidasi" value=ppa_excluded/>
                <CountField id="cp-complete" label="Komponen wajib lengkap" value=complete/>
                <CountField id="cp-incomplete" label="Komponen wajib tidak lengkap" value=incomplete/>
                <CountField id="cp-episode-ok" label="Episode eligible patuh" value=episode_ok/>
                <CountField id="cp-episode-fail" label="Episode eligible tidak patuh" value=episode_fail/>
            </div>
            <div id="cp-summary" class="portal-grid" aria-live="polite">{move||match result(){
                Some(r)=>view!{
                    <RateSummary label="INM PPA · target 80%" rate=r.official_inm_ppa.rate/>
                    <RateSummary label="Kelengkapan komponen wajib" rate=r.required_component_completeness/>
                    <RateSummary label="Kepatuhan episode" rate=r.patient_episode_compliance/>
                }.into_any(),
                None=>view!{<p role="status">"Jumlah harus bilangan bulat 0–500."</p>}.into_any()
            }}</div>
        </section>
    }
}

#[component]
pub fn IncidentForm() -> impl IntoView {
    let kind = RwSignal::new("KTD".to_owned());
    let likelihood = RwSignal::new("jarang".to_owned());
    let impact = RwSignal::new("moderat".to_owned());
    view! {
        <section id="incident-form" class="panel portal workspace-form">
            <h2>"Keselamatan pasien — grading insiden"</h2><p class="hint">"Simulasi matriks sumber, bukan laporan insiden atau keputusan Tim KP."</p>
            <div class="portal-grid">
                <label>"Jenis insiden"<select id="incident-kind" prop:value=move||kind.get() on:change=move|ev|kind.set(event_target_value(&ev))>{["KPC","KNC","KTC","KTD","Sentinel"].into_iter().map(|s|view!{<option value=s>{s}</option>}).collect_view()}</select></label>
                <label>"Probabilitas"<select id="incident-likelihood" prop:value=move||likelihood.get() on:change=move|ev|likelihood.set(event_target_value(&ev))>{["","sangat jarang","jarang","mungkin","sering","sangat sering"].into_iter().map(|s|view!{<option value=s>{if s.is_empty(){"Belum dinilai"}else{s}}</option>}).collect_view()}</select></label>
                <label>"Dampak"<select id="incident-impact" prop:value=move||impact.get() on:change=move|ev|impact.set(event_target_value(&ev))>{["","tidak signifikan","minor","moderat","mayor","katastropik"].into_iter().map(|s|view!{<option value=s>{if s.is_empty(){"Belum dinilai"}else{s}}</option>}).collect_view()}</select></label>
            </div>
            <div id="incident-summary" class="portal-card" aria-live="polite">{move||match ig::grade(&ig::IncidentInput{incident_type:kind.get(),likelihood:likelihood.get(),impact:impact.get()}){
                Some(g)=>view!{<strong>{format!("{} · {}",g.label,g.level)}</strong><p>{g.action}</p><p>{g.deadline}</p>}.into_any(),
                None=>view!{<p>"Belum dapat dinilai."</p>}.into_any()
            }}</div>
        </section>
    }
}

#[component]
pub fn SpmForm() -> impl IntoView {
    let rows: [(RwSignal<String>, RwSignal<String>); 12] = std::array::from_fn(|i| {
        (
            RwSignal::new(if i == 0 {
                "8".into()
            } else if i == 1 {
                "18".into()
            } else {
                String::new()
            }),
            RwSignal::new(if i == 0 {
                "10".into()
            } else if i == 1 {
                "20".into()
            } else {
                String::new()
            }),
        )
    });
    let target = RwSignal::new("80".to_owned());
    let indicator = move || json!({"source_mode":"manual","target_operator":">=","target_value":number(&target.get()),"calculation_config":{"method":"ratio","aggregation":"weighted_ratio","multiplier":100,"scale_max":4,"result_unit":"%"}});
    let calculate = move || {
        let i = indicator();
        let months = rows
            .iter()
            .enumerate()
            .map(|(m, (n, d))| {
                spm::calculate_month(
                    &i,
                    &json!({"numerator":number(&n.get()),"denominator":number(&d.get())}),
                    &Value::Null,
                    (m + 1) as u8,
                )
            })
            .collect::<Vec<_>>();
        spm::aggregate_months(&i, &months)
    };
    view! {
        <section id="spm-form" class="panel portal workspace-form">
            <h2>"SPM — rekap rasio bulanan"</h2><p class="hint">"Simulasi indikator rasio manual dengan agregasi pembilang/penyebut berbobot. Bukan seluruh katalog SPM."</p>
            <label>"Target persentase"<input id="spm-target" type="number" step="any" prop:value=move||target.get() on:input=move|ev|target.set(event_target_value(&ev))/></label>
            <div class="table-scroll"><table class="portal-table"><thead><tr><th scope="col">"Bulan"</th><th scope="col">"Pembilang"</th><th scope="col">"Penyebut"</th><th scope="col">"Capaian"</th></tr></thead>
                <tbody>{rows.into_iter().enumerate().map(|(m,(n,d))|view!{
                    <tr><th scope="row">{m+1}</th><td><input id=format!("spm-n-{}",m+1) aria-label=format!("Pembilang bulan {}",m+1) type="number" min="0" step="any" prop:value=move||n.get() on:input=move|ev|n.set(event_target_value(&ev))/></td>
                    <td><input id=format!("spm-d-{}",m+1) aria-label=format!("Penyebut bulan {}",m+1) type="number" min="0" step="any" prop:value=move||d.get() on:input=move|ev|d.set(event_target_value(&ev))/></td>
                    <td>{move||{let r=spm::calculate_month(&indicator(),&json!({"numerator":number(&n.get()),"denominator":number(&d.get())}),&Value::Null,(m+1) as u8);if r.totals.status==spm::Status::Invalid{"Tidak valid".into()}else{percent(r.totals.value)}}}</td></tr>
                }).collect_view()}</tbody>
            </table></div>
            <div id="spm-summary" class="portal-card" aria-live="polite">{move||{let r=calculate();let label=match r.status{spm::Status::Invalid=>"Data tidak valid",spm::Status::Met=>"Memenuhi target",spm::Status::NotMet=>"Belum memenuhi target",_=>"Belum dapat dinilai"};format!("Agregat: {} · {}",percent(r.value),label)}}</div>
        </section>
    }
}

// Encode every byte for a bounded user-initiated synthetic CSV download.
fn data_url(text: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::from("data:text/csv;charset=utf-8,");
    for b in text.bytes() {
        out.push('%');
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 15) as usize] as char);
    }
    out
}

#[component]
pub fn ImportForm() -> impl IntoView {
    let sample = "Indikator\tPembilang\tPenyebut\nContoh A\t8\t10\nContoh B\t0\t5";
    let text = RwSignal::new(sample.to_owned());
    let status = RwSignal::new(String::new());
    let export = RwSignal::new(String::new());
    view! {
        <section id="import-form" class="panel portal workspace-form">
            <h2>"Import Excel — validasi tempelan"</h2><p class="hint">"Gunakan tab-delimited sintetis. Header contoh: Indikator, Pembilang, Penyebut. Tidak ada unggah atau simpan."</p>
            <label for="paste-input">"Tempel tabel Excel"</label>
            <textarea id="paste-input" maxlength="131072" prop:value=move||text.get() on:input=move|ev|{text.set(event_target_value(&ev));status.set(String::new());export.set(String::new());}></textarea>
            <div class="actions"><button id="paste-validate" type="button" on:click=move|_|{
                export.set(String::new());
                let input=text.get_untracked();
                if input.len()>131072{status.set("Tempelan terlalu besar.".into());return;}
                let allowed=["Indikator".to_owned(),"Pembilang".to_owned(),"Penyebut".to_owned()];
                let p=tabular::paste(&input,&allowed);
                if !p.errors.is_empty(){status.set(p.errors.join(" "));return;}
                if p.matched_headers.len()!=allowed.len(){status.set("Header contoh belum lengkap.".into());return;}
                let material=p.rows.iter().filter(|r|workbook::material_row(&json!(r.values),&allowed,&[])).count();
                status.set(format!("{} baris material dari {} baris. Tidak ada data tersimpan.",material,p.rows.len()));
                // Export only the validation summary, not arbitrary pasted content.
                export.set(data_url(&tabular::csv_table(&[json!("Pemeriksaan"),json!("Jumlah")],&[vec![json!("Baris material"),json!(material)],vec![json!("Baris sumber"),json!(p.rows.len())]])));
            }>"Validasi"</button>
            <button class="secondary" type="button" on:click=move|_|{text.set(sample.to_owned());status.set(String::new());export.set(String::new());}>"Reset contoh"</button></div>
            <p id="paste-status" role="status">{move||status.get()}</p>
            <a id="paste-export" hidden=move||export.get().is_empty() href=move||export.get() download="aureka-validasi-sintetis.csv">"Unduh ringkasan CSV"</a>
        </section>
    }
}
