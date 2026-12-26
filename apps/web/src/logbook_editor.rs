//! Categorical episode and activity editor. Only the isolated quality-ci
//! transport is available until a clinical Worker adapter has been approved.
use aureka_engine::logbook_form::{self, Grain};
use gloo_net::http::Request;
use leptos::prelude::*;
use serde_json::{Value, json};
use std::sync::Arc;

const BRIDGE: &str = "/__ci/logbook";

async fn request(body: Option<Value>) -> Option<Value> {
    let req = if body.is_some() {
        Request::post(BRIDGE)
    } else {
        Request::get(BRIDGE)
    }
    .mode(web_sys::RequestMode::SameOrigin)
    .credentials(web_sys::RequestCredentials::Omit)
    .redirect(web_sys::RequestRedirect::Error)
    .cache(web_sys::RequestCache::NoStore);
    let response = match body {
        Some(v) => req.json(&v).ok()?.send().await.ok()?,
        None => req.send().await.ok()?,
    };
    if !response.ok() {
        return None;
    }
    response.json().await.ok()
}

pub fn isolated_editor() -> impl IntoView {
    let location = window().location();
    let enabled = location.hostname().as_deref() == Ok("127.0.0.1")
        && location.protocol().as_deref() == Ok("http:")
        && location.search().as_deref() == Ok("?logbook-ci=1");
    enabled.then(|| {
        let state = RwSignal::new(None);
        leptos::task::spawn_local(async move {
            let _ = state.try_set(Some(
                request(None).await.and_then(Editor::new).map(Arc::new),
            ));
        });
        view! {<section id="episode-ci" class="workspace-form">
           <h2>"Logbook · Pengujian terisolasi"</h2>
           {move||state.get().map(|result|match result{
               Some(editor)=>view!{<Form editor=editor/>}.into_any(),
               None=>view!{<p role="alert">"Form tidak tersedia."</p>}.into_any()
           })}
        </section>}
    })
}

struct Measure {
    profile: Value,
    choices: Vec<logbook_form::Choice>,
}

struct Editor {
    room: u32,
    profile_year: i32,
    grain: Grain,
    layout: Value,
    measures: Vec<Measure>,
    original: Value,
    record_id: Value,
    identity: &'static str,
    date: &'static str,
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default().trim()
}

impl Editor {
    fn new(data: Value) -> Option<Self> {
        let room = u32::try_from(data["room_id"].as_u64()?).ok()?;
        let grain = aureka_engine::episode::room_grain(room)?;
        let date = aureka_engine::episode::admission(room)?;
        let required = aureka_engine::episode::required_fields(room);
        let identity = required
            .iter()
            .copied()
            .find(|k| *k != date)
            .unwrap_or(date);
        let layouts: Value = serde_json::from_str(super::logbook::SCHEMA).ok()?;
        let profiles = data["profiles"].as_array()?;
        let profile_year = data["profile_year"]
            .as_i64()
            .or_else(|| profiles.first().and_then(|p| p["profile_year"].as_i64()))
            .and_then(|y| i32::try_from(y).ok())
            .filter(|y| aureka_engine::episode::SUPPORTED_YEARS.contains(y))?;
        let mut measures = vec![];
        for p in profiles {
            if p["room_id"] != room
                || p["profile_year"].as_i64() != Some(i64::from(profile_year))
                || p["is_active"] != true
                || p["status"] != "published"
                || text(&p["id"]).is_empty()
                || text(&p["code"]).is_empty()
            {
                return None;
            }
            let options = logbook_form::choices(p, &[]);
            if options.is_empty()
                || !logbook_form::show_choices(p, &logbook_form::initial(p), &options)
            {
                return None;
            }
            measures.push(Measure {
                profile: p.clone(),
                choices: options,
            });
        }
        if measures.is_empty() {
            return None;
        }
        let original = data["core_data"].clone();
        if !original.is_object() {
            return None;
        }
        Some(Self {
            room,
            profile_year,
            grain,
            layout: layouts[room.to_string()].clone(),
            measures,
            original,
            record_id: data["record_id"].clone(),
            identity,
            date,
        })
    }

    fn submission(&self, form: &Value, answers: &Value, id: &Value) -> Option<Value> {
        let date = text(&form[self.date]);
        let day = date.get(..10)?;
        let year_prefix = format!("{}-", self.profile_year);
        if text(&form[self.identity]).is_empty()
            || !day.starts_with(&year_prefix)
            || aureka_engine::encounter_trace::history_iso_day(day).is_none()
        {
            return None;
        }
        let diagnosis = aureka_engine::episode::DIAGNOSIS
            .iter()
            .find_map(|k| {
                let s = text(&form[*k]);
                (!s.is_empty()).then_some(s)
            })
            .unwrap_or_default();
        let mut values = json!({});
        let mut observations = vec![];
        for m in &self.measures {
            let p = &m.profile;
            if !logbook_form::applicable(text(&p["indicator_type"]), diagnosis) {
                continue;
            }
            let key = text(&p["code"]);
            let answer = &answers[key];
            let choice = &m.choices[logbook_form::selected(&m.choices, answer)?];
            if !logbook_form::complete(p, answer) || choice.review_required || choice.source_only {
                return None;
            }
            values[key] = answer.clone();
            observations.push(json!({"indicator_id":p["id"],"response_label":answer["answer"],"response_code":answer["code"],"raw_value":answer,"review_status":"not_required"}));
        }
        if observations.is_empty() {
            return None;
        }
        let mut core = self.original.clone();
        let name = text(&form[self.identity]);
        let rm_key = aureka_engine::episode::medical_number(self.room);
        let rm = text(&form[rm_key]);
        for (key,v) in json!({"room_id":self.room,"form_fields":form,"indicator_values":values,"measurement_grain":self.grain,
            "record_date":date,"admission_at":date,"patient_name":name,"medical_record_no":rm,"diagnosis":diagnosis,
            "dpjp":text(&form["DPJP"]),"status":"Final","workflow_status":"Final"}).as_object()?{core[key]=v.clone();}
        Some(
            json!({"record_id":id,"payload":{"room_id":self.room,"profile_year":self.profile_year,"measurement_grain":self.grain,"record_date":day,
            "subject_key":rm,"core_data":core,"subject_json":core,"status":"ready","review_required":false},"responses":observations}),
        )
    }
}

