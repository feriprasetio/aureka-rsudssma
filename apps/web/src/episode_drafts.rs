//! Staff-only drafts. Clinical text stays in component memory until explicit save.
//! The metadata catalog cannot itself grant access to the editor.
use crate::logbook::{record_table, register_status};
use aureka_engine::{episode, logbook_form, native_session::Login};
use leptos::prelude::*;
use serde_json::{Value, json};
use std::sync::Arc;

type Session = RwSignal<Option<Login>>;
const UNAVAILABLE: &str = "Draf belum dapat diakses. Periksa koneksi dan coba lagi.";
const DENIED: &str = "Akses draf ditolak. Periksa sesi dan unit Anda.";
fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}
fn diagnosis(fields: &Value) -> &str {
    episode::DIAGNOSIS
        .iter()
        .find_map(|key| fields[*key].as_str())
        .unwrap_or_default()
}
fn remove_inactive(profiles: &[Value], fields: &Value, answers: &mut Value) {
    let dx = diagnosis(fields);
    if let Some(map) = answers.as_object_mut() {
        for p in profiles {
            if !logbook_form::applicable(text(&p["indicator_type"]), dx) {
                map.remove(text(&p["code"]));
            }
        }
    }
}

async fn call(
    login: Session,
    room: u32,
    year: i32,
    save: Option<Value>,
) -> Result<Value, &'static str> {
    let session = login
        .try_get_untracked()
        .flatten()
        .filter(|s| s.valid() && !s.session.must_change_password)
        .ok_or(DENIED)?;
    let origin = crate::native_session_client::managed_google_api().ok_or(UNAVAILABLE)?;
    let body = json!({"room":room,"profile_year":year,"save":save});
    if body.to_string().len() > episode::MAX_BODY_BYTES {
        return Err("Draf melebihi 32 KiB. Ringkas isian teks sebelum menyimpan kembali.");
    }
    let controller = web_sys::AbortController::new().map_err(|_| UNAVAILABLE)?;
    let signal = controller.signal();
    let timer = leptos::leptos_dom::helpers::set_timeout_with_handle(
        move || controller.abort(),
        std::time::Duration::from_secs(25),
    )
    .map_err(|_| UNAVAILABLE)?;
    let result=async{
        let response=gloo_net::http::Request::post(&format!("{origin}{}",episode::PATH))
            .mode(web_sys::RequestMode::Cors).credentials(web_sys::RequestCredentials::Omit)
            .redirect(web_sys::RequestRedirect::Error).cache(web_sys::RequestCache::NoStore)
            .abort_signal(Some(&signal)).header("Authorization",&format!("Bearer {}",session.access_token))
            .json(&body).map_err(|_|UNAVAILABLE)?.send().await.map_err(|_|UNAVAILABLE)?;
        match response.status(){
            200=>{
                let value:Value=response.json().await.map_err(|_|UNAVAILABLE)?;
                if value["room"]!=room || value["status"]!=200 {return Err(UNAVAILABLE)}
                Ok(value)
            }
            401|403=>Err(DENIED),
            409=>Err("Versi draf atau profil sudah berubah. Buka kembali daftar untuk memeriksa versi terbaru."),
            400=>Err("Periksa isian dan pilihan indikator."),
            429=>Err("Terlalu banyak permintaan. Coba lagi sebentar."),
            _=>Err(UNAVAILABLE)
        }
    }.await;
    timer.clear();
    if !login.try_get_untracked().flatten().is_some_and(|s| {
        s.valid()
            && !s.session.must_change_password
            && s.access_token == session.access_token
            && s.session.user_id == session.session.user_id
            && s.session.role_code == session.session.role_code
            && s.session.primary_room_id == session.session.primary_room_id
    }) {
        return Err(DENIED);
    }
    result
}
#[component]
pub fn EpisodeDrafts(
    login: Session,
    room: u32,
    #[prop(default = 2027)] year: i32,
    locked: RwSignal<bool>,
    headers: Vec<String>,
    title: String,
) -> impl IntoView {
    let data = RwSignal::new(None::<Arc<Value>>);
    let message = RwSignal::new("");
    let busy = RwSignal::new(false);
    let selected = RwSignal::new(None::<Value>);
    let load = move || {
        if busy.get_untracked() {
            return;
        }
        locked.set(true);
        busy.set(true);
        message.set("Memeriksa akses draf…");
        data.set(None);
        selected.set(None);
        leptos::task::spawn_local(async move {
            let result = call(login, room, year, None).await;
            if busy.try_set(false).is_some() {
                return;
            }
            let _ = locked.try_set(false);
            match result {
                Ok(v)
                    if text(&v["catalog"]).len() == 64
                        && text(&v["id"]).len() == 36
                        && v["drafts"].as_array().is_some_and(|ds| {
                            ds.len() <= 10
                                && ds.iter().all(|d| {
                                    d["fields"].is_object()
                                        && d["answers"].is_object()
                                        && d["revision"]
                                            .as_u64()
                                            .is_some_and(|n| n > 0 && n <= i32::MAX as u64)
                                        && text(&d["id"]).len() == 36
                                        && text(&d["catalog"]).len() == 64
                                })
                        })
                        && v["profiles"].as_array().is_some_and(|ps| {
                            (1..=64).contains(&ps.len())
                                && ps.iter().all(|p| {
                                    serde_json::from_value::<logbook_form::Grain>(
                                        p["measurement_grain"].clone(),
                                    )
                                    .is_ok()
                                        && text(&p["code"]).starts_with(&format!("{room}."))
                                        && !logbook_form::choices(p, &[]).is_empty()
                                })
                        }) =>
                {
                    let _ = message.try_set("");
                    let _ = data.try_set(Some(Arc::new(v)));
                }
                Err(e) => {
                    let _ = message.try_set(e);
                }
                _ => {
                    let _ = message.try_set(UNAVAILABLE);
                }
            }
        });
    };
    let today_fallback = format!("{year}-01-01");
    view! {<section class="episode-drafts" aria-label="Draf logbook">
        {move||{
            let Some(state)=data.get() else{return view!{
                {register_status(&headers,&title,"Buka draf untuk membaca catatan Anda di unit ini.")}
                <button type="button" disabled=move||busy.get() on:click=move|_|load()>"Buka draf logbook"</button>}.into_any()};
            if let Some(record)=selected.get(){
                return view!{<DraftForm login=login room=room year=year state=state record=record close=Callback::new(move|()|load())/>}.into_any()
            }
            let new=json!({"id":state["id"],"revision":0,"fields":{},"answers":{}});
            let records = state["drafts"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            let grid=if records.is_empty(){
                register_status(&headers,&title,"Belum ada draf.").into_any()
            }else{
                let drafts=records.iter().enumerate().map(|(i,d)|{
                    let current=d["catalog"]==state["catalog"];
                    let today_ref = today_fallback.clone();
                    let cells=headers.iter().map(|key|{
                        if key=="Tindakan" {
                            let record=d.clone();
                            let label=format!("Buka versi {}",d["revision"]);
                            return view!{<td><button type="button" disabled=!current on:click=move|_|{locked.set(true);selected.set(Some(record.clone()));}>{label}</button></td>}.into_any()
                        }
                        let value=match key.as_str() {
                            "No."=>(i+1).to_string(),
                            "Indikator terisi" | "Pengukuran terisi"=>d["answers"].as_object().map_or(0, |o| o.len()).to_string(),
                            "Status"=>if current{"Draf"}else{"Profil berubah"}.to_owned(),
                            _=>{
                                let stored = text(&d["fields"][key.as_str()]).to_owned();
                                if stored.is_empty() {
                                    aureka_engine::logbook_layout::computed_display(room, key, &d["fields"], &today_ref).unwrap_or_default()
                                } else {
                                    stored
                                }
                            }
                        };
                        view!{<td>{if value.is_empty(){"—".to_owned()}else{value}}</td>}.into_any()
                    }).collect_view();
                    view!{<tr>{cells}</tr>}
                }).collect_view();
                record_table(&headers,&title,drafts).into_any()
            };
            view!{<button class="episode-primary" type="button" on:click=move|_|{locked.set(true);selected.set(Some(new.clone()));}>"Tambah catatan logbook"</button>
                <p>{format!("Draf saya ({year}) · 10 terakhir di unit ini")}</p>
                {grid}}.into_any()
        }}
        <span role="status">{move||message.get()}</span>
    </section>}
}

#[component]
fn DraftForm(
    login: Session,
    room: u32,
    year: i32,
    state: Arc<Value>,
    record: Value,
    close: Callback<()>,
) -> impl IntoView {
    let fields = RwSignal::new(record["fields"].clone());
    let answers = RwSignal::new(record["answers"].clone());
    let revision = RwSignal::new(record["revision"].as_u64().unwrap_or_default());
    let message = RwSignal::new(String::new());
    let invalid = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let dirty = RwSignal::new(false);
    let confirm = RwSignal::new(false);
    let changed = move || {
        dirty.set(true);
        confirm.set(false);
        invalid.set(String::new());
        message.set(String::new());
    };
    let schema: Value = serde_json::from_str(episode::LAYOUTS).unwrap_or_default();
    let room_fields = schema[room.to_string()]["fields"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let req_fields = episode::required_fields(room);
    let profiles = state["profiles"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let today_default = format!("{year}-01-01");
    let inputs=room_fields.iter().map(|v|{
        let name=text(&v[0]).to_owned();
        let kind=text(&v[1]).to_owned();
        let value=text(&record["fields"][&name]).to_owned();
        let required=req_fields.contains(&name.as_str());
        if kind == "computed" {
            let computed_name = name.clone();
            let today_ref = today_default.clone();
            let live_val = move || {
                fields.with(|f| {
                    aureka_engine::logbook_layout::computed_display(room, &computed_name, f, &today_ref)
                        .unwrap_or_else(|| "—".to_string())
                })
            };
            return view!{<label><span>{name}{" (Otomatis)"}</span><input type="text" readonly prop:value=live_val/></label>}.into_any();
        }
        let key=name.clone();
        let check_dx = episode::DIAGNOSIS.contains(&name.as_str());
        let catalog = state.clone();
        let update=move|s:String|{
            fields.update(|f|f[&key]=json!(s));
            changed();
            if check_dx {
                fields.with_untracked(|f|answers.update(|a| {
                    let before = a.as_object().map_or(0, |o| o.len());
                    if let Some(profs) = catalog["profiles"].as_array() {
                        remove_inactive(profs, f, a);
                    }
                    if a.as_object().map_or(0, |o| o.len()) < before {
                        message.set("Jawaban yang tidak berlaku untuk diagnosis ini telah dihapus.".into());
                    }
                }));
            }
        };
        let field = name.clone();
        let has_error = move || invalid.with(|k| *k == field).then_some("true");
        let control=if kind=="select"{
            let opts = episode::field_options(room, &name);
            if opts.is_empty() {
                view!{<input type="text" aria-invalid=has_error prop:value=value required=required autocomplete="off" on:input=move|ev|update(event_target_value(&ev))/>}.into_any()
            } else {
                let placeholder = format!("Pilih {name}");
                view!{<select aria-invalid=has_error required=required on:change=move|ev|update(event_target_value(&ev))>
                    <option value="">{placeholder}</option>
                    {opts.into_iter().map(|opt|{
                        let sel = opt == value;
                        let opt_val = opt.clone();
                        view!{<option value=opt_val selected=sel>{opt}</option>}
                    }).collect_view()}
                </select>}.into_any()
            }
        }else if kind=="textarea"{
            view!{<textarea aria-invalid=has_error prop:value=value required=required autocomplete="off" on:input=move|ev|update(event_target_value(&ev))></textarea>}.into_any()
        }else{
            view!{<input type=kind aria-invalid=has_error prop:value=value required=required autocomplete="off" on:input=move|ev|update(event_target_value(&ev))/>}.into_any()
        };
        view!{<label><span>{name}{required.then_some(" *")}</span>{control}</label>}.into_any()
    }).collect_view();
    let selectors=profiles.iter().map(|p|{
        let code=text(&p["code"]).to_owned();
        let title=format!("{} · {}",code,text(&p["title"]));
        let category=text(&p["indicator_type"]).to_owned();
        if p["input_mode"]=="free_text_event" {
            let original=record["answers"][&code].clone();
            let watch=code.clone();
            let event=Memo::new(move |_|answers.with(|a|a[&watch]["code"].as_i64()));
            let key=code.clone();
            let entry=code.clone();
            let read=code.clone();
            return view!{<div class="stock-observation" hidden=move||!fields.with(|f|logbook_form::applicable(&category,diagnosis(f)))><strong>{title}</strong>
                <label>"Hasil pengamatan stok"
                <select prop:value=move||match event.get(){Some(1)=>"none",Some(3)=>"event",_=>""} on:change=move|ev|{
                    let stock=event_target_value(&ev);
                    answers.update(|a|match stock.as_str(){
                        "none"=>a[&key]=json!({"answer":"Tidak terjadi kekosongan obat","code":1,"free_text":""}),
                        "event"=>a[&key]=json!({"answer":"Terjadi kekosongan obat","code":3,"free_text":""}),
                        _=>{if let Some(obj) = a.as_object_mut() { obj.remove(&key); }}
                    });changed();
                }>
                    <option value="">"Belum diamati"</option>
                    <option value="none" selected=original["code"]==1>"Tidak terjadi kekosongan"</option>
                    <option value="event" selected=original["code"]==3>"Terjadi kekosongan"</option>
                </select></label>
                <label>"Nama obat yang tidak tersedia"
                <input autocomplete="off" type="text" placeholder="Wajib jika terjadi kekosongan" disabled=move||event.get()!=Some(3) required=move||event.get()==Some(3)
                  prop:value=move||answers.with(|v|text(&v[&read]["free_text"]).to_owned())
                  on:input=move|ev|{answers.update(|v|v[&entry]["free_text"]=json!(event_target_value(&ev)));changed();}/>
                </label></div>}.into_any()
        }
        let options=logbook_form::choices(p,&[]);
        let selected=logbook_form::selected(&options,&record["answers"][&code]);
        let watch=code.clone();
        let options=Arc::new(options);
        let current=options.clone();
        let selection=move||answers.with(|a|logbook_form::selected(&current,&a[&watch]).map(|i|i.to_string()).unwrap_or_default());
        let choices=options.iter().enumerate().map(|(i,c)|view!{<option value=i.to_string() selected=selected==Some(i)>{c.label.clone()}</option>}).collect_view();
        view!{<label hidden=move||!fields.with(|f|logbook_form::applicable(&category,diagnosis(f)))>
            {title}
            <select prop:value=selection on:change=move|ev|{
                let value=event_target_value(&ev).parse::<usize>().ok().and_then(|i|options.get(i));
                answers.update(|a|{if let Some(c)=value{a[&code]=json!({"answer":c.answer,"code":c.code})}else if let Some(obj)=a.as_object_mut(){obj.remove(&code);}});
                changed();
            }><option value="">"Belum dinilai"</option>{choices}</select>
        </label>}.into_any()
    }).collect_view();
    let computed_names: Vec<String> = room_fields
        .iter()
        .filter(|v| v[1] == "computed")
        .map(|v| text(&v[0]).to_owned())
        .collect();
    let save = move || {
        if busy.get_untracked() || !dirty.get_untracked() {
            return;
        }
        let mut values = fields.get_untracked();
        let today_ref = format!("{year}-01-01");
        if let Some(obj) = values.as_object_mut() {
            let snapshot = Value::Object(obj.clone());
            for cname in &computed_names {
                if let Some(calc) = aureka_engine::logbook_layout::computed_display(
                    room, cname, &snapshot, &today_ref,
                ) {
                    obj.insert(cname.clone(), json!(calc));
                }
            }
        }
        let mut active = answers.get_untracked();
        let profs = state["profiles"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        remove_inactive(profs, &values, &mut active);
        if profs.iter().any(|p| {
            let answer = &active[text(&p["code"])];
            p["input_mode"] == "free_text_event"
                && answer["code"] == 3
                && text(&answer["free_text"]).trim().is_empty()
        }) {
            message.set("Isi nama obat yang tidak tersedia.".into());
            return;
        }
        let version = revision.get_untracked();
        let payload = json!({"id":record["id"],"catalog":state["catalog"],"revision":version,"fields":values,"answers":active});
        let Ok(request) = serde_json::from_value::<episode::Request>(
            json!({"room":room,"profile_year":year,"save":payload}),
        ) else {
            message.set("Periksa isian dan pilihan indikator.".into());
            return;
        };
        if let Err(error) = request.validate() {
            use episode::Invalid;
            let admission = episode::admission(room).unwrap_or("Tanggal");
            let (field, explanation) = match error {
                Invalid::Required(k) => (k, format!("Isi kolom {k}.")),
                Invalid::Field(k) => (k, format!("Periksa format atau panjang isian {k}.")),
                Invalid::AdmissionYear => {
                    (admission, format!("{admission} harus dalam tahun {year}."))
                }
                Invalid::Chronology("Tanggal Lahir") => (
                    "Tanggal Lahir",
                    format!("Tanggal Lahir tidak boleh setelah {admission}."),
                ),
                Invalid::Chronology(k) => (k, format!("{k} tidak boleh sebelum {admission}.")),
                Invalid::Answer => (
                    "",
                    "Periksa pilihan indikator dan panjang nama obat (maksimal 512 byte).".into(),
                ),
                _ => ("", "Periksa versi draf dan profil unit.".into()),
            };
            invalid.set(field.to_owned());
            message.set(explanation);
            return;
        }
        busy.set(true);
        message.set("Menyimpan draf…".into());
        let id = record["id"].clone();
        leptos::task::spawn_local(async move {
            let result = call(login, room, year, Some(payload)).await;
            let _ = busy.try_set(false);
            match result {
                Ok(v) if v["id"] == id && v["revision"] == version + 1 => {
                    let _ = revision.try_set(version + 1);
                    let _ = dirty.try_set(false);
                    let _ =
                        message.try_set("Draf tersimpan. Belum masuk hasil tervalidasi.".into());
                }
                Err(e) => {
                    let _ = message.try_set(e.into());
                }
                _ => {
                    let _ = message.try_set(UNAVAILABLE.into());
                }
            }
        });
    };
    let save = StoredValue::new(save);
    view! {<fieldset disabled=move||busy.get() on:keydown=move|ev|{
        if (ev.ctrl_key()||ev.meta_key())&&ev.key().eq_ignore_ascii_case("s"){ev.prevent_default();save.with_value(|f|f());}
    }><legend>{format!("Draf logbook · {year}")}</legend>
        <p>"Kolom bertanda * wajib diisi. Draf hanya tersedia untuk pembuatnya."</p>
        <div class="episode-grid">{inputs}</div>
        <h3>"Penilaian indikator"</h3><div class="episode-grid">{selectors}</div>
        <p role="status">{move||message.get()}</p>
        <div class="episode-actions">
            <button type="button" class="episode-primary" disabled=move||!dirty.get() on:click=move|_|save.with_value(|f|f())>"Simpan draf"</button>
            <button type="button" on:click=move|_|{if dirty.get()&&!confirm.get(){confirm.set(true);}else{close.run(())}}>
                {move||if confirm.get(){"Buang perubahan dan kembali"}else{"Kembali ke daftar"}}
            </button>
        </div>
    </fieldset>}
}
