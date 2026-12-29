use crate::shell::icons::Icon;
use leptos::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub struct ContextMenuAction {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub shortcut: Option<String>,
    pub danger: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContextMenuState {
    pub x: f64,
    pub y: f64,
    pub title: String,
    pub actions: Vec<ContextMenuAction>,
}

/// Anchored Popover wrapper.
#[component]
pub fn Popover(
    #[prop(into)] open: Signal<bool>,
    on_close: Callback<()>,
    #[prop(optional, into)] id: String,
    #[prop(into)] aria_label: String,
    #[prop(default = "right".to_string(), into)] align: String,
    children: ChildrenFn,
) -> impl IntoView {
    let pop_class = format!("aureka-popover aureka-popover-{align}");
    view! {
        <Show when=move || open.get()>
            <div class="aureka-popover-backdrop" on:click=move |_| on_close.run(())></div>
            <div
                id=if id.is_empty() { None } else { Some(id.clone()) }
                class=pop_class.clone()
                role="dialog"
                aria-label=aria_label.clone()
                tabindex="-1"
                on:click=move |ev| ev.stop_propagation()
                on:keydown=move |ev| {
                    if ev.key() == "Escape" {
                        on_close.run(());
                    }
                }
            >
                {children()}
            </div>
        </Show>
    }
}

/// Right-click / row-action Context Menu clamped to viewport.
#[component]
pub fn ContextMenu(
    state: ReadSignal<Option<ContextMenuState>>,
    on_close: Callback<()>,
    on_action: Callback<String>,
) -> impl IntoView {
    view! {
        <Show when=move || state.get().is_some()>
            <div
                class="aureka-popover-backdrop"
                on:click=move |_| on_close.run(())
                on:contextmenu=move |ev| {
                    ev.prevent_default();
                    on_close.run(());
                }
            ></div>
            {move || {
                let st = state.get()?;
                let (vw, vh) = web_sys::window()
                    .map(|w| {
                        let width = w.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1280.0);
                        let height = w.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(800.0);
                        (width, height)
                    })
                    .unwrap_or((1280.0, 800.0));
                let menu_w = 220.0;
                let menu_h = (st.actions.len() as f64 * 36.0) + 44.0;
                let left = st.x.min((vw - menu_w - 12.0).max(8.0)).max(8.0);
                let top = st.y.min((vh - menu_h - 12.0).max(8.0)).max(8.0);
                let style = format!("left:{left:.0}px;top:{top:.0}px");
                let aria_title = st.title.clone();
                let show_title = !st.title.is_empty();
                let title_text = st.title;
                Some(view! {
                    <div
                        class="aureka-popover aureka-context-menu"
                        style=style
                        role="menu"
                        aria-label=aria_title
                        on:click=move |ev| ev.stop_propagation()
                    >
                        {show_title.then(|| view! {
                            <div class="aureka-pop-title">{title_text}</div>
                        })}
                        {st.actions.into_iter().map(|act| {
                            let act_id = act.id.clone();
                            let danger = act.danger;
                            view! {
                                <button
                                    type="button"
                                    role="menuitem"
                                    class="aureka-pop-item"
                                    class:danger=danger
                                    on:click=move |_| {
                                        on_action.run(act_id.clone());
                                        on_close.run(());
                                    }
                                >
                                    <span class="aureka-pop-item-main">
                                        <Icon name=act.icon size=16/>
                                        <span>{act.label}</span>
                                    </span>
                                    {act.shortcut.map(|sc| view! {
                                        <kbd class="aureka-kbd">{sc}</kbd>
                                    })}
                                </button>
                            }
                        }).collect_view()}
                    </div>
                })
            }}
        </Show>
    }
}

