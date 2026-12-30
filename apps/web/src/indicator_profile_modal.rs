//! Shared 25-component Profil Indikator Mutu Viewer & "+ Profil Indikator Mutu" Form Modal.
//! Used by both GovernanceLiveWorkspace (Profil Indikator Mutu) and QualityLogbookWorkspace (Laporan PIC).
use crate::connected_api::{api_post, num_field, str_field, str_raw};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};

fn text_or_dash(val: &Value, key: &str) -> String {
    let s = str_raw(val, key);
    if s.trim().is_empty() {
        "—".to_string()
    } else {
        s
    }
}

fn format_dropdown_fallback(val: &Value) -> String {
    let direct = str_raw(val, "dropdown_kode_alasan");
    if !direct.trim().is_empty() {
        return direct;
    }
    if let Some(arr) = val.get("options_json").and_then(Value::as_array) {
        let lines: Vec<String> = arr
            .iter()
            .filter_map(|item| {
                item.as_str()
                    .map(str::to_string)
                    .or_else(|| {
                        item.get("label")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    })
            })
            .collect();
        if !lines.is_empty() {
            return lines.join("\n");
        }
    }
    "—".to_string()
}

#[component]
pub fn IndicatorProfileDetailModal(
    profile: Value,
    on_close: Callback<()>,
    #[prop(optional)] on_edit: Option<Callback<Value>>,
    #[prop(optional)] on_open_pic_report: Option<Callback<String>>,
) -> impl IntoView {
    let code = str_field(&profile, "code");
    let title = str_field(&profile, "title");
    let room_name = {
        let r = str_raw(&profile, "room_name");
        if r.is_empty() {
            str_field(&profile, "room")
        } else {
            r
        }
    };
    let year_str = profile
        .get("profile_year")
        .and_then(Value::as_i64)
        .map(|y| y.to_string())
        .unwrap_or_else(|| "2026".to_string());
    let nomor_dok = {
        let n = str_raw(&profile, "nomor_dokumen");
        if n.is_empty() {
            format!("Indikator {code}")
        } else {
            n
        }
    };
    let jenis = str_field(&profile, "indicator_type");

    let has_pic_meta = profile.get("pic_total_records").is_some();
    let pic_total = num_field(&profile, "pic_total_records");
    let pic_num = num_field(&profile, "pic_numerator");
    let pic_den = num_field(&profile, "pic_denominator");
    let pic_months = num_field(&profile, "pic_months_reported");
    let pic_rate_str = profile
        .get("pic_rate")
        .and_then(Value::as_f64)
        .map(|r| format!("{r:.1}%"))
        .unwrap_or_else(|| "—".to_string());
    let pic_latest = text_or_dash(&profile, "pic_latest_date");
    let pic_status = str_raw(&profile, "pic_status");
    let (pic_badge_cls, pic_badge_label) = match pic_status.as_str() {
        "tercapai" => ("qlw-badge is-ok", "Tercapai"),
        "perhatian" => ("qlw-badge is-warn", "Perlu Perhatian"),
        "terlapor" => ("qlw-badge is-ok", "Terlapor"),
        _ => ("qlw-badge is-neutral", "Belum Ada Laporan PIC"),
    };

    let rows_25: Vec<(&'static str, String)> = vec![
        ("1. Unit", {
            let u = str_raw(&profile, "unit_name");
            if u.is_empty() {
                room_name.clone()
            } else {
                u
            }
        }),
        ("2. Judul Indikator", title.clone()),
        (
            "3. Dasar Pemikiran",
            text_or_dash(&profile, "dasar_pemikiran"),
        ),
        ("4. Dimensi Mutu", text_or_dash(&profile, "dimensi_mutu")),
        ("5. Tujuan", text_or_dash(&profile, "tujuan")),
        (
            "6. Definisi Operasional",
            text_or_dash(&profile, "definisi_operasional"),
        ),
        ("7. Jenis Indikator", jenis.clone()),
        ("8. Kategori Indikator", text_or_dash(&profile, "category")),
        (
            "9. Satuan Pengukuran",
            text_or_dash(&profile, "unit_of_measure"),
        ),
        (
            "10. Numerator (N)",
            text_or_dash(&profile, "numerator_definition"),
        ),
        (
            "11. Denumerator (D)",
            text_or_dash(&profile, "denominator_definition"),
        ),
        (
            "12. Target Pencapaian",
            text_or_dash(&profile, "target_text"),
        ),
        (
            "13. Kriteria Inklusi",
            text_or_dash(&profile, "kriteria_inklusi"),
        ),
        (
            "14. Kriteria Eksklusi",
            text_or_dash(&profile, "kriteria_eksklusi"),
        ),
        (
            "15. Dropdown (Kode Alasan)",
            format_dropdown_fallback(&profile),
        ),
        ("16. Formula", text_or_dash(&profile, "formula")),
        (
            "17. Metode Pengumpulan Data",
            text_or_dash(&profile, "metode_pengumpulan_data"),
        ),
        ("18. Sumber Data", text_or_dash(&profile, "sumber_data")),
        (
            "19. Instrumen Pengambilan Data",
            text_or_dash(&profile, "instrumen_pengambilan_data"),
        ),
        (
            "20. Besar Populasi / Sampel",
            text_or_dash(&profile, "besar_populasi_sampel"),
        ),
        (
            "21. Cara Pengambilan Sampel",
            text_or_dash(&profile, "cara_pengambilan_sampel"),
        ),
        (
            "22. Periode Pengumpulan Data",
            text_or_dash(&profile, "periode_pengumpulan_data"),
        ),
        (
            "23. Penyajian Data",
            text_or_dash(&profile, "penyajian_data"),
        ),
        (
            "24. Periode Analisis dan Pelaporan Data",
            text_or_dash(&profile, "periode_analisis_pelaporan"),
        ),
        (
            "25. Penanggung Jawab",
            text_or_dash(&profile, "penanggung_jawab"),
        ),
    ];

    let profile_for_edit = profile.clone();
    let room_for_jump = room_name.clone();

    view! {
        <div
            class="qlw-modal-backdrop"
            role="dialog"
            aria-modal="true"
            on:click=move |_| on_close.run(())
        >
            <div class="qlw-modal" style="width:min(960px,96vw)" on:click=move |ev| ev.stop_propagation()>
                <header class="qlw-modal-header">
                    <div>
                        <h3>{format!("Profil Indikator Mutu · {code} — {title}")}</h3>
                        <p class="qlw-modal-sub">
                            {format!("{nomor_dok} · Tahun {year_str} · {room_name} · {jenis}")}
                        </p>
                    </div>
                    <button
                        type="button"
                        class="qlw-modal-close"
                        aria-label="Tutup"
                        on:click=move |_| on_close.run(())
                    >"×"</button>
                </header>

                <div class="qlw-modal-body">
                    {has_pic_meta.then(|| {
                        let jump_cb = on_open_pic_report;
                        let rjump = room_for_jump.clone();
                        view! {
                            <section class="card" style="padding:12px 14px;display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:12px">
                                <div style="display:flex;flex-wrap:wrap;gap:14px;align-items:center">
                                    <div>
                                        <small style="display:block;color:var(--muted)">"Keterkaitan Laporan PIC"</small>
                                        <span class=pic_badge_cls>{pic_badge_label}</span>
                                    </div>
                                    <div>
                                        <small style="display:block;color:var(--muted)">"Capaian Live"</small>
                                        <strong class="qlw-num">{format!("{pic_rate_str} ({pic_num}/{pic_den})")}</strong>
                                    </div>
                                    <div>
                                        <small style="display:block;color:var(--muted)">"Total Observasi PIC"</small>
                                        <strong class="qlw-num">{format!("{pic_total} entri · {pic_months} bulan")}</strong>
                                    </div>
                                    <div>
                                        <small style="display:block;color:var(--muted)">"Input Terakhir"</small>
                                        <strong class="qlw-num">{pic_latest}</strong>
                                    </div>
                                </div>
                                {jump_cb.map(|cb| {
                                    let target_room = rjump.clone();
                                    view! {
                                        <button
                                            type="button"
                                            class="qlw-btn qlw-btn-primary"
                                            on:click=move |_| {
                                                on_close.run(());
                                                cb.run(target_room.clone());
                                            }
                                        >"Buka Laporan PIC Unit Ini →"</button>
                                    }
                                })}
                            </section>
                        }
                    })}

                    <div class="qlw-table-wrap">
                        <table class="qlw-table">
                            <thead>
                                <tr>
                                    <th style="width:28%">"Komponen Profil"</th>
                                    <th>"Uraian"</th>
                                </tr>
                            </thead>
                            <tbody>
                                {rows_25.into_iter().map(|(label, val)| view! {
                                    <tr>
                                        <td style="vertical-align:top;font-weight:600">{label}</td>
                                        <td style="white-space:pre-line;line-height:1.5">{val}</td>
                                    </tr>
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                </div>

                <footer class="qlw-modal-footer">
                    {on_edit.map(|cb| {
                        let p_edit = profile_for_edit.clone();
                        view! {
                            <button
                                type="button"
                                class="qlw-btn qlw-btn-outline"
                                on:click=move |_| {
                                    on_close.run(());
                                    cb.run(p_edit.clone());
                                }
                            >"Edit Profil Indikator"</button>
                        }
                    })}
                    <button
                        type="button"
                        class="qlw-btn qlw-btn-primary"
                        on:click=move |_| on_close.run(())
                    >"Tutup"</button>
                </footer>
            </div>
        </div>
    }
}

#[component]
pub fn IndicatorProfileFormModal(
    api_origin: String,
    auth_token: String,
    profile_year: i32,
    units: Vec<(i64, String)>,
    initial: Option<Value>,
    on_close: Callback<()>,
    on_saved: Callback<()>,
) -> impl IntoView {
    let is_edit = initial.is_some();
    let init = initial.unwrap_or_else(|| json!({}));

    let default_room_id = init
        .get("room_id")
        .and_then(Value::as_i64)
        .or_else(|| units.first().map(|(id, _)| *id))
        .unwrap_or(1);
    let default_unit_name = {
        let u = str_raw(&init, "unit_name");
        if u.is_empty() {
            units
                .iter()
                .find(|(id, _)| *id == default_room_id)
                .map(|(_, n)| n.clone())
                .unwrap_or_default()
        } else {
            u
        }
    };

    let edit_id = str_raw(&init, "id");
    let (room_id, set_room_id) = signal(default_room_id);
    let (unit_name, set_unit_name) = signal(default_unit_name);
    let (code, set_code) = signal(str_raw(&init, "code"));
    let (year, set_year) = signal(
        init.get("profile_year")
            .and_then(Value::as_i64)
            .map(|y| y as i32)
            .unwrap_or(profile_year),
    );
    let (title, set_title) = signal(str_raw(&init, "title"));
    let (dasar_pemikiran, set_dasar_pemikiran) = signal(str_raw(&init, "dasar_pemikiran"));
    let (dimensi_mutu, set_dimensi_mutu) = signal(str_raw(&init, "dimensi_mutu"));
    let (tujuan, set_tujuan) = signal(str_raw(&init, "tujuan"));
    let (definisi_operasional, set_definisi_operasional) =
        signal(str_raw(&init, "definisi_operasional"));
    let (indicator_type, set_indicator_type) = signal({
        let s = str_raw(&init, "indicator_type");
        if s.is_empty() {
            "(IMP-Unit) Lokal Unit Pelayanan".to_string()
        } else {
            s
        }
    });
    let (category, set_category) = signal({
        let s = str_raw(&init, "category");
        if s.is_empty() {
            "Proses".to_string()
        } else {
            s
        }
    });
    let (unit_of_measure, set_unit_of_measure) = signal({
        let s = str_raw(&init, "unit_of_measure");
        if s.is_empty() {
            "Persentase (%)".to_string()
        } else {
            s
        }
    });
    let (numerator_definition, set_numerator_definition) =
        signal(str_raw(&init, "numerator_definition"));
    let (denominator_definition, set_denominator_definition) =
        signal(str_raw(&init, "denominator_definition"));
    let (target_text, set_target_text) = signal({
        let s = str_raw(&init, "target_text");
        if s.is_empty() {
            "≥ 80%".to_string()
        } else {
            s
        }
    });
    let (target_operator, set_target_operator) = signal({
        let s = str_raw(&init, "target_operator");
        if s.is_empty() { ">=".to_string() } else { s }
    });
    let (target_value, set_target_value) = signal(
        init.get("target_value")
            .and_then(Value::as_f64)
            .map(|v| format!("{v}"))
            .unwrap_or_else(|| "80".to_string()),
    );
    let (kriteria_inklusi, set_kriteria_inklusi) = signal(str_raw(&init, "kriteria_inklusi"));
    let (kriteria_eksklusi, set_kriteria_eksklusi) = signal(str_raw(&init, "kriteria_eksklusi"));
    let (dropdown_kode_alasan, set_dropdown_kode_alasan) =
        signal(str_raw(&init, "dropdown_kode_alasan"));
    let (formula, set_formula) = signal(str_raw(&init, "formula"));
    let (metode_pengumpulan_data, set_metode_pengumpulan_data) =
        signal(str_raw(&init, "metode_pengumpulan_data"));
    let (sumber_data, set_sumber_data) = signal(str_raw(&init, "sumber_data"));
    let (instrumen_pengambilan_data, set_instrumen_pengambilan_data) =
        signal(str_raw(&init, "instrumen_pengambilan_data"));
    let (besar_populasi_sampel, set_besar_populasi_sampel) =
        signal(str_raw(&init, "besar_populasi_sampel"));
    let (cara_pengambilan_sampel, set_cara_pengambilan_sampel) =
        signal(str_raw(&init, "cara_pengambilan_sampel"));
    let (periode_pengumpulan_data, set_periode_pengumpulan_data) =
        signal(str_raw(&init, "periode_pengumpulan_data"));
    let (penyajian_data, set_penyajian_data) = signal(str_raw(&init, "penyajian_data"));
    let (periode_analisis_pelaporan, set_periode_analisis_pelaporan) =
        signal(str_raw(&init, "periode_analisis_pelaporan"));
    let (penanggung_jawab, set_penanggung_jawab) = signal(str_raw(&init, "penanggung_jawab"));
    let (measurement_grain, set_measurement_grain) = signal({
        let s = str_raw(&init, "measurement_grain");
        if s.is_empty() {
            "patient_episode".to_string()
        } else {
            s
        }
    });

    let (saving, set_saving) = signal(false);
    let (form_err, set_form_err) = signal(Option::<String>::None);

    let units_sv = StoredValue::new(units);
    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);
    let edit_id_sv = StoredValue::new(edit_id);

    let do_save = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        if title.get().trim().is_empty() {
            set_form_err.set(Some("Judul Indikator wajib diisi.".to_string()));
            return;
        }
        set_saving.set(true);
        set_form_err.set(None);

        let body = json!({
            "id": edit_id_sv.get_value(),
            "profile_year": year.get(),
            "room_id": room_id.get(),
            "code": code.get().trim(),
            "unit_name": unit_name.get().trim(),
            "title": title.get().trim(),
            "dasar_pemikiran": dasar_pemikiran.get().trim(),
            "dimensi_mutu": dimensi_mutu.get().trim(),
            "tujuan": tujuan.get().trim(),
            "definisi_operasional": definisi_operasional.get().trim(),
            "indicator_type": indicator_type.get().trim(),
            "category": category.get().trim(),
            "unit_of_measure": unit_of_measure.get().trim(),
            "numerator_definition": numerator_definition.get().trim(),
            "denominator_definition": denominator_definition.get().trim(),
            "target_text": target_text.get().trim(),
            "target_operator": target_operator.get().trim(),
            "target_value": target_value.get().trim(),
            "kriteria_inklusi": kriteria_inklusi.get().trim(),
            "kriteria_eksklusi": kriteria_eksklusi.get().trim(),
            "dropdown_kode_alasan": dropdown_kode_alasan.get().trim(),
            "formula": formula.get().trim(),
            "metode_pengumpulan_data": metode_pengumpulan_data.get().trim(),
            "sumber_data": sumber_data.get().trim(),
            "instrumen_pengambilan_data": instrumen_pengambilan_data.get().trim(),
            "besar_populasi_sampel": besar_populasi_sampel.get().trim(),
            "cara_pengambilan_sampel": cara_pengambilan_sampel.get().trim(),
            "periode_pengumpulan_data": periode_pengumpulan_data.get().trim(),
            "penyajian_data": penyajian_data.get().trim(),
            "periode_analisis_pelaporan": periode_analisis_pelaporan.get().trim(),
            "penanggung_jawab": penanggung_jawab.get().trim(),
            "measurement_grain": measurement_grain.get().trim(),
        });

        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        spawn_local(async move {
            match api_post(&origin, &token, "/api/v1/gov/profiles/save", body).await {
                Ok(_) => {
                    set_saving.set(false);
                    on_saved.run(());
                }
                Err(e) => {
                    set_form_err.set(Some(e));
                    set_saving.set(false);
                }
            }
        });
    };

    view! {
        <div
            class="qlw-modal-backdrop"
            role="dialog"
            aria-modal="true"
            on:click=move |_| on_close.run(())
        >
            <form
                class="qlw-modal"
                style="width:min(980px,96vw)"
                on:click=move |ev| ev.stop_propagation()
                on:submit=do_save
            >
                <header class="qlw-modal-header">
                    <div>
                        <h3>
                            {if is_edit {
                                "Edit Profil Indikator Mutu (25 Komponen)"
                            } else {
                                "+ Tambah Profil Indikator Mutu Baru (25 Komponen)"
                            }}
                        </h3>
                        <p class="qlw-modal-sub">
                            "Seluruh komponen akan otomatis terhubung dengan Logbook & Laporan Indikator Mutu PIC unit terkait."
                        </p>
                    </div>
                    <button
                        type="button"
                        class="qlw-modal-close"
                        aria-label="Tutup"
                        on:click=move |_| on_close.run(())
                    >"×"</button>
                </header>

                <div class="qlw-modal-body">
                    {move || form_err.get().map(|e| view! {
                        <div class="qlw-error-banner" role="alert"><span>{e}</span></div>
                    })}

                    // Section 1: Identitas & Klasifikasi
                    <section class="qlw-tier">
                        <h4 class="qlw-tier-title">"1. Identitas & Klasifikasi Indikator"</h4>
                        <div class="qlw-form-grid">
                            <label class="qlw-field">
                                <span>"Unit Kerja (Master Room — Terhubung PIC) *"</span>
                                <select
                                    class="qlw-input"
                                    prop:value=move || room_id.get().to_string()
                                    on:change=move |ev| {
                                        if let Ok(id) = event_target_value(&ev).parse::<i64>() {
                                            set_room_id.set(id);
                                            if !is_edit
                                                && let Some((_, rname)) = units_sv
                                                    .get_value()
                                                    .into_iter()
                                                    .find(|(uid, _)| *uid == id)
                                            {
                                                set_unit_name.set(rname);
                                            }
                                        }
                                    }
                                >
                                    {units_sv.get_value().into_iter().map(|(id, name)| view! {
                                        <option value=id.to_string()>{format!("{id}. {name}")}</option>
                                    }).collect_view()}
                                </select>
                            </label>
                            <label class="qlw-field">
                                <span>"1. Unit (Nama Unit pada Profil) *"</span>
                                <input
                                    type="text"
                                    class="qlw-input"
                                    required
                                    prop:value=move || unit_name.get()
                                    on:input=move |ev| set_unit_name.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"Kode Indikator (kosongkan = otomatis)"</span>
                                <input
                                    type="text"
                                    class="qlw-input"
                                    placeholder="Contoh: 1.3"
                                    prop:value=move || code.get()
                                    on:input=move |ev| set_code.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"Tahun Profil"</span>
                                <select
                                    class="qlw-input"
                                    prop:value=move || year.get().to_string()
                                    on:change=move |ev| {
                                        if let Ok(y) = event_target_value(&ev).parse::<i32>() {
                                            set_year.set(y);
                                        }
                                    }
                                >
                                    <option value="2026">"2026"</option>
                                    <option value="2027">"2027"</option>
                                </select>
                            </label>
                        </div>

                        <label class="qlw-field" style="margin-top:8px">
                            <span>"2. Judul Indikator *"</span>
                            <input
                                type="text"
                                class="qlw-input"
                                required
                                placeholder="Tuliskan judul lengkap indikator mutu..."
                                prop:value=move || title.get()
                                on:input=move |ev| set_title.set(event_target_value(&ev))
                            />
                        </label>

                        <div class="qlw-form-grid" style="margin-top:8px">
                            <label class="qlw-field">
                                <span>"7. Jenis Indikator"</span>
                                <select
                                    class="qlw-input"
                                    prop:value=move || indicator_type.get()
                                    on:change=move |ev| set_indicator_type.set(event_target_value(&ev))
                                >
                                    <option value="(INM) Indikator Nasional Mutu">"(INM) Indikator Nasional Mutu"</option>
                                    <option value="(IMP-RS) Indikator Mutu Prioritas RS">"(IMP-RS) Indikator Mutu Prioritas RS"</option>
                                    <option value="(IMP-Unit) Lokal Unit Pelayanan">"(IMP-Unit) Lokal Unit Pelayanan"</option>
                                    <option value="(SKP) Sasaran Keselamatan Pasien">"(SKP) Sasaran Keselamatan Pasien"</option>
                                    <option value="Audit Medis">"Audit Medis"</option>
                                    <option value="Program Nasional">"Program Nasional"</option>
                                </select>
                            </label>
                            <label class="qlw-field">
                                <span>"8. Kategori Indikator"</span>
                                <select
                                    class="qlw-input"
                                    prop:value=move || category.get()
                                    on:change=move |ev| set_category.set(event_target_value(&ev))
                                >
                                    <option value="Input">"Input / Struktur"</option>
                                    <option value="Proses">"Proses"</option>
                                    <option value="Output">"Output"</option>
                                    <option value="Outcome">"Outcome"</option>
                                </select>
                            </label>
                            <label class="qlw-field">
                                <span>"9. Satuan Pengukuran"</span>
                                <input
                                    type="text"
                                    class="qlw-input"
                                    placeholder="Persentase (%)"
                                    prop:value=move || unit_of_measure.get()
                                    on:input=move |ev| set_unit_of_measure.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"25. Penanggung Jawab"</span>
                                <input
                                    type="text"
                                    class="qlw-input"
                                    placeholder="Kepala Instalasi / Koordinator Unit"
                                    prop:value=move || penanggung_jawab.get()
                                    on:input=move |ev| set_penanggung_jawab.set(event_target_value(&ev))
                                />
                            </label>
                        </div>
                    </section>

                    // Section 2: Landasan & Definisi
                    <section class="qlw-tier">
                        <h4 class="qlw-tier-title">"2. Landasan, Dimensi & Definisi Operasional"</h4>
                        <div class="qlw-form-grid">
                            <label class="qlw-field">
                                <span>"3. Dasar Pemikiran"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="3"
                                    prop:value=move || dasar_pemikiran.get()
                                    on:input=move |ev| set_dasar_pemikiran.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"4. Dimensi Mutu"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="3"
                                    placeholder="Efektif; Keselamatan; Berorientasi Pasien; Tepat Waktu; Efisien; Adil; Terintegrasi"
                                    prop:value=move || dimensi_mutu.get()
                                    on:input=move |ev| set_dimensi_mutu.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"5. Tujuan"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="3"
                                    prop:value=move || tujuan.get()
                                    on:input=move |ev| set_tujuan.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"6. Definisi Operasional"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="3"
                                    prop:value=move || definisi_operasional.get()
                                    on:input=move |ev| set_definisi_operasional.set(event_target_value(&ev))
                                />
                            </label>
                        </div>
                    </section>

                    // Section 3: Pengukuran, Target & Kode Alasan
                    <section class="qlw-tier">
                        <h4 class="qlw-tier-title">"3. Pengukuran, Target, Kriteria & Dropdown (Kode Alasan)"</h4>
                        <div class="qlw-form-grid">
                            <label class="qlw-field">
                                <span>"10. Numerator (N)"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="2"
                                    prop:value=move || numerator_definition.get()
                                    on:input=move |ev| set_numerator_definition.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"11. Denumerator (D)"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="2"
                                    prop:value=move || denominator_definition.get()
                                    on:input=move |ev| set_denominator_definition.set(event_target_value(&ev))
                                />
                            </label>
                        </div>

                        <div class="qlw-form-grid" style="margin-top:8px">
                            <label class="qlw-field">
                                <span>"12. Target Pencapaian (Teks)"</span>
                                <input
                                    type="text"
                                    class="qlw-input"
                                    placeholder="≥ 80% atau ≤ 5%"
                                    prop:value=move || target_text.get()
                                    on:input=move |ev| set_target_text.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"Operator Target"</span>
                                <select
                                    class="qlw-input"
                                    prop:value=move || target_operator.get()
                                    on:change=move |ev| set_target_operator.set(event_target_value(&ev))
                                >
                                    <option value=">=">"≥ (Lebih besar atau sama dengan)"</option>
                                    <option value="<=">"≤ (Lebih kecil atau sama dengan)"</option>
                                    <option value="=">"= (Sama dengan)"</option>
                                    <option value=">">"> (Lebih besar dari)"</option>
                                    <option value="<">"< (Lebih kecil dari)"</option>
                                </select>
                            </label>
                            <label class="qlw-field">
                                <span>"Nilai Target (Numerik)"</span>
                                <input
                                    type="number"
                                    step="0.01"
                                    class="qlw-input"
                                    prop:value=move || target_value.get()
                                    on:input=move |ev| set_target_value.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"Grain Pengukuran Logbook"</span>
                                <select
                                    class="qlw-input"
                                    prop:value=move || measurement_grain.get()
                                    on:change=move |ev| set_measurement_grain.set(event_target_value(&ev))
                                >
                                    <option value="patient_episode">"Episode Pasien (patient_episode)"</option>
                                    <option value="event">"Kejadian / Insiden (event)"</option>
                                    <option value="activity">"Aktivitas / Layanan (activity)"</option>
                                    <option value="daily_metric">"Metrik Harian (daily_metric)"</option>
                                    <option value="provider_day">"Hari PPA / DPJP (provider_day)"</option>
                                    <option value="aggregate">"Agregat Bulanan (aggregate)"</option>
                                </select>
                            </label>
                        </div>

                        <div class="qlw-form-grid" style="margin-top:8px">
                            <label class="qlw-field">
                                <span>"13. Kriteria Inklusi"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="2"
                                    prop:value=move || kriteria_inklusi.get()
                                    on:input=move |ev| set_kriteria_inklusi.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"14. Kriteria Eksklusi"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="2"
                                    prop:value=move || kriteria_eksklusi.get()
                                    on:input=move |ev| set_kriteria_eksklusi.set(event_target_value(&ev))
                                />
                            </label>
                        </div>

                        <label class="qlw-field" style="margin-top:8px">
                            <span>"15. Dropdown (Kode Alasan — otomatis menjadi pilihan pada Logbook PIC)"</span>
                            <textarea
                                class="qlw-input"
                                rows="4"
                                placeholder="CODE 1 – Sesuai / Patuh / Tepat Waktu:\nTepat waktu sesuai standar\nCODE 2 – Justified Exception:\nKendala eksternal di luar kendali unit\nCODE 3 – Tidak Sesuai / Kelalaian:\nTerlambat karena kelalaian petugas"
                                prop:value=move || dropdown_kode_alasan.get()
                                on:input=move |ev| set_dropdown_kode_alasan.set(event_target_value(&ev))
                            />
                        </label>

                        <label class="qlw-field" style="margin-top:8px">
                            <span>"16. Formula"</span>
                            <textarea
                                class="qlw-input"
                                rows="2"
                                placeholder="Nilai Indikator (%) = (N / D) × 100%"
                                prop:value=move || formula.get()
                                on:input=move |ev| set_formula.set(event_target_value(&ev))
                            />
                        </label>
                    </section>

                    // Section 4: Metodologi & Pelaporan
                    <section class="qlw-tier">
                        <h4 class="qlw-tier-title">"4. Metodologi Pengumpulan, Sampel & Pelaporan"</h4>
                        <div class="qlw-form-grid">
                            <label class="qlw-field">
                                <span>"17. Metode Pengumpulan Data"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="2"
                                    prop:value=move || metode_pengumpulan_data.get()
                                    on:input=move |ev| set_metode_pengumpulan_data.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"18. Sumber Data"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="2"
                                    prop:value=move || sumber_data.get()
                                    on:input=move |ev| set_sumber_data.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"19. Instrumen Pengambilan Data"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="2"
                                    prop:value=move || instrumen_pengambilan_data.get()
                                    on:input=move |ev| set_instrumen_pengambilan_data.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"20. Besar Populasi / Sampel"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="2"
                                    prop:value=move || besar_populasi_sampel.get()
                                    on:input=move |ev| set_besar_populasi_sampel.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"21. Cara Pengambilan Sampel"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="2"
                                    prop:value=move || cara_pengambilan_sampel.get()
                                    on:input=move |ev| set_cara_pengambilan_sampel.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"22. Periode Pengumpulan Data"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="2"
                                    prop:value=move || periode_pengumpulan_data.get()
                                    on:input=move |ev| set_periode_pengumpulan_data.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"23. Penyajian Data"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="2"
                                    prop:value=move || penyajian_data.get()
                                    on:input=move |ev| set_penyajian_data.set(event_target_value(&ev))
                                />
                            </label>
                            <label class="qlw-field">
                                <span>"24. Periode Analisis dan Pelaporan Data"</span>
                                <textarea
                                    class="qlw-input"
                                    rows="2"
                                    prop:value=move || periode_analisis_pelaporan.get()
                                    on:input=move |ev| set_periode_analisis_pelaporan.set(event_target_value(&ev))
                                />
                            </label>
                        </div>
                    </section>
                </div>

                <footer class="qlw-modal-footer">
                    <button
                        type="button"
                        class="qlw-btn qlw-btn-outline"
                        disabled=move || saving.get()
                        on:click=move |_| on_close.run(())
                    >"Batal"</button>
                    <button
                        type="submit"
                        class="qlw-btn qlw-btn-primary"
                        disabled=move || saving.get()
                    >
                        {move || {
                            if saving.get() {
                                "Menyimpan..."
                            } else if is_edit {
                                "Simpan Perubahan Profil"
                            } else {
                                "Simpan Profil Indikator Mutu"
                            }
                        }}
                    </button>
                </footer>
            </form>
        </div>
    }
}
