//! Isolated fixture aggregate and authenticated hosted reader.
use leptos::prelude::*;
use serde_json::{Value, json};

use crate::quality_projection::{Projection, Scope};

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
                "profiles": {"room_id":30,"year":2026,"next_cursor":null,"items":[]},
                "month_counts": empty, "reporting_status": empty
            }),
        );
    }
    let source_room = if input == Fixture::WrongScope { 31 } else { 30 };
    let profiles = json!({
        "room_id":30,"year":2026,"next_cursor":null,"items":[
            {"id":"00000000-0000-4000-8000-000000000001","room_id":source_room,"profile_year":2026,"status":"published","is_active":true,"code":"SIM-IGD-01","title":"Ketepatan waktu hasil penunjang (contoh)","unit_of_measure":"%","target_operator":">=","target_value":90},
            {"id":"00000000-0000-4000-8000-000000000002","room_id":30,"profile_year":2026,"status":"published","is_active":true,"code":"SIM-IGD-02","title":"Kelengkapan catatan (contoh)","unit_of_measure":"%","target_operator":null,"target_value":null}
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
                    "IGD · 2026 · Data contoh"
                }}
            </p>
            <div class="portal-grid">
                <label for="qa-scenario" hidden=integration || !crate::staging_session::local_origin()>"Skenario uji"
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
                            return view! { <p id="qa-loading" data-state="loading" role="status">"Memuat hasil uji integrasi…"</p> }.into_any();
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
                        "Data di luar cakupan unit."
                    } else {
                        "Belum ada data yang dapat ditampilkan."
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

async fn hosted_read(
    scope: Scope,
    token: &str,
    after: Option<&str>,
) -> Result<Projection, &'static str> {
    let origin = crate::native_session_client::managed_google_api()
        .ok_or("Layanan data mutu belum tersedia.")?;
    let controller = web_sys::AbortController::new().map_err(|_| "Layanan tidak tersedia.")?;
    let signal = controller.signal();
    let timer = leptos::leptos_dom::helpers::set_timeout_with_handle(
        move || controller.abort(),
        std::time::Duration::from_secs(30),
    )
    .map_err(|_| "Layanan tidak tersedia.")?;
    let result = async {
        let response =
            gloo_net::http::Request::post(&format!("{origin}/api/v1/quality/read-bundle"))
                .abort_signal(Some(&signal))
                .credentials(web_sys::RequestCredentials::Omit)
                .cache(web_sys::RequestCache::NoStore)
                .mode(if origin.is_empty() {
                    web_sys::RequestMode::SameOrigin
                } else {
                    web_sys::RequestMode::Cors
                })
                .redirect(web_sys::RequestRedirect::Error)
                .header("Authorization", &format!("Bearer {token}"))
                .header("Accept", "application/json")
                .json(&json!({"room_id":scope.room_id,"year":scope.year,"limit":20,"after":after}))
                .map_err(|_| "Permintaan tidak valid.")?
                .send()
                .await
                .map_err(|_| "Layanan data mutu belum tersedia.")?;
        if !response.ok() {
            return Err(match response.status() {
                401 | 403 => "Akses data belum tersedia atau tidak diizinkan untuk unit ini.",
                429 => "Batas permintaan tercapai. Tunggu sejenak dan coba lagi.",
                409 => "Versi data berubah. Muat ulang untuk meninjau versi terbaru.",
                _ => "Layanan data mutu belum tersedia.",
            });
        }
        let raw = response.text().await.map_err(|_| "Respons tidak valid.")?;
        if raw.len() > 524_288 {
            return Err("Respons melebihi batas.");
        }
        let value = serde_json::from_str::<Value>(&raw).map_err(|_| "Respons tidak valid.")?;
        Projection::decode_requested_page(scope, &value, after, 20)
            .ok_or("Respons tidak sesuai cakupan.")
    }
    .await;
    timer.clear();
    if signal.aborted() {
        return Err("Waktu permintaan habis.");
    }
    result
}

