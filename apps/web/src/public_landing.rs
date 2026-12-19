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
        "Periksa status sertifikat di portal publik AUREKA.",
        "https://feriprasetio.github.io/AUREKA-Hospital-Quality-Intelligence/#trust",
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
                    <ul aria-label="Katalog Indikator Nasional Mutu">
                        {results.into_iter().map(|(code, title)| view! {
                            <li><strong>{title}</strong><small>{code}</small></li>
                        }).collect_view()}
                    </ul>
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
                <p class="eyebrow">"AUREKA · RSUD Sultan Syarif Mohamad Alkadrie"</p>
                <h1>"Mutu dan keselamatan pasien di RSUD Kota Pontianak"</h1>
                <div class="entry-actions">
                    <a class="entry-primary" href="#landing-mutu">{format!("Lihat {} Indikator Mutu", NATIONAL.len())}</a>
                    <a class="public-landing-secondary" href="#landing-verifikasi">"Verifikasi sertifikat"</a>
                </div>
            </div>
            <div class="public-landing-sections">
                {SECTIONS.into_iter().map(|(id, label, description, href)| view! {
                    <section id=id class="public-landing-section" aria-labelledby=format!("{id}-title")>
                        <h2 id=format!("{id}-title")>{label}</h2>
                        <p>{description}</p>
                        {(id == "landing-mutu").then(|| view! {
                            <PublicIndicatorCatalog/>
                            <p>"Data capaian belum tersedia di halaman ini. Data yang belum tersedia bukan berarti capaian nol."</p>
                        })}
                        {if href.starts_with("https://") {
                            view! { <a href=href rel="noreferrer">"Verifikasi sertifikat di portal AUREKA"</a> }.into_any()
                        } else {
                            view! { <a href=href>{format!("Buka {label}")}</a> }.into_any()
                        }}
                    </section>
                }).collect_view()}
            </div>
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
