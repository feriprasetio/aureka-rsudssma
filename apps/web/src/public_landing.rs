//! Static public entry. Split architectural gateway without operational data.
use leptos::prelude::*;

const SECTIONS: [(&str, &str); 4] = [
    ("landing-mutu", "Indikator Mutu"),
    ("landing-keselamatan", "Keselamatan Pasien"),
    ("landing-risiko", "Manajemen Risiko"),
    ("landing-verifikasi", "Verifikasi"),
];

pub fn is_landing_section(hash: &str) -> bool {
    hash.strip_prefix('#')
        .is_some_and(|id| SECTIONS.iter().any(|(section, _)| *section == id))
}

#[component]
pub fn PublicNavigation(route: RwSignal<String>) -> impl IntoView {
    view! {
        <nav class="public-header-nav" aria-label="Navigasi publik">
            <a class="public-nav-home" href="#landing" aria-current=move || (route.get() == "#landing").then_some("location")>"Beranda"</a>
            {SECTIONS.into_iter().map(|(id, label)| view! {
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
pub fn PublicLanding(mode: RwSignal<String>) -> impl IntoView {
    view! {
        <section
            id="public-landing"
            class="public-entry gw-shell"
            data-landing-design="public-overview"
            aria-label="Beranda AUREKA"
        >
            <div class="gw-brand-canvas" aria-label="Identitas AUREKA">
                <div class="gw-aurora" aria-hidden="true">
                    <div class="gw-orb gw-orb-1"></div>
                    <div class="gw-orb gw-orb-2"></div>
                    <div class="gw-orb gw-orb-3"></div>
                </div>
                <div class="gw-corak-layer" aria-hidden="true"></div>
                <div class="gw-ring" aria-hidden="true"></div>

                <div class="gw-brand-top">
                    <div class="gw-brand-lockup">
                        <div class="gw-logo-badge" aria-hidden="true">
                            <crate::branding::BrandLogo variant="symbol"/>
                        </div>
                        <div class="gw-wordmark">
                            <strong>"AUREKA"</strong>
                            <span>"Hospital Quality Intelligence"</span>
                        </div>
                    </div>
                </div>

                <div class="gw-brand-hero">
                    <p class="gw-eyebrow">"RSUD Sultan Syarif Mohamad Alkadrie"</p>
                    <h1 class="gw-headline">
                        <span class="gw-line"><span>"Kejernihan untuk"</span></span>
                        <span class="gw-line"><span class="gw-headline-accent">"mutu & keselamatan"</span></span>
                        <span class="gw-line"><span>"pelayanan pasien."</span></span>
                    </h1>
                    <p class="gw-subcopy">
                        "Satu ruang kerja terpadu bagi insan rumah sakit untuk menjaga standar pelayanan, tata kelola klinis, dan budaya keselamatan."
                    </p>
                    <div class="gw-pillar-stage" aria-hidden="true">
                        <span class="gw-pillar-dot"></span>
                        <div class="gw-pillar-viewport">
                            <span class="gw-pillar-item">"Standar Mutu Pelayanan"</span>
                            <span class="gw-pillar-item">"Budaya Keselamatan Pasien"</span>
                            <span class="gw-pillar-item">"Tata Kelola Risiko Terpadu"</span>
                            <span class="gw-pillar-item">"Akses Berbasis Peran & Unit"</span>
                        </div>
                    </div>
                </div>

                <div class="gw-brand-bottom">
                    <span>"Kota Pontianak · Kalimantan Barat"</span>
                    <span class="gw-security-tag">
                        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>
                            <path d="m9 12 2 2 4-4"/>
                        </svg>
                        "Sesi Terenkripsi Internal"
                    </span>
                </div>
            </div>

            <div class="gw-access-panel">
                <div class="gw-access-card">
                    <div class="gw-access-header">
                        <p class="gw-card-eyebrow">"Portal Akses Staf"</p>
                        <h2>"Masuk ke ruang kerja"</h2>
                        <p>"Gunakan akun unit RSUD Sultan Syarif Mohamad Alkadrie yang terdaftar untuk melanjutkan."</p>
                    </div>

                    <div class="gw-actions">
                        <a id="gateway-access" class="gw-btn-primary" href="#native-session">
                            <span>"Masuk ke AUREKA"</span>
                            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                <path d="M5 12h14M13 5l7 7-7 7"/>
                            </svg>
                        </a>
                        <a class="gw-btn-secondary" href="#/dashboard">"Buka ringkasan"</a>
                    </div>

                    <div class="gw-access-links" aria-label="Tautan layanan">
                        <a id="landing-mutu" href="#/portal-mutu">"Portal Transparansi Mutu"</a>
                        <a id="landing-keselamatan" href="#/keselamatan-pasien/incidents">"Keselamatan Pasien"</a>
                        <a id="landing-risiko" href="#/manajemen-risiko/register">"Manajemen Risiko"</a>
                    </div>

                    <section id="landing-verifikasi" class="gw-verify-note" aria-labelledby="landing-verifikasi-title">
                        <h2 id="landing-verifikasi-title">"Verifikasi sertifikat & transparansi publik"</h2>
                        <p>
                            "Periksa keaslian sertifikat Diklat RSUD SSMA secara daring di "
                            <a href="#/verify/CEK">"Verifikasi Sertifikat"</a>
                            " atau pantau agregat mutu tervalidasi di "
                            <a href="#/portal-mutu">"Portal Mutu Publik"</a>
                            "."
                        </p>
                    </section>
                </div>

                <footer class="gw-access-footer">
                    <span>"RSUD Sultan Syarif Mohamad Alkadrie · Kota Pontianak"</span>
                    <button
                        type="button"
                        class="gw-mode-reset"
                        disabled=move || mode.get() == "system"
                        on:click=move |_| {
                            if let Ok(Some(storage)) = window().local_storage() {
                                let _ = storage.set_item("aureka-mode-preference", "system");
                            }
                            mode.set("system".to_owned());
                        }
                    >
                        {move || if mode.get() == "system" { "Mode mengikuti sistem" } else { "Ikuti mode sistem" }}
                    </button>
                </footer>
            </div>
        </section>
    }
}
