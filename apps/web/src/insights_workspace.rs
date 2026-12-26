//! Synthetic portfolio visualization migrated from the legacy infographics workspace.
use leptos::prelude::*;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];
const DOMAINS: [(&str, &str); 4] = [
    ("quality", "Indikator mutu"),
    ("safety", "Keselamatan pasien"),
    ("risk", "Manajemen risiko"),
    ("clinical", "Audit klinis"),
];
fn series(year: &str, unit: &str, domain: &str) -> [Option<u32>; 12] {
    let base = match domain {
        "safety" => 2,
        "risk" => 4,
        "clinical" => 6,
        _ => 12,
    };
    let scale = if unit == "a" {
        1
    } else if unit == "b" {
        2
    } else {
        3
    };
    std::array::from_fn(|i| {
        if (year == "2026" && i >= 11) || i == 5 {
            None
        } else {
            Some((base + (i as u32 * 3) % 7) * scale)
        }
    })
}
fn nice_axis_max(raw: f64) -> f64 {
    if !raw.is_finite() || raw <= 0.0 {
        return 1.0;
    }
    let rough = raw / 4.0;
    let exp = 10f64.powf(rough.log10().floor());
    let step = [1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0]
        .into_iter()
        .map(|m| m * exp)
        .find(|v| *v >= rough)
        .unwrap_or(10.0 * exp);
    (raw / step).ceil() * step
}
#[component]
pub fn InsightsWorkspace(#[prop(default = false)] production: bool) -> impl IntoView {
    if production {
        return view! {
            <section class="card aureka-empty-module" id="hospital-insights">
                <div class="aureka-empty-module-head">
                    <h2>"Laporan & Analitik Kinerja Unit"</h2>
                    <span class="chip info">"Dalam persiapan integrasi"</span>
                </div>
                <p>"Belum ada data tercatat untuk periode ini. Modul sedang disiapkan untuk sinkronisasi data."</p>
            </section>
        }
        .into_any();
    }
    let year = RwSignal::new("2026".to_owned());
    let unit = RwSignal::new("all".to_owned());
    let domain = RwSignal::new("quality".to_owned());
    let chart = RwSignal::new("line".to_owned());
    let data = move || series(&year.get(), &unit.get(), &domain.get());
    view! {
        <section id="hospital-insights" class="panel portal workspace-form">
            <h2>"Analitik Rumah Sakit · Infografis"</h2>
            <p class="hint">"Data contoh · Unit A dan B."</p>
            <div class="portal-grid">
                <label>"Tahun contoh"<select prop:value=move||year.get() on:change=move|ev|year.set(event_target_value(&ev))><option value="2026">"2026"</option><option value="2027">"2027"</option></select></label>
                <label>"Cakupan contoh"<select prop:value=move||unit.get() on:change=move|ev|unit.set(event_target_value(&ev))><option value="all">"Seluruh unit contoh"</option><option value="a">"Unit A"</option><option value="b">"Unit B"</option></select></label>
                <label>"Domain"<select prop:value=move||domain.get() on:change=move|ev|domain.set(event_target_value(&ev))>{DOMAINS.into_iter().map(|(id,label)|view!{<option value=id>{label}</option>}).collect_view()}</select></label>
                <label>"Visualisasi"<select prop:value=move||chart.get() on:change=move|ev|chart.set(event_target_value(&ev))><option value="line">"Tren garis"</option><option value="column">"Kolom"</option><option value="bar">"Batang"</option><option value="donut">"Distribusi"</option></select></label>
            </div>
            <div class="portal-grid">
                {move||{let values=data();let total=values.iter().flatten().sum::<u32>();let count=values.iter().flatten().count();view!{
                    <article class="portal-card"><h3>"Total volume contoh"</h3><strong class="portal-value">{total}</strong></article>
                    <article class="portal-card"><h3>"Bulan tersedia"</h3><strong class="portal-value">{format!("{count}/12")}</strong></article>
                    <article class="portal-card"><h3>"Bulan belum tersedia"</h3><strong class="portal-value">{12-count}</strong></article>
                }}}
            </div>
            {move||{
                let values=data();let max=nice_axis_max(values.iter().flatten().copied().max().unwrap_or(0)as f64).max(1.0);
                let total=values.iter().flatten().sum::<u32>()as f64;
                match chart.get().as_str(){
                    "line"=>{
                        let xy=|i:usize,v:u32|(36.0+i as f64*54.0,218.0-v as f64/max*180.0);
                        let segments=values.windows(2).enumerate().filter_map(|(i,w)|Some((xy(i,w[0]?),xy(i+1,w[1]?)))).collect::<Vec<_>>();
                        view!{<svg class="insights-svg" viewBox="0 0 670 250" role="img" aria-label="Tren volume bulanan (contoh)">
                            <line x1="36" y1="218" x2="630" y2="218" stroke="currentColor"/>
                            {segments.into_iter().map(|((x1,y1),(x2,y2))|view!{<line x1=x1.to_string() y1=y1.to_string() x2=x2.to_string() y2=y2.to_string() stroke="var(--brand)" stroke-width="3"/>}).collect_view()}
                            {values.into_iter().enumerate().filter_map(|(i,v)|v.map(|v|(i,v))).map(|(i,v)|{let (x,y)=xy(i,v);view!{<circle cx=x.to_string() cy=y.to_string() r="4" fill="var(--brand)"><title>{format!("{}: {}",MONTHS[i],v)}</title></circle>}}).collect_view()}
                            {MONTHS.into_iter().enumerate().map(|(i,m)|view!{<text x=(36+i*54).to_string() y="239" text-anchor="middle" fill="currentColor" font-size="11">{m}</text>}).collect_view()}
                        </svg>}.into_any()
                    },
                    "column"=>view!{<div role="img" class="insights-columns" aria-label="Kolom volume bulanan">{values.into_iter().enumerate().map(|(i,v)|view!{<div class="insights-column"><span>{v.map(|n|n.to_string()).unwrap_or("—".into())}</span><div class="insights-column-track"><div style=format!("height:{}%",v.map(|n|n as f64/max*100.0).unwrap_or(0.0))></div></div><small>{MONTHS[i]}</small></div>}).collect_view()}</div>}.into_any(),
                    mode=>{
                        let distribution=mode=="donut";
                        view!{<div class="insights-bars" role="img" aria-label="Volume bulanan, dengan rincian pada tabel">{values.into_iter().enumerate().map(|(i,v)|{let width=v.map(|n|n as f64/if distribution{total.max(1.0)}else{max}*100.0).unwrap_or(0.0);view!{<div class="insights-bar"><span>{MONTHS[i]}</span><div class="insights-track"><div style=format!("width:{width}%")></div></div><span>{v.map(|n|if distribution{format!("{:.1}%",n as f64/total.max(1.0)*100.0)}else{n.to_string()}).unwrap_or("—".into())}</span></div>}}).collect_view()}</div>}.into_any()
                    }
                }
            }}
            <div class="table-scroll"><table class="portal-table"><thead><tr><th>"Bulan"</th><th>"Volume contoh"</th></tr></thead><tbody>
                {move||data().into_iter().enumerate().map(|(i,v)|view!{<tr><th scope="row">{MONTHS[i]}</th><td>{v.map(|n|n.to_string()).unwrap_or_else(||"Belum tersedia".into())}</td></tr>}).collect_view()}
            </tbody></table></div>
            <a class="workspace-shortcut" href="#/nara-ai">"Buka NARA · Artefak"</a>
        </section>
    }.into_any()
}
