use crate::shell::icons::Icon;
use leptos::prelude::*;
use web_sys::wasm_bindgen::JsCast;
use web_sys::wasm_bindgen::closure::Closure;

const TOTAL_SLIDES: usize = 5;

const SLIDE_TITLES: [&str; TOTAL_SLIDES] = [
    "Ringkasan Eksekutif",
    "Indikator Nasional Mutu & SPM",
    "Mutu Klinis & Clinical Pathway",
    "Keselamatan Pasien & Risiko",
    "Keputusan & Tindak Lanjut Direksi",
];

fn toggle_deck_fullscreen() {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let is_fs = js_sys::Reflect::get(&doc, &"fullscreenElement".into())
        .ok()
        .is_some_and(|v| !v.is_null() && !v.is_undefined());
    if is_fs {
        if let Ok(func) = js_sys::Reflect::get(&doc, &"exitFullscreen".into())
            && let Ok(f) = func.dyn_into::<js_sys::Function>()
        {
            let _ = f.call0(&doc);
        }
    } else if let Some(el) = doc.document_element()
        && let Ok(func) = js_sys::Reflect::get(&el, &"requestFullscreen".into())
        && let Ok(f) = func.dyn_into::<js_sys::Function>()
    {
        let _ = f.call0(&el);
    }
}

