//! A view scoped to the mounted staff worksheet. Only column sizes persist. No API or register mutations.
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

// The workbook remains immutable. Only numeric layout options persist across visits.
#[component]
fn AppliedTable(grid: Grid) -> impl IntoView {
    let page = RwSignal::new(0usize);
    let count = grid.count();
    let width = grid.table.width() as usize;
    let name = grid.table.name.clone();
    let key = format!("aureka:table-layout:v1:{width}");
    let saved = window()
        .local_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item(&key).ok().flatten())
        .and_then(|v| serde_json::from_str::<Vec<u8>>(&v).ok())
        .filter(|v| {
            v.len() == width && v.iter().all(|size| *size <= 3) && v.iter().any(|size| *size > 0)
        })
        .unwrap_or_else(|| vec![1; width]);
    let sizes = RwSignal::new(saved);
    Effect::new(move |_| {
        let layout = sizes.get();
        if let (Ok(Some(storage)), Ok(value)) =
            (window().local_storage(), serde_json::to_string(&layout))
        {
            let _ = storage.set_item(&key, &value);
        }
    });
    let query = RwSignal::new(String::new());
    let filter = RwSignal::new(String::new());
    // Cancel stale scans on the next keystroke and when the worksheet unmounts.
    Effect::new(move |_| {
        let term = query.get();
        if term.is_empty() {
            filter.set(term);
        } else if let Ok(timer) = leptos::leptos_dom::helpers::set_timeout_with_handle(
            move || filter.set(term),
            std::time::Duration::from_millis(150),
        ) {
            on_cleanup(move || timer.clear());
        }
    });
    let sort = RwSignal::new(None::<(usize, bool)>);
    let edits = RwSignal::new(std::collections::BTreeMap::<(usize, usize), String>::new());
    let editing = RwSignal::new(None::<(usize, usize)>);
    let grid = StoredValue::new(grid);
    let headings = grid.with_value(|g| {
        g.table
            .cells(g.start - 1)
            .enumerate()
            .map(|(i, c)| {
                c.map(str::to_owned)
                    .unwrap_or_else(|| format!("Kolom {}", i + 1))
            })
            .collect::<Vec<_>>()
    });
    let rows = Memo::new(move |_| {
        let needle = filter.get().trim().to_lowercase();
        let order = sort.get();
        grid.with_value(|g| {
            edits.with(|values| {
                let mut rows = (g.start..g.table.row_count())
                    .filter(|&i| {
                        needle.is_empty()
                            || g.table.cells(i).enumerate().any(|(col, v)| {
                                values
                                    .get(&(i, col))
                                    .map(String::as_str)
                                    .unwrap_or(v.unwrap_or_default())
                                    .to_lowercase()
                                    .contains(&needle)
                            })
                    })
                    .collect::<Vec<_>>();
                if let Some((col, desc)) = order {
                    rows.sort_by_cached_key(|&i| {
                        values
                            .get(&(i, col))
                            .map(String::as_str)
                            .unwrap_or_else(|| {
                                g.table.cells(i).nth(col).flatten().unwrap_or_default()
                            })
                            .to_lowercase()
                    });
                    if desc {
                        rows.reverse();
                    }
                }
                rows
            })
        })
    });
    let total = move || rows.with(Vec::len);
    let current = move || page.get().min(total().saturating_sub(1) / PAGE);
    let columns = headings.clone();
    view! {
        <div class="worksheet-result">
            <p role="status"><strong>{name}</strong>{format!(" · {count} baris · {width} kolom · Tampilan lokal")}</p>
            <p class="hint">"Pilih sel untuk menyunting salinan lokal. Perubahan hilang saat tabel ditutup. Berkas asli tetap utuh."</p>
            <div class="table-actions">
                <label>"Cari di tabel"<input type="search" maxlength="100" autocomplete="off" prop:value=move||query.get()
                    on:input=move|e|{page.set(0);query.set(event_target_value(&e))}/></label>
                <details><summary>"Atur kolom"</summary>
                    {columns.into_iter().enumerate().map(|(i,h)|view!{
                        <label>{h}<select prop:value=move||sizes.with(|v|v[i].to_string())
                            on:change=move|e|{let size=event_target_value(&e).parse().unwrap_or(1);sizes.update(|v|v[i]=size)}>
                            <option value="0" disabled=move||sizes.with(|v|v[i]!=0 && v.iter().filter(|&&x|x!=0).count()==1)>"Sembunyikan"</option>
                            <option value="1">"Normal"</option><option value="2">"Lebar"</option><option value="3">"Ekstra lebar"</option>
                        </select></label>
                    }).collect_view()}
                </details>
                <button type="button" class="secondary" on:click=move |_|{query.set(String::new());sort.set(None);page.set(0);sizes.set(vec![1;width])}>"Atur ulang tampilan"</button>
            </div>
            <div class="table-scroll staff-table sheet-grid" role="region" aria-label="Tabel dari Excel" tabindex="0">
                <table class="portal-table" aria-label="Tabel dari Excel">
                    <thead><tr>{headings.into_iter().enumerate().map(|(col,h)|view!{
                        <th scope="col" hidden=move||sizes.with(|v|v[col]==0) data-size=move||sizes.with(|v|v[col].to_string())
                            aria-sort=move||sort.get().filter(|(i,_)|*i==col).map(|(_,d)|if d{"descending"}else{"ascending"})>
                            <button type="button" class="sort-key" on:click=move |_|{page.set(0);sort.update(|order|*order=Some((col,*order==Some((col,false)))))}>{h}</button>
                        </th>
                    }).collect_view()}</tr></thead>
                    <tbody>{move||{
                        let ids=rows.with(|v|v.iter().skip(current()*PAGE).take(PAGE).copied().collect::<Vec<_>>());
                        ids.into_iter().map(|i|view!{
                            <tr>{grid.with_value(|g|g.table.cells(i).enumerate().map(|(col,c)|{
                                let value=c.unwrap_or("-").to_owned();
                                let key=(i,col);
                                view!{<td hidden=move||sizes.with(|v|v[col]==0)>
                                    {move||{
                                        let text=edits.with(|v|v.get(&key).unwrap_or(&value).clone());
                                        if editing.get()==Some(key){
                                            view!{<input type="text" aria-label="Nilai sel lokal" class="cell-editor" autocomplete="off" maxlength="1024"
                                                prop:value=text on:keydown=move|e|match e.key().as_str(){
                                                    "Escape"=>editing.set(None),
                                                    "Enter"=>{let text=event_target_value(&e);editing.set(None);edits.update(|v|{v.insert(key,text);});},
                                                    _=>()
                                                } on:blur=move|_|editing.set(None)/>}.into_any()
                                        }else{
                                            view!{<button class="cell-value" type="button" on:click=move |_|editing.set(Some(key))>{text}</button>}.into_any()
                                        }
                                    }}
                                </td>}
                            }).collect_view())}</tr>
                        }).collect_view()
                    }}</tbody>
                </table>
            </div>
            <Show when=move||total()==0><p role="status">"Tidak ada baris yang cocok. Ubah kata pencarian atau atur ulang tampilan."</p></Show>
            <div class="sheet-pager">
                <span aria-live="polite">{move || format!("{}–{} dari {} baris",(current()*PAGE+1).min(total()),((current()+1)*PAGE).min(total()),total())}</span>
                <button type="button" class="secondary" disabled=move||current()==0
                    on:click=move |_|page.set(current().saturating_sub(1))>"Sebelumnya"</button>
                <button type="button" class="secondary" disabled=move||{(current()+1)*PAGE >= total()}
                    on:click=move |_|page.set(current()+1)>"Berikutnya"</button>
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
            <dialog node_ref=dialog class="sheet-dialog" aria-modal="true" aria-labelledby="sheet-heading" aria-describedby="sheet-help"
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
