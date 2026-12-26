//! Read-only reference settings migrated from the pinned legacy governance schema.
//! Defaults are not current grants. No authentication, account changes or server writes.
use aureka_contracts::access::{PermissionFlags, WorkspaceContext};
use aureka_contracts::{Module, Role};
use leptos::prelude::*;
use serde_json::Value;
use std::collections::BTreeMap;

const ROLES: [(&str, &str, Role); 8] = [
    ("DIREKTUR", "Direktur", Role::Direktur),
    ("PMKP", "Komite PMKP", Role::Pmkp),
    ("ADMIN", "Super Admin", Role::Admin),
    ("MANAGEMENT", "Manajemen", Role::Management),
    ("KABID", "Kepala Bidang", Role::Kabid),
    ("DEWAN_PENGAWAS", "Dewan Pengawas", Role::DewanPengawas),
    ("PIC", "PIC Unit", Role::Pic),
    ("VALIDATOR", "Validator", Role::Validator),
];
const PERMS: [(&str, &str, bool); 15] = [
    (
        "patient.read.identifiable",
        "Melihat identitas pasien dan profil longitudinal",
        true,
    ),
    (
        "patient.read.clinical_detail",
        "Melihat rincian klinis/episode",
        true,
    ),
    (
        "patient.read.quality_profile",
        "Melihat ringkasan mutu pasien",
        false,
    ),
    ("incident.read", "Melihat register insiden", false),
    (
        "incident.read.investigation_detail",
        "Melihat rincian investigasi/RCA",
        true,
    ),
    (
        "survey.read.aggregate",
        "Melihat hasil survei agregat",
        false,
    ),
    (
        "survey.read.named_response",
        "Melihat respons & identitas responden survei",
        true,
    ),
    ("hr.read.directory", "Melihat direktori SDM", false),
    ("hr.read.performance", "Melihat OPPE/FPPE", true),
    ("risk.read", "Melihat risiko", false),
    ("risk.write", "Mengelola risiko", false),
    ("risk.assign", "Menugaskan pengendalian risiko", false),
    ("risk.evaluate", "Mengevaluasi efektivitas kontrol", false),
    ("audit_log.read", "Melihat audit log", true),
    (
        "data.export.sensitive",
        "Mengekspor data pasien/insiden/survei bernama/OPPE",
        true,
    ),
];
// Historical defaults filtered to the effective catalog after E-Regulasi retirement; never actual permissions.
const DEFAULT_GRANTS: [[bool; 15]; 8] = [
    [
        true, true, true, true, true, true, true, true, true, true, true, true, true, true, true,
    ],
    [
        true, true, true, true, true, true, false, true, false, true, true, true, true, true, false,
    ],
    [
        false, false, true, true, false, true, false, true, false, true, true, true, false, true,
        false,
    ],
    [
        false, false, true, true, false, true, false, true, false, true, true, true, false, false,
        false,
    ],
    [
        false, false, true, true, false, true, false, true, false, true, true, true, false, false,
        false,
    ],
    [
        false, false, false, false, false, true, false, false, false, true, false, false, false,
        false, false,
    ],
    [
        true, true, true, true, false, false, false, true, false, true, true, false, false, false,
        false,
    ],
    [
        true, true, true, false, false, false, false, false, false, true, false, false, false,
        false, false,
    ],
];
const SETTINGS: [(&str, &str, &str); 7] = [
    ("hospital_name", "Nama rumah sakit", "Contoh rumah sakit"),
    ("active_program_year", "Tahun program aktif", "2026"),
    ("logbook_deadline_day", "Batas input logbook", "10"),
    ("shared_account_allowed", "Akun bersama diizinkan", "true"),
    ("tte_provider", "Penyedia TTE tersertifikasi", ""),
    ("director_acting_name", "Pejabat Plt. Direktur", ""),
    (
        "sensitive_access_requires_purpose",
        "Wajib isi tujuan akses sensitif",
        "true",
    ),
];
// Missing, malformed and duplicate cells must remain unknown, not false.
fn cell_states(rows: &[Value]) -> BTreeMap<(String, String), Option<bool>> {
    let mut result = BTreeMap::new();
    for row in rows {
        let (Some(role), Some(permission)) =
            (row["role_code"].as_str(), row["permission"].as_str())
        else {
            continue;
        };
        let key = (role.to_owned(), permission.to_owned());
        let state = if result.contains_key(&key) {
            None
        } else {
            row["granted"].as_bool()
        };
        result.insert(key, state);
    }
    result
}
#[component]
fn PermissionReference() -> impl IntoView {
    let search = RwSignal::new(String::new());
    let sensitive = RwSignal::new(false);
    let mode = RwSignal::new("unknown".to_owned());
    let selected_role = RwSignal::new("all".to_owned());
    view! {
        <section class="panel portal workspace-form" id="permission-reference">
            <h2>"Matriks hak akses"</h2>
            <p class="hint">"Hak akses aktual belum tersedia. Matriks berikut merupakan referensi, bukan izin akun."</p>
            <div class="portal-grid">
                <label>"Cari izin"<input type="search" prop:value=move||search.get() on:input=move|ev|search.set(event_target_value(&ev))/></label>
                <label>"Tampilkan"<select prop:value=move||mode.get() on:change=move|ev|mode.set(event_target_value(&ev))><option value="unknown">"Status aktual (belum tersedia)"</option><option value="defaults">"Referensi default lama"</option></select></label>
                <label>"Peran"<select prop:value=move||selected_role.get() on:change=move|ev|selected_role.set(event_target_value(&ev))><option value="all">"Semua peran"</option>{ROLES.into_iter().map(|(code,label,_)|view!{<option value=code>{label}</option>}).collect_view()}</select></label>
                <label class="form-check"><input type="checkbox" prop:checked=move||sensitive.get() on:change=move|ev|sensitive.set(event_target_checked(&ev))/>"Hanya izin sensitif"</label>
            </div>
            <p>"— = belum diketahui; Ya/Tidak = referensi default bila mode referensi dipilih."</p>
            <div class="table-scroll"><table class="portal-table"><thead><tr><th scope="col">"Hak akses"</th>
            {move||ROLES.into_iter().filter(|(code,_,_)|selected_role.get()=="all"||selected_role.get()==*code).map(|(_,label,_)|view!{<th scope="col">{label}</th>}).collect_view()}</tr></thead><tbody>
            {move||{
                let query=search.get().trim().to_lowercase();
                let defaults=mode.get()=="defaults";
                let role=selected_role.get();
                let unknown=cell_states(&[]);
                PERMS.into_iter().enumerate().filter(|(_, (code,label,s))|(!sensitive.get()||*s)&&format!("{code} {label}").to_lowercase().contains(&query)).map(|(i,(code,label,s))|{
                    let visible=ROLES.into_iter().enumerate().filter(|(_, (r,_,_))|role=="all"||role==*r).map(|(j,(r,_,_))|{
                        let value=if defaults{Some(DEFAULT_GRANTS[j][i])}else{unknown.get(&(r.to_owned(),code.to_owned())).copied().flatten()};
                        view!{<td>{match value{Some(true)=>"Ya",Some(false)=>"Tidak",None=>"—"}}</td>}
                    }).collect_view();
                    view!{<tr><th scope="row">{label}<small>{format!(" · {code}{}",if s{" · Sensitif"}else{""})}</small></th>{visible}</tr>}
                }).collect_view()
            }}</tbody></table></div>
        </section>
    }
}
#[component]
fn NavigationReference() -> impl IntoView {
    let role = RwSignal::new("ADMIN".to_owned());
    let ready = RwSignal::new(false);
    let rotate = RwSignal::new(false);
    view! {
        <section class="panel portal workspace-form">
            <h2>"Referensi navigasi berdasarkan peran"</h2><p class="hint">"Pilihan peran tidak mengubah izin akun."</p>
            <div class="portal-grid">
                <label>"Peran contoh"<select prop:value=move||role.get() on:change=move|ev|role.set(event_target_value(&ev))>{ROLES.into_iter().map(|(code,label,_)|view!{<option value=code>{label}</option>}).collect_view()}</select></label>
                <label class="form-check"><input type="checkbox" prop:checked=move||ready.get() on:change=move|ev|ready.set(event_target_checked(&ev))/>"Lihat menu berdasarkan peran"</label>
                <label class="form-check"><input type="checkbox" prop:checked=move||rotate.get() on:change=move|ev|rotate.set(event_target_checked(&ev))/>"Wajib ganti kata sandi"</label>
            </div>
            <table class="portal-table"><thead><tr><th>"Bagian Pengaturan"</th><th>"Navigasi contoh"</th></tr></thead><tbody>
            {move||{
                let r=ROLES.into_iter().find(|(code,_,_)|*code==role.get()).map(|(_,_,r)|r).unwrap_or(Role::Pic);
                let ctx=WorkspaceContext{role:r,room_id:None,active:ready.get(),permissions_ready:ready.get(),password_change_required:rotate.get(),flags:PermissionFlags::default()};
                ["profile","security","users","units","system","permissions","mydata","audit","legal","appearance"].into_iter().map(|section|view!{<tr><th scope="row">{section}</th><td>{if ctx.can_open(Module::Settings,section){"Menu referensi"}else{"Tidak tersedia"}}</td></tr>}).collect_view()
            }}</tbody></table>
        </section>
    }
}
#[component]
fn SystemReference() -> impl IntoView {
    view! {<section class="panel portal"><h2>"Konfigurasi sistem"</h2><p class="hint">"Nilai referensi. Pengaturan akun aktual belum tersedia."</p>
    <div class="table-scroll"><table class="portal-table"><thead><tr><th>"Konfigurasi"</th><th>"Nilai referensi"</th><th>"Nilai aktif"</th></tr></thead><tbody>
    {SETTINGS.into_iter().map(|(key,label,value)|view!{<tr><th scope="row">{label}<small>{format!(" · {key}")}</small></th><td>{if value.is_empty(){"—"}else{value}}</td><td>"Belum tersedia"</td></tr>}).collect_view()}
    </tbody></table></div></section>}
}
#[component]
pub fn AccountWorkspace(
    section: String,
    #[prop(default = false)] production: bool,
    #[prop(default = String::new())] user_display_name: String,
    #[prop(default = String::new())] user_email: String,
    #[prop(default = String::new())] user_role: String,
    #[prop(default = String::new())] unit_label: String,
) -> impl IntoView {
    if production {
        let display_name = if user_display_name.trim().is_empty() {
            "Superadmin".to_string()
        } else {
            user_display_name
        };
        let role_text = if user_role.trim().is_empty() {
            "Pengguna".to_string()
        } else {
            user_role
        };
        let unit_text = if unit_label.trim().is_empty() {
            "Semua Unit".to_string()
        } else {
            unit_label
        };
        return view! {
            <section class="card aureka-empty-module" id="account-profile">
                <div class="aureka-empty-module-head">
                    <h2>"Akun Saya"</h2>
                    <span class="chip info">{role_text.clone()}</span>
                </div>
                <p>"Informasi akun aktif RSUD Sultan Syarif Mohamad Alkadrie."</p>
                <div class="portal-grid" style="width:100%;margin-top:8px">
                    <div class="portal-card">
                        <strong>"Nama Tampilan"</strong>
                        <p>{display_name}</p>
                    </div>
                    <div class="portal-card">
                        <strong>"Email Akun"</strong>
                        <p>{if user_email.is_empty() { "—".to_string() } else { user_email }}</p>
                    </div>
                    <div class="portal-card">
                        <strong>"Peran & Cakupan Unit"</strong>
                        <p>{format!("{role_text} · {unit_text}")}</p>
                    </div>
                </div>
            </section>
        }
        .into_any();
    }
    let permissions = matches!(section.as_str(), "permissions" | "users");
    let system = section == "system";
    let label = match section.as_str() {
        "profile" => "Profil akun",
        "security" => "Keamanan dan kata sandi",
        "users" => "Manajemen pengguna",
        "units" => "Unit kerja",
        "mydata" => "Data saya",
        "audit" => "Audit akses",
        "legal" => "Legal dan Asset",
        _ => "Administrasi akun",
    };
    view! {
        {permissions.then(||view!{<PermissionReference/><NavigationReference/>})}
        {system.then(||view!{<SystemReference/>})}
        {(section != "permissions" && !system).then(||view!{
            <section class="panel portal" id="account-workspace">
            <h2>{label}</h2><p class="hint">"Data akun belum tersedia."</p>
            <div class="portal-grid"><article class="portal-card"><h3>"Status akun"</h3><p>"Belum terverifikasi"</p></article><article class="portal-card"><h3>"Peran dan unit"</h3><p>"Belum tersedia"</p></article><article class="portal-card"><h3>"Perubahan akun"</h3><p>"Tindakan belum tersedia"</p></article></div>
            <a class="workspace-shortcut" href="#staging-session">"Buka sesi pengembangan (loopback saja)"</a>
            </section>
        })}
    }.into_any()
}
