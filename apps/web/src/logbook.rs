//! The catalog authorizes metadata only. Clinical drafts require a separate capability and session.
use aureka_engine::logbook_form::Grain;
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) const SCHEMA: &str = include_str!("logbook-layout.json");

fn decode(value: &Value) -> Option<Grain> {
    serde_json::from_value(value.clone()).ok()
}

// QualityIndicatorWorkspace.dominantGrain uses the layout override first,
// then the most frequent grain, keeping source order on ties.
fn dominant(layout: &Value, rows: &[&Value]) -> Option<Grain> {
    if !layout["grain"].is_null() {
        return decode(&layout["grain"]);
    }
    let mut counts: Vec<(Grain, usize)> = vec![];
    for row in rows {
        let g = decode(&row["measurement_grain"])?;
        if let Some(pair) = counts.iter_mut().find(|(k, _)| *k == g) {
            pair.1 += 1;
        } else {
            counts.push((g, 1));
        }
    }
    counts
        .into_iter()
        .rev()
        .max_by_key(|pair| pair.1)
        .map(|pair| pair.0)
}

pub(super) fn label(grain: Grain) -> &'static str {
    match grain {
        Grain::PatientEpisode => "Per episode pasien",
        Grain::Event => "Per kejadian",
        Grain::Activity => "Per aktivitas",
        Grain::DailyMetric => "Angka harian",
        Grain::ProviderDay => "Per dokter per hari",
    }
}

fn available_years(catalog: &Value) -> Vec<i32> {
    let mut years = Vec::new();
    for y in [2027i32, 2026i32] {
        if catalog["profiles"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|row| row["profile_year"].as_i64() == Some(i64::from(y)))
        {
            years.push(y);
        }
    }
    if years.is_empty() {
        years.push(2027);
        years.push(2026);
    }
    years
}

fn scoped_units<'a>(
    catalog: &'a Value,
    schema: &Value,
    year: i32,
) -> BTreeMap<&'a str, (&'a str, Vec<&'a Value>)> {
    let mut groups = BTreeMap::new();
    for row in catalog["profiles"].as_array().into_iter().flatten() {
        let Some(room) = row["room"].as_str().filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        if row["profile_year"].as_i64() != Some(i64::from(year)) {
            continue;
        }
        let id = row["code"]
            .as_str()
            .and_then(|c| c.split_once('.'))
            .filter(|(_, n)| n.parse::<u16>().is_ok_and(|i| i > 0))
            .map(|(k, _)| k)
            .unwrap_or_default();
        let entry = groups.entry(room).or_insert((id, Vec::new()));
        if entry.0 != id || schema.get(id).is_none() || decode(&row["measurement_grain"]).is_none()
        {
            entry.0 = "";
        }
        entry.1.push(row);
    }
    groups.retain(|_, (id, _)| !id.is_empty());
    groups
}

pub fn profile_path(code: &str) -> Option<String> {
    let (room, item) = code.split_once('.')?;
    let valid = |v: &str| v.parse::<u16>().is_ok_and(|n| n > 0 && n.to_string() == v);
    (valid(room) && valid(item)).then(|| format!("#/indikator-mutu/form-logbook/{code}"))
}

