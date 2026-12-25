use crate::shell::icons::Icon;
use crate::shell::sidebar::{ModalSpec, ModalTier};
use leptos::prelude::*;

fn load_draft(key: &str) -> String {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(&format!("aureka_draft:{key}")).ok().flatten())
        .unwrap_or_default()
}

fn save_draft(key: &str, value: &str) {
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = storage.set_item(&format!("aureka_draft:{key}"), value);
    }
}

fn clear_draft(key: &str) {
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = storage.remove_item(&format!("aureka_draft:{key}"));
    }
}

/// 3-Tier Pop-up Form Host:
/// - Tier 1: Centered Modal (max-w-2xl)
/// - Tier 2: Slide-over Drawer (50%–65% viewport) + unsaved guard + auto-save draft
/// - Tier 3: Wide/Full-screen Modal with Stepper (85%–95% viewport) + unsaved guard + auto-save draft
#[component]
pub fn FormModalHost(
    spec: Signal<Option<ModalSpec>>,
    open: ReadSignal<bool>,
    on_close: Callback<()>,
) -> impl IntoView {
    let (title_input, set_title_input) = signal(String::new());
    let (unit_input, set_unit_input) = signal(String::new());
    let (notes_input, set_notes_input) = signal(String::new());
    let (dirty, set_dirty) = signal(false);
    let (confirm_discard, set_confirm_discard) = signal(false);
    let (step, set_step) = signal(1u8);
    let (status_msg, set_status_msg) = signal(Option::<String>::None);

    // Load auto-saved draft whenever modal opens
    Effect::new(move |_| {
        if open.get() {
            set_confirm_discard.set(false);
            set_status_msg.set(None);
            set_step.set(1);
            if let Some(s) = spec.get() {
                let saved = load_draft(&s.draft_key);
                if !saved.is_empty() {
                    set_notes_input.set(saved);
                    set_dirty.set(true);
                } else {
                    set_title_input.set(String::new());
                    set_unit_input.set(String::new());
                    set_notes_input.set(String::new());
                    set_dirty.set(false);
                }
            }
        }
    });

    let request_close = move || {
        let needs_guard = spec
            .get_untracked()
            .is_some_and(|s| matches!(s.tier, ModalTier::Tier2Drawer | ModalTier::Tier3Stepper));
        if needs_guard && dirty.get_untracked() {
            set_confirm_discard.set(true);
        } else {
            on_close.run(());
        }
    };

    view! {
        <Show when=move || open.get() && spec.get().is_some()>
            {move || {
                let Some(s) = spec.get() else {
                    return ().into_any();
                };
                let tier = s.tier;
                let draft_key = s.draft_key.clone();
                let draft_key_save = draft_key.clone();
                let draft_key_submit = draft_key.clone();
                let tier_class = match tier {
                    ModalTier::Tier1Centered => "aureka-modal-panel aureka-modal-tier1",
                    ModalTier::Tier2Drawer => "aureka-modal-panel aureka-modal-tier2",
                    ModalTier::Tier3Stepper => "aureka-modal-panel aureka-modal-tier3",
                };
                let tier_badge = match tier {
                    ModalTier::Tier1Centered => "Form Ringkas",
                    ModalTier::Tier2Drawer => "Drawer · Auto-save Draft",
                    ModalTier::Tier3Stepper => "Evaluasi Stepper · Auto-save Draft",
                };

                view! {
                    <div
                        class="aureka-modal-backdrop"
                        role="dialog"
                        aria-modal="true"
                        aria-label=s.modal_title.clone()
                        on:click=move |_| request_close()
                        on:keydown=move |ev: web_sys::KeyboardEvent| {
                            if ev.key() == "Escape" {
                                ev.prevent_default();
                                request_close();
                            }
                        }
                    >
                        <div
                            class=tier_class
                            on:click=move |ev| ev.stop_propagation()
                        >
                            <header class="aureka-modal-header">
                                <div>
                                    <h3 style="margin:0;font-size:16px">{s.modal_title.clone()}</h3>
                                    <span class="chip info" style="margin-top:4px;display:inline-flex">{tier_badge}</span>
                                </div>
                                <button
                                    type="button"
                                    class="aureka-icon-btn"
                                    aria-label="Tutup formulir"
                                    on:click=move |_| request_close()
                                >
                                    <Icon name="x" size=18/>
                                </button>
                            </header>

                            <Show when=move || tier == ModalTier::Tier3Stepper>
                                <div class="aureka-stepper" role="tablist" aria-label="Tahap formulir">
                                    <button
                                        type="button"
                                        class="aureka-step"
                                        class:active=move || step.get() == 1
                                        on:click=move |_| set_step.set(1)
                                    >
                                        "1. Identitas & Konteks"
                                    </button>
                                    <button
                                        type="button"
                                        class="aureka-step"
                                        class:active=move || step.get() == 2
                                        on:click=move |_| set_step.set(2)
                                    >
                                        "2. Penilaian & Telaah"
                                    </button>
                                    <button
                                        type="button"
                                        class="aureka-step"
                                        class:active=move || step.get() == 3
                                        on:click=move |_| set_step.set(3)
                                    >
                                        "3. Rekomendasi & Konfirmasi"
                                    </button>
                                </div>
                            </Show>

                            <div class="aureka-modal-body">
                                <Show when=move || confirm_discard.get()>
                                    <div class="aureka-unsaved-banner" role="alert">
                                        <span>"Ada perubahan belum disimpan. Draft tersimpan otomatis di perangkat ini."</span>
                                        <div style="display:flex;gap:8px">
                                            <button
                                                type="button"
                                                class="btn"
                                                on:click=move |_| set_confirm_discard.set(false)
                                            >
                                                "Lanjutkan Mengisi"
                                            </button>
                                            <button
                                                type="button"
                                                class="btn primary"
                                                on:click=move |_| {
                                                    if let Some(cur) = spec.get_untracked() {
                                                        clear_draft(&cur.draft_key);
                                                    }
                                                    set_dirty.set(false);
                                                    set_confirm_discard.set(false);
                                                    on_close.run(());
                                                }
                                            >
                                                "Buang & Tutup"
                                            </button>
                                        </div>
                                    </div>
                                </Show>

                                <Show when=move || status_msg.get().is_some()>
                                    <div class="chip success" style="margin-bottom:12px">
                                        {move || status_msg.get().unwrap_or_default()}
                                    </div>
                                </Show>

                                <div class="aureka-form-grid">
                                    <label class="aureka-field">
                                        <span>"Judul / Nomor Referensi"</span>
                                        <input
                                            type="text"
                                            placeholder="Masukkan judul atau nomor dokumen/kasus…"
                                            prop:value=move || title_input.get()
                                            on:input=move |ev| {
                                                let v = event_target_value(&ev);
                                                set_title_input.set(v);
                                                set_dirty.set(true);
                                            }
                                        />
                                    </label>
                                    <label class="aureka-field">
                                        <span>"Unit / Instalasi Terkait"</span>
                                        <input
                                            type="text"
                                            placeholder="Contoh: IGD, Rawat Inap, Komite Medik…"
                                            prop:value=move || unit_input.get()
                                            on:input=move |ev| {
                                                let v = event_target_value(&ev);
                                                set_unit_input.set(v);
                                                set_dirty.set(true);
                                            }
                                        />
                                    </label>
                                    <label class="aureka-field" style="grid-column:1 / -1">
                                        <span>"Uraian / Catatan Telaah (Auto-save Draft)"</span>
                                        <textarea
                                            rows=6
                                            placeholder="Tuliskan detail evaluasi, temuan, atau tindak lanjut…"
                                            prop:value=move || notes_input.get()
                                            on:input=move |ev| {
                                                let v = event_target_value(&ev);
                                                set_notes_input.set(v.clone());
                                                set_dirty.set(true);
                                                if matches!(tier, ModalTier::Tier2Drawer | ModalTier::Tier3Stepper) {
                                                    save_draft(&draft_key_save, &v);
                                                }
                                            }
                                        />
                                    </label>
                                </div>
                            </div>

                            <footer class="aureka-modal-footer">
                                <div style="font-size:12px;color:var(--muted)">
                                    {move || if dirty.get() { "Draft tersimpan otomatis" } else { "Siap diisi" }}
                                </div>
                                <div style="display:flex;gap:8px">
                                    <button
                                        type="button"
                                        class="btn"
                                        on:click=move |_| request_close()
                                    >
                                        "Batal"
                                    </button>
                                    <button
                                        type="button"
                                        class="btn primary"
                                        on:click=move |_| {
                                            clear_draft(&draft_key_submit);
                                            set_dirty.set(false);
                                            set_status_msg.set(Some("Data tersimpan (status DRAFT/tersinkron).".to_string()));
                                            on_close.run(());
                                        }
                                    >
                                        "Simpan"
                                    </button>
                                </div>
                            </footer>
                        </div>
                    </div>
                }
                .into_any()
            }}
        </Show>
    }
}
