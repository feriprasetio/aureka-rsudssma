//! Hybrid Claude Desktop × Gemini NARA AI workspace with multi-layer WebM VP9 Alpha
//! avatar morphing, split-view SPO/SK document panel, client-side Zero-PHI redaction,
//! and live `/api/v1/nara/chat` multi-agent orchestration across 5 AI providers.
use crate::connected_api::{api_post, num_field, parse_year_num, str_raw};
use crate::nara_mascot::{NaraActivity, NaraVideoStack};
use aureka_engine::{
    nara_artifacts::{self, Table},
    native_session::Login,
    phi_redactor::{detect_phi_warnings, redact_phi},
    tabular,
};
use leptos::{prelude::*, task::spawn_local};
use serde_json::{Value, json};

const EXAMPLE: &str = "Data contoh, bukan jawaban NARA.\n\n| Unit | Indikator |\n| --- | --- |\n| Unit A | 8 |\n| Unit B | 6 |\n\n[[NARA_VISUAL]]{\"title\":\"Contoh jumlah indikator\",\"chartType\":\"bar\",\"xKey\":\"unit\",\"series\":[{\"dataKey\":\"jumlah\",\"label\":\"Jumlah\"}],\"data\":[{\"unit\":\"Unit A\",\"jumlah\":8},{\"unit\":\"Unit B\",\"jumlah\":6}]}[[/NARA_VISUAL]]";

const NARA_CHAT_PATH: &str = "/api/v1/nara/chat";

fn artifact_tables(text: &str) -> (String, Vec<Table>, Option<String>) {
    let parsed = nara_artifacts::parse_visual(text);
    let mut tables = nara_artifacts::read_tables(&parsed.text);
    let visual = parsed.visual.map(|v| {
        let title = format!("{} · {}", v.title, v.chart_type);
        tables.tables.insert(0, nara_artifacts::visual_table(&v));
        title
    });
    (tables.summary, tables.tables, visual)
}

fn data_url(mime: &str, content: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut url = format!("data:{mime};charset=utf-8,");
    for b in content.bytes() {
        url.push('%');
        url.push(HEX[(b >> 4) as usize] as char);
        url.push(HEX[(b & 15) as usize] as char);
    }
    url
}

fn csv_url(table: &Table) -> String {
    fn safe(s: &str) -> String {
        if s.trim_start().starts_with(['=', '+', '-', '@']) || s.starts_with(['\t', '\r', '\n']) {
            format!("'{s}")
        } else {
            s.to_owned()
        }
    }
    let cols = table
        .columns
        .iter()
        .map(|s| json!(safe(s)))
        .collect::<Vec<_>>();
    let rows = table
        .rows
        .iter()
        .map(|r| r.iter().map(|s| json!(safe(s))).collect())
        .collect::<Vec<_>>();
    let csv = tabular::csv_table(&cols, &rows);
    data_url("text/csv", &csv)
}

fn agent_for_module(module_slug: &str, is_draft: bool) -> (&'static str, &'static str) {
    if is_draft {
        return (
            "gemini",
            "Agent Regulasi & Draf SPO (Gemini → 5-API Failover)",
        );
    }
    match module_slug {
        "regulasi" | "akreditasi" | "sop" => {
            ("gemini", "Agent Regulasi & Akreditasi (Gemini → Groq)")
        }
        "clinical-pathway" | "safety" | "icd10_coding" => {
            ("nvidia", "Agent Klinis & IKP (NVIDIA Llama-70B → DeepSeek)")
        }
        "quality" | "realcost" => (
            "deepseek",
            "Agent Analitik Mutu & Realcost (DeepSeek → Groq)",
        ),
        _ => ("groq", "Agent Eksekutif 32 Modul (Groq → Gemini → NVIDIA)"),
    }
}

fn is_draft_prompt(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("spo")
        || lower.contains("draf")
        || lower.contains("prosedur")
        || lower.contains(" sk ")
        || lower.starts_with("sk ")
        || lower.contains("surat keputusan")
}

#[derive(Clone)]
struct ChatMessage {
    is_user: bool,
    text: String,
    scope: String,
    model: Option<String>,
    has_draft: bool,
    draft_title: Option<String>,
}

