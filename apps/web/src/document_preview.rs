//! Local draft presentation. Browser print produces PDF only if the user selects that destination.
//! No official seals, identifiers, signatures, server writes or real data.
use aureka_engine::tabular;
use leptos::prelude::*;
use serde_json::json;
use std::fmt::Write;
fn data_url(mime: &str, text: &str) -> String {
    let mut out = format!("data:{mime};charset=utf-8,");
    for b in text.bytes() {
        let _ = write!(out, "%{b:02X}");
    }
    out
}
const METRICS: [(&str, u64); 4] = [
    ("Indikator contoh", 12),
    ("Tinjauan tersedia", 8),
    ("Perlu telaah", 4),
    ("Unit contoh", 2),
];
const DETAILS: [(&str, u64); 2] = [("Unit A", 5), ("Unit B", 3)];
const LIMIT: &str = "Data seluruhnya fiktif. Bukan capaian rumah sakit, keputusan klinis, atau dokumen yang disahkan.";
fn rows(details: bool) -> Vec<(&'static str, u64)> {
    METRICS
        .into_iter()
        .chain(DETAILS.into_iter().filter(move |_| details))
        .collect()
}
fn html(details: bool, notes: bool) -> String {
    let mut s = String::from(
        "<!doctype html><html lang='id'><meta charset='utf-8'><meta http-equiv='Content-Security-Policy' content=\"default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'\"><title>Draf sintetis AUREKA</title><style>body{font:16px system-ui;color:#222;max-width:800px;margin:32px auto;padding:16px}table{border-collapse:collapse;width:100%}th,td{text-align:left;border-bottom:1px solid #ccc;padding:8px}tr{break-inside:avoid}@media print{body{margin:0;padding:0}}</style><body><strong>SIMULASI — BELUM DISAHKAN</strong><h1>Ringkasan mutu contoh</h1><p>Sumber: data fiktif lokal · Cakupan: Unit A dan B · Snapshot: contoh 2026</p><p>Metode: jumlah kategori tinjauan; tidak menghitung persentase capaian.</p><table><thead><tr><th>Tinjauan</th><th>Jumlah</th></tr></thead><tbody>",
    );
    for (l, n) in rows(details) {
        let _ = write!(s, "<tr><th>{l}</th><td>{n}</td></tr>");
    }
    s.push_str("</tbody></table><p><strong>Batasan wajib:</strong> ");
    s.push_str(LIMIT);
    s.push_str("</p>");
    if notes {
        s.push_str("<p>Tindak lanjut: tinjau sumber resmi bersama pemilik proses.</p>");
    }
    s.push_str("</body></html>");
    s
}
fn csv(details: bool, notes: bool) -> String {
    let mut r = vec![
        vec![
            json!("Metadata"),
            json!("Status"),
            json!("Draf sintetis belum disahkan"),
        ],
        vec![
            json!("Metadata"),
            json!("Sumber"),
            json!("Data fiktif lokal"),
        ],
        vec![json!("Metadata"), json!("Cakupan"), json!("Unit A dan B")],
        vec![json!("Metadata"), json!("Snapshot"), json!("Contoh 2026")],
        vec![
            json!("Metadata"),
            json!("Metode"),
            json!("Jumlah kategori tinjauan"),
        ],
        vec![json!("Metadata"), json!("Batasan"), json!(LIMIT)],
    ];
    r.extend(
        rows(details)
            .into_iter()
            .map(|(l, n)| vec![json!("Tinjauan"), json!(l), json!(n)]),
    );
    if notes {
        r.push(vec![
            json!("Catatan"),
            json!("Tindak lanjut"),
            json!("Tinjau sumber resmi bersama pemilik proses"),
        ]);
    }
    tabular::csv_table(&[json!("Jenis"), json!("Keterangan"), json!("Nilai")], &r)
}
#[component]
pub fn ReportStudio() -> impl IntoView {
    let details = RwSignal::new(true);
    let notes = RwSignal::new(true);
    let reviewed = RwSignal::new(None::<(bool, bool)>);
    let print = RwSignal::new(false);
    let accepted = move || reviewed.get() == Some((details.get(), notes.get()));
    view! {<section class="portal workspace-form" id="aggregate-report-studio"><h2>"Studio laporan agregat"</h2><p class="hint">"Draf sintetis. Tinjau ulang setiap perubahan opsi sebelum ekspor."</p>
        <div class="portal-grid">
        <label class="form-check"><input type="checkbox" prop:checked=move||details.get() on:change=move|ev|{details.set(event_target_checked(&ev));reviewed.set(None);print.set(false);}/>"Rincian per unit"</label>
        <label class="form-check"><input type="checkbox" prop:checked=move||notes.get() on:change=move|ev|{notes.set(event_target_checked(&ev));reviewed.set(None);print.set(false);}/>"Catatan tindak lanjut"</label></div>
        <article class="portal-card aureka-print-draft" data-print-active=move||if print.get()&&accepted(){"yes"}else{"no"}>
        <strong>"SIMULASI — BELUM DISAHKAN"</strong><h3>"Ringkasan mutu contoh"</h3><p>"Sumber: data fiktif lokal · Cakupan: Unit A dan B · Snapshot: contoh 2026"</p><p>"Metode: jumlah kategori tinjauan; bukan persentase capaian."</p>
        <table class="portal-table"><thead><tr><th>"Tinjauan"</th><th>"Jumlah"</th></tr></thead><tbody>{move||rows(details.get()).into_iter().map(|(l,n)|view!{<tr><th scope="row">{l}</th><td>{n}</td></tr>}).collect_view()}</tbody></table>
        <p><strong>"Batasan wajib: "</strong>{LIMIT}</p>{move||notes.get().then(||view!{<p>"Tindak lanjut: tinjau sumber resmi bersama pemilik proses."</p>})}</article>
        <button type="button" on:click=move|_|reviewed.set(Some((details.get_untracked(),notes.get_untracked())))>"Tinjau draf contoh"</button><p role="status">{move||if accepted(){"Draf ditinjau; ekspor lokal tersedia."}else{"Tinjauan diperlukan."}}</p>
        {move||accepted().then(||{let d=details.get();let n=notes.get();view!{<div class="actions"><a href=data_url("text/csv",&csv(d,n)) download="aureka-draf-sintetis.csv">"Unduh CSV"</a><a href=data_url("text/html",&html(d,n)) download="aureka-draf-sintetis.html">"Unduh HTML"</a><button type="button" on:click=move|_|print.set(true)>"Siapkan cetak PDF"</button></div>}})}
        {move||(print.get()&&accepted()).then(||view!{<p role="status">"Gunakan menu Cetak browser, lalu pilih Simpan sebagai PDF. Hanya bagian draf yang disiapkan untuk cetak. Tidak ada PDF resmi yang diterbitkan."</p><button type="button" class="secondary" on:click=move|_|print.set(false)>"Keluar dari mode cetak"</button>})}
    </section>}
}
const ELEMENTS: [(&str, &str, f64, f64); 17] = [
    ("logo_pemkot", "Area logo kota", 10., 13.),
    ("logo_rsud", "Area logo RS", 90., 13.),
    ("institution", "Institusi contoh", 50., 12.),
    ("title", "CONTOH TATA LETAK", 50., 25.),
    ("subtitle", "Tidak berlaku", 50., 31.),
    ("recipient_label", "Penerima contoh", 50., 38.),
    ("recipient_name", "Peserta fiktif", 50., 45.),
    ("role", "Peran contoh", 50., 52.),
    ("activity", "Kegiatan contoh", 50., 59.),
    ("details", "Keterangan contoh", 50., 65.),
    ("materials", "Materi contoh", 25., 72.),
    ("program_info", "Program contoh", 50., 84.),
    ("issue_date", "Area tanggal", 77., 79.),
    ("signature_left", "Area pengesahan kosong", 24., 86.),
    ("signature_right", "Area pengesahan kosong", 76., 86.),
    ("verification", "Tidak ada kode", 91., 91.),
    ("footer", "SIMULASI", 50., 96.),
];
fn defaults(orientation: bool) -> [(f64, f64); 17] {
    let mut points = ELEMENTS.map(|(_, _, x, y)| (x, y));
    if orientation {
        points[10] = (22., 69.);
        points[9] = (50., 62.);
    }
    points
}
#[component]
pub fn CertificateLayoutEditor(orientation: bool) -> impl IntoView {
    let positions = RwSignal::new(defaults(orientation));
    let active = RwSignal::new(3usize);
    let adjust = move |axis: usize, raw: String| {
        if let Ok(n) = raw.parse::<f64>()
            && n.is_finite()
        {
            let n = n.clamp(2., 98.);
            positions.update(|p| {
                let a = active.get_untracked();
                if axis == 0 { p[a].0 = n } else { p[a].1 = n }
            });
        }
    };
    view! {<section class="portal workspace-form" id="certificate-layout-preview"><h2>{if orientation{"Tata letak orientasi mahasiswa"}else{"Tata letak in-house training"}}</h2><p class="notice">"Editor tata letak sintetis. Tidak menggunakan logo, tanda tangan, nomor, atau kode sertifikat resmi. Tidak menerbitkan sertifikat."</p>
        <label>"Elemen"<select prop:value=move||active.get().to_string() on:change=move|ev|{if let Ok(i)=event_target_value(&ev).parse::<usize>() && i<ELEMENTS.len(){active.set(i);}}>{ELEMENTS.into_iter().enumerate().map(|(i,(id,_,_,_))|view!{<option value=i.to_string()>{id}</option>}).collect_view()}</select></label>
        <div class="portal-grid"><label>"Posisi X (%)"<input type="range" min="2" max="98" step="1" prop:value=move||positions.get()[active.get()].0.to_string() on:input=move|ev|adjust(0,event_target_value(&ev))/><output>{move||format!("{:.0}%",positions.get()[active.get()].0)}</output></label>
        <label>"Posisi Y (%)"<input type="range" min="2" max="98" step="1" prop:value=move||positions.get()[active.get()].1.to_string() on:input=move|ev|adjust(1,event_target_value(&ev))/><output>{move||format!("{:.0}%",positions.get()[active.get()].1)}</output></label></div>
        <button type="button" class="secondary" on:click=move|_|positions.set(defaults(orientation))>"Reset tata letak"</button>
        <div class="certificate-draft-stage" aria-label="Pratinjau tata letak sintetis"><div class="certificate-draft-watermark" aria-hidden="true">"SIMULASI"</div>
        {ELEMENTS.into_iter().enumerate().map(|(i,(_,label,_,_))|view!{<button type="button" class="certificate-draft-element" class:certificate-draft-selected=move||active.get()==i style=move||{let (x,y)=positions.get()[i];format!("left:{x}%;top:{y}%")} on:click=move|_|active.set(i)>{label}</button>}).collect_view()}
        </div><p>"Posisi disimpan sementara dalam memori. Penyesuaian persentase 2–98 mengikuti kontrak tata letak sumber. Elemen dapat bertumpuk; tata letak belum merupakan hasil cetak resmi."</p>
    </section>}
}
