//! Synthetic read-only previews; no clinical, employee or document data.
use aureka_engine::clinical_pathway as cp;
use leptos::prelude::*;
use std::collections::BTreeMap;
#[derive(Clone, Copy)]
struct Assignment {
    id: &'static str,
    name: &'static str,
    unit: &'static str,
    records: u32,
    first: Option<&'static str>,
    last: Option<&'static str>,
}
const PIC: [Assignment; 4] = [
    Assignment {
        id: "SYN-A",
        name: "PIC contoh A",
        unit: "Unit A",
        records: 4,
        first: Some("2027-01-03 08:00"),
        last: Some("2027-01-06 09:00"),
    },
    Assignment {
        id: "SYN-A",
        name: "PIC contoh A",
        unit: "Unit B",
        records: 0,
        first: None,
        last: None,
    },
    Assignment {
        id: "SYN-B",
        name: "PIC contoh B",
        unit: "Unit B",
        records: 8,
        first: Some("2027-01-02 10:00"),
        last: Some("2027-01-07 11:00"),
    },
    Assignment {
        id: "SYN-C",
        name: "PIC contoh C",
        unit: "Unit A",
        records: 0,
        first: None,
        last: None,
    },
];
#[derive(Default)]
struct Person {
    name: String,
    rooms: Vec<String>,
    records: u32,
    reported: u32,
    first: Option<&'static str>,
    last: Option<&'static str>,
}
fn summarize(rows: impl Iterator<Item = Assignment>) -> Vec<Person> {
    let mut groups = BTreeMap::<&str, Person>::new();
    for r in rows {
        let p = groups.entry(r.id).or_default();
        p.name = r.name.into();
        p.rooms.push(r.unit.into());
        p.records += r.records;
        if r.records > 0 {
            p.reported += 1;
            if let Some(t) = r.first {
                p.first = Some(p.first.map_or(t, |v| v.min(t)));
            }
            if let Some(t) = r.last {
                p.last = Some(p.last.map_or(t, |v| v.max(t)));
            }
        }
    }
    groups.into_values().collect()
}
#[component]
pub fn PicReporting() -> impl IntoView {
    let period = RwSignal::new("2027-01".to_owned());
    let unit = RwSignal::new("all".to_owned());
    let filter = RwSignal::new("all".to_owned());
    let query = RwSignal::new(String::new());
    let complete = RwSignal::new(true);
    view! {<section class="portal workspace-form" id="pic-reporting"><h2>"Monitoring bulanan PIC"</h2><p class="hint">"Simulasi periode Januari 2027. Tahun 2026 adalah masa transisi PMKP, bukan periode kepatuhan PIC. Tidak ada penilaian pegawai aktual."</p>
        <div class="portal-grid"><label>"Periode contoh"<select prop:value=move||period.get() on:change=move|ev|period.set(event_target_value(&ev))><option value="2026-12">"Desember 2026"</option><option value="2027-01">"Januari 2027"</option></select></label>
        <label>"Unit contoh"<select prop:value=move||unit.get() on:change=move|ev|unit.set(event_target_value(&ev))>{["all","Unit A","Unit B"].into_iter().map(|x|view!{<option value=x>{x}</option>}).collect_view()}</select></label>
        <label>"Filter PIC"<select prop:value=move||filter.get() on:change=move|ev|filter.set(event_target_value(&ev))>{[("all","Semua"),("reported","Sudah input"),("missing","Belum input"),("partial","Sebagian penugasan")].into_iter().map(|(v,l)|view!{<option value=v>{l}</option>}).collect_view()}</select></label>
        <label>"Cari"<input type="search" prop:value=move||query.get() on:input=move|ev|query.set(event_target_value(&ev))/></label>
        <label class="form-check"><input type="checkbox" prop:checked=move||complete.get() on:change=move|ev|complete.set(event_target_checked(&ev))/>"Cakupan contoh lengkap"</label></div>
        {move||{
            if period.get().as_str() < "2027-01"{return view!{<p role="status">"Monitoring kewajiban PIC belum aktif pada periode transisi."</p>}.into_any();}
            let u=unit.get();let people=summarize(PIC.into_iter().filter(|p|u=="all"||p.unit==u));
            let total=people.len();let reported=people.iter().filter(|p|p.reported>0).count();let partial=people.iter().filter(|p|p.reported>0&&(p.reported as usize)<p.rooms.len()).count();
            let missing=if complete.get()&&total>0{(total-reported).to_string()}else{"Belum diketahui".into()};
            let f=filter.get();let q=query.get().to_lowercase();
            view!{<div class="portal-grid">{[("PIC unik",total.to_string()),("Sudah input",reported.to_string()),("Belum input",missing),("Sebagian penugasan",partial.to_string())].into_iter().map(|(l,v)|view!{<article class="portal-card"><h3>{l}</h3><strong class="portal-value">{v}</strong></article>}).collect_view()}</div>
            <div class="table-scroll"><table class="portal-table"><thead><tr><th>"PIC contoh"</th><th>"Unit"</th><th>"Logbook"</th><th>"Penugasan terlapor"</th><th>"Input pertama"</th><th>"Input terakhir"</th></tr></thead><tbody>{people.into_iter().filter(|p|(f=="all"||f=="reported"&&p.reported>0||f=="missing"&&p.reported==0||f=="partial"&&p.reported>0&&(p.reported as usize)<p.rooms.len())&&format!("{} {}",p.name,p.rooms.join(" ")).to_lowercase().contains(&q)).map(|p|view!{<tr><td>{p.name}</td><td>{p.rooms.join(", ")}</td><td>{p.records}</td><td>{format!("{}/{}",p.reported,p.rooms.len())}</td><td>{p.first.unwrap_or("—")}</td><td>{p.last.unwrap_or("—")}</td></tr>}).collect_view()}</tbody></table></div>
            <p>"Sudah input berarti minimal satu penugasan memiliki catatan; bukan bukti seluruh kewajiban terpenuhi. Riwayat periode lain dan sumber server belum tersedia."</p>}.into_any()
        }}
    </section>}
}
#[component]
pub fn PathwayReview(manual: bool) -> impl IntoView {
    let service = RwSignal::new("pending".to_owned());
    let exclusion = RwSignal::new(false);
    let component = RwSignal::new("pending".to_owned());
    let validated = RwSignal::new(false);
    let clinical_excluded = RwSignal::new(false);
    let component_exclusion = RwSignal::new(false);
    let eligibility = RwSignal::new("pending".to_owned());
    let compliance = RwSignal::new("pending".to_owned());
    let input = RwSignal::new((
        Vec::<cp::ServiceObservation>::new(),
        Vec::<cp::ComponentObservation>::new(),
        Vec::<cp::EpisodeObservation>::new(),
    ));
    view! {<section class="portal workspace-form" id="pathway-extended"><h2>{if manual{"Audit Clinical Pathway manual"}else{"Hasil capaian Clinical Pathway"}}</h2><p class="hint">"Pratinjau kalkulasi sintetis, bukan audit pasien. Ketiga metrik berbeda satuan analisis dan tidak boleh digabung."</p>
        <div class="portal-grid">
            <label>"Pelayanan PPA"<select prop:value=move||service.get() on:change=move|ev|service.set(event_target_value(&ev))>{["compliant","non_compliant","pending","excluded"].into_iter().map(|v|view!{<option value=v>{v}</option>}).collect_view()}</select></label>
            <label class="form-check"><input type="checkbox" prop:checked=move||exclusion.get() on:change=move|ev|exclusion.set(event_target_checked(&ev))/>"Eksklusi PPA tervalidasi (contoh)"</label>
            <button type="button" disabled=move||input.with(|x|x.0.len()>=200) on:click=move|_|{let s=match service.get_untracked().as_str(){"compliant"=>cp::ServiceStatus::Compliant,"non_compliant"=>cp::ServiceStatus::NonCompliant,"excluded"=>cp::ServiceStatus::Excluded,_=>cp::ServiceStatus::Pending};input.update(|x|{if x.0.len()<200{x.0.push(cp::ServiceObservation{status:s,exclusion_validated:exclusion.get_untracked()});}});}>"Tambah PPA contoh"</button>
            <label>"Komponen wajib"<select prop:value=move||component.get() on:change=move|ev|component.set(event_target_value(&ev))>{["complete","incomplete","pending","not_applicable"].into_iter().map(|v|view!{<option value=v>{v}</option>}).collect_view()}</select></label>
            <label class="form-check"><input type="checkbox" prop:checked=move||validated.get() on:change=move|ev|validated.set(event_target_checked(&ev))/>"Komponen tervalidasi (contoh)"</label>
            <label class="form-check"><input type="checkbox" prop:checked=move||clinical_excluded.get() on:change=move|ev|clinical_excluded.set(event_target_checked(&ev))/>"Eksklusi klinis contoh"</label>
            <label class="form-check"><input type="checkbox" prop:checked=move||component_exclusion.get() on:change=move|ev|component_exclusion.set(event_target_checked(&ev))/>"Eksklusi komponen tervalidasi (contoh)"</label>
            <button type="button" disabled=move||input.with(|x|x.1.len()>=200) on:click=move|_|{let s=match component.get_untracked().as_str(){"complete"=>cp::ComponentStatus::Complete,"incomplete"=>cp::ComponentStatus::Incomplete,"not_applicable"=>cp::ComponentStatus::NotApplicable,_=>cp::ComponentStatus::Pending};input.update(|x|{if x.1.len()<200{x.1.push(cp::ComponentObservation{required:true,status:s,validated:validated.get_untracked(),clinically_excluded:clinical_excluded.get_untracked(),exclusion_validated:component_exclusion.get_untracked()});}});}>"Tambah komponen contoh"</button>
            <label>"Eligibility episode"<select prop:value=move||eligibility.get() on:change=move|ev|eligibility.set(event_target_value(&ev))>{["eligible","excluded","pending"].into_iter().map(|v|view!{<option value=v>{v}</option>}).collect_view()}</select></label>
            <label>"Kepatuhan episode"<select prop:value=move||compliance.get() on:change=move|ev|compliance.set(event_target_value(&ev))>{["compliant","non_compliant","pending"].into_iter().map(|v|view!{<option value=v>{v}</option>}).collect_view()}</select></label>
            <button type="button" disabled=move||input.with(|x|x.2.len()>=200) on:click=move|_|{let e=match eligibility.get_untracked().as_str(){"eligible"=>cp::Eligibility::Eligible,"excluded"=>cp::Eligibility::Excluded,_=>cp::Eligibility::Pending};let c=match compliance.get_untracked().as_str(){"compliant"=>cp::Compliance::Compliant,"non_compliant"=>cp::Compliance::NonCompliant,_=>cp::Compliance::Pending};input.update(|x|{if x.2.len()<200{x.2.push(cp::EpisodeObservation{eligibility:e,compliance:c});}});}>"Tambah episode contoh"</button>
        </div><button type="button" class="secondary" on:click=move|_|input.set((vec![],vec![],vec![]))>"Reset contoh"</button>
        {move||{let (a,b,c)=input.get();let r=cp::calculate(&cp::PathwayInput{ppa_service_observations:a,required_components:b,patient_episodes:c});let achievement=r.official_inm_ppa.achieved.map(|a|if a{"Tercapai"}else{"Belum tercapai"}).unwrap_or("Belum dapat dinilai");view!{<p>{format!("Target INM PPA {}% · {}",r.official_inm_ppa.target_pct,achievement)}</p><div class="portal-grid">{[("INM PPA",r.official_inm_ppa.rate),("Komponen wajib",r.required_component_completeness),("Episode pasien",r.patient_episode_compliance)].into_iter().map(|(l,r)|view!{<article class="portal-card"><h3>{l}</h3><strong class="portal-value">{r.percentage.map(|n|format!("{n:.2}%")).unwrap_or_else(||"Belum dapat dinilai".into())}</strong><p>{format!("{}/{} · Pending {} · Eksklusi {}",r.numerator,r.denominator,r.pending,r.excluded)}</p></article>}).collect_view()}</div>}}}
        <p>"Template diagnosis, audit SOAP, variasi klinis dan persetujuan produksi belum terintegrasi."</p><a href="#/peningkatan-kinerja-klinis/clinical-pathway">"Kembali ke daftar diagnosis"</a>
    </section>}
}
const FIELDS: [(&str, &str, &str); 10] = [
    ("Judul", "SPO contoh", "SPO contoh"),
    ("Status tersimpan", "Diarsipkan", "Draf contoh"),
    ("Tanggal terbit", "2026-01-01", ""),
    ("Jumlah halaman", "2", "3"),
    ("Pengertian", "Proses fiktif", "Proses fiktif"),
    (
        "Tujuan",
        "Dokumentasi contoh",
        "Dokumentasi dan verifikasi contoh",
    ),
    ("Kebijakan", "Contoh A", "Contoh A"),
    (
        "Prosedur (urutan tersimpan)",
        "1. Catat contoh",
        "1. Catat contoh\n2. Tinjau contoh",
    ),
    ("Unit terkait", "Unit A", "Unit A\nUnit B"),
    ("Flowchart", "Belum tercatat", "Belum tercatat"),
];
#[component]
pub fn SpoWorkspace() -> impl IntoView {
    let only = RwSignal::new(true);
    let reverse = RwSignal::new(false);
    let ambiguous = RwSignal::new(false);
    view! {<section class="portal workspace-form" id="spo-revision"><h2>"SPO · Riwayat revisi dan referensi"</h2><p class="hint">"Dokumen fiktif; bukan prosedur pelayanan klinis atau SPO yang telah disahkan. E-Regulasi tidak dihidupkan kembali."</p>
        <label class="form-check"><input type="checkbox" prop:checked=move||only.get() on:change=move|ev|only.set(event_target_checked(&ev))/>"Hanya perubahan"</label>
        <label class="form-check"><input type="checkbox" prop:checked=move||reverse.get() on:change=move|ev|reverse.set(event_target_checked(&ev))/>"Balik urutan revisi"</label>
        <label class="form-check"><input type="checkbox" prop:checked=move||ambiguous.get() on:change=move|ev|ambiguous.set(event_target_checked(&ev))/>"Simulasi identitas revisi ganda"</label>
        {move||if ambiguous.get(){view!{<p role="status">"Riwayat revisi ambigu; perbandingan dihentikan."</p>}.into_any()}else{view!{<div class="table-scroll"><table class="portal-table"><thead><tr><th>"Bagian"</th><th>{if reverse.get(){"Revisi 2"}else{"Revisi 1"}}</th><th>{if reverse.get(){"Revisi 1"}else{"Revisi 2"}}</th><th>"Status"</th></tr></thead><tbody>{FIELDS.into_iter().filter(|(_,a,b)|!only.get()||a!=b).map(|(l,a,b)|{let (a,b)=if reverse.get(){(b,a)}else{(a,b)};view!{<tr><th scope="row">{l}</th><td style="white-space:pre-wrap">{a}</td><td style="white-space:pre-wrap">{b}</td><td>{if a==b{"Sama"}else{"Berbeda"}}</td></tr>}}).collect_view()}</tbody></table></div>}.into_any()}}
        <h3>"Referensi versi lintas modul"</h3><p>"Relasi menunjuk revisi tertentu, bukan otomatis revisi terbaru."</p><div class="table-scroll"><table class="portal-table"><thead><tr><th>"Target contoh"</th><th>"Revisi saat ditautkan"</th><th>"Status relasi contoh"</th></tr></thead><tbody><tr><td>"Indikator mutu"</td><td>"1"</td><td>"Aktif · isi berubah, periksa ulang"</td></tr><tr><td>"Audit Clinical Pathway"</td><td>"1"</td><td>"Ditarik"</td></tr><tr><td>"RTL"</td><td>"1"</td><td>"Kelola melalui relasi RTL"</td></tr></tbody></table></div><p>"Tidak ada tautan, perubahan status, pengesahan atau distribusi dokumen ke server."</p>
    </section>}
}
#[component]
pub fn CategoryResults() -> impl IntoView {
    view! {<section class="portal"><h2>"Capaian menurut kategori indikator"</h2><p role="status">"Agregat kategori terotorisasi belum tersedia. Tidak menampilkan nol atau mencampur jenis pengukuran berbeda."</p><a href="#/indikator-mutu/hasil-capaian">"Lihat ringkasan capaian unit contoh"</a></section>}
}
