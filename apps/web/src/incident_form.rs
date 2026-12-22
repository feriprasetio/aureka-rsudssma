//! Formulir Laporan Insiden Keselamatan Pasien (IKP) RSUD Sultan Syarif Mohamad Alkadrie.
//! Diisi oleh PIC / petugas dan dikirim langsung ke database Neon melalui Worker API.

use aureka_engine::incident_grading as ig;
use gloo_net::http::Request;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};

const DEFAULT_API_ORIGIN: &str = "https://aureka-github-auth.feri-prasetio.workers.dev";

fn api_origin() -> &'static str {
    match option_env!("AUREKA_API_ORIGIN") {
        Some(v) if !v.is_empty() => v,
        _ => DEFAULT_API_ORIGIN,
    }
}

fn session_token() -> Option<String> {
    web_sys::window()
        .and_then(|w| w.session_storage().ok().flatten())
        .and_then(|s| s.get_item("aureka-session-token").ok().flatten())
        .filter(|t| !t.trim().is_empty())
}

const COST_BEARERS: [&str; 6] = [
    "Umum (Pribadi)",
    "BPJS Kesehatan (JKN)",
    "Jasa Raharja (Laka Lantas)",
    "Pemerintah/Bansos",
    "Asuransi (Swasta/Tanggungan Perusahaan)",
    "Lainnya",
];

const FIRST_REPORTERS: [&str; 8] = [
    "Tidak ada",
    "Petugas Rumah Sakit di Tempat Kejadian",
    "Petugas Rumah Sakit dari Luar Tempat Kejadian",
    "Kepala Ruangan",
    "Pasien",
    "Keluarga / Pendamping Pasien",
    "Pengunjung",
    "Lainnya",
];

const FIRST_RESPONDERS: [&str; 4] = [
    "Tidak ada",
    "Medis (Dokter)",
    "Paramedis (Perawat)",
    "Penunjang Medis (Tenaga Kesehatan Lainnya)",
];

const FINALIZATION_OPTIONS: [&str; 8] = [
    "Laporan sudah cukup valid menurut sudut pandang saya",
    "Memerlukan tambahan/pencocokan informasi terhadap rekan satu ruangan",
    "Memerlukan tambahan/pencocokan informasi terhadap rekan unit lain",
    "Memerlukan investigasi tingkat lanjut agar informasi insiden lebih relevan",
    "Saya memerlukan pertemuan khusus dengan tim Investigasi untuk menyampaikan informasi khusus",
    "Saya merasa ditekan oleh keluarga pasien dalam pemberian informasi",
    "Saya merasa ditekan oleh rekan kerja dalam pemberian informasi",
    "Saya merasa ditekan oleh atasan atau pejabat dalam pemberian informasi",
];

fn likelihood_label(val: &str) -> &'static str {
    match val {
        "sangat jarang" => "Sangat jarang (> 5 tahun baru 1 kejadian)",
        "jarang" => "Jarang (1 kejadian dalam 2–5 tahun terakhir)",
        "mungkin" => "Mungkin (1 kejadian dalam 1–2 tahun terakhir)",
        "sering" => "Sering (Beberapa kejadian dalam setahun)",
        "sangat sering" => "Sangat sering (Hampir setiap bulan ada kejadian)",
        _ => "Belum dinilai",
    }
}

fn impact_label(val: &str) -> &'static str {
    match val {
        "tidak signifikan" => "Tidak signifikan (tidak ada cedera)",
        "minor" => "Minor (cedera ringan, dapat diatasi P3K)",
        "moderat" => "Moderat (cedera sedang, berkurangnya fungsi)",
        "mayor" => "Mayor (cedera luas/berat, kehilangan fungsi utama)",
        "katastropik" => "Katastropik (kematian yang tidak terkait perjalanan penyakit)",
        _ => "Belum dinilai",
    }
}