#[component]
fn Form(editor: Arc<Editor>) -> impl IntoView {
    let fields = RwSignal::new(
        editor
            .original
            .get("form_fields")
            .cloned()
            .unwrap_or(json!({})),
    );
    let answers = RwSignal::new(
        editor
            .original
            .get("indicator_values")
            .cloned()
            .unwrap_or(json!({})),
    );
    let id = RwSignal::new(editor.record_id.clone());
    let busy = RwSignal::new(false);
    let message = RwSignal::new("");
    let room = editor.room;
    let today_default = format!("{}-01-01", editor.profile_year);
    let inputs=editor.layout["fields"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().map(|f|{
        let key=text(&f[0]).to_owned();
        let value=text(&fields.get_untracked()[&key]).to_owned();
        let kind=text(&f[1]).to_owned();
        let label=key.clone();
        if kind == "computed" {
            let cname = key.clone();
            let tref = today_default.clone();
            return view!{<label>{format!("{label} (Otomatis)")}<input type="text" readonly prop:value=move||fields.with(|d|aureka_engine::logbook_layout::computed_display(room, &cname, d, &tref).unwrap_or_else(||"—".into()))/></label>}.into_any();
        }
        if kind == "select" {
            let opts = aureka_engine::episode::field_options(room, &key);
            if !opts.is_empty() {
                return view!{<label>{label}<select on:change=move|ev|{
                    fields.update(|data|data[&key]=json!(event_target_value(&ev)));
                    message.set("");
                }><option value="">"Pilih"</option>{opts.into_iter().map(|o|{let sel=o==value;let o_val=o.clone();view!{<option value=o_val selected=sel>{o}</option>}}).collect_view()}</select></label>}.into_any();
            }
        }
        view!{<label>{label}<input type=kind prop:value=value autocomplete="off" on:input=move|ev|{
            fields.update(|data|data[&key]=json!(event_target_value(&ev)));
            message.set("");
        }/></label>}.into_any()
    }).collect_view();
    let selects=editor.measures.iter().map(|m|{
        let key=text(&m.profile["code"]).to_owned();
        let title=format!("{} · {}",key,text(&m.profile["title"]));
        let category=text(&m.profile["indicator_type"]).to_owned();
        let selected=logbook_form::selected(&m.choices,&answers.get_untracked()[&key]);
        let choices=m.choices.iter().enumerate().map(|(i,c)|view!{<option value=i.to_string() selected=selected.is_some_and(|index|index==i)>{c.label.clone()}</option>}).collect_view();
        let values=m.choices.iter().map(|c|json!({"answer":c.answer,"code":c.code})).collect::<Vec<_>>();
        view!{<label hidden=move||!fields.with(|data|{
            let dx = aureka_engine::episode::DIAGNOSIS.iter().find_map(|k|{let s=text(&data[*k]);(!s.is_empty()).then_some(s)}).unwrap_or_default();
            logbook_form::applicable(&category,dx)
        })>{title}
            <select on:change=move|ev|{
                let value=event_target_value(&ev).parse::<usize>().ok().and_then(|i|values.get(i)).cloned().unwrap_or(Value::Null);
                answers.update(|data|data[&key]=value);
                message.set("");
            }><option value="">"Pilih jawaban"</option>{choices}</select>
        </label>}
    }).collect_view();
    let method = super::logbook::label(editor.grain);
    view! {
        <fieldset disabled=move||busy.get()><legend>{method}</legend>
            <div class="portal-grid">{inputs}</div>
            <h3>"Penilaian Indikator Mutu"</h3>{selects}
            <button type="button" on:click=move|_|{
                if busy.get_untracked(){return}
                let record=id.get_untracked();
                let Some(body)=editor.submission(&fields.get_untracked(),&answers.get_untracked(),&record)else{
                    message.set("Lengkapi isian wajib dan penilaian indikator.");
                    return
                };
                busy.set(true);
                message.set("Menyimpan…");
                leptos::task::spawn_local(async move{
                    let response=request(Some(body)).await;
                    if let Some(value)=response.and_then(|r|r.get("record_id").cloned()).filter(|v|!text(v).is_empty()&&(record.is_null()||record==*v)){
                       let _=id.try_set(value);
                       let _=message.try_set("Catatan tersimpan.");
                    }else{
                       let _=message.try_set("Gagal menyimpan. Isian tetap tersedia.");
                    }
                    let _=busy.try_set(false);
                });
            }>"Simpan laporan"</button>
        </fieldset>
        <p role="status">{move||message.get()}</p>
    }
}