fn parse_backend_messages(val: &Value, fallback_scope: &str) -> Vec<ChatMessage> {
    if let Some(arr) = val["messages"].as_array() {
        return arr
            .iter()
            .filter_map(|item| {
                let role = item["role"].as_str().unwrap_or("");
                let content = item["content"]
                    .as_str()
                    .or_else(|| item["text"].as_str())
                    .unwrap_or("")
                    .trim()
                    .to_owned();
                if content.is_empty() {
                    return None;
                }
                let is_user = role == "user";
                let model = item["api_engine_used"]
                    .as_str()
                    .or_else(|| item["model"].as_str())
                    .map(str::to_owned);
                let has_draft = !is_user && is_draft_prompt(&content);
                Some(ChatMessage {
                    is_user,
                    text: content,
                    scope: fallback_scope.to_owned(),
                    model,
                    has_draft,
                    draft_title: has_draft.then(|| "Draf Dokumen NARA AI".to_owned()),
                })
            })
            .collect();
    }
    if let Some(answer) = val["answer"].as_str().or_else(|| val["reply"].as_str()) {
        let content = answer.trim().to_owned();
        if !content.is_empty() {
            let has_draft = is_draft_prompt(&content);
            return vec![ChatMessage {
                is_user: false,
                text: content,
                scope: fallback_scope.to_owned(),
                model: val["model"].as_str().map(str::to_owned),
                has_draft,
                draft_title: has_draft.then(|| "Draf Dokumen NARA AI".to_owned()),
            }];
        }
    }
    Vec::new()
}

#[component]
pub fn NaraWorkspace(
    #[prop(default = false)] production: bool,
    #[prop(default = String::new())] api_origin: String,
    #[prop(default = String::new())] auth_token: String,
    #[prop(optional)] selected_year: Option<ReadSignal<String>>,
    #[prop(default = "all-modules".to_string())] active_module_slug: String,
) -> impl IntoView {
    let activity = RwSignal::new(NaraActivity::Ready);
    provide_context(activity);
    let token_opt = (!auth_token.is_empty()).then_some(auth_token);
    view! {
        <HybridNaraCanvas
            login=None
            api_origin=api_origin
            auth_token=token_opt
            selected_year=selected_year
            initial_module=active_module_slug
        />
        <details class="nara-secondary-tools">
            <summary>"Panduan Mutu Lokal & Parser Artefak CSV"</summary>
            <LocalGuidanceWorkspace/>
            <ArtifactWorkspace hosted=production/>
        </details>
    }
}

#[component]
pub fn HostedNara(login: RwSignal<Option<Login>>) -> impl IntoView {
    let activity = RwSignal::new(NaraActivity::Ready);
    provide_context(activity);
    view! {
        <HybridNaraCanvas
            login=Some(login)
            api_origin=String::new()
            auth_token=None
            selected_year=None
            initial_module="all-modules".to_owned()
        />
        <details class="nara-secondary-tools">
            <summary>"Panduan Mutu Lokal & Parser Artefak CSV"</summary>
            <LocalGuidanceWorkspace/>
            {crate::native_session_client::production_origin().then(|| view! { <ArtifactWorkspace hosted=true/> })}
        </details>
    }
}

