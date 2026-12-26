//! Reference data only. Measurements stay on the device and never enter a register.
use serde_json::Value;
#[cfg(test)]
use serde_json::json;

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

#[cfg(test)]
fn high_alert_profile(row: &Value) -> bool {
    row["profile_year"] == 2026
        && row["code"] == "5.3"
        && row["measurement_grain"] == "daily_metric"
        && row["version"].is_number()
        && text(row, "source_mode").is_empty()
        && text(row, "title").to_lowercase().contains("high alert")
}
#[cfg(test)]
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
                429 => Err("Batas permintaan tercapai. Coba lagi beberapa saat lagi."),
                409 => Err("Versi katalog berubah. Muat ulang sebelum melanjutkan."),
                _ => Err(OFFLINE),
            }
        }
        .await;
        timer.clear();
        result
    }

    fn headers(section: &str, mapping: bool) -> [&'static str; 5] {
        if mapping {
            return ["Kolom Excel", "Urutan", "Pemetaan", "Unit", "Tahun"];
        }
        match section {
            "units" => ["Kode", "Unit", "Profil aktif", "SPM", "Kolom Excel"],
            "spm" => ["Indikator SPM", "Kode", "Unit", "Kelompok", "Target"],
            "result-category" => ["Indikator", "Kode", "Unit", "Kategori", "Target"],
            _ => ["Indikator", "Kode", "Unit", "Jenis pengukuran", "Target"],
        }
    }

    #[component]
    fn CatalogStatus(section: String, message: &'static str, failed: bool) -> impl IntoView {
        view! {
            <div class="table-scroll staff-table" tabindex="0" role="region" aria-label="Katalog mutu">
                <table class="portal-table" aria-label="Katalog mutu">
                    <thead><tr>{headers(&section,false).into_iter().map(|name|view!{<th scope="col">{name}</th>}).collect_view()}</tr></thead>
                    <tbody><tr><td class="table-message" colspan="5"><p class="ui-notice" role=if failed{"alert"}else{"status"} data-state=if !failed{"loading"}else if message==DENIED{"unauthorized"}else if message==OFFLINE{"offline"}else if message.starts_with("Batas permintaan"){"quota_degraded"}else if message.starts_with("Versi katalog"){"conflict"}else{"error"}>{message}</p></td></tr></tbody>
                </table>
            </div>
        }
    }

    #[component]
    fn UnitDirectory(data: Arc<Value>) -> impl IntoView {
        let rooms = data["rooms"].as_array().expect("validated");
        let q = RwSignal::new(String::new());
        let items = rooms
            .iter()
            .map(|room| {
                let name = text(room, "name");
                let code = text(room, "code");
                let totals = ["profiles", "spm", "mappings"].map(|key| {
                    data[key]
                        .as_array()
                        .expect("validated")
                        .iter()
                        .filter(|r| text(r, "room") == name)
                        .count()
                });
                (
                    name.to_owned(),
                    code.to_owned(),
                    format!("{name} {code}").to_lowercase(),
                    totals,
                )
            })
            .collect::<Vec<_>>();
        view! {
            <h2>"Unit dalam katalog mutu"</h2>
            <label>"Cari unit"<input type="search" maxlength="120" on:input=move|ev|q.set(event_target_value(&ev))/></label>
            <p class="hint">"Jumlah hanya mencakup entri katalog yang dapat dibaca oleh akun Anda."</p>
            <div class="table-scroll staff-table" tabindex="0" role="region" aria-label="Daftar unit">
                <table class="portal-table" aria-label="Daftar unit">
                    <thead><tr>{headers("units",false).into_iter().map(|name|view!{<th scope="col">{name}</th>}).collect_view()}</tr></thead>
                    <tbody>{move||{
                        let term=q.get().trim().to_lowercase();
                        let visible=items.iter().filter(|(_,_,key,_)|key.contains(&term)).collect::<Vec<_>>();
                        if visible.is_empty(){return view!{<tr><td colspan="5">"Tidak ada unit untuk pilihan ini."</td></tr>}.into_any()}
                        visible.into_iter().map(|(name,code,_,counts)|view!{
                            <tr><td>{if code.is_empty(){"—".to_owned()}else{code.clone()}}</td><th scope="row">{name.clone()}</th>
                            {counts.iter().copied().map(|n|view!{<td>{n}</td>}).collect_view()}</tr>
                        }).collect_view().into_any()
                    }}</tbody>
                </table>
            </div>
        }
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
                None=>view!{<CatalogStatus section=section.clone() message="Memuat katalog…" failed=false/>}.into_any(),
                Some(Err(msg))=>view!{<CatalogStatus section=section.clone() message=msg failed=true/><button type="button" on:click=move |_|refresh.update(|n|*n+=1)>"Coba lagi"</button>}.into_any(),
                Some(Ok(value))=>{
                    if section=="units" {return view!{<UnitDirectory data=value/>}.into_any()}
                    let reports=reader && value["reports_enabled"]==true;
                    let profile=section=="profile-indicators";
                    view!{
                        {(section=="audit-indicators").then(||view!{<crate::logbook::UnitLogbook catalog=value.clone() login=login/>})}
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
        let columns = headers(&section, mapping);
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
                    <div class="table-scroll staff-table catalog-table" role="region" tabindex="0" aria-label=heading>
                    <table class="portal-table" aria-label=heading>
                        <thead><tr>{columns.into_iter().map(|name|view!{<th scope="col">{name}</th>}).collect_view()}</tr></thead>
                        <tbody>
                        {(count==0).then(||view!{<tr><td class="table-message" colspan="5">"Tidak ada hasil untuk pilihan ini. Ubah filter atau hapus pencarian."</td></tr>})}
                        {items.into_iter().skip(start).take(SIZE).map(|i|{
                            let row=rows[i].clone();
                            if mapping {
                                view!{<tr class="qc-mapping">
                                    <th scope="row">{text(&row,"source_header").to_owned()}</th>
                                    <td>{row["occurrence"].to_string()}</td>
                                    <td>{text(&row,"target_label").to_owned()}</td>
                                    <td>{text(&row,"room").to_owned()}</td>
                                    <td>{row["profile_year"].to_string()}</td>
                                </tr>}.into_any()
                            }else{view!{<Indicator row=row spm=spm category=category/>}.into_any()}
                        }).collect_view()}
                        </tbody>
                    </table></div>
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
    fn Indicator(row: Value, spm: bool, category: bool) -> impl IntoView {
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
        let classification = if spm {
            kind.clone()
        } else if category {
            field("category")
        } else {
            grain.to_string()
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
        let name = field("title");
        let code = field("code");
        let year = row["profile_year"].to_string();
        let version = row["version"].as_i64().map(|n| format!(" · Versi {n}"));
        let logbook = (!spm && !grain.is_empty() && row["profile_year"] == 2026)
            .then(|| crate::logbook::profile_path(&code))
            .flatten();
        view! {
            <tr>
                <th scope="row"><details class="qc-indicator">
                    <summary><strong>{name}</strong></summary>
                    <div><p>{meta}{version}</p>
                    {logbook.map(|href|view!{<a class="workspace-shortcut" href=href>"Buka logbook unit"</a>})}
                    {spm.then(||view!{<crate::spm_logbook::SpmLogbook indicator=row/>})}
                    </div>
                </details></th>
                <td>{code}<br/><small>{year}</small></td>
                <td>{if room.is_empty(){"—".to_owned()}else{room}}</td>
                <td>{if classification.is_empty(){"—".to_owned()}else{classification}}</td>
                <td>{if target.trim().is_empty(){"—".to_owned()}else{target}}</td>
            </tr>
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
}
