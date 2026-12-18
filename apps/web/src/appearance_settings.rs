//! Browser-only appearance preferences migrated from the legacy AUREKA settings.
use leptos::prelude::*;
use serde_json::{Value, json};

const KEY: &str = "aureka:appearance:v2";
type AppearanceField = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);
const FIELDS: &[AppearanceField] = &[
    (
        "textSize",
        "Ukuran teks",
        "m",
        &[
            ("xs", "Sangat kecil"),
            ("s", "Kecil"),
            ("m", "Normal"),
            ("l", "Besar"),
        ],
    ),
    (
        "density",
        "Kepadatan ruang kerja",
        "comfortable",
        &[
            ("compact", "Ringkas"),
            ("comfortable", "Nyaman"),
            ("spacious", "Lapang"),
        ],
    ),
    (
        "tableDensity",
        "Kepadatan tabel",
        "regular",
        &[
            ("compact", "Ringkas"),
            ("regular", "Normal"),
            ("relaxed", "Lapang"),
        ],
    ),
    (
        "readingWidth",
        "Lebar baca",
        "fluid",
        &[("fluid", "Penuh"), ("focused", "Fokus")],
    ),
    (
        "motion",
        "Animasi",
        "on",
        &[("on", "Aktif"), ("off", "Nonaktif")],
    ),
    (
        "surface",
        "Latar ruang kerja",
        "canvas",
        &[("canvas", "Kanvas"), ("soft", "Lembut")],
    ),
    (
        "material",
        "Material",
        "acrylic",
        &[
            ("solid", "Solid"),
            ("acrylic", "Akrilik"),
            ("aurora", "Aurora"),
        ],
    ),
    (
        "contrast",
        "Kontras",
        "standard",
        &[("standard", "Standar"), ("high", "Tinggi")],
    ),
    (
        "dividers",
        "Pemisah",
        "subtle",
        &[("subtle", "Halus"), ("none", "Tanpa garis")],
    ),
    (
        "header",
        "Header",
        "minimal",
        &[("minimal", "Minimal"), ("standard", "Standar")],
    ),
];
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}
fn read_raw() -> Value {
    storage()
        .and_then(|s| s.get_item(KEY).ok().flatten())
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}
pub fn load() -> Value {
    let mut value = read_raw();
    for &(key, _, default, options) in FIELDS {
        let candidate = value.get(key).and_then(Value::as_str);
        if !options.iter().any(|(id, _)| Some(*id) == candidate) {
            let legacy = match key {
                "textSize" => storage()
                    .and_then(|s| s.get_item("aureka-text-size").ok().flatten())
                    .filter(|s| matches!(s.as_str(), "besar" | "sangat-besar"))
                    .map(|_| "l"),
                "motion" => storage()
                    .and_then(|s| s.get_item("aureka-motion").ok().flatten())
                    .filter(|s| s == "off")
                    .map(|_| "off"),
                _ => None,
            };
            value[key] = json!(legacy.unwrap_or(default));
        }
    }
    value
}
pub fn selected(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}
fn persist(prefs: RwSignal<Value>, key: &str, value: &str) {
    prefs.update(|p| p[key] = json!(value));
    if let Some(s) = storage() {
        let _ = s.set_item(KEY, &prefs.get_untracked().to_string());
    }
}

#[component]
pub fn AppearanceSettings(
    prefs: RwSignal<Value>,
    spatial: RwSignal<crate::spatial_settings::Spatial>,
) -> impl IntoView {
    view! {
        <section id="appearance-settings" class="panel portal">
            <h2>"Preferensi tampilan"</h2>
            <p class="hint">"Perubahan langsung berlaku pada ruang kerja dan disimpan di browser ini. Tema dan mode tetap mengikuti pilihan pada header. Tidak mengubah data atau hak akses."</p>
            {["Teks dan kepadatan", "Material dan kontras"].into_iter().enumerate().map(|(index,title)| view! {
                <section class="appearance-group">
                <h3>{title}</h3>
                <div class="portal-grid">
                {FIELDS.iter().copied().filter(move |(key,_,_,_)| {
                    matches!(*key, "textSize" | "density" | "tableDensity" | "readingWidth" | "motion") == (index == 0)
                }).map(|(key,label,_,options)| view! {
                    <label>{label}
                        <select prop:value=move || selected(&prefs.get(), key)
                            on:change=move |ev| {
                                let value = event_target_value(&ev);
                                if options.iter().any(|(id,_)| *id == value.as_str()) {
                                    persist(prefs,key,&value);
                                }
                            }>
                            {options.iter().copied().map(|(id,label)| view! { <option value=id>{label}</option> }).collect_view()}
                        </select>
                    </label>
                }).collect_view()}
                </div>
                </section>
            }).collect_view()}
            <button class="secondary" type="button" on:click=move |_| {
                prefs.update(|p| { for &(key,_,default,_) in FIELDS { p[key] = json!(default); } });
                if let Some(s) = storage() { let _ = s.set_item(KEY,&prefs.get_untracked().to_string()); }
            }>"Reset preferensi tampilan"</button>
            <crate::spatial_settings::SpatialSettings spatial=spatial/>
        </section>
    }
}
