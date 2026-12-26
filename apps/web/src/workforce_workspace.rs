//! Synthetic workforce workflows. No real staff records, authorization or certificate issuance.
use aureka_engine::workforce_contracts;
use leptos::prelude::*;
use serde_json::json;
const MATERIALS: [&str; 7] = [
    "Sasaran Keselamatan Pasien",
    "Peningkatan Mutu Dan Keselamatan Pasien",
    "Pelayanan Kefarmasian dan Penggunaan Obat",
    "Pengendalian dan Pencegahan Infeksi",
    "Bantuan Hidup Dasar",
    "Manajemen Fasilitas dan Keselamatan (APAR dan Evakuasi)",
    "Hak dan Kewajiban Pasien",
];
#[derive(Clone, Copy)]
struct Staff {
    code: &'static str,
    name: &'static str,
    profession: &'static str,
    position: &'static str,
    unit: &'static str,
    status: &'static str,
}
const STAFF: [Staff; 4] = [
    Staff {
        code: "SYN-01",
        name: "Staf Contoh A",
        profession: "Keperawatan",
        position: "Perawat",
        unit: "Unit A",
        status: "available",
    },
    Staff {
        code: "SYN-02",
        name: "Staf Contoh B",
        profession: "Medis",
        position: "Dokter",
        unit: "Unit B",
        status: "available",
    },
    Staff {
        code: "SYN-03",
        name: "Staf Contoh C",
        profession: "Administrasi",
        position: "Administrasi",
        unit: "Unit A",
        status: "needs_review",
    },
    Staff {
        code: "SYN-04",
        name: "Staf Contoh C",
        profession: "Administrasi",
        position: "Administrasi",
        unit: "Unit B",
        status: "inactive",
    },
];
fn norm(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn status_label(s: &str) -> &'static str {
    match s {
        "available" => "Siap ditugaskan",
        "needs_review" => "Perlu verifikasi",
        "inactive" => "Nonaktif",
        _ => "Belum diketahui",
    }
}
#[component]
fn Directory(team: bool) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let filter = RwSignal::new("all".to_owned());
    let profession = RwSignal::new("all".to_owned());
    let duplicate = RwSignal::new(false);
    let room = RwSignal::new("Unit A".to_owned());
    let chosen = RwSignal::new(String::new());
    let roster = RwSignal::new(vec![("SYN-01".to_owned(), "Unit A".to_owned())]);
    let notice = RwSignal::new(String::new());
    view! {<section class="panel portal workspace-form" id="workforce-directory">
        <h2>{if team{"Tim unit"}else{"Direktori SDM"}}</h2><p class="hint">"Data contoh staf. Perubahan penugasan belum tersimpan."</p>
        {team.then(||view!{<div class="portal-grid">
            <label>"Unit contoh"<select prop:value=move||room.get() on:change=move|ev|{room.set(event_target_value(&ev));chosen.set(String::new());}><option value="Unit A">"Unit A"</option><option value="Unit B">"Unit B"</option></select></label>
            <label>"Staf siap ditugaskan"<select prop:value=move||chosen.get() on:change=move|ev|chosen.set(event_target_value(&ev))><option value="">"Pilih staf contoh"</option>{move||STAFF.into_iter().filter(|s|s.status=="available"&&!roster.get().iter().any(|(id,u)|id==s.code&&u==&room.get())).map(|s|view!{<option value=s.code>{s.name}</option>}).collect_view()}</select></label>
            <button type="button" on:click=move|_|{let id=chosen.get_untracked();let u=room.get_untracked();if STAFF.iter().any(|s|s.code==id&&s.status=="available")&&!roster.get_untracked().iter().any(|(i,r)|i==&id&&r==&u){roster.update(|rs|rs.push((id,u)));chosen.set(String::new());notice.set("Penugasan contoh ditambahkan.".into());}}>"Tambah ke tim contoh"</button>
        </div>})}
        <div class="portal-grid">
            <label>"Cari staf"<input type="search" prop:value=move||query.get() on:input=move|ev|query.set(event_target_value(&ev))/></label>
            <label>"Status"<select prop:value=move||filter.get() on:change=move|ev|filter.set(event_target_value(&ev))>{["all","available","needs_review","inactive"].into_iter().map(|s|view!{<option value=s>{if s=="all"{"Semua"}else{status_label(s)}}</option>}).collect_view()}</select></label>
            <label>"Profesi"<select prop:value=move||profession.get() on:change=move|ev|profession.set(event_target_value(&ev))>{["all","Keperawatan","Medis","Administrasi"].into_iter().map(|s|view!{<option value=s>{s}</option>}).collect_view()}</select></label>
            <label class="form-check"><input type="checkbox" prop:checked=move||duplicate.get() on:change=move|ev|duplicate.set(event_target_checked(&ev))/>"Hanya nama duplikat"</label>
        </div><p role="status">{move||notice.get()}</p>
        <div class="table-scroll"><table class="portal-table"><thead><tr><th>"Kode"</th><th>"Nama contoh"</th><th>"Profesi"</th><th>"Jabatan"</th><th>"Unit asal"</th><th>"Status"</th>{team.then(||view!{<th>"Penugasan"</th>})}</tr></thead><tbody>
        {move||{let q=norm(&query.get());let f=filter.get();let p=profession.get();let u=room.get();let r=roster.get();STAFF.into_iter().filter(|s|(f=="all"||s.status==f)&&(p=="all"||s.profession==p)&&(!duplicate.get()||STAFF.iter().filter(|t|norm(t.name)==norm(s.name)).count()>1)&&q.split_whitespace().all(|t|norm(&format!("{} {} {} {} {}",s.code,s.name,s.profession,s.position,s.unit)).contains(t))&&(!team||r.iter().any(|(id,unit)|id==s.code&&unit==&u))).map(|s|view!{<tr><td>{s.code}</td><td>{s.name}</td><td>{s.profession}</td><td>{s.position}</td><td>{s.unit}</td><td>{status_label(s.status)}</td>{team.then(||view!{<td><button type="button" class="secondary" on:click=move|_|{let u=room.get_untracked();roster.update(|rs|rs.retain(|(id,unit)|id!=s.code||unit!=&u));}>"Lepas contoh"</button></td>})}</tr>}).collect_view()}}
        </tbody></table></div>
    </section>}
}
#[component]
fn Training() -> impl IntoView {
    let title = RwSignal::new("Pelatihan contoh".to_owned());
    let topic = RwSignal::new(String::new());
    let start = RwSignal::new(String::new());
    let end = RwSignal::new(String::new());
    let venue = RwSignal::new(String::new());
    let organizer = RwSignal::new(String::new());
    let instructors = RwSignal::new(String::new());
    let objectives = RwSignal::new(String::new());
    let participants = RwSignal::new(Vec::<String>::new());
    let chosen = RwSignal::new(String::new());
    let present = RwSignal::new(Vec::<String>::new());
    let notice = RwSignal::new(String::new());
    view! {<section class="panel portal workspace-form" id="training-workspace">
        <h2>"In-house training"</h2><p class="hint">"Data contoh peserta dan presensi. Sertifikat belum diterbitkan."</p>
        <div class="portal-grid">{[("Judul",title),("Topik",topic),("Penyelenggara contoh",organizer),("Lokasi contoh",venue),("Instruktur contoh",instructors),("Tujuan pembelajaran",objectives)].into_iter().map(|(l,s)|view!{<label>{l}<input maxlength="200" prop:value=move||s.get() on:input=move|ev|s.set(event_target_value(&ev))/></label>}).collect_view()}
        <label>"Mulai"<input type="datetime-local" prop:value=move||start.get() on:input=move|ev|start.set(event_target_value(&ev))/></label><label>"Selesai"<input type="datetime-local" prop:value=move||end.get() on:input=move|ev|end.set(event_target_value(&ev))/></label></div>
        <h3>"Peserta dan presensi contoh"</h3><label>"Pilih peserta"<select prop:value=move||chosen.get() on:change=move|ev|chosen.set(event_target_value(&ev))><option value="">"Pilih"</option>{move||STAFF.into_iter().filter(|s|s.status=="available"&&!participants.get().iter().any(|id|id==s.code)).map(|s|view!{<option value=s.code>{s.name}</option>}).collect_view()}</select></label>
        <button type="button" on:click=move|_|{let id=chosen.get_untracked();if STAFF.iter().any(|s|s.code==id&&s.status=="available")&&!participants.get_untracked().contains(&id){participants.update(|p|p.push(id));chosen.set(String::new());}}>"Tambah peserta contoh"</button>
        <table class="portal-table"><thead><tr><th>"Peserta"</th><th>"Presensi"</th></tr></thead><tbody>{move||participants.get().into_iter().map(|id|{let name=STAFF.iter().find(|s|s.code==id).map(|s|s.name).unwrap_or("Contoh");let check_id=id.clone();view!{<tr><td>{name}</td><td><input type="checkbox" aria-label="Hadir pada sesi contoh" prop:checked=move||present.get().contains(&check_id) on:change=move|ev|{let checked=event_target_checked(&ev);present.update(|p|{p.retain(|x|x!=&id);if checked{p.push(id.clone());}});}/></td></tr>}}).collect_view()}</tbody></table>
        <p role="status">{move||format!("{} peserta · {} hadir",participants.get().len(),present.get().len())}</p>
        <button type="button" on:click=move|_|{
            let event="SYN-IHT";let ps=participants.get_untracked().into_iter().map(|id|json!({"id":id,"event_id":event})).collect::<Vec<_>>();
            let a=start.get_untracked();let b=end.get_untracked();
            let valid=!title.get_untracked().trim().is_empty()&&!a.is_empty()&&!b.is_empty()&&a<=b&&workforce_contracts::training_detail(event,&json!(ps),&json!([]));
            notice.set(if valid{"Kelengkapan formulir diperiksa. Sertifikat belum diterbitkan."}else{"Lengkapi judul dan rentang tanggal yang valid."}.into());
        }>"Periksa kelengkapan contoh"</button><p role="status">{move||notice.get()}</p>
    </section>}
}
#[component]
fn Orientation() -> impl IntoView {
    let role = RwSignal::new("Peserta".to_owned());
    let period = RwSignal::new(String::new());
    let activity = RwSignal::new("Orientasi mahasiswa".to_owned());
    let signed = RwSignal::new(String::new());
    let notes = RwSignal::new(String::new());
    let checked: [RwSignal<bool>; 7] = std::array::from_fn(|_| RwSignal::new(false));
    let notice = RwSignal::new(String::new());
    view! {<section class="panel portal workspace-form" id="orientation-workspace"><h2>"Orientasi mahasiswa"</h2><p class="hint">"Data contoh peserta. Sertifikat belum diterbitkan."</p>
        <div class="portal-grid"><label>"Peran peserta"<select prop:value=move||role.get() on:change=move|ev|role.set(event_target_value(&ev))>{["Peserta","Narasumber","Sumpah Rekam Medik"].into_iter().map(|v|view!{<option value=v>{v}</option>}).collect_view()}</select></label>
        {[( "Kegiatan",activity),("Periode",period)].into_iter().map(|(l,s)|view!{<label>{l}<input maxlength="200" prop:value=move||s.get() on:input=move|ev|s.set(event_target_value(&ev))/></label>}).collect_view()}
        <label>"Tanggal contoh"<input type="date" prop:value=move||signed.get() on:input=move|ev|signed.set(event_target_value(&ev))/></label></div>
        <h3>"Materi orientasi"</h3>{MATERIALS.into_iter().enumerate().map(|(i,m)|{let s=checked[i];view!{<label class="form-check"><input type="checkbox" prop:checked=move||s.get() on:change=move|ev|s.set(event_target_checked(&ev))/>{m}</label>}}).collect_view()}
        <label>"Catatan contoh"<textarea maxlength="500" prop:value=move||notes.get() on:input=move|ev|notes.set(event_target_value(&ev))/></label>
        <p>{move||format!("{}/7 materi dipilih",checked.iter().filter(|s|s.get()).count())}</p>
        <button type="button" on:click=move|_|{let event="SYN-ORIENT";let participant="SYN-MHS";let materials=MATERIALS.into_iter().enumerate().filter(|(i,_)|checked[*i].get_untracked()).map(|(_,m)|m).collect::<Vec<_>>();let snapshot=json!({"kind":"student_orientation","layout":{},"event_id":event,"participant_id":participant,"data":{"name":"Mahasiswa Contoh","saved":{"id":participant,"event_id":event,"materials":materials}}});
        let ok=workforce_contracts::orientation_snapshot(&snapshot,event,participant)&&!activity.get_untracked().trim().is_empty()&&!period.get_untracked().trim().is_empty()&&!signed.get_untracked().is_empty()&&!materials.is_empty();notice.set(if ok{"Struktur orientasi contoh siap; tidak ada sertifikat resmi."}else{"Lengkapi kegiatan, periode, tanggal dan materi."}.into());}>"Periksa struktur contoh"</button><p role="status">{move||notice.get()}</p>
    </section>}
}
// Local synthetic drafts are keyed by both staff code and unit, never name.
#[derive(Clone, Debug, PartialEq, Eq)]
struct FppeDraft {
    status: String,
    note: String,
}

