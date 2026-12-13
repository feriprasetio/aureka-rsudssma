//! Local XLSX metadata, no upload.
use aureka_engine::tabular;
use aureka_engine::workbook_routing::{LogbookRoutingBlocker, logbook_routing_blockers};
use aureka_workbook::{MAX_FILE, Report, inspect_bytes};
use js_sys::Uint8Array;
use leptos::prelude::*;
use serde_json::json;
use std::fmt::Write;
use wasm_bindgen_futures::JsFuture;
fn data_url(text: &str) -> String {
    let mut out = String::from("data:text/csv;charset=utf-8,");
    for byte in text.bytes() {
        let _ = write!(out, "%{byte:02X}");
    }
    out
}
#[component]
pub fn WorkbookWorkspace() -> impl IntoView {
    let room = RwSignal::new("6".to_owned());
    let year = RwSignal::new("2026".to_owned());
    let selected = NodeRef::<leptos::html::Input>::new();
    let report = RwSignal::new(None::<Report>);
    let status = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let generation = RwSignal::new(0u32);
    let invalidate = move || {
        generation.update(|n| *n = n.wrapping_add(1));
        report.set(None);
        status.set(String::new());
        busy.set(false);
    };
    view! {<section class="panel portal workspace-form" id="workbook-inspector">
        <h2>"Pemeriksaan file Excel"</h2>
        <CsvPreflight/>
        <p class="notice">"Pilih workbook logbook contoh tanpa data pribadi, maksimal 5 MiB. File diperiksa di perangkat dan tidak diunggah."</p>
        <label>"ID unit contoh"<input type="number" min="1" max="100000" prop:value=move||room.get() on:input=move|ev|{room.set(event_target_value(&ev));invalidate();}/></label>
        <label>"Tahun profil contoh"<input type="number" min="2000" max="2100" prop:value=move||year.get() on:input=move|ev|{year.set(event_target_value(&ev));invalidate();}/></label>
        <label>"File Excel"<input node_ref=selected type="file" accept=".xlsx,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" on:change=move|_|invalidate()/></label>
        <div class="actions">
        <button type="button" disabled=move||busy.get() on:click=move|_|{
            invalidate();
            let Some(unit)=room.get_untracked().parse::<u32>().ok().filter(|n|*n>0&&*n<=100000)else{status.set("ID unit tidak valid.".into());return;};
            let Some(profile_year)=year.get_untracked().parse::<u32>().ok().filter(|n|(2000..=2100).contains(n))else{status.set("Tahun profil tidak valid.".into());return;};
            let Some(file)=selected.get_untracked().and_then(|el|el.files()).and_then(|files|files.get(0))else{status.set("Pilih file Excel.".into());return;};
            let name=file.name();
            if !name.to_ascii_lowercase().ends_with(".xlsx")||file.size()<1.0||file.size()>MAX_FILE as f64{status.set("Hanya XLSX berukuran 1 byte–5 MiB.".into());return;}
            let blockers=logbook_routing_blockers(&name,unit,profile_year);
            if !blockers.is_empty(){
                status.set(blockers.into_iter().map(|blocker|match blocker{
                    LogbookRoutingBlocker::YearMismatch(declared)=>format!("Tahun pada nama workbook ({declared}) berbeda dari tahun profil ({profile_year})."),
                    LogbookRoutingBlocker::AnnualMaster=>"Workbook tahunan adalah referensi master indikator, bukan logbook unit.".to_owned(),
                    LogbookRoutingBlocker::OtherRoom{id,label}=>format!("Nama workbook merujuk ke {label} (unit {id}), bukan unit {unit}. Pilih unit yang sesuai."),
                }).collect::<Vec<_>>().join(" "));
                return;
            }
            let ticket=generation.get_untracked();
            busy.set(true);status.set("Membaca file…".into());
            leptos::task::spawn_local(async move{
                let result=async{
                    let buffer=JsFuture::from(file.array_buffer()).await.map_err(|_|"Tidak dapat membaca file.")?;
                    let bytes=Uint8Array::new(&buffer);
                    if bytes.length() as u64>MAX_FILE{return Err("Ukuran file melebihi batas.");}
                    inspect_bytes(&name,bytes.to_vec(),unit)
                }.await;
                if generation.try_get_untracked()!=Some(ticket){return;}
                match result{Ok(v)=>{let _=report.try_set(Some(v));let _=status.try_set("Inspeksi metadata selesai. Tidak ada data tersimpan.".into());},Err(_)=>{let _=status.try_set("Workbook ditolak: struktur tidak valid, tidak didukung, atau melewati batas keamanan.".into());}}
                let _=busy.try_set(false);
            });
        }>"Periksa file"</button>
        <button type="button" class="secondary" on:click=move|_|{invalidate();if let Some(el)=selected.get_untracked(){el.set_value("");}}>"Bersihkan"</button></div>
        <p role="status">{move||status.get()}</p>
        {move || report.with(|report| report.as_ref().map(|report| {
            let label = report.hint.as_ref().map_or("Tidak dikenali", |hint| hint.unit);
            let headers = ["Lembar", "Sel terisi", "Baris", "Kolom", "Sel error"];
            let exported = report.sheets.iter().map(|sheet| vec![
                json!(sheet.index), json!(sheet.used_cells), json!(sheet.rows),
                json!(sheet.columns), json!(sheet.error_cells),
            ]).collect::<Vec<_>>();
            let url = data_url(&tabular::csv_table(&headers.map(|text| json!(text)), &exported));
            view! {
                <article class="portal-card">
                    <h3>"Ringkasan workbook"</h3>
                    <p>{format!("Petunjuk unit: {label}")}</p>
                    <p>{if report.standard_for_selected_room {
                        "Nama dan struktur standar cocok (bukan izin impor)."
                    } else {
                        "Struktur atau petunjuk unit tidak cocok; perlu telaah."
                    }}</p>
                    <div class="table-scroll">
                        <table class="portal-table">
                            <thead><tr>{headers.into_iter().map(|text| view! {
                                <th scope="col">{text}</th>
                            }).collect_view()}</tr></thead>
                            <tbody>{report.sheets.iter().map(|sheet| view! {
                                <tr>
                                    <td>{sheet.index}</td><td>{sheet.used_cells}</td>
                                    <td>{sheet.rows}</td><td>{sheet.columns}</td>
                                    <td>{sheet.error_cells}</td>
                                </tr>
                            }).collect_view()}</tbody>
                        </table>
                    </div>
                    <a href=url download="aureka-metadata-workbook.csv">"Unduh ringkasan metadata CSV"</a>
                </article>
            }
        }))}
    </section>}
}

