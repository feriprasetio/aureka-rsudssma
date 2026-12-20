//! Browser storage and controls for the shared appearance contract.
use aureka_contracts::appearance::{Appearance, FIELDS, KEY};
use leptos::prelude::*;

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

pub fn load() -> Appearance {
    let Some(storage) = storage() else {
        return Appearance::default();
    };
    Appearance::read(
        |key| storage.get_item(key),
        |raw| {
            let mut value = Appearance::default();
            if let Ok(serde_json::Value::Object(map)) = serde_json::from_str(raw) {
                for (key, candidate) in map {
                    if let Some(choice) = candidate.as_str() {
                        value.set(&key, choice);
                    }
                }
            }
            value
        },
    )
}

fn save(prefs: RwSignal<Appearance>, next: Appearance, temporary: RwSignal<bool>) {
    prefs.set(next);
    let Ok(raw) = serde_json::to_string(&next) else {
        temporary.set(true);
        return;
    };
    temporary.set(!storage().is_some_and(|s| s.set_item(KEY, &raw).is_ok()));
    const CHANGE: &str = "aureka:appearance-change";
    if let (Ok(event), Ok(detail)) = (web_sys::CustomEvent::new(CHANGE), js_sys::JSON::parse(&raw))
    {
        event.init_custom_event_with_can_bubble_and_cancelable_and_detail(
            CHANGE, false, false, &detail,
        );
        let _ = window().dispatch_event(&event);
    }
}

#[component]
pub fn AppearanceSettings(
    prefs: RwSignal<Appearance>,
    spatial: RwSignal<crate::spatial_settings::Spatial>,
) -> impl IntoView {
    let temporary = RwSignal::new(false);
    view! {
        <section id="appearance-settings" class="panel portal">
            <h2>"Preferensi tampilan"</h2>
            <p class="hint">"Perubahan langsung berlaku pada ruang kerja di browser ini. Tema dan mode tetap mengikuti pilihan pada header. Tidak mengubah data atau hak akses."</p>
            <p role="status" class="hint">{move || temporary.get().then_some("Penyimpanan browser tidak tersedia. Perubahan hanya berlaku sampai halaman dimuat ulang.")}</p>
            {["Teks dan kepadatan", "Material dan kontras"].into_iter().enumerate().map(|(index,title)| view! {
                <section class="appearance-group">
                <h3>{title}</h3>
                <div class="table-scroll staff-table settings-table" tabindex="0" role="region" aria-label=title>
                <table class="portal-table" aria-label=title>
                <thead><tr><th scope="col">"Pengaturan"</th><th scope="col">"Pilihan"</th></tr></thead>
                <tbody>
                {FIELDS.iter().filter(move |field| {
                    matches!(field.key, "textSize" | "density" | "tableDensity" | "readingWidth" | "motion") == (index == 0)
                }).map(|field| {
                    let (key, label, options) = (field.key, field.label, field.choices);
                    view! {
                    <tr><th scope="row"><label for=format!("pref-{key}")>{label}</label></th>
                        <td><select id=format!("pref-{key}") prop:value=move || prefs.get().value(key)
                            on:change=move |ev| {
                                let value = event_target_value(&ev);
                                let mut next = prefs.get_untracked();
                                if next.set(key,&value) {
                                    save(prefs,next,temporary);
                                }
                            }>
                            {options.iter().copied().map(|(id,label)| view! { <option value=id>{label}</option> }).collect_view()}
                        </select></td>
                    </tr>
                }}).collect_view()}
                </tbody></table></div>
                </section>
            }).collect_view()}
            <button class="secondary" type="button" on:click=move |_| {
                save(prefs,Appearance::default(),temporary);
            }>"Reset preferensi tampilan"</button>
            <crate::spatial_settings::SpatialSettings spatial=spatial/>
        </section>
    }
}