impl Default for FppeDraft {
    fn default() -> Self {
        Self {
            status: "draft".into(),
            note: String::new(),
        }
    }
}

type FppeDrafts = std::collections::HashMap<(String, String), FppeDraft>;

fn fppe_key(unit: &str, code: &str) -> Option<(String, String)> {
    STAFF
        .iter()
        .any(|s| {
            s.code == code
                && s.unit == unit
                && s.status == "available"
                && matches!(s.profession, "Medis" | "Keperawatan")
        })
        .then(|| (unit.to_owned(), code.to_owned()))
}

fn fppe_status_valid(status: &str) -> bool {
    matches!(
        status,
        "draft" | "submitted" | "validated" | "reopened" | "archived"
    )
}

#[component]
fn Fppe() -> impl IntoView {
    let unit = RwSignal::new("Unit A".to_owned());
    let selected = RwSignal::new(String::new());
    let drafts = RwSignal::new(FppeDrafts::new());
    let key = move || fppe_key(&unit.get(), &selected.get());
    let current = move || {
        key()
            .and_then(|k| drafts.with(|d| d.get(&k).cloned()))
            .unwrap_or_default()
    };
    view! {
        <section class="panel portal workspace-form">
            <h2>"FPPE · Register evaluasi"</h2>
            <p class="hint">"Data contoh. Draf dipisahkan per staf dan unit, hanya dalam memori halaman. Tidak ada penilaian atau keputusan resmi. Draf hilang saat keluar dari halaman."</p>
            <label>"Unit contoh"<select prop:value=move||unit.get() on:change=move|ev|{unit.set(event_target_value(&ev));selected.set(String::new());}><option value="Unit A">"Unit A"</option><option value="Unit B">"Unit B"</option></select></label>
            <label>"Tenaga klinis contoh"<select prop:value=move||selected.get() on:change=move|ev|selected.set(event_target_value(&ev))><option value="">"Pilih"</option>{move||STAFF.into_iter().filter(|s|fppe_key(&unit.get(),s.code).is_some()).map(|s|view!{<option value=s.code>{s.name}</option>}).collect_view()}</select></label>
            <label>"Status contoh"<select disabled=move||key().is_none() prop:value=move||current().status on:change=move|ev|{
                let value=event_target_value(&ev);
                if let Some(k)=fppe_key(&unit.get_untracked(),&selected.get_untracked()).filter(|_|fppe_status_valid(&value)){
                    drafts.update(|d|d.entry(k).or_default().status=value);
                }
            }>{[("draft","Draf"),("submitted","Menunggu validasi (contoh)"),("validated","Tervalidasi (contoh)"),("reopened","Perlu revisi (contoh)"),("archived","Diarsipkan (contoh)")].into_iter().map(|(v,l)|view!{<option value=v>{l}</option>}).collect_view()}</select></label>
            <label>"Catatan contoh"<textarea maxlength="500" disabled=move||key().is_none() prop:value=move||current().note on:input=move|ev|{
                let value=event_target_value(&ev);
                if let Some(k)=fppe_key(&unit.get_untracked(),&selected.get_untracked()){
                    drafts.update(|d|d.entry(k).or_default().note=value);
                }
            }/></label>
            <p role="status">{move||if let Some((u,id))=key(){format!("{id} · {u} · {} (contoh)",current().status)}else{"Belum ada staf contoh dipilih".into()}}</p>
        </section>
    }
}

