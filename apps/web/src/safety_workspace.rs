//! Independent Neon-backed Patient Safety Culture survey and local safety workflows.
use gloo_net::http::Request;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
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
#[derive(Clone, Debug)]
struct NeonIncidentOption {
    incident_code: String,
    incident_date: String,
    unit_name: String,
    incident_type: String,
    summary: String,
}

impl NeonIncidentOption {
    fn from_value(v: &Value) -> Self {
        let s = |k: &str| {
            v.get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        Self {
            incident_code: s("incident_code"),
            incident_date: s("incident_date"),
            unit_name: s("unit_name"),
            incident_type: s("incident_type"),
            summary: s("summary"),
        }
    }

    fn label(&self) -> String {
        let date = if self.incident_date.is_empty() {
            "—"
        } else {
            self.incident_date.as_str()
        };
        let kind = if self.incident_type.is_empty() {
            "IKP"
        } else {
            self.incident_type.as_str()
        };
        format!(
            "{} · {} · {} [{}] — {}",
            self.incident_code, date, self.unit_name, kind, self.summary
        )
    }
}

fn incident_api_origin() -> &'static str {
    match option_env!("AUREKA_API_ORIGIN") {
        Some(v) if !v.is_empty() => v,
        _ => "https://aureka-github-auth.feri-prasetio.workers.dev",
    }
}

fn incident_session_token() -> Option<String> {
    web_sys::window()
        .and_then(|w| w.session_storage().ok().flatten())
        .and_then(|s| s.get_item("aureka-session-token").ok().flatten())
        .filter(|t| !t.trim().is_empty())
}

