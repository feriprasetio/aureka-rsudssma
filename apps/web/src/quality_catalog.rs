//! Reference data only. Measurements stay on the device and never enter a register.
use aureka_engine::{indicator, spm};
use serde_json::{Value, json};

const INVALID: &str = "Katalog tidak lengkap. Muat ulang untuk mencoba lagi.";

fn parse(body: &str) -> Result<Value, &'static str> {
    if body.len() > 2_097_152 {
        return Err(INVALID);
    }
    let data: Value = serde_json::from_str(body).map_err(|_| INVALID)?;
    for (key, field) in [
        ("rooms", "name"),
        ("profiles", "title"),
        ("spm", "title"),
        ("mappings", "source_header"),
    ] {
        let rows = data[key].as_array().ok_or(INVALID)?;
        if rows.len() > 5000
            || rows.iter().any(|row| {
                text(row, field).trim().is_empty()
                    || (key != "rooms"
                        && !matches!(row["profile_year"].as_i64(), Some(2000..=2099)))
            })
        {
            return Err(INVALID);
        }
    }
    Ok(data)
}

fn text<'a>(row: &'a Value, key: &str) -> &'a str {
    row[key].as_str().unwrap_or_default()
}

fn inputs(row: &Value) -> Option<(&'static str, &'static str)> {
    match text(row, "source_mode") {
        "" if row["version"].is_number() => Some(("Capaian", "")),
        "standalone" => match text(&row["calculation_config"], "method") {
            "manual_value" => Some(("Nilai", "")),
            "score_to_percent" => Some(("Skor rata-rata", "Jumlah responden")),
            "ratio" | "time_average" | "no_event_rate" => Some(("Pembilang", "Penyebut")),
            _ => None,
        },
        _ => None,
    }
}

fn evaluate(row: &Value, a: &str, b: &str) -> String {
    let Some((_, second)) = inputs(row) else {
        return String::new();
    };
    if a.is_empty() || (!second.is_empty() && b.is_empty()) {
        return String::new();
    }
    let number = |s: &str| {
        s.trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n >= 0.)
    };
    let invalid = "Periksa nilai dan batas pengukuran.";
    let Some(first) = number(a) else {
        return invalid.into();
    };
    let (result, met) = if row["version"].is_number() {
        (first, indicator::compare_target(row, Some(first), "="))
    } else {
        let input = if second.is_empty() {
            json!({"value":first})
        } else {
            let Some(d) = number(b).filter(|d| *d > 0.) else {
                return "Penyebut atau jumlah responden harus lebih dari nol.".into();
            };
            if text(&row["calculation_config"], "method") == "score_to_percent" {
                if d.fract() != 0. {
                    return "Jumlah responden harus bulat.".into();
                }
                json!({"score_mean":first,"respondents":d})
            } else {
                json!({"numerator":first,"denominator":d})
            }
        };
        let totals = spm::calculate_month(row, &input, &Value::Null, 1).totals;
        let Some(value) = totals.value else {
            return invalid.into();
        };
        (value, totals.target_met)
    };
    let status = match met {
        Some(true) => "Target tercapai",
        Some(false) => "Target belum tercapai",
        None => "Target belum ditetapkan",
    };
    format!(
        "{} {} · {status}",
        result.to_string().replace('.', ","),
        text(row, "unit_of_measure")
    )
}

