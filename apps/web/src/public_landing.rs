//! Public entry: no private records or synthetic metrics.
use aureka_engine::publication::NATIONAL;
use leptos::prelude::*;

#[component]
pub fn PublicLanding(signed_in: bool) -> impl IntoView {
    let tab = RwSignal::new("inm");
    view! {
        <section id="public-landing" class="public-entry" aria-label="Beranda publik AUREKA">
            <div class="entry-hero">
                <p class="eyebrow">"RSUD Sultan Syarif Mohamad Alkadrie · Kota Pontianak"</p>
                <h1>"Hospital Quality Intelligence"</h1>
                <p>"Informasi mutu, keselamatan pasien, dan manajemen risiko rumah sakit dalam satu portal."</p>
                <div class="entry-actions">
                    <a class="entry-primary" href=if signed_in { "#/dashboard" } else { "#native-session" }>{if signed_in { "Buka workspace" } else { "Masuk ke AUREKA" }}</a>
                    <button class="secondary" type="button" on:click=move |_| tab.set("cert")>"Verifikasi Sertifikat"</button>
                </div>
            </div>
            <nav class="portal-tabs entry-tabs" aria-label="Informasi publik">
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
                "kp" => view! { <section class="entry-public-section"><h2>"Keselamatan Pasien"</h2><p role="status">"Agregat resmi insiden dan tindak lanjut belum tersedia untuk publik."</p></section> }.into_any(),
                "risk" => view! { <section class="entry-public-section"><h2>"Manajemen Risiko"</h2><p role="status">"Agregat risiko dan pengendalian yang disetujui belum tersedia untuk publik."</p></section> }.into_any(),
                "cert" => view! { <section class="entry-public-section"><h2>"Verifikasi Sertifikat"</h2><p role="status">"Layanan register sertifikat resmi belum terhubung. Hubungi penerbit sertifikat untuk verifikasi."</p></section> }.into_any(),
                _ => view! {
                    <section class="entry-public-section">
                        <h2>"13 Indikator Nasional Mutu"</h2>
                        <p class="hint">"Capaian resmi belum tersedia. Tidak tersedia bukan berarti nol."</p>
                        <div class="entry-indicators">
                            {NATIONAL.into_iter().enumerate().map(|(i, (_, title))| view! {
                                <article class="entry-indicator"><small>{format!("{:02}", i + 1)}</small><h3>{title}</h3><p>"Belum tersedia"</p></article>
                            }).collect_view()}
                        </div>
                    </section>
                }.into_any(),
            }}
        </section>
    }
}
