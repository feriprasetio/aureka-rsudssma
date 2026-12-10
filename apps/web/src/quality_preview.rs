use aureka_engine::indicator::{
    compare_observation, compare_target, measurement_kind, monthly_coverage,
};
use leptos::prelude::*;
use serde_json::{Value, json};

fn samples() -> Vec<Value> {
    (0..6).map(|i|json!({"continuous":i%2==0,"monthly":(1..=12).filter(|m|(m+i)%4!=0).map(|m|json!({"month":m,"observations":if (m+i)%3==0{0}else{5},"validatedRecords":4,"mean":if i%3==0{None}else{Some(42)},"rate":if i%3==0{None}else{Some(85)}})).collect::<Vec<_>>() })).collect()
}

#[component]
pub fn QualityPreview() -> impl IntoView {
    let month = RwSignal::new(1u8);
    let target = RwSignal::new("80".to_owned());
    let actual = RwSignal::new("85".to_owned());
    let kind = RwSignal::new("ratio".to_owned());
    let operator = RwSignal::new(">=".to_owned());
    let metrics = move || {
        monthly_coverage(&samples(), month.get())
            .map(|c| json!(c))
            .unwrap_or(Value::Null)
    };
    view! {
        <section id="quality-preview" class="panel portal" aria-label="Workspace indikator mutu">
            <h2>"Indikator mutu — workspace simulasi"</h2>
            <p class="hint">"Contoh sintetis. Tidak membaca database atau menyimpan data klinis."</p>
            <label for="quality-month">"Bulan laporan"</label>
            <select id="quality-month" prop:value=move||month.get().to_string() on:change=move|ev|month.set(event_target_value(&ev).parse().unwrap_or(1))>
                {(1..=12).zip(["Januari","Februari","Maret","April","Mei","Juni","Juli","Agustus","September","Oktober","November","Desember"]).map(|(m,label)|view!{<option value=m.to_string()>{label}</option>}).collect_view()}
            </select>
            <div class="portal-grid">
                { [("active","Profil aktif"),("observed","Ada observasi"),("measurable","Dapat diukur"),("withoutObservation","Tanpa observasi"),("withoutMeasure","Tanpa hasil ukur"),("validatedProfileRecords","Rekaman profil tervalidasi")].into_iter().map(|(key,label)|view!{
                    <article class="portal-card"><small>{label}</small><p class="portal-value" data-coverage=key>{move||metrics()[key].as_u64().unwrap_or(0)}</p></article>
                }).collect_view()}
            </div>
            <h3>"Pemeriksaan target indikator"</h3>
            <div class="portal-grid">
                <label>"Metode"<select id="quality-kind" prop:value=move||kind.get() on:change=move|ev|kind.set(event_target_value(&ev))><option value="ratio">"Rasio"</option><option value="minutes">"Durasi"</option><option value="numeric">"Numerik"</option></select></label>
                <label>"Operator"<select id="quality-operator" prop:value=move||operator.get() on:change=move|ev|operator.set(event_target_value(&ev))><option value=">=">"≥"</option><option value="<=">"≤"</option><option value="=">"="</option></select></label>
                <label>"Target"<input id="quality-target" type="text" maxlength="64" prop:value=move||target.get() on:input=move|ev|target.set(event_target_value(&ev))/></label>
                <label>"Capaian"<input id="quality-actual" type="number" prop:value=move||actual.get() on:input=move|ev|actual.set(event_target_value(&ev))/></label>
            </div>
            <p id="quality-result" role="status">{move||{
                let p=json!({"measurement_method":kind.get(),"target_text":target.get(),"target_operator":operator.get()});
                let n=actual.get().parse::<f64>().ok();
                let result=if matches!(measurement_kind(&p),"minutes"|"numeric"){compare_observation(&p,n)}else{compare_target(&p,n,"=")};
                match result{Some(true)=>"Memenuhi target",Some(false)=>"Belum memenuhi target",None=>"Belum dapat dinilai"}
            }}</p>
        </section>
    }
}
