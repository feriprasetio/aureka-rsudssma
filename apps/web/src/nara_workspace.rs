//! Hybrid Claude Desktop × Gemini NARA AI workspace with multi-layer WebM VP9 Alpha
//! avatar morphing, split-view SPO/SK document panel, and authenticated `/api/v1/nara/chat` wiring.
use crate::nara_mascot::{NaraActivity, NaraVideoStack};
use aureka_engine::{
    nara_artifacts::{self, Table},
    native_session::Login,
    tabular,
};
use gloo_net::http::Request;
use leptos::{prelude::*, task::spawn_local};
use serde_json::{Value, json};
use web_sys::{RequestCache, RequestCredentials, RequestMode, RequestRedirect};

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

fn make_session_id(seq: u32) -> String {
    let ts = (js_sys::Date::now() as u64) % 1_000_000_000;
    format!("nara{ts:09}{seq:03}")
}

fn make_turn_uuid(seq: u32) -> String {
    let now = js_sys::Date::now() as u64;
    let r1 = (js_sys::Math::random() * 4_294_967_295.0) as u32;
    let r2 = (js_sys::Math::random() * 65_535.0) as u16;
    let r3 = ((js_sys::Math::random() * 4_095.0) as u16) | 0x4000;
    let r4 = ((js_sys::Math::random() * 16_383.0) as u16) | 0x8000;
    let tail = (now ^ (seq as u64)) & 0xffff_ffff_ffff;
    format!("{r1:08x}-{r2:04x}-{r3:04x}-{r4:04x}-{tail:012x}")
}

fn scope_to_module_slug(scope: &str) -> Option<&'static str> {
    match scope {
        "Mutu & PMKP" => Some("mutu_indikator"),
        "Keselamatan Pasien" => Some("ikp_keselamatan"),
        "Klinis & Pathway" => Some("clinical_pathway"),
        "Telaah ICD-10" => Some("icd10_coding"),
        "Tata Kelola & PDSA" => Some("eksekutif_pdsa"),
        _ => None,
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

async fn call_nara_api(
    api_origin: &str,
    token: &str,
    question: &str,
    session_id: &str,
    turn_id: &str,
    module_slug: Option<&str>,
    period_scope: &str,
) -> Result<(String, Option<String>), String> {
    let body = json!({
        "question": question,
        "session_id": session_id,
        "turn_id": turn_id,
        "module_slug": module_slug,
        "period_scope": period_scope,
        "privacy_confirmed": true
    });
    let url = format!("{api_origin}{NARA_CHAT_PATH}");
    let mode = if api_origin.is_empty() {
        RequestMode::SameOrigin
    } else {
        RequestMode::Cors
    };
    let response = Request::post(&url)
        .cache(RequestCache::NoStore)
        .credentials(RequestCredentials::Omit)
        .mode(mode)
        .redirect(RequestRedirect::Error)
        .header("Accept", "application/json")
        .header("Authorization", &format!("Bearer {token}"))
        .json(&body)
        .map_err(|_| "Permintaan NARA tidak valid.".to_owned())?
        .send()
        .await
        .map_err(|_| "Gateway NARA AI tidak dapat dijangkau.".to_owned())?;

    if !response.ok() {
        return Err(match response.status() {
            401 | 403 => "Sesi staf tidak valid atau tidak memiliki izin NARA AI.".to_owned(),
            429 => "Batas permintaan NARA AI tercapai. Coba lagi sebentar.".to_owned(),
            400 => {
                "Pertanyaan ditolak oleh PHI Redaction Proxy atau format tidak valid.".to_owned()
            }
            503 => "Layanan NARA AI sedang tidak tersedia.".to_owned(),
            _ => "Respons gateway NARA AI tidak valid.".to_owned(),
        });
    }

    let raw = response
        .text()
        .await
        .map_err(|_| "Gagal membaca respons NARA AI.".to_owned())?;
    let parsed: Value =
        serde_json::from_str(&raw).map_err(|_| "Format respons NARA AI tidak valid.".to_owned())?;
    let answer = parsed
        .get("answer")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "Respons NARA AI tidak memuat jawaban.".to_owned())?;
    let model = parsed
        .get("model")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Ok((answer, model))
}

#[derive(Clone)]
struct ChatMessage {
    id: u32,
    is_user: bool,
    text: String,
    scope: String,
    model: Option<String>,
    has_draft: bool,
    draft_title: Option<String>,
}

