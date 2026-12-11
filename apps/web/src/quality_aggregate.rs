//! Internal Quality aggregate view. No API endpoint, credential or request is used.
use leptos::prelude::*;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Scope {
    room_id: u64,
    year: u64,
}

#[derive(Clone, Debug)]
struct Profile {
    code: String,
    title: String,
    unit: Option<String>,
    target: Option<String>,
}

#[derive(Clone, Debug)]
struct Count {
    month: u64,
    grain: String,
    total: u64,
}

#[derive(Clone, Debug)]
struct Report {
    month: u64,
    total: u64,
    period: Option<String>,
}

#[derive(Clone, Debug)]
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
    fn decode_envelope(scope: Scope, value: &Value) -> Option<Self> {
        let returned = Scope {
            room_id: value["room_id"].as_u64()?,
            year: value["year"].as_u64()?,
        };
        if returned != scope {
            return None;
        }
        Self::decode(
            scope,
            &value["profiles"],
            &value["month_counts"],
            &value["reporting_status"],
        )
    }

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
    WrongEnvelope,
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
        return Projection::decode_envelope(
            scope,
            &json!({
                "room_id": 30, "year": 2026,
                "profiles": empty, "month_counts": empty, "reporting_status": empty
            }),
        );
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
    let envelope_year = if input == Fixture::WrongEnvelope {
        2027
    } else {
        2026
    };
    Projection::decode_envelope(
        scope,
        &json!({
            "room_id": 30, "year": envelope_year,
            "profiles": profiles, "month_counts": counts, "reporting_status": reports
        }),
    )
}

#[cfg(feature = "quality-ci")]
#[derive(Clone)]
enum IntegrationState {
    Loading,
    Complete(Option<Projection>),
}

#[cfg(feature = "quality-ci")]
fn requested_loopback_probe() -> bool {
    web_sys::window().is_some_and(|window| {
        let location = window.location();
        location.protocol().ok().as_deref() == Some("http:")
            && location.hostname().ok().as_deref() == Some("127.0.0.1")
            && location.search().ok().as_deref() == Some("?quality-ci=1")
    })
}

#[cfg(feature = "quality-ci")]
async fn load_loopback_probe() -> Option<Projection> {
    // A reserved path intercepted by the isolated browser harness, never an API
    // contract, a user-supplied address, or a path exposed by the Worker.
    let response = gloo_net::http::Request::get("/__ci/quality-browser-bridge")
        .credentials(web_sys::RequestCredentials::Omit)
        .mode(web_sys::RequestMode::SameOrigin)
        .redirect(web_sys::RequestRedirect::Error)
        .header("Cache-Control", "no-store")
        .send()
        .await
        .ok()?;
    if !response.ok() {
        return None;
    }
    let envelope = response.json::<Value>().await.ok()?;
    Projection::decode_envelope(
        Scope {
            room_id: 30,
            year: 2027,
        },
        &envelope,
    )
}

#[component]
pub fn QualityAggregate() -> impl IntoView {
    let scenario = RwSignal::new(Fixture::Standard);
    let selected_month = RwSignal::new(1_u64);
    #[cfg(feature = "quality-ci")]
    let integration = requested_loopback_probe();
    #[cfg(not(feature = "quality-ci"))]
    let integration = false;

    #[cfg(feature = "quality-ci")]
    let probe = RwSignal::new(IntegrationState::Loading);
    #[cfg(feature = "quality-ci")]
    if integration {
        leptos::task::spawn_local(async move {
            let result = load_loopback_probe().await;
            let _ = probe.try_set(IntegrationState::Complete(result));
        });
    }
    view! {
        <section id="quality-aggregate" class="portal">
            <h2>"Ringkasan internal indikator mutu"</h2>
            <p class="hint" data-quality-mode=if integration { "ci-loopback" } else { "fixtures" }>
                {if integration {
                    "Pemeriksaan integrasi CI dengan data sintetis; bukan koneksi sistem rumah sakit."
                } else {
                    "Unit contoh IGD · 2026 · Data sintetis. Tidak terhubung ke sistem rumah sakit."
                }}
            </p>
            <div class="portal-grid">
                <label for="qa-scenario" hidden=integration>"Skenario uji"
                    <select id="qa-scenario" on:change=move |event| {
                        scenario.set(match event_target_value(&event).as_str() {
                            "empty" => Fixture::NoData,
                            "unavailable" => Fixture::Unavailable,
                            "scope" => Fixture::WrongScope,
                            "envelope" => Fixture::WrongEnvelope,
                            _ => Fixture::Standard,
                        });
                    }>
                        <option value="standard">"Data contoh"</option>
                        <option value="empty">"Unit tanpa data"</option>
                        <option value="unavailable">"Sumber tidak tersedia"</option>
                        <option value="scope">"Respons di luar cakupan"</option>
                        <option value="envelope">"Cakupan induk salah"</option>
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
                #[cfg(not(feature = "quality-ci"))]
                let source = fixture(select);
                #[cfg(feature = "quality-ci")]
                let source = if integration {
                    match probe.get() {
                        IntegrationState::Loading => {
                            return view! { <p id="qa-loading" role="status">"Memuat hasil uji integrasi…"</p> }.into_any();
                        }
                        IntegrationState::Complete(result) => result,
                    }
                } else {
                    fixture(select)
                };
                let Some(data) = source else {
                    let reason = if integration {
                        "Respons uji integrasi tidak tersedia atau tidak sesuai cakupan."
                    } else if matches!(select, Fixture::WrongScope | Fixture::WrongEnvelope) {
                        "Respons simulasi di luar cakupan unit. Tidak ada data ditampilkan."
                    } else {
                        "Sumber simulasi tidak tersedia. Tidak ada data ditampilkan."
                    };
                    return view! { <p id="qa-unavailable" role="status">{reason}</p> }.into_any();
                };
                // The outer projection depends on the scenario/probe only.
                // Changing month must not decode it again or recreate profile rows.
                let counts = data.counts;
                let reports = data.reports;
                let empty = data.profiles.is_empty();
                view! {
                    <div id="qa-ready">
                        <div class="portal-grid">
                            <article class="portal-card">
                                <h3>"Jumlah rekaman"</h3>
                                <div id="qa-counts">
                                    {move || {
                                        let month = selected_month.get();
                                        let rows = counts.iter().filter(|entry| entry.month == month).map(|entry| {
                                            view! { <p>{format!("{}: {}", entry.grain, entry.total)}</p> }
                                        }).collect_view();
                                        view! {
                                            {rows.is_empty().then(|| view! { <p>"Belum ada rekaman untuk bulan ini."</p> })}
                                            {rows}
                                        }
                                    }}
                                </div>
                            </article>
                            <article class="portal-card">
                                <h3>"Status pelaporan"</h3>
                                <div id="qa-reports">
                                    {move || {
                                        let month = selected_month.get();
                                        reports.iter().find(|entry| entry.month == month).map_or_else(
                                            || view! { <p>"Belum ada status laporan untuk bulan ini."</p> }.into_any(),
                                            |entry| {
                                                let period = entry.period.as_deref().unwrap_or("Belum tercatat");
                                                view! {
                                                    <p>{format!("Jumlah laporan: {}", entry.total)}</p>
                                                    <p>{format!("Periode terakhir: {period}")}</p>
                                                }.into_any()
                                            },
                                        )
                                    }}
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
