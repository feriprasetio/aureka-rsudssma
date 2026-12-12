//! Public entry: no private records or synthetic metrics.
use aureka_engine::publication::NATIONAL;
use leptos::prelude::*;

const CLUSTERS: [(&str, &[&str]); 5] = [
    ("Semua", &[]),
    ("Pencegahan Infeksi", &["KKT", "KPAPD"]),
    ("Ketepatan Waktu", &["WTSC", "WTRJ", "POE", "KWVD", "PHKL"]),
    ("Kepatuhan Klinis", &["KF", "KCP"]),
    ("Keselamatan dan Kepuasan", &["KIP", "KPRPJ", "KWTK", "IKP"]),
];

fn matches_indicator(code: &str, title: &str, query: &str, cluster: usize) -> bool {
    let query = query.trim().to_lowercase();
    (CLUSTERS[cluster].1.is_empty() || CLUSTERS[cluster].1.contains(&code))
        && (code.to_lowercase().contains(&query) || title.to_lowercase().contains(&query))
}

#[component]
pub fn PublicLanding(signed_in: bool) -> impl IntoView {
    let tab = RwSignal::new("inm");
    let query = RwSignal::new(String::new());
    let cluster = RwSignal::new(0usize);
    let selected = RwSignal::new(None::<&'static str>);
    let public_navigation = NodeRef::<leptos::html::Nav>::new();
    view! {
        <section id="public-landing" class="public-entry" aria-label="Beranda publik AUREKA">
            <div class="entry-hero">
                <p class="eyebrow">"RSUD Sultan Syarif Mohamad Alkadrie · Kota Pontianak"</p>
                <h1>"Mutu pelayanan. Keselamatan pasien."</h1>
                <p>"Informasi resmi kinerja mutu rumah sakit."</p>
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
            <nav node_ref=public_navigation class="portal-tabs entry-tabs" aria-label="Informasi publik" tabindex="-1">
                {[
                    ("inm", "Indikator Nasional Mutu"),
                    ("kp", "Keselamatan Pasien"),
                    ("risk", "Manajemen Risiko"),
                    ("cert", "Verifikasi Sertifikat"),
                ].into_iter().map(|(id, label)| view! {
                    <button type="button" class="secondary" aria-pressed=move || (tab.get() == id).to_string() on:click=move |_| tab.set(id)>{label}</button>
                }).collect_view()}
            </nav>
            {move || match tab.get() {
                "kp" => view! {
                    <section id="public-safety" class="entry-public-section" aria-labelledby="public-safety-title">
                        <h2 id="public-safety-title">"Insiden Keselamatan Pasien berdasarkan Jenis Insiden"</h2>
                        <p class="hint">"Jumlah laporan dipengaruhi budaya pelaporan dan kelengkapan pencatatan; bukan ukuran tunggal mutu keselamatan."</p>
                        <div class="entry-unavailable" role="status">
                            <strong>"Data belum tersedia untuk publik"</strong>
                            <p>"Grafik ditampilkan setelah agregat jenis insiden dan periode publikasi disetujui. Data yang belum tersedia bukan berarti nol."</p>
                        </div>
                    </section>
                }.into_any(),
                "risk" => view! {
                    <section id="public-risk" class="entry-public-section" aria-labelledby="public-risk-title">
                        <h2 id="public-risk-title">"Peta Risiko Rumah Sakit"</h2>
                        <p class="hint">"Pemetaan berdasarkan kemungkinan dan dampak."</p>
                        <div class="entry-unavailable" role="status">
                            <strong>"Data belum tersedia untuk publik"</strong>
                            <p>"Peta risiko ditampilkan setelah matriks resmi, dasar penilaian dan agregat publikasi disetujui. Tidak ada nilai risiko yang dapat disimpulkan saat ini."</p>
                        </div>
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
                        <p id="public-inm-count" role="status">{move || format!("{} dari 13 indikator", NATIONAL.iter().filter(|(code, title)| matches_indicator(code, title, &query.get(), cluster.get())).count())}</p>
                        </div>
                        <div class="entry-indicators">
                            {NATIONAL.into_iter().map(|(code, title)| view! {
                                <article class="entry-indicator" hidden=move || !matches_indicator(code, title, &query.get(), cluster.get())>
                                    <small>{code}</small><h3>{title}</h3><p>"Belum tersedia"</p>
                                    <button type="button" class="secondary" aria-expanded=move || (selected.get() == Some(code)).to_string()
                                        on:click=move |_| selected.set(if selected.get_untracked() == Some(code) { None } else { Some(code) })>"Lihat rincian"</button>
                                    {move || (selected.get() == Some(code)).then(|| view! {
                                        <div class="entry-detail"><p>"Capaian, target, periode dan tren resmi belum tersedia."</p><p>"Belum tersedia bukan berarti capaian nol."</p></div>
                                    })}
                                </article>
                            }).collect_view()}
                        </div>
                        {move || (!NATIONAL.iter().any(|(code, title)| matches_indicator(code, title, &query.get(), cluster.get()))).then(|| view! { <p>"Tidak ada indikator sesuai pencarian."</p> })}
                    </section>
                }.into_any(),
            }}
            <footer class="entry-footer"><strong>"AUREKA"</strong><p>"RSUD Sultan Syarif Mohamad Alkadrie Kota Pontianak"</p></footer>
        </section>
    }
}
