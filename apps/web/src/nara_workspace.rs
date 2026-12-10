//! NARA artifact presentation uses the existing Rust engine; no provider or clinical data access.
use aureka_engine::{nara_artifacts::{self,Table},tabular};
use leptos::prelude::*;
use serde_json::json;
const EXAMPLE:&str="Contoh respons sintetis, bukan jawaban AI.\n\n| Unit | Indikator |\n| --- | --- |\n| Unit A | 8 |\n| Unit B | 6 |\n\n[[NARA_VISUAL]]{\"title\":\"Contoh jumlah indikator\",\"chartType\":\"bar\",\"xKey\":\"unit\",\"series\":[{\"dataKey\":\"jumlah\",\"label\":\"Jumlah\"}],\"data\":[{\"unit\":\"Unit A\",\"jumlah\":8},{\"unit\":\"Unit B\",\"jumlah\":6}]}[[/NARA_VISUAL]]";
fn artifact_tables(text:&str)->(String,Vec<Table>,Option<String>){
    let parsed=nara_artifacts::parse_visual(text);
    let mut tables=nara_artifacts::read_tables(&parsed.text);
    let visual=parsed.visual.map(|v|{let title=format!("{} · {}",v.title,v.chart_type);tables.tables.insert(0,nara_artifacts::visual_table(&v));title});
    (tables.summary,tables.tables,visual)
}
fn csv_url(table:&Table)->String{
    // Spreadsheet formula protection for untrusted artifact text.
    fn safe(s:&str)->String{if s.trim_start().starts_with(['=','+','-','@'])||s.starts_with(['\t','\r','\n']){format!("'{s}")}else{s.to_owned()}}
    let cols=table.columns.iter().map(|s|json!(safe(s))).collect::<Vec<_>>();
    let rows=table.rows.iter().map(|r|r.iter().map(|s|json!(safe(s))).collect()).collect::<Vec<_>>();
    let csv=tabular::csv_table(&cols,&rows);
    const HEX:&[u8;16]=b"0123456789ABCDEF";
    let mut url=String::from("data:text/csv;charset=utf-8,");
    for b in csv.bytes(){url.push('%');url.push(HEX[(b>>4)as usize]as char);url.push(HEX[(b&15)as usize]as char);}
    url
}
#[component]
pub fn NaraWorkspace()->impl IntoView{
    let input=RwSignal::new(EXAMPLE.to_owned());
    let answer=RwSignal::new(EXAMPLE.to_owned());
    let mode=RwSignal::new("table".to_owned());
    let index=RwSignal::new(0usize);
    let open=RwSignal::new(true);
    let notice=RwSignal::new(String::new());
    let parsed=move||artifact_tables(&answer.get());
    view!{
        <section class="panel portal workspace-form" id="nara-artifact-workspace">
            <h2>"NARA AI · Artefak jawaban"</h2>
            <p class="hint">"Pratinjau parser lokal untuk respons contoh. Tidak menghubungi model AI, tidak menyimpan percakapan, dan tidak mengakses data RS. Jangan masukkan data pribadi atau klinis."</p>
            <label>"Respons sintetis (Markdown / NARA_VISUAL)"<textarea maxlength="65536" prop:value=move||input.get() on:input=move|ev|input.set(event_target_value(&ev))/></label>
            <div class="actions"><button type="button" on:click=move|_|{
                let value=input.get_untracked();
                if value.len()>65536{notice.set("Respons melebihi batas 64 KiB.".into());return;}
                answer.set(value);index.set(0);open.set(true);notice.set(String::new());
            }>"Baca artefak"</button>
            <button type="button" class="secondary" on:click=move|_|{input.set(EXAMPLE.into());answer.set(EXAMPLE.into());index.set(0);open.set(true);notice.set(String::new());}>"Reset contoh"</button></div>
            <p role="status">{move||notice.get()}</p>
            <button type="button" class="secondary" aria-expanded=move||open.get().to_string() on:click=move|_|open.update(|v|*v=!*v)>{move||if open.get(){"Tutup artefak"}else{"Buka artefak"}}</button>
            <article class="portal-card" hidden=move||!open.get()>
                <h3>"Artefak jawaban"</h3>
                <div class="portal-tabs">
                    <button type="button" aria-pressed=move||(mode.get()=="table").to_string() on:click=move|_|mode.set("table".into())>"Tabel"</button>
                    <button type="button" aria-pressed=move||(mode.get()=="summary").to_string() on:click=move|_|mode.set("summary".into())>"Ringkasan"</button>
                </div>
                {move||{
                    let (summary,tables,visual)=parsed();
                    if mode.get()=="summary"{return view!{<p class="nara-summary">{summary}</p>}.into_any();}
                    let count=tables.len();
                    if count==0{return view!{<p>"Tidak ada tabel atau visual valid."</p>}.into_any();}
                    let table=tables.into_iter().nth(index.get().min(count-1)).unwrap();
                    let url=csv_url(&table);
                    view!{
                        {visual.map(|title|view!{<p class="hint">{title}" — representasi tabel tervalidasi"</p>})}
                        <label>"Pilih tabel"<select prop:value=move||index.get().to_string() on:change=move|ev|{if let Ok(i)=event_target_value(&ev).parse::<usize>(){if i<count{index.set(i);}}}>
                            {(0..count).map(|i|view!{<option value=i.to_string()>{format!("Tabel {}",i+1)}</option>}).collect_view()}
                        </select></label>
                        <div class="table-scroll"><table class="portal-table"><thead><tr>{table.columns.into_iter().map(|c|view!{<th scope="col">{c}</th>}).collect_view()}</tr></thead><tbody>
                            {table.rows.into_iter().map(|r|view!{<tr>{r.into_iter().map(|c|view!{<td>{c}</td>}).collect_view()}</tr>}).collect_view()}
                        </tbody></table></div>
                        <a href=url download="nara-artefak-sintetis.csv">"Unduh CSV"</a>
                    }.into_any()
                }}
            </article>
        </section>
    }
}
