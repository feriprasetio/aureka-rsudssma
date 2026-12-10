//! Local synthetic public portal preview. No network or production data.
use aureka_engine::{
    public_feed::{Domain, public_aggregate, public_inm},
    publication::{IndicatorResult, NATIONAL},
};
use leptos::prelude::*;
use serde_json::{Value, json};

fn sample_feed() -> (Value, Value, Value) {
    let rows:Vec<_>=NATIONAL.iter().map(|(code,title)| json!({
        "profile":{"code":format!("SYNTHETIC-{code}"),"title":title,"indicator_type":"INM","target_value":80,"target_operator":">="},
        "continuous":false,"unit":"%",
        "monthly":[{"month":1,"validatedRecords":1,"mean":null,"rate":85,"numerator":17,"denominator":20,"observations":20}]
    })).collect();
    let inm = serde_json::from_value::<Vec<IndicatorResult>>(json!(rows))
        .ok()
        .and_then(|rows| public_inm(&rows, 2026, 1).ok())
        .unwrap_or(Value::Null);
    let safety = public_aggregate(
        &json!({"period":"2026","payload":{
            "classifications":[{"label":"KTD","count":6},{"label":"KNC","count":10}],
            "actions":[{"label":"Terbuka","count":5},{"label":"Ditutup","count":11}]
        }}),
        Domain::Safety,
    )
    .unwrap_or(Value::Null);
    let risk=public_aggregate(&json!({"period":"Posisi 2026-01-31 / tren 2026","payload":{
        "levels":[{"label":"Rendah","count":10},{"label":"Sedang","count":7}],
        "controls":[{"label":"Terkendali/diterima","count":12},{"label":"Belum terkendali","count":5}]
    }}),Domain::Risk).unwrap_or(Value::Null);
    (inm, safety, risk)
}

fn display(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => "Belum tersedia".to_owned(),
    }
}

fn aggregate_rows(feed: &Value, key: &str) -> Vec<(String, String)> {
    feed["payload"][key]
        .as_array()
        .into_iter()
        .flatten()
        .map(|row| (display(&row["label"]), display(&row["count"])))
        .collect()
}

#[component]
pub fn PublicPreview() -> impl IntoView {
    let tab = RwSignal::new("inm");
    let (inm, safety, risk) = sample_feed();
    let indicators: Vec<_> = inm["payload"]["indicators"]
        .as_array()
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    let classifications = aggregate_rows(&safety, "classifications");
    let actions = aggregate_rows(&safety, "actions");
    let levels = aggregate_rows(&risk, "levels");
    let controls = aggregate_rows(&risk, "controls");
    view! {
        <section id="public-preview" class="panel portal" aria-label="Pratinjau portal publik">
            <h2>"Portal publik — simulasi"</h2>
            <p class="hint">"Seluruh angka di bawah adalah contoh sintetis, bukan capaian RS. Belum terhubung ke sumber resmi."</p>
            <div class="portal-tabs" aria-label="Bagian portal">
                <button id="portal-inm" class="secondary" type="button" aria-pressed=move || (tab.get()=="inm").to_string() on:click=move |_|tab.set("inm")>"INM"</button>
                <button id="portal-kp" class="secondary" type="button" aria-pressed=move || (tab.get()=="kp").to_string() on:click=move |_|tab.set("kp")>"KP"</button>
                <button id="portal-risk" class="secondary" type="button" aria-pressed=move || (tab.get()=="risk").to_string() on:click=move |_|tab.set("risk")>"Manrisk"</button>
                <button id="portal-cert" class="secondary" type="button" aria-pressed=move || (tab.get()=="cert").to_string() on:click=move |_|tab.set("cert")>"Sertifikat"</button>
            </div>
            <div id="portal-inm-panel" hidden=move || tab.get()!="inm">
                <h3>"13 Indikator Nasional Mutu"</h3>
                <p class="hint">"Periode contoh: Januari 2026"</p>
                <div class="portal-grid">
                    {indicators.into_iter().map(|row|view!{
                        <article class="portal-card" data-indicator=display(&row["code"])>
                            <small>{display(&row["code"])}</small>
                            <h4>{display(&row["title"])}</h4>
                            <strong class="portal-value">{format!("{} {}",display(&row["actual"]),display(&row["unit"]))}</strong>
                            <p>{format!("Target {} {}",display(&row["operator"]),display(&row["target"]))}</p>
                            <small>{display(&row["status"])}</small>
                        </article>
                    }).collect_view()}
                </div>
            </div>
            <div id="portal-kp-panel" hidden=move || tab.get()!="kp">
                <h3>"Keselamatan pasien"</h3>
                <AggregateTable title="Klasifikasi insiden" rows=classifications/>
                <AggregateTable title="Status tindak lanjut" rows=actions/>
            </div>
            <div id="portal-risk-panel" hidden=move || tab.get()!="risk">
                <h3>"Manajemen risiko"</h3>
                <AggregateTable title="Distribusi tingkat risiko" rows=levels/>
                <AggregateTable title="Status pengendalian" rows=controls/>
            </div>
            <div id="portal-cert-panel" hidden=move || tab.get()!="cert">
                <h3>"Verifikasi sertifikat"</h3>
                <p role="status">"Register resmi belum terhubung. Verifikasi belum tersedia."</p>
            </div>
        </section>
    }
}

#[component]
fn AggregateTable(title: &'static str, rows: Vec<(String, String)>) -> impl IntoView {
    view! {
        <h4>{title}</h4>
        <table class="portal-table"><thead><tr><th scope="col">"Kategori"</th><th scope="col">"Jumlah contoh"</th></tr></thead>
        <tbody>{rows.into_iter().map(|(label,count)|view!{<tr><th scope="row">{label}</th><td>{count}</td></tr>}).collect_view()}</tbody></table>
    }
}
