//! NARA artifact presentation uses the existing Rust engine; no provider or clinical data access.
use crate::nara_mascot::NaraActivity;
use aureka_engine::{
    nara_artifacts::{self, Table},
    tabular,
};
use leptos::prelude::*;
use serde_json::json;
const EXAMPLE: &str = "Data contoh, bukan jawaban NARA.\n\n| Unit | Indikator |\n| --- | --- |\n| Unit A | 8 |\n| Unit B | 6 |\n\n[[NARA_VISUAL]]{\"title\":\"Contoh jumlah indikator\",\"chartType\":\"bar\",\"xKey\":\"unit\",\"series\":[{\"dataKey\":\"jumlah\",\"label\":\"Jumlah\"}],\"data\":[{\"unit\":\"Unit A\",\"jumlah\":8},{\"unit\":\"Unit B\",\"jumlah\":6}]}[[/NARA_VISUAL]]";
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
fn csv_url(table: &Table) -> String {
    // Spreadsheet formula protection for untrusted artifact text.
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
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut url = String::from("data:text/csv;charset=utf-8,");
    for b in csv.bytes() {
        url.push('%');
        url.push(HEX[(b >> 4) as usize] as char);
        url.push(HEX[(b & 15) as usize] as char);
    }
    url
}
#[component]
pub fn NaraWorkspace(#[prop(default = false)] production: bool) -> impl IntoView {
    provide_context(RwSignal::new(NaraActivity::Ready));
    if production {
        view! {
            <LocalGuidanceWorkspace/>
            <section class="panel portal aureka-empty-module" id="nara-conversation">
                <div class="aureka-empty-module-head">
                    <h2>"NARA AI · Percakapan"</h2>
                    <span class="chip info">"Dalam persiapan aktivasi"</span>
                </div>
                <p>
                    "Asisten percakapan NARA sedang dalam tahap aktivasi. Sementara ini Anda dapat menggunakan Panduan Mutu di atas."
                </p>
            </section>
        }
        .into_any()
    } else {
        view! { <LocalGuidanceWorkspace/><ConversationWorkspace/><ArtifactWorkspace/> }.into_any()
    }
}
#[component]
pub fn HostedNara() -> impl IntoView {
    provide_context(RwSignal::new(NaraActivity::Ready));
    view! { <crate::nara_mascot::Mascot/><LocalGuidanceWorkspace/>
    {crate::native_session_client::production_origin().then(||view!{<ArtifactWorkspace hosted=true/>})} }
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

#[derive(Clone)]
struct Session {
    id: u32,
    title: String,
    messages: Vec<String>,
}
#[component]
fn ConversationWorkspace() -> impl IntoView {
    let activity = expect_context::<RwSignal<NaraActivity>>();
    let sessions = RwSignal::new(vec![Session {
        id: 1,
        title: "Sesi contoh baru".into(),
        messages: vec![],
    }]);
    let current = RwSignal::new(1u32);
    let next = RwSignal::new(2u32);
    let query = RwSignal::new(String::new());
    let prompt = RwSignal::new(String::new());
    let history = RwSignal::new(true);
    let tab = RwSignal::new("chat");
    let status = RwSignal::new(String::new());
    view! {<section class="panel portal workspace-form" id="nara-conversation">
        <h2>"NARA AI · Percakapan"</h2><p class="hint">"Draf percakapan tidak tersimpan. Jangan masukkan informasi pribadi atau klinis."</p>
        <crate::nara_mascot::Mascot/>
        <div class="portal-tabs"><button type="button" aria-pressed=move||(tab.get()=="chat").to_string() on:click=move|_|tab.set("chat")>"Percakapan"</button><button type="button" aria-pressed=move||(tab.get()=="icd").to_string() on:click=move|_|tab.set("icd")>"Telaah ICD-10"</button></div>
        <p role="status">"NARA belum tersedia untuk menjawab pertanyaan."</p>
        <div hidden=move||tab.get()!="chat" class="nara-session-layout"><aside class="portal-card">
            <button type="button" class="secondary" aria-expanded=move||history.get().to_string() on:click=move|_|history.update(|v|*v = !*v)>{move||if history.get(){"Ciutkan riwayat"}else{"Tampilkan riwayat"}}</button>
            <div hidden=move||!history.get()>
            <button type="button" disabled=move||sessions.with(|all|all.len()>=50) on:click=move|_|{let id=next.get_untracked();next.set(id.saturating_add(1));sessions.update(|s|s.insert(0,Session{id,title:"Sesi contoh baru".into(),messages:vec![]}));current.set(id);prompt.set(String::new());status.set(String::new());activity.set(NaraActivity::Ready);}>"Sesi baru"</button>
            <label>"Cari sesi"<input type="search" prop:value=move||query.get() on:input=move|ev|query.set(event_target_value(&ev))/></label>
            {move||{let q=query.get().to_lowercase();sessions.with(|all|all.iter().filter(|s|s.title.to_lowercase().contains(&q)).map(|s|(s.id,s.title.clone())).collect::<Vec<_>>()).into_iter().map(|(id,title)|{view!{<div class="actions"><button type="button" class="secondary" aria-pressed=move||(current.get()==id).to_string() on:click=move|_|{current.set(id);prompt.set(String::new());status.set(String::new());}>{title}</button><button type="button" class="secondary" aria-label="Hapus sesi contoh" on:click=move|_|{sessions.update(|all|all.retain(|x|x.id!=id));if current.get_untracked()==id{current.set(sessions.with_untracked(|all|all.first().map(|s|s.id).unwrap_or(0)));prompt.set(String::new());}status.set("Sesi dihapus.".into());}>"Hapus"</button></div>}}).collect_view()}}
            </div></aside><article class="portal-card">
            {move||{let id=current.get();sessions.with(|all|all.iter().find(|s|s.id==id).cloned()).map(|s|view!{<h3>{s.title}</h3><div class="nara-message-list">{s.messages.into_iter().map(|m|view!{<article class="portal-card"><strong>"Pertanyaan contoh"</strong><p>{m}</p><p class="hint">"Pertanyaan belum dikirim."</p></article>}).collect_view()}</div>})}}
            <label>"Pertanyaan"<textarea maxlength="1000" prop:value=move||prompt.get() on:input=move|ev|{let value=event_target_value(&ev);activity.set(if value.trim().is_empty(){NaraActivity::Ready}else{NaraActivity::Drafting});prompt.set(value);}/></label>
            <button type="button" disabled=move||current.get()==0||prompt.get().trim().is_empty() on:click=move|_|{let value=prompt.get_untracked();let id=current.get_untracked();if value.trim().is_empty()||value.len()>4000{return;}
                    if sessions.with_untracked(|all|all.iter().any(|s|s.id==id&&s.messages.len()>=30)){status.set("Batas 30 pertanyaan per sesi contoh.".into());return;}sessions.update(|all|{if let Some(s)=all.iter_mut().find(|s|s.id==id){if s.messages.is_empty(){s.title=value.chars().take(60).collect();}s.messages.push(value);}});prompt.set(String::new());status.set("Pertanyaan ditambahkan ke draf, belum dikirim.".into());activity.set(NaraActivity::Saved);}>"Catat pertanyaan contoh"</button><p role="status">{move||status.get()}</p>
        </article></div>
        <div hidden=move||tab.get()!="icd"><h3>"Telaah diagnosis ICD-10"</h3><p>"Daftar diagnosis, usulan kode dan persetujuan klinis belum tersedia."</p><a href="#/pasien/statistik/icd">"Lihat contoh agregat ICD-10"</a></div>
    </section>}
}
