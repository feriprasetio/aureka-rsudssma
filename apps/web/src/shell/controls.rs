use crate::shell::icons::Icon;
use leptos::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
    pub dot_class: Option<String>,
}

/// Custom Native Select dropdown: status dot + label + rotating chevron + checkmark + Esc close.
#[component]
pub fn NativeSelect(
    #[prop(optional, into)] id: String,
    #[prop(into)] aria_label: String,
    options: Vec<SelectOption>,
    value: ReadSignal<String>,
    on_change: Callback<String>,
) -> impl IntoView {
    let (open, set_open) = signal(false);
    let opts_for_label = options.clone();

    let current_option = move || {
        let cur = value.get();
        opts_for_label
            .iter()
            .find(|o| o.value == cur)
            .cloned()
            .unwrap_or_else(|| SelectOption {
                value: cur.clone(),
                label: cur,
                dot_class: None,
            })
    };

    view! {
        <div
            class="aureka-select-wrap"
            class:open=move || open.get()
            on:keydown=move |ev| {
                if ev.key() == "Escape" && open.get() {
                    ev.stop_propagation();
                    set_open.set(false);
                }
            }
        >
            <button
                type="button"
                id=if id.is_empty() { None } else { Some(id) }
                class="aureka-select-trigger"
                aria-label=aria_label
                aria-haspopup="listbox"
                aria-expanded=move || open.get().to_string()
                on:click=move |ev| {
                    ev.stop_propagation();
                    set_open.update(|v| *v = !*v);
                }
            >
                {move || {
                    let opt = current_option();
                    view! {
                        <span class="aureka-select-value">
                            {opt.dot_class.map(|dc| view! { <span class=format!("aureka-status-dot {dc}") aria-hidden="true"></span> })}
                            <span class="aureka-select-label">{opt.label}</span>
                        </span>
                    }
                }}
                <span class="aureka-select-chevron">
                    <Icon name="chevron-down" size=16/>
                </span>
            </button>

            <Show when=move || open.get()>
                <div class="aureka-popover-backdrop" on:click=move |_| set_open.set(false)></div>
                <div class="aureka-popover aureka-select-menu" role="listbox">
                    {options.iter().map(|opt| {
                        let v_click = opt.value.clone();
                        let v_active = opt.value.clone();
                        let v_selected = opt.value.clone();
                        let label = opt.label.clone();
                        let dot = opt.dot_class.clone();
                        view! {
                            <button
                                type="button"
                                role="option"
                                class="aureka-pop-item"
                                class:active=move || value.get() == v_active
                                aria-selected=move || (value.get() == v_selected).to_string()
                                on:click=move |_| {
                                    on_change.run(v_click.clone());
                                    set_open.set(false);
                                }
                            >
                                <span class="aureka-pop-item-main">
                                    {dot.map(|dc| view! { <span class=format!("aureka-status-dot {dc}") aria-hidden="true"></span> })}
                                    <span>{label}</span>
                                </span>
                                <span class="aureka-pop-check">
                                    <Icon name="check" size=15/>
                                </span>
                            </button>
                        }
                    }).collect_view()}
                </div>
            </Show>
        </div>
    }
}

/// Native iOS/macOS pill Toggle Switch (38x22px).
#[component]
pub fn ToggleSwitch(
    #[prop(into)] label: String,
    #[prop(optional, into)] description: String,
    checked: ReadSignal<bool>,
    on_toggle: Callback<bool>,
) -> impl IntoView {
    view! {
        <label class="aureka-toggle-row">
            <span class="aureka-toggle-text">
                <span class="aureka-toggle-label">{label}</span>
                {(!description.is_empty()).then(|| view! {
                    <span class="aureka-toggle-desc">{description}</span>
                })}
            </span>
            <button
                type="button"
                role="switch"
                class="aureka-toggle"
                class:checked=move || checked.get()
                aria-checked=move || checked.get().to_string()
                on:click=move |_| on_toggle.run(!checked.get_untracked())
            >
                <span class="aureka-toggle-thumb" aria-hidden="true"></span>
            </button>
        </label>
    }
}
