//! Local, fictional program planning and improvement workflows.
//! No permission claims, production submissions, persistence or signature handling.
use aureka_engine::governance::{Action, review};
use leptos::prelude::*;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];
const PRIORITIES: [&str; 3] = ["tinggi", "sedang", "rendah"];
const AREA_STATES: [&str; 5] = ["aktif", "berjalan", "tercapai", "ditunda", "dibatalkan"];
const ACTIVITY_STATES: [&str; 5] = [
    "planned",
    "in_progress",
    "completed",
    "on_hold",
    "cancelled",
];
const ISSUERS: [(&str, &str); 4] = [
    ("DEWAN_PENGAWAS", "Dewan Pengawas"),
    ("DIREKTUR", "Direktur"),
    ("KETUA_PMKP", "Ketua PMKP"),
    ("KABID", "Kepala Bidang"),
];
const RTL_STATES: [&str; 5] = [
    "terbuka",
    "berjalan",
    "selesai",
    "terverifikasi",
    "dibatalkan",
];
#[component]
fn Field(
    label: &'static str,
    value: RwSignal<String>,
    #[prop(default = "text")] kind: &'static str,
) -> impl IntoView {
    view! {<label>{label}<input type=kind maxlength="200" prop:value=move||value.get() on:input=move|ev|value.set(event_target_value(&ev))/></label>}
}
#[component]
fn Choice(
    label: &'static str,
    value: RwSignal<String>,
    options: &'static [&'static str],
) -> impl IntoView {
    view! {<label>{label}<select prop:value=move||value.get() on:change=move|ev|value.set(event_target_value(&ev))>{options.iter().copied().map(|x|view!{<option value=x>{x}</option>}).collect_view()}</select></label>}
}
fn valid_date(s: &str, year: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, v)| i == 4 || i == 7 || v.is_ascii_digit())
        || &s[..4] != year
    {
        return false;
    }
    let y = s[..4].parse::<u32>().unwrap_or(0);
    let m = s[5..7].parse::<u8>().unwrap_or(0);
    let d = s[8..].parse::<u8>().unwrap_or(0);
    let max = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if y % 400 == 0 || (y % 4 == 0 && y % 100 != 0) {
                29
            } else {
                28
            }
        }
        _ => 0,
    };
    d > 0 && d <= max
}
#[derive(Clone)]
struct Area {
    year: String,
    title: String,
    problem: String,
    rationale: String,
    target: String,
    owner: String,
    due: String,
    priority: String,
    status: String,
}
#[derive(Clone)]
struct Activity {
    year: String,
    title: String,
    description: String,
    output: String,
    owner: String,
    start: String,
    end: String,
    status: String,
    progress: u8,
}
#[component]
fn AnnualProgram(section: String) -> impl IntoView {
    let year = RwSignal::new("2026".to_owned());
    let areas = RwSignal::new(Vec::<Area>::new());
    let activities = RwSignal::new(Vec::<Activity>::new());
    let title = RwSignal::new(String::new());
    let description = RwSignal::new(String::new());
    let rationale = RwSignal::new(String::new());
    let output = RwSignal::new(String::new());
    let owner = RwSignal::new(String::new());
    let start = RwSignal::new(String::new());
    let end = RwSignal::new(String::new());
    let priority = RwSignal::new("tinggi".to_owned());
    let area_status = RwSignal::new("aktif".to_owned());
    let activity_status = RwSignal::new("planned".to_owned());
    let progress = RwSignal::new("0".to_owned());
    let notice = RwSignal::new(String::new());
    let query = RwSignal::new(String::new());
    let timeline = section == "timeline";
    let home = section == "programs";
    view! {
        <section class="panel portal workspace-form" id="annual-program-workspace">
            <h2>{if timeline{"Rencana kegiatan dan timeline"}else if home{"Program kerja tahunan"}else{"Area prioritas"}}</h2>
            <p class="hint">"Data contoh. Perubahan belum tersimpan."</p>
            <label>"Tahun contoh"<select prop:value=move||year.get() on:change=move|ev|year.set(event_target_value(&ev))>{["2026","2027","2028"].into_iter().map(|y|view!{<option value=y>{y}</option>}).collect_view()}</select></label>
            {home.then(||view!{<div class="portal-grid"><article class="portal-card"><h3>"Area prioritas"</h3><a href="#/sekretariat/program-kerja/area-prioritas">"Buka perencanaan"</a></article><article class="portal-card"><h3>"Timeline"</h3><a href="#/sekretariat/program-kerja/timeline">"Buka jadwal"</a></article><article class="portal-card"><h3>"Usulan indikator"</h3><a href="#/indikator-mutu/usulan-indikator">"Buka usulan"</a></article><article class="portal-card"><h3>"Rekomendasi & RTL"</h3><a href="#/program/recommendations">"Buka pemantauan"</a></article></div>})}
            <div class="portal-grid">
                <Field label="Judul contoh" value=title/><Field label=if timeline{"Deskripsi"}else{"Pernyataan masalah"} value=description/>
                {(!timeline).then(||view!{<Field label="Rasional" value=rationale/><Choice label="Prioritas" value=priority options=&PRIORITIES/><Choice label="Status" value=area_status options=&AREA_STATES/>})}
                <Field label=if timeline{"Luaran"}else{"Target hasil"} value=output/><Field label="Penanggung jawab contoh" value=owner/>
                {timeline.then(||view!{<Field label="Mulai" value=start kind="date"/><Choice label="Status kegiatan" value=activity_status options=&ACTIVITY_STATES/><Field label="Progres 0–100%" value=progress kind="number"/>})}
                <Field label=if timeline{"Selesai"}else{"Tenggat"} value=end kind="date"/>
            </div>
            <button type="button" on:click=move|_|{
                let y=year.get_untracked();let t=title.get_untracked();let e=end.get_untracked();let s=start.get_untracked();
                if t.trim().is_empty()||!valid_date(&e,&y){notice.set("Judul dan tanggal pada tahun terpilih wajib valid.".into());return;}
                if timeline{
                    let Some(p)=progress.get_untracked().parse::<u8>().ok().filter(|p|*p<=100)else{notice.set("Progres harus 0–100.".into());return;};
                    if !valid_date(&s,&y)||s>e{notice.set("Rentang tanggal tidak valid.".into());return;}
                    if activities.get_untracked().len()>=100{return;}
                    activities.update(|rows|rows.push(Activity{year:y,title:t,description:description.get_untracked(),output:output.get_untracked(),owner:owner.get_untracked(),start:s,end:e,status:activity_status.get_untracked(),progress:p}));
                }else{
                    if areas.get_untracked().len()>=100{return;}
                    areas.update(|rows|rows.push(Area{year:y,title:t,problem:description.get_untracked(),rationale:rationale.get_untracked(),target:output.get_untracked(),owner:owner.get_untracked(),due:e,priority:priority.get_untracked(),status:area_status.get_untracked()}));
                }
                for v in [title,description,rationale,output,owner,start,end]{v.set(String::new());}notice.set("Baris ditambahkan ke draf.".into());
            }>"Tambah contoh"</button>
            <p role="status">{move||notice.get()}</p>
            <label>"Cari"<input type="search" prop:value=move||query.get() on:input=move|ev|query.set(event_target_value(&ev))/></label>
            {if timeline{
                view!{<div class="table-scroll"><table class="portal-table"><thead><tr><th>"Kegiatan"</th><th>"Status"</th><th>"Progres"</th>{MONTHS.into_iter().map(|m|view!{<th>{m}</th>}).collect_view()}</tr></thead><tbody>
                {move||{let y=year.get();let q=query.get().to_lowercase();activities.get().into_iter().filter(|r|r.year==y&&r.title.to_lowercase().contains(&q)).map(|r|{
                    let a=r.start[5..7].parse::<usize>().unwrap_or(0);let b=r.end[5..7].parse::<usize>().unwrap_or(0);
                    view!{<tr><th scope="row">{r.title}<small>{format!(" · {} · {} · {}",r.description,r.output,r.owner)}</small></th><td>{r.status}</td><td>{format!("{}%",r.progress)}</td>{(1..=12).map(|m|view!{<td>{if (a..=b).contains(&m){"●"}else{"—"}}</td>}).collect_view()}</tr>}
                }).collect_view()}}</tbody></table></div>}.into_any()
            }else{
                view!{<div class="table-scroll"><table class="portal-table"><thead><tr><th>"Area"</th><th>"Prioritas"</th><th>"Penanggung jawab"</th><th>"Tenggat"</th><th>"Status"</th></tr></thead><tbody>
                {move||{let y=year.get();let q=query.get().to_lowercase();areas.get().into_iter().filter(|r|r.year==y&&r.title.to_lowercase().contains(&q)).map(|r|view!{<tr><th scope="row">{r.title}<small>{format!(" · {} · {} · {}",r.problem,r.rationale,r.target)}</small></th><td>{r.priority}</td><td>{r.owner}</td><td>{r.due}</td><td>{r.status}</td></tr>}).collect_view()}}
                </tbody></table></div>}.into_any()
            }}
        </section>
    }
}
#[derive(Clone)]
struct Proposal {
    title: String,
    code: String,
    unit: String,
    status: &'static str,
}
#[component]
fn Proposals() -> impl IntoView {
    let rows = RwSignal::new(Vec::<Proposal>::new());
    let title = RwSignal::new(String::new());
    let code = RwSignal::new(String::new());
    let unit = RwSignal::new(String::new());
    let rationale = RwSignal::new(String::new());
    let num = RwSignal::new(String::new());
    let den = RwSignal::new(String::new());
    let measure = RwSignal::new("Persentase (%)".to_owned());
    let target = RwSignal::new(String::new());
    let filter = RwSignal::new("all".to_owned());
    let note = RwSignal::new(String::new());
    let grain = RwSignal::new("activity".to_owned());
    let direction = RwSignal::new("positive".to_owned());
    let metric = RwSignal::new("ratio".to_owned());
    let operator = RwSignal::new(">=".to_owned());
    let category = RwSignal::new(String::new());
    let indicator_type = RwSignal::new("IMP-Unit".to_owned());
    view! {<section class="panel portal workspace-form" id="indicator-proposals">
        <h2>"Usulan indikator mutu"</h2><p class="hint">"Data contoh. Usulan belum diajukan."</p>
        <div class="portal-grid"><Field label="Judul indikator" value=title/><Field label="Kode usulan" value=code/><Field label="Unit contoh" value=unit/><Field label="Rasional (minimal 20 karakter)" value=rationale/><Field label="Jenis indikator" value=indicator_type/><Field label="Kategori" value=category/><Field label="Satuan" value=measure/><Field label="Target" value=target/><Choice label="Operator target" value=operator options=&[">=",">","<=","<","="]/><Field label="Definisi numerator" value=num/><Field label="Definisi denominator" value=den/><Choice label="Grain" value=grain options=&["patient_episode","provider_day","daily_metric","event","activity","aggregate"]/><Choice label="Arah indikator" value=direction options=&["positive","negative"]/><Choice label="Tipe pengukuran" value=metric options=&["ratio","compliance","visit","door","minutes","numeric","occurrence"]/></div>
        <button type="button" on:click=move|_|{
            if title.get_untracked().trim().chars().count()<5||rationale.get_untracked().trim().chars().count()<20||num.get_untracked().trim().chars().count()<5||den.get_untracked().trim().chars().count()<5||unit.get_untracked().trim().is_empty()||measure.get_untracked().trim().is_empty(){note.set("Lengkapi judul, rasional, unit, satuan, numerator dan denominator sesuai batas minimal.".into());return;}
            if rows.get_untracked().len()>=100{return;}
            rows.update(|r|r.push(Proposal{title:title.get_untracked(),code:code.get_untracked(),unit:unit.get_untracked(),status:"diajukan"}));note.set("Usulan ditambahkan ke draf, belum diajukan.".into());title.set(String::new());code.set(String::new());
        }>"Susun draf pengajuan"</button><p role="status">{move||note.get()}</p>
        <Choice label="Filter status" value=filter options=&["all","diajukan","perlu_revisi","disetujui","ditolak","aktif"]/>
        <div class="table-scroll"><table class="portal-table"><thead><tr><th>"Kode"</th><th>"Judul"</th><th>"Unit"</th><th>"Status draf"</th></tr></thead><tbody>{move||{let f=filter.get();rows.get().into_iter().filter(|r|f=="all"||r.status==f).map(|r|view!{<tr><td>{r.code}</td><td>{r.title}</td><td>{r.unit}</td><td>{r.status}</td></tr>}).collect_view()}}</tbody></table></div>
    </section>}
}
#[derive(Clone)]
struct Rtl {
    issuer: String,
    title: String,
    owner: String,
    method: String,
    due: String,
    status: String,
    cycle: [String; 4],
}
#[component]
fn Recommendations() -> impl IntoView {
    let rows = RwSignal::new(Vec::<Rtl>::new());
    let title = RwSignal::new(String::new());
    let issuer = RwSignal::new("DIREKTUR".to_owned());
    let owner = RwSignal::new(String::new());
    let method = RwSignal::new("PDSA".to_owned());
    let due = RwSignal::new(String::new());
    let status = RwSignal::new("terbuka".to_owned());
    let plan = RwSignal::new(String::new());
    let do_ = RwSignal::new(String::new());
    let study = RwSignal::new(String::new());
    let act = RwSignal::new(String::new());
    let filter = RwSignal::new("ALL".to_owned());
    let message = RwSignal::new(String::new());
    let review_date = RwSignal::new("2026-12-10".to_owned());
    view! {<section class="panel portal workspace-form" id="program-rtl">
        <h2>"Rekomendasi dan Rencana Tindak Lanjut"</h2><p class="hint">"Data contoh. Evaluasi dan persetujuan belum disahkan."</p>
        <div class="portal-grid"><Field label="Judul rekomendasi contoh" value=title/><label>"Pemberi rekomendasi"<select prop:value=move||issuer.get() on:change=move|ev|issuer.set(event_target_value(&ev))>{ISSUERS.into_iter().map(|(k,l)|view!{<option value=k>{l}</option>}).collect_view()}</select></label><Field label="Penanggung jawab contoh" value=owner/><Choice label="Metode" value=method options=&["PDSA","PDCA"]/><Field label="Tenggat" value=due kind="date"/><Choice label="Status contoh" value=status options=&RTL_STATES/><Field label="Plan" value=plan/><Field label="Do" value=do_/><Field label="Study / Check" value=study/><Field label="Act" value=act/></div>
        <button type="button" on:click=move|_|{let t=title.get_untracked();let d=due.get_untracked();if t.trim().is_empty()||(!d.is_empty()&&(d.len()!=10||!valid_date(&d,&d[..4]))){message.set("Judul atau tanggal tidak valid.".into());return;}
                    if rows.get_untracked().len()>=100{return;}rows.update(|r|r.push(Rtl{issuer:issuer.get_untracked(),title:t,owner:owner.get_untracked(),method:method.get_untracked(),due:d,status:status.get_untracked(),cycle:[plan.get_untracked(),do_.get_untracked(),study.get_untracked(),act.get_untracked()]}));message.set("RTL contoh ditambahkan.".into());title.set(String::new());}>"Tambah RTL contoh"</button><p role="status">{move||message.get()}</p>
        <label>"Filter pemberi rekomendasi"<select prop:value=move||filter.get() on:change=move|ev|filter.set(event_target_value(&ev))><option value="ALL">"Semua"</option>{ISSUERS.into_iter().map(|(k,l)|view!{<option value=k>{l}</option>}).collect_view()}</select></label><Field label="Tanggal evaluasi contoh" value=review_date kind="date"/>
        {move||{let f=filter.get();let rs=rows.get().into_iter().filter(|r|f=="ALL"||r.issuer==f).collect::<Vec<_>>();
            let actions=rs.iter().map(|r|Action{recommendation_id:Some("SYN".into()),status:r.status.clone(),due_date:if r.due.is_empty(){None}else{Some(r.due.clone())},improvement_method:r.method.clone(),cycle_plan:r.cycle[0].clone(),cycle_do:r.cycle[1].clone(),cycle_study_check:r.cycle[2].clone(),cycle_act:r.cycle[3].clone()}).collect::<Vec<_>>();
            let d=review_date.get();let report=if d.len()==10&&valid_date(&d,&d[..4]){Some(review(&actions,&d))}else{None};
            view!{<div class="portal-card"><h3>"Ringkasan pemeriksaan"</h3><pre>{report.map(|r|serde_json::to_string_pretty(&r).unwrap_or_default()).unwrap_or_else(||"Tanggal contoh tidak valid".into())}</pre></div><div class="table-scroll"><table class="portal-table"><thead><tr><th>"Rekomendasi"</th><th>"Metode"</th><th>"Penanggung jawab"</th><th>"Tenggat"</th><th>"Status"</th></tr></thead><tbody>{rs.into_iter().map(|r|view!{<tr><td>{r.title}</td><td>{r.method}</td><td>{r.owner}</td><td>{r.due}</td><td>{r.status}</td></tr>}).collect_view()}</tbody></table></div>}
        }}
    </section>}
}
#[component]
pub fn ProgramWorkspace(
    section: String,
    #[prop(default = false)] production: bool,
) -> impl IntoView {
    if production {
        let title = match section.as_str() {
            "rtl" => "Evaluasi Tindak Lanjut",
            "recommendations" => "Rekomendasi & Rencana Tindak Lanjut",
            "proposals" => "Usulan Indikator Mutu",
            _ => "Tindak Lanjut & Program Kerja",
        };
        return view! {
            <section class="card aureka-empty-module">
                <div class="aureka-empty-module-head">
                    <h2>{title}</h2>
                    <span class="chip info">"Dalam persiapan integrasi"</span>
                </div>
                <p>"Belum ada data tercatat untuk periode ini. Modul sedang disiapkan untuk sinkronisasi data."</p>
            </section>
        }
        .into_any();
    }
    match section.as_str() {
        "proposals" => view! {<Proposals/>}.into_any(),
        "recommendations" => view! {<Recommendations/>}.into_any(),
        _ => view! {<AnnualProgram section=section/>}.into_any(),
    }
}
