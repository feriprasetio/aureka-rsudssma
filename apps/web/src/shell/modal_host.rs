use crate::connected_api::{api_post, parse_year_num};
use crate::shell::icons::Icon;
use crate::shell::sidebar::{ModalSpec, ModalTier};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};

#[derive(Default, Clone)]
struct ModalDraft {
    title: String,
    unit: String,
    notes: String,
}

fn load_draft(key: &str) -> Option<ModalDraft> {
    let raw = web_sys::window()
        .and_then(|w| w.session_storage().ok().flatten())
        .and_then(|s| s.get_item(&format!("aureka_draft:{key}")).ok().flatten())?;
    let val = serde_json::from_str::<Value>(&raw).ok()?;
    Some(ModalDraft {
        title: val
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        unit: val
            .get("unit")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        notes: val
            .get("notes")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
    })
}

fn save_draft(key: &str, draft: &ModalDraft) {
    if let Some(storage) = web_sys::window().and_then(|w| w.session_storage().ok().flatten()) {
        let json = json!({
            "title": draft.title,
            "unit": draft.unit,
            "notes": draft.notes,
        })
        .to_string();
        let _ = storage.set_item(&format!("aureka_draft:{key}"), &json);
    }
}

fn clear_draft(key: &str) {
    if let Some(storage) = web_sys::window().and_then(|w| w.session_storage().ok().flatten()) {
        let _ = storage.remove_item(&format!("aureka_draft:{key}"));
    }
}

pub fn clear_all_drafts() {
    if let Some(storage) = web_sys::window().and_then(|w| w.session_storage().ok().flatten()) {
        let len = storage.length().unwrap_or(0);
        let mut keys = Vec::new();
        for idx in 0..len {
            if let Ok(Some(k)) = storage.key(idx)
                && k.starts_with("aureka_draft:")
            {
                keys.push(k);
            }
        }
        for k in keys {
            let _ = storage.remove_item(&k);
        }
    }
}

fn field_labels(draft_key: &str) -> (&'static str, &'static str, &'static str) {
    match draft_key {
        "ppk" => (
            "Judul Panduan Praktik Klinis (PPK)",
            "KSM / Spesialisasi & Kode ICD-10 (contoh: Penyakit Dalam)",
            "Ringkasan klinis & cakupan PPK",
        ),
        "risk-register" => (
            "Pernyataan Kejadian Risiko",
            "Unit / Instalasi Pemilik Risiko",
            "Penyebab, dampak & kontrol eksisting",
        ),
        "risk-mitigation" => (
            "Judul Rencana Tindak Pengendalian (RTP)",
            "Unit / Pemilik Mitigasi",
            "Rincian rencana aksi mitigasi & target",
        ),
        "oppe" | "fppe" => (
            "Nama Staf Medis / PPA",
            "Unit / KSM Tugas",
            "Catatan evaluasi kinerja & rencana pengembangan",
        ),
        "staff-directory" | "staff-team" => (
            "Nama Lengkap SDM / PIC",
            "Unit Kerja Penugasan",
            "Profesi, jabatan atau catatan penugasan",
        ),
        "diklat-students" => (
            "Nama Lengkap Mahasiswa / Peserta Didik",
            "Asal Kampus / Institusi Pendidikan",
            "Program studi, stase & catatan orientasi",
        ),
        "regulasi-sk" | "regulasi-spo" => (
            "Judul Dokumen Regulasi (SK / SPO)",
            "Unit Pemilik / Terkait",
            "Tujuan, ringkasan kebijakan & catatan revisi",
        ),
        "executive-disposisi" => (
            "Judul / Instruksi Disposisi Pimpinan",
            "Unit / Bidang Tujuan",
            "Uraian disposisi & arahan Direktur/Dewas",
        ),
        "program-rtl" => (
            "Judul Tindak Lanjut (RTL / PDSA)",
            "Unit Penanggung Jawab",
            "Rencana perbaikan (Plan) & target luaran",
        ),
        "executive-rtl" => (
            "Ringkasan Evaluasi RTL",
            "Unit / Bidang Terkait",
            "Catatan hasil evaluasi efektivitas (minimal 10 karakter)",
        ),
        _ => (
            "Judul / Nomor Referensi",
            "Unit / Instalasi Terkait",
            "Uraian / Catatan Telaah (Auto-save Draft)",
        ),
    }
}