#[component]
pub fn HostedQualityReader(
    login: RwSignal<Option<aureka_engine::native_session::Login>>,
    profile_only: bool,
) -> impl IntoView {
    let unit = RwSignal::new(
        login
            .get_untracked()
            .and_then(|v| v.session.primary_room_id)
            .map(|id| id.to_string())
            .unwrap_or_default(),
    );
    let year = RwSignal::new(String::new());
    let month_filter = RwSignal::new(0u64);
    let busy = RwSignal::new(false);
    let result = RwSignal::new(None::<Result<Projection, &'static str>>);
    let generation = RwSignal::new(0u64);
    Effect::new(move |_| {
        login.with(|_| ());
        generation.update(|v| *v = v.wrapping_add(1));
        result.set(None);
        month_filter.set(0);
        busy.set(false);
    });
    let load = move |after: Option<String>| {
        if busy.get_untracked() {
            return;
        }
        result.set(None);
        let (Ok(room_id), Ok(y)) = (
            unit.get_untracked().parse::<u64>(),
            year.get_untracked().parse::<u64>(),
        ) else {
            result.set(Some(Err("Isi ID unit dan tahun yang valid.")));
            return;
        };
        if !(1..=9_007_199_254_740_991).contains(&room_id) || !(2000..=2100).contains(&y) {
            result.set(Some(Err("ID unit atau tahun di luar batas.")));
            return;
        }
        let Some(current) = login
            .get_untracked()
            .filter(|v| v.valid() && !v.session.must_change_password)
        else {
            result.set(Some(Err("Sesi tidak tersedia.")));
            return;
        };
        let request_generation = generation.get_untracked();
        busy.set(true);
        leptos::task::spawn_local(async move {
            let data = hosted_read(
                Scope { room_id, year: y },
                &current.access_token,
                after.as_deref(),
            )
            .await;
            if generation.try_get_untracked() != Some(request_generation) {
                return;
            }
            let same = login.try_get_untracked().flatten().is_some_and(|v| {
                v.valid()
                    && v.access_token == current.access_token
                    && v.session.user_id == current.session.user_id
                    && v.session.role_code == current.session.role_code
                    && v.session.primary_room_id == current.session.primary_room_id
                    && !v.session.must_change_password
            });
            if same {
                let _ = result.try_set(Some(data));
            }
            let _ = busy.try_set(false);
        });
    };
    view! {
        <section id="hosted-quality-reader" class="portal workspace-form">
            <h2>{if profile_only { "Profil indikator terbit" } else { "Profil indikator dan monitoring pelaporan" }}</h2>
            {profile_only.then(|| view! { <p class="hint" id="hosted-profile-read-only">"Baca saja. Pembuatan, revisi, dan penerbitan profil belum tersedia."</p> })}
            <p class="hint">"Pilih unit dan tahun sesuai hak akses Anda."</p>
            <form on:submit=move |event| {
                event.prevent_default();
                load(None);
            }>
                <div class="portal-grid">
                    <label>"ID unit"<input id="hosted-quality-unit" type="number" min="1" required=true disabled=move || busy.get() prop:value=move || unit.get() on:input=move |ev| {unit.set(event_target_value(&ev));result.set(None);}/></label>
                    <label>"Tahun"<input id="hosted-quality-year" type="number" min="2000" max="2100" required=true disabled=move || busy.get() prop:value=move || year.get() on:input=move |ev| {year.set(event_target_value(&ev));result.set(None);}/></label>
                </div>
                <button id="hosted-quality-load" type="submit" disabled=move || busy.get()>"Tampilkan data"</button>
            </form>
            {(!profile_only).then(|| view! {
                <label>"Filter bulan ringkasan"
                    <select id="hosted-quality-month" prop:value=move || month_filter.get().to_string() disabled=move || busy.get()
                        on:change=move |event| month_filter.set(event_target_value(&event).parse::<u64>().ok().filter(|n| *n <= 12).unwrap_or(0))>
                        <option value="0">"Semua bulan"</option>
                        {(1..=12).map(|month| view! { <option value=month.to_string()>{month}</option> }).collect_view()}
                    </select>
                </label>
            })}
            {move || if busy.get() {
                view! { <p role="status" data-state="loading">"Memuat data…"</p> }.into_any()
            } else {
                match result.get() {
                    None => view! { <p role="status">"Pilih unit dan tahun untuk membaca data."</p> }.into_any(),
                    Some(Err(message)) => view! { <p id="hosted-quality-error" class="ui-notice" role="status" data-state="error">{message}</p> }.into_any(),
                    Some(Ok(data)) => view! {
                        <div id="hosted-quality-ready">
                            <h3>"Profil indikator aktif"</h3>
                            {data.profiles.is_empty().then(|| view! {<p>"Tidak ada profil aktif."</p>})}
                            {data.next_cursor.map(|cursor| view! {
                                <p>"Profil lainnya tersedia."</p>
                                <button id="hosted-quality-next" type="button" on:click=move |_| load(Some(cursor.clone()))>"Halaman berikutnya"</button>
                            })}
                            <p class="hint">"Tampilkan data untuk kembali ke halaman pertama. Ringkasan bulanan mengikuti respons terbaru."</p>
                            <div class="table-scroll"><table class="portal-table">
                                <thead><tr><th>"Kode"</th><th>"Indikator"</th><th>"Target"</th><th>"Satuan"</th></tr></thead>
                                <tbody>{data.profiles.into_iter().map(|p|view!{<tr><td>{p.code}</td><td>{p.title}</td><td>{p.target.unwrap_or_else(|| "—".into())}</td><td>{p.unit.unwrap_or_else(|| "—".into())}</td></tr>}).collect_view()}</tbody>
                            </table></div>
                            {(!profile_only).then(|| {
                                let selected = month_filter.get();
                                let counts = data.counts.into_iter().filter(|row| selected == 0 || row.month == selected).collect::<Vec<_>>();
                                let reports = data.reports.into_iter().filter(|row| selected == 0 || row.month == selected).collect::<Vec<_>>();
                                view! {
                                    <h3>"Jumlah rekaman per bulan"</h3>
                                    <p class="hint">"Angka 0 berbeda dari data yang belum tersedia."</p>
                                    {counts.is_empty().then(||view!{<p>"Belum ada rekaman pada pilihan bulan."</p>})}
                                    <div class="table-scroll"><table id="hosted-quality-counts" class="portal-table"><thead><tr><th>"Bulan"</th><th>"Jenis pengukuran"</th><th>"Jumlah"</th></tr></thead><tbody>{counts.into_iter().map(|r|view!{<tr><td>{r.month}</td><td>{r.grain}</td><td>{r.total}</td></tr>}).collect_view()}</tbody></table></div>
                                    <h3>"Status pelaporan per bulan"</h3>
                                    {reports.is_empty().then(||view!{<p>"Belum ada status laporan pada pilihan bulan."</p>})}
                                    <div class="table-scroll"><table id="hosted-quality-reports" class="portal-table"><thead><tr><th>"Bulan"</th><th>"Periode terakhir"</th><th>"Jumlah"</th></tr></thead><tbody>{reports.into_iter().map(|r|view!{<tr><td>{r.month}</td><td>{r.period.unwrap_or_else(|| "—".into())}</td><td>{r.total}</td></tr>}).collect_view()}</tbody></table></div>
                                }
                            })}

                        </div>
                    }.into_any(),
                }
            }}
        </section>
    }
}
