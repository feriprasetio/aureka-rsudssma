#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
mod public_preview;

#[cfg(target_arch = "wasm32")]
mod quality_preview;

#[cfg(target_arch = "wasm32")]
mod workspace_forms;

#[cfg(target_arch = "wasm32")]
mod governance_preview;

#[cfg(target_arch = "wasm32")]
mod staging_session;

#[cfg(target_arch = "wasm32")]
mod preview {
    use aureka_contracts::Module;
    use aureka_engine::preview::{CALCULATORS, Failure, evaluate_text, example};
    use leptos::prelude::*;

    const THEME_KEY: &str = "aureka-theme";
    const MODE_KEY: &str = "aureka-mode-preference";
    const LEGACY_MODE_KEY: &str = "aureka-mode";

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }

    fn read_preference(key: &str) -> Option<String> {
        storage()?.get_item(key).ok().flatten()
    }

    fn saved_theme() -> String {
        match read_preference(THEME_KEY).as_deref() {
            Some("minimalis" | "warm-silk") => "minimalis",
            Some("modern" | "velvet-onyx") => "modern",
            _ => "alkadrie",
        }
        .to_owned()
    }

    fn saved_mode() -> String {
        match read_preference(MODE_KEY).as_deref() {
            Some("terang") => "light",
            Some("gelap") => "dark",
            Some("system") => "system",
            _ => match read_preference(THEME_KEY).as_deref() {
                Some("velvet-onyx") => "dark",
                Some("porcelain" | "warm-silk") => "light",
                _ => match read_preference(LEGACY_MODE_KEY).as_deref() {
                    Some("terang") => "light",
                    Some("gelap") => "dark",
                    _ => "system",
                },
            },
        }
        .to_owned()
    }

    fn save_preference(key: &str, value: &str) {
        if let Some(storage) = storage() {
            // A blocked browser store must not prevent the current selection.
            let _ = storage.set_item(key, value);
        }
    }

    fn sample(kind: &str) -> String {
        serde_json::to_string_pretty(&example(kind)).unwrap_or_default()
    }

    #[component]
    pub fn App() -> impl IntoView {
        let theme = RwSignal::new(saved_theme());
        let mode = RwSignal::new(saved_mode());
        let storage_listener = window_event_listener(leptos::ev::storage, move |event| {
            if event.storage_area() == storage()
                && matches!(
                    event.key().as_deref(),
                    None | Some(THEME_KEY | MODE_KEY | LEGACY_MODE_KEY)
                )
            {
                theme.set(saved_theme());
                mode.set(saved_mode());
            }
        });
        on_cleanup(move || storage_listener.remove());

        let selected = RwSignal::new("sum".to_owned());
        let input = RwSignal::new(sample("sum"));
        let result = RwSignal::new(String::new());
        let error = RwSignal::new(false);
        view! {
            <div class="shell" data-theme=move || theme.get() data-mode=move || mode.get()>
                <header class="topbar">
                    <div class="brand"><span class="brandmark" aria-hidden="true">"A"</span><div><strong>"AUREKA"</strong><small>"Hospital Quality Intelligence"</small></div></div>
                    <div class="preferences">
                        <label>"Tema"
                            <select id="theme" prop:value=move || theme.get() on:change=move |ev| {
                                let value = event_target_value(&ev);
                                if matches!(value.as_str(), "alkadrie" | "minimalis" | "modern") {
                                    // Preserve the inferred appearance before replacing a legacy theme.
                                    let appearance = match mode.get_untracked().as_str() {
                                        "light" => "terang",
                                        "dark" => "gelap",
                                        _ => "system",
                                    };
                                    save_preference(MODE_KEY, appearance);
                                    save_preference(THEME_KEY, &value);
                                    theme.set(value);
                                }
                            }>
                                <option value="alkadrie">"Alkadrie"</option>
                                <option value="minimalis">"Minimalis"</option>
                                <option value="modern">"Modern"</option>
                            </select>
                        </label>
                        <label>"Mode"
                            <select id="mode" prop:value=move || mode.get() on:change=move |ev| {
                                let value = event_target_value(&ev);
                                let preference = match value.as_str() {
                                    "light" => "terang",
                                    "dark" => "gelap",
                                    "system" => "system",
                                    _ => return,
                                };
                                save_preference(MODE_KEY, preference);
                                mode.set(value);
                            }>
                                <option value="system">"Sistem"</option>
                                <option value="light">"Terang"</option>
                                <option value="dark">"Gelap"</option>
                            </select>
                        </label>
                    </div>
                </header>
                <div class="layout">
                    <aside class="sidebar">
                        <nav aria-label="Daftar modul sumber">
                            <p class="eyebrow">"PETA MODUL SUMBER"</p>
                            <a class="active-link" href="#preview" aria-current="page">"Laboratorium kalkulasi"</a>
                            <a class="active-link" href="#quality-preview">"Indikator mutu (simulasi)"</a>
                            <a class="active-link" href="#clinical-form">"Clinical Pathway (simulasi)"</a>
                            <a class="active-link" href="#incident-form">"Grading insiden (simulasi)"</a>
                            <a class="active-link" href="#spm-form">"SPM (simulasi)"</a>
                            <a class="active-link" href="#import-form">"Import Excel (simulasi)"</a>
                            <a class="active-link" href="#governance-preview">"Tata kelola (simulasi)"</a>
                            <a class="active-link" href="#oppe-preview">"OPPE (simulasi)"</a>
                            <a class="active-link" href="#staging-session">"Sesi dan data staging"</a>
                            <a class="active-link" href="#public-preview">"Portal publik (simulasi)"</a>
                            {Module::ALL.into_iter().map(|module| view! {
                                <div class="module-row"><span>{module.label()}</span><small>"Belum tersedia"</small></div>
                            }).collect_view()}
                        </nav>
                    </aside>
                    <main id="preview" class="main">
                        <p class="eyebrow">"WORKSPACE / PENGEMBANGAN"</p>
                        <h1>"Laboratorium kalkulasi Rust"</h1>
                        <p class="intro">"RSUD Sultan Syarif Mohamad Alkadrie Pontianak"</p>
                        <div class="notice" role="note">
                            <strong>"Pratinjau sintetis — bukan aplikasi produksi."</strong>
                            <span>" Gunakan contoh atau angka sintetis. Jangan memasukkan data pasien. Tidak ada login, koneksi database, atau pengiriman input ke server."</span>
                        </div>
                        <section class="panel" aria-label="Kalkulator">
                            <div class="panel-heading"><h2>"Pilih engine"</h2><span class="tag">"Rust / WASM lokal"</span></div>
                            <label for="calculator">"Jenis kalkulasi"</label>
                            <select id="calculator" prop:value=move || selected.get() on:change=move |ev| {
                                let kind = event_target_value(&ev);
                                input.set(sample(&kind));
                                selected.set(kind);
                                result.set(String::new());
                                error.set(false);
                            }>
                                {CALCULATORS.into_iter().map(|(kind, label)| view! {
                                    <option value=kind>{label}</option>
                                }).collect_view()}
                            </select>
                            <div class="editor-grid">
                                <div class="editor">
                                    <label for="synthetic-input">"Input sintetis (JSON)"</label>
                                    <textarea id="synthetic-input" maxlength="524288" spellcheck="false"
                                        prop:value=move || input.get()
                                        on:input=move |ev| {
                                            input.set(event_target_value(&ev));
                                            result.set(String::new());
                                            error.set(false);
                                        }></textarea>
                                    <div class="actions">
                                        <button id="calculate" type="button" on:click=move |_| {
                                            match evaluate_text(&selected.get_untracked(), &input.get_untracked()) {
                                                Ok(value) => {
                                                    error.set(false);
                                                    result.set(serde_json::to_string_pretty(&value).unwrap_or_default());
                                                }
                                                Err(failure) => {
                                                    error.set(true);
                                                    result.set(match failure {
                                                        Failure::Invalid => "Input tidak valid. Periksa struktur JSON, nilai, dan field.",
                                                        Failure::TooLarge => "Input melebihi batas ukuran.",
                                                        Failure::Unknown => "Kalkulator tidak tersedia.",
                                                    }.to_owned());
                                                }
                                            }
                                        }>"Hitung"</button>
                                        <button id="reset" class="secondary" type="button" on:click=move |_| {
                                            input.set(sample(&selected.get_untracked()));
                                            result.set(String::new());
                                            error.set(false);
                                        }>"Reset contoh"</button>
                                    </div>
                                </div>
                                <div class="editor">
                                    <p class="output-label">"Hasil kalkulasi"</p>
                                    <pre id="result" class:error=move || error.get() aria-live="polite" role="status">
                                        {move || {
                                            let value = result.get();
                                            if value.is_empty() { "Belum dihitung.".to_owned() } else { value }
                                        }}
                                    </pre>
                                    <p class="hint">"Hasil merupakan simulasi, bukan capaian klinis yang telah divalidasi."</p>
                                </div>
                            </div>
                        </section>
                        <crate::quality_preview::QualityPreview/>
                        <crate::workspace_forms::ClinicalForm/>
                        <crate::workspace_forms::IncidentForm/>
                        <crate::workspace_forms::SpmForm/>
                        <crate::workspace_forms::ImportForm/>
                        <crate::governance_preview::GovernancePreview/>
                        <crate::governance_preview::OppePreview/>
                        <crate::staging_session::StagingSession/>
                        <crate::public_preview::PublicPreview/>
                        <footer>"AUREKA · Pengembangan migrasi Rust · Belum siap produksi"</footer>
                    </main>
                </div>
            </div>
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use leptos::{mount::mount_to_body, prelude::*};
    mount_to_body(|| view! { <preview::App/> });
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {}
