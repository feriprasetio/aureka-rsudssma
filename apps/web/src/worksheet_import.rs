//! A view scoped to the mounted staff worksheet. No storage, API or register mutations.
use aureka_engine::workbook_routing::{LogbookRoutingBlocker, logbook_routing_blockers};
use aureka_workbook::{
    MAX_FILE, Report,
    display::{self, Table},
};
use js_sys::Uint8Array;
use leptos::prelude::*;
use std::sync::Arc;
use wasm_bindgen_futures::JsFuture;

const PAGE: usize = 25;
type Book = Arc<(Report, Vec<Arc<Table>>)>;

#[component]
pub fn SheetIcon() -> impl IntoView {
    view! {
        <svg class="sheet-icon" aria-hidden="true" viewBox="0 0 24 24">
            <rect x="3" y="4" width="18" height="16" rx="2"/>
            <path d="M3 9h18M3 14h18M10 9v11"/>
        </svg>
    }
}

#[derive(Clone)]
struct Grid {
    table: Arc<Table>,
    start: usize,
}
impl Grid {
    fn count(&self) -> usize {
        self.table.row_count() - self.start
    }

    fn render(&self, page: usize, limit: usize, label: &'static str) -> impl IntoView + use<> {
        let t = &self.table;
        let start = self.start + page * limit;
        view! {
            <div class="table-scroll staff-table sheet-grid" role="region" aria-label=label tabindex="0">
                <table class="portal-table" aria-label=label>
                    <thead><tr>{t.cells(self.start-1).enumerate().map(|(i,c)| view!{
                        <th scope="col">{c.map(str::to_owned).unwrap_or_else(|| format!("Kolom {}",i+1))}</th>
                    }).collect_view()}</tr></thead>
                    <tbody>{(start..(start+limit).min(t.row_count())).map(|i|view!{
                        <tr>{t.cells(i).map(|c|view!{<td>{c.unwrap_or("-").to_owned()}</td>}).collect_view()}</tr>
                    }).collect_view()}</tbody>
                </table>
            </div>
        }
    }
}

#[component]
fn AppliedTable(grid: Grid) -> impl IntoView {
    let page = RwSignal::new(0usize);
    let count = grid.count();
    let name = grid.table.name.clone();
    let width = grid.table.width();
    view! {
        <div class="worksheet-result">
            <p role="status"><strong>{name}</strong>{format!(" · {count} baris · {width} kolom · Tampilan lokal")}</p>
            {move || grid.render(page.get(), PAGE, "Tabel dari Excel")}
            <div class="sheet-pager">
                <span aria-live="polite">{move || format!("{}–{} dari {count} baris",page.get()*PAGE+1,((page.get()+1)*PAGE).min(count))}</span>
                <button type="button" class="secondary" disabled=move||page.get()==0
                    on:click=move |_|page.update(|p|*p=p.saturating_sub(1))>"Sebelumnya"</button>
                <button type="button" class="secondary" disabled=move||{(page.get()+1)*PAGE >= count}
                    on:click=move |_|page.update(|p|*p+=1)>"Berikutnya"</button>
            </div>
        </div>
    }
}

fn validate(name: &str, logbook: bool, room: &str, year: &str) -> Result<u32, String> {
    if !logbook {
        return Ok(1);
    }
    let unit = room
        .parse()
        .ok()
        .filter(|n| (1..=100000).contains(n))
        .ok_or("ID unit tidak valid.")?;
    let profile_year = year
        .parse()
        .ok()
        .filter(|n| (2000..=2100).contains(n))
        .ok_or("Tahun profil tidak valid.")?;
    if let Some(blocker) = logbook_routing_blockers(name, unit, profile_year).first() {
        return Err(match blocker {
            LogbookRoutingBlocker::YearMismatch(y) => {
                format!("Tahun pada nama berkas ({y}) berbeda dari tahun profil ({profile_year}).")
            }
            LogbookRoutingBlocker::AnnualMaster => {
                "Pilih logbook unit. Berkas ini merupakan master indikator tahunan.".into()
            }
            LogbookRoutingBlocker::OtherRoom { id, label } => {
                format!("Berkas ini merujuk ke {label} (unit {id}). Periksa ID unit.")
            }
        });
    }
    Ok(unit)
}

