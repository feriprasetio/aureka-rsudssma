use crate::shell::icons::Icon;
use leptos::prelude::*;
use web_sys::wasm_bindgen::JsCast;

#[derive(Clone, Debug, PartialEq)]
pub enum CommandAction {
    Navigate(String, Option<String>),
    SetTheme(String),
    SetMode(String),
    SetYear(String),
    SetDensity(String),
    TogglePrivacy,
    TogglePresentation,
    ToggleSidebar,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CommandItem {
    pub id: String,
    pub label: String,
    pub group: String,
    pub meta: String,
    pub icon: String,
    pub action: CommandAction,
}

/// Command Palette (Ctrl+K / Cmd+K) with instant search and full keyboard navigation (↑/↓/Enter/Esc).
#[component]
pub fn CommandPalette(
    open: ReadSignal<bool>,
    query: ReadSignal<String>,
    set_query: WriteSignal<String>,
    items: Vec<CommandItem>,
    on_close: Callback<()>,
    on_execute: Callback<CommandAction>,
) -> impl IntoView {
    let (active_index, set_active_index) = signal(0usize);
    let items_stored = StoredValue::new(items);

    let filtered = Memo::new(move |_| {
        let q = query.get().trim().to_lowercase();
        items_stored.with_value(|list| {
            list.iter()
                .filter(|item| {
                    q.is_empty()
                        || item.label.to_lowercase().contains(&q)
                        || item.group.to_lowercase().contains(&q)
                        || item.meta.to_lowercase().contains(&q)
                })
                .take(18)
                .cloned()
                .collect::<Vec<_>>()
        })
    });

    Effect::new(move |_| {
        let _ = query.get();
        set_active_index.set(0);
    });

    Effect::new(move |_| {
        if open.get()
            && let Some(el) = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.get_element_by_id("workspace-global-query"))
            && let Ok(input) = el.dyn_into::<web_sys::HtmlElement>()
        {
            let _ = input.focus();
        }
    });

    let on_keydown = move |ev: web_sys::KeyboardEvent| {
        let key = ev.key();
        let list = filtered.get_untracked();
        let len = list.len();
        match key.as_str() {
            "ArrowDown" => {
                ev.prevent_default();
                if len > 0 {
                    set_active_index.update(|idx| *idx = (*idx + 1) % len);
                }
            }
            "ArrowUp" => {
                ev.prevent_default();
                if len > 0 {
                    set_active_index
                        .update(|idx| *idx = if *idx == 0 { len - 1 } else { *idx - 1 });
                }
            }
            "Enter" => {
                ev.prevent_default();
                let idx = active_index.get_untracked();
                if let Some(item) = list.get(idx) {
                    on_execute.run(item.action.clone());
                    on_close.run(());
                }
            }
            "Escape" => {
                ev.prevent_default();
                on_close.run(());
            }
            _ => {}
        }
    };

    view! {
        <Show when=move || open.get()>
            <div
                class="aureka-modal-backdrop aureka-cmd-backdrop"
                on:click=move |_| on_close.run(())
            >
                <div
                    id="workspace-search-panel"
                    class="aureka-cmd-panel"
                    role="dialog"
                    aria-modal="true"
                    aria-label="Command Palette"
                    on:click=move |ev| ev.stop_propagation()
                    on:keydown=on_keydown
                >
                    <div class="aureka-cmd-head">
                        <Icon name="search" size=17 class="aureka-cmd-search-icon"/>
                        <input
                            id="workspace-global-query"
                            type="search"
                            class="aureka-cmd-input"
                            placeholder="Cari halaman, indikator, tema, atau aksi…"
                            autocomplete="off"
                            autofocus=true
                            prop:value=move || query.get()
                            on:input=move |ev| set_query.set(event_target_value(&ev))
                        />
                        <kbd class="aureka-kbd">"Esc"</kbd>
                    </div>
                    <div class="aureka-cmd-body workspace-search-results" role="listbox">
                        {move || {
                            let list = filtered.get();
                            if list.is_empty() {
                                return view! {
                                    <div class="aureka-cmd-empty">
                                        <Icon name="search" size=20/>
                                        <span>"Tidak ada hasil yang cocok."</span>
                                    </div>
                                }.into_any();
                            }
                            view! {
                                <div class="aureka-cmd-list">
                                    {list.into_iter().enumerate().map(|(idx, item)| {
                                        let action = item.action.clone();
                                        let href = match &item.action {
                                            CommandAction::Navigate(slug, Some(id)) => format!("#/{slug}/{id}"),
                                            CommandAction::Navigate(slug, None) => format!("#/{slug}"),
                                            _ => "#".to_string(),
                                        };
                                        view! {
                                            <a
                                                href=href
                                                role="option"
                                                class="aureka-cmd-item"
                                                class:active=move || active_index.get() == idx
                                                aria-selected=move || (active_index.get() == idx).to_string()
                                                on:mouseenter=move |_| set_active_index.set(idx)
                                                on:click=move |ev| {
                                                    ev.prevent_default();
                                                    on_execute.run(action.clone());
                                                    on_close.run(());
                                                }
                                            >
                                                <span class="aureka-cmd-item-left">
                                                    <Icon name=item.icon size=16/>
                                                    <span class="aureka-cmd-item-text">
                                                        <strong>{item.label}</strong>
                                                        <span class="aureka-cmd-item-group">{item.group}</span>
                                                    </span>
                                                </span>
                                                <span class="aureka-cmd-item-meta">{item.meta}</span>
                                            </a>
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any()
                        }}
                    </div>
                    <div class="aureka-cmd-foot" aria-hidden="true">
                        <span><kbd class="aureka-kbd">"↑↓"</kbd>" Navigasi"</span>
                        <span><kbd class="aureka-kbd">"↵"</kbd>" Buka"</span>
                        <span><kbd class="aureka-kbd">"Esc"</kbd>" Tutup"</span>
                    </div>
                </div>
            </div>
        </Show>
    }
}
