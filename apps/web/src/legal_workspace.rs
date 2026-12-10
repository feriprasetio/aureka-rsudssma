//! Legal metadata presentation only. Never load signature images, real verification codes or issue credentials.
use aureka_engine::public_feed::{self, Domain};
use leptos::prelude::*;
use serde_json::json;
#[derive(Clone, Copy)]
struct Asset {
    code: &'static str,
    owner: &'static str,
    position: &'static str,
    role: &'static str,
    status: &'static str,
    quarantined: bool,
}
const ASSETS: [Asset; 4] = [
    Asset {
        code: "SYN-ASSET-01",
        owner: "Pejabat Contoh A",
        position: "Direktur contoh",
        role: "DIREKTUR",
        status: "pending_authorization",
        quarantined: false,
    },
    Asset {
        code: "SYN-ASSET-02",
        owner: "Pejabat Contoh B",
        position: "Pengelola contoh",
        role: "PMKP",
        status: "active",
        quarantined: false,
    },
    Asset {
        code: "SYN-ASSET-03",
        owner: "Pejabat Contoh C",
        position: "Pengelola contoh",
        role: "MANAGEMENT",
        status: "revoked",
        quarantined: false,
    },
    Asset {
        code: "SYN-ASSET-04",
        owner: "Pejabat Contoh D",
        position: "Pengelola contoh",
        role: "PMKP",
        status: "pending_authorization",
        quarantined: true,
    },
];
fn label(a: Asset) -> &'static str {
    if a.quarantined {
        return "Karantina keamanan";
    }
    match a.status {
        "pending_authorization" => "Menunggu otorisasi pemilik",
        "active" => "Aktif (contoh)",
        "revoked" => "Dicabut (contoh)",
        _ => "Belum diketahui",
    }
}
#[component]
pub fn DocumentVerification() -> impl IntoView {
    view! {<section class="panel portal" id="document-verification" aria-live="polite">
        <p class="eyebrow">"AUREKA · VERIFIKASI DOKUMEN"</p><h1>"Verifikasi belum tersedia"</h1>
        <p role="status">"Endpoint verifikasi terautentikasi belum terhubung. Keabsahan maupun status pencabutan dokumen tidak dapat dipastikan."</p>
        <p>"Tidak ada isi dokumen, gambar tanda tangan, identitas penanda tangan, atau kode verifikasi yang ditampilkan maupun dikirim. Persetujuan internal AUREKA bukan tanda tangan elektronik tersertifikasi dari PSrE."</p>
        <a href="#/pengaturan/legal">"Kembali ke Legal dan Asset (simulasi)"</a>
    </section>}
}
#[component]
pub fn LegalWorkspace() -> impl IntoView {
    let query = RwSignal::new(String::new());
    let status = RwSignal::new("all".to_owned());
    let tab = RwSignal::new("assets");
    view! {<section class="panel portal workspace-form" id="legal-assets">
        <h2>"Legal dan Asset"</h2><p class="notice">"Register sintetis, bukan data pejabat atau dokumen RS. Tidak ada penerbitan, otorisasi, penggantian aset, maupun persetujuan resmi."</p>
        <div class="portal-tabs"><button type="button" aria-pressed=move||(tab.get()=="assets").to_string() on:click=move|_|tab.set("assets")>"Aset tanda tangan"</button><button type="button" aria-pressed=move||(tab.get()=="artifacts").to_string() on:click=move|_|tab.set("artifacts")>"Lembar persetujuan"</button><button type="button" aria-pressed=move||(tab.get()=="verify").to_string() on:click=move|_|tab.set("verify")>"Verifikasi"</button></div>
        {move||match tab.get(){
            "assets"=>view!{
                <div class="portal-grid"><article class="portal-card"><h3>"Aset contoh"</h3><strong class="portal-value">{ASSETS.len()}</strong></article><article class="portal-card"><h3>"Aktif (contoh)"</h3><strong class="portal-value">{ASSETS.iter().filter(|a|a.status=="active"&&!a.quarantined).count()}</strong></article><article class="portal-card"><h3>"Karantina (contoh)"</h3><strong class="portal-value">{ASSETS.iter().filter(|a|a.quarantined).count()}</strong></article></div>
                <label>"Cari kode atau pejabat fiktif"<input type="search" prop:value=move||query.get() on:input=move|ev|query.set(event_target_value(&ev))/></label>
                <label>"Filter status"<select prop:value=move||status.get() on:change=move|ev|status.set(event_target_value(&ev))>{[("all","Semua"),("pending_authorization","Menunggu otorisasi"),("active","Aktif"),("revoked","Dicabut"),("quarantined","Karantina")].into_iter().map(|(v,l)|view!{<option value=v>{l}</option>}).collect_view()}</select></label>
                <div class="table-scroll"><table class="portal-table"><thead><tr><th>"Kode contoh"</th><th>"Pemilik"</th><th>"Jabatan"</th><th>"Peran"</th><th>"Status"</th></tr></thead><tbody>
                {move||{let s=status.get();let q=query.get().to_lowercase();ASSETS.into_iter().filter(|a|(s=="all"||(s=="quarantined"&&a.quarantined)||(!a.quarantined&&a.status==s))&&format!("{} {} {}",a.code,a.owner,a.position).to_lowercase().contains(&q)).map(|a|view!{<tr><td>{a.code}</td><td>{a.owner}</td><td>{a.position}</td><td>{a.role}</td><td>{label(a)}</td></tr>}).collect_view()}}
                </tbody></table></div>
                <p>"Aset gambar tetap privat. Pemulihan aset karantina memerlukan pemilik dan server berwenang."</p>
            }.into_any(),
            "artifacts"=>view!{<article class="portal-card"><h3>"Lembar Persetujuan Pengguna"</h3><p>"Register dokumen resmi belum dapat dibaca; jumlah dokumen dan persetujuan belum diketahui."</p><dl><dt>"Kode dokumen"</dt><dd>"—"</dd><dt>"Judul / jenis"</dt><dd>"—"</dd><dt>"SHA-256 dokumen"</dt><dd>"Belum tersedia"</dd><dt>"Pejabat dan waktu persetujuan"</dt><dd>"Belum tersedia"</dd></dl><p>"Tidak ada tanda tangan atau QR yang dibuat oleh pratinjau ini."</p></article>}.into_any(),
            _=>view!{<DocumentVerification/>}.into_any()
        }}
    </section>}
}
#[component]
pub fn PublicationDesk() -> impl IntoView {
    let scenario = RwSignal::new("safe");
    view! {<section class="panel portal workspace-form" id="public-source-status"><h2>"Data publik AUREKA · Status sumber"</h2>
        <p class="hint">"Contoh lokal guard publikasi. Landing page produksi seharusnya membaca agregat sumber langsung, bukan snapshot lama. Tidak ada data yang dipublikasikan di sini."</p>
        <label>"Skenario partisi sintetis"<select prop:value=move||scenario.get() on:change=move|ev|scenario.set(if event_target_value(&ev)=="small"{"small"}else{"safe"})><option value="safe">"Kelompok memenuhi ambang"</option><option value="small">"Kelompok kecil"</option></select></label>
        <div class="portal-grid">
            <article class="portal-card"><h3>"INM"</h3><p>"Sumber resmi belum terhubung."</p><a href="#public-preview">"Lihat contoh 13 indikator"</a></article>
            {move||{let small=scenario.get()=="small";let v=public_feed::public_aggregate(&json!({"period":"2026","payload":{"classifications":[{"label":"KTD","count":if small{4}else{8}},{"label":"KNC","count":10}]}}),Domain::Safety);
            view!{<article class="portal-card"><h3>"Keselamatan pasien"</h3><p>{if v.is_some(){"Partisi contoh lolos guard"}else{"Partisi contoh disembunyikan"}}</p><small>"Sumber produksi belum terhubung."</small></article>}}}
            {move||{let small=scenario.get()=="small";let v=public_feed::public_aggregate(&json!({"period":"Posisi 2026-11-30 / tren 2026","payload":{"levels":[{"label":"Rendah","count":10},{"label":"Sedang","count":if small{3}else{7}}]}}),Domain::Risk);
            view!{<article class="portal-card"><h3>"Manajemen risiko"</h3><p>{if v.is_some(){"Partisi contoh lolos guard"}else{"Partisi contoh disembunyikan"}}</p><small>"Sumber produksi belum terhubung."</small></article>}}}
        </div>
        <h3>"Arsip snapshot lama (baca-saja)"</h3><p>"Arsip belum tersedia dan tidak menjadi sumber landing page."</p>
    </section>}
}
