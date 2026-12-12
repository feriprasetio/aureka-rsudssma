use super::{
    RegistrationDraft, RegistrationState, RegistrationUnit, registration_available,
    username_as_typed,
};
use leptos::prelude::*;

#[component]
pub fn StaffRegistration(
    enabled: Signal<bool>,
    units: Signal<Option<Vec<RegistrationUnit>>>,
    state: RwSignal<RegistrationState>,
    submit: Callback<RegistrationDraft>,
    reload_units: Callback<()>,
) -> impl IntoView {
    let origin = web_sys::window()
        .and_then(|window| window.location().origin().ok())
        .unwrap_or_default();
    let supported_origin = registration_available(&origin, true);
    let available = move || supported_origin && enabled.get();
    let ready = move || {
        available()
            && matches!(
                state.get(),
                RegistrationState::Ready | RegistrationState::Rejected(_)
            )
    };
    let has_units = move || {
        units
            .get()
            .is_some_and(|rows| rows.iter().any(|unit| unit.id > 0))
    };
    let full_name = RwSignal::new(String::new());
    let room = RwSignal::new(String::new());
    let selected_unit_is_active = move || {
        room.with(|selected| {
            units.with(|rows| {
                rows.as_ref().is_some_and(|rows| {
                    rows.iter()
                        .any(|unit| unit.id > 0 && &unit.id.to_string() == selected)
                })
            })
        })
    };
    let username = RwSignal::new(String::new());
    let email = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let show_password = RwSignal::new(false);
    let pending =
        Memo::new(move |_| state.get() == RegistrationState::AwaitingVerificationAndActivation);
    Effect::new(move |_| {
        if !available() {
            password.set(String::new());
            show_password.set(false);
        }
    });

    view! {
        <section id="staff-registration" class="portal workspace-form native-auth-card">
            <p class="eyebrow">"RSUD Sultan Syarif Mohamad Alkadrie"</p>
            <h1>"Daftar akun unit"</h1>
            <p class="hint">"Akun dapat digunakan setelah verifikasi email dan aktivasi oleh Komite PMKP."</p>
            {move || if !available() {
                view! { <p role="note">"Pendaftaran akun tidak tersedia pada alamat ini."</p> }.into_any()
            } else if pending.get() {
                view! {
                    <p role="status">"Permintaan diterima. Periksa email untuk verifikasi, lalu tunggu aktivasi Komite PMKP."</p>
                }.into_any()
            } else {
                view! {
                    <form on:submit=move |ev| {
                        ev.prevent_default();
                        if !ready() || !selected_unit_is_active() {
                            return;
                        }
                        let request = RegistrationDraft {
                            full_name: full_name.get_untracked(),
                            primary_room_id: room.get_untracked(),
                            username: username.get_untracked(),
                            email: email.get_untracked(),
                            password: password.get_untracked(),
                        };
                        password.set(String::new());
                        show_password.set(false);
                        state.set(RegistrationState::Sending);
                        // The adapter validates with the engine and only reports
                        // a pending enrollment after a confirmed server result.
                        submit.run(request);
                    }>
                        <label for="registration-name">"Nama lengkap"</label>
                        <input id="registration-name" autocomplete="name" required
                            prop:value=move || full_name.get()
                            disabled=move || !ready()
                            on:input=move |ev| full_name.set(event_target_value(&ev))/>
                        <label for="registration-room">"Ruangan / unit"</label>
                        <select id="registration-room" required
                            disabled=move || !ready() || !has_units()
                            prop:value=move || room.get()
                            on:change=move |ev| room.set(event_target_value(&ev))>
                            <option value="">"Pilih unit kerja"</option>
                            {move || units.get().unwrap_or_default().into_iter()
                                .filter(|unit| unit.id > 0)
                                .map(|unit| view! { <option value=unit.id.to_string()>{unit.name}</option> })
                                .collect_view()}
                        </select>
                        {move || match units.get() {
                            None => view! { <p role="status">"Memuat daftar unit…"</p> }.into_any(),
                            Some(rows) if rows.iter().all(|unit| unit.id == 0) => view! {
                                <p role="alert">"Daftar unit belum dapat dimuat."</p>
                                <button type="button" class="secondary" disabled=move || !ready()
                                    on:click=move |_| reload_units.run(())>"Coba muat ulang unit"</button>
                            }.into_any(),
                            Some(_) => view! { <span hidden></span> }.into_any(),
                        }}
                        {move || (!room.get().is_empty() && has_units() && !selected_unit_is_active()).then(|| view! {
                            <p role="alert">"Unit yang dipilih tidak tersedia lagi. Pilih unit aktif sebelum melanjutkan."</p>
                        })}
                        <label for="registration-username">"Username"</label>
                        <input id="registration-username" autocomplete="username" autocapitalize="none"
                            spellcheck="false" minlength="3" maxlength="30" required
                            pattern="[a-z0-9][a-z0-9._\\-]{2,29}"
                            prop:value=move || username.get()
                            disabled=move || !ready()
                            on:input=move |ev| username.set(username_as_typed(&event_target_value(&ev))) />
                        <p class="hint">"Mulai dengan huruf atau angka. Gunakan 3–30 huruf kecil, angka, titik, garis bawah, atau strip."</p>
                        <label for="registration-email">"Email aktif"</label>
                        <input id="registration-email" type="email" autocomplete="email" required
                            autocapitalize="none" spellcheck="false"
                            prop:value=move || email.get()
                            disabled=move || !ready()
                            on:input=move |ev| email.set(event_target_value(&ev))/>
                        <label for="registration-password">"Kata sandi"</label>
                        <input id="registration-password"
                            type=move || if show_password.get() { "text" } else { "password" }
                            autocomplete="new-password" minlength="12" maxlength="128" required
                            prop:value=move || password.get()
                            disabled=move || !ready()
                            on:input=move |ev| password.set(event_target_value(&ev))/>
                        <button class="secondary" type="button" disabled=move || !ready()
                            aria-pressed=move || show_password.get().to_string()
                            on:click=move |_| show_password.update(|visible| *visible = !*visible)>
                            {move || if show_password.get() { "Sembunyikan kata sandi" } else { "Tampilkan kata sandi" }}
                        </button>
                        <p class="hint">"Gunakan 12–128 karakter. Jangan gunakan kata sandi akun lain."</p>
                        {move || match state.get() {
                            RegistrationState::Rejected(error) => Some(view! {
                                <p role="alert">{error.message()}</p>
                            }),
                            _ => None,
                        }}
                        <button type="submit" disabled=move || !ready() || !selected_unit_is_active()>
                            {move || if state.get() == RegistrationState::Sending {
                                "Mengirim pendaftaran…"
                            } else {
                                "Daftar akun unit"
                            }}
                        </button>
                    </form>
                }.into_any()
            }}
            <a class="entry-secondary" href="#native-session">"Sudah memiliki akun? Masuk di sini"</a>
        </section>
    }
}
