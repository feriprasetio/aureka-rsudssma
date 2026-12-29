//! Pilar 6: Pusat Komunikasi Terpadu (Pengumuman Resmi + Read Receipts,
//! Undangan Rapat Resmi + RSVP 1-Klik, dan Chat 2 Arah Berpelindung PHI).
use crate::connected_api::{api_post, num_field, str_field, str_raw};
use crate::shell::icons::Icon;
use aureka_engine::phi_redactor::detect_phi_warnings;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};

#[component]
pub fn CommsDrawer(
    open: ReadSignal<bool>,
    on_close: Callback<()>,
    api_origin: String,
    auth_token: String,
    rooms: Signal<Vec<(i64, String)>>,
    set_unread_count: WriteSignal<usize>,
    set_chat_unread_count: WriteSignal<usize>,
    requested_tab: ReadSignal<String>,
) -> impl IntoView {
    let (active_tab, set_active_tab) = signal("announcements".to_string());
    Effect::new(move |_| {
        let req = requested_tab.get();
        if !req.is_empty() {
            set_active_tab.set(req);
        }
    });
    let (inbox, set_inbox) = signal(Value::Null);
    let (loading, set_loading) = signal(false);
    let (err_msg, set_err_msg) = signal(Option::<String>::None);
    let (notice, set_notice) = signal(Option::<String>::None);
    let (tick, set_tick) = signal(0u64);

    // Announcement composer state (Admin/PMKP)
    let (show_announce_form, set_show_announce_form) = signal(false);
    let (ann_subject, set_ann_subject) = signal(String::new());
    let (ann_body, set_ann_body) = signal(String::new());
    let (ann_scope, set_ann_scope) = signal("all".to_string());
    let (ann_target, set_ann_target) = signal(String::new());
    let (ann_priority, set_ann_priority) = signal("normal".to_string());
    let (ann_busy, set_ann_busy) = signal(false);

    // Read receipt viewer state
    let (receipt_data, set_receipt_data) = signal(Option::<Value>::None);
    let (receipt_conv_id, set_receipt_conv_id) = signal(String::new());

    // RSVP note per drawer
    let (rsvp_note, set_rsvp_note) = signal(String::new());
    let (rsvp_busy, set_rsvp_busy) = signal(false);

    // 2-way chat state
    let (selected_conv_id, set_selected_conv_id) = signal(String::new());
    let (chat_subject, set_chat_subject) = signal(String::new());
    let (chat_body, set_chat_body) = signal(String::new());
    let (chat_confirm_redact, set_chat_confirm_redact) = signal(false);
    let (chat_busy, set_chat_busy) = signal(false);

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    // Initial load (for header bell unread badge) + refresh whenever drawer opens or tick bumps
    Effect::new(move |_| {
        let _is_open = open.get();
        let _t = tick.get();
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        if token.trim().is_empty() {
            return;
        }
        set_loading.set(true);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/comms/inbox",
                json!({ "filter": "all" }),
            )
            .await
            {
                Ok(val) => {
                    let unread =
                        usize::try_from(num_field(&val, "unread_count").max(0)).unwrap_or(0);
                    let chat_unread = val
                        .get("chats")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter(|c| {
                                    !c.get("is_read").and_then(Value::as_bool).unwrap_or(true)
                                })
                                .count()
                        })
                        .unwrap_or(0);
                    set_unread_count.set(unread.saturating_sub(chat_unread));
                    set_chat_unread_count.set(chat_unread);
                    set_inbox.set(val);
                    set_loading.set(false);
                }
                Err(e) => {
                    if open.get_untracked() {
                        set_err_msg.set(Some(e));
                    }
                    set_loading.set(false);
                }
            }
        });
    });

    let mark_all_read = move |_| {
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        spawn_local(async move {
            if api_post(
                &origin,
                &token,
                "/api/v1/comms/mark-read",
                json!({ "mark_all": true }),
            )
            .await
            .is_ok()
            {
                set_notice.set(Some(
                    "Seluruh pengumuman & pesan ditandai sudah dibaca.".to_string(),
                ));
                set_tick.update(|t| *t += 1);
            }
        });
    };

    let submit_announcement = move |_| {
        let subj = ann_subject.get_untracked().trim().to_string();
        let body = ann_body.get_untracked().trim().to_string();
        if subj.is_empty() || body.len() < 3 {
            set_err_msg.set(Some("Judul dan isi pengumuman wajib diisi.".to_string()));
            return;
        }
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let scope = ann_scope.get_untracked();
        let target = ann_target.get_untracked();
        let prio = ann_priority.get_untracked();
        set_ann_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/comms/announce",
                json!({
                    "subject": subj,
                    "body": body,
                    "scope": scope,
                    "target_value": target,
                    "priority": prio
                }),
            )
            .await
            {
                Ok(v) => {
                    set_ann_busy.set(false);
                    set_ann_subject.set(String::new());
                    set_ann_body.set(String::new());
                    set_show_announce_form.set(false);
                    set_notice.set(Some(str_field(&v, "message")));
                    set_tick.update(|t| *t += 1);
                }
                Err(e) => {
                    set_ann_busy.set(false);
                    set_err_msg.set(Some(e));
                }
            }
        });
    };

    let send_chat = move |_| {
        let body = chat_body.get_untracked().trim().to_string();
        if body.is_empty() {
            return;
        }
        let warnings = detect_phi_warnings(&body);
        let confirmed = chat_confirm_redact.get_untracked();
        if !warnings.is_empty() && !confirmed {
            set_err_msg.set(Some(format!(
                "Terdeteksi pola sensitif ({}). Centang konfirmasi redaksi otomatis sebelum mengirim.",
                warnings.join(", ")
            )));
            return;
        }
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        let cid = selected_conv_id.get_untracked();
        let subj = chat_subject.get_untracked().trim().to_string();
        set_chat_busy.set(true);
        set_err_msg.set(None);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/comms/message",
                json!({
                    "conversation_id": cid,
                    "subject": if subj.is_empty() { "Koordinasi Unit & Sekretariat".to_string() } else { subj },
                    "body": body,
                    "redaction_confirmed": confirmed
                }),
            )
            .await
            {
                Ok(v) => {
                    set_chat_busy.set(false);
                    set_chat_body.set(String::new());
                    set_chat_confirm_redact.set(false);
                    let next_cid = str_raw(&v, "conversation_id");
                    if !next_cid.is_empty() {
                        set_selected_conv_id.set(next_cid);
                    }
                    set_notice.set(Some(if v["redacted"].as_bool().unwrap_or(false) {
                        "Pesan terkirim dengan redaksi PHI otomatis.".to_string()
                    } else {
                        "Pesan terkirim.".to_string()
                    }));
                    set_tick.update(|t| *t += 1);
                }
                Err(e) => {
                    set_chat_busy.set(false);
                    set_err_msg.set(Some(e));
                }
            }
        });
    };

    let live_phi_warnings = Memo::new(move |_| detect_phi_warnings(&chat_body.get()));

    view! {
        <Show when=move || open.get()>
            <div class="w3-drawer-backdrop" on:click=move |_| on_close.run(())>
                <aside
                    class="w3-drawer-panel"
                    role="dialog"
                    aria-modal="true"
                    aria-label="Pusat Komunikasi, Pengumuman & Undangan Resmi"
                    on:click=move |ev| ev.stop_propagation()
                >
                    <header class="w3-drawer-head">
                        <div>
                            <h3 class="w3-drawer-title">"Pusat Komunikasi & Inbox"</h3>
                            <p class="hint" style="margin:2px 0 0">
                                "Pengumuman resmi, undangan rapat RSVP, dan chat 2 arah berpelindung HIPAA."
                            </p>
                        </div>
                        <div class="w3-drawer-head-actions">
                            <button type="button" class="qlw-btn qlw-btn-outline" on:click=mark_all_read>
                                "Tandai Dibaca"
                            </button>
                            <button
                                type="button"
                                class="aureka-icon-btn"
                                aria-label="Tutup pusat komunikasi"
                                on:click=move |_| on_close.run(())
                            >
                                <Icon name="x" size=18/>
                            </button>
                        </div>
                    </header>

                    <nav class="portal-tabs" role="tablist" aria-label="Kanal komunikasi">
                        <button
                            type="button"
                            role="tab"
                            aria-pressed=move || (active_tab.get() == "announcements").to_string()
                            on:click=move |_| set_active_tab.set("announcements".to_string())
                        >
                            {move || format!("Pengumuman ({})", num_field(&inbox.get(), "unread_announcements"))}
                        </button>
                        <button
                            type="button"
                            role="tab"
                            aria-pressed=move || (active_tab.get() == "invitations").to_string()
                            on:click=move |_| set_active_tab.set("invitations".to_string())
                        >
                            {move || format!("Undangan Rapat ({})", num_field(&inbox.get(), "pending_invitations"))}
                        </button>
                        <button
                            type="button"
                            role="tab"
                            aria-pressed=move || (active_tab.get() == "chats").to_string()
                            on:click=move |_| set_active_tab.set("chats".to_string())
                        >
                            {move || format!("Chat & Helpdesk ({})", num_field(&inbox.get(), "unread_chats"))}
                        </button>
                    </nav>

                    {move || err_msg.get().map(|e| view! { <div class="qlw-error-banner" role="alert"><span>{e}</span></div> })}
                    {move || notice.get().map(|n| view! { <div class="chip success">{n}</div> })}

                    <div class="w3-drawer-body">
                        {move || {
                            if loading.get() && inbox.get().is_null() {
                                return view! { <div class="empty-state"><p>"Memuat kotak masuk dari server…"</p></div> }.into_any();
                            }
                            let data = inbox.get();
                            let can_broadcast = data["can_broadcast"].as_bool().unwrap_or(false);

                            match active_tab.get().as_str() {
                                "announcements" => {
                                    let list = data["announcements"].as_array().cloned().unwrap_or_default();
                                    view! {
                                        <div class="w3-stack">
                                            {can_broadcast.then(|| view! {
                                                <div class="w3-action-row">
                                                    <button
                                                        type="button"
                                                        class="btn primary"
                                                        on:click=move |_| set_show_announce_form.update(|v| *v = !*v)
                                                    >
                                                        {move || if show_announce_form.get() { "Tutup Form Pengumuman" } else { "+ Buat Pengumuman Resmi" }}
                                                    </button>
                                                    <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_tick.update(|t| *t += 1)>"Muat Ulang"</button>
                                                </div>
                                            })}

                                            <Show when=move || show_announce_form.get()>
                                                <div class="pe-sub-card">
                                                    <h4>"Kirim Broadcast Pengumuman Resmi"</h4>
                                                    <label class="aureka-field">
                                                        <span>"Judul Pengumuman"</span>
                                                        <input type="text" placeholder="Contoh: Pengingat Batas Validasi Bulanan Tanggal 5" prop:value=move || ann_subject.get() on:input=move |ev| set_ann_subject.set(event_target_value(&ev)) />
                                                    </label>
                                                    <div class="aureka-form-grid">
                                                        <label class="aureka-field">
                                                            <span>"Target Penerima"</span>
                                                            <select prop:value=move || ann_scope.get() on:change=move |ev| set_ann_scope.set(event_target_value(&ev))>
                                                                <option value="all">"Semua Pengguna Aktif"</option>
                                                                <option value="role">"Per Peran (PIC / PMKP / DIREKTUR)"</option>
                                                                <option value="room">"Per Unit / Ruangan"</option>
                                                            </select>
                                                        </label>
                                                        <label class="aureka-field">
                                                            <span>"Prioritas"</span>
                                                            <select prop:value=move || ann_priority.get() on:change=move |ev| set_ann_priority.set(event_target_value(&ev))>
                                                                <option value="normal">"Normal"</option>
                                                                <option value="important">"Penting"</option>
                                                                <option value="urgent">"Mendesak / Eskalasi"</option>
                                                            </select>
                                                        </label>
                                                    </div>
                                                    {move || match ann_scope.get().as_str() {
                                                        "role" => view! {
                                                            <label class="aureka-field">
                                                                <span>"Pilih Peran Target"</span>
                                                                <select prop:value=move || ann_target.get() on:change=move |ev| set_ann_target.set(event_target_value(&ev))>
                                                                    <option value="PIC">"PIC Unit"</option>
                                                                    <option value="VALIDATOR">"Validator Mutu"</option>
                                                                    <option value="PMKP">"Komite PMKP"</option>
                                                                    <option value="KABID">"Kepala Bidang"</option>
                                                                    <option value="DIREKTUR">"Direktur"</option>
                                                                    <option value="DEWAN_PENGAWAS">"Dewan Pengawas"</option>
                                                                </select>
                                                            </label>
                                                        }.into_any(),
                                                        "room" => view! {
                                                            <label class="aureka-field">
                                                                <span>"Pilih Unit Kerja Target"</span>
                                                                <select prop:value=move || ann_target.get() on:change=move |ev| set_ann_target.set(event_target_value(&ev))>
                                                                    <option value="">"— Pilih Unit —"</option>
                                                                    {rooms.get().into_iter().map(|(id, name)| {
                                                                        view! { <option value=id.to_string()>{name}</option> }
                                                                    }).collect_view()}
                                                                </select>
                                                            </label>
                                                        }.into_any(),
                                                        _ => ().into_any(),
                                                    }}
                                                    <label class="aureka-field">
                                                        <span>"Isi Pengumuman Resmi"</span>
                                                        <textarea rows=4 maxlength="4000" placeholder="Tuliskan instruksi atau pengumuman resmi (bebas identitas pasien)..." prop:value=move || ann_body.get() on:input=move |ev| set_ann_body.set(event_target_value(&ev)) />
                                                    </label>
                                                    <button type="button" class="btn primary" disabled=move || ann_busy.get() on:click=submit_announcement>
                                                        {move || if ann_busy.get() { "Mengirim..." } else { "Kirim Pengumuman Resmi" }}
                                                    </button>
                                                </div>
                                            </Show>

                                            {if list.is_empty() {
                                                view! { <div class="empty-state"><p>"Belum ada pengumuman resmi di kotak masuk."</p></div> }.into_any()
                                            } else {
                                                list.into_iter().map(|item| {
                                                    let cid = str_raw(&item, "conversation_id");
                                                    let cid_mark = cid.clone();
                                                    let cid_rcpt = cid.clone();
                                                    let is_read = item["is_read"].as_bool().unwrap_or(false);
                                                    let prio = str_raw(&item, "priority");
                                                    let badge_cls = match prio.as_str() {
                                                        "urgent" => "qlw-badge is-bad",
                                                        "important" => "qlw-badge is-warn",
                                                        _ => "qlw-badge is-neutral",
                                                    };
                                                    let prio_lbl = match prio.as_str() {
                                                        "urgent" => "Mendesak",
                                                        "important" => "Penting",
                                                        _ => "Resmi",
                                                    };
                                                    let orig_m = origin_sv.get_value();
                                                    let tok_m = token_sv.get_value();
                                                    let orig_r = origin_sv.get_value();
                                                    let tok_r = token_sv.get_value();
                                                    view! {
                                                        <article class="pe-sub-card">
                                                            <div class="w3-card-top">
                                                                <strong>{str_field(&item, "subject")}</strong>
                                                                <span class=badge_cls>{prio_lbl}</span>
                                                            </div>
                                                            <p class="w3-pre-wrap">{str_field(&item, "body")}</p>
                                                            <div class="w3-meta-row">
                                                                <span>{format!("Dari: {} · Target: {} · Dibaca {} orang", str_field(&item, "sender_name"), str_field(&item, "target_scope"), num_field(&item, "read_count"))}</span>
                                                                <div class="w3-action-row">
                                                                    {(!is_read).then(|| view! {
                                                                        <button type="button" class="aureka-link-btn" on:click=move |_| {
                                                                            let c = cid_mark.clone();
                                                                            let o = orig_m.clone();
                                                                            let t = tok_m.clone();
                                                                            spawn_local(async move {
                                                                                if api_post(&o, &t, "/api/v1/comms/mark-read", json!({ "conversation_id": c })).await.is_ok() {
                                                                                    set_tick.update(|x| *x += 1);
                                                                                }
                                                                            });
                                                                        }>"Tandai Dibaca"</button>
                                                                    })}
                                                                    {can_broadcast.then(|| view! {
                                                                        <button type="button" class="aureka-link-btn" on:click=move |_| {
                                                                            let c = cid_rcpt.clone();
                                                                            let o = orig_r.clone();
                                                                            let t = tok_r.clone();
                                                                            set_receipt_conv_id.set(c.clone());
                                                                            spawn_local(async move {
                                                                                if let Ok(v) = api_post(&o, &t, "/api/v1/comms/read-receipts", json!({ "conversation_id": c })).await {
                                                                                    set_receipt_data.set(Some(v));
                                                                                }
                                                                            });
                                                                        }>"Lihat Read Receipt"</button>
                                                                    })}
                                                                </div>
                                                            </div>
                                                            {move || {
                                                                if receipt_conv_id.get() != cid {
                                                                    return ().into_any();
                                                                }
                                                                let Some(rd) = receipt_data.get() else {
                                                                    return ().into_any();
                                                                };
                                                                let read_users = rd["read_users"].as_array().cloned().unwrap_or_default();
                                                                let unread_users = rd["unread_users"].as_array().cloned().unwrap_or_default();
                                                                view! {
                                                                    <div class="w3-receipt-box">
                                                                        <div class="w3-meta-row">
                                                                            <strong>{format!("Sudah Membaca ({}) · Belum ({})", read_users.len(), unread_users.len())}</strong>
                                                                            <button type="button" class="aureka-link-btn" on:click=move |_| set_receipt_conv_id.set(String::new())>"Tutup"</button>
                                                                        </div>
                                                                        <p class="hint" style="margin:4px 0">
                                                                            {format!("Sudah: {}", if read_users.is_empty() { "Belum ada".to_string() } else { read_users.iter().take(12).map(|u| format!("{} ({})", str_field(u, "full_name"), str_field(u, "room_name"))).collect::<Vec<_>>().join(", ") })}
                                                                        </p>
                                                                        <p class="hint" style="margin:4px 0">
                                                                            {format!("Belum: {}", if unread_users.is_empty() { "Semua sudah membaca".to_string() } else { unread_users.iter().take(12).map(|u| format!("{} ({})", str_field(u, "full_name"), str_field(u, "room_name"))).collect::<Vec<_>>().join(", ") })}
                                                                        </p>
                                                                    </div>
                                                                }.into_any()
                                                            }}
                                                        </article>
                                                    }
                                                }).collect_view().into_any()
                                            }}
                                        </div>
                                    }.into_any()
                                }
                                "invitations" => {
                                    let list = data["invitations"].as_array().cloned().unwrap_or_default();
                                    view! {
                                        <div class="w3-stack">
                                            <label class="aureka-field">
                                                <span>"Catatan RSVP Opsional (mis. nama perwakilan bila diwakilkan)"</span>
                                                <input type="text" placeholder="Contoh: Hadir tepat waktu / Diwakilkan oleh Ka. Ruang" prop:value=move || rsvp_note.get() on:input=move |ev| set_rsvp_note.set(event_target_value(&ev)) />
                                            </label>
                                            {if list.is_empty() {
                                                view! { <div class="empty-state"><p>"Belum ada undangan rapat resmi di kotak masuk Anda."</p></div> }.into_any()
                                            } else {
                                                list.into_iter().map(|inv| {
                                                    let inv_id = str_raw(&inv, "invitee_id");
                                                    let lbl = str_raw(&inv, "rsvp_label");
                                                    let badge_cls = match lbl.as_str() {
                                                        "hadir" => "qlw-badge is-ok",
                                                        "diwakilkan" => "qlw-badge is-warn",
                                                        "berhalangan" => "qlw-badge is-bad",
                                                        _ => "qlw-badge is-neutral",
                                                    };
                                                    let badge_txt = match lbl.as_str() {
                                                        "hadir" => "Hadir",
                                                        "diwakilkan" => "Diwakilkan",
                                                        "berhalangan" => "Berhalangan",
                                                        _ => "Menunggu RSVP",
                                                    };
                                                    let send_rsvp = move |choice: &'static str, id_val: String| {
                                                        let o = origin_sv.get_value();
                                                        let t = token_sv.get_value();
                                                        let note = rsvp_note.get_untracked();
                                                        set_rsvp_busy.set(true);
                                                        set_err_msg.set(None);
                                                        spawn_local(async move {
                                                            match api_post(&o, &t, "/api/v1/comms/invitations/rsvp", json!({
                                                                "invitee_id": id_val,
                                                                "response_status": choice,
                                                                "note": note
                                                            })).await {
                                                                Ok(v) => {
                                                                    set_rsvp_busy.set(false);
                                                                    set_notice.set(Some(str_field(&v, "message")));
                                                                    set_tick.update(|x| *x += 1);
                                                                }
                                                                Err(e) => {
                                                                    set_rsvp_busy.set(false);
                                                                    set_err_msg.set(Some(e));
                                                                }
                                                            }
                                                        });
                                                    };
                                                    let id1 = inv_id.clone();
                                                    let id2 = inv_id.clone();
                                                    let id3 = inv_id.clone();
                                                    view! {
                                                        <article class="pe-sub-card">
                                                            <div class="w3-card-top">
                                                                <strong>{str_field(&inv, "meeting_title")}</strong>
                                                                <span class=badge_cls>{badge_txt}</span>
                                                            </div>
                                                            <p class="hint" style="margin:0">
                                                                {format!("{} · {} · Lokasi: {}", str_field(&inv, "meeting_code"), str_field(&inv, "meeting_date"), str_field(&inv, "location"))}
                                                            </p>
                                                            <p style="margin:4px 0;font-size:13px">{str_field(&inv, "invitation_note")}</p>
                                                            <div class="w3-action-row">
                                                                <button type="button" class="btn primary" disabled=move || rsvp_busy.get() on:click=move |_| send_rsvp("hadir", id1.clone())>"Hadir"</button>
                                                                <button type="button" class="qlw-btn qlw-btn-outline" disabled=move || rsvp_busy.get() on:click=move |_| send_rsvp("diwakilkan", id2.clone())>"Diwakilkan"</button>
                                                                <button type="button" class="qlw-btn qlw-btn-outline" disabled=move || rsvp_busy.get() on:click=move |_| send_rsvp("berhalangan", id3.clone())>"Berhalangan"</button>
                                                            </div>
                                                        </article>
                                                    }
                                                }).collect_view().into_any()
                                            }}
                                        </div>
                                    }.into_any()
                                }
                                _ => {
                                    // 2-way Chat & Helpdesk
                                    let chats = data["chats"].as_array().cloned().unwrap_or_default();
                                    let active_cid = selected_conv_id.get();
                                    let active_chat = chats
                                        .iter()
                                        .find(|c| str_raw(c, "conversation_id") == active_cid)
                                        .or_else(|| chats.first())
                                        .cloned();
                                    view! {
                                        <div class="w3-stack">
                                            <div class="w3-action-row">
                                                <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| {
                                                    set_selected_conv_id.set(String::new());
                                                    set_chat_subject.set(String::new());
                                                }>"+ Percakapan Baru"</button>
                                                <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_tick.update(|t| *t += 1)>"Muat Ulang"</button>
                                            </div>

                                            {(!chats.is_empty()).then(|| view! {
                                                <div class="w3-thread-pills">
                                                    {chats.iter().map(|c| {
                                                        let cid = str_raw(c, "conversation_id");
                                                        let cid_click = cid.clone();
                                                        let cid_act = cid.clone();
                                                        let unread = num_field(c, "unread_messages");
                                                        let lbl = if unread > 0 {
                                                            format!("{} ({unread})", str_field(c, "subject"))
                                                        } else {
                                                            str_field(c, "subject")
                                                        };
                                                        view! {
                                                            <button
                                                                type="button"
                                                                class="qlw-btn qlw-btn-outline"
                                                                aria-pressed=move || (selected_conv_id.get() == cid_act).to_string()
                                                                on:click=move |_| set_selected_conv_id.set(cid_click.clone())
                                                            >{lbl}</button>
                                                        }
                                                    }).collect_view()}
                                                </div>
                                            })}

                                            {active_chat.map(|ch| {
                                                let msgs = ch["messages"].as_array().cloned().unwrap_or_default();
                                                view! {
                                                    <div class="pe-sub-card">
                                                        <div class="w3-card-top">
                                                            <strong>{str_field(&ch, "subject")}</strong>
                                                            <span class="chip info">{str_field(&ch, "room_name")}</span>
                                                        </div>
                                                        <div class="w3-chat-list">
                                                            {msgs.into_iter().map(|m| {
                                                                let mine = m["is_mine"].as_bool().unwrap_or(false);
                                                                view! {
                                                                    <div class={if mine { "w3-chat-bubble is-mine" } else { "w3-chat-bubble" }}>
                                                                        <span class="w3-chat-sender">{str_field(&m, "sender_name")}</span>
                                                                        <p class="w3-pre-wrap" style="margin:2px 0 0">{str_field(&m, "body")}</p>
                                                                    </div>
                                                                }
                                                            }).collect_view()}
                                                        </div>
                                                    </div>
                                                }
                                            })}

                                            <div class="pe-sub-card">
                                                <h4>{move || if selected_conv_id.get().is_empty() { "Mulai Percakapan Baru (PIC ↔ Sekretariat/Superadmin)" } else { "Balas Percakapan" }}</h4>
                                                <Show when=move || selected_conv_id.get().is_empty()>
                                                    <label class="aureka-field">
                                                        <span>"Topik / Subjek"</span>
                                                        <input type="text" placeholder="Contoh: Klarifikasi Validasi Indikator IGD" prop:value=move || chat_subject.get() on:input=move |ev| set_chat_subject.set(event_target_value(&ev)) />
                                                    </label>
                                                </Show>
                                                <label class="aureka-field">
                                                    <span>"Pesan"</span>
                                                    <textarea rows=3 maxlength="4000" placeholder="Ketik pesan koordinasi (jangan kirim NIK atau No. RM pasien)..." prop:value=move || chat_body.get() on:input=move |ev| {
                                                        set_chat_body.set(event_target_value(&ev));
                                                        set_chat_confirm_redact.set(false);
                                                    } />
                                                </label>
                                                {move || {
                                                    let w = live_phi_warnings.get();
                                                    (!w.is_empty()).then(|| view! {
                                                        <div class="w3-phi-warn" role="alert">
                                                            <strong>{format!("Peringatan HIPAA/STARKES: Terdeteksi {}.", w.join(", "))}</strong>
                                                            <label class="w3-check-row">
                                                                <input type="checkbox" prop:checked=move || chat_confirm_redact.get() on:change=move |ev| set_chat_confirm_redact.set(event_target_checked(&ev)) />
                                                                <span>"Saya setuju sistem menyamarkan otomatis (redaksi) sebelum pesan dikirim."</span>
                                                            </label>
                                                        </div>
                                                    })
                                                }}
                                                <button type="button" class="btn primary" disabled=move || chat_busy.get() || chat_body.get().trim().is_empty() on:click=send_chat>
                                                    {move || if chat_busy.get() { "Mengirim..." } else { "Kirim Pesan" }}
                                                </button>
                                            </div>
                                        </div>
                                    }.into_any()
                                }
                            }
                        }}
                    </div>
                </aside>
            </div>
        </Show>
    }
}