#[component]
pub fn PresentationDeck(
    open: ReadSignal<bool>,
    on_close: Callback<()>,
    selected_year: ReadSignal<String>,
    unit_label: Signal<String>,
    total_units: Signal<usize>,
    total_indicators: Signal<usize>,
    presenter_name: Signal<String>,
    on_navigate: Callback<(String, Option<String>)>,
) -> impl IntoView {
    let (slide, set_slide) = signal(0usize);

    Effect::new(move |_| {
        if open.get() {
            set_slide.set(0);
        }
    });

    Effect::new(move |_| {
        if let Some(win) = web_sys::window() {
            let cb = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(
                move |ev: web_sys::KeyboardEvent| {
                    if !open.get_untracked() {
                        return;
                    }
                    match ev.key().as_str() {
                        "ArrowRight" | "PageDown" | " " => {
                            ev.prevent_default();
                            set_slide.update(|s| {
                                if *s + 1 < TOTAL_SLIDES {
                                    *s += 1;
                                }
                            });
                        }
                        "ArrowLeft" | "PageUp" => {
                            ev.prevent_default();
                            set_slide.update(|s| {
                                if *s > 0 {
                                    *s -= 1;
                                }
                            });
                        }
                        "Escape" => {
                            ev.prevent_default();
                            on_close.run(());
                        }
                        _ => {}
                    }
                },
            );
            let _ = win.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref());
            cb.forget();
        }
    });

    let go_prev = move |_| {
        set_slide.update(|s| {
            if *s > 0 {
                *s -= 1;
            }
        });
    };

    let go_next = move |_| {
        set_slide.update(|s| {
            if *s + 1 < TOTAL_SLIDES {
                *s += 1;
            }
        });
    };

    view! {
        <Show when=move || open.get()>
            <div
                class="aureka-deck-overlay"
                data-slide=move || slide.get().to_string()
                role="dialog"
                aria-modal="true"
                aria-label="Mode Presentasi Direksi"
            >
                // Persistent Morphing Background Orbs (PowerPoint Morph effect)
                <div class="aureka-deck-morph-bg" aria-hidden="true">
                    <span class="aureka-deck-orb aureka-deck-orb-1"></span>
                    <span class="aureka-deck-orb aureka-deck-orb-2"></span>
                    <span class="aureka-deck-orb aureka-deck-orb-3"></span>
                </div>

                // Top Bar
                <header class="aureka-deck-topbar">
                    <div class="aureka-deck-brand">
                        <span class="aureka-deck-dot" aria-hidden="true"></span>
                        <strong>"AUREKA · RSUD SSMA"</strong>
                        <span class="aureka-deck-sep">"/"</span>
                        <span class="aureka-deck-slide-label">
                            {move || SLIDE_TITLES.get(slide.get()).copied().unwrap_or("")}
                        </span>
                    </div>
                    <div class="aureka-deck-controls">
                        <span class="aureka-deck-ctx-pill">
                            {move || format!("{} · {}", unit_label.get(), selected_year.get())}
                        </span>
                        <button
                            type="button"
                            class="aureka-deck-btn"
                            title="Layar Penuh"
                            on:click=move |_| toggle_deck_fullscreen()
                        >
                            <Icon name="maximize" size=15/>
                            <span>"Layar Penuh"</span>
                        </button>
                        <button
                            type="button"
                            class="aureka-deck-btn aureka-deck-btn-exit"
                            title="Keluar Mode Presentasi (Esc)"
                            on:click=move |_| on_close.run(())
                        >
                            <Icon name="x" size=15/>
                            <span>"Keluar"</span>
                        </button>
                    </div>
                </header>

                // Morphing Slide Stage
                <section class="aureka-deck-stage">
                    {move || match slide.get() {
                        0 => view! {
                            <div class="aureka-deck-slide aureka-deck-morph-in">
                                <div class="aureka-deck-kicker">"PAPARAN EKSEKUTIF DIREKSI & DEWAN PENGAWAS"</div>
                                <h1 class="aureka-deck-hero-title">
                                    "Ringkasan Eksekutif Mutu & Keselamatan Pasien"
                                </h1>
                                <p class="aureka-deck-hero-sub">
                                    {move || format!(
                                        "RSUD Sultan Syarif Mohamad Alkadrie Pontianak · Cakupan {} · Periode Tahun {}",
                                        unit_label.get(),
                                        selected_year.get()
                                    )}
                                </p>
                                <div class="aureka-deck-kpi-grid aureka-deck-grid-3">
                                    <div class="aureka-deck-card aureka-deck-stagger-1">
                                        <span class="aureka-deck-card-label">"Cakupan Unit Kerja"</span>
                                        <strong class="aureka-deck-card-val tabular-nums">
                                            {move || format!("{} Unit", total_units.get())}
                                        </strong>
                                        <span class="aureka-deck-card-note">"Instalasi, Rawat Inap, IGD & Penunjang"</span>
                                    </div>
                                    <div class="aureka-deck-card aureka-deck-stagger-2">
                                        <span class="aureka-deck-card-label">"Profil Indikator Aktif"</span>
                                        <strong class="aureka-deck-card-val tabular-nums">
                                            {move || format!("{} Indikator", total_indicators.get())}
                                        </strong>
                                        <span class="aureka-deck-card-note">"INM, SPM, IMP-RS & Mutu Unit"</span>
                                    </div>
                                    <div class="aureka-deck-card aureka-deck-stagger-3">
                                        <span class="aureka-deck-card-label">"Penyaji Paparan"</span>
                                        <strong class="aureka-deck-card-val">{move || presenter_name.get()}</strong>
                                        <span class="aureka-deck-card-note">"Siap Rapat Tinjauan Manajemen"</span>
                                    </div>
                                </div>
                            </div>
                        }.into_any(),
                        1 => view! {
                            <div class="aureka-deck-slide aureka-deck-morph-in">
                                <div class="aureka-deck-kicker">"SLIDE 2 · CAPAIAN MUTU NASIONAL"</div>
                                <h2 class="aureka-deck-title">"Indikator Nasional Mutu (INM) & SPM"</h2>
                                <div class="aureka-deck-kpi-grid aureka-deck-grid-2">
                                    <div class="aureka-deck-card aureka-deck-stagger-1">
                                        <span class="aureka-deck-card-label">"Kepatuhan Kebersihan Tangan"</span>
                                        <strong class="aureka-deck-card-val tabular-nums">"≥ 85%"</strong>
                                        <div class="aureka-deck-bar"><span style="width: 88%"></span></div>
                                        <span class="aureka-deck-card-note">"Target Kemenkes RI · Audit 5 Momen PPI"</span>
                                    </div>
                                    <div class="aureka-deck-card aureka-deck-stagger-2">
                                        <span class="aureka-deck-card-label">"Kepatuhan Identifikasi Pasien"</span>
                                        <strong class="aureka-deck-card-val tabular-nums">"100%"</strong>
                                        <div class="aureka-deck-bar"><span style="width: 97%"></span></div>
                                        <span class="aureka-deck-card-note">"Verifikasi 2 Identitas Baku sebelum Tindakan"</span>
                                    </div>
                                    <div class="aureka-deck-card aureka-deck-stagger-3">
                                        <span class="aureka-deck-card-label">"Waktu Tanggap Pelayanan IGD"</span>
                                        <strong class="aureka-deck-card-val tabular-nums">"≤ 5 Menit"</strong>
                                        <div class="aureka-deck-bar"><span style="width: 94%"></span></div>
                                        <span class="aureka-deck-card-note">"Standar Pelayanan Minimal (SPM) Gawat Darurat"</span>
                                    </div>
                                    <div class="aureka-deck-card aureka-deck-stagger-4">
                                        <span class="aureka-deck-card-label">"Kepuasan Pasien & Keluarga"</span>
                                        <strong class="aureka-deck-card-val tabular-nums">"≥ 76,61"</strong>
                                        <div class="aureka-deck-bar"><span style="width: 86%"></span></div>
                                        <span class="aureka-deck-card-note">"Indeks Kepuasan Masyarakat (IKM) Periodik"</span>
                                    </div>
                                </div>
                            </div>
                        }.into_any(),
                        2 => view! {
                            <div class="aureka-deck-slide aureka-deck-morph-in">
                                <div class="aureka-deck-kicker">"SLIDE 3 · KENDALI MUTU & KENDALI BIAYA"</div>
                                <h2 class="aureka-deck-title">"Mutu Klinis, Clinical Pathway & Efisiensi"</h2>
                                <div class="aureka-deck-kpi-grid aureka-deck-grid-2">
                                    <div class="aureka-deck-card aureka-deck-stagger-1">
                                        <span class="aureka-deck-card-label">"Kepatuhan Clinical Pathway (CP)"</span>
                                        <strong class="aureka-deck-card-val">"Pemetaan SOAP eMesys"</strong>
                                        <span class="aureka-deck-card-note">"Segmentasi H1–HN, redaksi PII otomatis, filter negasi klinis."</span>
                                    </div>
                                    <div class="aureka-deck-card aureka-deck-stagger-2">
                                        <span class="aureka-deck-card-label">"Pola Rawat & ALOS"</span>
                                        <strong class="aureka-deck-card-val">"Pemantauan Readmisi"</strong>
                                        <span class="aureka-deck-card-note">"Evaluasi lama rawat inap, status pulang baku, dan IHI STAAR."</span>
                                    </div>
                                    <div class="aureka-deck-card aureka-deck-stagger-3">
                                        <span class="aureka-deck-card-label">"Biaya Riil vs INA-CBG"</span>
                                        <strong class="aureka-deck-card-val">"KMKB Real-Time"</strong>
                                        <span class="aureka-deck-card-note">"Deteksi dini selisih tarif rumah sakit terhadap klaim JKN."</span>
                                    </div>
                                    <div class="aureka-deck-card aureka-deck-stagger-4">
                                        <span class="aureka-deck-card-label">"OPPE & Kepatuhan Visite DPJP"</span>
                                        <strong class="aureka-deck-card-val">"Rapor Kinerja Klinis"</strong>
                                        <span class="aureka-deck-card-note">"Pemantauan jam visite dokter spesialis per instalasi rawat inap."</span>
                                    </div>
                                </div>
                            </div>
                        }.into_any(),
                        3 => view! {
                            <div class="aureka-deck-slide aureka-deck-morph-in">
                                <div class="aureka-deck-kicker">"SLIDE 4 · TATA KELOLA & KESELAMATAN"</div>
                                <h2 class="aureka-deck-title">"Keselamatan Pasien (IKP), Risiko & Regulasi"</h2>
                                <div class="aureka-deck-kpi-grid aureka-deck-grid-3">
                                    <div class="aureka-deck-card aureka-deck-stagger-1">
                                        <span class="aureka-deck-card-label">"Pelaporan IKP & Triage KPRS"</span>
                                        <strong class="aureka-deck-card-val">"QR Anonim 24/7"</strong>
                                        <span class="aureka-deck-card-note">"Investigasi grading biru–merah tanpa hambatan pelaporan."</span>
                                    </div>
                                    <div class="aureka-deck-card aureka-deck-stagger-2">
                                        <span class="aureka-deck-card-label">"Budaya Keselamatan HSOPSC"</span>
                                        <strong class="aureka-deck-card-val">"12 Dimensi Baku"</strong>
                                        <span class="aureka-deck-card-note">"Supresi anonimitas otomatis (n < 5) menjaga kerahasiaan staf."</span>
                                    </div>
                                    <div class="aureka-deck-card aureka-deck-stagger-3">
                                        <span class="aureka-deck-card-label">"Dokumen Terkendali SPO & SK"</span>
                                        <strong class="aureka-deck-card-val">"Radar Kedaluwarsa 90 Hr"</strong>
                                        <span class="aureka-deck-card-note">"E-Approval berjenjang Kabid → Direktur → Dewan Pengawas."</span>
                                    </div>
                                </div>
                            </div>
                        }.into_any(),
                        _ => view! {
                            <div class="aureka-deck-slide aureka-deck-morph-in">
                                <div class="aureka-deck-kicker">"SLIDE 5 · ARAHAN & TINDAK LANJUT"</div>
                                <h2 class="aureka-deck-title">"Keputusan & Tindak Lanjut Direksi"</h2>
                                <div class="aureka-deck-kpi-grid aureka-deck-grid-3">
                                    <div class="aureka-deck-card aureka-deck-stagger-1">
                                        <span class="aureka-deck-card-label">"1. Validasi & Lock Periode"</span>
                                        <strong class="aureka-deck-card-val">"Rekonsiliasi Bulanan"</strong>
                                        <span class="aureka-deck-card-note">"Pastikan seluruh unit menyelesaikan verifikasi sebelum tanggal tutup buku."</span>
                                        <button
                                            type="button"
                                            class="aureka-deck-action-link"
                                            on:click=move |_| {
                                                on_close.run(());
                                                on_navigate.run(("logbook-inm".to_string(), None));
                                            }
                                        >"Buka Logbook INM →"</button>
                                    </div>
                                    <div class="aureka-deck-card aureka-deck-stagger-2">
                                        <span class="aureka-deck-card-label">"2. E-Approval Regulasi"</span>
                                        <strong class="aureka-deck-card-val">"Antrean SPO & SK"</strong>
                                        <span class="aureka-deck-card-note">"Tinjau dan sahkan dokumen mutu yang mendekati masa revisi 90 hari."</span>
                                        <button
                                            type="button"
                                            class="aureka-deck-action-link"
                                            on:click=move |_| {
                                                on_close.run(());
                                                on_navigate.run(("spo-sk".to_string(), None));
                                            }
                                        >"Buka Register SPO & SK →"</button>
                                    </div>
                                    <div class="aureka-deck-card aureka-deck-stagger-3">
                                        <span class="aureka-deck-card-label">"3. Transparansi Publik"</span>
                                        <strong class="aureka-deck-card-val">"Portal Mutu RSUD"</strong>
                                        <span class="aureka-deck-card-note">"Publikasikan agregat capaian mutu non-PII untuk akuntabilitas publik."</span>
                                        <button
                                            type="button"
                                            class="aureka-deck-action-link"
                                            on:click=move |_| {
                                                on_close.run(());
                                                on_navigate.run(("dashboard".to_string(), None));
                                            }
                                        >"Kembali ke Ringkasan →"</button>
                                    </div>
                                </div>
                            </div>
                        }.into_any(),
                    }}
                </section>

                // Bottom Floating Navigation Dock
                <footer class="aureka-deck-dock">
                    <button
                        type="button"
                        class="aureka-deck-nav-btn"
                        disabled=move || slide.get() == 0
                        aria-label="Slide sebelumnya"
                        on:click=go_prev
                    >
                        <Icon name="chevron-left" size=16/>
                        <span>"Sebelumnya"</span>
                    </button>

                    <div class="aureka-deck-dots" role="tablist" aria-label="Navigasi slide">
                        {(0..TOTAL_SLIDES).map(|idx| {
                            let title = SLIDE_TITLES[idx];
                            view! {
                                <button
                                    type="button"
                                    role="tab"
                                    class="aureka-deck-dot-btn"
                                    class:is-active=move || slide.get() == idx
                                    aria-selected=move || (slide.get() == idx).to_string()
                                    aria-label=format!("Slide {}: {title}", idx + 1)
                                    title=title
                                    on:click=move |_| set_slide.set(idx)
                                ></button>
                            }
                        }).collect_view()}
                    </div>

                    <div class="aureka-deck-nav-right">
                        <span class="aureka-deck-counter tabular-nums">
                            {move || format!("{} / {}", slide.get() + 1, TOTAL_SLIDES)}
                        </span>
                        <button
                            type="button"
                            class="aureka-deck-nav-btn aureka-deck-nav-primary"
                            disabled=move || { slide.get() + 1 >= TOTAL_SLIDES }
                            aria-label="Slide berikutnya"
                            on:click=go_next
                        >
                            <span>"Berikutnya"</span>
                            <Icon name="chevron-right" size=16/>
                        </button>
                    </div>
                </footer>
            </div>
        </Show>
    }
}