#[cfg(target_arch = "wasm32")]
use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
pub(super) fn record_table(
    headers: &[String],
    title: &str,
    body: impl IntoView + 'static,
) -> impl IntoView {
    let caption = title.to_owned();
    let columns = headers
        .iter()
        .map(|v| view! {<th scope="col">{v.clone()}</th>})
        .collect_view();
    view! {
        <div class="table-scroll staff-table record-table" tabindex="0" role="region" aria-label="Kolom register">
            <table class="portal-table"><caption>{caption}</caption><thead><tr>{columns}</tr></thead>
                <tbody>{body}</tbody>
            </table>
        </div>
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) fn register_status(
    headers: &[String],
    title: &str,
    message: &'static str,
) -> impl IntoView {
    let count = headers.len().to_string();
    record_table(
        headers,
        title,
        view! {<tr><td class="table-message" colspan=count><span role="status">{message}</span></td></tr>},
    )
}

#[cfg(target_arch = "wasm32")]
#[component]
pub fn UnitLogbook(
    catalog: std::sync::Arc<Value>,
    login: RwSignal<Option<aureka_engine::native_session::Login>>,
) -> impl IntoView {
    let schema: Value = serde_json::from_str(SCHEMA).expect("validated 2027 schema");
    let years = available_years(&catalog);
    let initial_year = years.first().copied().unwrap_or(2027);
    let year = RwSignal::new(initial_year);
    let groups = scoped_units(&catalog, &schema, initial_year);
    let locked = RwSignal::new(false);
    let names = groups.keys().map(|s| s.to_string()).collect::<Vec<_>>();
    let hash = window().location().hash().unwrap_or_default();
    let requested = hash
        .strip_prefix("#/indikator-mutu/form-logbook/")
        .filter(|c| profile_path(c).is_some());
    let initial = if let Some(code) = requested {
        let Some((name, _)) = groups
            .iter()
            .find(|(_, (_, rows))| rows.iter().any(|r| r["code"] == code))
        else {
            return view!{<p role="alert">"Indikator tidak tersedia untuk akses Anda. "<a href="#/indikator-mutu/form-logbook">"Lihat logbook unit"</a></p>}.into_any();
        };
        name.to_string()
    } else {
        names.first().cloned().unwrap_or_default()
    };
    let room = RwSignal::new(initial.clone());
    let focus_code = requested.map(str::to_owned);
    if names.is_empty() {
        return view!{<p role="status">"Struktur logbook belum tersedia untuk profil yang dapat diakses."</p>}.into_any();
    }
    let catalog_units = catalog.clone();
    let schema_units = schema.clone();
    view!{
        <section id="unit-logbook" aria-labelledby="unit-title">
            <h2 id="unit-title">{move || format!("Form Logbook · {}", year.get())}</h2>
            <div style="display:flex;gap:12px;flex-wrap:wrap;align-items:end">
                <label>"Tahun"
                    <select aria-label="Tahun logbook" disabled=move||locked.get() on:change=move|ev|{
                        if let Ok(parsed) = event_target_value(&ev).parse::<i32>() {
                            year.set(parsed);
                            let next_groups = scoped_units(&catalog_units, &schema_units, parsed);
                            let cur = room.get_untracked();
                            if !next_groups.contains_key(cur.as_str())
                                && let Some(first) = next_groups.keys().next()
                            {
                                room.set((*first).to_string());
                            }
                        }
                    }>
                        {years.into_iter().map(|y|{let selected=y==initial_year;view!{<option value=y.to_string() selected=selected>{y}</option>}}).collect_view()}
                    </select>
                </label>
                <label>"Unit logbook"
                    <select disabled=move||locked.get() on:change=move|ev|room.set(event_target_value(&ev))>
                        {names.into_iter().map(|n|{let selected=n==initial;view!{<option selected=selected>{n}</option>}}).collect_view()}
                    </select>
                </label>
            </div>
            {move || {
                let active_year = year.get();
                let groups = scoped_units(&catalog, &schema, active_year);
                let selected = room.get();
                let (id, rows) = groups.get(selected.as_str()).or_else(|| groups.values().next())?;
                let layout = &schema[*id];
                let method = dominant(layout, rows)?;
                let draft_room = id.parse::<u32>().ok().filter(|n| {
                    catalog["episode_drafts"] == true
                        && aureka_engine::episode::admission(*n).is_some()
                });
                let info = format!(
                    "{} kolom · {} isian · {} indikator · {}",
                    layout["headers"].as_array()?.len(),
                    layout["fields"].as_array()?.len(),
                    rows.len(),
                    active_year
                );
                let columns = layout["headers"]
                    .as_array()?
                    .iter()
                    .map(|v| v.as_str().unwrap_or_default().to_owned())
                    .collect::<Vec<_>>();
                let title = format!("Logbook · {selected} ({active_year})");
                let table = if let Some(n) = draft_room {
                    view!{<crate::episode_drafts::EpisodeDrafts login=login room=n year=active_year locked=locked headers=columns title=title/>}.into_any()
                } else {
                    register_status(&columns, &title, "Data catatan belum terhubung. Daftar indikator unit tersedia di bawah.").into_any()
                };
                let fields = layout["fields"]
                    .as_array()?
                    .iter()
                    .map(|v| view!{<li data-kind=v[1].as_str().unwrap_or_default().to_owned()>{v[0].as_str().unwrap_or_default().to_owned()}</li>})
                    .collect_view();
                let measures = rows.iter().map(|p| {
                    let title = format!("{} · {}", p["code"].as_str().unwrap_or_default(), p["title"].as_str().unwrap_or_default());
                    let chosen = focus_code.as_ref().is_some_and(|code| p["code"] == code.as_str());
                    view!{<tr class:focused-indicator=chosen><td>{title}</td><td>{decode(&p["measurement_grain"]).map(label)}</td><td>{p["target_text"].as_str().filter(|t|!t.is_empty()).unwrap_or("—").to_owned()}</td></tr>}
                }).collect_view();
                Some(view!{
                    <div class="register-summary"><h3>{label(method)}</h3><span>{info}</span></div>
                    {table}
                    <details class="register-fields"><summary>"Isian logbook"</summary><ol>{fields}</ol></details>
                    <div class="table-scroll staff-table unit-indicators" tabindex="0" role="region" aria-label="Penilaian Indikator Mutu">
                        <table class="portal-table"><caption>"Penilaian Indikator Mutu"</caption>
                            <thead><tr><th scope="col">"Indikator"</th><th scope="col">"Pencatatan"</th><th scope="col">"Target"</th></tr></thead>
                            <tbody>{measures}</tbody>
                        </table>
                    </div>
                    <p class="register-note">{if draft_room.is_some(){"Draf pribadi belum masuk laporan tervalidasi."}else{"Logbook ini hanya dapat dibaca. Penyimpanan untuk unit ini belum aktif."}}</p>
                })
            }}
        </section>
    }.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_numeric_catalog_paths() {
        assert_eq!(
            profile_path("6.1").as_deref(),
            Some("#/indikator-mutu/form-logbook/6.1")
        );
        for bad in [
            "",
            "0.1",
            "06.1",
            "1.2?x",
            "6.1/7",
            "6.1.3",
            "6.+1",
            "https://example.org",
        ] {
            assert!(profile_path(bad).is_none())
        }
    }
    #[test]
    fn mixed_grain_ties_and_authorized_rooms() {
        let layouts: Value = serde_json::from_str(SCHEMA).unwrap();
        let mut data = json!({"profiles":[
            {"room":"A","profile_year":2026,"code":"6.1","measurement_grain":"patient_episode"},
            {"room":"A","profile_year":2026,"code":"6.2","measurement_grain":"activity"},
            {"room":"A","profile_year":2027,"code":"6.1","measurement_grain":"patient_episode"},
            {"room":"B","profile_year":2025,"code":"2.1","measurement_grain":"activity"},
            {"room":"C","profile_year":2026,"code":"5.3","measurement_grain":"daily_metric"}]});
        assert_eq!(available_years(&data), vec![2027, 2026]);
        let groups_2026 = scoped_units(&data, &layouts, 2026);
        assert_eq!(groups_2026.len(), 2);
        let groups_2027 = scoped_units(&data, &layouts, 2027);
        assert_eq!(groups_2027.len(), 1);
        let rows = &groups_2026["A"].1;
        assert_eq!(dominant(&layouts["6"], rows), Some(Grain::PatientEpisode));
        assert_eq!(dominant(&layouts["5"], rows), Some(Grain::DailyMetric));
        data["profiles"][1]["code"] = json!("1.2");
        assert!(!scoped_units(&data, &layouts, 2026).contains_key("A"));
    }

    #[test]
    fn all_layouts_match_engine_headers() {
        let layouts: Value = serde_json::from_str(SCHEMA).unwrap();
        let mut totals = (0, 0);
        for room in 1..=38 {
            let layout = &layouts[room.to_string()];
            let fields = layout["fields"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v[0].as_str().unwrap().to_owned())
                .collect::<Vec<_>>();
            let headers = layout["headers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(headers.first().copied(), Some("No."), "room {room}");
            assert_eq!(
                &headers[headers.len() - 2..],
                &["Status", "Tindakan"],
                "room {room}"
            );
            assert!(
                matches!(
                    headers[headers.len() - 3],
                    "Indikator terisi" | "Pengukuran terisi"
                ),
                "room {room}"
            );
            if room != 5 {
                for h in &headers[1..headers.len() - 3] {
                    assert!(
                        fields.iter().any(|f| f == h),
                        "room {room} header {h} missing from fields"
                    );
                }
            }
            totals.0 += headers.len();
            totals.1 += fields.len();
            if let Some(g) = decode(&layout["grain"]) {
                assert!(!label(g).is_empty());
            }
        }
        assert_eq!(totals, (344, 325));
    }
}