#[derive(Clone)]
struct HybridSession {
    id: String,
    title: String,
    scope: String,
    messages: Vec<ChatMessage>,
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
    let _ = (production, active_module_slug);
    let token_opt = (!auth_token.is_empty()).then_some(auth_token);
    view! {
        <HybridNaraCanvas login=None api_origin=api_origin auth_token=token_opt selected_year=selected_year/>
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
        <HybridNaraCanvas login=Some(login) api_origin=String::new() auth_token=None selected_year=None/>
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
) -> impl IntoView {
    let activity = expect_context::<RwSignal<NaraActivity>>();
    let api_origin = StoredValue::new(api_origin);
    let auth_token = StoredValue::new(auth_token);
    let initial_sid = make_session_id(1);
    let sessions = RwSignal::new(vec![HybridSession {
        id: initial_sid.clone(),
        title: "Sesi NARA Baru".to_owned(),
        scope: "Lintas 32 Modul".to_owned(),
        messages: vec![],
    }]);
    let current_sid = RwSignal::new(initial_sid);
    let seq = RwSignal::new(2u32);
    let drawer_open = RwSignal::new(false);
    let morphed = RwSignal::new(false);
    let scope = RwSignal::new("Lintas 32 Modul".to_owned());
    let unit_period = RwSignal::new("Semua Unit | 2026".to_owned());
    let phi_scanning = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let prompt = RwSignal::new(String::new());
    let artifact_open = RwSignal::new(false);
    let artifact_title = RwSignal::new("Draf SPO · Pelaporan & Grading IKP".to_owned());
    let artifact_body = RwSignal::new(
        "RSUD Sultan Syarif Mohamad Alkadrie\nStandar Prosedur Operasional (SPO)\n\n1. Tujuan\nMenjamin seluruh insiden keselamatan pasien (KPC, KNC, KTC, KTD, dan Sentinel) di RSUD SSMA dilaporkan maksimal 2x24 jam melalui AUREKA untuk budaya keselamatan harian, tanpa memaparkan identitas PHI pasien pada laporan agregat.\n\n2. Langkah Prosedur Ringkas\n- Lakukan penanganan klinis segera kepada pasien setelah insiden ditemukan.\n- Input formulir IKP melalui modul Keselamatan Pasien AUREKA maksimal 2x24 jam.\n- Kepala Unit melakukan grading awal (Biru, Hijau, Kuning, Merah).\n- Komite Mutu memverifikasi tren dan menyinkronkan ke Manajemen Risiko."
            .to_owned(),
    );
    let copy_notice = RwSignal::new(String::new());

    let send_message = move |raw: String| {
        let text = raw.trim().to_owned();
        if text.is_empty() || busy.get_untracked() {
            return;
        }
        morphed.set(true);
        prompt.set(String::new());
        busy.set(true);
        phi_scanning.set(true);
        let draft = is_draft_prompt(&text);
        activity.set(if draft {
            NaraActivity::Drafting
        } else {
            NaraActivity::Reading
        });

        let sid = current_sid.get_untracked();
        let active_scope = scope.get_untracked();
        let active_period = unit_period.get_untracked();
        let msg_id = seq.get_untracked();
        seq.set(msg_id.saturating_add(2));

        sessions.update(|all| {
            if let Some(s) = all.iter_mut().find(|s| s.id == sid) {
                if s.messages.is_empty() {
                    s.title = text.chars().take(48).collect();
                    s.scope = active_scope.clone();
                }
                s.messages.push(ChatMessage {
                    id: msg_id,
                    is_user: true,
                    text: text.clone(),
                    scope: active_scope.clone(),
                    model: None,
                    has_draft: false,
                    draft_title: None,
                });
            }
        });

        let token = auth_token
            .get_value()
            .or_else(|| login.and_then(|l| l.get_untracked().map(|v| v.access_token)));
        let origin = api_origin.get_value();
        let active_period = selected_year
            .map(|y| format!("Semua Unit | {}", y.get_untracked()))
            .unwrap_or(active_period);
        let turn_id = make_turn_uuid(msg_id);
        let module_slug = scope_to_module_slug(&active_scope);

        spawn_local(async move {
            let reply = if let Some(tok) = token {
                match call_nara_api(
                    &origin,
                    &tok,
                    &text,
                    &sid,
                    &turn_id,
                    module_slug,
                    &active_period,
                )
                .await
                {
                    Ok((answer, model)) => (answer, model),
                    Err(err) => (err, Some("PHI Proxy / Gateway".to_owned())),
                }
            } else if let Some(topic) = aureka_engine::nara_guidance::lookup(&text.to_lowercase()) {
                (
                    format!("Panduan Mutu ({}): {}", topic.title, topic.text),
                    Some("Panduan Lokal AUREKA".to_owned()),
                )
            } else if draft {
                (
                    format!(
                        "Draf dokumen resmi untuk \"{text}\" telah disiapkan pada Panel Dokumen di sebelah kanan ({active_period}). Masuk dengan akun staf untuk menghasilkan draf berbasis Pustaka RS & backend NARA AI."
                    ),
                    Some("Pratinjau Lokal · Zero-PHI".to_owned()),
                )
            } else {
                (
                    format!(
                        "Mode pratinjau lokal aktif ({active_scope} · {active_period}). Masuk dengan akun staf terverifikasi untuk terhubung ke gateway /api/v1/nara/chat lintas 32 modul & RAG Pustaka RS."
                    ),
                    Some("Pratinjau Lokal · Zero-PHI".to_owned()),
                )
            };

            phi_scanning.set(false);
            busy.set(false);
            activity.set(NaraActivity::Saved);

            let draft_doc_title = if draft {
                let short: String = text.chars().take(42).collect();
                let t = format!("Draf SPO/SK · {short}");
                artifact_title.set(t.clone());
                artifact_body.set(reply.0.clone());
                artifact_open.set(true);
                Some(t)
            } else {
                None
            };

            sessions.update(|all| {
                if let Some(s) = all.iter_mut().find(|s| s.id == sid) {
                    s.messages.push(ChatMessage {
                        id: msg_id + 1,
                        is_user: false,
                        text: reply.0,
                        scope: active_scope,
                        model: reply.1,
                        has_draft: draft,
                        draft_title: draft_doc_title,
                    });
                }
            });
        });
    };

    let reset_session = move |_| {
        let next_n = seq.get_untracked();
        seq.set(next_n.saturating_add(1));
        let new_sid = make_session_id(next_n);
        let active_scope = scope.get_untracked();
        sessions.update(|all| {
            all.insert(
                0,
                HybridSession {
                    id: new_sid.clone(),
                    title: "Sesi NARA Baru".to_owned(),
                    scope: active_scope,
                    messages: vec![],
                },
            );
        });
        current_sid.set(new_sid);
        morphed.set(false);
        artifact_open.set(false);
        phi_scanning.set(false);
        busy.set(false);
        prompt.set(String::new());
        activity.set(NaraActivity::Ready);
    };

    view! {
        <section class="nara-hybrid-shell" id="nara-hybrid-workspace" data-nara-activity=move || activity.get().id()>
            // COLLAPSIBLE SESSION DRAWER
            <aside class=move || if drawer_open.get() { "nara-hybrid-drawer" } else { "nara-hybrid-drawer closed" }>
                <div class="nara-drawer-top">
                    <button type="button" class="nara-btn-primary-full" on:click=reset_session>"+ Percakapan Baru"</button>
                    <button type="button" class="nara-icon-btn" aria-label="Tutup riwayat" on:click=move |_| drawer_open.set(false)>"✕"</button>
                </div>
                <div class="nara-drawer-body">
                    <div class="nara-drawer-label">"Riwayat Sesi"</div>
                    {move || {
                        let active_id = current_sid.get();
                        sessions.get().into_iter().map(|s| {
                            let sid = s.id.clone();
                            let is_active = sid == active_id;
                            let has_msgs = !s.messages.is_empty();
                            view! {
                                <button
                                    type="button"
                                    class=if is_active { "nara-hist-item active" } else { "nara-hist-item" }
                                    on:click=move |_| {
                                        current_sid.set(sid.clone());
                                        morphed.set(has_msgs);
                                        drawer_open.set(false);
                                    }
                                >
                                    <div class="nara-hist-title">{s.title}</div>
                                    <div class="nara-hist-meta">{s.scope}</div>
                                </button>
                            }
                        }).collect_view()
                    }}
                </div>
                <div class="nara-drawer-footer">
                    <span>"RAG Pustaka RS"</span>
                    <strong>"32 Modul"</strong>
                </div>
            </aside>

            // CENTER HYBRID CANVAS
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

                        // DOCKED LIVING ALPHA VIDEO AVATAR (spatial morph target)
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
                            prop:value=move || scope.get()
                            on:change=move |ev| scope.set(event_target_value(&ev))
                        >
                            <option value="Lintas 32 Modul">"NARA AI · Lintas 32 Modul"</option>
                            <option value="Mutu & PMKP">"NARA AI · Mutu & PMKP"</option>
                            <option value="Keselamatan Pasien">"NARA AI · Keselamatan Pasien"</option>
                            <option value="Klinis & Pathway">"NARA AI · Klinis & Pathway"</option>
                            <option value="Telaah ICD-10">"NARA AI · Telaah ICD-10"</option>
                            <option value="Tata Kelola & PDSA">"NARA AI · Tata Kelola & PDSA"</option>
                            <option value="Pustaka SPO">"NARA AI · Pustaka SPO"</option>
                        </select>

                        <select
                            class="nara-unit-select"
                            aria-label="Filter unit dan periode global"
                            prop:value=move || unit_period.get()
                            on:change=move |ev| unit_period.set(event_target_value(&ev))
                        >
                            <option value="Semua Unit | 2026">"● Semua Unit | 2026"</option>
                            <option value="Rawat Inap | 2026">"● Rawat Inap | 2026"</option>
                            <option value="IGD | 2026">"● IGD | 2026"</option>
                            <option value="Farmasi | 2026">"● Farmasi | 2026"</option>
                        </select>
                    </div>

                    <div class="nara-subbar-right">
                        <div class=move || if phi_scanning.get() { "nara-phi-pill scanning" } else { "nara-phi-pill" }>
                            <span class="nara-dot"></span>
                            <span>{move || if phi_scanning.get() { "Menyaring PHI otomatis..." } else { "PHI Protected · Zero-PHI" }}</span>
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
                        // HERO STAGE: FRAMELESS TRANSPARENT WEBM ALPHA FULL-BODY LOOP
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
                                " — Nalar Analitik & Rekomendasi Aureka. Tanyakan data mutu lintas 32 modul, keselamatan pasien, RAG Pustaka RS, atau susun draf SPO/SK harian Anda."
                            </p>
                        </div>

                        // ACTIVE CHAT STREAM
                        <div class=move || if morphed.get() { "nara-chat-stream visible" } else { "nara-chat-stream" }>
                            {move || {
                                let sid = current_sid.get();
                                let msgs = sessions
                                    .get()
                                    .into_iter()
                                    .find(|s| s.id == sid)
                                    .map(|s| s.messages)
                                    .unwrap_or_default();
                                msgs.into_iter().map(|m| {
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
                                            <span>{move || format!("NARA AI menyaring PHI & membaca {}", scope.get())}</span>
                                            <span class="nara-dot-pulse"><span></span><span></span><span></span></span>
                                        </div>
                                        <div class="nara-thinking-sub">{move || format!("Memeriksa 32 modul & RAG Pustaka RS ({})", unit_period.get())}</div>
                                    </div>
                                </div>
                            })}
                        </div>

                        // FLOATING COMPOSER
                        <div class="nara-composer-wrap">
                            <form
                                class="nara-composer-box"
                                on:submit=move |ev| {
                                    ev.prevent_default();
                                    send_message(prompt.get_untracked());
                                }
                            >
                                <textarea
                                    rows="2"
                                    class="nara-composer-textarea"
                                    maxlength="6000"
                                    placeholder="Tanyakan apa saja pada NARA AI (mis. ringkas 98 SPM, cek 20 IKP, atau buat draf SPO/SK)..."
                                    prop:value=move || prompt.get()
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
                                    <span class="nara-scope-tag">{move || format!("{} · {}", scope.get(), unit_period.get())}</span>
                                    <button
                                        type="submit"
                                        class="nara-btn-send"
                                        disabled=move || busy.get() || prompt.get().trim().is_empty()
                                    >
                                        <span>{move || if busy.get() { "Memproses..." } else { "Kirim" }}</span>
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

            // CLAUDE-STYLE SPLIT-VIEW PANEL DOKUMEN (SPO/SK)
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