#[component]
fn Investigation(
    #[prop(default = String::new())] api_origin: String,
    #[prop(default = String::new())] auth_token: String,
    #[prop(default = None)] refresh_tick: Option<ReadSignal<u64>>,
) -> impl IntoView {
    use crate::connected_api::{api_post, num_field, str_field, str_raw};

    let values: [RwSignal<String>; 29] = std::array::from_fn(|_| RwSignal::new(String::new()));
    let incidents = RwSignal::new(Vec::<Value>::new());
    let saved_invs = RwSignal::new(Vec::<Value>::new());
    let fmea_rows = RwSignal::new(Vec::<Value>::new());
    let loading = RwSignal::new(true);
    let load_error = RwSignal::new(Option::<String>::None);
    let incident = RwSignal::new(String::new());
    let status_val = RwSignal::new("active".to_string());
    let fmea_mode = RwSignal::new(String::new());
    let fmea_plan = RwSignal::new(String::new());
    let saving = RwSignal::new(false);
    let message = RwSignal::new(String::new());
    let reload_tick = RwSignal::new(0u64);

    let eff_origin = if api_origin.is_empty() {
        incident_api_origin().to_string()
    } else {
        api_origin
    };
    let origin_sv = StoredValue::new(eff_origin);
    let token_sv = StoredValue::new(auth_token);

    let hydrate_fields = move |inc_code: &str, invs: &[Value]| {
        for v in values {
            v.set(String::new());
        }
        if let Some(found) = invs
            .iter()
            .find(|x| x["incident_code"].as_str() == Some(inc_code))
        {
            status_val.set(found["status"].as_str().unwrap_or("active").to_string());
            let fd = &found["form_data"];
            for (idx, (code, _, _)) in FIELDS.iter().enumerate() {
                if let Some(val) = fd.get(*code).and_then(Value::as_str) {
                    values[idx].set(val.to_string());
                }
            }
        }
    };

    Effect::new(move |_| {
        let _tick = reload_tick.get();
        if let Some(rt) = refresh_tick {
            let _ = rt.get();
        }
        let tok_prop = token_sv.get_value();
        let token = if !tok_prop.is_empty() {
            Some(tok_prop)
        } else {
            incident_session_token()
        };
        let Some(token) = token else {
            loading.set(false);
            load_error.set(Some(
                "Sesi login aktif diperlukan untuk memuat daftar IKP & investigasi RCA.".into(),
            ));
            return;
        };
        let origin = origin_sv.get_value();
        loading.set(true);
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/safety/investigations/list",
                json!({}),
            )
            .await
            {
                Ok(raw) => {
                    let inc_list = raw["incidents"].as_array().cloned().unwrap_or_default();
                    let inv_list = raw["investigations"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    let fm_list = raw["fmea"].as_array().cloned().unwrap_or_default();
                    let cur = incident.get_untracked();
                    let pick = if !cur.is_empty() {
                        cur
                    } else {
                        inc_list
                            .first()
                            .map(|x| str_raw(x, "incident_code"))
                            .unwrap_or_default()
                    };
                    if !pick.is_empty() {
                        incident.set(pick.clone());
                        hydrate_fields(&pick, &inv_list);
                    }
                    incidents.set(inc_list);
                    saved_invs.set(inv_list);
                    fmea_rows.set(fm_list);
                    load_error.set(None);
                }
                Err(e) => {
                    load_error.set(Some(e));
                }
            }
            loading.set(false);
        });
    });

    let save_to_neon = move |_| {
        let inc_code = incident.get_untracked();
        if inc_code.trim().is_empty() {
            message.set("Pilih laporan insiden IKP terlebih dahulu.".to_string());
            return;
        }
        let tok_prop = token_sv.get_value();
        let Some(token) = (if !tok_prop.is_empty() {
            Some(tok_prop)
        } else {
            incident_session_token()
        }) else {
            message.set("Sesi login diperlukan untuk menyimpan investigasi.".to_string());
            return;
        };
        let origin = origin_sv.get_value();
        let mut form_obj = Map::new();
        for (i, (code, _, _)) in FIELDS.iter().enumerate() {
            let v = values[i].get_untracked();
            if !v.trim().is_empty() {
                form_obj.insert((*code).to_string(), Value::String(v));
            }
        }
        let st = status_val.get_untracked();
        let fm = fmea_mode.get_untracked();
        let fp = fmea_plan.get_untracked();
        saving.set(true);
        message.set(String::new());
        spawn_local(async move {
            match api_post(
                &origin,
                &token,
                "/api/v1/safety/investigations/save",
                json!({
                    "incident_code": inc_code,
                    "status": st,
                    "form_data": Value::Object(form_obj),
                    "failure_mode": fm,
                    "action_plan": fp
                }),
            )
            .await
            {
                Ok(resp) => {
                    saving.set(false);
                    fmea_mode.set(String::new());
                    fmea_plan.set(String::new());
                    message.set(
                        resp["message"]
                            .as_str()
                            .unwrap_or("Investigasi RCA berhasil disimpan permanen ke Neon.")
                            .to_string(),
                    );
                    reload_tick.update(|t| *t += 1);
                }
                Err(e) => {
                    saving.set(false);
                    message.set(e);
                }
            }
        });
    };

    view! {
        <div class="qlw-root">
            <section class="panel portal workspace-form" id="investigation-workspace">
                <h2>"Investigasi IKP · Telaah Akar Masalah (RCA · Live Neon)"</h2>
                <p class="hint">
                    {move || {
                        if loading.get() {
                            "Memuat daftar insiden IKP & investigasi tersimpan dari Neon…".to_string()
                        } else if let Some(err) = load_error.get() {
                            err
                        } else {
                            format!(
                                "{} laporan IKP · {} investigasi RCA tersimpan di Neon.",
                                incidents.get().len(),
                                saved_invs.get().len()
                            )
                        }
                    }}
                </p>
                <div class="aureka-form-grid" style="margin-bottom:12px">
                    <label class="aureka-field">
                        <span>"Pilih insiden IKP"</span>
                        <select
                            prop:value=move || incident.get()
                            on:change=move |ev| {
                                let chosen = event_target_value(&ev);
                                incident.set(chosen.clone());
                                hydrate_fields(&chosen, &saved_invs.get_untracked());
                                message.set(String::new());
                            }
                        >
                            <option value="">"Pilih laporan IKP…"</option>
                            {move || {
                                incidents
                                    .get()
                                    .into_iter()
                                    .map(|item| {
                                        let code = str_raw(&item, "incident_code");
                                        let label = format!(
                                            "{} · {} · {} [{}] — {}",
                                            str_field(&item, "incident_code"),
                                            str_field(&item, "incident_date"),
                                            str_field(&item, "unit_name"),
                                            str_field(&item, "incident_type"),
                                            str_field(&item, "summary")
                                        );
                                        view! { <option value=code>{label}</option> }
                                    })
                                    .collect_view()
                            }}
                        </select>
                    </label>
                    <label class="aureka-field">
                        <span>"Status Investigasi RCA"</span>
                        <select prop:value=move || status_val.get() on:change=move |ev| status_val.set(event_target_value(&ev))>
                            <option value="draft">"Draf"</option>
                            <option value="active">"Aktif / Berjalan"</option>
                            <option value="action_planned">"Rencana Aksi Disusun"</option>
                            <option value="closed">"Selesai / Ditutup"</option>
                        </select>
                    </label>
                </div>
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
                <div class="aureka-form-grid" style="margin-top:12px">
                    <label class="aureka-field">
                        <span>"Tambahkan FMEA Reaktif (Opsional — Modus Kegagalan)"</span>
                        <input type="text" placeholder="Contoh: Kegagalan verifikasi gelang identitas..." prop:value=move || fmea_mode.get() on:input=move |ev| fmea_mode.set(event_target_value(&ev)) />
                    </label>
                    <label class="aureka-field">
                        <span>"Rencana Aksi FMEA Reaktif"</span>
                        <input type="text" placeholder="Tindakan korektif sistem..." prop:value=move || fmea_plan.get() on:input=move |ev| fmea_plan.set(event_target_value(&ev)) />
                    </label>
                </div>
                <p role="status">{move||format!("{}/{} bidang terisi · {}",values.iter().filter(|v|!v.get().trim().is_empty()).count(),FIELDS.len(),message.get())}</p>
                <div class="actions">
                    <button type="button" class="btn primary" disabled=move || saving.get() on:click=save_to_neon>
                        {move || if saving.get() { "Menyimpan ke Neon…" } else { "Simpan Investigasi RCA ke Neon" }}
                    </button>
                    <button type="button" class="secondary" on:click=move|_|{for v in values{v.set(String::new());}message.set(String::new());}>"Reset"</button>
                </div>
            </section>

            <section class="card" style="padding:16px">
                <h3 style="margin:0 0 10px;font-size:15px">"Sub-Panel FMEA Reaktif Tertaut Insiden IKP"</h3>
                {move || {
                    let list = fmea_rows.get();
                    if list.is_empty() {
                        view! { <div class="empty-state"><p>"Belum ada entri FMEA reaktif tertaut IKP. Isi bidang FMEA Reaktif di atas saat menyimpan RCA."</p></div> }.into_any()
                    } else {
                        view! {
                            <div class="qlw-table-wrap">
                                <table class="qlw-table">
                                    <thead><tr><th>"Kode FMEA"</th><th>"Kode IKP"</th><th>"Unit"</th><th>"Modus Kegagalan"</th><th>"RPN"</th><th>"Prioritas"</th><th>"Status"</th></tr></thead>
                                    <tbody>
                                        {list.into_iter().map(|r| view! {
                                            <tr>
                                                <td class="qlw-num">{str_field(&r, "fmea_code")}</td>
                                                <td class="qlw-num">{str_field(&r, "incident_code")}</td>
                                                <td>{str_field(&r, "unit_name")}</td>
                                                <td><strong>{str_field(&r, "failure_mode")}</strong></td>
                                                <td class="qlw-num">{num_field(&r, "rpn")}</td>
                                                <td><span class="qlw-badge is-warn">{str_field(&r, "priority")}</span></td>
                                                <td><span class="qlw-badge is-ok">{str_field(&r, "status")}</span></td>
                                            </tr>
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }
                }}
            </section>
        </div>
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
pub fn FmeaWorkspace(reactive: bool, #[prop(default = false)] production: bool) -> impl IntoView {
    let live_incidents = RwSignal::new(Vec::<NeonIncidentOption>::new());
    if reactive && production {
        Effect::new(move |_| {
            let Some(token) = incident_session_token() else {
                return;
            };
            spawn_local(async move {
                let url = format!("{}/api/safety/incidents/list", incident_api_origin());
                if let Ok(resp) = Request::get(&url)
                    .header("Authorization", &format!("Bearer {token}"))
                    .send()
                    .await
                    && resp.ok()
                    && let Ok(raw) = resp.json::<Value>().await
                    && raw["status"].as_u64() == Some(200)
                {
                    let list: Vec<NeonIncidentOption> = raw["incidents"]
                        .as_array()
                        .map(|arr| arr.iter().map(NeonIncidentOption::from_value).collect())
                        .unwrap_or_default();
                    live_incidents.set(list);
                }
            });
        });
    }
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
            <p class="hint">{if production { "Lengkapi analisis FMEA untuk tindak lanjut peningkatan keselamatan pasien." } else { "Data contoh. Penilaian belum disahkan." }}</p>
            <div class="portal-grid">
                {move||{let rs=rows.get();view!{<article class="portal-card"><h3>{if production { "Total analisis" } else { "Total analisis contoh" }}</h3><strong class="portal-value">{rs.len()}</strong></article><article class="portal-card"><h3>"Belum ditutup"</h3><strong class="portal-value">{rs.iter().filter(|r|r.status!="Closed").count()}</strong></article>}}}
            </div>
            {reactive.then(|| {
                if production {
                    view! {
                        <label>"Pilih insiden IKP"
                            <select prop:value=move||selected.get() on:change=move|ev|selected.set(event_target_value(&ev))>
                                <option value="">"Pilih laporan IKP…"</option>
                                {move || live_incidents.get().into_iter().filter(|it| !rows.get().iter().any(|r| r.source == it.incident_code)).map(|it| {
                                    let code = it.incident_code.clone();
                                    let label = it.label();
                                    view! { <option value=code>{label}</option> }
                                }).collect_view()}
                            </select>
                        </label>
                    }.into_any()
                } else {
                    view! {
                        <label>"Insiden sumber contoh"
                            <select prop:value=move||selected.get() on:change=move|ev|selected.set(event_target_value(&ev))>
                                <option value="">"Pilih insiden"</option>
                                {move||["SYN-IKP-01","SYN-IKP-02","SYN-IKP-03"].into_iter().filter(|id|!rows.get().iter().any(|r|r.source==*id)).map(|id|view!{<option value=id>{id}</option>}).collect_view()}
                            </select>
                        </label>
                    }.into_any()
                }
            })}
            <div class="portal-grid">
                {[( "Proses",process),("Mode kegagalan",failure),("Dampak",effect),("Penyebab",cause),("Kontrol yang ada",control),("Rencana tindakan",action),(if production { "Penanggung jawab" } else { "Penanggung jawab contoh" },owner)].into_iter().map(|(label,v)|view!{<label>{label}<input maxlength="200" prop:value=move||v.get() on:input=move|ev|v.set(event_target_value(&ev))/></label>}).collect_view()}
                <label>"Tenggat"<input type="date" prop:value=move||due.get() on:input=move|ev|due.set(event_target_value(&ev))/></label>
                <Factor label="Severity (1–5)" value=severity/><Factor label="Occurrence (1–5)" value=occurrence/><Factor label="Detection (1–5)" value=detection/>
            </div>
            <article class="portal-card"><h3>"RPN"</h3><strong class="portal-value">{rpn}</strong><p>"Severity × Occurrence × Detection. Kategori prioritas resmi menunggu aturan server."</p></article>
            <button type="button" on:click=move|_|{
                let source=selected.get_untracked();let p=process.get_untracked();let f=failure.get_untracked();
                if p.trim().is_empty()||f.trim().is_empty()||(reactive&&source.is_empty()){message.set("Lengkapi proses, mode kegagalan dan insiden sumber bila reaktif.".into());return;}
                if rows.get_untracked().len()>=100||reactive&&rows.get_untracked().iter().any(|r|r.source==source){message.set("Batas contoh atau insiden sudah tertaut.".into());return;}
                let score=severity.get_untracked()*occurrence.get_untracked()*detection.get_untracked();
                rows.update(|rs|rs.push(FmeaRow{source,process:p,failure:f,rpn:score,status:"Open"}));
                selected.set(String::new());for v in [process,failure,effect,cause,control,action,owner,due]{v.set(String::new());}message.set("Analisis contoh ditambahkan hanya untuk sesi ini.".into());
            }>{if production { "Tambah analisis" } else { "Tambah analisis contoh" }}</button>
            <p role="status">{move||message.get()}</p>
            <label>"Cari analisis"<input type="search" prop:value=move||search.get() on:input=move|ev|search.set(event_target_value(&ev))/></label>
            <div class="table-scroll"><table class="portal-table"><thead><tr><th>"Sumber"</th><th>"Proses"</th><th>"Kegagalan"</th><th>"RPN"</th><th>"Status"</th></tr></thead><tbody>
                {move||{let q=search.get().to_lowercase();rows.get().into_iter().enumerate().filter(|(_,r)|format!("{} {} {}",r.source,r.process,r.failure).to_lowercase().contains(&q)).map(|(i,r)|view!{<tr><td>{if r.source.is_empty(){"—".into()}else{r.source}}</td><td>{r.process}</td><td>{r.failure}</td><td>{r.rpn}</td><td><button type="button" class="secondary" on:click=move|_|rows.update(|rs|{if let Some(r)=rs.get_mut(i){r.status=if r.status=="Closed"{"Open"}else{"Closed"};}})>{r.status}</button></td></tr>}).collect_view()}}
            </tbody></table></div>
        </section>
    }
}
const B_ITEMS: [(&str, &str); 25] = [
    (
        "B1",
        "Pimpinan rumah sakit menunjukkan melalui tindakan nyata — bukan hanya pernyataan — bahwa keselamatan pasien adalah prioritas utama, bukan hanya menjelang akreditasi.",
    ),
    (
        "B2",
        "Atasan/kepala unit saya memberikan apresiasi yang nyata ketika staf menemukan dan melaporkan potensi bahaya sebelum berdampak ke pasien.",
    ),
    (
        "B3",
        "Atasan/kepala unit saya mempertimbangkan dengan sungguh-sungguh saran staf untuk memperbaiki keselamatan pasien di unit.",
    ),
    (
        "B4",
        "Manajemen rumah sakit menyediakan sumber daya (waktu, anggaran, tenaga) yang memadai untuk program keselamatan pasien.",
    ),
    (
        "B5",
        "Jumlah staf di unit kami saat ini cukup untuk menangani beban kerja klinis tanpa harus tergesa-gesa yang membahayakan pasien.",
    ),
    (
        "B6",
        "Saya memiliki kendali yang wajar atas seberapa banyak dan seberapa cepat pekerjaan saya harus diselesaikan.",
    ),
    (
        "B7",
        "Suasana kerja di unit ini pada umumnya tenang dan teratur, bukan kacau/tergesa-gesa.",
    ),
    (
        "B8",
        "Peralatan medis, perlengkapan, dan fasilitas fisik yang tersedia memadai untuk memberikan perawatan yang aman.",
    ),
    (
        "B9",
        "Staf di unit ini saling membantu meskipun area tanggung jawab masing-masing sedang tidak sibuk.",
    ),
    (
        "B10",
        "Saya merasa aman untuk mengakui kesalahan atau ketidaktahuan saya di depan rekan kerja di unit ini, tanpa takut dianggap tidak kompeten.",
    ),
    (
        "B11",
        "Anggota tim di unit ini dapat mengangkat masalah dan isu sulit secara terbuka tanpa rasa takut.",
    ),
    (
        "B12",
        "Keterampilan dan kontribusi unik saya dihargai oleh tim di unit kerja saya.",
    ),
    (
        "B13",
        "Staf di sini merasa bebas mempertanyakan keputusan/tindakan tenaga kesehatan lain yang memiliki jabatan atau kewenangan lebih tinggi.",
    ),
    (
        "B14",
        "Staf di unit ini merasa nyaman melaporkan kesalahan yang mereka lakukan sendiri, sekecil apa pun itu.",
    ),
    (
        "B15",
        "Kami menerima umpan balik yang jelas tentang tindak lanjut dari laporan insiden keselamatan pasien yang kami sampaikan.",
    ),
    (
        "B16",
        "Informasi klinis penting tersampaikan dengan lengkap dan akurat saat pergantian shift.",
    ),
    (
        "B17",
        "Informasi penting sering “terlewat begitu saja” saat pasien dipindahkan atau dirujuk antar unit di rumah sakit ini. (R)",
    ),
    (
        "B18",
        "Ketika suatu insiden dilaporkan, fokus unit ini adalah memperbaiki sistem/proses, bukan mencari siapa yang harus disalahkan.",
    ),
    (
        "B19",
        "Rumah sakit secara aktif melakukan perubahan nyata pada prosedur kerja setelah terjadinya insiden keselamatan pasien.",
    ),
    (
        "B20",
        "Kami mengevaluasi kembali apakah perubahan yang dilakukan setelah suatu insiden benar-benar efektif mencegah pengulangan.",
    ),
    (
        "B21",
        "Staf di unit ini secara aktif melibatkan pasien/keluarga dalam pengambilan keputusan tentang rencana perawatan mereka.",
    ),
    (
        "B22",
        "Pasien/keluarga diberi kesempatan yang jelas untuk menyampaikan kekhawatiran terkait keselamatan perawatan mereka.",
    ),
    (
        "B23",
        "Staf menjelaskan risiko dan tindakan keselamatan kepada pasien/keluarga dengan bahasa yang mudah dipahami.",
    ),
    (
        "B24",
        "Rumah sakit memiliki prosedur yang jelas dan tegas untuk melindungi staf dari ancaman/kekerasan verbal maupun fisik dari pasien atau pengunjung.",
    ),
    (
        "B25",
        "Saya yakin dapat melaporkan insiden kekerasan di tempat kerja tanpa menghadapi konsekuensi negatif.",
    ),
];

const C_LIKERT_ITEMS: [(&str, &str); 9] = [
    (
        "C1",
        "Nilai-nilai pribadi saya sejalan dengan nilai-nilai kepemimpinan di unit/rumah sakit saya.",
    ),
    (
        "C2",
        "Waktu yang saya habiskan untuk dokumentasi/administrasi SIMRS terasa wajar dan tidak mengorbankan waktu perawatan langsung ke pasien.",
    ),
    (
        "C3",
        "(Pengakuan Dampak Stres) Saya sadar bahwa saat beban kerja sangat tinggi dan saya kelelahan, risiko saya melakukan kesalahan klinis meningkat.",
    ),
    (
        "C4",
        "(Cedera Moral) Saya sering merasa tertekan karena keterbatasan sistem, sarana, atau aturan kerja memaksa saya memberikan perawatan yang menurut saya kurang optimal.",
    ),
    (
        "C5",
        "(Kelelahan Welas Asih) Saya merasa empati saya terhadap penderitaan pasien menurun dibandingkan saat pertama kali berkarier.",
    ),
    (
        "C6",
        "(Beban Kognitif) Saya sering merasa pikiran terlalu penuh/lelah secara mental sehingga sulit fokus penuh saat memberikan asuhan klinis.",
    ),
    (
        "C7",
        "Secara umum, saya menyukai pekerjaan saya dan merasa bangga menjadi bagian dari unit/rumah sakit ini.",
    ),
    (
        "C8",
        "Jadwal dan tuntutan kerja saya memungkinkan saya memiliki waktu dan energi yang cukup untuk kehidupan pribadi/keluarga.",
    ),
    ("C9", "Saya berniat untuk tetap bekerja di rumah sakit ini."),
];

const WHO5_ITEMS: [(&str, &str); 5] = [
    (
        "C10",
        "Selama 2 minggu terakhir, saya merasa ceria dan bersemangat.",
    ),
    (
        "C11",
        "Selama 2 minggu terakhir, saya merasa tenang dan santai.",
    ),
    (
        "C12",
        "Selama 2 minggu terakhir, saya merasa aktif dan penuh energi/tenaga.",
    ),
    (
        "C13",
        "Selama 2 minggu terakhir, saya bangun tidur dalam keadaan segar dan cukup istirahat.",
    ),
    (
        "C14",
        "Selama 2 minggu terakhir, kehidupan sehari-hari saya dipenuhi hal-hal yang menarik minat saya.",
    ),
];

const LIKERT_LABELS: [(u8, &str); 5] = [
    (1, "Sangat Tidak Setuju"),
    (2, "Tidak Setuju"),
    (3, "Netral"),
    (4, "Setuju"),
    (5, "Sangat Setuju"),
];

const WHO5_LABELS: [(u8, &str); 6] = [
    (0, "Tidak Pernah"),
    (1, "Kadang-kadang"),
    (2, "Kurang dari Separuh Waktu"),
    (3, "Lebih dari Separuh Waktu"),
    (4, "Sebagian Besar Waktu"),
    (5, "Sepanjang Waktu"),
];

const BURNOUT_OPTIONS: [(u8, &str); 5] = [
    (
        1,
        "Saya menikmati pekerjaan saya. Saya tidak memiliki gejala kelelahan kerja (burnout).",
    ),
    (
        2,
        "Kadang-kadang saya merasa stres dan tidak selalu berenergi, tetapi tidak merasa lelah secara emosional.",
    ),
    (
        3,
        "Saya pasti mengalami kelelahan kerja (burnout) dan memiliki satu atau lebih gejala kelelahan fisik/emosional.",
    ),
    (
        4,
        "Gejala kelelahan kerja yang saya alami tidak kunjung hilang; saya sering memikirkan rasa frustrasi di tempat kerja.",
    ),
    (
        5,
        "Saya merasa benar-benar kehabisan tenaga (burned out) dan mungkin memerlukan bantuan untuk mengatasinya.",
    ),
];

const SAFETY_GRADE_OPTIONS: [(u8, &str); 5] = [
    (1, "1 · Sangat Kurang"),
    (2, "2 · Kurang"),
    (3, "3 · Cukup"),
    (4, "4 · Baik"),
    (5, "5 · Sangat Baik"),
];

#[derive(Clone, Debug, Default)]
struct RecapRow {
    response_code: String,
    submitted_at: String,
    unit_name: String,
    profession_group: String,
    shift_pattern: String,
    answered_item_count: usize,
    answers: Value,
}

impl RecapRow {
    fn from_value(v: &Value) -> Self {
        let str_field = |k: &str| {
            v.get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        Self {
            response_code: str_field("response_code"),
            submitted_at: str_field("submitted_at"),
            unit_name: str_field("unit_name"),
            profession_group: str_field("profession_group"),
            shift_pattern: str_field("shift_pattern"),
            answered_item_count: v
                .get("answered_item_count")
                .and_then(Value::as_u64)
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(0),
            answers: v.get("answers").cloned().unwrap_or(Value::Null),
        }
    }
}

#[derive(Clone, Debug)]
struct RecapResponse {
    status: u16,
    responses: Vec<RecapRow>,
}

impl RecapResponse {
    fn from_value(v: &Value) -> Self {
        let status = v
            .get("status")
            .and_then(Value::as_u64)
            .and_then(|n| u16::try_from(n).ok())
            .unwrap_or(0);
        let responses = v
            .get("responses")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().map(RecapRow::from_value).collect())
            .unwrap_or_default();
        Self { status, responses }
    }
}

fn answer_u8(row: &RecapRow, key: &str) -> Option<u8> {
    row.answers
        .get(key)
        .and_then(|v| v.as_u64())
        .and_then(|n| u8::try_from(n).ok())
}

fn who5_score(row: &RecapRow) -> Option<u16> {
    let mut sum = 0u16;
    for (code, _) in WHO5_ITEMS {
        sum += u16::from(answer_u8(row, code)?);
    }
    Some(sum * 4)
}

#[component]
fn SafetyCultureWorkspace(
    is_superadmin: bool,
    api_origin: String,
    auth_token: String,
    default_unit: String,
) -> impl IntoView {
    // Superadmin directly sees Neon recap + survey form ("both") by default;
    // non-superadmin only ever sees the native survey form.
    let view_mode = RwSignal::new(if is_superadmin { "both" } else { "form" });
    let active_step = RwSignal::new(0usize);

    // Bagian A — Profil Kerja
    let unit_name = RwSignal::new(default_unit);
    let profession = RwSignal::new(String::new());
    let hospital_tenure = RwSignal::new(String::new());
    let unit_tenure = RwSignal::new(String::new());
    let shift_pattern = RwSignal::new(String::new());
    let primary_role = RwSignal::new(String::new());
    let direct_contact = RwSignal::new(String::new());

    // Bagian B, C, D, E — Jawaban
    let answers = RwSignal::new(BTreeMap::<String, Value>::new());
    let submitting = RwSignal::new(false);
    let submit_feedback = RwSignal::new(Option::<(bool, String)>::None);

    // Superadmin-only Neon Recap state
    let recap_rows = RwSignal::new(Vec::<RecapRow>::new());
    let recap_loading = RwSignal::new(false);
    let recap_error = RwSignal::new(Option::<String>::None);
    let recap_search = RwSignal::new(String::new());
    let recap_unit_filter = RwSignal::new(String::new());

    let fetch_recap = {
        let api_origin = api_origin.clone();
        let auth_token = auth_token.clone();
        move || {
            if !is_superadmin {
                return;
            }
            if api_origin.trim().is_empty() || auth_token.trim().is_empty() {
                recap_error.set(Some(
                    "Sesi autentikasi belum aktif. Silakan masuk kembali untuk memuat rekapan survei."
                        .to_string(),
                ));
                return;
            }
            recap_loading.set(true);
            recap_error.set(None);
            let url = format!("{}/api/safety/survey/recap?period=2026", api_origin);
            let token = auth_token.clone();
            spawn_local(async move {
                match crate::connected_api::get_request_with_query(&url)
                    .header("Authorization", &format!("Bearer {token}"))
                    .send()
                    .await
                {
                    Ok(resp) if resp.ok() => match resp.json::<Value>().await {
                        Ok(raw) => {
                            let data = RecapResponse::from_value(&raw);
                            if data.status == 200 {
                                recap_rows.set(data.responses);
                                recap_error.set(None);
                            } else {
                                recap_error.set(Some(format!(
                                    "Akses rekapan survei ditolak (kode {}).",
                                    data.status
                                )));
                            }
                        }
                        Err(_) => {
                            recap_error.set(Some(
                                "Format respons rekapan survei tidak valid.".to_string(),
                            ));
                        }
                    },
                    Ok(resp) => {
                        recap_error.set(Some(format!(
                            "Gagal memuat rekapan survei (kode {}). Silakan muat ulang.",
                            resp.status()
                        )));
                    }
                    Err(_) => {
                        recap_error.set(Some(
                            "Koneksi ke server terputus. Periksa jaringan lalu coba lagi."
                                .to_string(),
                        ));
                    }
                }
                recap_loading.set(false);
            });
        }
    };

    // Directly load Neon recap on mount for Superadmin
    if is_superadmin {
        fetch_recap();
    }

    let set_num_answer = move |code: &'static str, val: u8| {
        answers.update(|m| {
            m.insert(code.to_string(), json!(val));
        });
    };
    let set_str_answer = move |code: &'static str, val: String| {
        answers.update(|m| {
            if val.trim().is_empty() {
                m.remove(code);
            } else {
                m.insert(code.to_string(), json!(val));
            }
        });
    };

    let answered_count = move || answers.get().len();
    let total_items: usize = B_ITEMS.len() + 1 + C_LIKERT_ITEMS.len() + WHO5_ITEMS.len() + 3;

    let on_submit = {
        let api_origin = api_origin.clone();
        let auth_token = auth_token.clone();
        let refresh_recap = fetch_recap.clone();
        move |_| {
            let unit = unit_name.get_untracked().trim().to_string();
            let prof = profession.get_untracked().trim().to_string();
            if unit.is_empty() || prof.is_empty() {
                submit_feedback.set(Some((
                    false,
                    "Lengkapi Unit Tugas dan Profesi (Bagian A) sebelum mengirim survei.".into(),
                )));
                active_step.set(0);
                return;
            }
            if api_origin.trim().is_empty() || auth_token.trim().is_empty() {
                submit_feedback.set(Some((
                    false,
                    "Sesi autentikasi belum aktif. Silakan masuk kembali untuk mengirim survei."
                        .into(),
                )));
                return;
            }
            let mut ans_obj = Map::new();
            for (k, v) in answers.get_untracked() {
                ans_obj.insert(k, v);
            }
            let payload = json!({
                "survey_period": "2026",
                "unit_name": unit,
                "profession_group": prof,
                "hospital_tenure": hospital_tenure.get_untracked(),
                "unit_tenure": unit_tenure.get_untracked(),
                "shift_pattern": shift_pattern.get_untracked(),
                "primary_role": primary_role.get_untracked(),
                "direct_patient_contact": direct_contact.get_untracked(),
                "identity_mode": "anonymous",
                "answers": Value::Object(ans_obj),
            });
            submitting.set(true);
            submit_feedback.set(None);
            let url = format!("{}/api/safety/survey/submit", api_origin);
            let token = auth_token.clone();
            let refresh_recap = refresh_recap.clone();
            spawn_local(async move {
                let req = Request::post(&url)
                    .header("Authorization", &format!("Bearer {token}"))
                    .header("Content-Type", "application/json")
                    .body(payload.to_string());
                match req {
                    Ok(r) => match r.send().await {
                        Ok(resp) if resp.ok() => {
                            let body = resp.json::<Value>().await.unwrap_or_default();
                            let code = body["response_code"].as_str().unwrap_or("SC-2026");
                            submit_feedback.set(Some((
                                true,
                                format!("Survei berhasil disimpan secara aman dengan kode {code}."),
                            )));
                            answers.set(BTreeMap::new());
                            active_step.set(0);
                            if is_superadmin {
                                refresh_recap();
                            }
                        }
                        Ok(resp) => {
                            submit_feedback.set(Some((
                                false,
                                format!(
                                    "Gagal menyimpan survei (kode {}). Silakan coba lagi.",
                                    resp.status()
                                ),
                            )));
                        }
                        Err(_) => {
                            submit_feedback.set(Some((
                                false,
                                "Koneksi ke server terputus saat mengirim survei.".into(),
                            )));
                        }
                    },
                    Err(_) => {
                        submit_feedback.set(Some((
                            false,
                            "Gagal menyusun permintaan pengiriman survei.".into(),
                        )));
                    }
                }
                submitting.set(false);
            });
        }
    };

    view! {
        <section class="sc-shell" id="safety-survey" aria-labelledby="sc-heading">
            <header class="sc-hero">
                <div class="sc-hero-copy">
                    <span class="sc-eyebrow">"Survei Budaya Keselamatan · RSUD Sultan Syarif Mohamad Alkadrie"</span>
                    <h2 id="sc-heading" class="sc-title">"Budaya Keselamatan Pasien & Kesejahteraan Staf 2026"</h2>
                    <p class="sc-subtitle">
                        "Instrumen survei resmi RSUD Sultan Syarif Mohamad Alkadrie. Seluruh jawaban tersimpan secara aman dan anonim."
                    </p>
                </div>
                <div class="sc-hero-meta">
                    <div class="sc-progress-pill" aria-live="polite">
                        {move || format!("Progres: {}/{} item terjawab", answered_count(), total_items)}
                    </div>
                </div>
            </header>

            {is_superadmin.then(|| view! {
                <div class="sc-toolbar" role="tablist" aria-label="Mode tampilan survei dan rekapan">
                    <button
                        type="button"
                        role="tab"
                        class="sc-tab"
                        aria-selected=move || (view_mode.get() == "both").to_string()
                        on:click=move |_| view_mode.set("both")
                    >
                        "Tampilan Terpadu"
                    </button>
                    <button
                        type="button"
                        role="tab"
                        class="sc-tab"
                        aria-selected=move || (view_mode.get() == "recap").to_string()
                        on:click=move |_| view_mode.set("recap")
                    >
                        "Fokus Rekapan"
                    </button>
                    <button
                        type="button"
                        role="tab"
                        class="sc-tab"
                        aria-selected=move || (view_mode.get() == "form").to_string()
                        on:click=move |_| view_mode.set("form")
                    >
                        "Fokus Formulir Survei"
                    </button>
                </div>
            })}

            <div class="sc-stack">
                {move || {
                    let mode = view_mode.get();
                    let show_recap = is_superadmin && matches!(mode, "both" | "recap");
                    let show_form = !is_superadmin || matches!(mode, "both" | "form");
                    let refresh = fetch_recap.clone();

                    view! {
                        {show_recap.then(|| {
                            let rows = recap_rows.get();
                            let total = rows.len();
                            let e1_vals: Vec<f64> = rows
                                .iter()
                                .filter_map(|r| answer_u8(r, "E1").map(f64::from))
                                .collect();
                            let mean_e1 = if e1_vals.is_empty() {
                                "—".to_string()
                            } else {
                                format!("{:.2}", e1_vals.iter().sum::<f64>() / e1_vals.len() as f64)
                            };
                            let who5_vals: Vec<f64> = rows
                                .iter()
                                .filter_map(|r| who5_score(r).map(f64::from))
                                .collect();
                            let mean_who5 = if who5_vals.is_empty() {
                                "—".to_string()
                            } else {
                                format!("{:.1}", who5_vals.iter().sum::<f64>() / who5_vals.len() as f64)
                            };
                            let burnout_high = rows
                                .iter()
                                .filter(|r| answer_u8(r, "D1").is_some_and(|v| v >= 3))
                                .count();
                            let mut units = BTreeMap::<String, (usize, f64, usize)>::new();
                            for r in &rows {
                                let entry = units.entry(r.unit_name.clone()).or_insert((0, 0.0, 0));
                                entry.0 += 1;
                                if let Some(e1) = answer_u8(r, "E1") {
                                    entry.1 += f64::from(e1);
                                    entry.2 += 1;
                                }
                            }
                            let unit_count = units.len();
                            let unit_names: Vec<String> = units.keys().cloned().collect();
                            let q = recap_search.get().to_lowercase();
                            let uf = recap_unit_filter.get();
                            let filtered: Vec<RecapRow> = rows
                                .into_iter()
                                .filter(|r| {
                                    (uf.is_empty() || r.unit_name == uf)
                                        && (q.is_empty()
                                            || r.unit_name.to_lowercase().contains(&q)
                                            || r.profession_group.to_lowercase().contains(&q)
                                            || r.response_code.to_lowercase().contains(&q))
                                })
                                .collect();

                            view! {
                                <article class="sc-card sc-card--recap" aria-labelledby="sc-recap-title">
                                    <div class="sc-card-head">
                                        <div class="sc-card-head-text">
                                            <span class="sc-badge sc-badge--admin">"Rekapan Survei"</span>
                                            <h3 id="sc-recap-title">"Rekapan Budaya Keselamatan Pasien 2026"</h3>
                                            <p>"Ringkasan respons survei budaya keselamatan pasien yang telah terkumpul."</p>
                                        </div>
                                        <button
                                            type="button"
                                            class="sc-link-btn"
                                            disabled=move || recap_loading.get()
                                            on:click=move |_| refresh()
                                        >
                                            {move || if recap_loading.get() { "Memuat..." } else { "Muat Ulang" }}
                                        </button>
                                    </div>

                                    <div class="sc-card-body">
                                        {move || recap_error.get().map(|err| view! {
                                            <div class="sc-alert sc-alert--warn" role="status">{err}</div>
                                        })}

                                        <div class="sc-kpi-grid">
                                            <div class="sc-kpi">
                                                <span class="sc-kpi-label">"Total Responden"</span>
                                                <strong class="sc-kpi-val">{total}</strong>
                                            </div>
                                            <div class="sc-kpi">
                                                <span class="sc-kpi-label">"Unit Berpartisipasi"</span>
                                                <strong class="sc-kpi-val">{unit_count}</strong>
                                            </div>
                                            <div class="sc-kpi">
                                                <span class="sc-kpi-label">"Rata-rata Rating E1 (1–5)"</span>
                                                <strong class="sc-kpi-val">{mean_e1}</strong>
                                            </div>
                                            <div class="sc-kpi">
                                                <span class="sc-kpi-label">"Rata-rata WHO-5 (0–100)"</span>
                                                <strong class="sc-kpi-val">{mean_who5}</strong>
                                            </div>
                                            <div class="sc-kpi">
                                                <span class="sc-kpi-label">"Indikasi Burnout (D1 ≥ 3)"</span>
                                                <strong class="sc-kpi-val">{burnout_high}</strong>
                                            </div>
                                        </div>

                                        <div class="sc-filter-row">
                                            <input
                                                type="search"
                                                class="sc-input"
                                                placeholder="Cari kode respons, unit, atau profesi..."
                                                prop:value=move || recap_search.get()
                                                on:input=move |ev| recap_search.set(event_target_value(&ev))
                                            />
                                            <select
                                                class="sc-select"
                                                prop:value=move || recap_unit_filter.get()
                                                on:change=move |ev| recap_unit_filter.set(event_target_value(&ev))
                                            >
                                                <option value="">"Semua Unit"</option>
                                                {unit_names.into_iter().map(|u| {
                                                    let u_val = u.clone();
                                                    view! { <option value=u_val>{u}</option> }
                                                }).collect_view()}
                                            </select>
                                        </div>

                                        <div class="table-scroll sc-table-wrap">
                                            <table class="portal-table sc-table">
                                                <thead>
                                                    <tr>
                                                        <th>"Kode"</th>
                                                        <th>"Waktu (WIB)"</th>
                                                        <th>"Unit Tugas"</th>
                                                        <th>"Profesi"</th>
                                                        <th>"Shift"</th>
                                                        <th>"Item"</th>
                                                        <th>"Rating E1"</th>
                                                        <th>"WHO-5"</th>
                                                        <th>"Burnout D1"</th>
                                                    </tr>
                                                </thead>
                                                <tbody>
                                                    {if filtered.is_empty() {
                                                        view! {
                                                            <tr>
                                                                <td colspan="9" class="sc-empty-cell">
                                                                    "Belum ada data rekapan survei untuk filter ini."
                                                                </td>
                                                            </tr>
                                                        }.into_any()
                                                    } else {
                                                        filtered.into_iter().map(|r| {
                                                            let e1 = answer_u8(&r, "E1").map(|v| format!("{v}/5")).unwrap_or_else(|| "—".into());
                                                            let w5 = who5_score(&r).map(|v| v.to_string()).unwrap_or_else(|| "—".into());
                                                            let d1 = answer_u8(&r, "D1").map(|v| format!("Level {v}")).unwrap_or_else(|| "—".into());
                                                            view! {
                                                                <tr>
                                                                    <td class="sc-mono">{r.response_code}</td>
                                                                    <td class="sc-mono">{r.submitted_at}</td>
                                                                    <td>{r.unit_name}</td>
                                                                    <td>{r.profession_group}</td>
                                                                    <td>{if r.shift_pattern.is_empty() { "—".into() } else { r.shift_pattern }}</td>
                                                                    <td class="sc-mono">{r.answered_item_count}</td>
                                                                    <td class="sc-mono">{e1}</td>
                                                                    <td class="sc-mono">{w5}</td>
                                                                    <td class="sc-mono">{d1}</td>
                                                                </tr>
                                                            }
                                                        }).collect_view().into_any()
                                                    }}
                                                </tbody>
                                            </table>
                                        </div>
                                    </div>
                                </article>
                            }
                        })}

                        {show_form.then(|| view! {
                            <article class="sc-card" aria-labelledby="sc-form-title">
                                <div class="sc-card-head">
                                    <div class="sc-card-head-text">
                                        <span class="sc-badge">"Kuesioner Native AUREKA · Periode 2026"</span>
                                        <h3 id="sc-form-title">"Formulir Survei Budaya Keselamatan Pasien"</h3>
                                        <p>"Isi setiap bagian secara objektif. Data tersimpan secara aman dan anonim."</p>
                                    </div>
                                </div>

                                <div class="sc-stepper" role="tablist" aria-label="Bagian kuesioner">
                                    {[
                                        (0usize, "A · Profil Kerja"),
                                        (1usize, "B · Budaya Keselamatan (B1–B26)"),
                                        (2usize, "C · Kesejahteraan & WHO-5 (C1–C14)"),
                                        (3usize, "D & E · Burnout & Penilaian Global"),
                                    ].into_iter().map(|(idx, label)| view! {
                                        <button
                                            type="button"
                                            role="tab"
                                            class="sc-step-btn"
                                            aria-selected=move || (active_step.get() == idx).to_string()
                                            on:click=move |_| active_step.set(idx)
                                        >
                                            {label}
                                        </button>
                                    }).collect_view()}
                                </div>

                                <div class="sc-card-body">
                                    {move || submit_feedback.get().map(|(ok, msg)| view! {
                                        <div class=if ok { "sc-alert sc-alert--ok" } else { "sc-alert sc-alert--warn" } role="status">
                                            {msg}
                                        </div>
                                    })}

                                    {move || match active_step.get() {
                                        0 => view! {
                                            <div class="sc-form-grid">
                                                <label class="sc-field">
                                                    <span>"Unit Tugas *"</span>
                                                    <input
                                                        class="sc-input"
                                                        placeholder="Contoh: IGD, ICU, Rawat Inap Melati, Farmasi"
                                                        prop:value=move || unit_name.get()
                                                        on:input=move |ev| unit_name.set(event_target_value(&ev))
                                                    />
                                                </label>
                                                <label class="sc-field">
                                                    <span>"A1. Profesi / Kelompok Jabatan Utama *"</span>
                                                    <select class="sc-select" prop:value=move || profession.get() on:change=move |ev| profession.set(event_target_value(&ev))>
                                                        <option value="">"Pilih profesi"</option>
                                                        <option value="Dokter Spesialis / Subspesialis">"Dokter Spesialis / Subspesialis"</option>
                                                        <option value="Dokter Umum / Dokter Gigi">"Dokter Umum / Dokter Gigi"</option>
                                                        <option value="Perawat / Bidan">"Perawat / Bidan"</option>
                                                        <option value="Apoteker / Tenaga Teknis Kefarmasian">"Apoteker / Tenaga Teknis Kefarmasian"</option>
                                                        <option value="Penunjang Medis (Lab / Radiologi / Gizi / Rehab)">"Penunjang Medis (Lab / Radiologi / Gizi / Rehab)"</option>
                                                        <option value="Manajemen / Administrasi / Penunjang Non-Medis">"Manajemen / Administrasi / Penunjang Non-Medis"</option>
                                                    </select>
                                                </label>
                                                <label class="sc-field">
                                                    <span>"A2. Lama Bekerja di Rumah Sakit ini (total)"</span>
                                                    <select class="sc-select" prop:value=move || hospital_tenure.get() on:change=move |ev| hospital_tenure.set(event_target_value(&ev))>
                                                        <option value="">"Pilih rentang"</option>
                                                        <option value="< 1 tahun">"< 1 tahun"</option>
                                                        <option value="1 – 5 tahun">"1 – 5 tahun"</option>
                                                        <option value="6 – 10 tahun">"6 – 10 tahun"</option>
                                                        <option value="11 – 15 tahun">"11 – 15 tahun"</option>
                                                        <option value="> 15 tahun">"> 15 tahun"</option>
                                                    </select>
                                                </label>
                                                <label class="sc-field">
                                                    <span>"A3. Lama Bekerja di Unit/Instalasi SAAT INI"</span>
                                                    <select class="sc-select" prop:value=move || unit_tenure.get() on:change=move |ev| unit_tenure.set(event_target_value(&ev))>
                                                        <option value="">"Pilih rentang"</option>
                                                        <option value="< 1 tahun">"< 1 tahun"</option>
                                                        <option value="1 – 5 tahun">"1 – 5 tahun"</option>
                                                        <option value="6 – 10 tahun">"6 – 10 tahun"</option>
                                                        <option value="> 10 tahun">"> 10 tahun"</option>
                                                    </select>
                                                </label>
                                                <label class="sc-field">
                                                    <span>"A4. Pola Kerja / Jenis Shift"</span>
                                                    <select class="sc-select" prop:value=move || shift_pattern.get() on:change=move |ev| shift_pattern.set(event_target_value(&ev))>
                                                        <option value="">"Pilih pola kerja"</option>
                                                        <option value="Shift bergilir (Pagi/Sore/Malam)">"Shift bergilir (Pagi/Sore/Malam)"</option>
                                                        <option value="Non-shift (Jam kerja pagi/reguler)">"Non-shift (Jam kerja pagi/reguler)"</option>
                                                        <option value="On-call / Jaga khusus">"On-call / Jaga khusus"</option>
                                                    </select>
                                                </label>
                                                <label class="sc-field">
                                                    <span>"A5. Peran Utama di Unit Kerja"</span>
                                                    <select class="sc-select" prop:value=move || primary_role.get() on:change=move |ev| primary_role.set(event_target_value(&ev))>
                                                        <option value="">"Pilih peran"</option>
                                                        <option value="Staf Pelaksana">"Staf Pelaksana"</option>
                                                        <option value="Kepala Ruangan / Koordinator / Penanggung Jawab">"Kepala Ruangan / Koordinator / Penanggung Jawab"</option>
                                                        <option value="Kepala Instalasi / Manajer / Struktural">"Kepala Instalasi / Manajer / Struktural"</option>
                                                    </select>
                                                </label>
                                                <label class="sc-field">
                                                    <span>"A6. Apakah Anda berinteraksi langsung dengan pasien?"</span>
                                                    <select class="sc-select" prop:value=move || direct_contact.get() on:change=move |ev| direct_contact.set(event_target_value(&ev))>
                                                        <option value="">"Pilih jawaban"</option>
                                                        <option value="Ya, berinteraksi langsung">"Ya, berinteraksi langsung"</option>
                                                        <option value="Tidak, tidak berinteraksi langsung">"Tidak, tidak berinteraksi langsung"</option>
                                                    </select>
                                                </label>
                                            </div>
                                        }.into_any(),
                                        1 => view! {
                                            <div class="sc-q-list">
                                                {B_ITEMS.into_iter().map(|(code, text)| view! {
                                                    <div class="sc-q-item">
                                                        <p class="sc-q-text"><strong>{code}</strong>". "{text}</p>
                                                        <div class="sc-likert" role="radiogroup" aria-label=code>
                                                            {LIKERT_LABELS.into_iter().map(|(v, lbl)| view! {
                                                                <button
                                                                    type="button"
                                                                    class="sc-pill-opt"
                                                                    aria-pressed=move || (answers.get().get(code).and_then(|x| x.as_u64()) == Some(u64::from(v))).to_string()
                                                                    on:click=move |_| set_num_answer(code, v)
                                                                >
                                                                    <span class="sc-pill-num">{v}</span>
                                                                    <span class="sc-pill-lbl">{lbl}</span>
                                                                </button>
                                                            }).collect_view()}
                                                        </div>
                                                    </div>
                                                }).collect_view()}

                                                <div class="sc-q-item">
                                                    <p class="sc-q-text">
                                                        <strong>"B26"</strong>
                                                        ". Dalam 12 bulan terakhir, seberapa sering Anda mengalami tindakan kekerasan verbal (dibentak / diancam / dihina) dari pasien, keluarga, atau pengunjung di tempat kerja?"
                                                    </p>
                                                    <div class="sc-likert">
                                                        {["Tidak pernah", "1–2 kali", "3–5 kali", "6–10 kali", "> 10 kali"].into_iter().map(|opt| {
                                                            let opt_s = opt.to_string();
                                                            view! {
                                                                <button
                                                                    type="button"
                                                                    class="sc-pill-opt"
                                                                    aria-pressed=move || (answers.get().get("B26").and_then(|x| x.as_str()) == Some(opt)).to_string()
                                                                    on:click=move |_| set_str_answer("B26", opt_s.clone())
                                                                >
                                                                    {opt}
                                                                </button>
                                                            }
                                                        }).collect_view()}
                                                    </div>
                                                </div>
                                            </div>
                                        }.into_any(),
                                        2 => view! {
                                            <div class="sc-q-list">
                                                {C_LIKERT_ITEMS.into_iter().map(|(code, text)| view! {
                                                    <div class="sc-q-item">
                                                        <p class="sc-q-text"><strong>{code}</strong>". "{text}</p>
                                                        <div class="sc-likert" role="radiogroup" aria-label=code>
                                                            {LIKERT_LABELS.into_iter().map(|(v, lbl)| view! {
                                                                <button
                                                                    type="button"
                                                                    class="sc-pill-opt"
                                                                    aria-pressed=move || (answers.get().get(code).and_then(|x| x.as_u64()) == Some(u64::from(v))).to_string()
                                                                    on:click=move |_| set_num_answer(code, v)
                                                                >
                                                                    <span class="sc-pill-num">{v}</span>
                                                                    <span class="sc-pill-lbl">{lbl}</span>
                                                                </button>
                                                            }).collect_view()}
                                                        </div>
                                                    </div>
                                                }).collect_view()}

                                                <div class="sc-subhead">"Indeks Kesejahteraan WHO-5 (2 Minggu Terakhir)"</div>
                                                {WHO5_ITEMS.into_iter().map(|(code, text)| view! {
                                                    <div class="sc-q-item">
                                                        <p class="sc-q-text"><strong>{code}</strong>". "{text}</p>
                                                        <div class="sc-likert" role="radiogroup" aria-label=code>
                                                            {WHO5_LABELS.into_iter().map(|(v, lbl)| view! {
                                                                <button
                                                                    type="button"
                                                                    class="sc-pill-opt"
                                                                    aria-pressed=move || (answers.get().get(code).and_then(|x| x.as_u64()) == Some(u64::from(v))).to_string()
                                                                    on:click=move |_| set_num_answer(code, v)
                                                                >
                                                                    <span class="sc-pill-num">{v}</span>
                                                                    <span class="sc-pill-lbl">{lbl}</span>
                                                                </button>
                                                            }).collect_view()}
                                                        </div>
                                                    </div>
                                                }).collect_view()}
                                            </div>
                                        }.into_any(),
                                        _ => view! {
                                            <div class="sc-q-list">
                                                <div class="sc-q-item">
                                                    <p class="sc-q-text">
                                                        <strong>"D1"</strong>
                                                        ". Menggunakan definisi Anda sendiri tentang kelelahan kerja (burnout), pilih SATU pernyataan di bawah ini yang paling menggambarkan kondisi kejiwaan Anda saat ini:"
                                                    </p>
                                                    <div class="sc-choice-stack">
                                                        {BURNOUT_OPTIONS.into_iter().map(|(v, lbl)| view! {
                                                            <button
                                                                type="button"
                                                                class="sc-choice-card"
                                                                aria-pressed=move || (answers.get().get("D1").and_then(|x| x.as_u64()) == Some(u64::from(v))).to_string()
                                                                on:click=move |_| set_num_answer("D1", v)
                                                            >
                                                                <span class="sc-choice-num">{v}</span>
                                                                <span>{lbl}</span>
                                                            </button>
                                                        }).collect_view()}
                                                    </div>
                                                </div>

                                                <div class="sc-q-item">
                                                    <p class="sc-q-text">
                                                        <strong>"E1"</strong>
                                                        ". Beri nilai keseluruhan untuk budaya/kondisi keselamatan pasien di unit kerja Anda SAAT INI:"
                                                    </p>
                                                    <div class="sc-likert">
                                                        {SAFETY_GRADE_OPTIONS.into_iter().map(|(v, lbl)| view! {
                                                            <button
                                                                type="button"
                                                                class="sc-pill-opt"
                                                                aria-pressed=move || (answers.get().get("E1").and_then(|x| x.as_u64()) == Some(u64::from(v))).to_string()
                                                                on:click=move |_| set_num_answer("E1", v)
                                                            >
                                                                {lbl}
                                                            </button>
                                                        }).collect_view()}
                                                    </div>
                                                </div>

                                                <div class="sc-q-item">
                                                    <p class="sc-q-text">
                                                        <strong>"E2"</strong>
                                                        ". Dalam 12 bulan terakhir, berapa kali ANDA melaporkan insiden/kejadian nyaris cedera (near-miss) keselamatan pasien?"
                                                    </p>
                                                    <div class="sc-likert">
                                                        {["Tidak pernah (0)", "1–2 laporan", "3–5 laporan", "6–10 laporan", "> 10 laporan"].into_iter().map(|opt| {
                                                            let opt_s = opt.to_string();
                                                            view! {
                                                                <button
                                                                    type="button"
                                                                    class="sc-pill-opt"
                                                                    aria-pressed=move || (answers.get().get("E2").and_then(|x| x.as_str()) == Some(opt)).to_string()
                                                                    on:click=move |_| set_str_answer("E2", opt_s.clone())
                                                                >
                                                                    {opt}
                                                                </button>
                                                            }
                                                        }).collect_view()}
                                                    </div>
                                                </div>
                                            </div>
                                        }.into_any(),
                                    }}

                                    <div class="sc-form-footer">
                                        <div class="sc-nav-btns">
                                            <button
                                                type="button"
                                                class="sc-btn sc-btn--secondary"
                                                disabled=move || active_step.get() == 0
                                                on:click=move |_| active_step.update(|s| *s = s.saturating_sub(1))
                                            >
                                                "Sebelumnya"
                                            </button>
                                            <button
                                                type="button"
                                                class="sc-btn sc-btn--secondary"
                                                disabled=move || { active_step.get() >= 3 }
                                                on:click=move |_| active_step.update(|s| if *s < 3 { *s += 1 })
                                            >
                                                "Bagian Berikutnya"
                                            </button>
                                        </div>
                                        <button
                                            type="button"
                                            class="sc-btn sc-btn--primary"
                                            disabled=move || submitting.get()
                                            on:click=on_submit.clone()
                                        >
                                            {move || if submitting.get() { "Menyimpan..." } else { "Kirim Survei" }}
                                        </button>
                                    </div>
                                </div>
                            </article>
                        })}
                    }
                }}
            </div>

            {(!is_superadmin).then(|| view! {
                <p class="sc-footnote">
                    "Jawaban survei disimpan secara aman dan anonim. Akses rekapan hanya tersedia untuk Superadmin."
                </p>
            })}
        </section>
    }
}

#[derive(Clone, Debug, PartialEq)]
struct SafetyIncidentItem {
    id: String,
    date: String,
    unit: String,
    category: String,
    status: String,
    summary: String,
}

#[derive(Clone, Debug, PartialEq)]
struct SkpSignalItem {
    code: String,
    room_name: String,
    title: String,
    target_text: String,
    compliant: i64,
    non_compliant: i64,
    total: i64,
    rate: Option<f64>,
}

#[component]
fn SafetyIncidentSplitWorkspace(
    api_origin: String,
    auth_token: String,
    #[prop(default = None)] selected_year: Option<ReadSignal<String>>,
    #[prop(default = None)] refresh_tick: Option<ReadSignal<u64>>,
) -> impl IntoView {
    use crate::connected_api::{api_post, f64_opt, num_field, parse_year_num, str_field};
    use crate::split_pane_ui::{
        KpiItem, KpiStrip, SplitPaneLayout, ThreeTierModal, WorkspaceCommandHeader,
    };

    let (modal_open, set_modal_open) = signal(false);
    let (right_tab, set_right_tab) = signal("live".to_string());
    let (search_q, set_search_q) = signal(String::new());
    let (selected_id, set_selected_id) = signal(Option::<String>::None);
    let (recap_count, set_recap_count) = signal(0usize);
    let (inv_count, set_inv_count) = signal(0usize);
    let (loading, set_loading) = signal(true);
    let (load_error, set_load_error) = signal(Option::<String>::None);
    let (reload_tick, set_reload_tick) = signal(0u64);

    let items = RwSignal::new(Vec::<SafetyIncidentItem>::new());
    let skp_signals = RwSignal::new(Vec::<SkpSignalItem>::new());

    let origin_sv = StoredValue::new(api_origin);
    let token_sv = StoredValue::new(auth_token);

    Effect::new(move |_| {
        let _t = reload_tick.get();
        if let Some(rt) = refresh_tick {
            let _ = rt.get();
        }
        let yr_num = selected_year
            .map(|s| parse_year_num(&s.get()))
            .unwrap_or(2026);
        let origin = origin_sv.get_value();
        let token = token_sv.get_value();
        if origin.is_empty() || token.is_empty() {
            set_loading.set(false);
            return;
        }
        set_loading.set(true);
        set_load_error.set(None);

        let origin_inc = origin.clone();
        let token_inc = token.clone();
        spawn_local(async move {
            match api_post(
                &origin_inc,
                &token_inc,
                "/api/v1/safety/investigations/list",
                json!({}),
            )
            .await
            {
                Ok(raw) => {
                    let parsed: Vec<SafetyIncidentItem> = raw["incidents"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .map(|row| SafetyIncidentItem {
                                    id: str_field(row, "incident_code"),
                                    date: str_field(row, "incident_date"),
                                    unit: str_field(row, "unit_name"),
                                    category: str_field(row, "incident_type"),
                                    status: str_field(row, "status"),
                                    summary: str_field(row, "summary"),
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let invs = raw["investigations"]
                        .as_array()
                        .map(|a| a.len())
                        .unwrap_or(0);
                    items.set(parsed);
                    set_inv_count.set(invs);
                    set_loading.set(false);
                }
                Err(e) => {
                    set_load_error.set(Some(e));
                    set_loading.set(false);
                }
            }
        });

        let origin_skp = origin.clone();
        let token_skp = token.clone();
        spawn_local(async move {
            if let Ok(raw) = api_post(
                &origin_skp,
                &token_skp,
                "/api/v1/safety/skp-signals",
                json!({ "profile_year": yr_num }),
            )
            .await
            {
                let parsed: Vec<SkpSignalItem> = raw["signals"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .map(|row| SkpSignalItem {
                                code: str_field(row, "code"),
                                room_name: str_field(row, "room_name"),
                                title: str_field(row, "title"),
                                target_text: str_field(row, "target_text"),
                                compliant: num_field(row, "compliant"),
                                non_compliant: num_field(row, "non_compliant"),
                                total: num_field(row, "total"),
                                rate: f64_opt(row, "rate"),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                skp_signals.set(parsed);
            }
        });

        let url = format!("{origin}/api/safety/survey/recap?period={yr_num}");
        let tok = token.clone();
        spawn_local(async move {
            if let Ok(resp) = crate::connected_api::get_request_with_query(&url)
                .header("Authorization", &format!("Bearer {tok}"))
                .send()
                .await
                && resp.ok()
                && let Ok(v) = resp.json::<Value>().await
            {
                let cnt = v["responses"].as_array().map(|a| a.len()).unwrap_or(0);
                set_recap_count.set(cnt);
            }
        });
    });

    let filtered = Memo::new(move |_| {
        let q = search_q.get().to_lowercase();
        items
            .get()
            .into_iter()
            .filter(|r| {
                q.is_empty()
                    || r.id.to_lowercase().contains(&q)
                    || r.unit.to_lowercase().contains(&q)
                    || r.category.to_lowercase().contains(&q)
                    || r.status.to_lowercase().contains(&q)
                    || r.summary.to_lowercase().contains(&q)
            })
            .collect::<Vec<_>>()
    });

    let kpis = Signal::derive(move || {
        let all = items.get();
        let open_cnt = all
            .iter()
            .filter(|r| {
                let s = r.status.to_lowercase();
                !matches!(s.as_str(), "closed" | "selesai" | "ditutup")
            })
            .count();
        let skp_all = skp_signals.get();
        let skp_obs: i64 = skp_all.iter().map(|s| s.total).sum();
        let skp_ok: i64 = skp_all.iter().map(|s| s.compliant).sum();
        let skp_pct = if skp_obs > 0 {
            format!("{:.1}%", (skp_ok as f64 / skp_obs as f64) * 100.0)
        } else {
            "—".to_string()
        };
        vec![
            KpiItem::new(
                "Total Laporan IKP",
                all.len().to_string(),
                format!("{} terbuka · live Neon", open_cnt),
                if open_cnt > 0 { "warn" } else { "ok" },
            ),
            KpiItem::new(
                "Investigasi RCA",
                inv_count.get().to_string(),
                "Tersimpan di aureka_patient_safety",
                "default",
            ),
            KpiItem::new(
                "Kepatuhan Sinyal SKP",
                skp_pct,
                format!(
                    "{} observasi logbook ({} indikator)",
                    skp_obs,
                    skp_all.len()
                ),
                "ok",
            ),
            KpiItem::new(
                "Responden Survei SBK",
                recap_count.get().to_string(),
                "Live budaya keselamatan",
                "default",
            ),
        ]
    });

    let sync_meta = Signal::derive(move || {
        format!(
            "Keselamatan Pasien (IKP) · {} laporan live · {} sinyal SKP",
            items.get().len(),
            skp_signals.get().len()
        )
    });
    let has_err = Signal::derive(move || load_error.get().is_some());

    view! {
        <div class="qlw-root">
            <WorkspaceCommandHeader
                title="Register Insiden Keselamatan Pasien (IKP)".to_string()
                sync_meta=sync_meta
                has_error=has_err
                cta_label="+ Lapor Insiden".to_string()
                on_cta=Callback::new(move |_| set_modal_open.set(true))
                on_reload=Callback::new(move |_| set_reload_tick.update(|t| *t += 1))
            />

            <KpiStrip items=kpis />

            <SplitPaneLayout
                right_tab=right_tab
                set_right_tab=set_right_tab
                live_tab_label="Sinyal SKP".to_string()
                detail_tab_label="Detail Baris".to_string()
                left=Box::new(move || view! {
                    <div class="qlw-toolbar">
                        <div class="qlw-search-wrap">
                            <svg class="qlw-search-icon" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                                <circle cx="11" cy="11" r="8" />
                                <line x1="21" y1="21" x2="16.65" y2="16.65" />
                            </svg>
                            <input
                                type="search"
                                class="qlw-search-input"
                                placeholder="Cari Kode IKP, Unit, Jenis Insiden, atau Kronologi..."
                                prop:value=move || search_q.get()
                                on:input=move |ev| set_search_q.set(event_target_value(&ev))
                            />
                        </div>
                        <span class="qlw-row-counter">
                            {move || format!("{} laporan", filtered.get().len())}
                        </span>
                    </div>

                    {move || load_error.get().map(|err| view! {
                        <div class="qlw-error-banner" role="alert">
                            <span>{err}</span>
                            <button type="button" class="qlw-btn qlw-btn-outline" on:click=move |_| set_reload_tick.update(|t| *t += 1)>"Coba Lagi"</button>
                        </div>
                    })}

                    <div class="qlw-table-wrap">
                        <table class="qlw-table">
                            <thead>
                                <tr>
                                    <th>"Kode"</th>
                                    <th>"Tanggal"</th>
                                    <th>"Unit"</th>
                                    <th>"Jenis Insiden"</th>
                                    <th>"Status"</th>
                                </tr>
                            </thead>
                            <tbody>
                                {move || {
                                    if loading.get() {
                                        return view! {
                                            <tr><td colspan="5" class="hint">"Memuat register insiden keselamatan pasien dari Neon…"</td></tr>
                                        }.into_any();
                                    }
                                    let rows_now = filtered.get();
                                    if rows_now.is_empty() {
                                        return view! {
                                            <tr><td colspan="5" class="hint">"Belum ada laporan insiden sesuai filter pencarian."</td></tr>
                                        }.into_any();
                                    }
                                    rows_now.into_iter().map(|row| {
                                        let rid = row.id.clone();
                                        let rid_click = row.id.clone();
                                        let st_low = row.status.to_lowercase();
                                        let badge_cls = match st_low.as_str() {
                                            "closed" | "selesai" | "ditutup" => "qlw-badge is-ok",
                                            "investigating" | "active" | "open" => "qlw-badge is-warn",
                                            "critical" | "sentinel" => "qlw-badge is-bad",
                                            _ => "qlw-badge is-info",
                                        };
                                        view! {
                                            <tr
                                                class=move || if selected_id.get().as_deref() == Some(rid.as_str()) { "qlw-row selected-row" } else { "qlw-row" }
                                                on:click=move |_| {
                                                    set_selected_id.set(Some(rid_click.clone()));
                                                    set_right_tab.set("detail".to_string());
                                                }
                                            >
                                                <td class="qlw-num">{row.id}</td>
                                                <td class="qlw-num">{row.date}</td>
                                                <td>{row.unit}</td>
                                                <td>{row.category}</td>
                                                <td><span class=badge_cls>{row.status}</span></td>
                                            </tr>
                                        }
                                    }).collect_view().into_any()
                                }}
                            </tbody>
                        </table>
                    </div>
                }.into_any())
                right_live=std::sync::Arc::new(move || view! {
                    <div class="qlw-live-list">
                        <p class="hint" style="margin:0 0 8px">
                            "Sinyal SKP dari Logbook Indikator Mutu (live Neon):"
                        </p>
                        {move || {
                            let sigs = skp_signals.get();
                            if sigs.is_empty() {
                                return view! {
                                    <div class="qlw-detail-empty"><p>"Belum ada observasi sinyal SKP pada tahun terpilih."</p></div>
                                }.into_any();
                            }
                            sigs.into_iter().map(|sig| {
                                let rate_str = sig
                                    .rate
                                    .map(|r| format!("{r:.1}%"))
                                    .unwrap_or_else(|| "—".to_string());
                                let cls = match sig.rate {
                                    Some(r) if r >= 85.0 => "qlw-badge is-ok",
                                    Some(r) if r >= 60.0 => "qlw-badge is-warn",
                                    Some(_) => "qlw-badge is-bad",
                                    None => "qlw-badge is-info",
                                };
                                view! {
                                    <article class="qlw-ind-card">
                                        <div class="qlw-ind-top">
                                            <span class="qlw-ind-code">{format!("{} · {}", sig.code, sig.room_name)}</span>
                                            <span class=cls>{rate_str}</span>
                                        </div>
                                        <p class="qlw-detail-ind-name" style="margin:4px 0 2px">{sig.title}</p>
                                        <p class="hint" style="margin:0">
                                            {format!("Patuh: {} · Tidak patuh: {} · Total: {}", sig.compliant, sig.non_compliant, sig.total)}
                                        </p>
                                    </article>
                                }
                            }).collect_view().into_any()
                        }}
                    </div>
                }.into_any())
                right_detail=std::sync::Arc::new(move || {
                    let found = selected_id.get().and_then(|id| items.get().into_iter().find(|r| r.id == id));
                    match found {
                        Some(row) => view! {
                            <div class="qlw-detail-body">
                                <div class="qlw-detail-head">
                                    <strong>{row.id}</strong>
                                    <span class="qlw-num">{row.date}</span>
                                </div>
                                <div class="qlw-calc-strip">
                                    <span class="qlw-calc-pill"><small>"Unit"</small><strong>{row.unit}</strong></span>
                                    <span class="qlw-calc-pill"><small>"Status"</small><strong>{row.status}</strong></span>
                                </div>
                                <p class="qlw-detail-ind-name">{row.category}</p>
                                <p class="qlw-detail-ind-ans">{row.summary}</p>
                            </div>
                        }.into_any(),
                        None => view! {
                            <div class="qlw-detail-empty">
                                <p>"Klik salah satu laporan insiden di tabel kiri untuk melihat detail kronologi & status investigasi."</p>
                            </div>
                        }.into_any(),
                    }
                })
            />

            <ThreeTierModal
                open=modal_open
                title=Signal::derive(|| "Formulir Pelaporan Insiden Keselamatan Pasien (IKP)".to_string())
                subtitle=Signal::derive(|| "Pelaporan rahasia non-punitif sesuai standar PMKP RSUD SSMA".to_string())
                on_close=Callback::new(move |_| {
                    set_modal_open.set(false);
                    set_reload_tick.update(|t| *t += 1);
                })
            >
                <crate::incident_form::IncidentForm/>
            </ThreeTierModal>
        </div>
    }
}

#[component]
pub fn SafetyWorkspace(
    section: String,
    #[prop(default = false)] is_superadmin: bool,
    #[prop(default = String::new())] api_origin: String,
    #[prop(default = String::new())] auth_token: String,
    #[prop(default = String::new())] default_unit: String,
    #[prop(default = false)] production: bool,
    #[prop(optional)] selected_year: Option<ReadSignal<String>>,
    #[prop(optional)] refresh_tick: Option<ReadSignal<u64>>,
) -> impl IntoView {
    match section.as_str() {
        "investigation" => view! {
            <Investigation
                api_origin=api_origin
                auth_token=auth_token
                refresh_tick=refresh_tick
            />
        }
        .into_any(),
        "fmea-reactive" => {
            view! { <FmeaWorkspace reactive=true production=production/> }.into_any()
        }
        "culture" | "survey" | "responses" => {
            let yr_sig = selected_year.unwrap_or_else(|| {
                let (s, _) = signal("2026".to_string());
                s
            });
            let origin_h = api_origin.clone();
            let token_h = auth_token.clone();
            view! {
                <SafetyCultureWorkspace
                    is_superadmin=is_superadmin
                    api_origin=api_origin
                    auth_token=auth_token
                    default_unit=default_unit
                />
                {production.then(|| view! {
                    <crate::platform_engines_ui::SafetyHsopsc12Panel
                        api_origin=origin_h
                        auth_token=token_h
                        selected_year=yr_sig
                    />
                })}
            }
            .into_any()
        }
        _ => {
            let origin_q = api_origin.clone();
            let token_q = auth_token.clone();
            view! {
                <SafetyIncidentSplitWorkspace
                    api_origin=api_origin
                    auth_token=auth_token
                    selected_year=selected_year
                    refresh_tick=refresh_tick
                />
                {production.then(|| view! {
                    <crate::platform_engines_ui::SafetyQrTriagePanel
                        api_origin=origin_q
                        auth_token=token_q
                    />
                })}
            }
            .into_any()
        }
    }
}
