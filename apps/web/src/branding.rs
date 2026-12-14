//! Central, responsive AUREKA brand compositions. No JS or network API dependency.
use leptos::prelude::*;

const FULL: &str = r#"<svg viewBox="0 0 789 272" aria-hidden="true" focusable="false"><use href="./logo-aureka-v2.svg#symbol-primary" class="brand-primary" /><use href="./logo-aureka-v2.svg#symbol-accent" class="brand-accent" /><use href="./logo-aureka-v2.svg#word-primary" class="brand-primary" /><use href="./logo-aureka-v2.svg#word-accent" class="brand-accent" /><text x="308" y="213" textLength="458" lengthAdjust="spacingAndGlyphs" font-size="24" font-weight="500" class="brand-tagline">HOSPITAL QUALITY INTELLIGENCE</text></svg>"#;
const COMPACT: &str = r#"<svg viewBox="0 0 789 272" aria-hidden="true" focusable="false"><use href="./logo-aureka-v2.svg#symbol-primary" class="brand-primary" /><use href="./logo-aureka-v2.svg#symbol-accent" class="brand-accent" /><use href="./logo-aureka-v2.svg#word-primary" class="brand-primary" transform="translate(0 21)"/><use href="./logo-aureka-v2.svg#word-accent" class="brand-accent" transform="translate(0 21)"/></svg>"#;
const SYMBOL: &str = r#"<svg viewBox="0 0 276 272" aria-hidden="true" focusable="false"><use href="./logo-aureka-v2.svg#symbol-primary" class="brand-primary" /><use href="./logo-aureka-v2.svg#symbol-accent" class="brand-accent" /></svg>"#;

#[component]
pub fn BrandLogo(variant: &'static str) -> impl IntoView {
    let (class, markup) = match variant {
        "full" => ("aureka-brand-logo aureka-brand-full", FULL),
        "symbol" => ("aureka-brand-logo aureka-brand-symbol", SYMBOL),
        _ => ("aureka-brand-logo aureka-brand-compact", COMPACT),
    };
    view! { <span class=class role="img" aria-label="Aureka — Hospital Quality Intelligence" inner_html=markup></span> }
}
