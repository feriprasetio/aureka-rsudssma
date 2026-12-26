use crate::shell::icons::Icon;
use leptos::prelude::*;

/// Unified Split Architectural Landing + Login/Signup Gateway (Zero Dummy Data).
/// Left: Brand Canvas (Aurora, Corak Insang, AUREKA Emblem, Staggered Headline, CSS Pillar Ticker).
/// Right: Auth Surface (3-Theme Swatch Switcher, Light/Dark Toggle, Masuk/Daftar Tabs, Live Worker/Neon Auth).
#[component]
#[allow(clippy::too_many_arguments)]
pub fn GatewayScreen(
    theme: ReadSignal<String>,
    mode: ReadSignal<String>,
    on_select_theme: Callback<String>,
    on_select_mode: Callback<String>,
    auth_email: ReadSignal<String>,
    set_auth_email: WriteSignal<String>,
    auth_password: ReadSignal<String>,
    set_auth_password: WriteSignal<String>,
    auth_busy: ReadSignal<bool>,
    auth_error: ReadSignal<Option<String>>,
    auth_notice: ReadSignal<Option<String>>,
    on_login: Callback<web_sys::SubmitEvent>,
    on_signup: Callback<web_sys::SubmitEvent>,
    on_google_login: Callback<()>,
) -> impl IntoView {
    let (active_tab, set_active_tab) = signal("login".to_string());
    let (show_pass, set_show_pass) = signal(false);
    let (help_open, set_help_open) = signal(false);
    let (remember_email, set_remember_email) = signal(true);

    let toggle_mode = move |_| {
        let next = if mode.get_untracked() == "dark" {
            "light".to_string()
        } else {
            "dark".to_string()
        };
        on_select_mode.run(next);
    };

    view! {
        <main id="aureka-gateway" class="aureka-gw" data-landing-design="public-overview">
            // LEFT PANEL: ARCHITECTURAL BRAND CANVAS (ZERO DATA)
            <section class="aureka-gw-canvas" aria-label="Identitas AUREKA">
                <div class="aureka-gw-aurora" aria-hidden="true">
                    <div class="aureka-gw-orb orb-1"></div>
                    <div class="aureka-gw-orb orb-2"></div>
                    <div class="aureka-gw-orb orb-3"></div>
                </div>
                <div class="aureka-gw-corak" aria-hidden="true"></div>
                <div class="aureka-gw-ring" aria-hidden="true"></div>

                <header class="aureka-gw-top">
                    <div class="aureka-gw-lockup">
                        <div class="aureka-gw-emblem" aria-hidden="true">
                            <img src="./logo-aureka-v2.svg" alt="" width="30" height="30"/>
                        </div>
                        <div class="aureka-gw-wordmark">
                            <strong>"AUREKA"</strong>
                            <span>"Hospital Quality Intelligence"</span>
                        </div>
                    </div>
                </header>

                <div class="aureka-gw-hero">
                    <p class="aureka-gw-eyebrow">"RSUD Sultan Syarif Mohamad Alkadrie"</p>
                    <h2 class="aureka-gw-headline">
                        <span class="gw-line"><span>"Kejernihan untuk"</span></span>
                        <span class="gw-line"><span class="gw-headline-accent">"mutu & keselamatan"</span></span>
                        <span class="gw-line"><span>"pelayanan pasien."</span></span>
                    </h2>
                    <p class="aureka-gw-subcopy">
                        "Satu ruang kerja terpadu bagi insan rumah sakit untuk menjaga standar pelayanan, tata kelola klinis, dan budaya keselamatan."
                    </p>
                    <div class="aureka-gw-pillars" aria-live="polite">
                        <span class="aureka-gw-dot" aria-hidden="true"></span>
                        <div class="aureka-gw-ticker">
                            <div class="aureka-gw-ticker-track">
                                <span>"Standar Mutu Pelayanan"</span>
                                <span>"Budaya Keselamatan Pasien"</span>
                                <span>"Tata Kelola Risiko Terpadu"</span>
                                <span>"Akses Berbasis Peran & Unit"</span>
                                <span aria-hidden="true">"Standar Mutu Pelayanan"</span>
                            </div>
                        </div>
                    </div>
                </div>

                <footer class="aureka-gw-bottom">
                    <span>"Kota Pontianak · Kalimantan Barat"</span>
                    <span class="aureka-gw-sec-tag">
                        <Icon name="shield" size=14/>
                        <span>"Sesi Terenkripsi Internal"</span>
                    </span>
                </footer>
            </section>

            // RIGHT PANEL: UNIFIED AUTH SURFACE (MASUK & DAFTAR AKUN)
            <section class="aureka-gw-access" aria-label="Portal Akses Staf">
                <div class="aureka-gw-topbar">
                    <div class="aureka-gw-swatches" role="group" aria-label="Pilih tema warna">
                        <button
                            type="button"
                            class="aureka-gw-swatch sw-alkadrie"
                            class:active=move || theme.get() == "alkadrie"
                            aria-label="Tema Alkadrie"
                            title="Alkadrie (Hijau & Emas)"
                            on:click=move |_| on_select_theme.run("alkadrie".to_string())
                        ></button>
                        <button
                            type="button"
                            class="aureka-gw-swatch sw-minimalis"
                            class:active=move || theme.get() == "minimalis"
                            aria-label="Tema Minimalis"
                            title="Minimalis (Monokrom)"
                            on:click=move |_| on_select_theme.run("minimalis".to_string())
                        ></button>
                        <button
                            type="button"
                            class="aureka-gw-swatch sw-modern"
                            class:active=move || theme.get() == "modern"
                            aria-label="Tema Modern"
                            title="Modern (Navy Blue)"
                            on:click=move |_| on_select_theme.run("modern".to_string())
                        ></button>
                    </div>
                    <button
                        type="button"
                        id="gw-mode-toggle"
                        class="aureka-gw-mode-btn"
                        aria-label="Ganti mode terang atau gelap"
                        title="Mode Terang / Gelap"
                        on:click=toggle_mode
                    >
                        {move || if mode.get() == "dark" {
                            view! { <Icon name="sun" size=17/> }.into_any()
                        } else {
                            view! { <Icon name="moon" size=17/> }.into_any()
                        }}
                    </button>
                </div>

                <div class="aureka-gw-auth-wrap">
                    // Segmented Tab Control: Masuk | Daftar akun
                    <div class="aureka-gw-tabs" role="tablist" aria-label="Pilihan akses">
                        <button
                            type="button"
                            role="tab"
                            id="tabLogin"
                            class="aureka-gw-tab"
                            class:active=move || active_tab.get() == "login"
                            aria-selected=move || (active_tab.get() == "login").to_string()
                            on:click=move |_| set_active_tab.set("login".to_string())
                        >
                            "Masuk"
                        </button>
                        <button
                            type="button"
                            role="tab"
                            id="tabSignup"
                            class="aureka-gw-tab"
                            class:active=move || active_tab.get() == "signup"
                            aria-selected=move || (active_tab.get() == "signup").to_string()
                            on:click=move |_| set_active_tab.set("signup".to_string())
                        >
                            "Daftar akun"
                        </button>
                    </div>

                    {move || if active_tab.get() == "login" {
                        view! {
                            <div class="aureka-gw-pane" role="tabpanel" aria-labelledby="tabLogin">
                                <div class="aureka-gw-head">
                                    <h1 id="staff-login-title">"Selamat datang kembali"</h1>
                                    <p>"Masuk dengan akun AUREKA terdaftar untuk membuka ruang kerja Anda."</p>
                                </div>

                                <form id="loginForm" class="aureka-gw-form" on:submit=move |ev| on_login.run(ev)>
                                    <label class="aureka-gw-field">
                                        <span>"Email RSUD SSMA"</span>
                                        <input
                                            id="loginEmail"
                                            type="email"
                                            class="aureka-gw-input"
                                            autocomplete="username"
                                            placeholder="nama@rsudssma.go.id"
                                            required=true
                                            prop:value=move || auth_email.get()
                                            on:input=move |ev| set_auth_email.set(event_target_value(&ev))
                                        />
                                    </label>

                                    <label class="aureka-gw-field">
                                        <span>"Kata sandi"</span>
                                        <div class="aureka-gw-pass-wrap">
                                            <input
                                                id="loginPassword"
                                                type=move || if show_pass.get() { "text" } else { "password" }
                                                class="aureka-gw-input has-toggle"
                                                autocomplete="current-password"
                                                placeholder="Masukkan kata sandi"
                                                required=true
                                                prop:value=move || auth_password.get()
                                                on:input=move |ev| set_auth_password.set(event_target_value(&ev))
                                            />
                                            <button
                                                type="button"
                                                class="aureka-gw-eye"
                                                aria-label="Tampilkan atau sembunyikan kata sandi"
                                                on:click=move |_| set_show_pass.update(|v| *v = !*v)
                                            >
                                                <Icon name="eye" size=16/>
                                            </button>
                                        </div>
                                    </label>

                                    <div class="aureka-gw-meta">
                                        <label class="aureka-gw-check">
                                            <input
                                                type="checkbox"
                                                prop:checked=move || remember_email.get()
                                                on:change=move |ev| set_remember_email.set(event_target_checked(&ev))
                                            />
                                            <span>"Ingat email"</span>
                                        </label>
                                        <button
                                            type="button"
                                            class="aureka-link-btn"
                                            on:click=move |_| set_help_open.update(|v| *v = !*v)
                                        >
                                            "Lupa akses?"
                                        </button>
                                    </div>

                                    {move || auth_error.get().map(|err| view! {
                                        <div class="aureka-gw-alert danger" role="alert">{err}</div>
                                    })}
                                    {move || auth_notice.get().map(|msg| view! {
                                        <div class="aureka-gw-alert info" role="status">{msg}</div>
                                    })}

                                    <button
                                        type="submit"
                                        id="loginSubmit"
                                        class="aureka-gw-submit"
                                        disabled=move || auth_busy.get()
                                    >
                                        <span>{move || if auth_busy.get() { "Memverifikasi akses…" } else { "Masuk ke AUREKA" }}</span>
                                        <Icon name="chevron-right" size=17/>
                                    </button>
                                </form>

                                <div class="aureka-gw-divider" aria-hidden="true">
                                    <span>"atau"</span>
                                </div>

                                <button
                                    type="button"
                                    id="googleLoginBtn"
                                    class="aureka-gw-google"
                                    disabled=move || auth_busy.get()
                                    on:click=move |_| on_google_login.run(())
                                >
                                    <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true">
                                        <path fill="#4285F4" d="M23.49 12.27c0-.79-.07-1.54-.2-2.27H12v4.3h6.45a5.52 5.52 0 0 1-2.39 3.62v3h3.87c2.26-2.08 3.56-5.15 3.56-8.65z"/>
                                        <path fill="#34A853" d="M12 24c3.24 0 5.95-1.07 7.93-2.91l-3.87-3c-1.07.72-2.44 1.15-4.06 1.15-3.12 0-5.77-2.11-6.72-4.95H1.28v3.1A12 12 0 0 0 12 24z"/>
                                        <path fill="#FBBC05" d="M5.28 14.29A7.2 7.2 0 0 1 4.9 12c0-.79.14-1.56.38-2.29V6.61H1.28A12 12 0 0 0 0 12c0 1.94.46 3.77 1.28 5.39l4-3.1z"/>
                                        <path fill="#EA4335" d="M12 4.75c1.76 0 3.34.61 4.58 1.8l3.44-3.44C17.95 1.19 15.24 0 12 0A12 12 0 0 0 1.28 6.61l4 3.1c.95-2.84 3.6-4.96 6.72-4.96z"/>
                                    </svg>
                                    <span>"Masuk dengan Google"</span>
                                </button>

                                <div class="aureka-gw-help">
                                    <button
                                        type="button"
                                        class="aureka-gw-help-trigger"
                                        aria-expanded=move || help_open.get().to_string()
                                        on:click=move |_| set_help_open.update(|v| *v = !*v)
                                    >
                                        <span>"Bantuan akses & pemulihan akun"</span>
                                        <Icon name="chevron-down" size=15/>
                                    </button>
                                    <Show when=move || help_open.get()>
                                        <div class="aureka-gw-help-body">
                                            <p>"Lupa kata sandi atau akun belum aktif? Hubungi "<strong>"Komite PMKP"</strong>" atau "<strong>"Super Admin"</strong>" RSUD Sultan Syarif Mohamad Alkadrie untuk verifikasi dan pemulihan akses unit Anda."</p>
                                        </div>
                                    </Show>
                                </div>
                            </div>
                        }.into_any()
                    } else {
                        view! {
                            <div class="aureka-gw-pane" role="tabpanel" aria-labelledby="tabSignup">
                                <div class="aureka-gw-head">
                                    <h1 id="staff-login-title">"Daftar akun unit"</h1>
                                    <p>"Registrasi staf baru untuk akses unit kerja setelah disetujui."</p>
                                </div>

                                <div class="aureka-gw-steps" aria-label="Tahapan aktivasi akun">
                                    <span class="gw-step current"><span class="gw-step-num">"1"</span>"Isi data"</span>
                                    <span class="gw-step-line"></span>
                                    <span class="gw-step"><span class="gw-step-num">"2"</span>"Email"</span>
                                    <span class="gw-step-line"></span>
                                    <span class="gw-step"><span class="gw-step-num">"3"</span>"Aktivasi PMKP"</span>
                                </div>

                                <form id="signupForm" class="aureka-gw-form" on:submit=move |ev| on_signup.run(ev)>
                                    <label class="aureka-gw-field">
                                        <span>"Email RSUD SSMA"</span>
                                        <input
                                            id="signupEmail"
                                            type="email"
                                            class="aureka-gw-input"
                                            autocomplete="email"
                                            placeholder="nama@rsudssma.go.id"
                                            required=true
                                            prop:value=move || auth_email.get()
                                            on:input=move |ev| set_auth_email.set(event_target_value(&ev))
                                        />
                                    </label>

                                    <label class="aureka-gw-field">
                                        <span>"Buat kata sandi"</span>
                                        <div class="aureka-gw-pass-wrap">
                                            <input
                                                id="signupPassword"
                                                type=move || if show_pass.get() { "text" } else { "password" }
                                                class="aureka-gw-input has-toggle"
                                                autocomplete="new-password"
                                                placeholder="Minimal 8 karakter"
                                                required=true
                                                prop:value=move || auth_password.get()
                                                on:input=move |ev| set_auth_password.set(event_target_value(&ev))
                                            />
                                            <button
                                                type="button"
                                                class="aureka-gw-eye"
                                                aria-label="Tampilkan atau sembunyikan kata sandi"
                                                on:click=move |_| set_show_pass.update(|v| *v = !*v)
                                            >
                                                <Icon name="eye" size=16/>
                                            </button>
                                        </div>
                                    </label>

                                    {move || auth_error.get().map(|err| view! {
                                        <div class="aureka-gw-alert danger" role="alert">{err}</div>
                                    })}
                                    {move || auth_notice.get().map(|msg| view! {
                                        <div class="aureka-gw-alert info" role="status">{msg}</div>
                                    })}

                                    <button
                                        type="submit"
                                        id="signupSubmit"
                                        class="aureka-gw-submit"
                                        disabled=move || auth_busy.get()
                                    >
                                        <span>{move || if auth_busy.get() { "Mengirim pendaftaran…" } else { "Ajukan Pendaftaran" }}</span>
                                        <Icon name="chevron-right" size=17/>
                                    </button>
                                </form>
                            </div>
                        }.into_any()
                    }}
                </div>
            </section>
        </main>
    }
}