// The 2026 pharmacy workbook records unlabelled items. Keep this separate
// from the generic target checker, which expects a final achievement value.
fn high_alert_profile(row: &Value) -> bool {
    row["profile_year"] == 2026
        && row["code"] == "5.3"
        && row["measurement_grain"] == "daily_metric"
        && row["version"].is_number()
        && text(row, "source_mode").is_empty()
        && text(row, "title").to_lowercase().contains("high alert")
}
fn high_alert_summary(values: [&str; 4]) -> String {
    use aureka_engine::pharmacy::{Metric, high_alert};
    let mut result = Metric::default();
    for (i, pair) in values.as_chunks::<2>().0.iter().enumerate() {
        let service = ["Rawat Jalan", "Rawat Inap"][i];
        if pair.iter().all(|n| n.trim().is_empty()) {
            continue;
        }
        let count = |s: &str| s.trim().parse::<u32>().ok().map(f64::from);
        let Some((numerator, denominator)) = high_alert(count(pair[0]), count(pair[1])) else {
            return format!(
                "{service} • Isi kedua jumlah dengan bilangan bulat. Total harus positif dan jumlah tanpa label tidak boleh melebihi total."
            );
        };
        result = result.combined(Metric {
            numerator,
            denominator,
            noncompliant: denominator - numerator,
            observations: 1,
            rate: None,
        });
    }
    result
        .rate
        .map(|rate| {
            format!(
                "Berlabel {} dari {} • Kepatuhan {}%",
                result.numerator,
                result.denominator,
                format!("{rate:.2}").replace('.', ",")
            )
        })
        .unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
pub use ui::QualityCatalog;

#[cfg(target_arch = "wasm32")]
mod ui {
    use super::*;
    use leptos::prelude::*;
    use std::{collections::BTreeSet, sync::Arc};
    type Login = aureka_engine::native_session::Login;
    const OFFLINE: &str = "Katalog belum dapat dimuat. Periksa koneksi Anda.";
    const DENIED: &str = "Sesi tidak aktif atau akses ditolak. Masuk kembali.";

    async fn fetch(token: &str) -> Result<Value, &'static str> {
        let origin = crate::native_session_client::managed_google_api().ok_or(OFFLINE)?;
        let controller = web_sys::AbortController::new().map_err(|_| OFFLINE)?;
        let signal = controller.signal();
        let timer = leptos::leptos_dom::helpers::set_timeout_with_handle(
            move || controller.abort(),
            std::time::Duration::from_secs(20),
        )
        .map_err(|_| OFFLINE)?;
        let result = async {
            let response =
                gloo_net::http::Request::post(&format!("{origin}/api/v1/quality/catalog"))
                    .abort_signal(Some(&signal))
                    .credentials(web_sys::RequestCredentials::Omit)
                    .cache(web_sys::RequestCache::NoStore)
                    .mode(web_sys::RequestMode::Cors)
                    .redirect(web_sys::RequestRedirect::Error)
                    .header("Authorization", &format!("Bearer {token}"))
                    .send()
                    .await
                    .map_err(|_| OFFLINE)?;
            match response.status() {
                200 => parse(&response.text().await.map_err(|_| OFFLINE)?),
                401 | 403 => Err(DENIED),
                _ => Err(OFFLINE),
            }
        }
        .await;
        timer.clear();
        result
    }

    #[component]
    pub fn QualityCatalog(
        login: RwSignal<Option<Login>>,
        section: String,
        reader: bool,
    ) -> impl IntoView {
        let data = RwSignal::new(None::<Result<Arc<Value>, &'static str>>);
        let refresh = RwSignal::new(0u32);
        let generation = RwSignal::new(0u32);
        Effect::new(move |_| {
            refresh.track();
            let ticket = generation.get_untracked().wrapping_add(1);
            generation.set(ticket);
            data.set(None);
            let Some(session) = login
                .get()
                .filter(|s| s.valid() && !s.session.must_change_password)
            else {
                data.set(Some(Err(DENIED)));
                return;
            };
            wasm_bindgen_futures::spawn_local(async move {
                let result = fetch(&session.access_token).await;
                if generation.try_get_untracked() == Some(ticket)
                    && login.try_get_untracked().flatten().is_some_and(|v| {
                        v.valid()
                            && !v.session.must_change_password
                            && v.access_token == session.access_token
                            && v.session.user_id == session.session.user_id
                            && v.session.primary_room_id == session.session.primary_room_id
                            && v.session.role_code == session.session.role_code
                    })
                {
                    data.set(Some(result.map(Arc::new)));
                }
            });
        });
        view! {
            <section id="quality-catalog" aria-label="Katalog mutu">
            {move || match data.get(){
                None=>view!{<p role="status">"Memuat indikator…"</p>}.into_any(),
                Some(Err(msg))=>view!{<p role="alert">{msg}</p><button type="button" on:click=move |_|refresh.update(|n|*n+=1)>"Coba lagi"</button>}.into_any(),
                Some(Ok(value))=>{
                    let reports=reader && value["reports_enabled"]==true;
                    let profile=section=="profile-indicators";
                    view!{
                        <Directory data=value section=section.clone()/>
                        {reports.then(||view!{<crate::quality_aggregate::HostedQualityReader login=login profile_only=profile/>})}
                    }.into_any()
                }
            }}
            </section>
        }
    }

    #[component]
    fn Directory(data: Arc<Value>, section: String) -> impl IntoView {
        let spm = section == "spm";
        let mapping = section == "audit-indicators"
            && data["mappings"].as_array().is_some_and(|a| !a.is_empty());
        let category = section == "result-category";
        let (key, heading, group) = if spm {
            ("spm", "Standar Pelayanan Minimal", "group_name")
        } else if mapping {
            ("mappings", "Pemetaan kolom Excel", "")
        } else if category {
            ("profiles", "Kategori indikator", "category")
        } else {
            ("profiles", "Indikator aktif", "indicator_type")
        };
        let rows = data[key].as_array().expect("validated");
        let mut units = BTreeSet::new();
        if !spm && !mapping {
            for r in data["rooms"].as_array().expect("validated") {
                units.insert(text(r, "name").to_owned());
            }
        }
        let mut groups = BTreeSet::new();
        let mut years = BTreeSet::new();
        let index = rows
            .iter()
            .map(|row| {
                let unit = text(row, "room");
                if !unit.is_empty() {
                    units.insert(unit.to_owned());
                }
                let kind = text(row, group);
                if !kind.is_empty() {
                    groups.insert(kind.to_owned());
                }
                years.insert(row["profile_year"].to_string());
                [
                    "room",
                    "unit_name",
                    "code",
                    "title",
                    "category",
                    "indicator_type",
                    "group_name",
                    "source_header",
                    "target_label",
                ]
                .map(|k| text(row, k))
                .join(" ")
                .to_lowercase()
            })
            .collect::<Vec<_>>();
        let unit = RwSignal::new(String::new());
        let kind = RwSignal::new(String::new());
        let year = RwSignal::new(String::new());
        let query = RwSignal::new(String::new());
        let page = RwSignal::new(0usize);
        let filter = move |label: &'static str, options: BTreeSet<String>, v: RwSignal<String>| {
            (!options.is_empty()).then(||view!{
                <label>{label}<select on:change=move|ev|{v.set(event_target_value(&ev));page.set(0)}>
                    <option value="">"Semua"</option>
                    {options.into_iter().map(|s|view!{<option value=s.clone()>{s.clone()}</option>}).collect_view()}
                </select></label>
            })
        };
        let year_view = if years.len() > 1 {
            filter("Tahun", years, year)
        } else {
            None
        };
        let total = rows.len();
        let unit_count = units.len();
        let options = filter("Unit", units, unit);
        let group_options = filter(
            if spm {
                "Kelompok"
            } else if category {
                "Kategori"
            } else {
                "Jenis"
            },
            groups,
            kind,
        );
        const SIZE: usize = 10;
        let source = data.clone();
        let matches = Memo::new(move |_| {
            let q = query.get().trim().to_lowercase();
            let u = unit.get();
            let k = kind.get();
            let y = year.get().parse::<i64>().ok();
            source[key]
                .as_array()
                .expect("validated")
                .iter()
                .enumerate()
                .filter_map(|(i, row)| {
                    ((u.is_empty() || text(row, "room") == u)
                        && (k.is_empty() || text(row, group) == k)
                        && y.is_none_or(|year| row["profile_year"] == year)
                        && index[i].contains(&q))
                    .then_some(i)
                })
                .collect::<Vec<_>>()
        });
        view! {
            <h2>{heading}</h2>
            <div class="qc-filters">
                <label>"Cari"<input type="search" maxlength="120" placeholder=if mapping{"Nama kolom"}else{"Kode, nama, atau unit"}
                  on:input=move|ev|{query.set(event_target_value(&ev));page.set(0)} /></label>
                {options}{group_options}{year_view}
            </div>
            <p role="status">{move||format!("{} dari {total}",matches.with(Vec::len))}{(unit_count>0).then(||format!(" · {unit_count} unit"))}</p>
            {move ||{
                let start=page.get()*SIZE;
                let items=matches.get();
                let count=items.len();
                let rows=data[key].as_array().expect("validated");
                view!{
                    {(count==0).then(||view!{<p>"Tidak ada hasil untuk pilihan ini."</p>})}
                    {items.into_iter().skip(start).take(SIZE).map(|i|{
                        let row=rows[i].clone();
                        if mapping {
                            view!{<div class="qc-mapping"><strong>{text(&row,"source_header").to_owned()}" (kemunculan ke-"{row["occurrence"].to_string()}")"</strong>
                              <span>{text(&row,"target_label").to_owned()}</span><small>{text(&row,"room").to_owned()}" · "{row["profile_year"].to_string()}</small></div>}.into_any()
                        }else{view!{<Indicator row=row spm=spm/>}.into_any()}
                    }).collect_view()}
                    {(count>SIZE).then(||view!{<nav aria-label="Halaman katalog">
                        <button type="button" disabled={start==0} on:click=move |_|page.update(|v|*v=v.saturating_sub(1))>"Sebelumnya"</button>
                        <span>{format!("{} / {}",start/SIZE+1,count.div_ceil(SIZE))}</span>
                        <button type="button" disabled={start+SIZE>=count} on:click=move |_|page.update(|v|*v+=1)>"Berikutnya"</button>
                    </nav>})}
                }
            }}
        }
    }

    #[component]
    fn HighAlert() -> impl IntoView {
        let values = RwSignal::new([String::new(), String::new(), String::new(), String::new()]);
        let streams=["Rawat Jalan","Rawat Inap"].into_iter().enumerate().map(|(i,service)|{
            let fields=["Sediaan High Alert tidak berlabel","Total sediaan High Alert yang diperiksa"].into_iter().enumerate().map(|(j,label)|{
                view!{<label>{label}<input inputmode="numeric" maxlength="10"
                    on:input=move |ev| values.update(|v|v[2*i+j]=event_target_value(&ev)) /></label>}
            }).collect_view();
            view!{<fieldset><legend>{service}</legend><div class="qc-filters">{fields}</div></fieldset>}
        }).collect_view();
        view! {<section class="qc-high-alert" aria-label="Simulasi High Alert">
           <h4>"Simulasi kepatuhan pelabelan"</h4>
           <p>"Isi satu atau kedua layanan. Persentase dihitung dari jumlah gabungan. Data tidak disimpan."</p>
           {streams}
           <output>{move||values.with(|v|high_alert_summary(v.each_ref().map(String::as_str)))}</output>
        </section>}
    }

    #[component]
    fn Indicator(row: Value, spm: bool) -> impl IntoView {
        let a = RwSignal::new(String::new());
        let b = RwSignal::new(String::new());
        let field = |k: &str| text(&row, k).to_owned();
        let target = if spm {
            format!(
                "{} {} {}",
                field("target_operator"),
                field("target_text"),
                field("unit_of_measure")
            )
        } else {
            field("target_text")
        };
        let kind = if spm {
            field("group_name")
        } else {
            field("indicator_type")
        };
        let room = field("room");
        use aureka_engine::logbook_form::Grain;
        let grain = match serde_json::from_value::<Grain>(row["measurement_grain"].clone()) {
            Ok(Grain::PatientEpisode) => "Episode pasien",
            Ok(Grain::Activity) => "Aktivitas",
            Ok(Grain::ProviderDay) => "Petugas per hari",
            Ok(Grain::DailyMetric) => "Pengukuran harian",
            Ok(Grain::Event) => "Kejadian",
            Err(_) => "",
        };
        let meta = [
            kind,
            field("category"),
            grain.to_string(),
            field("unit_of_measure"),
        ]
        .into_iter()
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
        let definitions = [
            ("Pembilang", "numerator_definition"),
            ("Penyebut", "denominator_definition"),
        ]
        .into_iter()
        .filter_map(|(label, key)| {
            let value = field(key);
            (!value.is_empty()).then(|| view! {<dt>{label}</dt><dd>{value}</dd>})
        })
        .collect_view();
        let name = field("title");
        let code = field("code");
        let year = row["profile_year"].to_string();
        let version = row["version"].as_i64().map(|n| format!(" · Versi {n}"));
        let measure = inputs(&row);
        let high_alert = !spm && high_alert_profile(&row);
        view! {
            <details class="qc-indicator">
                <summary><span>{code}" · "{year}{(!room.is_empty()).then(||format!(" · {room}"))}</span>
                  <strong>{name}</strong>{(!target.is_empty()).then(||view!{<span>"Target "{target}</span>})}
                </summary>
                <div><p>{meta}{version}</p><dl>{definitions}</dl>
                {high_alert.then(||view!{<HighAlert/>})}
                {if let Some((first,second))=measure {
                    view!{<fieldset><legend>"Cek target tanpa menyimpan"</legend>
                        <div class="qc-filters">
                          <label>{first}<input inputmode="decimal" maxlength="20" on:input=move|ev|a.set(event_target_value(&ev))/></label>
                          {(!second.is_empty()).then(||view!{<label>{second}<input inputmode="decimal" maxlength="20" on:input=move|ev|b.set(event_target_value(&ev))/></label>})}
                        </div>
                        <output>{move||evaluate(&row,&a.get(),&b.get())}</output>
                    </fieldset>}.into_any()
                }else{
                    view!{<p>"Perhitungan memerlukan data dari register mutu."</p>}.into_any()
                }}
                </div>
            </details>
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_alert_is_a_local_split_count_preview() {
        let mut p = json!({"profile_year":2026,"code":"5.3","measurement_grain":"daily_metric","version":1,"title":"Pelabelan High Alert"});
        assert!(high_alert_profile(&p));
        p["profile_year"] = json!(2025);
        assert!(!high_alert_profile(&p));
        assert_eq!(high_alert_summary([""; 4]), "");
        assert!(high_alert_summary(["1", "2", "0", "8"]).contains("9 dari 10 • Kepatuhan 90,00%"));
        assert!(high_alert_summary(["", "", "0", "4"]).contains("100,00%"));
        for bad in [["1", "0"], ["1", ""], ["-1", "2"], ["3", "1"], ["1.2", "3"]] {
            assert!(high_alert_summary(["1", "3", bad[0], bad[1]]).starts_with("Rawat Inap"));
        }
    }

    #[test]
    fn only_accept_complete_reference_sets() {
        assert!(parse("{}").is_err());
        let data = json!({"profiles":[{"profile_year":2026,"title":"A"}],"rooms":[],"mappings":[],"spm":[]});
        assert!(parse(&data.to_string()).is_ok());
    }

    #[test]
    fn compare_profiles_and_governed_spm_inputs() {
        let profile = json!({"version":1,"target_operator":"<=","target_value":1});
        assert!(evaluate(&profile, "1,1", "").contains("belum tercapai"));
        let mut row = json!({"source_mode":"standalone","target_operator":"≥","target_value":75,"calculation_config":{"method":"score_to_percent","scale_max":4}});
        assert!(evaluate(&row, "3", "10").contains("Target tercapai"));
        assert!(evaluate(&row, "3", "0").contains("lebih dari nol"));
        assert!(evaluate(&row, "5", "10").contains("Periksa"));
        row["calculation_config"] = json!({"method":"manual_value"});
        assert!(evaluate(&row, "75", "").contains("Target tercapai"));
        row["calculation_config"] = json!({"method":"time_average"});
        assert!(evaluate(&row, "150", "2").contains("Target tercapai"));
        row["calculation_config"] = json!({"method":"no_event_rate"});
        assert!(evaluate(&row, "3", "2").contains("Periksa"));
        row["source_mode"] = json!("quality_linked");
        assert_eq!(inputs(&row), None);
        row["source_mode"] = json!("quality_denominator_linked");
        assert_eq!(inputs(&row), None);
    }
}