fn grade_band_class(label: &str) -> &'static str {
    let lower = label.to_ascii_lowercase();
    if lower.contains("merah") {
        "ikp-band ikp-band-red"
    } else if lower.contains("kuning") {
        "ikp-band ikp-band-yellow"
    } else if lower.contains("hijau") {
        "ikp-band ikp-band-green"
    } else if lower.contains("biru") {
        "ikp-band ikp-band-blue"
    } else {
        "ikp-band ikp-band-neutral"
    }
}

#[component]
pub fn IncidentForm() -> impl IntoView {
    let active_section = RwSignal::new("all".to_owned());

    // Bagian A — Rincian Insiden
    let a1_title = RwSignal::new(String::new());
    let a2_date = RwSignal::new(String::new());
    let a3_time = RwSignal::new(String::new());
    let a4_location = RwSignal::new(String::new());
    let a5_care_room = RwSignal::new(String::new());
    let a6_victim_count = RwSignal::new("1".to_owned());
    let a7_consequence_note = RwSignal::new(String::new());
    let kind = RwSignal::new("KTD".to_owned());
    let impact = RwSignal::new("moderat".to_owned());

    // Bagian B — Kronologi Kejadian
    let b1_chronology = RwSignal::new(String::new());
    let b2_info_source = RwSignal::new("Menyaksikan/Mengalami Langsung".to_owned());
    let b2_info_other = RwSignal::new(String::new());

    // Bagian C — Identitas Korban
    let c1_patient_name = RwSignal::new(String::new());
    let c2_rm_number = RwSignal::new(String::new());
    let c3_age = RwSignal::new(String::new());
    let c4_gender = RwSignal::new(String::new());
    let c5_cost_bearer = RwSignal::new(String::new());
    let c5_cost_other = RwSignal::new(String::new());
    let c6_admission_date = RwSignal::new(String::new());
    let c7_admission_time = RwSignal::new(String::new());

    // Bagian D — Tindak Lanjut & Probabilitas
    let d1_first_reporter = RwSignal::new(String::new());
    let d1_first_reporter_other = RwSignal::new(String::new());
    let d2_first_responder = RwSignal::new(String::new());
    let d3_immediate_action = RwSignal::new(String::new());
    let likelihood = RwSignal::new("jarang".to_owned());
    let d5_other_room_history = RwSignal::new(String::new());
    let d6_prevention = RwSignal::new(String::new());

    // Bagian E — Pembuat Laporan & Finalisasi
    let e1_reporter_name = RwSignal::new(String::new());
    let e2_reporter_unit = RwSignal::new(String::new());
    let e3_report_source = RwSignal::new(String::new());
    let e4_finalization = RwSignal::new(FINALIZATION_OPTIONS[0].to_owned());

    // Submission state
    let submitting = RwSignal::new(false);
    let status_message = RwSignal::new(String::new());
    let status_is_error = RwSignal::new(false);

    let grading = move || {
        ig::grade(&ig::IncidentInput {
            incident_type: kind.get(),
            likelihood: likelihood.get(),
            impact: impact.get(),
        })
    };

    let required_filled = move || {
        let checks = [
            !a1_title.get().trim().is_empty(),
            !a2_date.get().trim().is_empty(),
            !a4_location.get().trim().is_empty(),
            !b1_chronology.get().trim().is_empty(),
            !e1_reporter_name.get().trim().is_empty(),
            !e2_reporter_unit.get().trim().is_empty(),
        ];
        checks.into_iter().filter(|ok| *ok).count()
    };

    let show_section = move |code: &'static str| {
        let cur = active_section.get();
        cur == "all" || cur == code
    };

    let clear_fields = move || {
        for s in [
            a1_title,
            a2_date,
            a3_time,
            a4_location,
            a5_care_room,
            a7_consequence_note,
            b1_chronology,
            b2_info_other,
            c1_patient_name,
            c2_rm_number,
            c3_age,
            c4_gender,
            c5_cost_bearer,
            c5_cost_other,
            c6_admission_date,
            c7_admission_time,
            d1_first_reporter,
            d1_first_reporter_other,
            d2_first_responder,
            d3_immediate_action,
            d5_other_room_history,
            d6_prevention,
            e1_reporter_name,
            e2_reporter_unit,
            e3_report_source,
        ] {
            s.set(String::new());
        }
        a6_victim_count.set("1".into());
        kind.set("KTD".into());
        likelihood.set("jarang".into());
        impact.set("moderat".into());
        b2_info_source.set("Menyaksikan/Mengalami Langsung".into());
        e4_finalization.set(FINALIZATION_OPTIONS[0].into());
    };

    let reset_form = move |_| {
        clear_fields();
        status_message.set(String::new());
        status_is_error.set(false);
    };

    let submit_report = move |_| {
        if submitting.get_untracked() {
            return;
        }
        let title = a1_title.get_untracked().trim().to_owned();
        let date = a2_date.get_untracked().trim().to_owned();
        let location = a4_location.get_untracked().trim().to_owned();
        let chronology = b1_chronology.get_untracked().trim().to_owned();
        let reporter_name = e1_reporter_name.get_untracked().trim().to_owned();
        let reporter_unit = e2_reporter_unit.get_untracked().trim().to_owned();

        if title.is_empty()
            || date.is_empty()
            || location.is_empty()
            || chronology.is_empty()
            || reporter_name.is_empty()
            || reporter_unit.is_empty()
        {
            status_is_error.set(true);
            status_message.set(
                "Lengkapi seluruh bidang wajib bertanda bintang (*): A1, A2, A4, B1, E1, dan E2."
                    .into(),
            );
            return;
        }

        let Some(token) = session_token() else {
            status_is_error.set(true);
            status_message.set(
                "Sesi login aktif diperlukan untuk mengirim laporan IKP ke database. Silakan masuk terlebih dahulu."
                    .into(),
            );
            return;
        };

        let g = ig::grade(&ig::IncidentInput {
            incident_type: kind.get_untracked(),
            likelihood: likelihood.get_untracked(),
            impact: impact.get_untracked(),
        });

        let payload = json!({
            "a1_title": title,
            "a2_date": date,
            "a3_time": a3_time.get_untracked().trim(),
            "a4_location": location,
            "a5_care_room": a5_care_room.get_untracked().trim(),
            "a6_victim_count": a6_victim_count.get_untracked().trim(),
            "a7_consequence_note": a7_consequence_note.get_untracked().trim(),
            "a7_impact_level": impact.get_untracked(),
            "a8_incident_type": kind.get_untracked(),
            "b1_chronology": chronology,
            "b2_info_source": b2_info_source.get_untracked(),
            "b2_info_other": b2_info_other.get_untracked().trim(),
            "c1_patient_name": c1_patient_name.get_untracked().trim(),
            "c2_rm_number": c2_rm_number.get_untracked().trim(),
            "c3_age": c3_age.get_untracked().trim(),
            "c4_gender": c4_gender.get_untracked(),
            "c5_cost_bearer": c5_cost_bearer.get_untracked(),
            "c5_cost_other": c5_cost_other.get_untracked().trim(),
            "c6_admission_date": c6_admission_date.get_untracked().trim(),
            "c7_admission_time": c7_admission_time.get_untracked().trim(),
            "d1_first_reporter": d1_first_reporter.get_untracked(),
            "d1_first_reporter_other": d1_first_reporter_other.get_untracked().trim(),
            "d2_first_responder": d2_first_responder.get_untracked(),
            "d3_immediate_action": d3_immediate_action.get_untracked().trim(),
            "d4_likelihood": likelihood.get_untracked(),
            "d5_other_room_history": d5_other_room_history.get_untracked(),
            "d6_prevention": d6_prevention.get_untracked().trim(),
            "e1_reporter_name": reporter_name,
            "e2_reporter_unit": reporter_unit,
            "e3_report_source": e3_report_source.get_untracked().trim(),
            "e4_finalization": e4_finalization.get_untracked(),
            "grading": g.map(|res| json!({
                "label": res.label,
                "level": res.level,
                "action": res.action,
                "deadline": res.deadline,
            })),
        });

        submitting.set(true);
        status_is_error.set(false);
        status_message.set("Mengirim laporan IKP ke database…".into());

        spawn_local(async move {
            let url = format!("{}/api/safety/incidents/submit", api_origin());
            let req = Request::post(&url)
                .header("Authorization", &format!("Bearer {token}"))
                .header("Content-Type", "application/json")
                .body(payload.to_string());

            match req {
                Ok(built) => match built.send().await {
                    Ok(resp) => {
                        let ok = resp.ok();
                        let body = resp.json::<Value>().await.unwrap_or_default();
                        if ok && body["status"].as_u64() == Some(200) {
                            let code = body["incident_code"].as_str().unwrap_or("IKP");
                            clear_fields();
                            status_is_error.set(false);
                            status_message.set(format!(
                                "Laporan {code} berhasil dikirim dan tersimpan di database."
                            ));
                        } else {
                            let err = body["error"].as_str().unwrap_or("Gagal menyimpan laporan.");
                            status_is_error.set(true);
                            status_message
                                .set(format!("Gagal mengirim laporan ke database ({err})."));
                        }
                    }
                    Err(_) => {
                        status_is_error.set(true);
                        status_message.set(
                            "Tidak dapat terhubung ke server AUREKA. Periksa koneksi lalu coba lagi."
                                .into(),
                        );
                    }
                },
                Err(_) => {
                    status_is_error.set(true);
                    status_message.set("Gagal menyiapkan data laporan.".into());
                }
            }
            submitting.set(false);
        });
    };

    view! {
        <section id="incident-form" class="panel portal workspace-form ikp-form">
            <header class="ikp-header">
                <div class="ikp-header-copy">
                    <div class="ikp-badges">
                        <span class="ikp-badge ikp-badge-confidential">"Rahasia · Internal RSUD SSMA"</span>
                        <span class="ikp-badge ikp-badge-sla">"Batas lapor 2×24 jam"</span>
                    </div>
                    <h2>"Formulir Laporan Insiden Keselamatan Pasien (IKP)"</h2>
                    <p class="hint">
                        "Pelaporan bertujuan untuk pembelajaran dan perbaikan sistem (non-punitive), bukan mencari kesalahan atau menghukum individu."
                    </p>
                </div>
                <div class="ikp-progress-box" aria-live="polite">
                    <div class="ikp-progress-meta">
                        <span>"Kelengkapan wajib"</span>
                        <strong>{move || format!("{} / 6", required_filled())}</strong>
                    </div>
                    <div class="ikp-progress-track" aria-hidden="true">
                        <div
                            class="ikp-progress-fill"
                            style=move || format!("width: {}%", (required_filled() * 100) / 6)
                        ></div>
                    </div>
                </div>
            </header>

            <nav class="ikp-stepper" aria-label="Bagian formulir IKP">
                {[
                    ("all", "Semua bagian"),
                    ("A", "A · Rincian"),
                    ("B", "B · Kronologi"),
                    ("C", "C · Korban"),
                    ("D", "D · Tindak lanjut"),
                    ("E", "E · Pelapor"),
                ]
                .into_iter()
                .map(|(code, label)| {
                    view! {
                        <button
                            type="button"
                            class=move || {
                                if active_section.get() == code {
                                    "ikp-step is-active"
                                } else {
                                    "ikp-step"
                                }
                            }
                            aria-pressed=move || (active_section.get() == code).to_string()
                            on:click=move |_| active_section.set(code.to_owned())
                        >
                            {label}
                        </button>
                    }
                })
                .collect_view()}
            </nav>

            <div class="ikp-layout">
                <div class="ikp-sections">
                    <fieldset class="ikp-section" hidden=move || !show_section("A")>
                        <legend>"Bagian A · Rincian Insiden"</legend>
                        <div class="ikp-grid">
                            <label class="ikp-field-wide">
                                "A1 · Ringkasan / judul insiden *"
                                <input
                                    id="ikp-a1-title"
                                    type="text"
                                    maxlength="240"
                                    placeholder="Tuliskan ringkasan singkat kejadian"
                                    prop:value=move || a1_title.get()
                                    on:input=move |ev| a1_title.set(event_target_value(&ev))
                                />
                            </label>
                            <label>
                                "A2 · Tanggal kejadian *"
                                <input
                                    id="ikp-a2-date"
                                    type="date"
                                    prop:value=move || a2_date.get()
                                    on:input=move |ev| a2_date.set(event_target_value(&ev))
                                />
                            </label>
                            <label>
                                "A3 · Jam kejadian (perkiraan)"
                                <input
                                    id="ikp-a3-time"
                                    type="time"
                                    prop:value=move || a3_time.get()
                                    on:input=move |ev| a3_time.set(event_target_value(&ev))
                                />
                            </label>
                            <label>
                                "A4 · Lokasi / unit kejadian *"
                                <input
                                    id="ikp-a4-location"
                                    type="text"
                                    maxlength="160"
                                    placeholder="Contoh: Poli Kulit, IGD, Ruang Rawat Inap"
                                    prop:value=move || a4_location.get()
                                    on:input=move |ev| a4_location.set(event_target_value(&ev))
                                />
                            </label>
                            <label>
                                "A5 · Ruang perawatan pasien"
                                <input
                                    id="ikp-a5-room"
                                    type="text"
                                    maxlength="160"
                                    placeholder="Kosongkan atau isi '-' bila tidak relevan"
                                    prop:value=move || a5_care_room.get()
                                    on:input=move |ev| a5_care_room.set(event_target_value(&ev))
                                />
                            </label>
                            <label>
                                "A6 · Jumlah korban / pasien terdampak"
                                <input
                                    id="ikp-a6-victims"
                                    type="number"
                                    min="0"
                                    max="500"
                                    step="1"
                                    prop:value=move || a6_victim_count.get()
                                    on:input=move |ev| a6_victim_count.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="ikp-field-wide">
                                "A7 · Uraian akibat dari insiden"
                                <textarea
                                    id="ikp-a7-consequence"
                                    maxlength="1000"
                                    placeholder="Jelaskan akibat klinis atau operasional yang terjadi"
                                    prop:value=move || a7_consequence_note.get()
                                    on:input=move |ev| a7_consequence_note.set(event_target_value(&ev))
                                ></textarea>
                            </label>
                        </div>
                    </fieldset>

                    <fieldset class="ikp-section" hidden=move || !show_section("B")>
                        <legend>"Bagian B · Kronologi Kejadian"</legend>
                        <div class="ikp-grid">
                            <label class="ikp-field-wide">
                                "B1 · Kronologi kejadian *"
                                <textarea
                                    id="ikp-b1-chronology"
                                    maxlength="2000"
                                    placeholder="Uraikan urutan kejadian secara objektif dan kronologis"
                                    prop:value=move || b1_chronology.get()
                                    on:input=move |ev| b1_chronology.set(event_target_value(&ev))
                                ></textarea>
                            </label>
                            <div class="ikp-field-wide ikp-choice-group">
                                <span class="ikp-choice-label">"B2 · Sumber informasi"</span>
                                <div class="ikp-pill-group">
                                    {["Menyaksikan/Mengalami Langsung", "Informasi dari pihak lain"]
                                        .into_iter()
                                        .map(|opt| {
                                            view! {
                                                <button
                                                    type="button"
                                                    class=move || {
                                                        if b2_info_source.get() == opt {
                                                            "ikp-pill is-selected"
                                                        } else {
                                                            "ikp-pill"
                                                        }
                                                    }
                                                    on:click=move |_| b2_info_source.set(opt.to_owned())
                                                >
                                                    {opt}
                                                </button>
                                            }
                                        })
                                        .collect_view()}
                                </div>
                                <input
                                    id="ikp-b2-other"
                                    type="text"
                                    maxlength="200"
                                    hidden=move || b2_info_source.get() == "Menyaksikan/Mengalami Langsung"
                                    placeholder="Sebutkan sumber informasi (mis. laporan dokter sebelum pelayanan)"
                                    prop:value=move || b2_info_other.get()
                                    on:input=move |ev| b2_info_other.set(event_target_value(&ev))
                                />
                            </div>
                        </div>
                    </fieldset>

                    <fieldset class="ikp-section" hidden=move || !show_section("C")>
                        <legend>"Bagian C · Identitas Korban"</legend>
                        <div class="ikp-grid">
                            <label>
                                "C1 · Nama pasien"
                                <input
                                    id="ikp-c1-name"
                                    type="text"
                                    maxlength="120"
                                    prop:value=move || c1_patient_name.get()
                                    on:input=move |ev| c1_patient_name.set(event_target_value(&ev))
                                />
                            </label>
                            <label>
                                "C2 · Nomor rekam medis (No. RM)"
                                <input
                                    id="ikp-c2-rm"
                                    type="text"
                                    maxlength="60"
                                    prop:value=move || c2_rm_number.get()
                                    on:input=move |ev| c2_rm_number.set(event_target_value(&ev))
                                />
                            </label>
                            <label>
                                "C3 · Umur / tanggal lahir"
                                <input
                                    id="ikp-c3-age"
                                    type="text"
                                    maxlength="60"
                                    prop:value=move || c3_age.get()
                                    on:input=move |ev| c3_age.set(event_target_value(&ev))
                                />
                            </label>
                            <label>
                                "C4 · Jenis kelamin"
                                <select
                                    id="ikp-c4-gender"
                                    prop:value=move || c4_gender.get()
                                    on:change=move |ev| c4_gender.set(event_target_value(&ev))
                                >
                                    <option value="">"Pilih jenis kelamin"</option>
                                    <option value="Laki-Laki">"Laki-Laki"</option>
                                    <option value="Perempuan">"Perempuan"</option>
                                </select>
                            </label>
                            <label>
                                "C5 · Penanggung biaya"
                                <select
                                    id="ikp-c5-cost"
                                    prop:value=move || c5_cost_bearer.get()
                                    on:change=move |ev| c5_cost_bearer.set(event_target_value(&ev))
                                >
                                    <option value="">"Pilih penanggung biaya"</option>
                                    {COST_BEARERS
                                        .into_iter()
                                        .map(|opt| view! { <option value=opt>{opt}</option> })
                                        .collect_view()}
                                </select>
                            </label>
                            <label hidden=move || c5_cost_bearer.get() != "Lainnya">
                                "C5 · Keterangan penanggung biaya lain"
                                <input
                                    id="ikp-c5-other"
                                    type="text"
                                    maxlength="120"
                                    prop:value=move || c5_cost_other.get()
                                    on:input=move |ev| c5_cost_other.set(event_target_value(&ev))
                                />
                            </label>
                            <label>
                                "C6 · Tanggal masuk rumah sakit"
                                <input
                                    id="ikp-c6-admit-date"
                                    type="date"
                                    prop:value=move || c6_admission_date.get()
                                    on:input=move |ev| c6_admission_date.set(event_target_value(&ev))
                                />
                            </label>
                            <label>
                                "C7 · Jam masuk rumah sakit"
                                <input
                                    id="ikp-c7-admit-time"
                                    type="time"
                                    prop:value=move || c7_admission_time.get()
                                    on:input=move |ev| c7_admission_time.set(event_target_value(&ev))
                                />
                            </label>
                        </div>
                    </fieldset>

                    <fieldset class="ikp-section" hidden=move || !show_section("D")>
                        <legend>"Bagian D · Tindak Lanjut"</legend>
                        <div class="ikp-grid">
                            <label>
                                "D1 · Orang yang pertama kali melaporkan / menemukan"
                                <select
                                    id="ikp-d1-reporter"
                                    prop:value=move || d1_first_reporter.get()
                                    on:change=move |ev| d1_first_reporter.set(event_target_value(&ev))
                                >
                                    <option value="">"Pilih pelapor pertama"</option>
                                    {FIRST_REPORTERS
                                        .into_iter()
                                        .map(|opt| view! { <option value=opt>{opt}</option> })
                                        .collect_view()}
                                </select>
                            </label>
                            <label hidden=move || d1_first_reporter.get() != "Lainnya">
                                "D1 · Keterangan pelapor lain"
                                <input
                                    id="ikp-d1-other"
                                    type="text"
                                    maxlength="120"
                                    prop:value=move || d1_first_reporter_other.get()
                                    on:input=move |ev| d1_first_reporter_other.set(event_target_value(&ev))
                                />
                            </label>
                            <label>
                                "D2 · Petugas pertama melakukan tindakan penyelamatan"
                                <select
                                    id="ikp-d2-responder"
                                    prop:value=move || d2_first_responder.get()
                                    on:change=move |ev| d2_first_responder.set(event_target_value(&ev))
                                >
                                    <option value="">"Pilih petugas penyelamatan"</option>
                                    {FIRST_RESPONDERS
                                        .into_iter()
                                        .map(|opt| view! { <option value=opt>{opt}</option> })
                                        .collect_view()}
                                </select>
                            </label>
                            <label>
                                "D5 · Kejadian yang sama pernah terjadi di ruangan lain"
                                <select
                                    id="ikp-d5-other-room"
                                    prop:value=move || d5_other_room_history.get()
                                    on:change=move |ev| d5_other_room_history.set(event_target_value(&ev))
                                >
                                    <option value="">"Pilih jawaban"</option>
                                    <option value="Ya">"Ya"</option>
                                    <option value="Tidak">"Tidak"</option>
                                    <option value="Kurang Tahu">"Kurang Tahu"</option>
                                </select>
                            </label>
                            <label class="ikp-field-wide">
                                "D3 · Tindakan yang segera dilakukan"
                                <textarea
                                    id="ikp-d3-action"
                                    maxlength="1000"
                                    placeholder="Tindakan penyelamatan atau pengamanan awal yang langsung dilakukan"
                                    prop:value=move || d3_immediate_action.get()
                                    on:input=move |ev| d3_immediate_action.set(event_target_value(&ev))
                                ></textarea>
                            </label>
                            <label class="ikp-field-wide">
                                "D6 · Langkah pencegahan sementara"
                                <textarea
                                    id="ikp-d6-prevention"
                                    maxlength="1000"
                                    placeholder="Langkah pencegahan sementara pada tingkat petugas pelayanan"
                                    prop:value=move || d6_prevention.get()
                                    on:input=move |ev| d6_prevention.set(event_target_value(&ev))
                                ></textarea>
                            </label>
                        </div>
                    </fieldset>

                    <fieldset class="ikp-section" hidden=move || !show_section("E")>
                        <legend>"Bagian E · Pembuat Laporan & Finalisasi"</legend>
                        <p class="hint">"Identitas pelapor dirahasiakan sesuai kebijakan keselamatan pasien."</p>
                        <div class="ikp-grid">
                            <label>
                                "E1 · Nama pembuat laporan *"
                                <input
                                    id="ikp-e1-name"
                                    type="text"
                                    maxlength="120"
                                    prop:value=move || e1_reporter_name.get()
                                    on:input=move |ev| e1_reporter_name.set(event_target_value(&ev))
                                />
                            </label>
                            <label>
                                "E2 · Unit kerja *"
                                <input
                                    id="ikp-e2-unit"
                                    type="text"
                                    maxlength="120"
                                    prop:value=move || e2_reporter_unit.get()
                                    on:input=move |ev| e2_reporter_unit.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="ikp-field-wide">
                                "E3 · Sumber laporan / peran"
                                <input
                                    id="ikp-e3-source"
                                    type="text"
                                    maxlength="120"
                                    placeholder="Contoh: Perawat Pelaksana, Dokter Jaga, Farmasi"
                                    prop:value=move || e3_report_source.get()
                                    on:input=move |ev| e3_report_source.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="ikp-field-wide">
                                "E4 · Finalisasi laporan"
                                <select
                                    id="ikp-e4-finalization"
                                    prop:value=move || e4_finalization.get()
                                    on:change=move |ev| e4_finalization.set(event_target_value(&ev))
                                >
                                    {FINALIZATION_OPTIONS
                                        .into_iter()
                                        .map(|opt| view! { <option value=opt>{opt}</option> })
                                        .collect_view()}
                                </select>
                            </label>
                        </div>
                    </fieldset>

                    <div class="actions ikp-actions">
                        <button
                            id="ikp-submit-report"
                            type="button"
                            disabled=move || submitting.get()
                            on:click=submit_report
                        >
                            {move || {
                                if submitting.get() {
                                    "Mengirim ke database…"
                                } else {
                                    "Kirim Laporan IKP"
                                }
                            }}
                        </button>
                        <button
                            type="button"
                            class="secondary"
                            disabled=move || submitting.get()
                            on:click=reset_form
                        >
                            "Reset formulir"
                        </button>
                    </div>
                    <p
                        id="ikp-status"
                        role="status"
                        class=move || {
                            if status_is_error.get() {
                                "ikp-status is-error"
                            } else {
                                "ikp-status"
                            }
                        }
                    >
                        {move || status_message.get()}
                    </p>
                </div>

                <aside class="ikp-grading-aside" aria-label="Matriks grading risiko insiden">
                    <div class="ikp-grading-card">
                        <h3>"Grading risiko insiden"</h3>
                        <p class="hint">
                            "A8 (Jenis), D4 (Probabilitas), dan A7 (Dampak) dihitung otomatis sesuai matriks risiko IKP."
                        </p>
                        <div class="ikp-grading-controls">
                            <label>
                                "A8 · Jenis insiden"
                                <select
                                    id="incident-kind"
                                    prop:value=move || kind.get()
                                    on:change=move |ev| kind.set(event_target_value(&ev))
                                >
                                    {aureka_engine::public_feed::INCIDENT_TYPES
                                        .into_iter()
                                        .map(|s| view! { <option value=s>{s}</option> })
                                        .collect_view()}
                                </select>
                            </label>
                            <label>
                                "D4 · Probabilitas (ruangan ini)"
                                <select
                                    id="incident-likelihood"
                                    prop:value=move || likelihood.get()
                                    on:change=move |ev| likelihood.set(event_target_value(&ev))
                                >
                                    {[
                                        "",
                                        "sangat jarang",
                                        "jarang",
                                        "mungkin",
                                        "sering",
                                        "sangat sering",
                                    ]
                                    .into_iter()
                                    .map(|s| {
                                        view! { <option value=s>{likelihood_label(s)}</option> }
                                    })
                                    .collect_view()}
                                </select>
                            </label>
                            <label>
                                "A7 · Tingkat dampak"
                                <select
                                    id="incident-impact"
                                    prop:value=move || impact.get()
                                    on:change=move |ev| impact.set(event_target_value(&ev))
                                >
                                    {[
                                        "",
                                        "tidak signifikan",
                                        "minor",
                                        "moderat",
                                        "mayor",
                                        "katastropik",
                                    ]
                                    .into_iter()
                                    .map(|s| view! { <option value=s>{impact_label(s)}</option> })
                                    .collect_view()}
                                </select>
                            </label>
                        </div>

                        <div id="incident-summary" class="portal-card ikp-grade-result" aria-live="polite">
                            {move || match grading() {
                                Some(g) => view! {
                                    <span class=grade_band_class(g.label)>
                                        {format!("{} · {}", g.label, g.level)}
                                    </span>
                                    <p class="ikp-grade-action">{g.action}</p>
                                    <p class="ikp-grade-deadline">{g.deadline}</p>
                                }
                                .into_any(),
                                None => view! {
                                    <span class="ikp-band ikp-band-neutral">"Belum dapat dinilai"</span>
                                    <p class="hint">"Pilih probabilitas dan dampak untuk menghitung pita risiko."</p>
                                }
                                .into_any(),
                            }}
                        </div>
                    </div>
                </aside>
            </div>
        </section>
    }
}