#[component]
pub fn WorkforceWorkspace(
    section: String,
    #[prop(default = false)] production: bool,
) -> impl IntoView {
    if production {
        let title = match section.as_str() {
            "directory" => "Direktori SDM",
            "team" => "Tim & Penugasan",
            "training" => "In-House Training",
            "orientation" | "student-orientation" => "Orientasi & Praktikum",
            "fppe" => "Evaluasi Kinerja Klinis (FPPE)",
            _ => "Sumber Daya Manusia",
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
    match section.as_str(){"directory"=>view!{<Directory team=false/>}.into_any(),"team"=>view!{<Directory team=true/>}.into_any(),"training"=>view!{<Training/>}.into_any(),"student-orientation"=>view!{<Orientation/>}.into_any(),"fppe"=>view!{<Fppe/>}.into_any(),_=>view!{<section class="panel portal"><h2>"Sumber Daya Manusia"</h2><p>"Pilih direktori, tim, evaluasi atau pendidikan."</p></section>}.into_any()}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fppe_scope_requires_eligible_staff_in_selected_unit() {
        assert!(fppe_key("Unit A", "SYN-01").is_some());
        assert!(fppe_key("Unit B", "SYN-01").is_none());
        assert!(fppe_key("Unit A", "SYN-03").is_none());
        assert!(fppe_key("Unit B", "SYN-04").is_none());
        assert!(fppe_key("Unit A", "").is_none());
    }

    #[test]
    fn fppe_drafts_are_separate_by_staff_and_unit() {
        let mut drafts = FppeDrafts::new();
        let a = fppe_key("Unit A", "SYN-01").unwrap();
        let b = fppe_key("Unit B", "SYN-02").unwrap();
        drafts.entry(a.clone()).or_default().note = "Contoh A".into();
        drafts.entry(a.clone()).or_default().status = "submitted".into();
        assert_eq!(drafts.entry(b).or_default(), &FppeDraft::default());
        assert_eq!(drafts[&a].note, "Contoh A");
        assert_eq!(drafts[&a].status, "submitted");
    }

    #[test]
    fn fppe_status_rejects_unknown_values() {
        assert!(fppe_status_valid("draft"));
        assert!(fppe_status_valid("validated"));
        assert!(!fppe_status_valid("approved"));
        assert!(!fppe_status_valid(""));
    }
}
