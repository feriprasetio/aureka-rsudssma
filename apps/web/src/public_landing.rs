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

// Public guidance is deterministic and does not submit visitor input to a server.
const TOPICS: [(&str, &str, &str, &str); 6] = [
    (
        "inm",
        "Jelajahi indikator",
        "inm indikator mutu kkt kcp kepatuhan target capaian",
        "Katalog 13 indikator nasional tersedia. Capaian, target dan tren hanya ditampilkan jika data resmi telah disetujui.",
    ),
    (
        "kp",
        "Pelajari keselamatan",
        "ikp insiden keselamatan pasien rca akar penyebab",
        "Keselamatan pasien mencakup pencegahan insiden. RCA menelaah akar penyebab insiden; jumlah laporan bukan ukuran tunggal keselamatan.",
    ),
    (
        "risk",
        "Pahami risiko",
        "risiko risk fmea kegagalan mitigasi matriks",
        "FMEA menilai potensi kegagalan secara proaktif. Peta risiko menggunakan kemungkinan dan dampak, bukan sekadar jumlah risiko.",
    ),
    (
        "cert",
        "Periksa sertifikat",
        "sertifikat certificate verifikasi pelatihan",
        "Verifikasi memerlukan register resmi penerbit. Jangan anggap sertifikat valid jika layanan belum terhubung.",
    ),
    (
        "",
        "Akses petugas",
        "login masuk daftar registrasi akun petugas superadmin",
        "Gunakan tombol akses akun di bagian atas. Hak akses ditetapkan oleh administrator sesuai kewenangan; panduan ini tidak memberikan akses.",
    ),
    (
        "",
        "Kenali AUREKA",
        "aureka nara tentang platform aplikasi rumah sakit",
        "AUREKA adalah platform intelijen mutu rumah sakit. NARA membantu menemukan informasi publik dengan katalog lokal, bukan AI generatif.",
    ),
];

fn public_intent(query: &str) -> Option<usize> {
    let normalized = query.to_lowercase();
    let mut best = None;
    let mut best_score = 0;
    for (index, (_, _, aliases, _)) in TOPICS.iter().enumerate() {
        let score = normalized
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| {
                !word.is_empty() && aliases.split_whitespace().any(|alias| alias == *word)
            })
            .count();
        if score > best_score {
            best = Some(index);
            best_score = score;
        }
    }
    best
}