#[component]
pub fn CsvPreflight() -> impl IntoView {
    let file = NodeRef::<leptos::html::Input>::new();
    let delimiter = RwSignal::new(";".to_owned());
    let receipt = RwSignal::new(None::<aureka_workbook::csv_preflight::Receipt>);
    let message = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let generation = RwSignal::new(0u32);
    let reset = move || {
        generation.update(|v| *v = v.wrapping_add(1));
        receipt.set(None);
        message.set(String::new());
        busy.set(false);
    };
    view! {
        <details class="portal-card" id="csv-preflight">
            <summary>"Pemeriksaan struktur CSV"</summary>
            <p>"Maksimal 5 MiB dan 100.000 baris data. Pemeriksaan lokal, tanpa unggahan atau penyimpanan. Struktur valid belum berarti data siap diimpor."</p>
            <label>"Pemisah kolom"
                <select on:change=move |ev| { delimiter.set(event_target_value(&ev)); reset(); }>
                    <option value=";">"Titik koma (;)"</option>
                    <option value=",">"Koma (,)"</option>
                    <option value="tab">"Tab"</option>
                </select>
            </label>
            <label>"File CSV UTF-8"<input node_ref=file type="file" accept=".csv,text/csv" on:change=move |_| reset()/></label>
            <button type="button" disabled=move || busy.get() on:click=move |_| {
                reset();
                let Some(selected) = file.get_untracked().and_then(|el| el.files()).and_then(|files| files.get(0)) else {
                    message.set("Pilih file CSV.".into());
                    return;
                };
                if !selected.name().to_ascii_lowercase().ends_with(".csv") || selected.size() < 1.0 || selected.size() > MAX_FILE as f64 {
                    message.set("File harus CSV berukuran 1 byte–5 MiB.".into());
                    return;
                }
                let separator = match delimiter.get_untracked().as_str() { "," => ',', "tab" => '\t', _ => ';' };
                let ticket = generation.get_untracked();
                busy.set(true);
                message.set("Memeriksa struktur…".into());
                leptos::task::spawn_local(async move {
                    let result = async {
                        let buffer = JsFuture::from(selected.array_buffer()).await.map_err(|_| "file_read")?;
                        let bytes = Uint8Array::new(&buffer);
                        if bytes.length() as u64 > MAX_FILE { return Err("file_limit"); }
                        aureka_workbook::csv_preflight::inspect(&bytes.to_vec(), separator)
                    }.await;
                    if generation.try_get_untracked() != Some(ticket) { return; }
                    match result {
                        Ok(value) => {
                            let _ = receipt.try_set(Some(value));
                            let _ = message.try_set("Pemeriksaan selesai. Belum ada data yang diimpor.".into());
                        },
                        Err(code) => {
                            let reason = match code {
                                "invalid_header" => "Header kosong atau ganda.",
                                "invalid_quote" => "Format tanda petik tidak valid.",
                                "row_limit" | "column_limit" | "field_limit" | "file_limit" => "Batas ukuran atau struktur terlampaui.",
                                "missing_records" => "Header atau baris data tidak tersedia.",
                                _ => "File tidak dapat dibaca sebagai CSV UTF-8 yang valid.",
                            };
                            let _ = message.try_set(reason.into());
                        }
                    }
                    let _ = busy.try_set(false);
                });
            }>"Periksa CSV"</button>
            <button type="button" class="secondary" on:click=move |_| {
                reset();
                if let Some(el) = file.get_untracked() { el.set_value(""); }
            }>"Bersihkan file"</button>
            <p role="status">{move || message.get()}</p>
            {move || receipt.with(|value| value.as_ref().map(|value| view! {
                <dl>
                    <dt>"Kolom"</dt><dd>{value.columns}</dd>
                    <dt>"Baris data"</dt><dd>{value.records}</dd>
                    <dt>"Lebar kolom sesuai"</dt><dd>{value.valid_width}</dd>
                    <dt>"Lebar kolom tidak sesuai"</dt><dd>{value.rejected_width}</dd>
                    <dt>"Nomor record bermasalah (maksimal 20)"</dt><dd>{if value.rejected_record_numbers.is_empty() {"—".to_owned()} else {value.rejected_record_numbers.iter().map(usize::to_string).collect::<Vec<_>>().join(", ")}}</dd>
                </dl>
            }))}
        </details>
    }
}
