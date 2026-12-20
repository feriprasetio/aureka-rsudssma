//! Read-only workspace structure when operational adapters are unavailable.
//! No fixture rows, credentials, patient identifiers or active mutations.
use aureka_contracts::{Module, navigation::Destination};
use leptos::prelude::*;

struct EmptySpec {
    title: &'static str,
    description: &'static str,
    columns: [&'static str; 4],
    fields: [&'static str; 3],
}

pub fn page_info(destination: &Destination) -> (&'static str, &'static str) {
    let info = spec(destination);
    (info.title, info.description)
}

fn spec(destination: &Destination) -> EmptySpec {
    use Module::*;
    match (destination.module, destination.section.as_str()) {
        (Patients, "directory") => EmptySpec {
            title: "Direktori pasien",
            description: "Registrasi dan penelusuran data pasien",
            columns: ["Nomor rekam medis", "Nama pasien", "Unit", "Status"],
            fields: ["Nomor rekam medis", "Unit pelayanan", "Periode"],
        },
        (Patients, "patterns") => EmptySpec {
            title: "Pola perawatan",
            description: "Analisis pola pelayanan pasien",
            columns: ["Periode", "Jenis pelayanan", "Jumlah", "Status"],
            fields: ["Episode perawatan", "Distribusi pelayanan", "Tren"],
        },
        (Patients, "icd") => EmptySpec {
            title: "Distribusi diagnosis",
            description: "Kelompok diagnosis berdasarkan ICD-10",
            columns: ["Kode ICD-10", "Diagnosis", "Jumlah", "Proporsi"],
            fields: ["Diagnosis", "Episode", "Proporsi"],
        },
        (Patients, "los") => EmptySpec {
            title: "Length of Stay",
            description: "Analisis lama rawat",
            columns: ["Unit", "Episode", "Lama rawat", "Periode"],
            fields: ["Rerata LOS", "Median LOS", "Episode"],
        },
        (Patients, "readmisi") => EmptySpec {
            title: "Readmisi",
            description: "Pemantauan kunjungan kembali",
            columns: ["Episode", "Unit", "Interval", "Status"],
            fields: ["Episode", "Readmisi", "Proporsi"],
        },
        (Patients, "visite") => EmptySpec {
            title: "Visite Dokter",
            description: "Pemantauan pelaksanaan visite",
            columns: ["Tanggal", "Unit", "Pelaksanaan", "Status"],
            fields: ["Visite", "Kepatuhan", "Periode"],
        },
        (Patients, "pemulangan") => EmptySpec {
            title: "Pemulangan",
            description: "Pemantauan proses pemulangan pasien",
            columns: ["Tanggal", "Unit", "Proses", "Status"],
            fields: ["Pemulangan", "Kelengkapan", "Periode"],
        },
        (Patients, "case-mix") => EmptySpec {
            title: "Case Mix",
            description: "Analisis kelompok pelayanan dan klaim",
            columns: ["Kelompok", "Episode", "Tarif", "Status"],
            fields: ["Episode", "Tarif", "Selisih"],
        },
        (Quality, "quality-overview") => EmptySpec {
            title: "Ringkasan mutu",
            description: "Pemantauan capaian indikator",
            columns: ["Indikator", "Target", "Capaian", "Status"],
            fields: ["Indikator", "Capaian", "Pemenuhan"],
        },
        (Quality, "quality-reporting") => EmptySpec {
            title: "Monitoring pelaporan",
            description: "Pemantauan pelaporan indikator",
            columns: ["Unit", "Indikator", "Periode", "Status"],
            fields: ["Periode", "Unit", "Status pelaporan"],
        },
        (Quality, "result-unit") => EmptySpec {
            title: "Capaian per unit",
            description: "Analisis mutu menurut unit",
            columns: ["Unit", "Indikator", "Target", "Capaian"],
            fields: ["Unit", "Capaian", "Pemenuhan"],
        },
        (Quality, "result-category") => EmptySpec {
            title: "Capaian per kategori",
            description: "Analisis menurut kategori indikator",
            columns: ["Kategori", "Indikator", "Target", "Capaian"],
            fields: ["Kategori", "Capaian", "Pemenuhan"],
        },
        (Quality, "spm") => EmptySpec {
            title: "Standar Pelayanan Minimal",
            description: "Pemantauan capaian SPM",
            columns: ["Pelayanan", "Indikator", "Target", "Capaian"],
            fields: ["Pelayanan", "Periode", "Capaian"],
        },
        (Quality, "pic-performance") => EmptySpec {
            title: "Kinerja PIC",
            description: "Pemantauan ketepatan pelaporan",
            columns: ["Unit", "PIC", "Periode", "Status"],
            fields: ["Unit", "Periode", "Status pelaporan"],
        },
        (Quality, "sop") => EmptySpec {
            title: "Standar Prosedur Operasional",
            description: "Pengelolaan dokumen prosedur",
            columns: ["Kode", "Judul dokumen", "Versi", "Status"],
            fields: ["Judul", "Versi", "Tanggal berlaku"],
        },
        (Quality, "profile-indicators") => EmptySpec {
            title: "Profil indikator",
            description: "Definisi dan metode pengukuran indikator",
            columns: ["Kode", "Indikator", "Kategori", "Status"],
            fields: ["Nama indikator", "Kategori", "Unit"],
        },
        (Quality, "quality-reconciliation") => EmptySpec {
            title: "Validasi dan rekonsiliasi",
            description: "Pemeriksaan hasil dan kelengkapan data",
            columns: ["Unit", "Indikator", "Periode", "Status"],
            fields: ["Unit", "Periode", "Status validasi"],
        },
        (Quality, "audit-indicators") => EmptySpec {
            title: "Form Logbook",
            description: "Pencatatan dan pemeriksaan pengukuran",
            columns: ["Tanggal", "Indikator", "Unit", "Status"],
            fields: ["Indikator", "Tanggal", "Unit"],
        },
        (Clinical, "audit-pathway") => EmptySpec {
            title: "Audit Clinical Pathway",
            description: "Penelusuran diagnosis dan episode untuk audit",
            columns: ["Diagnosis", "Episode", "Kepatuhan", "Status"],
            fields: ["Diagnosis", "Periode", "Unit"],
        },
        (Clinical, "pathway-analysis") => EmptySpec {
            title: "Analisis Clinical Pathway",
            description: "Analisis kepatuhan dan variasi pelayanan",
            columns: ["Diagnosis", "Episode", "Kepatuhan", "Variasi"],
            fields: ["Episode", "Kepatuhan", "Variasi"],
        },
        (Clinical, "pathway-manual") => EmptySpec {
            title: "Audit manual Clinical Pathway",
            description: "Pencatatan hasil audit manual",
            columns: ["Diagnosis", "Episode", "Hasil", "Status"],
            fields: ["Diagnosis", "Episode", "Periode"],
        },
        (Clinical, "audit-clinical") => EmptySpec {
            title: "Audit klinis",
            description: "Penilaian proses pelayanan klinis",
            columns: ["Topik", "Periode", "Temuan", "Status"],
            fields: ["Topik", "Periode", "Unit"],
        },
        (Clinical, "audit-death") => EmptySpec {
            title: "Audit kematian",
            description: "Penilaian dan tindak lanjut audit kematian",
            columns: ["Episode", "Periode", "Hasil", "Status"],
            fields: ["Periode", "Unit", "Status"],
        },
        (Clinical, "result-clinical-death") => EmptySpec {
            title: "Hasil capaian audit",
            description: "Analisis hasil audit klinis dan kematian",
            columns: ["Jenis audit", "Periode", "Temuan", "Status"],
            fields: ["Audit", "Temuan", "Tindak lanjut"],
        },
        (Clinical, "realcost") => EmptySpec {
            title: "Audit Realcost",
            description: "Analisis biaya pelayanan aktual",
            columns: ["Episode", "Kelompok", "Biaya", "Selisih"],
            fields: ["Periode", "Kelompok", "Episode"],
        },
        (Safety, "overview") => EmptySpec {
            title: "Ringkasan keselamatan pasien",
            description: "Pemantauan jenis insiden dan tindak lanjut",
            columns: ["Jenis insiden", "Jumlah", "Periode", "Status"],
            fields: ["Laporan insiden", "Investigasi", "Tindak lanjut"],
        },
        (Safety, "incidents") => EmptySpec {
            title: "Register insiden",
            description: "Pencatatan laporan insiden keselamatan pasien",
            columns: ["Kode insiden", "Tanggal", "Jenis insiden", "Status"],
            fields: ["Tanggal", "Jenis insiden", "Unit"],
        },
        (Safety, "investigation") => EmptySpec {
            title: "Investigasi insiden",
            description: "Pemantauan investigasi dan analisis akar masalah",
            columns: [
                "Kode insiden",
                "Jenis investigasi",
                "Penanggung jawab",
                "Status",
            ],
            fields: ["Kode insiden", "Jenis investigasi", "Status"],
        },
        (Safety, "fmea-reactive") => EmptySpec {
            title: "FMEA reaktif",
            description: "Analisis mode kegagalan terkait insiden",
            columns: ["Proses", "Mode kegagalan", "Tindakan", "Status"],
            fields: ["Proses", "Mode kegagalan", "Status"],
        },
        (Safety, "survey") => EmptySpec {
            title: "Form survei tahunan",
            description: "Pengelolaan survei budaya keselamatan",
            columns: ["Periode", "Instrumen", "Unit", "Status"],
            fields: ["Periode", "Instrumen", "Unit"],
        },
        (Safety, "responses") => EmptySpec {
            title: "Register survei tahunan",
            description: "Analisis hasil survei budaya keselamatan",
            columns: ["Periode", "Dimensi", "Hasil", "Status"],
            fields: ["Responden", "Dimensi", "Hasil"],
        },
        (Risk, "overview") => EmptySpec {
            title: "Ringkasan risiko",
            description: "Pemantauan peta risiko dan pengendalian",
            columns: ["Kategori", "Tingkat risiko", "Jumlah", "Status"],
            fields: ["Risiko terdaftar", "Risiko prioritas", "Pengendalian"],
        },
        (Risk, "register") => EmptySpec {
            title: "Daftar risiko",
            description: "Pencatatan risiko menurut unit dan proses",
            columns: ["Kode risiko", "Peristiwa risiko", "Skor", "Status"],
            fields: ["Unit", "Kategori", "Tingkat risiko"],
        },
        (Risk, "fmea") => EmptySpec {
            title: "Analisis FMEA preventif",
            description: "Analisis kegagalan potensial pada proses",
            columns: ["Proses", "Mode kegagalan", "Tindakan", "Status"],
            fields: ["Proses", "Mode kegagalan", "Status"],
        },
        (Risk, "fmea-overview") => EmptySpec {
            title: "Ringkasan FMEA",
            description: "Pemantauan analisis kegagalan potensial",
            columns: ["Proses", "Mode kegagalan", "Tindakan", "Status"],
            fields: ["Proses", "Tindakan", "Evaluasi"],
        },
        (Risk, "mitigation") => EmptySpec {
            title: "Mitigasi dan RTP",
            description: "Pemantauan rencana tindak pengendalian",
            columns: ["Risiko", "Pengendalian", "Penanggung jawab", "Status"],
            fields: ["Risiko", "Target waktu", "Status"],
        },
        (Risk, "connections") => EmptySpec {
            title: "Konektor risiko",
            description: "Pemetaan hubungan antar risiko",
            columns: ["Risiko sumber", "Risiko terkait", "Hubungan", "Status"],
            fields: ["Risiko sumber", "Risiko terkait", "Hubungan"],
        },
        (Risk, "profile") => EmptySpec {
            title: "Profil risiko",
            description: "Analisis posisi risiko dan prioritas",
            columns: ["Risiko", "Kemungkinan", "Dampak", "Tingkat"],
            fields: ["Risiko", "Prioritas", "Pengendalian"],
        },
        (Risk, "evaluation") => EmptySpec {
            title: "Evaluasi pengendalian",
            description: "Penilaian efektivitas pengendalian risiko",
            columns: ["Risiko", "Pengendalian", "Evaluasi", "Status"],
            fields: ["Evaluasi", "Efektivitas", "Tindak lanjut"],
        },
        (Staff, "directory") => EmptySpec {
            title: "Tenaga kerja",
            description: "Pengelolaan direktori tenaga kerja",
            columns: ["Nama", "Unit", "Profesi", "Status"],
            fields: ["Unit", "Profesi", "Status"],
        },
        (Staff, "team") => EmptySpec {
            title: "Tim dan penugasan",
            description: "Pengelolaan tim dan penugasan",
            columns: ["Tim", "Unit", "Penugasan", "Status"],
            fields: ["Tim", "Unit", "Penugasan"],
        },
        (Staff, "oppe-fppe") => EmptySpec {
            title: "OPPE",
            description: "Evaluasi kinerja profesional berkelanjutan",
            columns: ["Tenaga klinis", "Periode", "Penilaian", "Status"],
            fields: ["Periode", "Unit", "Status"],
        },
        (Staff, "fppe") => EmptySpec {
            title: "FPPE",
            description: "Evaluasi kinerja profesional terfokus",
            columns: ["Tenaga klinis", "Periode", "Penilaian", "Status"],
            fields: ["Periode", "Unit", "Status"],
        },
        (Staff, "training") => EmptySpec {
            title: "In-house training",
            description: "Pengelolaan pelatihan internal",
            columns: ["Kegiatan", "Tanggal", "Peserta", "Status"],
            fields: ["Kegiatan", "Tanggal", "Status"],
        },
        (Staff, "student-orientation") => EmptySpec {
            title: "Orientasi mahasiswa",
            description: "Pengelolaan kegiatan orientasi",
            columns: ["Kegiatan", "Periode", "Peserta", "Status"],
            fields: ["Kegiatan", "Periode", "Status"],
        },
        (Analytics, "programs") => EmptySpec {
            title: "Program tahunan",
            description: "Pemantauan program dan rencana kerja",
            columns: ["Program", "Target", "Penanggung jawab", "Status"],
            fields: ["Program", "Periode", "Status"],
        },
        (Analytics, "priorities") => EmptySpec {
            title: "Area prioritas",
            description: "Pemetaan area prioritas peningkatan mutu",
            columns: ["Area", "Prioritas", "Penanggung jawab", "Status"],
            fields: ["Area", "Periode", "Prioritas"],
        },
        (Analytics, "timeline") => EmptySpec {
            title: "Rencana kegiatan dan timeline",
            description: "Pemantauan jadwal kegiatan",
            columns: ["Kegiatan", "Mulai", "Target selesai", "Status"],
            fields: ["Kegiatan", "Periode", "Status"],
        },
        (Analytics, "proposals") => EmptySpec {
            title: "Usulan indikator baru",
            description: "Pengelolaan usulan indikator",
            columns: ["Usulan", "Unit", "Kategori", "Status"],
            fields: ["Usulan", "Unit", "Kategori"],
        },
        (Analytics, "recommendations") => EmptySpec {
            title: "Pemantauan RTL",
            description: "Pemantauan rekomendasi dan tindak lanjut",
            columns: ["Rekomendasi", "Penanggung jawab", "Target", "Status"],
            fields: ["Rekomendasi", "Target", "Status"],
        },
        (Secretariat, "register") => EmptySpec {
            title: "Register kegiatan",
            description: "Pengelolaan agenda dan dokumentasi kegiatan",
            columns: ["Kegiatan", "Tanggal", "Dokumen", "Status"],
            fields: ["Kegiatan", "Tanggal", "Status"],
        },
        (Secretariat, "invitations") => EmptySpec {
            title: "Kirim undangan",
            description: "Pengelolaan undangan kegiatan",
            columns: ["Kegiatan", "Tanggal", "Penerima", "Status"],
            fields: ["Kegiatan", "Tanggal", "Penerima"],
        },
        (Settings, "profile") => EmptySpec {
            title: "Profil pengguna",
            description: "Pengelolaan informasi akun",
            columns: ["Atribut", "Nilai", "Keterangan", "Status"],
            fields: ["Nama", "Unit", "Jabatan"],
        },
        (Settings, "security") => EmptySpec {
            title: "Keamanan",
            description: "Pengelolaan keamanan akun",
            columns: ["Pengaturan", "Keterangan", "Tanggal", "Status"],
            fields: ["Sesi", "Verifikasi", "Keamanan"],
        },
        (Settings, "users") => EmptySpec {
            title: "Role pengguna dan hak akses",
            description: "Pengelolaan pengguna sesuai otorisasi",
            columns: ["Pengguna", "Role", "Unit", "Status"],
            fields: ["Role", "Unit", "Status"],
        },
        (Settings, "units") => EmptySpec {
            title: "Unit dan instalasi",
            description: "Pengelolaan master unit",
            columns: ["Kode", "Unit", "Instalasi", "Status"],
            fields: ["Kode", "Unit", "Instalasi"],
        },
        (Settings, "system") => EmptySpec {
            title: "Konfigurasi sistem",
            description: "Pengelolaan pengaturan sistem",
            columns: ["Pengaturan", "Nilai", "Keterangan", "Status"],
            fields: ["Pengaturan", "Keterangan", "Status"],
        },
        (Settings, "permissions") => EmptySpec {
            title: "Hak akses",
            description: "Pengelolaan izin berbasis role",
            columns: ["Role", "Modul", "Hak akses", "Status"],
            fields: ["Role", "Modul", "Hak akses"],
        },
        (Settings, "mydata") => EmptySpec {
            title: "Data saya",
            description: "Pengelolaan data akun pribadi",
            columns: ["Jenis data", "Keterangan", "Tanggal", "Status"],
            fields: ["Jenis data", "Tanggal", "Status"],
        },
        (Settings, "audit") => EmptySpec {
            title: "Audit log",
            description: "Penelusuran aktivitas terotorisasi",
            columns: ["Waktu", "Aktivitas", "Kategori", "Status"],
            fields: ["Periode", "Aktivitas", "Kategori"],
        },
        (Settings, "legal") => EmptySpec {
            title: "Legal dan asset",
            description: "Pengelolaan dokumen legal dan aset",
            columns: ["Kode", "Dokumen", "Versi", "Status"],
            fields: ["Dokumen", "Versi", "Status"],
        },
        (Home, _) => EmptySpec {
            title: "Dashboard",
            description: "Ringkasan kinerja rumah sakit",
            columns: ["Indikator", "Periode", "Capaian", "Status"],
            fields: ["Indikator", "Periode", "Status"],
        },
        (Patients, _) => EmptySpec {
            title: "Register pasien",
            description: "Penelusuran data pelayanan",
            columns: ["Unit", "Episode", "Periode", "Status"],
            fields: ["Unit", "Periode", "Status"],
        },
        (Quality, _) => EmptySpec {
            title: "Indikator mutu",
            description: "Pengelolaan pengukuran mutu",
            columns: ["Indikator", "Unit", "Periode", "Status"],
            fields: ["Indikator", "Unit", "Periode"],
        },
        (Clinical, _) => EmptySpec {
            title: "Kinerja klinis",
            description: "Pengelolaan audit pelayanan klinis",
            columns: ["Audit", "Periode", "Hasil", "Status"],
            fields: ["Audit", "Periode", "Unit"],
        },
        (Safety, _) => EmptySpec {
            title: "Keselamatan pasien",
            description: "Pengelolaan pelaporan dan investigasi",
            columns: ["Jenis insiden", "Periode", "Unit", "Status"],
            fields: ["Jenis insiden", "Periode", "Unit"],
        },
        (Risk, _) => EmptySpec {
            title: "Manajemen risiko",
            description: "Pengelolaan risiko rumah sakit",
            columns: ["Risiko", "Unit", "Tingkat", "Status"],
            fields: ["Unit", "Kategori", "Tingkat"],
        },
        (Staff, _) => EmptySpec {
            title: "Tenaga kerja",
            description: "Pengelolaan tenaga kerja rumah sakit",
            columns: ["Nama", "Unit", "Profesi", "Status"],
            fields: ["Unit", "Profesi", "Status"],
        },
        (Insights, _) => EmptySpec {
            title: "Analitik rumah sakit",
            description: "Analisis kinerja dan penyusunan laporan",
            columns: ["Sumber", "Periode", "Hasil", "Status"],
            fields: ["Mutu", "Keselamatan", "Risiko"],
        },
        (Analytics, _) => EmptySpec {
            title: "Program dan RTL",
            description: "Pengelolaan program dan tindak lanjut",
            columns: ["Program", "Target", "Penanggung jawab", "Status"],
            fields: ["Program", "Periode", "Status"],
        },
        (Secretariat, _) => EmptySpec {
            title: "Sekretariat",
            description: "Pengelolaan kegiatan dan dokumentasi",
            columns: ["Kegiatan", "Tanggal", "Dokumen", "Status"],
            fields: ["Kegiatan", "Tanggal", "Status"],
        },
        (Settings, _) => EmptySpec {
            title: "Pengaturan",
            description: "Pengelolaan preferensi dan akun",
            columns: ["Pengaturan", "Nilai", "Keterangan", "Status"],
            fields: ["Pengaturan", "Keterangan", "Status"],
        },
        (Nara, _) => EmptySpec {
            title: "NARA AI",
            description: "Asisten pengetahuan rumah sakit",
            columns: ["Judul", "Tanggal", "Jenis", "Status"],
            fields: ["Percakapan", "Dokumen", "Riwayat"],
        },
    }
}

/// The hosted register retains the section-specific schema even without a data adapter.
/// Never mount demonstration records, editing controls or fake counts in this branch.
#[component]
pub fn RegisterTable(destination: Destination) -> impl IntoView {
    let config = spec(&destination);
    view! {
        <section id="workspace-data-unavailable" class="register-table" aria-label=config.title>
            <div class="table-scroll staff-table" role="region" tabindex="0" aria-label=config.title>
                <table class="portal-table">
                    <caption>{config.title}</caption>
                    <thead><tr>{config.columns.into_iter().map(|name|view!{<th scope="col">{name}</th>}).collect_view()}</tr></thead>
                    <tbody><tr><td colspan="4" class="table-message">
                        <p role="status">"Sumber data belum terhubung. Jumlah catatan belum diketahui."</p>
                    </td></tr></tbody>
                </table>
            </div>
        </section>
    }
}

#[component]
pub fn EmptyWorkspace(destination: Destination) -> impl IntoView {
    let config = spec(&destination);
    let pattern = crate::adaptive_layout::workspace_pattern(&destination);
    let repeated = crate::workspace_navigation::navigation_owner_label(&destination)
        .eq_ignore_ascii_case(config.title);
    let nara = destination.module == Module::Nara;
    let analytical = matches!(pattern, "analytical" | "command-center");
    let workflow = pattern == "workflow";
    let document = pattern == "document-evidence";
    view! {
        <section id="workspace-data-unavailable" class="empty-workspace" data-empty-pattern=pattern aria-labelledby="empty-workspace-title">
            <header class="empty-workspace-head">
                <div>
                    <h2 id="empty-workspace-title">{if repeated { "Ketersediaan layanan" } else { config.title }}</h2>
                    <p>{config.description}</p>
                </div>
                <span class="empty-state-label" role="status">"Sumber data belum terhubung"</span>
            </header>
            {analytical.then(|| view! {
                <p class="empty-summary">"Ringkasan dan tren belum tersedia karena sumber data belum terhubung."</p>
            })}
            {workflow.then(|| view! {
                <ol class="empty-flow" aria-label="Alur pengelolaan">
                    <li><strong>"1"</strong><span>"Pencatatan"</span></li>
                    <li><strong>"2"</strong><span>"Pemeriksaan"</span></li>
                    <li><strong>"3"</strong><span>"Tindak lanjut"</span></li>
                </ol>
            })}
            {if nara { view! {
                <div class="empty-conversation">
                    <aside><h3>"Riwayat percakapan"</h3><p>"Belum tersedia"</p></aside>
                    <div><h3>"Ruang percakapan"</h3><p>"Layanan percakapan belum terhubung."</p>
                        <label>"Pertanyaan"<textarea rows="2" disabled placeholder="Layanan belum aktif"/></label>
                        <button type="button" disabled>"Kirim"</button>
                    </div>
                </div>
            }.into_any() } else { view! {
                <div class="empty-workspace-body">
                    <section class="empty-register" aria-label="Daftar data">
                        <header><h3>{if document { "Daftar dokumen" } else { "Daftar data" }}</h3><button type="button" disabled aria-describedby="empty-data-reason">"Tambah"</button></header>
                        <details><summary>"Lihat pilihan filter yang belum aktif"</summary><div class="empty-filters">
                            {config.fields.into_iter().map(|field| view! {
                                <label>{field}<input disabled placeholder="Belum tersedia"/></label>
                            }).collect_view()}
                        </div></details>
                        <div class="table-scroll" tabindex="0" role="region" aria-label="Kolom daftar data">
                            <table class="portal-table empty-register-table">
                                <thead><tr>{config.columns.into_iter().map(|column| view! { <th scope="col">{column}</th> }).collect_view()}</tr></thead>
                                <tbody><tr><td colspan="4"><div class="empty-table-message"><strong>"Daftar belum dapat dimuat"</strong><p>"Jumlah data belum diketahui. Hubungi pengelola untuk memeriksa koneksi sumber data."</p></div></td></tr></tbody>
                            </table>
                        </div>
                    </section>
                    {(!analytical).then(|| view! {
                        <aside class="empty-detail-panel" aria-label="Rincian">
                            <h3>{if document { "Rincian dokumen" } else { "Rincian data" }}</h3>
                            <p>"Pilih data setelah layanan terhubung."</p>
                            <dl>{config.columns.into_iter().map(|column| view! { <div><dt>{column}</dt><dd>"—"</dd></div> }).collect_view()}</dl>
                        </aside>
                    })}
                </div>
            }.into_any() }}
            <p id="empty-data-reason" class="hint empty-data-footnote">"— berarti belum tersedia, bukan nol. Pencatatan dan perubahan data belum aktif."</p>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_registered_section_has_structure() {
        for module in [
            Module::Patients,
            Module::Quality,
            Module::Clinical,
            Module::Safety,
            Module::Risk,
            Module::Staff,
            Module::Analytics,
            Module::Secretariat,
            Module::Settings,
            Module::Nara,
            Module::Insights,
            Module::Home,
        ] {
            for link in crate::workspace_navigation::preview_sections(module) {
                let destination = aureka_contracts::navigation::resolve_workspace_hash(link.href);
                let config = spec(&destination);
                assert!(!config.title.is_empty());
                assert!(config.columns.iter().all(|column| !column.is_empty()));
            }
        }
    }
}
