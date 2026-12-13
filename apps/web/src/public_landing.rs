//! Public entry: no private records or synthetic metrics.
use aureka_engine::{
    catalog_rules::{calculate_risk_score, risk_level},
    public_feed::{INCIDENT_TYPES, incident_chart_counts, risk_chart_counts},
    publication::NATIONAL,
};
use leptos::prelude::*;
use serde_json::Value;

const CLUSTERS: [(&str, &[&str]); 5] = [
    ("Semua", &[]),
    ("Pencegahan Infeksi", &["KKT", "KPAPD"]),
    ("Ketepatan Waktu", &["WTSC", "WTRJ", "POE", "KWVD", "PHKL"]),
    ("Kepatuhan Klinis", &["KF", "KCP"]),
    ("Keselamatan dan Kepuasan", &["KIP", "KPRPJ", "KWTK", "IKP"]),
];

fn matches_indicator(code: &str, title: &str, query: &str, cluster: usize) -> bool {
    (CLUSTERS[cluster].1.is_empty() || CLUSTERS[cluster].1.contains(&code))
        && (query.is_empty()
            || code.to_lowercase().contains(query)
            || title.to_lowercase().contains(query))
}

#[component]
pub fn PublicLanding(signed_in: bool) -> impl IntoView {
    let tab = RwSignal::new("inm");
    let query = RwSignal::new(String::new());
    let cluster = RwSignal::new(0usize);
    let matches = Memo::new(move |_| {
        let normalized = query.with(|text| text.trim().to_lowercase());
        let group = cluster.get();
        NATIONAL.map(|(code, title)| matches_indicator(code, title, &normalized, group))
    });
    let match_count = Memo::new(move |_| matches.with(|rows| rows.iter().filter(|&&v| v).count()));
    let selected = RwSignal::new(None::<&'static str>);
    let public_navigation = NodeRef::<leptos::html::Nav>::new();
    // This public-only artifact is empty until the approved export is supplied.
    // No staff credentials, raw module rows, or client-side database queries.
    let artifact = include_str!(concat!(env!("OUT_DIR"), "/public-charts.json"));
    let snapshot: Value =
        serde_json::from_str(artifact).expect("public chart artifact validated at build time");
    let safety = incident_chart_counts(&snapshot["safety"]);
    let risk = risk_chart_counts(&snapshot["risk"]);
    let risk_basis = snapshot["risk"]["basis"].as_str() == Some("residual");
    let safety_period = snapshot["safety"]["period"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    let risk_as_of = snapshot["risk"]["as_of"].as_str().unwrap_or("").to_owned();
    view! {
        <section id="public-landing" class="public-entry" aria-label="Beranda publik AUREKA">
            <div class="entry-hero">
                <div class="entry-hero-copy">
                <p class="entry-kicker">"Portal informasi mutu rumah sakit"</p>
                <p class="eyebrow">"RSUD Sultan Syarif Mohamad Alkadrie · Kota Pontianak"</p>
                <h1>"Mutu pelayanan. Keselamatan pasien."</h1>
                <p>"Informasi resmi kinerja mutu rumah sakit dalam satu akses yang mudah dipahami."</p>
                <div class="entry-actions">
                    <button id="entry-explore" type="button" on:click=move |_| {
                        if let Some(nav) = public_navigation.get_untracked() {
                            nav.scroll_into_view();
                            let _ = nav.focus();
                        }
                    }>"Jelajahi informasi mutu"</button>
                    {signed_in.then(|| view! { <a class="workspace-shortcut" href="#/dashboard">"Buka workspace"</a> })}
                </div>
                </div>
                <aside class="entry-hero-index" aria-label="Cakupan informasi publik">
                    <p class="entry-index-label">"Cakupan informasi"</p>
                    <dl>
                        <div><dt>"Indikator nasional mutu"</dt><dd>"13"</dd></div>
                        <div><dt>"Jenis insiden"</dt><dd>"5"</dd></div>
                        <div><dt>"Matriks risiko"</dt><dd>"5 × 5"</dd></div>
                    </dl>
                    <p class="entry-index-note">"Cakupan katalog, bukan angka capaian pelayanan."</p>
                </aside>
            </div>
            <nav node_ref=public_navigation class="portal-tabs entry-tabs" aria-label="Informasi publik" tabindex="-1">
                {[
                    ("inm", "Indikator Nasional Mutu", "01", "Katalog 13 indikator"),
                    ("kp", "Keselamatan Pasien", "02", "Grafik jenis insiden"),
                    ("risk", "Manajemen Risiko", "03", "Peta risiko 5 × 5"),
                    ("cert", "Verifikasi Sertifikat", "04", "Register sertifikat"),
                ].into_iter().map(|(id, label, number, description)| view! {
                    <button type="button" class="secondary" aria-label=label aria-pressed=move || (tab.get() == id).to_string() on:click=move |_| tab.set(id)>
                        <span class="entry-tab-number" aria-hidden="true">{number}</span>
                        <span class="entry-tab-copy"><strong>{label}</strong><small>{description}</small></span>
                        <span class="entry-tab-arrow" aria-hidden="true">"↗"</span>
                    </button>
                }).collect_view()}
            </nav>
            {move || match tab.get() {
                "kp" => view! {
                    <section id="public-safety" class="entry-public-section" aria-labelledby="public-safety-title">
                        <h2 id="public-safety-title">"Insiden Keselamatan Pasien berdasarkan Jenis Insiden"</h2>
                        <p class="hint">"Jumlah laporan dipengaruhi budaya pelaporan dan kelengkapan pencatatan; bukan ukuran tunggal mutu keselamatan."</p>
                        <IncidentTypeChart counts=safety period=safety_period.clone()/>
                    </section>
                }.into_any(),
                "risk" => view! {
                    <section id="public-risk" class="entry-public-section" aria-labelledby="public-risk-title">
                        <h2 id="public-risk-title">"Peta Risiko Rumah Sakit"</h2>
                        <p class="hint">"Pemetaan berdasarkan kemungkinan dan dampak."</p>
                        <RiskHeatmap counts=risk residual=risk_basis as_of=risk_as_of.clone()/>
                    </section>
                }.into_any(),
                "cert" => view! { <section class="entry-public-section"><h2>"Verifikasi Sertifikat"</h2><p role="status">"Layanan register sertifikat resmi belum terhubung. Hubungi penerbit sertifikat untuk verifikasi."</p></section> }.into_any(),
                _ => view! {
                    <section class="entry-public-section">
                        <header class="entry-section-heading">
                            <h2>"13 Indikator Nasional Mutu"</h2>
                            <p class="hint">"Capaian resmi belum tersedia. Tidak tersedia bukan berarti nol."</p>
                        </header>
                        <div class="entry-filter">
                        <label class="entry-search">"Cari indikator"
                            <input id="public-inm-search" type="search" autocomplete="off" placeholder="Nama atau kode indikator"
                                prop:value=move || query.get()
                                on:input=move |ev| { query.set(event_target_value(&ev)); selected.set(None); }/>
                        </label>
                        <div class="entry-clusters" role="group" aria-label="Kelompok indikator mutu">
                            {CLUSTERS.into_iter().enumerate().map(|(i, (label, _))| view! {
                                <button type="button" class="secondary" aria-pressed=move || (cluster.get() == i).to_string()
                                    on:click=move |_| { cluster.set(i); selected.set(None); }>{label}</button>
                            }).collect_view()}
                        </div>
                        <p id="public-inm-count" role="status">{move || format!("{} dari 13 indikator", match_count.get())}</p>
                        </div>
                        <div class="entry-indicators">
                            {NATIONAL.into_iter().enumerate().map(|(index, (code, title))| view! {
                                <article class="entry-indicator" hidden=move || !matches.with(|rows| rows[index])>
                                    <div class="entry-indicator-main"><small>{code}</small><h3>{title}</h3></div>
                                    <div class="entry-indicator-value"><strong aria-hidden="true">"—"</strong><p>"Belum tersedia"</p></div>
                                    <button type="button" class="secondary" aria-expanded=move || (selected.get() == Some(code)).to_string()
                                        on:click=move |_| selected.set(if selected.get_untracked() == Some(code) { None } else { Some(code) })>"Lihat rincian"</button>
                                    {move || (selected.get() == Some(code)).then(|| view! {
                                        <div class="entry-detail"><p>"Capaian, target, periode dan tren resmi belum tersedia."</p><p>"Belum tersedia bukan berarti capaian nol."</p></div>
                                    })}
                                </article>
                            }).collect_view()}
                        </div>
                        {move || (match_count.get() == 0).then(|| view! { <p>"Tidak ada indikator sesuai pencarian."</p> })}
                    </section>
                }.into_any(),
            }}
            <footer class="entry-footer"><div><strong>"AUREKA"</strong><p>"Hospital Quality Intelligence"</p></div><p>"RSUD Sultan Syarif Mohamad Alkadrie · Kota Pontianak"</p></footer>
        </section>
    }
}

#[component]
fn IncidentTypeChart(counts: Option<[u64; 5]>, period: String) -> impl IntoView {
    let max = counts.and_then(|v| v.into_iter().max()).unwrap_or(1).max(1);
    view! {
        <figure class="entry-chart" id="public-incident-chart" data-state=if counts.is_some() { "published" } else { "unavailable" }>
            <figcaption>"Jumlah insiden menurut jenis"</figcaption>
            {counts.is_some().then(|| view! { <p class="hint">{format!("Periode: {period}")}</p> })}
            <div class="incident-rows" role="list" aria-label="Jumlah insiden per jenis">
                {INCIDENT_TYPES.into_iter().enumerate().map(|(index, label)| {
                    let count = counts.map(|v| v[index]);
                    let width = count.map_or(0.0, |n| n as f64 / max as f64 * 100.0);
                    view! {
                        <div class="incident-row" role="listitem">
                            <span>{label}</span>
                            <span class="incident-track" aria-hidden="true">
                                {count.map(|_| view! { <span class="incident-bar" style=format!("width:{width:.3}%")/> })}
                            </span>
                            <span class="incident-count">{count.map_or_else(|| "—".to_owned(), |n| n.to_string())}</span>
                        </div>
                    }
                }).collect_view()}
            </div>
            <p class="hint">"Sumber: Register Insiden Keselamatan Pasien (agregat publikasi)."</p>
            {counts.is_none().then(|| view! { <p role="status" class="entry-chart-status">"Belum tersedia untuk publik. Tanda — berarti belum ada angka yang dapat ditampilkan, bukan nol."</p> })}
        </figure>
    }
}

#[component]
fn RiskHeatmap(counts: Option<[[u64; 5]; 5]>, residual: bool, as_of: String) -> impl IntoView {
    view! {
        <figure id="public-risk-heatmap" class="entry-chart" data-state=if counts.is_some() { "published" } else { "unavailable" }>
            <figcaption>{if counts.is_some() { if residual { "Risiko residual" } else { "Risiko inheren" } } else { "Template matriks 5 × 5 — bukan posisi risiko aktual" }}</figcaption>
            {counts.is_some().then(|| view! { <p class="hint">{format!("Posisi: {as_of} · Matriks AUREKA v1")}</p> })}
            <table class="public-risk-table" aria-label="Peta risiko berdasarkan kemungkinan dan dampak">
                <thead><tr><th scope="col">"Kemungkinan ↓ / Dampak →"</th>
                    {(1..=5).map(|i| view! { <th scope="col">{i}</th> }).collect_view()}
                </tr></thead>
                <tbody>
                    {(1_i32..=5).rev().map(|l| view! {
                        <tr><th scope="row">{l}</th>
                            {(1_i32..=5).map(|i| {
                                let score = calculate_risk_score(l, i).expect("fixed matrix coordinate");
                                let level = risk_level(score);
                                let count = counts.map(|v| v[(l - 1) as usize][(i - 1) as usize]);
                                let zone = match level {
                                    "Sangat Rendah" => "very-low",
                                    "Rendah" => "low",
                                    "Sedang" => "moderate",
                                    "Tinggi" => "high",
                                    _ => "very-high",
                                };
                                view! {
                                    <td data-zone=zone title=format!("Kemungkinan {l}, dampak {i}: {level}")>
                                        <span class="risk-cell-count">{count.map_or_else(|| "—".to_owned(), |n| n.to_string())}</span>
                                        <span class="risk-cell-zone">{level}</span>
                                    </td>
                                }
                            }).collect_view()}
                        </tr>
                    }).collect_view()}
                </tbody>
            </table>
            <p class="hint">"Sumber: matriks pada engine Risk Register AUREKA. Warna merupakan ilustrasi zona template, bukan jumlah atau status pengendalian."</p>
            {counts.is_none().then(|| view! { <p role="status" class="entry-chart-status">"Belum tersedia untuk publik. Tanda — bukan nol. Matriks dan basis penilaian harus disahkan sebelum angka dipublikasikan."</p> })}
        </figure>
    }
}
