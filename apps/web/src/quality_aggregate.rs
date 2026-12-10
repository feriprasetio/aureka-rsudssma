//! Internal Quality aggregate view. No API endpoint, credential or request is used.
use leptos::prelude::*;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Scope {
    room_id: u64,
    year: u64,
}

#[derive(Debug)]
struct Profile {
    code: String,
    title: String,
    unit: Option<String>,
    target: Option<String>,
}

#[derive(Debug)]
struct Count {
    month: u64,
    grain: String,
    total: u64,
}

#[derive(Debug)]
struct Report {
    month: u64,
    total: u64,
    period: Option<String>,
}

#[derive(Debug)]
struct Projection {
    profiles: Vec<Profile>,
    has_more_profiles: bool,
    counts: Vec<Count>,
    reports: Vec<Report>,
}

fn page(value: &Value, scope: Scope) -> Option<&[Value]> {
    let returned = Scope {
        room_id: value["room_id"].as_u64()?,
        year: value["year"].as_u64()?,
    };
    if returned != scope {
        return None;
    }
    Some(value["items"].as_array()?.as_slice())
}

fn string(value: &Value) -> Option<String> {
    let field = value.as_str()?.trim();
    (!field.is_empty()).then(|| field.to_owned())
}

fn month(value: &Value) -> Option<u64> {
    value["month"].as_u64().filter(|n| (1..=12).contains(n))
}

fn scoped(value: &Value, scope: Scope) -> Option<()> {
    (value["room_id"].as_u64() == Some(scope.room_id)).then_some(())
}