#[component]
fn HybridNaraCanvas(
    login: Option<RwSignal<Option<Login>>>,
    api_origin: String,
    auth_token: Option<String>,
    selected_year: Option<ReadSignal<String>>,
    initial_module: String,
) -> impl IntoView {
    let activity = expect_context::<RwSignal<NaraActivity>>();
    let api_origin_sv = StoredValue::new(api_origin);
    let auth_token_sv = StoredValue::new(auth_token);

    let sessions = RwSignal::new(Vec::<Value>::new());
    let messages = RwSignal::new(Vec::<ChatMessage>::new());
    let active_sid = RwSignal::new(String::new());
    let module_slug = RwSignal::new(if initial_module.trim().is_empty() {
        "all-modules".to_owned()
    } else {
        initial_module
    });
    let daily_calls = RwSignal::new(0i64);
    let drawer_open = RwSignal::new(false);
    let morphed = RwSignal::new(false);
    let phi_scanning = RwSignal::new(false);
    let last_phi_protected = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let err_msg = RwSignal::new(Option::<String>::None);
    let prompt = RwSignal::new(String::new());
    let artifact_open = RwSignal::new(false);
    let artifact_title = RwSignal::new("Draf SPO · Pelaporan & Grading IKP".to_owned());
    let artifact_body = RwSignal::new(String::new());
    let copy_notice = RwSignal::new(String::new());

    let live_phi_detected = Memo::new(move |_| !detect_phi_warnings(&prompt.get()).is_empty());

    let load_history = move |sid: String| {
        let token = auth_token_sv
            .get_value()
            .or_else(|| login.and_then(|l| l.get_untracked().map(|v| v.access_token)));
        let Some(tok) = token else {
            return;
        };
        let origin = api_origin_sv.get_value();
        let mod_lbl = module_slug.get_untracked();
        spawn_local(async move {
            if let Ok(val) = api_post(
                &origin,
                &tok,
                NARA_CHAT_PATH,
                json!({ "action": "history", "session_id": sid }),
            )
            .await
            {
                sessions.set(val["sessions"].as_array().cloned().unwrap_or_default());
                let parsed = parse_backend_messages(&val, &mod_lbl);
                if !parsed.is_empty() {
                    morphed.set(true);
                }
                messages.set(parsed);
                active_sid.set(str_raw(&val, "session_id"));
                daily_calls.set(num_field(&val, "daily_calls"));
            }
        });
    };

    Effect::new(move |_| {
        load_history(String::new());
    });

    let send_message = move |raw: String| {
        let raw_q = raw.trim().to_owned();
        if raw_q.is_empty() || busy.get_untracked() {
            return;
        }
        let redacted = redact_phi(&raw_q);
        let safe_q = redacted.redacted_text;
        let client_redacted = redacted.redacted_count > 0;
        let draft = is_draft_prompt(&safe_q);
        let mod_slug = module_slug.get_untracked();
        let (preferred_provider, agent_label) = agent_for_module(&mod_slug, draft);

        morphed.set(true);
        prompt.set(String::new());
        busy.set(true);
        err_msg.set(None);
        phi_scanning.set(true);
        activity.set(if draft {
            NaraActivity::Drafting
        } else {
            NaraActivity::Reading
        });

        messages.update(|list| {
            list.push(ChatMessage {
                is_user: true,
                text: safe_q.clone(),
                scope: mod_slug.clone(),
                model: None,
                has_draft: false,
                draft_title: None,
            });
        });

        let token = auth_token_sv
            .get_value()
            .or_else(|| login.and_then(|l| l.get_untracked().map(|v| v.access_token)));
        let origin = api_origin_sv.get_value();
        let sid = active_sid.get_untracked();
        let yr = selected_year
            .map(|y| parse_year_num(&y.get_untracked()))
            .unwrap_or(2026);

        spawn_local(async move {
            if let Some(tok) = token {
                match api_post(
                    &origin,
                    &tok,
                    NARA_CHAT_PATH,
                    json!({
                        "action": "ask",
                        "question": safe_q,
                        "session_id": sid,
                        "module_slug": mod_slug,
                        "profile_year": yr,
                        "preferred_provider": preferred_provider,
                        "privacy_confirmed": true
                    }),
                )
                .await
                {
                    Ok(val) => {
                        let new_sid = str_raw(&val, "session_id");
                        if !new_sid.is_empty() {
                            active_sid.set(new_sid);
                        }
                        if let Some(sess) = val["sessions"].as_array() {
                            sessions.set(sess.clone());
                        }
                        daily_calls.set(num_field(&val, "daily_calls"));
                        last_phi_protected
                            .set(client_redacted || val["phi_redacted"].as_bool().unwrap_or(false));

                        let parsed = parse_backend_messages(&val, &mod_slug);
                        if !parsed.is_empty() {
                            if let Some(last_ai) = parsed.iter().rev().find(|m| !m.is_user)
                                && draft
                            {
                                let short: String = safe_q.chars().take(42).collect();
                                artifact_title.set(format!("Draf SPO/SK · {short}"));
                                artifact_body.set(last_ai.text.clone());
                                artifact_open.set(true);
                            }
                            messages.set(parsed);
                        } else {
                            let fallback_text = val["message"]
                                .as_str()
                                .or_else(|| val["error"].as_str())
                                .unwrap_or("Permintaan diterima, tetapi server belum mengembalikan teks jawaban.")
                                .to_owned();
                            messages.update(|list| {
                                list.push(ChatMessage {
                                    is_user: false,
                                    text: fallback_text,
                                    scope: mod_slug,
                                    model: Some(agent_label.to_owned()),
                                    has_draft: false,
                                    draft_title: None,
                                });
                            });
                        }
                        phi_scanning.set(false);
                        busy.set(false);
                        activity.set(NaraActivity::Saved);
                    }
                    Err(e) => {
                        err_msg.set(Some(e));
                        phi_scanning.set(false);
                        busy.set(false);
                        activity.set(NaraActivity::Ready);
                    }
                }
            } else {
                let local_reply = if let Some(topic) =
                    aureka_engine::nara_guidance::lookup(&safe_q.to_lowercase())
                {
                    format!("Panduan Mutu ({}): {}", topic.title, topic.text)
                } else {
                    format!(
                        "Mode pratinjau lokal aktif ({agent_label}). Masuk dengan akun staf terverifikasi untuk terhubung ke gateway /api/v1/nara/chat lintas 32 modul & 5 API AI."
                    )
                };
                if draft {
                    let short: String = safe_q.chars().take(42).collect();
                    artifact_title.set(format!("Draf SPO/SK · {short}"));
                    artifact_body.set(local_reply.clone());
                    artifact_open.set(true);
                }
                messages.update(|list| {
                    list.push(ChatMessage {
                        is_user: false,
                        text: local_reply,
                        scope: mod_slug,
                        model: Some(agent_label.to_owned()),
                        has_draft: draft,
                        draft_title: draft.then(|| "Draf SPO/SK NARA AI".to_owned()),
                    });
                });
                phi_scanning.set(false);
                busy.set(false);
                activity.set(NaraActivity::Saved);
            }
        });
    };

    let reset_session = move |_| {
        active_sid.set(String::new());
        messages.set(Vec::new());
        morphed.set(false);
        artifact_open.set(false);
        phi_scanning.set(false);
        busy.set(false);
        err_msg.set(None);
        prompt.set(String::new());
        activity.set(NaraActivity::Ready);
    };

    view! {
        <section class="nara-hybrid-shell" id="nara-hybrid-workspace" data-nara-activity=move || activity.get().id()>
            <aside class=move || if drawer_open.get() { "nara-hybrid-drawer" } else { "nara-hybrid-drawer closed" }>
                <div class="nara-drawer-top">
                    <button type="button" class="nara-btn-primary-full" on:click=reset_session>"+ Percakapan Baru"</button>
                    <button type="button" class="nara-icon-btn" aria-label="Tutup riwayat" on:click=move |_| drawer_open.set(false)>"✕"</button>
                </div>
                <div class="nara-drawer-body">
                    <div class="nara-drawer-label">"Riwayat Sesi"</div>
                    {move || {
                        let cur = active_sid.get();
                        let list = sessions.get();
                        if list.is_empty() {
                            return view! { <div class="nara-hist-meta">"Belum ada riwayat sesi tersimpan."</div> }.into_any();
                        }
                        list.into_iter().map(|s| {
                            let sid = str_raw(&s, "id");
                            let title = {
                                let t = str_raw(&s, "title");
                                if t.is_empty() { "Sesi NARA AI".to_owned() } else { t }
                            };
                            let mod_s = str_raw(&s, "module_slug");
                            let is_active = sid == cur;
                            view! {
                                <button
                                    type="button"
                                    class=if is_active { "nara-hist-item active" } else { "nara-hist-item" }
                                    on:click=move |_| {
                                        load_history(sid.clone());
                                        drawer_open.set(false);
                                    }
                                >
                                    <div class="nara-hist-title">{title}</div>
                                    <div class="nara-hist-meta">{if mod_s.is_empty() { "Lintas 32 Modul".to_owned() } else { mod_s }}</div>
                                </button>
                            }
                        }).collect_view().into_any()
                    }}
                </div>
                <div class="nara-drawer-footer">
                    <span>"5 AI Agents · RAG"</span>
                    <strong>"32 Modul"</strong>
                </div>
            </aside>

            <div class="nara-canvas-col">
                <div class="nara-canvas-subbar">
                    <div class="nara-subbar-left">
                        <button
                            type="button"
                            class="nara-icon-btn bordered"
                            title="Riwayat Percakapan"
                            aria-label="Riwayat Percakapan"
                            aria-expanded=move || drawer_open.get().to_string()
                            on:click=move |_| drawer_open.update(|v| *v = !*v)
                        >
                            "☰"
                        </button>

                        <div class=move || if morphed.get() { "nara-docked-avatar visible entered" } else { "nara-docked-avatar" }>
                            <div class="nara-docked-frame">
                                <NaraVideoStack activity=activity stack_class="nara-docked-stack" layer_class="nara-docked-vid"/>
                            </div>
                            <div class="nara-docked-meta">
                                <div class="nara-docked-name">
                                    "NARA AI"
                                    <span class=move || if activity.get() == NaraActivity::Reading { "nara-dot warn" } else { "nara-dot" }></span>
                                </div>
                                <div class="nara-docked-status">{move || activity.get().dock_label()}</div>
                            </div>
                        </div>

                        <select
                            class="nara-scope-select"
                            aria-label="Cakupan modul NARA AI"
                            prop:value=move || module_slug.get()
                            on:change=move |ev| module_slug.set(event_target_value(&ev))
                        >
                            <option value="all-modules">"NARA AI · Lintas 32 Modul"</option>
                            <option value="quality">"Agent Mutu · Indikator & Logbook"</option>
                            <option value="safety">"Agent Keselamatan · IKP & RCA"</option>
                            <option value="clinical-pathway">"Agent Klinis · Pathway & Audit"</option>
                            <option value="regulasi">"Agent Regulasi · Draf SPO & SK"</option>
                            <option value="akreditasi">"Agent Akreditasi · STARKES"</option>
                            <option value="realcost">"Agent Keuangan · Realcost & INA-CBG"</option>
                        </select>
                    </div>

                    <div class="nara-subbar-right">
                        <span class="nara-quota-pill">
                            {move || format!("Periode {} · {} panggilan", selected_year.map(|y| y.get()).unwrap_or_else(|| "2026".to_owned()), daily_calls.get())}
                        </span>
                        <div class=move || if phi_scanning.get() || live_phi_detected.get() { "nara-phi-pill scanning" } else { "nara-phi-pill" }>
                            <span class="nara-dot"></span>
                            <span>{move || if phi_scanning.get() {
                                "Menyaring PHI otomatis..."
                            } else if live_phi_detected.get() || last_phi_protected.get() {
                                "PHI Protected · Redaksi Aktif"
                            } else {
                                "PHI Protected · Zero-PHI"
                            }}</span>
                        </div>
                        <button
                            type="button"
                            class=move || if morphed.get() { "nara-btn-new-top visible" } else { "nara-btn-new-top" }
                            on:click=reset_session
                        >
                            "+ Sesi Baru"
                        </button>
                    </div>
                </div>

                <div class="nara-canvas-scroll">
                    <div class=move || if morphed.get() { "nara-canvas-inner active-chat" } else { "nara-canvas-inner" }>
                        <div class=move || if morphed.get() { "nara-hero-stage morphed-out" } else { "nara-hero-stage" }>
                            <div class="nara-hero-visual">
                                <div class="nara-hero-halo"></div>
                                <NaraVideoStack activity=activity stack_class="nara-video-stack" layer_class="nara-vid-layer"/>
                                <div class="nara-hero-chip" role="status">
                                    <span class="nara-dot"></span>
                                    <span>{move || activity.get().label()}</span>
                                </div>
                            </div>
                            <h1 class="nara-hero-title">"Selamat datang di NARA AI"</h1>
                            <p class="nara-hero-sub">
                                <strong>"NARA AI"</strong>
                                " — Nalar Analitik & Rekomendasi Aureka. Didukung 5 API AI kolaboratif (Gemini, NVIDIA, DeepSeek, Groq, LLM7) lintas 32 modul & RAG Pustaka RS."
                            </p>
                        </div>

                        {move || err_msg.get().map(|e| view! {
                            <div class="nara-err-banner" role="alert">{e}</div>
                        })}

                        <div class=move || if morphed.get() { "nara-chat-stream visible" } else { "nara-chat-stream" }>
                            {move || {
                                messages.get().into_iter().map(|m| {
                                    if m.is_user {
                                        view! {
                                            <div class="nara-msg-row-user">
                                                <div class="nara-msg-bubble-user">{m.text}</div>
                                            </div>
                                        }.into_any()
                                    } else {
                                        let doc_title = m.draft_title.clone().unwrap_or_else(|| "Draf Dokumen NARA AI".to_owned());
                                        let doc_body = m.text.clone();
                                        view! {
                                            <div class="nara-msg-row-ai">
                                                <div class="nara-msg-ai-avatar">
                                                    <video src="./models/nara-loops/nara_happy.webm" autoplay=true loop=true muted=true playsinline=true/>
                                                </div>
                                                <div class="nara-msg-card-ai">
                                                    <div class="nara-msg-card-head">
                                                        <div class="nara-msg-head-left">
                                                            <strong>"NARA AI"</strong>
                                                            <span class="nara-scope-tag">{m.scope}</span>
                                                        </div>
                                                        <span class="nara-verified-badge">"✓ Zero-PHI Verified"</span>
                                                    </div>
                                                    <p class="nara-msg-text">{m.text}</p>
                                                    <div class="nara-msg-card-foot">
                                                        <div class="nara-cite-row">
                                                            {m.model.map(|mdl| view! { <span class="nara-cite-pill">{mdl}</span> })}
                                                            <span class="nara-cite-pill">"RSUD SSMA"</span>
                                                        </div>
                                                        {m.has_draft.then(|| view! {
                                                            <button
                                                                type="button"
                                                                class="nara-btn-soft-teal"
                                                                on:click=move |_| {
                                                                    artifact_title.set(doc_title.clone());
                                                                    artifact_body.set(doc_body.clone());
                                                                    artifact_open.set(true);
                                                                }
                                                            >
                                                                "Buka Panel Dokumen"
                                                            </button>
                                                        })}
                                                    </div>
                                                </div>
                                            </div>
                                        }.into_any()
                                    }
                                }).collect_view()
                            }}

                            {move || busy.get().then(|| view! {
                                <div class="nara-msg-row-ai">
                                    <div class="nara-msg-ai-avatar">
                                        <video src="./models/nara-loops/nara_thinking.webm" autoplay=true loop=true muted=true playsinline=true/>
                                    </div>
                                    <div class="nara-msg-thinking-card">
                                        <div class="nara-thinking-title">
                                            <span>{move || format!("NARA AI mengorkestrasi 5 API AI ({})", agent_for_module(&module_slug.get(), false).1)}</span>
                                            <span class="nara-dot-pulse"><span></span><span></span><span></span></span>
                                        </div>
                                        <div class="nara-thinking-sub">"Menyaring PHI otomatis & membaca 32 modul + RAG Pustaka RSUD SSMA..."</div>
                                    </div>
                                </div>
                            })}
                        </div>

                        <div class="nara-composer-wrap">
                            <form
                                class="nara-composer-box"
                                on:submit=move |ev| {
                                    ev.prevent_default();
                                    send_message(prompt.get_untracked());
                                }
                            >
                                <textarea
                                    rows="1"
                                    class="nara-composer-textarea"
                                    maxlength="6000"
                                    placeholder="Tanyakan apa saja pada NARA AI (Enter untuk kirim, Shift+Enter baris baru)..."
                                    prop:value=move || prompt.get()
                                    on:keydown=move |ev| {
                                        if ev.key() == "Enter" && !ev.shift_key() {
                                            ev.prevent_default();
                                            send_message(prompt.get_untracked());
                                        }
                                    }
                                    on:input=move |ev| {
                                        let v = event_target_value(&ev);
                                        if !busy.get_untracked() {
                                            activity.set(if v.trim().is_empty() {
                                                NaraActivity::Ready
                                            } else {
                                                NaraActivity::Drafting
                                            });
                                        }
                                        prompt.set(v);
                                    }
                                />
                                <div class="nara-composer-footer">
                                    <span class="nara-agent-badge">{move || agent_for_module(&module_slug.get(), is_draft_prompt(&prompt.get())).1}</span>
                                    <button
                                        type="submit"
                                        class="nara-btn-send"
                                        disabled=move || busy.get() || prompt.get().trim().is_empty()
                                    >
                                        <span>{move || if busy.get() { "Memproses..." } else { "Kirim ↑" }}</span>
                                    </button>
                                </div>
                            </form>

                            <div class=move || if morphed.get() { "nara-suggestion-row hidden" } else { "nara-suggestion-row" }>
                                <button
                                    type="button"
                                    class="nara-sugg-pill"
                                    on:click=move |_| send_message("Rangkum capaian 98 indikator SPM aktif dan 20 laporan IKP periode 2026.".to_owned())
                                >
                                    <span class="nara-dot"></span>
                                    "Ringkas 98 SPM & 20 IKP"
                                </button>
                                <button
                                    type="button"
                                    class="nara-sugg-pill"
                                    on:click=move |_| send_message("Buatkan draf SPO Pelaporan & Grading Insiden Keselamatan Pasien RSUD SSMA.".to_owned())
                                >
                                    <span class="nara-dot teal"></span>
                                    "Buatkan draf SPO IKP"
                                </button>
                                <button
                                    type="button"
                                    class="nara-sugg-pill"
                                    on:click=move |_| send_message("Analisis selisih Realcost vs INA-CBG dan kepatuhan Clinical Pathway Rawat Inap.".to_owned())
                                >
                                    <span class="nara-dot warn"></span>
                                    "Cek Realcost vs INA-CBG"
                                </button>
                            </div>
                        </div>
                    </div>
                </div>
            </div>

            <aside class=move || if artifact_open.get() { "nara-artifact-panel" } else { "nara-artifact-panel closed" }>
                <div class="nara-artifact-head">
                    <div class="nara-artifact-head-left">
                        <div class="nara-artifact-avatar">
                            <video src="./models/nara-loops/nara_drafting.webm" autoplay=true loop=true muted=true playsinline=true/>
                        </div>
                        <div class="nara-artifact-meta">
                            <div class="nara-artifact-title">{move || artifact_title.get()}</div>
                            <div class="nara-artifact-sub">"RSUD Sultan Syarif Mohamad Alkadrie · Bebas PHI"</div>
                        </div>
                    </div>
                    <button
                        type="button"
                        class="nara-artifact-close"
                        aria-label="Tutup Panel Dokumen"
                        on:click=move |_| artifact_open.set(false)
                    >
                        "✕"
                    </button>
                </div>

                <div class="nara-artifact-body">
                    <div class="nara-doc-sheet">
                        <div class="nara-doc-sheet-head">
                            <div>
                                <div class="nara-doc-org">"RSUD Sultan Syarif Mohamad Alkadrie"</div>
                                <div class="nara-doc-kind">"Standar Prosedur Operasional / SK"</div>
                            </div>
                            <span class="nara-scope-tag">"Draf NARA AI"</span>
                        </div>
                        <pre class="nara-doc-content">{move || artifact_body.get()}</pre>
                    </div>
                </div>

                <div class="nara-artifact-foot">
                    <a
                        class="nara-btn-primary-full"
                        href=move || data_url("text/markdown", &artifact_body.get())
                        download="draf-nara-ai.md"
                        on:click=move |_| copy_notice.set("Draf diunduh sebagai Markdown.".to_owned())
                    >
                        "Unduh Draf (.md)"
                    </a>
                </div>
                {move || (!copy_notice.get().is_empty()).then(|| view! {
                    <p class="nara-artifact-notice" role="status">{move || copy_notice.get()}</p>
                })}
            </aside>
        </section>
    }
}