#[component]
pub fn PublicLanding(signed_in: bool) -> impl IntoView {
    let tab = RwSignal::new("inm");
    let activity = RwSignal::new(crate::nara_mascot::NaraActivity::Ready);
    provide_context(activity);
    let intent = RwSignal::new(None::<usize>);
    let asked = RwSignal::new(false);
    let question = RwSignal::new(String::new());
    Effect::new(move |_| {
        if tab.get() != "inm" {
            activity.set(crate::nara_mascot::NaraActivity::Reading);
        }
    });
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
        <section id="public-landing" class="public-entry" data-landing-design="v5" aria-label="Beranda publik AUREKA">
            <div class="entry-hero">
                <div class="entry-hero-copy">
                    <crate::branding::BrandLogo variant="full"/>
                    <p class="eyebrow">"RSUD Sultan Syarif Mohamad Alkadrie · Kota Pontianak"</p>
                    <h1>"Data yang bermakna. "<span>"Pelayanan yang lebih baik."</span></h1>
                    <p>"Jelajahi mutu pelayanan, keselamatan pasien, dan manajemen risiko melalui informasi resmi rumah sakit."</p>
                    <div class="entry-actions">
                        <button id="entry-explore" type="button" on:click=move |_| {
                            if let Some(nav) = public_navigation.get_untracked() {
                                nav.scroll_into_view();
                                let _ = nav.focus();
                            }
                        }>"Jelajahi informasi mutu"<span aria-hidden="true">"↓"</span></button>
                        {signed_in.then(|| view! { <a class="workspace-shortcut" href="#/dashboard">"Buka workspace"</a> })}
                    </div>
                    <p class="living-trust">"Informasi publik terverifikasi saat tersedia · Tanpa data pribadi pasien"</p>
                </div>
                <div class="living-stage">
                    <p class="living-kicker">"LIVING INTELLIGENCE · NARA TENGKAWANG"</p>
                    <crate::nara_mascot::Mascot/>
                </div>
            </div>
            <section class="living-concierge" aria-labelledby="living-concierge-title">
                <div class="living-intro">
                    <p class="living-kicker">"PANDUAN CERDAS LOKAL"</p>
                    <h2 id="living-concierge-title">"Apa yang ingin Anda ketahui?"</h2>
                    <p>"Temukan topik dengan NARA. Pencarian dan jawaban berbasis katalog lokal; tanpa mengirim pertanyaan ke layanan AI."</p>
                </div>
                <div class="living-guide">
                    <form class="living-search" on:submit=move |event| {
                        event.prevent_default();
                        let result = question.with_untracked(|value| public_intent(value));
                        intent.set(result);
                        asked.set(true);
                        activity.set(crate::nara_mascot::NaraActivity::Reading);
                    }>
                        <label for="living-question">"Cari topik atau istilah mutu"</label>
                        <div class="living-search-row">
                            <input id="living-question" type="search" maxlength="160" autocomplete="off"
                                placeholder="Contoh: FMEA, INM, akun"
                                prop:value=move || question.get()
                                on:input=move |event| {
                                    let value = event_target_value(&event);
                                    activity.set(if value.trim().is_empty() {
                                        crate::nara_mascot::NaraActivity::Ready
                                    } else {
                                        crate::nara_mascot::NaraActivity::Drafting
                                    });
                                    question.set(value);
                                }/>
                            <button type="submit">"Cari"</button>
                        </div>
                    </form>
                    <div class="living-topics" role="group" aria-label="Topik panduan NARA">
                        {TOPICS.into_iter().enumerate().map(|(index, (_, label, _, _))| view! {
                            <button type="button" class="secondary"
                                aria-pressed=move || (intent.get() == Some(index)).to_string()
                                on:click=move |_| {
                                    intent.set(Some(index));
                                    asked.set(true);
                                    activity.set(crate::nara_mascot::NaraActivity::Reading);
                                }>{label}</button>
                        }).collect_view()}
                    </div>
                    <div class="living-response" aria-live="polite">
                        <p>{move || match intent.get() {
                            Some(index) => TOPICS[index].3,
                            None if asked.get() => "Topik belum ditemukan. Coba INM, IKP, FMEA, sertifikat, atau akun.",
                            None => "Pilih topik atau ketik kata kunci untuk memulai.",
                        }}</p>
                        {move || intent.get().filter(|index| !TOPICS[*index].0.is_empty()).map(|index| view! {
                            <button type="button" class="secondary living-open-topic" on:click=move |_| {
                                tab.set(TOPICS[index].0);
                                if let Some(nav) = public_navigation.get_untracked() {
                                    nav.scroll_into_view();
                                    let _ = nav.focus();
                                }
                            }>"Buka informasi terkait →"</button>
                        })}
                    </div>
                </div>
            </section>
            <section class="living-public-heading" aria-label="Informasi resmi">
                <p class="living-kicker">"TRANSPARANSI PELAYANAN"</p>
                <h2>"Informasi mutu rumah sakit"</h2>
                <p>"Pilih kategori untuk melihat katalog dan publikasi yang tersedia."</p>
            </section>
            <nav node_ref=public_navigation class="portal-tabs entry-tabs" aria-label="Informasi publik" tabindex="-1">
                {[
                    ("inm", "Indikator Nasional Mutu"),
                    ("kp", "Keselamatan Pasien"),
                    ("risk", "Manajemen Risiko"),
                    ("cert", "Verifikasi Sertifikat"),
                ].into_iter().map(|(id, label)| view! {
                    <button type="button" class="secondary" aria-pressed=move || (tab.get() == id).to_string() on:click=move |_| {
                        tab.set(id);
                        activity.set(crate::nara_mascot::NaraActivity::Reading);
                    }>{label}</button>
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
                                    <div class="entry-indicator-value"><p>"Belum tersedia"</p></div>
                                    <button type="button" class="secondary" aria-label="Lihat rincian" aria-expanded=move || (selected.get() == Some(code)).to_string()
                                        on:click=move |_| selected.set(if selected.get_untracked() == Some(code) { None } else { Some(code) })>"Lihat rincian"<span aria-hidden="true">"↗"</span></button>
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
            <footer class="entry-footer">
                <div><strong>"AUREKA"</strong><p>"Hospital Quality Intelligence"</p></div>
                <div><p>"RSUD Sultan Syarif Mohamad Alkadrie · Kota Pontianak"</p><p>"Panduan lokal · Publikasi data resmi · Akses petugas terpisah"</p></div>
            </footer>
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