#[component]
pub fn WorksheetImport(title: &'static str, logbook: bool) -> impl IntoView {
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let input = NodeRef::<leptos::html::Input>::new();
    let filename = RwSignal::new(String::new());
    let room = RwSignal::new("6".to_string());
    let year = RwSignal::new("2026".to_string());
    let book = RwSignal::new(None::<Book>);
    let selected = RwSignal::new(0usize);
    let header = RwSignal::new(1u32);
    let applied = RwSignal::new(None::<Grid>);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(String::new());
    let generation = RwSignal::new(0u32);
    let invalidate = move || {
        generation.update(|g| *g = g.wrapping_add(1));
        book.set(None);
        error.set(String::new());
        busy.set(false);
    };
    let clear = move || {
        invalidate();
        filename.set(String::new());
        if let Some(el) = input.get_untracked() {
            el.set_value("");
        }
    };
    let read = move || {
        invalidate();
        filename.set(String::new());
        let Some(file) = input
            .get_untracked()
            .and_then(|el| el.files())
            .and_then(|files| files.get(0))
        else {
            return;
        };
        let name = file.name();
        filename.set(name.clone());
        if !name.to_ascii_lowercase().ends_with(".xlsx")
            || !(1.0..=MAX_FILE as f64).contains(&file.size())
        {
            error.set("Pilih berkas .xlsx yang tidak kosong, maksimal 5 MiB.".into());
            return;
        }
        let unit = match validate(&name, logbook, &room.get_untracked(), &year.get_untracked()) {
            Ok(v) => v,
            Err(msg) => {
                error.set(msg);
                return;
            }
        };
        let ticket = generation.get_untracked();
        busy.set(true);
        leptos::task::spawn_local(async move {
            let buffer = JsFuture::from(file.array_buffer()).await;
            if generation.try_get_untracked() != Some(ticket) {
                return;
            }
            let result = buffer.map_err(|_| "Read error").and_then(|buffer| {
                let bytes = Uint8Array::new(&buffer);
                if u64::from(bytes.length()) > MAX_FILE {
                    return Err("Too large");
                }
                display::read(&name, bytes.to_vec(), unit)
            });
            busy.set(false);
            match result {
                Ok((report, tables)) if !tables.is_empty() => {
                    let idx = tables
                        .iter()
                        .position(|t| t.data_start(t.first_row()).is_ok())
                        .unwrap_or(0);
                    selected.set(idx);
                    header.set(tables[idx].first_row());
                    book.set(Some(Arc::new((
                        report,
                        tables.into_iter().map(Arc::new).collect(),
                    ))));
                }
                Ok(_) => error.set("Tidak ada lembar terlihat yang berisi data.".into()),
                Err(display::LIMIT) => error.set(display::LIMIT.into()),
                Err(_) => error
                    .set("Workbook ditolak. Periksa format, ukuran, dan struktur Excel.".into()),
            }
        });
    };
    let current = move || book.with(|b| b.as_ref()?.1.get(selected.get()).cloned());
    let grid = move || {
        let table = current().ok_or("")?;
        let start = table.data_start(header.get())?;
        Ok::<_, &'static str>(Grid { table, start })
    };
    let close = move || {
        if let Some(el) = dialog.get_untracked() {
            el.close();
        }
    };
    view! {
        <section id="workbook-inspector" class="worksheet-import" aria-label="Impor worksheet">
            <div class="sheet-toolbar">
                <button type="button" id="worksheet-open" class="secondary" aria-haspopup="dialog"
                    on:click=move |_|{if let Some(el)=dialog.get_untracked(){let _=el.show_modal();}}>
                    <SheetIcon/>{move ||if applied.with(Option::is_some){"Ganti Excel"}else{"Impor Excel"}}
                </button>
                <Show when=move||applied.with(Option::is_some)>
                    <button type="button" class="secondary" on:click=move |_|applied.set(None)>"Pulihkan tabel awal"</button>
                </Show>
            </div>
            {move ||applied.get().map(|grid|view!{<AppliedTable grid=grid/>})}
            <dialog node_ref=dialog class="sheet-dialog" aria-labelledby="sheet-heading" aria-describedby="sheet-help"
                on:close=move |_|clear()>
                <div class="sheet-heading">
                    <SheetIcon/>
                    <div><h2 id="sheet-heading">"Impor Excel"</h2><p>{title}</p></div>
                    <button type="button" class="secondary" aria-label="Tutup impor" on:click=move |_|close()>
                        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18"/></svg>
                    </button>
                </div>
                <div class="sheet-body">
                    <p id="sheet-help">"Gunakan berkas tanpa data pribadi. Tabel hanya tampil di perangkat ini sampai Anda keluar dari worksheet."</p>
                    {logbook.then(||view!{
                        <div class="sheet-fields">
                            <label>"ID unit"<input type="number" min="1" max="100000" prop:value=move||room.get()
                                on:input=move|ev|{room.set(event_target_value(&ev));invalidate();} on:change=move |_|read()/></label>
                            <label>"Tahun profil"<input type="number" min="2000" max="2100" prop:value=move||year.get()
                                on:input=move|ev|{year.set(event_target_value(&ev));invalidate();} on:change=move |_|read()/></label>
                        </div>
                    })}
                    <label class="sheet-picker">
                        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 16V3m-5 5 5-5 5 5M4 15v5h16v-5"/></svg>
                        <div><strong>{move||if filename.get().is_empty(){"Pilih berkas Excel".to_owned()}else{filename.get()}}</strong>
                            <span>".xlsx · Maksimal 5 MiB"</span></div>
                        <span class="sheet-browse">{move||if filename.get().is_empty(){"Pilih berkas"}else{"Ganti berkas"}}</span>
                        <input aria-label="Pilih berkas Excel" type="file" accept=".xlsx,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" node_ref=input on:change=move |_|read()/>
                    </label>
                    <div class="sheet-status" aria-live="polite">
                        {move||busy.get().then_some("Membaca lembar kerja…")}
                        {move||(!error.get().is_empty()).then(||view!{<p role="alert">{error.get()}</p>})}
                    </div>
                    {move||book.get().map(|data|{
                        let choices = data.1.iter().enumerate().map(|(i,t)|view!{
                            <option value=i.to_string() selected=i==selected.get_untracked()>{t.name.clone()}</option>
                        }).collect_view();
                        let summary=crate::workbook_workspace::summary(&data.0);
                        view!{
                            <div class="sheet-fields">
                                <label>"Lembar kerja"<select on:change=move|ev|{
                                    let i=event_target_value(&ev).parse().unwrap_or(0);
                                    if let Some(t)=data.1.get(i){selected.set(i);header.set(t.first_row());}
                                }>{choices}</select></label>
                                <label>"Baris judul"<input type="number" min="1" max="1048576" prop:value=move||if header.get()==0{String::new()}else{header.get().to_string()}
                                    on:input=move|ev|header.set(event_target_value(&ev).parse().unwrap_or(0))/></label>
                            </div>
                            {move||match grid(){
                                Err(msg)=>view!{<p role="alert">{msg}</p>}.into_any(),
                                Ok(g)=>view!{
                                    <p class="sheet-count" role="status">{format!("Pratinjau · {} dari {} baris · {} kolom",g.count().min(5),g.count(),g.table.width())}</p>
                                    {g.render(0,5,"Pratinjau Excel")}
                                    {(g.table.errors>0).then(||view!{<p role="alert">{format!("Lembar ini memuat {} sel dengan kesalahan Excel.",g.table.errors)}</p>})}
                                }.into_any()
                            }}
                            <p>"Baris kosong dilewati. Rumus tidak dijalankan. Hanya hasil yang tersimpan di Excel yang ditampilkan."</p>
                            <details><summary>"Rincian berkas"</summary>{summary}</details>
                        }
                    })}
                </div>
                <div class="sheet-footer">
                    <button type="button" class="secondary" on:click=move |_|clear()>"Bersihkan"</button>
                    <button type="button" disabled=move||grid().is_err() on:click=move |_|{
                        if let Ok(g)=grid(){applied.set(Some(g));close();}
                    }>"Terapkan tabel"</button>
                </div>
            </dialog>
        </section>
    }
}
