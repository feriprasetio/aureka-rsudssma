//! Static public entry. Navigation never fetches clinical data or establishes a session.
use aureka_engine::publication::{NATIONAL, NATIONAL_GROUPS, national_catalog};
use leptos::prelude::*;

const SECTIONS: [(&str, &str, &str, &str); 4] = [
    (
        "landing-mutu",
        "Indikator Mutu",
        "Telusuri indikator nasional mutu rumah sakit berdasarkan nama atau kode.",
        "#/indikator-mutu",
    ),
    (
        "landing-keselamatan",
        "Keselamatan Pasien",
        "Buka bagian keselamatan pasien dan pelaporan insiden.",
        "#/keselamatan-pasien/incidents",
    ),
    (
        "landing-risiko",
        "Manajemen Risiko",
        "Buka bagian manajemen risiko rumah sakit.",
        "#/manajemen-risiko/register",
    ),
    (
        "landing-verifikasi",
        "Verifikasi",
        "Verifikasi sertifikat daring belum tersedia. Hubungi unit penerbit untuk memeriksa keabsahan sertifikat.",
        "",
    ),
];

pub fn is_landing_section(hash: &str) -> bool {
    hash.strip_prefix('#')
        .is_some_and(|id| SECTIONS.iter().any(|(section, ..)| *section == id))
}

#[component]
pub fn PublicNavigation(route: RwSignal<String>) -> impl IntoView {
    view! {
        <nav class="public-header-nav" aria-label="Navigasi publik">
            <a class="public-nav-home" href="#landing" aria-current=move || (route.get() == "#landing").then_some("location")>"Beranda"</a>
            {SECTIONS.into_iter().map(|(id, label, _, _)| view! {
                <a href=format!("#{id}") aria-label=label aria-current=move || (route.get().strip_prefix('#') == Some(id)).then_some("location")>
                    <span class="public-nav-full">{label}</span>
                    <span class="public-nav-short" aria-hidden="true">{match id {
                        "landing-mutu" => "Mutu",
                        "landing-keselamatan" => "Keselamatan",
                        "landing-risiko" => "Risiko",
                        _ => "Verifikasi",
                    }}</span>
                </a>
            }).collect_view()}
        </nav>
    }
}

