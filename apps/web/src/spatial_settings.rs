//! Presentation-only navigation, compatible with legacy browser preference storage.
use leptos::prelude::*;
use serde_json::{Value, json};
pub const KEY: &str = "aureka:spatial-navigation:v1";
const POS: &[(&str, &str)] = &[
    ("left", "Kiri"),
    ("top", "Atas"),
    ("bottom", "Bawah"),
    ("right", "Kanan"),
];
const MODES: &[(&str, &str)] = &[
    ("expanded", "Lengkap"),
    ("compact", "Ringkas"),
    ("hidden", "Tersembunyi"),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spatial {
    pub position: &'static str,
    pub mode: &'static str,
    pub dock: bool,
}
impl Default for Spatial {
    fn default() -> Self {
        Self {
            position: "left",
            mode: "expanded",
            dock: false,
        }
    }
}
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}
fn choice(
    raw: &Value,
    key: &str,
    options: &'static [(&'static str, &'static str)],
    default: &'static str,
) -> &'static str {
    options
        .iter()
        .find(|(v, _)| raw.get(key).and_then(Value::as_str) == Some(*v))
        .map(|(v, _)| *v)
        .unwrap_or(default)
}
pub fn load() -> Spatial {
    let raw = storage()
        .and_then(|s| s.get_item(KEY).ok().flatten())
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or(Value::Null);
    Spatial {
        position: choice(&raw, "position", POS, "left"),
        mode: choice(&raw, "mode", MODES, "expanded"),
        dock: raw.get("dock").and_then(Value::as_bool).unwrap_or(false),
    }
}
fn save(spatial: RwSignal<Spatial>, next: Spatial) {
    spatial.set(next);
    if let Some(s) = storage() {
        let _ = s.set_item(
            KEY,
            &json!({"position":next.position,"mode":next.mode,"dock":next.dock}).to_string(),
        );
    }
}
pub fn cycle(spatial: RwSignal<Spatial>) {
    let mut next = spatial.get_untracked();
    next.mode = match next.mode {
        "expanded" => "compact",
        "compact" => "hidden",
        _ => "expanded",
    };
    save(spatial, next);
}
#[component]
pub fn SpatialSettings(spatial: RwSignal<Spatial>) -> impl IntoView {
    view! {
        <section class="spatial-settings"><h3>"Navigasi ruang kerja"</h3>
        <fieldset><legend>"Posisi navigasi"</legend><div class="portal-tabs">
            {POS.iter().copied().map(|(v,label)|view!{<button type="button" aria-pressed=move||(spatial.get().position==v).to_string() on:click=move|_|{let mut n=spatial.get_untracked();n.position=v;save(spatial,n);}>{label}</button>}).collect_view()}
        </div></fieldset>
        <fieldset><legend>"Mode navigasi"</legend><div class="portal-tabs">
            {MODES.iter().copied().map(|(v,label)|view!{<button type="button" aria-pressed=move||(spatial.get().mode==v).to_string() on:click=move|_|{let mut n=spatial.get_untracked();n.mode=v;save(spatial,n);}>{label}</button>}).collect_view()}
        </div></fieldset>
        <label class="spatial-check"><input type="checkbox" prop:checked=move||spatial.get().dock on:change=move|ev|{let mut n=spatial.get_untracked();n.dock=event_target_checked(&ev);save(spatial,n);}/>"Dock akses cepat saat navigasi tersembunyi"</label>
        <button type="button" class="secondary" on:click=move|_|save(spatial,Spatial::default())>"Reset navigasi"</button></section>
    }
}
pub fn symbol(module: aureka_contracts::Module) -> &'static str {
    use aureka_contracts::Module::*;
    match module {
        Home => "⌂",
        Nara => "✧",
        Patients => "▤",
        Quality => "◎",
        Clinical => "✚",
        Safety => "◇",
        Risk => "△",
        Insights => "▥",
        Analytics => "▦",
        Secretariat => "▣",
        Staff => "♙",
        Settings => "⚙",
    }
}
