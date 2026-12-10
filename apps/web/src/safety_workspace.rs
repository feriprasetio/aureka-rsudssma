//! Local synthetic safety workflows, never clinical decisions or server writes.
use aureka_engine::safety_survey::{self, Response};
use leptos::prelude::*;
use serde_json::json;
const FIELDS: [(&str, &str, &str); 29] = [
    ("1", "Tipe Insiden dan Subtipe Insiden", "text"),
    ("2", "Tipe Harm", "text"),
    (
        "3A",
        "Masalah, Asuhan Pelayanan / Care Management Problem (CMP)",
        "textarea",
    ),
    (
        "3B",
        "Masalah, Masalah Pelayanan / Service Delivery Problem (SDP)",
        "textarea",
    ),
    ("4A", "Penyebab Langsung", "textarea"),
    ("4B", "Akar Masalah", "textarea"),
    ("4C", "Grading Risk", "select"),
    (
        "5",
        "Orang yang Terlibat sebagai Penyebab Langsung Insiden",
        "textarea",
    ),
    (
        "6",
        "Proses / Fase Pelayanan Saat Terjadi Insiden",
        "textarea",
    ),
    ("7", "Faktor-Faktor Kontributor", "textarea"),
    ("8A", "Faktor Mitigasi, Untuk Pasien", "textarea"),
    ("8B", "Faktor Mitigasi, Untuk Fasyankes", "textarea"),
    (
        "8C",
        "Faktor Mitigasi, Untuk Faktor Penyebab Terkait",
        "textarea",
    ),
    ("9", "Cara Mendeteksi Insiden", "textarea"),
    ("10", "Dampak pada Fasyankes", "textarea"),
    ("11", "Rekomendasi", "textarea"),
    ("12", "Tindakan yang Akan Dilakukan", "textarea"),
    ("13A", "Tindakan Perbaikan, Kepada Pasien", "textarea"),
    ("13B", "Tindakan Perbaikan, Kepada Fasyankes", "textarea"),
    (
        "14A",
        "Tindakan untuk Mengurangi Risiko, Untuk Pasien",
        "textarea",
    ),
    (
        "14B",
        "Tindakan untuk Mengurangi Risiko, Untuk Petugas",
        "textarea",
    ),
    (
        "14C",
        "Tindakan untuk Mengurangi Risiko, Untuk Fasyankes",
        "textarea",
    ),
    (
        "14D",
        "Tindakan untuk Mengurangi Risiko, Untuk Faktor Penyebab Terkait",
        "textarea",
    ),
    ("15", "Hierarki kekuatan tindakan", "select"),
    (
        "20",
        "Alasan pemilihan hierarki kekuatan tindakan",
        "textarea",
    ),
    ("16", "Penanggung jawab tindakan (owner)", "text"),
    ("17", "Tenggat waktu tindakan (YYYY-MM-DD)", "text"),
    ("18", "Metode dan bukti verifikasi efektivitas", "textarea"),
    ("19", "Tanggal verifikasi efektivitas (YYYY-MM-DD)", "text"),
];
#[component]
fn Investigation() -> impl IntoView {
    let values: [RwSignal<String>; 29] = std::array::from_fn(|_| RwSignal::new(String::new()));
    let incident = RwSignal::new("SYN-IKP-01".to_owned());
    let message = RwSignal::new(String::new());
    view! {
        <section class="panel portal workspace-form" id="investigation-workspace">
            <h2>"Investigasi IKP · Telaah akar masalah"</h2>
            <p class="hint">"Formulir sintetis. Jangan masukkan nama, informasi pasien, atau kejadian nyata. Tidak menyimpan investigasi resmi."</p>
            <label>"Insiden contoh"<select prop:value=move||incident.get() on:change=move|ev|{incident.set(event_target_value(&ev));for v in values{v.set(String::new());}message.set(String::new());}><option value="SYN-IKP-01">"SYN-IKP-01"</option><option value="SYN-IKP-02">"SYN-IKP-02"</option></select></label>
            <div class="portal-grid">
                {FIELDS.into_iter().enumerate().map(|(i,(code,label,kind))|{
                    let value=values[i];
                    let control=if kind=="select"{
                        let options=if code=="4C"{&["Rendah","Sedang","Tinggi","Ekstrem"][..]}else{&["Kuat","Sedang","Lemah"][..]};
                        view!{<select prop:value=move||value.get() on:change=move|ev|value.set(event_target_value(&ev))><option value="">"Belum dinilai"</option>{options.iter().copied().map(|s|view!{<option value=s>{s}</option>}).collect_view()}</select>}.into_any()
                    }else if kind=="textarea"{view!{<textarea maxlength="1000" prop:value=move||value.get() on:input=move|ev|value.set(event_target_value(&ev))/>}.into_any()}
                    else{view!{<input maxlength="200" prop:value=move||value.get() on:input=move|ev|value.set(event_target_value(&ev))/>}.into_any()};
                    view!{<label>{format!("{code} · {label}")}{control}</label>}
                }).collect_view()}
            </div>
            <p role="status">{move||format!("{}/{} bidang terisi · {}",values.iter().filter(|v|!v.get().trim().is_empty()).count(),FIELDS.len(),message.get())}</p>
            <div class="actions"><button type="button" on:click=move|_|message.set("Draf contoh hanya berada dalam sesi ini.".into())>"Tandai draf contoh"</button><button type="button" class="secondary" on:click=move|_|{for v in values{v.set(String::new());}message.set(String::new());}>"Reset"</button></div>
        </section>
    }
}
#[derive(Clone)]
struct FmeaRow {
    source: String,
    process: String,
    failure: String,
    rpn: u16,
    status: &'static str,
}
#[component]
fn Factor(label: &'static str, value: RwSignal<u16>) -> impl IntoView {
    view! {<label>{label}<select prop:value=move||value.get().to_string() on:change=move|ev|{if let Some(n)=event_target_value(&ev).parse::<u16>().ok().filter(|n|(1..=5).contains(n)){value.set(n);}}>{(1..=5).map(|n|view!{<option value=n.to_string()>{n}</option>}).collect_view()}</select></label>}
}
#[component]
pub fn FmeaWorkspace(reactive: bool) -> impl IntoView {
    let rows = RwSignal::new(Vec::<FmeaRow>::new());
    let selected = RwSignal::new(String::new());
    let process = RwSignal::new(String::new());
    let failure = RwSignal::new(String::new());
    let effect = RwSignal::new(String::new());
    let cause = RwSignal::new(String::new());
    let control = RwSignal::new(String::new());
    let action = RwSignal::new(String::new());
    let owner = RwSignal::new(String::new());
    let due = RwSignal::new(String::new());
    let severity = RwSignal::new(3u16);
    let occurrence = RwSignal::new(3u16);
    let detection = RwSignal::new(3u16);
    let search = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let rpn = move || severity.get() * occurrence.get() * detection.get();
    view! {
        <section class="panel portal workspace-form" id="fmea-workspace">
            <h2>{if reactive{"FMEA Reaktif"}else{"FMEA Proaktif"}}</h2>
            <p class="hint">"Simulasi lokal, bukan penilaian risiko klinis atau rekomendasi resmi. Gunakan data fiktif saja."</p>
            <div class="portal-grid">
                {move||{let rs=rows.get();view!{<article class="portal-card"><h3>"Total analisis contoh"</h3><strong class="portal-value">{rs.len()}</strong></article><article class="portal-card"><h3>"Belum ditutup"</h3><strong class="portal-value">{rs.iter().filter(|r|r.status!="Closed").count()}</strong></article>}}}
            </div>
            {reactive.then(||view!{<label>"Insiden sumber contoh"<select prop:value=move||selected.get() on:change=move|ev|selected.set(event_target_value(&ev))><option value="">"Pilih insiden"</option>{move||["SYN-IKP-01","SYN-IKP-02","SYN-IKP-03"].into_iter().filter(|id|!rows.get().iter().any(|r|r.source==*id)).map(|id|view!{<option value=id>{id}</option>}).collect_view()}</select></label>})}
            <div class="portal-grid">
                {[( "Proses",process),("Mode kegagalan",failure),("Dampak",effect),("Penyebab",cause),("Kontrol yang ada",control),("Rencana tindakan",action),("Penanggung jawab contoh",owner)].into_iter().map(|(label,v)|view!{<label>{label}<input maxlength="200" prop:value=move||v.get() on:input=move|ev|v.set(event_target_value(&ev))/></label>}).collect_view()}
                <label>"Tenggat"<input type="date" prop:value=move||due.get() on:input=move|ev|due.set(event_target_value(&ev))/></label>
                <Factor label="Severity (1–5)" value=severity/><Factor label="Occurrence (1–5)" value=occurrence/><Factor label="Detection (1–5)" value=detection/>
            </div>
            <article class="portal-card"><h3>"RPN pratinjau"</h3><strong class="portal-value">{rpn}</strong><p>"Severity × Occurrence × Detection. Kategori prioritas resmi menunggu aturan server."</p></article>
            <button type="button" on:click=move|_|{
                let source=selected.get_untracked();let p=process.get_untracked();let f=failure.get_untracked();
                if p.trim().is_empty()||f.trim().is_empty()||(reactive&&source.is_empty()){message.set("Lengkapi proses, mode kegagalan dan insiden sumber bila reaktif.".into());return;}
                if rows.get_untracked().len()>=100||reactive&&rows.get_untracked().iter().any(|r|r.source==source){message.set("Batas contoh atau insiden sudah tertaut.".into());return;}
                let score=severity.get_untracked()*occurrence.get_untracked()*detection.get_untracked();
                rows.update(|rs|rs.push(FmeaRow{source,process:p,failure:f,rpn:score,status:"Open"}));
                selected.set(String::new());for v in [process,failure,effect,cause,control,action,owner,due]{v.set(String::new());}message.set("Analisis contoh ditambahkan hanya untuk sesi ini.".into());
            }>"Tambah analisis contoh"</button>
            <p role="status">{move||message.get()}</p>
            <label>"Cari analisis"<input type="search" prop:value=move||search.get() on:input=move|ev|search.set(event_target_value(&ev))/></label>
            <div class="table-scroll"><table class="portal-table"><thead><tr><th>"Sumber"</th><th>"Proses"</th><th>"Kegagalan"</th><th>"RPN"</th><th>"Status"</th></tr></thead><tbody>
                {move||{let q=search.get().to_lowercase();rows.get().into_iter().enumerate().filter(|(_,r)|format!("{} {} {}",r.source,r.process,r.failure).to_lowercase().contains(&q)).map(|(i,r)|view!{<tr><td>{if r.source.is_empty(){"—".into()}else{r.source}}</td><td>{r.process}</td><td>{r.failure}</td><td>{r.rpn}</td><td><button type="button" class="secondary" on:click=move|_|rows.update(|rs|{if let Some(r)=rs.get_mut(i){r.status=if r.status=="Closed"{"Open"}else{"Closed"};}})>{r.status}</button></td></tr>}).collect_view()}}
            </tbody></table></div>
        </section>
    }
}
#[component]
fn SurveyAggregate() -> impl IntoView {
    let period = RwSignal::new("2026-Q4".to_owned());
    let unit = RwSignal::new("Unit A".to_owned());
    let rating = RwSignal::new("5".to_owned());
    let samples = RwSignal::new(vec![
        ("2026-Q4".to_owned(), "Unit A".to_owned(), 5u8),
        ("2026-Q4".into(), "Unit A".into(), 4),
        ("2026-Q4".into(), "Unit A".into(), 4),
        ("2026-Q4".into(), "Unit A".into(), 3),
        ("2026-Q4".into(), "Unit A".into(), 4),
        ("2026-Q4".into(), "Unit B".into(), 5),
    ]);
    view! {
        <section class="panel portal workspace-form" id="safety-survey">
            <h2>"Survei budaya keselamatan · Ringkasan E1"</h2>
            <p class="hint">"Simulasi respons sintetis untuk rating keselamatan E1, bukan instrumen lengkap atau pengiriman survei. Kelompok di bawah lima respons valid disembunyikan."</p>
            <div class="portal-grid">
                <label>"Periode contoh"<select prop:value=move||period.get() on:change=move|ev|period.set(event_target_value(&ev))>{["2026-Q4","2027-Q1","2027-Q2","2027-Q3","2027-Q4","2028-Q1"].into_iter().map(|p|view!{<option value=p>{p}</option>}).collect_view()}</select></label>
                <label>"Unit contoh"<select prop:value=move||unit.get() on:change=move|ev|unit.set(event_target_value(&ev))><option value="Unit A">"Unit A"</option><option value="Unit B">"Unit B"</option></select></label>
                <label>"Rating E1 (1–5)"<select prop:value=move||rating.get() on:change=move|ev|rating.set(event_target_value(&ev))>{(1..=5).map(|n|view!{<option value=n.to_string()>{n}</option>}).collect_view()}</select></label>
            </div>
            <button type="button" disabled=move||samples.get().len()>=250 on:click=move|_|{if let Some(n)=rating.get_untracked().parse::<u8>().ok().filter(|n|(1..=5).contains(n)&&samples.get_untracked().len()<250){samples.update(|rs|rs.push((period.get_untracked(),unit.get_untracked(),n)));}}>"Tambah respons contoh"</button>
            <div class="table-scroll"><table class="portal-table"><thead><tr><th>"Periode"</th><th>"Unit"</th><th>"Responden"</th><th>"Rata-rata E1"</th></tr></thead><tbody>
            {move||{let rs=samples.get().into_iter().map(|(p,u,n)|Response{survey_period:p,unit_name:u,answers:Some(json!({"E1":n}))}).collect::<Vec<_>>();safety_survey::aggregate(&rs,5).unwrap_or_default().into_iter().map(|r|view!{<tr><td>{r.period}</td><td>{r.unit}</td><td>{r.respondent_count.map(|n|n.to_string()).unwrap_or_else(||"Disembunyikan".into())}</td><td>{r.mean_safety_rating.map(|n|format!("{n:.2}")).unwrap_or_else(||"Disembunyikan".into())}</td></tr>}).collect_view()}}
            </tbody></table></div>
        </section>
    }
}
#[component]
pub fn SafetyWorkspace(section: String) -> impl IntoView {
    match section.as_str(){
        "investigation"=>view!{<Investigation/>}.into_any(),
        "fmea-reactive"=>view!{<FmeaWorkspace reactive=true/>}.into_any(),
        "survey"|"responses"=>view!{<SurveyAggregate/>}.into_any(),
        _=>view!{<section class="panel portal"><h2>"Ringkasan keselamatan pasien"</h2><p>"Data produksi belum tersedia. Pilih alur simulasi pada navigasi modul."</p><div class="portal-grid">{[("Register IKP","#/keselamatan-pasien/incidents"),("Investigasi","#/keselamatan-pasien/investigation"),("FMEA Reaktif","#/keselamatan-pasien/fmea-reactive"),("Survei budaya keselamatan","#/keselamatan-pasien/survey")].into_iter().map(|(label,href)|view!{<article class="portal-card"><h3>{label}</h3><p>"Belum tersedia"</p><a href=href>"Buka simulasi"</a></article>}).collect_view()}</div></section>}.into_any()
    }
}