#[component]
fn PublicIndicatorCatalog() -> impl IntoView {
    let search = RwSignal::new(String::new());
    let group = RwSignal::new(None::<usize>);
    let input = NodeRef::<leptos::html::Input>::new();
    view! {
        <div class="public-indicator-catalog">
            <label for="public-indicator-query">"Cari indikator"</label>
            <input id="public-indicator-query" type="search" maxlength="100"
                node_ref=input prop:value=move || search.get()
                placeholder="Nama atau kode indikator"
                on:input=move |event| search.set(event_target_value(&event))/>
            <div class="public-categories" role="group" aria-label="Kelompok indikator mutu">
                <button type="button" aria-pressed=move || group.get().is_none().to_string()
                    on:click=move |_| group.set(None)>"Semua"</button>
                {NATIONAL_GROUPS.into_iter().enumerate().map(|(index,(label,_))| view! {
                    <button type="button" aria-pressed=move || (group.get()==Some(index)).to_string()
                        on:click=move |_| group.set(Some(index))>{label}</button>
                }).collect_view()}
            </div>
            {move || {
                let results = national_catalog(&search.get(),group.get());
                let empty = results.is_empty();
                view! {
                    <p role="status">{format!("{} dari {} indikator", results.len(), NATIONAL.len())}</p>
                    {empty.then(|| view! {
                        <p>"Tidak ada indikator sesuai pencarian."</p>
                        <button class="secondary" type="button" on:click=move |_| {
                            search.set(String::new());
                            group.set(None);
                            if let Some(field) = input.get() { let _ = field.focus(); }
                        }>"Hapus pencarian dan filter"</button>
                    })}
                    <div class="table-scroll staff-table public-catalog-table" tabindex="0" role="region" aria-label="Katalog Indikator Nasional Mutu">
                        <table class="portal-table" aria-label="Katalog Indikator Nasional Mutu">
                            <thead><tr><th scope="col">"Kode"</th><th scope="col">"Indikator nasional mutu"</th></tr></thead>
                            <tbody>
                            {results.into_iter().map(|(code,title)|view!{
                                <tr><th scope="row">{code}</th><td>{title}</td></tr>
                            }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                }
            }}
        </div>
    }
}

#[component]
pub fn PublicLanding(mode: RwSignal<String>) -> impl IntoView {
    view! {
        <section id="public-landing" class="public-entry"
            data-landing-design="public-overview" aria-label="Beranda AUREKA">
            <div class="public-landing-hero">
                <div class="public-intro">
                <p class="eyebrow">"AUREKA · RSUD Sultan Syarif Mohamad Alkadrie"</p>
                <h1>"Mutu dan keselamatan pasien di RSUD Kota Pontianak"</h1>
                <div class="entry-actions">
                    <a class="entry-primary" href="#landing-mutu">{format!("Lihat {} Indikator Mutu", NATIONAL.len())}</a>
                    <a class="public-landing-secondary" href="#landing-verifikasi">"Verifikasi sertifikat"</a>
                </div>
                </div>
                <div class="hospital-figure">
                <svg class="public-hospital" aria-hidden="true" viewBox="0 0 420 240" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round">
                    <circle cx="226" cy="115" r="110" fill="currentColor" fill-opacity=".08" stroke="none"/>
                    <path opacity=".46" d="M20 92h64m-51-9h30m263-19h63m-41-9h26M22 211h378m-304 12h217"/>
                    <path d="M142 210V55h136v155M129 55h162V43H129zM142 111H73v99m205-99h70v99M142 99H63v12h79m136-12h80v12h-80"/>
                    <path stroke-width="6" d="M210 72v28m-14-14h28"/>
                    <path d="M174 210v-42h72v42m-36-42v42m-48-42h96v-10h-96zM163 122h15v15h-15zm39 0h15v15h-15zm40 0h15v15h-15z"/>
                    <path stroke-width="5" d="M92 133h8m16 0h8m-32 21h8m16 0h8m-32 21h8m16 0h8m172-42h8m16 0h8m-32 21h8m16 0h8m-32 21h8m16 0h8"/>
                    <path d="M42 210v-40m0 19c-23 0-12-50 0-50s23 50 0 50zm335 21v-40m0 19c-23 0-12-50 0-50s23 50 0 50z"/>
                </svg>
                <dl class="public-facts" aria-label="Fakta layanan">
                    <div><dt>"Indikator nasional"</dt><dd>{NATIONAL.len()}</dd></div>
                    <div><dt>"Kelompok indikator"</dt><dd>{NATIONAL_GROUPS.len()}</dd></div>
                </dl>
                </div>
            </div>
            <div class="public-landing-sections">
                {SECTIONS.into_iter().enumerate().map(|(i,(id, label, description, href))| view! {
                    <section id=id class="public-landing-section" aria-labelledby=format!("{id}-title")>
                        <span class="section-no" aria-hidden="true">{format!("{:02}",i+1)}</span>
                        <h2 id=format!("{id}-title")>{label}</h2>
                        <p>{description}</p>
                        {(id == "landing-mutu").then(|| view! {
                            <PublicIndicatorCatalog/>
                            <p>"Data capaian belum tersedia di halaman ini. Data yang belum tersedia bukan berarti capaian nol."</p>
                        })}
                        {(!href.is_empty()).then(|| view! { <a href=href>{format!("Buka {label}")}</a> })}
                    </section>
                }).collect_view()}
            </div>
            <section class="public-governance" aria-labelledby="governance-title">
                <h2 id="governance-title">"Tata kelola data"</h2>
                <p>"Katalog ini memuat nama dan kode indikator nasional. Akses ke data operasional mengikuti peran dan unit petugas."</p>
                <ul aria-label="Teknologi aplikasi"><li>"Rust"</li><li>"Leptos"</li><li>"WebAssembly"</li></ul>
            </section>
            <footer class="gateway-footer">
                <span>"RSUD Sultan Syarif Mohamad Alkadrie · Kota Pontianak"</span>
                <button type="button" class="secondary" disabled=move || mode.get() == "system"
                    on:click=move |_| {
                        if let Ok(Some(storage)) = window().local_storage() {
                            let _ = storage.set_item("aureka-mode-preference", "system");
                        }
                        mode.set("system".to_owned());
                    }>
                    {move || if mode.get() == "system" { "Mode mengikuti sistem" } else { "Ikuti mode sistem" }}
                </button>
            </footer>
        </section>
    }
}