/// 3-Tier Live Neon Pop-up Form Host with 6-state persistence flow:
/// Idle -> Validating -> Submitting -> Success + Refresh -> Error (preserving user input).
#[component]
pub fn FormModalHost(
    spec: Signal<Option<ModalSpec>>,
    open: ReadSignal<bool>,
    on_close: Callback<()>,
    #[prop(default = String::new())] api_origin: String,
    #[prop(default = String::new())] auth_token: String,
    #[prop(optional)] selected_year: Option<ReadSignal<String>>,
    #[prop(optional)] selected_unit: Option<ReadSignal<String>>,
    #[prop(optional)] on_saved: Option<Callback<String>>,
) -> impl IntoView {
    let (title_input, set_title_input) = signal(String::new());
    let (unit_input, set_unit_input) = signal(String::new());
    let (notes_input, set_notes_input) = signal(String::new());
    let (dirty, set_dirty) = signal(false);
    let (confirm_discard, set_confirm_discard) = signal(false);
    let (step, set_step) = signal(1u8);
    let (submitting, set_submitting) = signal(false);
    let (status_msg, set_status_msg) = signal(Option::<String>::None);
    let (error_msg, set_error_msg) = signal(Option::<String>::None);

    // Load auto-saved draft whenever modal opens
    Effect::new(move |_| {
        if open.get() {
            set_confirm_discard.set(false);
            set_status_msg.set(None);
            set_error_msg.set(None);
            set_submitting.set(false);
            set_step.set(1);
            let default_unit = selected_unit
                .map(|s| s.get_untracked())
                .filter(|u| !u.is_empty() && u != "Semua Unit")
                .unwrap_or_default();
            if let Some(s) = spec.get() {
                if let Some(saved) = load_draft(&s.draft_key) {
                    set_title_input.set(saved.title);
                    set_unit_input.set(if saved.unit.is_empty() {
                        default_unit
                    } else {
                        saved.unit
                    });
                    set_notes_input.set(saved.notes);
                    set_dirty.set(true);
                } else {
                    set_title_input.set(String::new());
                    set_unit_input.set(default_unit);
                    set_notes_input.set(String::new());
                    set_dirty.set(false);
                }
            }
        }
    });

    let request_close = move || {
        if submitting.get_untracked() {
            return;
        }
        let needs_guard = spec
            .get_untracked()
            .is_some_and(|s| matches!(s.tier, ModalTier::Tier2Drawer | ModalTier::Tier3Stepper));
        if needs_guard && dirty.get_untracked() {
            set_confirm_discard.set(true);
        } else {
            on_close.run(());
        }
    };

    let submit_origin = StoredValue::new(api_origin);
    let submit_token = StoredValue::new(auth_token);

    let do_submit = move || {
        let Some(cur_spec) = spec.get_untracked() else {
            return;
        };
        let title = title_input.get_untracked().trim().to_string();
        let unit = unit_input.get_untracked().trim().to_string();
        let notes = notes_input.get_untracked().trim().to_string();

        set_error_msg.set(None);
        set_status_msg.set(None);

        if title.chars().count() < 2 {
            set_error_msg.set(Some(
                "Mohon isi judul atau nama referensi terlebih dahulu (minimal 2 karakter)."
                    .to_string(),
            ));
            return;
        }
        if matches!(
            cur_spec.draft_key.as_str(),
            "executive-disposisi" | "program-rtl"
        ) && title.chars().count() < 5
        {
            set_error_msg.set(Some(
                "Judul disposisi / tindak lanjut minimal 5 karakter.".to_string(),
            ));
            return;
        }

        let year = selected_year
            .map(|y| parse_year_num(&y.get_untracked()))
            .unwrap_or(2026);
        let origin = submit_origin.get_value();
        let token = submit_token.get_value();
        let draft_key = cur_spec.draft_key.clone();

        set_submitting.set(true);
        spawn_local(async move {
            let payload = json!({
                "draft_key": draft_key,
                "title": title,
                "unit_name": unit,
                "notes": notes,
                "profile_year": year,
                "period_year": year,
                "review_period": year.to_string(),
                "specialty": unit,
                "institution": unit,
                "location": unit,
                "risk_event": title,
                "action_plan": if notes.is_empty() { title.clone() } else { notes.clone() },
                "staff_name": title,
                "display_name": title,
                "full_name": title,
                "note": if notes.len() >= 10 { notes.clone() } else { format!("{title} — {notes}") },
            });
            match api_post(&origin, &token, "/api/v1/workspaces/mutate", payload).await {
                Ok(resp) => {
                    clear_draft(&draft_key);
                    set_dirty.set(false);
                    set_submitting.set(false);
                    let msg = resp
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("Data berhasil disimpan ke Neon.")
                        .to_string();
                    set_status_msg.set(Some(msg.clone()));
                    if let Some(cb) = on_saved {
                        cb.run(msg);
                    }
                    on_close.run(());
                }
                Err(err) => {
                    // 6-state flow: preserve user input on error!
                    set_submitting.set(false);
                    set_error_msg.set(Some(err));
                }
            }
        });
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
                let (title_lbl, unit_lbl, notes_lbl) = field_labels(&draft_key);
                let tier_class = match tier {
                    ModalTier::Tier1Centered => "aureka-modal-panel aureka-modal-tier1",
                    ModalTier::Tier2Drawer => "aureka-modal-panel aureka-modal-tier2",
                    ModalTier::Tier3Stepper => "aureka-modal-panel aureka-modal-tier3",
                };
                let tier_badge = match tier {
                    ModalTier::Tier1Centered => "Form Ringkas · Live Neon",
                    ModalTier::Tier2Drawer => "Drawer · Live Neon + Auto-save Draft",
                    ModalTier::Tier3Stepper => "Evaluasi Stepper · Live Neon",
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
                            } else if (ev.ctrl_key() || ev.meta_key()) && ev.key().eq_ignore_ascii_case("s") {
                                ev.prevent_default();
                                do_submit();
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
                                        "3. Rekomendasi & Simpan"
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

                                <Show when=move || error_msg.get().is_some()>
                                    <div class="qlw-error-banner" role="alert" style="margin-bottom:12px">
                                        <span>{move || error_msg.get().unwrap_or_default()}</span>
                                    </div>
                                </Show>

                                <Show when=move || status_msg.get().is_some()>
                                    <div class="chip success" style="margin-bottom:12px">
                                        {move || status_msg.get().unwrap_or_default()}
                                    </div>
                                </Show>

                                <div class="aureka-form-grid">
                                    <label class="aureka-field">
                                        <span>{title_lbl}</span>
                                        <input
                                            type="text"
                                            placeholder="Masukkan judul, nama, atau nomor referensi…"
                                            prop:value=move || title_input.get()
                                            on:input=move |ev| {
                                                let v = event_target_value(&ev);
                                                set_title_input.set(v);
                                                set_dirty.set(true);
                                                set_error_msg.set(None);
                                            }
                                        />
                                    </label>
                                    <label class="aureka-field">
                                        <span>{unit_lbl}</span>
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
                                        <span>{notes_lbl}</span>
                                        <textarea
                                            rows=6
                                            placeholder="Tuliskan detail evaluasi, temuan, atau rencana tindak lanjut…"
                                            prop:value=move || notes_input.get()
                                            on:input=move |ev| {
                                                let v = event_target_value(&ev);
                                                set_notes_input.set(v.clone());
                                                set_dirty.set(true);
                                                if matches!(tier, ModalTier::Tier2Drawer | ModalTier::Tier3Stepper) {
                                                    save_draft(
                                                        &draft_key_save,
                                                        &ModalDraft {
                                                            title: title_input.get_untracked(),
                                                            unit: unit_input.get_untracked(),
                                                            notes: v,
                                                        },
                                                    );
                                                }
                                            }
                                        />
                                    </label>
                                </div>
                            </div>

                            <footer class="aureka-modal-footer">
                                <div style="font-size:12px;color:var(--muted)">
                                    {move || {
                                        if submitting.get() {
                                            "Menyimpan ke database Neon…"
                                        } else if dirty.get() {
                                            "Draft sesi tersimpan otomatis · Ctrl+S untuk simpan"
                                        } else {
                                            "Terhubung langsung ke Neon · Ctrl+S untuk simpan"
                                        }
                                    }}
                                </div>
                                <div style="display:flex;gap:8px">
                                    <button
                                        type="button"
                                        class="btn"
                                        disabled=move || submitting.get()
                                        on:click=move |_| request_close()
                                    >
                                        "Batal"
                                    </button>
                                    <button
                                        type="button"
                                        class="btn primary"
                                        disabled=move || submitting.get()
                                        on:click=move |_| do_submit()
                                    >
                                        {move || if submitting.get() { "Menyimpan…" } else { "Simpan ke Neon" }}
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
