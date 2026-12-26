//! Shared Split-Pane Live Design System (Opsi 3) for AUREKA RSUD SSMA.
//! Reusable across Indikator Mutu, Keselamatan Pasien / IKP, Manajemen Risiko, Clinical Pathway,
//! and Wave 2 modules. Uses 100% semantic CSS custom properties compatible with Alkadrie,
//! Minimalis, and Modern palettes.
use leptos::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub struct KpiItem {
    pub label: String,
    pub value: String,
    pub sub: String,
    pub tone: &'static str, // "default" | "ok" | "warn" | "bad"
}

impl KpiItem {
    pub fn new(
        label: impl Into<String>,
        value: impl Into<String>,
        sub: impl Into<String>,
        tone: &'static str,
    ) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            sub: sub.into(),
            tone,
        }
    }
}

/// 1-row modern command header with SVG icon, title, live sync dot, optional controls, and primary CTA.
#[component]
pub fn WorkspaceCommandHeader(
    title: String,
    sync_meta: Signal<String>,
    #[prop(optional)] has_error: Option<Signal<bool>>,
    cta_label: String,
    on_cta: Callback<()>,
    #[prop(optional)] on_reload: Option<Callback<()>>,
    #[prop(optional)] on_export_csv: Option<Callback<()>>,
    #[prop(optional)] controls: Option<Children>,
) -> impl IntoView {
    let err_sig = has_error.unwrap_or_else(|| Signal::derive(|| false));
    view! {
        <header class="qlw-cmd-header">
            <div class="qlw-cmd-title">
                <span class="qlw-cmd-icon" aria-hidden="true">
                    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <rect x="3" y="4" width="18" height="16" rx="2" />
                        <line x1="7" y1="9" x2="17" y2="9" />
                        <line x1="7" y1="13" x2="13" y2="13" />
                        <line x1="7" y1="17" x2="11" y2="17" />
                    </svg>
                </span>
                <div class="qlw-cmd-copy">
                    <h2 class="qlw-h2">{title}</h2>
                    <div class="qlw-sync-meta">
                        <span
                            class=move || if err_sig.get() { "qlw-live-dot is-err" } else { "qlw-live-dot" }
                            aria-hidden="true"
                        ></span>
                        <span>{move || sync_meta.get()}</span>
                    </div>
                </div>
            </div>

            <div class="qlw-cmd-actions">
                {controls.map(|c| c())}
                {on_reload.map(|cb| view! {
                    <button
                        type="button"
                        class="qlw-btn qlw-btn-outline"
                        on:click=move |_| cb.run(())
                    >
                        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <polyline points="23 4 23 10 17 10" />
                            <path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10" />
                        </svg>
                        <span>"Muat Ulang"</span>
                    </button>
                })}
                {on_export_csv.map(|cb| view! {
                    <button
                        type="button"
                        class="qlw-btn qlw-btn-outline"
                        on:click=move |_| cb.run(())
                    >
                        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
                            <polyline points="7 10 12 15 17 10" />
                            <line x1="12" y1="15" x2="12" y2="3" />
                        </svg>
                        <span>"Ekspor CSV"</span>
                    </button>
                })}
                <button
                    type="button"
                    class="qlw-btn qlw-btn-primary qlw-edit-only"
                    on:click=move |_| on_cta.run(())
                >
                    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <line x1="12" y1="5" x2="12" y2="19" />
                        <line x1="5" y1="12" x2="19" y2="12" />
                    </svg>
                    <span>{cta_label.trim_start_matches('+').trim().to_string()}</span>
                </button>
            </div>
        </header>
    }
}

/// Responsive 4-card KPI strip with tabular-nums.
#[component]
pub fn KpiStrip(items: Signal<Vec<KpiItem>>) -> impl IntoView {
    view! {
        <section class="qlw-kpi-strip" aria-label="Ringkasan KPI">
            {move || {
                items
                    .get()
                    .into_iter()
                    .map(|item| {
                        let cls = match item.tone {
                            "ok" => "qlw-kpi-value is-ok",
                            "warn" | "bad" => "qlw-kpi-value is-warn",
                            _ => "qlw-kpi-value",
                        };
                        view! {
                            <article class="qlw-kpi-card">
                                <span class="qlw-kpi-label">{item.label}</span>
                                <strong class=cls>{item.value}</strong>
                                <span class="qlw-kpi-sub">{item.sub}</span>
                            </article>
                        }
                    })
                    .collect_view()
            }}
        </section>
    }
}