#[component]
pub fn LocalGuidanceWorkspace() -> impl IntoView {
    let selected = RwSignal::new(0usize);
    let query = RwSignal::new(String::new());
    let feedback = RwSignal::new(String::new());
    let activity = use_context::<RwSignal<NaraActivity>>();
    view! {
        <section class="panel portal workspace-form" id="nara-local-guidance">
            <h2>"NARA · Panduan mutu"</h2>
            <p class="hint">"Panduan umum mutu rumah sakit, bukan penilaian operasional."</p>
            <form class="guidance-search" on:submit=move|event|{
                event.prevent_default();
                let key=query.get_untracked().trim().to_lowercase();
                let matched=aureka_engine::nara_guidance::lookup(&key)
                    .or_else(||aureka_engine::nara_guidance::lookup(&format!("panduan {key}")))
                    .or_else(||aureka_engine::nara_guidance::TOPICS.iter().find(|t|t.title.eq_ignore_ascii_case(&key)).copied());
                if let Some(topic)=matched{
                    if let Some(idx)=aureka_engine::nara_guidance::TOPICS.iter().position(|t|*t==topic){
                        selected.set(idx);
                        feedback.set(format!("Panduan ditemukan · {}",topic.title));
                        if let Some(activity)=activity{activity.set(NaraActivity::Reading);}
                    }
                }else{feedback.set("Topik tidak ditemukan. Pilih salah satu panduan di bawah.".into());}
            }>
                <input type="search" aria-label="Cari panduan NARA" placeholder="FMEA, PDSA, Pareto…" autocomplete="off" maxlength="64" prop:value=move||query.get() on:input=move|ev|{query.set(event_target_value(&ev));feedback.set(String::new());}/>
                <button type="submit">"Cari panduan"</button>
            </form>
            <p role="status">{move||feedback.get()}</p>
            <label>"Topik panduan mutu"
                <select id="nara-guidance-topic" prop:value=move||selected.get().to_string() on:change=move |ev| {
                    feedback.set(String::new());query.set(String::new());
                    if let Ok(index) = event_target_value(&ev).parse::<usize>()
                        && index < aureka_engine::nara_guidance::TOPICS.len()
                    {
                        selected.set(index);
                        if let Some(activity) = activity {
                            activity.set(NaraActivity::Reading);
                        }
                    }
                }>
                    {aureka_engine::nara_guidance::TOPICS.into_iter().enumerate().map(|(index, topic)| view! {
                        <option value=index.to_string()>{topic.title}</option>
                    }).collect_view()}
                </select>
            </label>
            <article class="portal-card" aria-live="polite">
                <div class="table-scroll staff-table" role="region" tabindex="0" aria-label="Topik terpilih">
                    <table class="portal-table" aria-label="Topik terpilih">
                        <thead><tr><th scope="col">"Topik"</th><th scope="col">"Panduan"</th></tr></thead>
                        <tbody><tr>
                            <th scope="row">{move || aureka_engine::nara_guidance::TOPICS[selected.get()].title}</th>
                            <td>{move || aureka_engine::nara_guidance::TOPICS[selected.get()].text}</td>
                        </tr></tbody>
                    </table>
                </div>
                <p class="hint">"Tidak menggunakan data pasien atau menghitung capaian indikator. Cocokkan dengan regulasi dan prosedur internal."</p>
            </article>
        </section>
    }
}

