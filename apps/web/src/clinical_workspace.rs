//! Modern interactive Clinical Pathway workspace with SOAP-to-CP auto-fill.
//! Purely client-side WASM evaluation using official aureka_engine formulas.
use aureka_engine::clinical_pathway_soap::{
    self as soap, AutoItemStatus, DiagnosisMatch, ItemCheckState,
};
use aureka_engine::clinical_pathway_templates::{CP_TEMPLATES, CpTemplate, find_template};
use leptos::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::wasm_bindgen::JsCast;

const LIST: &str = "#/peningkatan-kinerja-klinis/clinical-pathway";

pub use aureka_contracts::navigation::diagnosis_slug;

fn initial_states(template: &'static CpTemplate) -> Vec<ItemCheckState> {
    template
        .items
        .iter()
        .map(|it| ItemCheckState {
            item_id: it.id.to_owned(),
            required: it.required,
            checked_days: Vec::new(),
            status: AutoItemStatus::Pending,
            confidence: 0,
            matched_terms: Vec::new(),
            variance_note: String::new(),
        })
        .collect()
}

fn synthetic_soap_sample(slug: &str) -> &'static str {
    match slug {
        "stroke-ischemic" => {
            "2026-08-22 Dokter IGD: Asesmen awal medis. S: Kelemahan anggota gerak kanan mendadak. O: GCS 15, TD: 160/90, Nadi 84, RR 20, SpO2 98%. A: Stroke Iskemik (I63). P: Head CT Scan tanpa kontras, Darah Rutin, GDS, Elektrolit, Ureum Kreatinin, Profil Lipid, EKG, IVFD NaCl 0.9%, Aspilet 160mg, Citicolin 2x500mg, Atorvastatin 20mg.\n\
             2026-08-23 Dokter Spesialis Neurologi (Sp.N): Visite perkembangan harian. NIHSS 6. Lanjut Aspilet 80mg, Clopidogrel 75mg, Citicolin, Atorvastatin, Amlodipin 10mg. Konsul Gizi: Diet rendah garam, skrining ADIME. Farmasi Klinis: Rekonsiliasi obat dan telaah interaksi.\n\
             2026-08-24 Fisioterapis: Mobilisasi bertahap dan latihan ROM pasif. Perawat: Monitoring TTV, skrining risiko jatuh Morse, edukasi keluarga persiapan discharge dan kontrol rawat jalan."
        }
        "stroke-haemoragic" => {
            "2026-08-22 Dokter IGD: Asesmen awal medis. S: Nyeri kepala hebat, penurunan kesadaran. O: GCS 12, TD: 195/110, Nadi 92, SpO2 97%. A: Stroke Hemoragik / ICH (I61.9). P: Head CT Scan tanpa kontras, Darah Rutin, PT/APTT/INR, GDS, Elektrolit, EKG, Nicardipin drip, Manitol 20%, Omeprazol IV.\n\
             2026-08-23 Sp.N: Visite harian, evaluasi GCS dan tekanan darah. Perawat: Monitoring TTV ketat, elevasi kepala 30 derajat, skrining risiko jatuh. Gizi: Diet cair via NGT.\n\
             2026-08-24 Fisioterapis: Positioning dan ROM pasif. Farmasi: Rekonsiliasi obat dan pemantauan efek samping."
        }
        "dbd" => {
            "2026-09-10 Dokter IGD: Asesmen awal medis. S: Demam hari ke-4, nyeri ulu hati, mual. O: TD 100/70, Nadi 96, Suhu 38.4, Trombosit 68.000, Hematokrit 47%, NS1 positif. A: Demam Berdarah Dengue dengan Warning Sign (A91). P: Infus RL, cek darah rutin serial, Paracetamol, Omeprazol.\n\
             2026-09-11 Sp.PD: Visite harian, evaluasi hematokrit dan trombosit. Perawat: Monitoring TTV, balance cairan, edukasi tanda bahaya. Gizi: Diet lunak tinggi cairan."
        }
        "sc-elektif" => {
            "2026-09-14 Sp.OG: Asesmen awal rawat jalan, rencana Sectio Caesarea Elektif (O82.0). Konsul Sp.An pra anestesi spinal. Lab: Darah rutin, PT/APTT, GDS.\n\
             2026-09-15 Tindakan SC Elektif, antibiotik profilaksis Cefazolin IV, analgetik Ketorolac & Paracetamol. Bidan: Monitoring TTV, kontraksi uterus, TFU, lochea, IMD.\n\
             2026-09-16 Mobilisasi dini pasca operasi, perawatan luka operasi, edukasi laktasi dan rencana discharge."
        }
        "mastektomi" => {
            "2026-09-18 Sp.B: Asesmen awal Ca Mammae (C50.9), rencana Mastektomi. Konsul Sp.An dan Sp.PD. Lab darah rutin, fungsi hati, fungsi ginjal, Rontgen Thorax, EKG.\n\
             2026-09-19 Operasi Mastektomi, antibiotik profilaksis, analgetik, evaluasi drain. Perawat: Monitoring TTV, skala nyeri VAS, perawatan luka.\n\
             2026-09-20 Fisioterapis: Latihan ROM bahu bertahap. Edukasi perawatan drain dan kontrol."
        }
        "histerektomi" => {
            "2026-09-20 Sp.OG: Asesmen awal Mioma Uteri, rencana Histerektomi (Z90.710). Konsul Sp.An. Lab darah rutin, koagulasi, EKG.\n\
             2026-09-21 Tindakan Histerektomi, antibiotik profilaksis, analgetik. Perawat: Monitoring TTV, balans cairan, skala nyeri.\n\
             2026-09-22 Mobilisasi bertahap, diet lunak, edukasi pulang dan kontrol."
        }
        "soft-tissue-tumor" => {
            "2026-09-22 Sp.B: Asesmen awal Soft Tissue Tumor (D21.9), ukuran > 5 cm. Konsul Sp.An. Lab darah rutin, GDS.\n\
             2026-09-23 Eksisi Soft Tissue Tumor, kirim jaringan PA, analgetik Paracetamol. Perawat: Monitoring TTV dan luka operasi.\n\
             2026-09-24 Evaluasi luka kering, edukasi perawatan luka dan rencana discharge."
        }
        _ => {
            "2026-09-25 Dokter IGD / Sp.A: Asesmen awal neonatus, Apgar Score 5/7. A: Asfiksia Ringan-Sedang pada Bayi Baru Lahir (P21.9). P: Resusitasi neonatus, oksigenasi, jaga kehangatan, monitoring TTV dan SpO2, cek GDS dan darah rutin.\n\
             2026-09-26 Sp.A: Visite harian, evaluasi napas (Downes score), asupan ASI/nutrisi. Perawat: Monitoring suhu, edukasi ibu perawatan bayi dan rencana pulang."
        }
    }
}