/// Inline Official Meeting Invitation Dispatcher mounted inside SecretariatLiveWorkspace.
#[component]
pub fn SecretariatInviteDispatcher(
    meeting_id: String,
    meeting_title: String,
    api_origin: String,
    auth_token: String,
    on_done: Callback<String>,
) -> impl IntoView {
    let (open, set_open) = signal(false);
    let (scope, set_scope) = signal("all_pics".to_string());
    let (note, set_note) =
        signal("Mohon kehadiran tepat waktu sesuai agenda rapat PMKP RSUD SSMA.".to_string());
    let (busy, set_busy) = signal(false);

    let mid_sv = StoredValue::new(meeting_id);
    let orig_sv = StoredValue::new(api_origin);
    let tok_sv = StoredValue::new(auth_token);

    let dispatch = move |_| {
        let mid = mid_sv.get_value();
        let o = orig_sv.get_value();
        let t = tok_sv.get_value();
        let sc = scope.get_untracked();
        let nt = note.get_untracked();
        set_busy.set(true);
        spawn_local(async move {
            match api_post(
                &o,
                &t,
                "/api/v1/comms/invitations/dispatch",
                json!({ "meeting_id": mid, "target_scope": sc, "note": nt }),
            )
            .await
            {
                Ok(v) => {
                    set_busy.set(false);
                    set_open.set(false);
                    on_done.run(str_field(&v, "message"));
                }
                Err(e) => {
                    set_busy.set(false);
                    on_done.run(e);
                }
            }
        });
    };

    view! {
        <div class="w3-invite-wrap">
            <button
                type="button"
                class="qlw-btn qlw-btn-outline"
                on:click=move |_| set_open.update(|v| *v = !*v)
            >
                "Kirim Undangan Resmi"
            </button>
            <Show when=move || open.get()>
                <div class="pe-sub-card" style="margin-top:8px">
                    <strong>{format!("Kirim Undangan: {meeting_title}")}</strong>
                    <select prop:value=move || scope.get() on:change=move |ev| set_scope.set(event_target_value(&ev))>
                        <option value="all_pics">"Seluruh PIC Unit & Validator"</option>
                        <option value="leaders">"Direksi, Kabid, Dewas & PMKP"</option>
                        <option value="all_users">"Semua Pengguna Aktif AUREKA"</option>
                    </select>
                    <input type="text" prop:value=move || note.get() on:input=move |ev| set_note.set(event_target_value(&ev)) />
                    <div class="w3-action-row">
                        <button type="button" class="btn primary" disabled=move || busy.get() on:click=dispatch>
                            {move || if busy.get() { "Mengirim..." } else { "Kirim ke Inbox Peserta" }}
                        </button>
                        <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_open.set(false)>"Batal"</button>
                    </div>
                </div>
            </Show>
        </div>
    }
}