#[component]
fn ArtifactWorkspace(#[prop(optional)] hosted: bool) -> impl IntoView {
    let initial = if hosted { "" } else { EXAMPLE };
    let input = RwSignal::new(initial.to_owned());
    let parsed = RwSignal::new(artifact_tables(initial));
    let mode = RwSignal::new("table".to_owned());
    let index = RwSignal::new(0usize);
    let open = RwSignal::new(!hosted);
    let notice = RwSignal::new(String::new());
    view! {
        <section class="panel portal workspace-form" id="nara-artifact-workspace">
            <h2>"NARA AI · Artefak jawaban"</h2>
            <p class="hint">{if hosted {"Tempel tabel Markdown atau visual NARA. Pembacaan dan ekspor CSV hanya di perangkat. Jangan masukkan data pribadi atau klinis."}else{"Data contoh. Jangan masukkan informasi pribadi atau klinis."}}</p>
            <label>{if hosted{"Isi respons NARA"}else{"Isi respons contoh"}}<textarea maxlength="65536" spellcheck="false" prop:value=move||input.get() on:input=move|ev|{input.set(event_target_value(&ev));parsed.set(artifact_tables(""));if hosted {open.set(false);}notice.set(String::new());}/></label>
            <div class="actions"><button type="button" on:click=move|_|{
                let value=input.get_untracked();
                if value.len()>65536{notice.set("Respons melebihi batas 64 KiB.".into());return;}
                parsed.set(artifact_tables(&value));index.set(0);open.set(true);notice.set(String::new());
            }>"Baca artefak"</button>
            <button type="button" class="secondary" on:click=move|_|{input.set(initial.into());parsed.set(artifact_tables(initial));index.set(0);open.set(!hosted);notice.set(String::new());}>{if hosted{"Bersihkan"}else{"Reset contoh"}}</button></div>
            <p role="status">{move||notice.get()}</p>
            <button type="button" class="secondary" hidden=move||hosted&&parsed.with(|(_,tables,_)|tables.is_empty()) aria-expanded=move||open.get().to_string() on:click=move|_|open.update(|v|*v = !*v)>{move||if open.get(){"Tutup artefak"}else{"Buka artefak"}}</button>
            <article class="portal-card" hidden=move||!open.get()>
                <h3>"Artefak jawaban"</h3>
                <div class="portal-tabs">
                    <button type="button" aria-pressed=move||(mode.get()=="table").to_string() on:click=move|_|mode.set("table".into())>"Tabel"</button>
                    <button type="button" aria-pressed=move||(mode.get()=="summary").to_string() on:click=move|_|mode.set("summary".into())>"Ringkasan"</button>
                </div>
                {move||{
                    if mode.get()=="summary"{let summary=parsed.with(|(summary,_,_)|summary.clone());return view!{<p class="nara-summary">{summary}</p>}.into_any();}
                    let count=parsed.with(|(_,tables,_)|tables.len());
                    if count==0{return view!{<p>"Tidak ada tabel atau visual valid."</p>}.into_any();}
                    let (table,visual)=parsed.with(|(_,tables,visual)|{let t=&tables[index.get().min(count-1)];(Table{columns:t.columns.clone(),rows:t.rows.clone()},visual.clone())});
                    let url=csv_url(&table);
                    view!{
                        {visual.map(|title|view!{<p class="hint">{title}" — representasi tabel tervalidasi"</p>})}
                        <label hidden=hosted&&count==1>"Pilih tabel"<select prop:value=move||index.get().to_string() on:change=move|ev|{if let Some(i)=event_target_value(&ev).parse::<usize>().ok().filter(|i|*i<count){index.set(i);}}>
                            {(0..count).map(|i|view!{<option value=i.to_string()>{format!("Tabel {}",i+1)}</option>}).collect_view()}
                        </select></label>
                        <div class="table-scroll"><table class="portal-table"><thead><tr>{table.columns.into_iter().map(|c|view!{<th scope="col">{c}</th>}).collect_view()}</tr></thead><tbody>
                            {table.rows.into_iter().map(|r|view!{<tr>{r.into_iter().map(|c|view!{<td>{c}</td>}).collect_view()}</tr>}).collect_view()}
                        </tbody></table></div>
                        <a href=url download=if hosted{"nara-artefak.csv"}else{"nara-artefak-sintetis.csv"}>"Unduh CSV"</a>
                    }.into_any()
                }}
            </article>
        </section>
    }
}
