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
const CATEGORY_CATALOG: [(&str, &str, &str, &str); 19] = [
    ("inm", "INM", "Indikator Nasional Mutu", "inm"),
    (
        "imp-rs-perbaikan-sistem",
        "IMP-RS",
        "Perbaikan Sistem",
        "hospital",
    ),
    (
        "imp-rs-klinis-prioritas",
        "IMP-RS",
        "Pelayanan Klinis Prioritas",
        "hospital",
    ),
    (
        "imp-rs-skp",
        "IMP-RS",
        "Sasaran Keselamatan Pasien",
        "hospital",
    ),
    (
        "imp-rs-manajemen-risiko",
        "IMP-RS",
        "Manajemen Risiko",
        "hospital",
    ),
    (
        "imp-rs-penelitian-pendidikan",
        "IMP-RS",
        "Penelitian Klinis dan Pendidikan Kedokteran",
        "hospital",
    ),
    (
        "imp-rs-renstra",
        "IMP-RS",
        "Rencana Strategis Rumah Sakit",
        "hospital",
    ),
    ("imp-unit-lokal", "IMP-Unit", "Lokal Unit Pelayanan", "unit"),
    ("imp-unit-oppe", "IMP-Unit", "Audit OPPE", "oppe"),
    (
        "imp-unit-program-nasional",
        "IMP-Unit",
        "Program Nasional",
        "program",
    ),
    (
        "audit-sc",
        "IMP-Unit",
        "Audit Medis Sectio Caesarea Elektif",
        "audit",
    ),
    (
        "audit-asfiksia",
        "IMP-Unit",
        "Audit Medis Asfiksia Neonatorum",
        "audit",
    ),
    ("audit-tb", "IMP-Unit", "Audit Medis Tuberkulosis", "audit"),
    ("audit-sirosis", "IMP-Unit", "Audit Medis Sirosis", "audit"),
    (
        "audit-pgta",
        "IMP-Unit",
        "Audit Medis Penyakit Ginjal Tahap Akhir",
        "audit",
    ),
    ("audit-stemi", "IMP-Unit", "Audit Medis STEMI", "audit"),
    ("audit-stroke", "IMP-Unit", "Audit Medis Stroke", "audit"),
    (
        "audit-dm",
        "IMP-Unit",
        "Audit Medis Diabetes Mellitus",
        "audit",
    ),
    (
        "audit-mammae",
        "IMP-Unit",
        "Audit Medis Carcinoma Mammae",
        "audit",
    ),
];
#[derive(Clone, Copy)]
struct CategoryExample {
    category: &'static str,
    unit: &'static str,
    code: &'static str,
    continuous: bool,
    target: Option<f64>,
    operator: &'static str,
    values: [Option<f64>; 3],
}
const CATEGORY_EXAMPLES: [CategoryExample; 7] = [
    CategoryExample {
        category: "inm",
        unit: "Unit A",
        code: "SYN-01",
        continuous: false,
        target: Some(90.),
        operator: ">=",
        values: [Some(92.), Some(89.), Some(95.)],
    },
    CategoryExample {
        category: "inm",
        unit: "Unit B",
        code: "SYN-02",
        continuous: false,
        target: Some(80.),
        operator: ">=",
        values: [Some(80.), None, Some(87.)],
    },
    CategoryExample {
        category: "imp-rs-perbaikan-sistem",
        unit: "Unit A",
        code: "SYN-03",
        continuous: true,
        target: Some(30.),
        operator: "<=",
        values: [Some(27.), Some(34.), Some(29.)],
    },
    CategoryExample {
        category: "imp-unit-lokal",
        unit: "Unit B",
        code: "SYN-04",
        continuous: false,
        target: Some(95.),
        operator: ">=",
        values: [None, Some(91.), Some(97.)],
    },
    CategoryExample {
        category: "audit-stroke",
        unit: "Unit A",
        code: "SYN-05",
        continuous: false,
        target: None,
        operator: ">=",
        values: [Some(90.), Some(85.), None],
    },
    CategoryExample {
        category: "audit-stroke",
        unit: "Unit B",
        code: "SYN-06",
        continuous: false,
        target: Some(80.),
        operator: ">=",
        values: [Some(0.), Some(82.), Some(88.)],
    },
    CategoryExample {
        category: "custom-belum-dipetakan",
        unit: "Unit A",
        code: "SYN-07",
        continuous: true,
        target: Some(20.),
        operator: "<=",
        values: [Some(15.), None, Some(22.)],
    },
];
fn example_value(r: CategoryExample, month: usize) -> Option<f64> {
    r.values.get(month.checked_sub(1)?).copied().flatten()
}
fn example_status(r: CategoryExample, month: usize) -> Option<bool> {
    let profile = serde_json::json!({"target_value":r.target,"target_operator":r.operator,"schema_json":{"measurement_type":if r.continuous{"minutes"}else{"ratio"}}});
    aureka_engine::indicator::compare_target(&profile, example_value(r, month), r.operator)
}
#[derive(Default)]
struct CategoryCount {
    configured: usize,
    assessed: usize,
    met: usize,
    without_data: usize,
    without_target: usize,
}
fn category_count(rows: &[CategoryExample], month: usize) -> CategoryCount {
    let mut c = CategoryCount::default();
    for &r in rows {
        c.configured += 1;
        if example_value(r, month).is_none() {
            c.without_data += 1;
        } else if let Some(met) = example_status(r, month) {
            c.assessed += 1;
            if met {
                c.met += 1;
            }
        } else {
            c.without_target += 1;
        }
    }
    c
}
#[component]
pub fn CategoryResults() -> impl IntoView {
    let program = RwSignal::new("all".to_owned());
    let category = RwSignal::new("all".to_owned());
    let room = RwSignal::new("all".to_owned());
    let month = RwSignal::new(1usize);
    let status = RwSignal::new("all".to_owned());
    let categories = move || {
        CATEGORY_CATALOG
            .into_iter()
            .chain([(
                "custom-belum-dipetakan",
                "Lainnya",
                "Kategori contoh belum dipetakan",
                "unit",
            )])
            .filter(|(_, p, _, _)| program.get() == "all" || program.get() == *p)
            .collect::<Vec<_>>()
    };
    view! {<section class="portal workspace-form" id="category-results"><h2>"Capaian menurut kategori indikator"</h2><p class="hint">"Katalog klasifikasi 2026 memuat 19 kategori sumber. Seluruh nilai contoh di bawah ini fiktif. Jumlah indikator bukan jumlah pasien, dan satuan menit tidak dirata-ratakan dengan persen."</p>
        <div class="portal-grid"><label>"Program"<select aria-label="Program" prop:value=move||program.get() on:change=move|ev|{program.set(event_target_value(&ev));category.set("all".into());}>{["all","INM","IMP-RS","IMP-Unit","Lainnya"].into_iter().map(|p|view!{<option value=p>{p}</option>}).collect_view()}</select></label>
        <label>"Kategori"<select aria-label="Kategori" prop:value=move||category.get() on:change=move|ev|category.set(event_target_value(&ev))><option value="all">"Semua kategori"</option>{move||categories().into_iter().map(|(id,_,name,_)|view!{<option value=id>{name}</option>}).collect_view()}</select></label>
        <label>"Unit contoh"<select aria-label="Unit contoh" prop:value=move||room.get() on:change=move|ev|room.set(event_target_value(&ev))>{["all","Unit A","Unit B"].into_iter().map(|u|view!{<option value=u>{u}</option>}).collect_view()}</select></label>
        <label>"Bulan contoh 2026"<select aria-label="Bulan contoh 2026" prop:value=move||month.get().to_string() on:change=move|ev|{if let Ok(n)=event_target_value(&ev).parse::<usize>()&&(1..=12).contains(&n){month.set(n);}}>{(1..=12).map(|n|view!{<option value=n.to_string()>{n}</option>}).collect_view()}</select></label>
        <label>"Status capaian"<select aria-label="Status capaian" prop:value=move||status.get() on:change=move|ev|status.set(event_target_value(&ev))>{[("all","Semua"),("met","Memenuhi"),("miss","Belum memenuhi"),("missing","Belum ada data"),("unknown","Target belum ditetapkan")].into_iter().map(|(v,l)|view!{<option value=v>{l}</option>}).collect_view()}</select></label></div>
        {move||{let m=month.get();let cat=category.get();let u=room.get();let f=status.get();let catalogue=categories();
            let rows=CATEGORY_EXAMPLES.into_iter().filter(|r|(cat=="all"||cat==r.category)&&(u=="all"||u==r.unit)&&catalogue.iter().any(|(id,_,_,_)|*id==r.category)).collect::<Vec<_>>();
            let c=category_count(&rows,m);
            let rate=if c.assessed==0{"Belum dapat dinilai".into()}else{format!("{:.1}%",100.*c.met as f64/c.assessed as f64)};
            let counts=[("Indikator contoh",c.configured),("Dinilai",c.assessed),("Memenuhi",c.met),("Belum memenuhi",c.assessed-c.met),("Tanpa data",c.without_data),("Tanpa target",c.without_target)];
            view!{<div class="portal-grid">{counts.into_iter().map(|(l,n)|view!{<article class="portal-card"><h3>{l}</h3><strong class="portal-value">{n}</strong></article>}).collect_view()}</div><p>{format!("Proporsi indikator yang memenuhi target di antara indikator yang dapat dinilai: {rate}. Bukan persentase mutu klinis.")}</p>
            <h3>"Katalog kategori dan cakupan contoh"</h3><div class="table-scroll"><table class="portal-table"><thead><tr><th>"Program"</th><th>"Kategori"</th><th>"Indikator"</th><th>"Dinilai"</th><th>"Memenuhi"</th></tr></thead><tbody>{catalogue.into_iter().filter(|(id,_,_,_)|cat=="all"||cat==*id).map(|(id,p,name,_)|{let rr=rows.iter().copied().filter(|r|r.category==id).collect::<Vec<_>>();let a=category_count(&rr,m);let n=|v:usize|if a.configured==0{"—".into()}else{v.to_string()};view!{<tr><td>{p}</td><th scope="row">{name}</th><td>{n(a.configured)}</td><td>{n(a.assessed)}</td><td>{n(a.met)}</td></tr>}}).collect_view()}</tbody></table></div>
            <h3>"Rincian indikator contoh"</h3><div class="table-scroll"><table class="portal-table"><thead><tr><th>"Kode contoh"</th><th>"Unit"</th><th>"Capaian"</th><th>"Target"</th><th>"Status"</th></tr></thead><tbody>{rows.iter().copied().filter(|r|{let value=example_value(*r,m);let s=example_status(*r,m);f=="all"||f=="met"&&s==Some(true)||f=="miss"&&s==Some(false)||f=="missing"&&value.is_none()||f=="unknown"&&value.is_some()&&s.is_none()}).map(|r|{let value=example_value(r,m);let unit=if r.continuous{" menit"}else{"%"};let fmt=|v:Option<f64>|v.map(|v|format!("{v:.1}{unit}")).unwrap_or_else(||"—".into());let label=if value.is_none(){"Belum ada data"}else{match example_status(r,m){Some(true)=>"Memenuhi",Some(false)=>"Belum memenuhi",None=>"Target belum ditetapkan"}};view!{<tr><td>{r.code}</td><td>{r.unit}</td><td>{fmt(value)}</td><td>{if r.target.is_some(){format!("{} {}",r.operator,fmt(r.target))}else{"—".into()}}</td><td>{label}</td></tr>}}).collect_view()}</tbody></table></div>
            <h3>"Tren bulanan jumlah indikator"</h3><div class="table-scroll"><table class="portal-table"><thead><tr><th>"Bulan"</th><th>"Dinilai"</th><th>"Memenuhi"</th><th>"Tanpa data"</th></tr></thead><tbody>{(1..=12).map(|m|{let a=category_count(&rows,m);view!{<tr><td>{m}</td><td>{if a.assessed==0{"—".into()}else{a.assessed.to_string()}}</td><td>{if a.assessed==0{"—".into()}else{a.met.to_string()}}</td><td>{a.without_data}</td></tr>}}).collect_view()}</tbody></table></div>
            <p>"Kategori belum dipetakan dipisahkan. Distribusi Code 1/2/3, jumlah subjek unik, agregasi sumber resmi, dan data pasien tidak tersedia pada pratinjau ini."</p>}
        }}
    </section>}
}