/// 70% Left / 30% Right Sticky Split-Pane layout with Segmented Tab Switcher on the right pane.
#[component]
pub fn SplitPaneLayout(
    right_tab: ReadSignal<String>,
    set_right_tab: WriteSignal<String>,
    live_tab_label: String,
    detail_tab_label: String,
    left: Children,
    right_live: ChildrenFn,
    right_detail: ChildrenFn,
) -> impl IntoView {
    view! {
        <div class="qlw-split-pane">
            <section class="qlw-pane-left">
                {left()}
            </section>
            <aside class="qlw-pane-right">
                <div class="qlw-segmented" role="tablist">
                    <button
                        type="button"
                        role="tab"
                        class=move || if right_tab.get() == "live" { "qlw-seg-btn is-active" } else { "qlw-seg-btn" }
                        on:click=move |_| set_right_tab.set("live".to_string())
                    >{live_tab_label}</button>
                    <button
                        type="button"
                        role="tab"
                        class=move || if right_tab.get() == "detail" { "qlw-seg-btn is-active" } else { "qlw-seg-btn" }
                        on:click=move |_| set_right_tab.set("detail".to_string())
                    >{detail_tab_label}</button>
                </div>
                {move || {
                    if right_tab.get() == "detail" {
                        right_detail().into_any()
                    } else {
                        right_live().into_any()
                    }
                }}
            </aside>
        </div>
    }
}

/// Glass-backdrop 3-Tier Pop-Up Modal with sticky header, scrollable body, and Escape support.
#[component]
pub fn ThreeTierModal(
    open: ReadSignal<bool>,
    title: Signal<String>,
    subtitle: Signal<String>,
    on_close: Callback<()>,
    children: ChildrenFn,
) -> impl IntoView {
    view! {
        {move || open.get().then(|| {
            let body = children();
            view! {
                <div
                    class="qlw-modal-backdrop"
                    role="dialog"
                    aria-modal="true"
                    on:click=move |_| on_close.run(())
                    on:keydown=move |ev| {
                        if ev.key() == "Escape" {
                            on_close.run(());
                        }
                    }
                >
                    <div class="qlw-modal" on:click=move |ev| ev.stop_propagation()>
                        <header class="qlw-modal-header">
                            <div>
                                <h3>{move || title.get()}</h3>
                                <p class="qlw-modal-sub">{move || subtitle.get()}</p>
                            </div>
                            <button
                                type="button"
                                class="qlw-modal-close"
                                aria-label="Tutup modal"
                                on:click=move |_| on_close.run(())
                            >"×"</button>
                        </header>
                        <div class="qlw-modal-body">
                            {body}
                        </div>
                    </div>
                </div>
            }
        })}
    }
}

/// Separate confirmation dialog before deleting a row.
#[component]
pub fn ConfirmDeleteDialog(
    open: Signal<bool>,
    title: String,
    message: String,
    on_cancel: Callback<()>,
    on_confirm: Callback<()>,
) -> impl IntoView {
    view! {
        {move || open.get().then(|| {
            let t = title.clone();
            let m = message.clone();
            view! {
                <div
                    class="qlw-modal-backdrop"
                    role="dialog"
                    aria-modal="true"
                    on:click=move |_| on_cancel.run(())
                >
                    <div class="qlw-modal qlw-modal-sm" on:click=move |ev| ev.stop_propagation()>
                        <header class="qlw-modal-header">
                            <h3>{t}</h3>
                            <button
                                type="button"
                                class="qlw-modal-close"
                                on:click=move |_| on_cancel.run(())
                            >"×"</button>
                        </header>
                        <div class="qlw-modal-body">
                            <p>{m}</p>
                        </div>
                        <footer class="qlw-modal-footer">
                            <button
                                type="button"
                                class="qlw-btn qlw-btn-outline"
                                on:click=move |_| on_cancel.run(())
                            >"Batal"</button>
                            <button
                                type="button"
                                class="qlw-btn qlw-btn-danger"
                                on:click=move |_| on_confirm.run(())
                            >"Ya, Hapus"</button>
                        </footer>
                    </div>
                </div>
            }
        })}
    }
}