fn status_label(status: AutoItemStatus) -> &'static str {
    match status {
        AutoItemStatus::Compliant => "Patuh",
        AutoItemStatus::NonCompliant => "Tidak patuh",
        AutoItemStatus::Pending => "Pending",
        AutoItemStatus::Excluded => "Eksklusi",
    }
}

fn status_class(status: AutoItemStatus) -> &'static str {
    match status {
        AutoItemStatus::Compliant => "cp-status-pill is-compliant",
        AutoItemStatus::NonCompliant => "cp-status-pill is-noncompliant",
        AutoItemStatus::Pending => "cp-status-pill is-pending",
        AutoItemStatus::Excluded => "cp-status-pill is-excluded",
    }
}

fn next_status(status: AutoItemStatus) -> AutoItemStatus {
    match status {
        AutoItemStatus::Pending => AutoItemStatus::Compliant,
        AutoItemStatus::Compliant => AutoItemStatus::NonCompliant,
        AutoItemStatus::NonCompliant => AutoItemStatus::Excluded,
        AutoItemStatus::Excluded => AutoItemStatus::Pending,
    }
}

#[component]
fn DiagnosisLibrary(search: RwSignal<String>) -> impl IntoView {
    let quick_soap = RwSignal::new(String::new());
    let detected = Memo::new(move |_| {
        let text = quick_soap.get();
        if text.trim().is_empty() {
            Vec::<DiagnosisMatch>::new()
        } else {
            soap::detect_diagnosis_candidates(&text)
        }
    });

    view! {
        <section id="cp-diagnosis-list" class="workspace-form cp-library-section">
            <div class="cp-section-head">
                <div>
                    <h2>"Daftar diagnosis Clinical Pathway"</h2>
                    <p>"Pilih salah satu dari 8 template Clinical Pathway RSUD SSMA atau unggah/tempel SOAP untuk deteksi otomatis."</p>
                </div>
                <span class="cp-badge-count">{format!("{} Template Aktif", CP_TEMPLATES.len())}</span>
            </div>

            <div class="cp-search-bar">
                <div class="cp-search-field">
                    <label for="cp-diagnosis-search">"Cari nama, kode pathway, atau ICD-10"</label>
                    <input id="cp-diagnosis-search" type="search" maxlength="100"
                        placeholder="Contoh: Stroke, I63, DBD, A91, SC, Mastektomi..."
                        prop:value=move || search.get()
                        on:input=move |event| search.set(event_target_value(&event))/>
                </div>
                <button type="button" class="secondary" id="cp-diagnosis-clear"
                    disabled=move || search.get().is_empty()
                    on:click=move |_| search.set(String::new())>"Hapus pencarian"</button>
            </div>

            {move || {
                let query = search.get().trim().to_lowercase();
                let rows: Vec<_> = CP_TEMPLATES.iter()
                    .filter(|item| {
                        format!("{} {} {} {}", item.title, item.icd10, item.code, item.slug)
                            .to_lowercase()
                            .contains(&query)
                    })
                    .collect();
                let total = rows.len();
                view! {
                    <p id="cp-diagnosis-result-count" role="status" class="cp-result-count">
                        {if total == 0 {
                            "Tidak ada diagnosis Clinical Pathway yang cocok.".to_owned()
                        } else {
                            format!("{total} diagnosis Clinical Pathway ditemukan.")
                        }}
                    </p>
                    <ul class="portal-grid cp-diagnosis-grid">
                        {rows.into_iter().map(|item| {
                            let href = format!("{LIST}/{}", item.slug);
                            view! {
                                <li class="portal-card cp-diagnosis-card" data-cp-code=item.code>
                                    <div class="cp-card-top">
                                        <span class="cp-code-chip">{item.code}</span>
                                        <span class="cp-icd-chip">{format!("ICD-10 {}", item.icd10)}</span>
                                    </div>
                                    <a class="workspace-shortcut cp-card-title" href=href>{item.title}</a>
                                    <p class="cp-card-meta">
                                        {format!("Target LOS {} hari · {} item tindakan PPA", item.expected_los_days, item.items.len())}
                                    </p>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }
            }}

            <div class="cp-quick-detect">
                <h3>"Deteksi cepat diagnosis dari catatan SOAP / CPPT"</h3>
                <p>"Tempel ringkasan SOAP untuk mendeteksi template Clinical Pathway yang paling sesuai sebelum mengisi formulir."</p>
                <textarea id="cp-quick-soap" rows="3"
                    placeholder="Tempel teks SOAP / CPPT di sini (misal: S/O/A/P, hasil lab, CT Scan, terapi)..."
                    prop:value=move || quick_soap.get()
                    on:input=move |ev| quick_soap.set(event_target_value(&ev))/>
                {move || {
                    let matches = detected.get();
                    if matches.is_empty() {
                        view! { <div/> }.into_any()
                    } else {
                        view! {
                            <div class="cp-detect-results" role="status">
                                {matches.into_iter().take(3).map(|m| {
                                    let href = format!("{LIST}/{}", m.slug);
                                    view! {
                                        <a class="cp-detect-chip" href=href>
                                            <strong>{m.title}</strong>
                                            <span>{format!("ICD-10 {} · Kecocokan {}%", m.icd10, m.confidence_pct)}</span>
                                        </a>
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any()
                    }
                }}
            </div>
        </section>
    }
}

#[component]
fn PathwayFormDetail(template: &'static CpTemplate, search: RwSignal<String>) -> impl IntoView {
    let library_open = RwSignal::new(false);
    let soap_text = RwSignal::new(String::new());
    let upload_status = RwSignal::new(String::new());
    let states = RwSignal::new(initial_states(template));
    let detected_los = RwSignal::new(0u8);
    let detected_dates = RwSignal::new(Vec::<String>::new());
    let auto_matched = RwSignal::new(0usize);
    let other_matches = RwSignal::new(Vec::<DiagnosisMatch>::new());
    let bagian_filter = RwSignal::new("ALL".to_owned());
    let status_filter = RwSignal::new("ALL".to_owned());
    let item_search = RwSignal::new(String::new());

    // Live official AUREKA INM metrics
    let metrics = Memo::new(move |_| {
        let current = states.get();
        soap::evaluate_checklist(template, &current)
    });

    let run_autofill = move |raw: String| {
        let result = soap::autofill_from_soap(template, &raw);
        detected_los.set(result.detected_los_days);
        detected_dates.set(result.detected_dates);
        auto_matched.set(result.auto_matched_count);
        states.set(result.items);
        let candidates = soap::detect_diagnosis_candidates(&raw);
        other_matches.set(
            candidates
                .into_iter()
                .filter(|c| c.slug != template.slug)
                .take(2)
                .collect(),
        );
    };

    let on_file_upload = move |ev: web_sys::Event| {
        let Some(input) = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(files) = input.files() else {
            return;
        };
        let Some(file) = files.get(0) else {
            return;
        };
        let fname = file.name();
        upload_status.set(format!("Membaca berkas {fname}..."));
        let promise = file.text();
        wasm_bindgen_futures::spawn_local(async move {
            match JsFuture::from(promise).await {
                Ok(val) => {
                    let text = val.as_string().unwrap_or_default();
                    if text.trim().is_empty() {
                        upload_status.set(format!(
                            "Berkas {fname} tidak berisi teks yang dapat dibaca. Gunakan ekspor .txt/.md/.csv atau tempel teks SOAP."
                        ));
                    } else {
                        soap_text.set(text.clone());
                        run_autofill(text);
                        upload_status.set(format!(
                            "Berkas {fname} berhasil diproses dan mengisi formulir CP otomatis."
                        ));
                    }
                }
                Err(_) => {
                    upload_status.set(format!("Gagal membaca berkas {fname}."));
                }
            }
        });
    };

    let days_range: Vec<u8> = (1..=template.expected_los_days).collect();

    view! {
        <div class="cp-adaptive-layout" data-library-open=move || library_open.get().to_string()>
            {move || library_open.get().then(|| view! {
                <aside class="cp-context-library" aria-label="Daftar diagnosis">
                    <DiagnosisLibrary search=search/>
                </aside>
            })}
            <section id="cp-diagnosis-detail" class="cp-detail-workspace" data-diagnosis=template.slug>
                <div class="cp-detail-actions">
                    <a class="workspace-shortcut" href=LIST>"Kembali ke daftar diagnosis"</a>
                    <button type="button" class="secondary" id="cp-library-toggle"
                        aria-pressed=move || library_open.get().to_string()
                        aria-expanded=move || library_open.get().to_string()
                        on:click=move |_| library_open.update(|open| *open = !*open)>
                        {move || if library_open.get() { "Tutup daftar diagnosis" } else { "Tampilkan daftar diagnosis" }}
                    </button>
                </div>

                <header class="cp-hero-header">
                    <div class="cp-hero-badges">
                        <span class="cp-code-chip">{template.code}</span>
                        <span class="cp-icd-chip">{format!("ICD-10 {}", template.icd10)}</span>
                        <span class="cp-los-chip">{format!("Target LOS {} hari", template.expected_los_days)}</span>
                        <span class="cp-items-chip">{format!("{} item PPA", template.items.len())}</span>
                    </div>
                    <h2>{template.title}</h2>
                    {(!template.special_note.is_empty()).then(|| view! {
                        <p class="cp-special-note">
                            <strong>"Catatan khusus: "</strong>{template.special_note}
                        </p>
                    })}
                </header>

                // Official 3 AUREKA INM Metrics Cards
                <div class="portal-grid cp-kpi-grid" aria-live="polite">
                    {move || {
                        let m = metrics.get();
                        let ppa = &m.official_inm_ppa.rate;
                        let comp = &m.required_component_completeness;
                        let ep = &m.patient_episode_compliance;
                        let ppa_pct = ppa.percentage.map_or_else(|| "-".to_owned(), |v| format!("{v:.2}%"));
                        let comp_pct = comp.percentage.map_or_else(|| "-".to_owned(), |v| format!("{v:.2}%"));
                        let ep_pct = ep.percentage.map_or_else(|| "-".to_owned(), |v| format!("{v:.2}%"));
                        let target_badge = match m.official_inm_ppa.achieved {
                            Some(true) => "Target INM >= 80% tercapai",
                            Some(false) => "Di bawah target INM 80%",
                            None => "Menunggu pengisian item",
                        };
                        let los_now = detected_los.get();
                        let los_text = if los_now == 0 {
                            format!("Target {} hari", template.expected_los_days)
                        } else {
                            let diff = los_now as i16 - template.expected_los_days as i16;
                            if diff > 0 {
                                format!("Terdeteksi {} hari (+{} hari varians)", los_now, diff)
                            } else {
                                format!("Terdeteksi {} hari (sesuai target)", los_now)
                            }
                        };
                        view! {
                            <article class="portal-card cp-kpi-card">
                                <h3>"INM PPA"</h3>
                                <p class="portal-value">{ppa_pct}</p>
                                <p class="cp-kpi-sub">{target_badge}</p>
                                <p class="cp-kpi-meta">{format!("{} / {} · Pending {} · Eksklusi {}",
                                    ppa.numerator, ppa.denominator, ppa.pending, ppa.excluded)}</p>
                            </article>
                            <article class="portal-card cp-kpi-card">
                                <h3>"Kelengkapan komponen wajib"</h3>
                                <p class="portal-value">{comp_pct}</p>
                                <p class="cp-kpi-sub">{format!("Auto-fill: {} item terdeteksi", auto_matched.get())}</p>
                                <p class="cp-kpi-meta">{format!("{} / {} · Pending {} · Eksklusi {}",
                                    comp.numerator, comp.denominator, comp.pending, comp.excluded)}</p>
                            </article>
                            <article class="portal-card cp-kpi-card">
                                <h3>"Kepatuhan episode & LOS"</h3>
                                <p class="portal-value">{ep_pct}</p>
                                <p class="cp-kpi-sub">{los_text}</p>
                                <p class="cp-kpi-meta">{format!("{} / {} · Pending {} · Eksklusi {}",
                                    ep.numerator, ep.denominator, ep.pending, ep.excluded)}</p>
                            </article>
                        }
                    }}
                </div>

                // SOAP Auto-Fill Studio
                <section class="cp-soap-studio" aria-label="Pengisian otomatis dari SOAP">
                    <div class="cp-soap-head">
                        <div>
                            <h3>"Pengisian Otomatis dari Catatan SOAP / CPPT"</h3>
                            <p>"Unggah berkas teks SOAP (.txt, .md, .csv) atau tempel CPPT harian. Sistem memetakan tanggal rawat, peran PPA, terapi, lab, radiologi, dan edukasi ke matriks hari rawat secara lokal di browser."</p>
                        </div>
                        <div class="cp-soap-actions">
                            <label class="secondary cp-upload-btn" for="cp-soap-file">
                                "Unggah berkas SOAP"
                            </label>
                            <input id="cp-soap-file" type="file" accept=".txt,.md,.csv,.json" class="sr-only"
                                on:change=on_file_upload/>
                            <button type="button" class="secondary" id="cp-soap-sample"
                                on:click=move |_| {
                                    let sample = synthetic_soap_sample(template.slug).to_owned();
                                    soap_text.set(sample.clone());
                                    run_autofill(sample);
                                    upload_status.set("Contoh SOAP sintetis dimuat dan dipetakan ke formulir CP.".to_owned());
                                }>
                                "Muat contoh SOAP sintetis"
                            </button>
                        </div>
                    </div>

                    <textarea id="cp-soap-input" rows="5"
                        placeholder="Tempel catatan SOAP / CPPT harian (S / O / A / P, tanggal rawat, terapi, hasil lab, CT Scan, konsultasi, edukasi)..."
                        prop:value=move || soap_text.get()
                        on:input=move |ev| soap_text.set(event_target_value(&ev))/>

                    <div class="cp-soap-footer">
                        <div class="cp-soap-buttons">
                            <button type="button" id="cp-soap-run"
                                on:click=move |_| {
                                    let text = soap_text.get();
                                    run_autofill(text);
                                    upload_status.set("Formula auto-fill SOAP selesai dijalankan.".to_owned());
                                }>
                                "Jalankan Auto-Fill CP"
                            </button>
                            <button type="button" class="secondary" id="cp-soap-reset"
                                on:click=move |_| {
                                    soap_text.set(String::new());
                                    states.set(initial_states(template));
                                    detected_los.set(0);
                                    detected_dates.set(Vec::new());
                                    auto_matched.set(0);
                                    other_matches.set(Vec::new());
                                    upload_status.set("Formulir dikembalikan ke kondisi awal.".to_owned());
                                }>
                                "Reset formulir"
                            </button>
                        </div>
                        {move || {
                            let msg = upload_status.get();
                            (!msg.is_empty()).then(|| view! {
                                <p class="cp-upload-status" role="status">{msg}</p>
                            })
                        }}
                    </div>

                    {move || {
                        let dates = detected_dates.get();
                        let alts = other_matches.get();
                        if dates.is_empty() && alts.is_empty() {
                            view! { <div/> }.into_any()
                        } else {
                            view! {
                                <div class="cp-soap-insights">
                                    {(!dates.is_empty()).then(|| view! {
                                        <div class="cp-date-strip">
                                            <span class="cp-insight-label">"Linimasa hari rawat:"</span>
                                            {dates.into_iter().enumerate().map(|(idx, d)| view! {
                                                <span class="cp-day-pill">{format!("H{} · {}", idx + 1, d)}</span>
                                            }).collect_view()}
                                        </div>
                                    })}
                                    {(!alts.is_empty()).then(|| view! {
                                        <div class="cp-alt-strip">
                                            <span class="cp-insight-label">"Diagnosis lain yang juga cocok di SOAP:"</span>
                                            {alts.into_iter().map(|m| {
                                                let href = format!("{LIST}/{}", m.slug);
                                                view! {
                                                    <a class="cp-alt-link" href=href>
                                                        {format!("{} ({}%)", m.title, m.confidence_pct)}
                                                    </a>
                                                }
                                            }).collect_view()}
                                        </div>
                                    })}
                                </div>
                            }.into_any()
                        }
                    }}
                </section>

                // Filter bar for the CP checklist matrix
                <div class="cp-matrix-toolbar">
                    <div class="cp-filter-group" role="tablist" aria-label="Filter bagian Clinical Pathway">
                        {[("ALL", "Semua bagian"), ("BAGIAN A", "Bagian A · Medis"), ("BAGIAN B", "Bagian B · Keperawatan"), ("BAGIAN C", "Bagian C · Farmasi & Gizi"), ("BAGIAN D", "Bagian D · Penunjang")].into_iter().map(|(val, lbl)| {
                            let val_s = val.to_owned();
                            let val_click = val.to_owned();
                            view! {
                                <button type="button"
                                    class=move || if bagian_filter.get() == val_s { "cp-tab-btn is-active" } else { "cp-tab-btn" }
                                    on:click=move |_| bagian_filter.set(val_click.clone())>
                                    {lbl}
                                </button>
                            }
                        }).collect_view()}
                    </div>
                    <div class="cp-filter-controls">
                        <input type="search" class="cp-item-search" placeholder="Filter item tindakan atau PPA..."
                            prop:value=move || item_search.get()
                            on:input=move |ev| item_search.set(event_target_value(&ev))/>
                        <select aria-label="Filter status kepatuhan"
                            on:change=move |ev| status_filter.set(event_target_value(&ev))>
                            <option value="ALL">"Semua status"</option>
                            <option value="compliant">"Patuh"</option>
                            <option value="non_compliant">"Tidak patuh"</option>
                            <option value="pending">"Pending"</option>
                            <option value="excluded">"Eksklusi"</option>
                        </select>
                    </div>
                </div>

                // Interactive Day-by-Day Clinical Pathway Matrix
                <div class="cp-matrix-wrap">
                    <table class="cp-matrix-table">
                        <thead>
                            <tr>
                                <th scope="col">"PPA & Kelompok"</th>
                                <th scope="col">"Item / Tindakan & Bukti SOAP"</th>
                                {days_range.iter().map(|d| view! {
                                    <th scope="col" class="cp-day-col">{format!("H{d}")}</th>
                                }).collect_view()}
                                <th scope="col">"Status"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || {
                                let cur_states = states.get();
                                let b_filter = bagian_filter.get();
                                let s_filter = status_filter.get();
                                let q = item_search.get().trim().to_lowercase();

                                template.items.iter().enumerate().filter(|(idx, it)| {
                                    let st = &cur_states[*idx];
                                    let bagian_ok = b_filter == "ALL" || it.bagian.starts_with(&b_filter);
                                    let status_ok = match s_filter.as_str() {
                                        "compliant" => st.status == AutoItemStatus::Compliant,
                                        "non_compliant" => st.status == AutoItemStatus::NonCompliant,
                                        "pending" => st.status == AutoItemStatus::Pending,
                                        "excluded" => st.status == AutoItemStatus::Excluded,
                                        _ => true,
                                    };
                                    let q_ok = q.is_empty()
                                        || it.item.to_lowercase().contains(&q)
                                        || it.role.to_lowercase().contains(&q)
                                        || it.group.to_lowercase().contains(&q);
                                    bagian_ok && status_ok && q_ok
                                }).map(|(idx, it)| {
                                    let st = cur_states[idx].clone();
                                    let days_copy = days_range.clone();
                                    view! {
                                        <tr data-item-id=it.id>
                                            <td class="cp-col-ppa">
                                                <span class="cp-role-badge">{it.role}</span>
                                                <span class="cp-group-label">{it.group}</span>
                                            </td>
                                            <td class="cp-col-item">
                                                <div class="cp-item-title-row">
                                                    <span class="cp-item-name">{it.item}</span>
                                                    <span class=if it.required { "cp-req-tag is-req" } else { "cp-req-tag" }>
                                                        {if it.required { "Wajib" } else { "Indikasi" }}
                                                    </span>
                                                </div>
                                                {(!it.note.is_empty()).then(|| view! {
                                                    <p class="cp-item-note">{it.note}</p>
                                                })}
                                                {(!st.matched_terms.is_empty()).then(|| view! {
                                                    <div class="cp-evidence-row">
                                                        <span class="cp-conf-badge">{format!("SOAP {}%", st.confidence)}</span>
                                                        {st.matched_terms.iter().map(|term| view! {
                                                            <span class="cp-term-chip">{term.clone()}</span>
                                                        }).collect_view()}
                                                    </div>
                                                })}
                                                {(!st.variance_note.is_empty()).then(|| view! {
                                                    <p class="cp-variance-note">{st.variance_note.clone()}</p>
                                                })}
                                            </td>
                                            {days_copy.into_iter().map(|day| {
                                                let is_checked = st.checked_days.contains(&day);
                                                view! {
                                                    <td class="cp-day-cell">
                                                        <button type="button"
                                                            class=if is_checked { "cp-day-toggle is-checked" } else { "cp-day-toggle" }
                                                            aria-pressed=is_checked.to_string()
                                                            aria-label=format!("{} hari ke-{}", it.item, day)
                                                            on:click=move |_| {
                                                                states.update(|list| {
                                                                    if let Some(row) = list.get_mut(idx) {
                                                                        if let Some(pos) = row.checked_days.iter().position(|d| *d == day) {
                                                                            row.checked_days.remove(pos);
                                                                        } else {
                                                                            row.checked_days.push(day);
                                                                            row.checked_days.sort_unstable();
                                                                        }
                                                                        row.status = if row.checked_days.is_empty() {
                                                                            AutoItemStatus::Pending
                                                                        } else {
                                                                            AutoItemStatus::Compliant
                                                                        };
                                                                    }
                                                                });
                                                            }>
                                                            {if is_checked { "V" } else { "-" }}
                                                        </button>
                                                    </td>
                                                }
                                            }).collect_view()}
                                            <td class="cp-col-status">
                                                <button type="button"
                                                    class=status_class(st.status)
                                                    on:click=move |_| {
                                                        states.update(|list| {
                                                            if let Some(row) = list.get_mut(idx) {
                                                                row.status = next_status(row.status);
                                                            }
                                                        });
                                                    }>
                                                    {status_label(st.status)}
                                                </button>
                                            </td>
                                        </tr>
                                    }
                                }).collect_view()
                            }}
                        </tbody>
                    </table>
                </div>
            </section>
        </div>
    }
}

#[component]
pub fn ClinicalWorkspace(slug: Option<String>, search: RwSignal<String>) -> impl IntoView {
    use crate::split_pane_ui::{
        KpiItem, KpiStrip, SplitPaneLayout, ThreeTierModal, WorkspaceCommandHeader,
    };

    let initial_tpl = slug.as_deref().and_then(find_template);
    let (modal_open, set_modal_open) = signal(initial_tpl.is_some());
    let (active_tpl_slug, set_active_tpl_slug) = signal(
        initial_tpl
            .map(|t| t.slug.to_string())
            .unwrap_or_else(|| CP_TEMPLATES[0].slug.to_string()),
    );
    let (right_tab, set_right_tab) = signal("live".to_string());
    let (local_search, set_local_search) = signal(String::new());

    let filtered_templates = Memo::new(move |_| {
        let q = local_search.get().trim().to_lowercase();
        CP_TEMPLATES
            .iter()
            .filter(|t| {
                q.is_empty()
                    || t.title.to_lowercase().contains(&q)
                    || t.icd10.to_lowercase().contains(&q)
                    || t.slug.to_lowercase().contains(&q)
            })
            .collect::<Vec<&'static CpTemplate>>()
    });

    let kpis = Signal::derive(move || {
        let total = CP_TEMPLATES.len();
        let total_items: usize = CP_TEMPLATES.iter().map(|t| t.items.len()).sum();
        vec![
            KpiItem::new(
                "Template CP Aktif",
                total.to_string(),
                "8 PPK / CP RSUD SSMA",
                "default",
            ),
            KpiItem::new(
                "Target Kepatuhan INM",
                "≥ 80%".to_string(),
                "PPA Medis, Perawat, Farmasi, Gizi",
                "ok",
            ),
            KpiItem::new(
                "Total Komponen Audit",
                total_items.to_string(),
                "Lintas 8 template diagnosis",
                "default",
            ),
            KpiItem::new(
                "Mode Pengisian",
                "Modal 3-Tier".to_string(),
                "Auto-fill SOAP & ceklis harian",
                "ok",
            ),
        ]
    });

    let sync_meta = Signal::derive(move || {
        format!(
            "Audit Clinical Pathway · {} template aktif · Target INM PPA ≥ 80%",
            CP_TEMPLATES.len()
        )
    });

    view! {
        <div class="qlw-root">
            <WorkspaceCommandHeader
                title="Audit Clinical Pathway (CP)".to_string()
                sync_meta=sync_meta
                cta_label="+ Audit CP Baru".to_string()
                on_cta=Callback::new(move |_| set_modal_open.set(true))
            />

            <KpiStrip items=kpis />

            <SplitPaneLayout
                right_tab=right_tab
                set_right_tab=set_right_tab
                live_tab_label="Live Kepatuhan INM".to_string()
                detail_tab_label="Detail Template".to_string()
                left=Box::new(move || view! {
                    <div class="qlw-toolbar">
                        <div class="qlw-search-wrap">
                            <svg class="qlw-search-icon" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                                <circle cx="11" cy="11" r="8" />
                                <line x1="21" y1="21" x2="16.65" y2="16.65" />
                            </svg>
                            <input
                                type="search"
                                class="qlw-search-input"
                                placeholder="Cari Diagnosis Clinical Pathway atau Kode ICD-10..."
                                prop:value=move || local_search.get()
                                on:input=move |ev| set_local_search.set(event_target_value(&ev))
                            />
                        </div>
                        <span class="qlw-row-counter">
                            {move || format!("{} template CP", filtered_templates.get().len())}
                        </span>
                    </div>

                    <div class="qlw-table-wrap">
                        <table class="qlw-table">
                            <thead>
                                <tr>
                                    <th>"Diagnosis Clinical Pathway"</th>
                                    <th>"ICD-10"</th>
                                    <th>"Target LOS"</th>
                                    <th>"Item Wajib"</th>
                                    <th class="qlw-col-actions">"Aksi"</th>
                                </tr>
                            </thead>
                            <tbody>
                                {move || filtered_templates.get().into_iter().map(|tpl| {
                                    let slug_row = tpl.slug.to_string();
                                    let slug_click = tpl.slug.to_string();
                                    let slug_btn = tpl.slug.to_string();
                                    view! {
                                        <tr
                                            class=move || if active_tpl_slug.get() == slug_row { "qlw-row selected-row" } else { "qlw-row" }
                                            on:click=move |_| {
                                                set_active_tpl_slug.set(slug_click.clone());
                                                set_right_tab.set("detail".to_string());
                                            }
                                        >
                                            <td><div class="qlw-cell-main">{tpl.title}</div></td>
                                            <td class="qlw-num">{tpl.icd10}</td>
                                            <td class="qlw-num">{format!("{} hari", tpl.expected_los_days)}</td>
                                            <td class="qlw-num"><span class="qlw-badge is-info">{format!("{} item", tpl.items.len())}</span></td>
                                            <td class="qlw-col-actions" on:click=move |ev| ev.stop_propagation()>
                                                <button
                                                    type="button"
                                                    class="qlw-btn-ghost"
                                                    on:click=move |_| {
                                                        set_active_tpl_slug.set(slug_btn.clone());
                                                        set_modal_open.set(true);
                                                    }
                                                >"Audit"</button>
                                            </td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                }.into_any())
                right_live=std::sync::Arc::new(move || view! {
                    <div class="qlw-live-list">
                        {[
                            ("Bagian A · Medis (DPJP)", "Target ≥ 80%", "ok"),
                            ("Bagian B · Keperawatan", "Target ≥ 80%", "ok"),
                            ("Bagian C · Farmasi & Gizi", "Target ≥ 80%", "ok"),
                            ("Bagian D · Penunjang", "Target ≥ 80%", "info"),
                        ].into_iter().map(|(label, target, tone)| {
                            let cls = format!("qlw-badge is-{tone}");
                            view! {
                                <article class="qlw-ind-card">
                                    <div class="qlw-ind-top">
                                        <span class="qlw-ind-code">{label}</span>
                                        <span class=cls>{target}</span>
                                    </div>
                                    <div class="qlw-ind-name">"Evaluasi kepatuhan komponen wajib & episode CP"</div>
                                </article>
                            }
                        }).collect_view()}
                    </div>
                }.into_any())
                right_detail=std::sync::Arc::new(move || {
                    let tpl = find_template(&active_tpl_slug.get()).unwrap_or(&CP_TEMPLATES[0]);
                    view! {
                        <div class="qlw-detail-body">
                            <div class="qlw-detail-head">
                                <strong>{tpl.title}</strong>
                                <span class="qlw-badge is-info">{tpl.icd10}</span>
                            </div>
                            <div class="qlw-calc-strip">
                                <span class="qlw-calc-pill"><small>"Target LOS"</small><strong>{format!("{} hari", tpl.expected_los_days)}</strong></span>
                                <span class="qlw-calc-pill"><small>"Jumlah Item"</small><strong>{format!("{} komponen", tpl.items.len())}</strong></span>
                            </div>
                            <button
                                type="button"
                                class="qlw-btn qlw-btn-primary qlw-btn-block"
                                on:click=move |_| set_modal_open.set(true)
                            >"Buka Form Audit CP"</button>
                        </div>
                    }.into_any()
                })
            />

            <ThreeTierModal
                open=modal_open
                title=Signal::derive(move || {
                    let tpl = find_template(&active_tpl_slug.get()).unwrap_or(&CP_TEMPLATES[0]);
                    format!("Audit Clinical Pathway · {}", tpl.title)
                })
                subtitle=Signal::derive(move || {
                    let tpl = find_template(&active_tpl_slug.get()).unwrap_or(&CP_TEMPLATES[0]);
                    format!("ICD-10 {} · Target LOS {} hari · Auto-Fill SOAP & Ceklis Harian", tpl.icd10, tpl.expected_los_days)
                })
                on_close=Callback::new(move |_| set_modal_open.set(false))
            >
                {move || {
                    let tpl = find_template(&active_tpl_slug.get()).unwrap_or(&CP_TEMPLATES[0]);
                    view! { <PathwayFormDetail template=tpl search=search/> }
                }}
            </ThreeTierModal>
        </div>
    }
}