impl Projection {
    fn decode(scope: Scope, profiles: &Value, counts: &Value, reports: &Value) -> Option<Self> {
        let mut seen_counts = std::collections::BTreeSet::new();
        let mut seen_reports = std::collections::BTreeSet::new();
        Some(Self {
            profiles: page(profiles, scope)?
                .iter()
                .map(|row| {
                    scoped(row, scope)?;
                    if row["profile_year"].as_u64() != Some(scope.year)
                        || row["status"] != "published"
                        || row["is_active"] != true
                    {
                        return None;
                    }
                    let target = match (&row["target_value"], string(&row["target_operator"])) {
                        (Value::Number(n), Some(op)) => Some(format!("{op} {n}")),
                        (Value::String(n), Some(op)) if !n.trim().is_empty() => {
                            Some(format!("{op} {n}"))
                        }
                        _ => None,
                    };
                    Some(Profile {
                        code: string(&row["code"])?,
                        title: string(&row["title"])?,
                        unit: string(&row["unit_of_measure"]),
                        target,
                    })
                })
                .collect::<Option<_>>()?,
            has_more_profiles: profiles["next_cursor"]
                .as_str()
                .is_some_and(|s| !s.is_empty()),
            counts: page(counts, scope)?
                .iter()
                .map(|row| {
                    scoped(row, scope)?;
                    let month = month(row)?;
                    let grain = string(&row["measurement_grain"])?;
                    if !seen_counts.insert((month, grain.clone())) {
                        return None;
                    }
                    Some(Count {
                        month,
                        grain,
                        total: row["total"].as_u64()?,
                    })
                })
                .collect::<Option<_>>()?,
            reports: page(reports, scope)?
                .iter()
                .map(|row| {
                    scoped(row, scope)?;
                    let month = month(row)?;
                    if !seen_reports.insert(month) {
                        return None;
                    }
                    Some(Report {
                        month,
                        total: row["total"].as_u64()?,
                        period: string(&row["latest_period"]),
                    })
                })
                .collect::<Option<_>>()?,
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Fixture {
    Standard,
    NoData,
    Unavailable,
    WrongScope,
}

fn fixture(input: Fixture) -> Option<Projection> {
    let scope = Scope {
        room_id: 30,
        year: 2026,
    };
    if input == Fixture::Unavailable {
        return None;
    }
    if input == Fixture::NoData {
        let empty = json!({"room_id":30,"year":2026,"items":[]});
        return Projection::decode(scope, &empty, &empty, &empty);
    }
    let source_room = if input == Fixture::WrongScope { 31 } else { 30 };
    let profiles = json!({
        "room_id":30,"year":2026,"next_cursor":null,"items":[
            {"id":"00000000-0000-4000-8000-000000000001","room_id":source_room,"profile_year":2026,"status":"published","is_active":true,"code":"SIM-IGD-01","title":"Ketepatan waktu hasil penunjang (simulasi)","unit_of_measure":"%","target_operator":">=","target_value":90},
            {"id":"00000000-0000-4000-8000-000000000002","room_id":30,"profile_year":2026,"status":"published","is_active":true,"code":"SIM-IGD-02","title":"Kelengkapan catatan (simulasi)","unit_of_measure":"%","target_operator":null,"target_value":null}
        ]
    });
    let counts = json!({
        "room_id":30,"year":2026,"items":[
            {"room_id":30,"month":1,"measurement_grain":"monthly","total":12},
            {"room_id":30,"month":2,"measurement_grain":"monthly","total":0}
        ]
    });
    let reports = json!({
        "room_id":30,"year":2026,"items":[
            {"room_id":30,"month":1,"total":8,"latest_report_at":null,"latest_period":"2026-01-31"},
            {"room_id":30,"month":2,"total":0,"latest_report_at":null,"latest_period":null}
        ]
    });
    Projection::decode(scope, &profiles, &counts, &reports)
}

#[component]
pub fn QualityAggregate() -> impl IntoView {
    let scenario = RwSignal::new(Fixture::Standard);
    let selected_month = RwSignal::new(1_u64);
    view! {
        <section id="quality-aggregate" class="portal">
            <h2>"Ringkasan internal indikator mutu"</h2>
            <p class="hint">"Unit contoh IGD · 2026 · Data sintetis. Tidak terhubung ke sistem rumah sakit."</p>
            <div class="portal-grid">
                <label for="qa-scenario">"Skenario uji"
                    <select id="qa-scenario" on:change=move |event| {
                        scenario.set(match event_target_value(&event).as_str() {
                            "empty" => Fixture::NoData,
                            "unavailable" => Fixture::Unavailable,
                            "scope" => Fixture::WrongScope,
                            _ => Fixture::Standard,
                        });
                    }>
                        <option value="standard">"Data contoh"</option>
                        <option value="empty">"Unit tanpa data"</option>
                        <option value="unavailable">"Sumber tidak tersedia"</option>
                        <option value="scope">"Respons di luar cakupan"</option>
                    </select>
                </label>
                <label for="qa-month">"Bulan laporan"
                    <select id="qa-month" on:change=move |event| {
                        if let Ok(value) = event_target_value(&event).parse::<u64>() {
                            selected_month.set(value);
                        }
                    }>
                        {(1..=12).zip(["Januari","Februari","Maret","April","Mei","Juni","Juli","Agustus","September","Oktober","November","Desember"])
                            .map(|(value, label)| view! { <option value=value.to_string()>{label}</option> })
                            .collect_view()}
                    </select>
                </label>
            </div>
            {move || {
                let select = scenario.get();
                let Some(data) = fixture(select) else {
                    let reason = if select == Fixture::WrongScope {
                        "Respons simulasi di luar cakupan unit. Tidak ada data ditampilkan."
                    } else {
                        "Sumber simulasi tidak tersedia. Tidak ada data ditampilkan."
                    };
                    return view! { <p id="qa-unavailable" role="status">{reason}</p> }.into_any();
                };
                let month = selected_month.get();
                let counts: Vec<_> = data.counts.into_iter().filter(|entry| entry.month == month).collect();
                let report = data.reports.into_iter().find(|entry| entry.month == month);
                let empty = data.profiles.is_empty();
                view! {
                    <div id="qa-ready">
                        <div class="portal-grid">
                            <article class="portal-card">
                                <h3>"Jumlah rekaman"</h3>
                                <div id="qa-counts">
                                    {counts.is_empty().then(|| view! { <p>"Belum ada rekaman untuk bulan ini."</p> })}
                                    {counts.into_iter().map(|entry| view! {
                                        <p>{format!("{}: {}", entry.grain, entry.total)}</p>
                                    }).collect_view()}
                                </div>
                            </article>
                            <article class="portal-card">
                                <h3>"Status pelaporan"</h3>
                                <div id="qa-reports">
                                    {report.map_or_else(
                                        || view! { <p>"Belum ada status laporan untuk bulan ini."</p> }.into_any(),
                                        |entry| {
                                            let period = entry.period.unwrap_or_else(|| "Belum tercatat".into());
                                            view! {
                                                <p>{format!("Jumlah laporan: {}", entry.total)}</p>
                                                <p>{format!("Periode terakhir: {period}")}</p>
                                            }.into_any()
                                        },
                                    )}
                                </div>
                            </article>
                        </div>
                        <h3>"Profil aktif terbit"</h3>
                        {empty.then(|| view! { <p id="qa-empty-profiles">"Tidak ada profil aktif pada data ini."</p> })}
                        {data.has_more_profiles.then(|| view! { <p>"Halaman awal; masih ada profil lain."</p> })}
                        <ul id="qa-profiles" class="portal-grid">
                            {data.profiles.into_iter().map(|item| view! {
                                <li class="portal-card">
                                    <small>{item.code}</small>
                                    <h4>{item.title}</h4>
                                    <p>{format!("Target: {}", item.target.as_deref().unwrap_or("Belum ditetapkan"))}</p>
                                    <p>{format!("Satuan: {}", item.unit.as_deref().unwrap_or("Belum ditetapkan"))}</p>
                                </li>
                            }).collect_view()}
                        </ul>
                    </div>
                }.into_any()
            }}
        </section>
    }
}