/// Slide-over right Drawer (max-width: 480px) for row detail/edit/verification.
#[component]
pub fn Drawer(
    open: ReadSignal<bool>,
    #[prop(into)] title: String,
    #[prop(optional, into)] subtitle: String,
    on_close: Callback<()>,
    children: ChildrenFn,
) -> impl IntoView {
    view! {
        <Show when=move || open.get()>
            <div
                class="aureka-drawer-backdrop"
                on:click=move |_| on_close.run(())
            >
                <aside
                    class="aureka-drawer"
                    role="dialog"
                    aria-modal="true"
                    aria-label=title.clone()
                    on:click=move |ev| ev.stop_propagation()
                >
                    <header class="aureka-drawer-head">
                        <div class="aureka-drawer-title">
                            <h3>{title.clone()}</h3>
                            {(!subtitle.is_empty()).then(|| view! {
                                <p class="aureka-drawer-sub">{subtitle.clone()}</p>
                            })}
                        </div>
                        <button
                            type="button"
                            class="aureka-icon-btn"
                            aria-label="Tutup panel"
                            on:click=move |_| on_close.run(())
                        >
                            <Icon name="x" size=18/>
                        </button>
                    </header>
                    <div class="aureka-drawer-body">
                        {children()}
                    </div>
                </aside>
            </div>
        </Show>
    }
}

/// Centered Confirmation Modal (max-width: 420px) that morphs into a Mobile Action Sheet (<= 768px).
#[component]
pub fn ConfirmModal(
    open: ReadSignal<bool>,
    #[prop(into)] title: String,
    #[prop(into)] message: String,
    #[prop(default = "Konfirmasi".to_string(), into)] confirm_label: String,
    #[prop(default = "Batal".to_string(), into)] cancel_label: String,
    #[prop(default = false)] danger: bool,
    on_confirm: Callback<()>,
    on_cancel: Callback<()>,
) -> impl IntoView {
    view! {
        <Show when=move || open.get()>
            <div
                class="aureka-modal-backdrop"
                on:click=move |_| on_cancel.run(())
            >
                <div
                    class="aureka-confirm-modal"
                    role="alertdialog"
                    aria-modal="true"
                    aria-label=title.clone()
                    on:click=move |ev| ev.stop_propagation()
                >
                    <div class="aureka-sheet-handle" aria-hidden="true"></div>
                    <div class="aureka-confirm-body">
                        <h3>{title.clone()}</h3>
                        <p>{message.clone()}</p>
                    </div>
                    <div class="aureka-confirm-actions">
                        <button
                            type="button"
                            class="aureka-btn aureka-btn-secondary"
                            on:click=move |_| on_cancel.run(())
                        >
                            {cancel_label.clone()}
                        </button>
                        <button
                            type="button"
                            class=if danger { "aureka-btn aureka-btn-danger" } else { "aureka-btn aureka-btn-primary" }
                            on:click=move |_| on_confirm.run(())
                        >
                            {confirm_label.clone()}
                        </button>
                    </div>
                </div>
            </div>
        </Show>
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToastMessage {
    pub text: String,
    pub undo_label: Option<String>,
}

/// Bottom-right 1-line Toast with optional Undo action (auto-dismissed in 4s by caller).
#[component]
pub fn Toast(
    message: ReadSignal<Option<ToastMessage>>,
    on_dismiss: Callback<()>,
    #[prop(optional)] on_undo: Option<Callback<()>>,
) -> impl IntoView {
    view! {
        <div class="aureka-toast-region" aria-live="polite" aria-atomic="true">
            <Show when=move || message.get().is_some()>
                {move || {
                    let msg = message.get()?;
                    Some(view! {
                        <div class="aureka-toast ui-toast" role="status">
                            <span class="aureka-toast-text">{msg.text}</span>
                            {msg.undo_label.map(|lbl| {
                                let cb = on_undo;
                                view! {
                                    <button
                                        type="button"
                                        class="aureka-toast-undo"
                                        on:click=move |_| {
                                            if let Some(undo_cb) = cb {
                                                undo_cb.run(());
                                            }
                                            on_dismiss.run(());
                                        }
                                    >
                                        <Icon name="undo" size=14/>
                                        <span>{lbl}</span>
                                    </button>
                                }
                            })}
                            <button
                                type="button"
                                class="aureka-icon-btn aureka-toast-close"
                                aria-label="Tutup notifikasi"
                                on:click=move |_| on_dismiss.run(())
                            >
                                <Icon name="x" size=14/>
                            </button>
                        </div>
                    })
                }}
            </Show>
        </div>
    }
}
