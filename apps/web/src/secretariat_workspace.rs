//! Secretariat local synthetic workspace; no remote storage, delivery or identity claims.
use leptos::prelude::*;

const TYPES: &[&str] = &[
    "Undangan",
    "Kegiatan",
    "Pelatihan",
    "Rapat",
    "Sosialisasi",
    "Monitoring",
    "Evaluasi",
    "Benchmarking",
    "Lainnya",
];
const CATEGORIES: &[(&str, &str)] = &[
    ("undangan", "Undangan"),
    ("materi", "Materi"),
    ("absensi", "Absensi Digital"),
    ("notulensi", "Notulensi"),
    ("gambar", "Gambar"),
];

#[derive(Clone)]
struct Document {
    category: &'static str,
    name: String,
}
#[derive(Clone)]
struct Register {
    id: usize,
    date: String,
    number: String,
    title: String,
    kind: String,
    unit: String,
    documents: Vec<Document>,
}
#[derive(Clone)]
struct Invitation {
    id: &'static str,
    owner: &'static str,
    title: &'static str,
    code: &'static str,
    date: &'static str,
    start: &'static str,
    created: &'static str,
    delivery: &'static str,
    response: &'static str,
}
fn group(row: &Invitation) -> &'static str {
    if matches!(row.response, "accepted" | "declined") {
        "responded"
    } else if row.response == "pending" && row.delivery == "sent" {
        "pending"
    } else {
        "other"
    }
}
fn rank(row: &Invitation) -> u8 {
    match group(row) {
        "pending" => 0,
        "responded" => 1,
        _ => 2,
    }
}
fn meeting_order(row: &Invitation) -> String {
    if row.date.len() == 10
        && row.date.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
    {
        format!(
            "{}T{}",
            row.date,
            if row.start.is_empty() {
                "23:59:59"
            } else {
                row.start
            }
        )
    } else {
        "9999-12-31T23:59:59".into()
    }
}
fn inbox(rows: &[Invitation], owner: &str, filter: &str) -> Vec<Invitation> {
    if owner.is_empty() {
        return Vec::new();
    }
    let mut result: Vec<_> = rows
        .iter()
        .filter(|r| r.owner == owner && (filter == "all" || group(r) == filter))
        .cloned()
        .collect();
    result.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then_with(|| {
                if group(a) == "pending" {
                    meeting_order(a).cmp(&meeting_order(b))
                } else {
                    b.created.cmp(a.created)
                }
            })
            .then_with(|| a.id.cmp(b.id))
    });
    result
}
fn initial_register() -> Vec<Register> {
    vec![
        Register {
            id: 1,
            date: "2026-12-10".into(),
            number: "SYN-001".into(),
            title: "Contoh undangan rapat mutu".into(),
            kind: "Undangan".into(),
            unit: "Unit contoh".into(),
            documents: vec![Document {
                category: "undangan",
                name: "Contoh surat undangan".into(),
            }],
        },
        Register {
            id: 2,
            date: "2026-12-09".into(),
            number: "SYN-002".into(),
            title: "Contoh monitoring program".into(),
            kind: "Monitoring".into(),
            unit: "Unit contoh".into(),
            documents: vec![],
        },
    ]
}
#[component]
pub fn SecretariatWorkspace(
    invitations: bool,
    #[prop(default = false)] production: bool,
) -> impl IntoView {
    if production {
        let title = if invitations {
            "Korespondensi & Undangan"
        } else {
            "Agenda & Kegiatan Sekretariat"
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
    let rows = RwSignal::new(initial_register());
    let query = RwSignal::new(String::new());
    let active = RwSignal::new(None::<usize>);
    let adding = RwSignal::new(false);
    let date = RwSignal::new(String::new());
    let number = RwSignal::new(String::new());
    let title = RwSignal::new(String::new());
    let kind = RwSignal::new(if invitations { "Undangan" } else { "Kegiatan" }.to_owned());
    let unit = RwSignal::new(String::new());
    let category = RwSignal::new("undangan".to_owned());
    let doc_name = RwSignal::new(String::new());
    let status = RwSignal::new(String::new());
    let filtered = move || {
        let q = query.get().trim().to_lowercase();
        rows.get()
            .into_iter()
            .filter(|r| {
                (!invitations || r.kind == "Undangan")
                    && format!("{} {} {} {}", r.title, r.number, r.kind, r.unit)
                        .to_lowercase()
                        .contains(&q)
            })
            .collect::<Vec<_>>()
    };
    view! {
        <section class="panel portal workspace-form" id="secretariat-register">
            <h2>{if invitations{"Register Undangan"}else{"Register Sekretariat"}}</h2>
            <p class="hint">"Gunakan data contoh tanpa informasi pribadi. Perubahan belum tersimpan."</p>
            <div class="actions">
                <label>"Cari register"<input type="search" prop:value=move||query.get() on:input=move|ev|query.set(event_target_value(&ev)) placeholder="Judul, nomor, jenis atau unit"/></label>
                <button type="button" on:click=move|_|{adding.update(|v|*v = !*v);status.set(String::new());}>"Tambah register"</button>
            </div>
            <div class="portal-grid" hidden=move||!adding.get()>
                <label>"Tanggal dokumen"<input type="date" prop:value=move||date.get() on:input=move|ev|date.set(event_target_value(&ev))/></label>
                <label>"Nomor dokumen"<input maxlength="100" prop:value=move||number.get() on:input=move|ev|number.set(event_target_value(&ev))/></label>
                <label>"Judul dokumen"<input maxlength="200" prop:value=move||title.get() on:input=move|ev|title.set(event_target_value(&ev))/></label>
                <label>"Jenis dokumen"<select disabled=invitations prop:value=move||kind.get() on:change=move|ev|kind.set(event_target_value(&ev))>{TYPES.iter().copied().map(|k|view!{<option value=k>{k}</option>}).collect_view()}</select></label>
                <label>"Unit kerja (contoh)"<input maxlength="100" prop:value=move||unit.get() on:input=move|ev|unit.set(event_target_value(&ev))/></label>
                <button type="button" on:click=move|_|{
                    let t=title.get_untracked().trim().to_owned();let d=date.get_untracked();
                    if t.is_empty()||t.chars().count()>200||d.is_empty(){status.set("Judul dan tanggal wajib diisi.".into());return;}
                    if rows.get_untracked().len()>=250{status.set("Batas 250 register tercapai.".into());return;}
                    rows.update(|rs|{let id=rs.iter().map(|r|r.id).max().unwrap_or(0)+1;rs.push(Register{id,date:d,number:number.get_untracked(),title:t,kind:kind.get_untracked(),unit:unit.get_untracked(),documents:vec![]});});
                    adding.set(false);title.set(String::new());number.set(String::new());date.set(String::new());unit.set(String::new());status.set("Register contoh ditambahkan pada sesi ini.".into());
                }>"Tambahkan contoh"</button>
            </div>
            <p role="status">{move||format!("{} register ditampilkan. {}",filtered().len(),status.get())}</p>
            <div class="table-scroll"><table class="portal-table"><thead><tr><th>"Tanggal"</th><th>"Nomor"</th><th>"Judul"</th><th>"Jenis"</th><th>"Isi dokumen"</th></tr></thead><tbody>
            {move||filtered().into_iter().map(|r|{let id=r.id;view!{<tr><td>{r.date}</td><td>{r.number}</td><td>{r.title}</td><td>{r.kind}</td><td><button type="button" class="secondary" on:click=move|_|{active.set(Some(id));category.set("undangan".into());doc_name.set(String::new());}>{format!("Lihat ({})",r.documents.len())}</button></td></tr>}}).collect_view()}
            </tbody></table></div>
            {move||active.get().and_then(|id|rows.get().into_iter().find(|r|r.id==id)).map(|row|{
                let id=row.id;
                view!{<article class="portal-card"><h3>{row.title}</h3><p>{row.unit}</p>
                <div class="portal-tabs">{CATEGORIES.iter().copied().map(|(key,label)|view!{<button type="button" aria-pressed=move||(category.get()==key).to_string() on:click=move|_|category.set(key.into())>{label}</button>}).collect_view()}</div>
                <ul>{move||rows.get().into_iter().find(|r|r.id==id).map(|r|r.documents.into_iter().filter(|d|d.category==category.get()).map(|d|view!{<li>{d.name}</li>}).collect_view()).unwrap_or_default()}</ul>
                <label>"Nama berkas contoh (tanpa unggah)"<input maxlength="150" prop:value=move||doc_name.get() on:input=move|ev|doc_name.set(event_target_value(&ev))/></label>
                <button type="button" on:click=move|_|{
                    let name=doc_name.get_untracked().trim().to_owned();
                    if name.is_empty()||name.chars().count()>150{return;}
                    let key=category.get_untracked();
                    if let Some((cat,_))=CATEGORIES.iter().copied().find(|(k,_)|*k==key.as_str()){
                        rows.update(|rs|{if let Some(r)=rs.iter_mut().find(|r|r.id==id).filter(|r|r.documents.len()<100){r.documents.push(Document{category:cat,name});}});
                    }doc_name.set(String::new());
                }>"Tambah metadata contoh"</button>
                <button type="button" class="secondary" on:click=move|_|active.set(None)>"Tutup detail"</button></article>}
            })}
        </section>
        {invitations.then(||view!{<InvitationInbox/>})}
    }.into_any()
}
#[component]
fn InvitationInbox() -> impl IntoView {
    let owner = "synthetic-pic";
    let rows = RwSignal::new(vec![
        Invitation {
            id: "1",
            owner,
            title: "Contoh rapat mutu",
            code: "SYN-001",
            date: "2026-12-12",
            start: "09:00",
            created: "2026-12-10",
            delivery: "sent",
            response: "pending",
        },
        Invitation {
            id: "2",
            owner,
            title: "Contoh evaluasi program",
            code: "SYN-003",
            date: "2026-12-15",
            start: "10:00",
            created: "2026-12-09",
            delivery: "sent",
            response: "accepted",
        },
        Invitation {
            id: "3",
            owner,
            title: "Contoh kegiatan draf",
            code: "SYN-004",
            date: "2026-12-16",
            start: "",
            created: "2026-12-10",
            delivery: "draft",
            response: "pending",
        },
        Invitation {
            id: "4",
            owner: "other-synthetic-pic",
            title: "Contoh milik PIC lain",
            code: "SYN-005",
            date: "2026-12-11",
            start: "08:00",
            created: "2026-12-10",
            delivery: "sent",
            response: "pending",
        },
    ]);
    let filter = RwSignal::new("all".to_owned());
    let page = RwSignal::new(1usize);
    let visible = move || inbox(&rows.get(), owner, &filter.get());
    view! {
        <section class="panel portal workspace-form" id="invitation-inbox">
            <h2>"Action Inbox · Undangan PIC"</h2><p class="hint">"Respons belum disimpan atau dikirim."</p>
            <label>"Status tugas"<select prop:value=move||filter.get() on:change=move|ev|{filter.set(event_target_value(&ev));page.set(1);}>
                <option value="all">"Semua undangan"</option><option value="pending">"Perlu respons"</option><option value="responded">"Sudah direspons"</option><option value="other">"Belum dapat ditindaklanjuti"</option>
            </select></label>
            <p role="status">{move||format!("{} undangan sesuai filter.",visible().len())}</p>
            {move||visible().into_iter().skip((page.get()-1)*25).take(25).map(|r|{let id=r.id;let pending=group(&r)=="pending";view!{
                <article class="portal-card"><h3>{r.title}</h3><p>{format!("{} · {} · {}",r.code,r.date,r.start)}</p><p>{match r.response{"accepted"=>"Dikonfirmasi","declined"=>"Tidak dapat hadir",_=>if pending{"Menunggu respons"}else{"Belum dapat ditindaklanjuti"}}}</p>
                {pending.then(||view!{<div class="actions">
                    <button type="button" on:click=move|_|{rows.update(|rs|{if let Some(x)=rs.iter_mut().find(|x|x.id==id&&x.owner==owner&&group(x)=="pending"){x.response="accepted";}});page.set(1);}>"Hadir"</button>
                    <button type="button" class="secondary" on:click=move|_|{rows.update(|rs|{if let Some(x)=rs.iter_mut().find(|x|x.id==id&&x.owner==owner&&group(x)=="pending"){x.response="declined";}});page.set(1);}>"Tidak hadir"</button>
                </div>})}</article>}}).collect_view()}
            <div class="actions"><button type="button" disabled=move||{page.get()<=1} on:click=move|_|page.update(|p|*p=p.saturating_sub(1).max(1))>"Sebelumnya"</button><button type="button" disabled=move||{page.get()*25>=visible().len()} on:click=move|_|page.update(|p|*p+=1)>"Berikutnya"</button></div>
        </section>
    }
}
