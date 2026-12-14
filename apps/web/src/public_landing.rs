//! Minimal public entry; no publication data, external calls or duplicate branding.
use leptos::prelude::*;

#[component]
pub fn PublicLanding(signed_in: bool) -> impl IntoView {
    view! {
        <section id="public-landing" class="public-entry minimal-gateway"
            data-landing-design="v6-minimal" aria-label="Beranda AUREKA">
            <div class="gateway-composition">
                <figure class="gateway-mascot">
                    <div class="gateway-mascot-frame">
                        <img class="nara-avatar" src="./models/nara-tengkawang-portrait.webp"
                            alt="NARA Tengkawang" width="152" height="177" decoding="async"/>
                    </div>
                    <figcaption>"NARA Tengkawang"</figcaption>
                </figure>
                <div class="gateway-brand">
                    <h1><crate::branding::BrandLogo variant="full"/></h1>
                    <a id="gateway-access" class="entry-primary"
                        href=if signed_in { "#/dashboard" } else { "#native-session" }>
                        {if signed_in { "Buka workspace" } else { "Masuk ke AUREKA" }}
                    </a>
                </div>
            </div>
            <footer class="gateway-footer">
                "RSUD Sultan Syarif Mohamad Alkadrie · Kota Pontianak"
            </footer>
        </section>
    }
}
