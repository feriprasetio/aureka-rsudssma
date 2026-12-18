//! Dashboard presentation and period controls. Operational sources are not yet connected.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filter {
    All,
    Attention,
    Unknown,
    Clear,
}

#[derive(Clone, Copy)]
struct Action {
    label: &'static str,
    count: Option<u32>,
    href: &'static str,
}

fn status(count: Option<u32>) -> Filter {
    match count {
        None => Filter::Unknown,
        Some(0) => Filter::Clear,
        Some(_) => Filter::Attention,
    }
}

const ORDER: [Filter; 3] = [Filter::Attention, Filter::Unknown, Filter::Clear];

fn visible_actions(actions: &[Action], filter: Filter) -> Vec<Action> {
    ORDER
        .into_iter()
        .filter(|group| filter == Filter::All || filter == *group)
        .flat_map(|group| {
            actions
                .iter()
                .copied()
                .filter(move |action| status(action.count) == group)
        })
        .collect()
}

// Explicit, fictional example for a PIC-active period, never a current hospital snapshot.
const ACTIONS: [Action; 8] = [
    Action {
        label: "PIC belum melapor",
        count: Some(2),
        href: "#/indikator-mutu/monitoring/kinerja-pic",
    },
    Action {
        label: "Indikator belum memenuhi standar",
        count: Some(3),
        href: "#/indikator-mutu/hasil-capaian",
    },
    Action {
        label: "Indikator belum dapat dinilai",
        count: Some(1),
        href: "#/indikator-mutu/hasil-capaian",
    },
    Action {
        label: "IKP masih draf",
        count: None,
        href: "#/keselamatan-pasien/incidents",
    },
    Action {
        label: "Risiko terbuka sangat tinggi",
        count: Some(0),
        href: "#/manajemen-risiko/register",
    },
    Action {
        label: "Mitigasi aktif lewat tenggat",
        count: None,
        href: "#/manajemen-risiko/mitigation",
    },
    Action {
        label: "RTL menunggu evaluasi",
        count: Some(0),
        href: "#/program/recommendations",
    },
    Action {
        label: "Audit Clinical Pathway diajukan",
        count: Some(4),
        href: "#/peningkatan-kinerja-klinis/clinical-pathway",
    },
];

#[derive(Debug, PartialEq)]
struct TargetSummary {
    total: usize,
    met: usize,
    miss: usize,
    unknown: usize,
    percentage: Option<f64>,
}

fn summarize_targets(values: &[Option<bool>]) -> TargetSummary {
    let met = values.iter().filter(|value| **value == Some(true)).count();
    let miss = values.iter().filter(|value| **value == Some(false)).count();
    let total = values.len();
    TargetSummary {
        total,
        met,
        miss,
        unknown: total - met - miss,
        percentage: (total > 0 && met + miss > 0).then(|| 100.0 * met as f64 / total as f64),
    }
}

#[derive(Debug, PartialEq, Eq)]
struct PicSummary {
    total: usize,
    reported: usize,
    missing: usize,
    partial: usize,
}

// Each tuple represents one already validated, distinct person/unit assignment.
fn summarize_pic(assignments: &[(&str, bool)]) -> PicSummary {
    let mut people = std::collections::BTreeMap::<&str, (usize, usize)>::new();
    for &(person, reported) in assignments {
        let entry = people.entry(person).or_default();
        entry.0 += 1;
        if reported {
            entry.1 += 1;
        }
    }
    let total = people.len();
    let reported = people.values().filter(|(_, ready)| *ready > 0).count();
    let partial = people
        .values()
        .filter(|(assigned, ready)| *ready > 0 && ready < assigned)
        .count();
    PicSummary {
        total,
        reported,
        missing: total - reported,
        partial,
    }
}

fn pic_reporting_active(month: &str) -> bool {
    let bytes = month.as_bytes();
    let valid_length = bytes.len() == 7 || (bytes.len() == 10 && &bytes[7..] == b"-01");
    valid_length
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && matches!(
            &bytes[5..7],
            b"01"
                | b"02"
                | b"03"
                | b"04"
                | b"05"
                | b"06"
                | b"07"
                | b"08"
                | b"09"
                | b"10"
                | b"11"
                | b"12"
        )
        && &bytes[..7] >= b"2027-01".as_slice()
}

const TARGETS: [Option<bool>; 6] = [
    Some(true),
    Some(true),
    Some(false),
    Some(false),
    Some(false),
    None,
];

const PIC_ASSIGNMENTS: [(&str, bool); 6] = [
    ("PIC-A", true),
    ("PIC-A", false),
    ("PIC-B", true),
    ("PIC-C", true),
    ("PIC-D", false),
    ("PIC-E", false),
];

fn recent_months(year: u32, month: u32) -> Vec<(String, String)> {
    const MONTH_NAMES: [&str; 12] = [
        "Januari",
        "Februari",
        "Maret",
        "April",
        "Mei",
        "Juni",
        "Juli",
        "Agustus",
        "September",
        "Oktober",
        "November",
        "Desember",
    ];
    if !(1..=12).contains(&month) || year < 2 {
        return Vec::new();
    }
    let mut periods = Vec::with_capacity(12);
    for offset in 0..12 {
        let index = year * 12 + month - 1 - offset;
        let y = index / 12;
        let m = index % 12 + 1;
        periods.push((
            format!("{y:04}-{m:02}"),
            format!("{} {y}", MONTH_NAMES[(m - 1) as usize]),
        ));
    }
    periods
}

fn scoped_actions(month: &str, fixture_mode: bool) -> Vec<Action> {
    period_actions(month)
        .iter()
        .copied()
        .map(|action| Action {
            count: if fixture_mode { action.count } else { None },
            ..action
        })
        .collect()
}

fn period_actions(month: &str) -> &'static [Action] {
    if pic_reporting_active(month) {
        &ACTIONS
    } else {
        &ACTIONS[1..]
    }
}

#[cfg(target_arch = "wasm32")]
mod ui {
    use super::*;
    use leptos::prelude::*;

    fn label(filter: Filter) -> &'static str {
        match filter {
            Filter::All => "Semua",
            Filter::Attention => "Perlu tindakan",
            Filter::Unknown => "Belum tersedia",
            Filter::Clear => "Nihil",
        }
    }

    #[component]
    pub fn ActionableDashboard(route: RwSignal<String>, preview: bool) -> impl IntoView {
        let fixture_mode = crate::staging_session::local_origin();
        let filter = RwSignal::new(if fixture_mode {
            Filter::Attention
        } else {
            Filter::Unknown
        });
        // Pontianak uses UTC+07:00 throughout the year. Read the actual
        // hospital month in hosted builds; keep the isolated test fixture fixed.
        let clock = js_sys::Date::new(&(js_sys::Date::now() + 25_200_000.0).into());
        let periods = if fixture_mode {
            recent_months(2027, 1)
        } else {
            recent_months(clock.get_utc_full_year(), clock.get_utc_month() + 1)
        };
        let period = RwSignal::new(
            periods
                .first()
                .map(|(value, _)| value.clone())
                .unwrap_or_default(),
        );
        let staff = crate::native_session_client::production_origin() && !preview;
        let panel = crate::adaptive_layout::DetailPanel::new();
        let selected = RwSignal::new(None::<super::Action>);
        let query = RwSignal::new(String::new());
        let tab = RwSignal::new("summary");
        let settings_open = RwSignal::new(false);
        let layout_mode = RwSignal::new("standard");
        // Only panel visibility belongs in browser storage. Never persist records or session data.
        const PANELS: &str = "aureka:dashboard-panels:v1";
        let saved = window()
            .local_storage()
            .ok()
            .flatten()
            .and_then(|store| store.get_item(PANELS).ok().flatten())
            .and_then(|raw| serde_json::from_str::<[bool; 4]>(&raw).ok())
            .unwrap_or([true; 4]);
        let [show_actions, show_trend, show_progress, show_activity] = saved.map(RwSignal::new);
        let summary = NodeRef::<leptos::html::H2>::new();
        let priorities = NodeRef::<leptos::html::H2>::new();
        let trend = NodeRef::<leptos::html::H2>::new();
        let jump = move |target: NodeRef<leptos::html::H2>| {
            if let Some(heading) = target.get_untracked() {
                let _ = heading.focus();
                heading.scroll_into_view();
            }
        };
        let saved_ok = RwSignal::new(true);
        Effect::new(move |_| {
            let panels = [show_actions, show_trend, show_progress, show_activity].map(|v| v.get());
            let ok = window()
                .local_storage()
                .ok()
                .flatten()
                .is_some_and(|store| {
                    store
                        .set_item(PANELS, &serde_json::json!(panels).to_string())
                        .is_ok()
                });
            saved_ok.set(ok);
        });
        let targets = summarize_targets(if fixture_mode { &TARGETS } else { &[] });
        let people = summarize_pic(if fixture_mode { &PIC_ASSIGNMENTS } else { &[] });
        let attainment = targets.percentage.map_or_else(
            || "Belum dinilai".to_owned(),
            |value| format!("{value:.1}%").replace('.', ","),
        );
        let pic_value = if fixture_mode {
            format!("{} / {}", people.reported, people.total)
        } else {
            "—".to_owned()
        };
        let pic_detail = format!(
            "{} belum melapor · {} parsial",
            people.missing, people.partial
        );
        let target_detail = format!(
            "{} tercapai · {} belum tercapai · {} belum dinilai",
            targets.met, targets.miss, targets.unknown
        );
        let no_report = if staff {
            "Laporan belum tersedia"
        } else {
            "Sumber data belum terhubung"
        };
        let target_total = if fixture_mode {
            format!("{} profil aktif (contoh)", targets.total)
        } else {
            no_report.to_owned()
        };
        view! {
            <section id="actionable-dashboard" data-preview=(!fixture_mode).to_string() class="panel" aria-labelledby="dashboard-title"
                data-workspace-pattern="command-center"
                data-workspace-archetype="command-center"
                data-workspace-mode=move || layout_mode.get()
                on:keydown=move |event| {
                    if event.key() == "Escape" && layout_mode.get_untracked() == "focus" {
                        layout_mode.set("standard");
                    }
                }>
                <header class="dashboard-head">
                    <div>
                        {preview.then(|| view! {
                            <span id="dashboard-only-status" role="status">"Pratinjau · Data produksi belum terhubung"</span>
                        })}
                        <h1 id="dashboard-title">{if staff {"Dashboard"}else{"Dashboard mutu & keselamatan pasien"}}</h1>
                        {staff.then(||view!{
                            <crate::adaptive_layout::DetailToggle panel=panel/>
                            <p class="page-deck">"Mutu dan keselamatan pasien"</p>
                        })}
                        {fixture_mode.then(|| view! { <p class="intro">"Data contoh"</p> })}
                    </div>
                    <div class="dashboard-period">
                        <label for="dashboard-period">"Periode"</label>
                        <select id="dashboard-period" prop:value=move || period.get()
                            on:change=move |event| {selected.set(None);period.set(event_target_value(&event));}>
                            {periods.into_iter().map(|(value, label)| view! {
                                <option value=value>{label}</option>
                            }).collect_view()}
                        </select>
                    </div>
                    {staff.then(||view!{
                        <label class="priority-search">
                            <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="10" cy="10" r="7"/><path d="m15 15 6 6"/></svg>
                            <input type="search" placeholder="Cari prioritas…" aria-label="Cari prioritas" prop:value=move||query.get() disabled=move||!show_actions.get() on:input=move|ev|{query.set(event_target_value(&ev));selected.set(None);}/>
                        </label>
                    })}
                </header>
                <nav class="dashboard-jump" aria-label="Bagian dashboard">
                    <button type="button" aria-pressed=move||(tab.get()=="summary").to_string() on:click=move |_| {tab.set("summary");jump(summary);}>"Ringkasan"</button>
                    <button type="button" hidden=move || !show_actions.get() aria-pressed=move||(tab.get()=="priorities").to_string() on:click=move |_| {tab.set("priorities");jump(priorities);}>"Prioritas"</button>
                    <button type="button" hidden=move || !show_trend.get() aria-pressed=move||(tab.get()=="trend").to_string() on:click=move |_| {tab.set("trend");jump(trend);}>"Tren"</button>
                </nav>
                <div class="dashboard-toolbar">
                    <crate::adaptive_layout::WorkspaceLayoutControls mode=layout_mode/>
                    {staff.then(||view!{<crate::worksheet::ToolDirectory/>})}
                    <crate::workspace_tools::WorkspaceTools route=route/>
                    <button type="button" class="secondary" id="dashboard-settings-toggle"
                        aria-expanded=move || settings_open.get().to_string()
                        aria-controls="dashboard-settings"
                        on:click=move |_| settings_open.update(|open| *open = !*open)>"Atur dashboard"</button>

                </div>
                <section id="dashboard-settings" hidden=move || !settings_open.get()>
                    <h2>"Panel dashboard"</h2>
                    <p class="hint" role="status">{move || if saved_ok.get() { "Pilihan panel tersimpan di browser ini." } else { "Penyimpanan browser tidak tersedia. Perubahan berlaku sementara." }}</p>
                    <div class="dashboard-controls">
                        <label><input type="checkbox" prop:checked=move || show_actions.get()
                            on:change=move |event| { show_actions.set(event_target_checked(&event)); query.set(String::new()); selected.set(None); tab.set("summary"); }/>" Perhatian manajemen"</label>
                        <label><input type="checkbox" prop:checked=move || show_trend.get()
                            on:change=move |event| { show_trend.set(event_target_checked(&event)); tab.set("summary"); }/>" Tren mutu"</label>
                        <label><input type="checkbox" prop:checked=move || show_progress.get()
                            on:change=move |event| show_progress.set(event_target_checked(&event))/>" Progres PIC"</label>
                        <label><input type="checkbox" prop:checked=move || show_activity.get()
                            on:change=move |event| show_activity.set(event_target_checked(&event))/>" Aktivitas PIC"</label>
                    </div>
                    <button type="button" class="secondary" on:click=move |_| {
                        show_actions.set(true);
                        show_trend.set(true);
                        show_progress.set(true);
                        show_activity.set(true);
                    }>"Pulihkan default"</button>
                    <a class="workspace-shortcut" href="#/pengaturan/appearance">"Atur tampilan"</a>
                </section>
                {fixture_mode.then(|| view! { <p class="hint" role="note">"Data contoh, bukan capaian rumah sakit."</p> })}
                <div class="dashboard-workspace-quick" aria-label="Ruang kerja utama">
                    {[
                        ("Indikator mutu", "Pemantauan capaian dan pelaporan", "#/indikator-mutu"),
                        ("Keselamatan pasien", "Register dan investigasi insiden", "#/keselamatan-pasien"),
                        ("Manajemen risiko", "Daftar risiko dan pengendalian", "#/manajemen-risiko/register"),
                        ("Kinerja klinis", "Audit dan analisis pelayanan", "#/peningkatan-kinerja-klinis"),
                    ].into_iter().map(|(title, description, href)| view! {
                        <a href=href><strong>{title}</strong><span>{description}</span><span aria-hidden="true">"→"</span></a>
                    }).collect_view()}
                </div>
                <div class="frame-body">
                <div class="frame-canvas">
                <h2 tabindex="-1" node_ref=summary>"Ringkasan kinerja"</h2>
                <div id="dashboard-kpis" class="portal-grid">
                    <article id="dashboard-pic-kpi" class="portal-card"
                        hidden=move || !pic_reporting_active(&period.get())>
                        <h4>"PIC sudah melapor"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 4h12v17H6zM9 4V2h6v2M9 12l2 2 4-5"/></svg></h4>
                        <p><strong class="portal-value">{pic_value}</strong></p>
                        <p>{if fixture_mode { pic_detail } else { no_report.to_owned() }}</p>
                        <a class="workspace-shortcut" href="#/indikator-mutu/monitoring/kinerja-pic">"Monitoring PIC"</a>
                    </article>
                    <article id="dashboard-quality-kpi" class="portal-card">
                        <h4>"Indikator memenuhi standar"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 20h18M6 16v-5m6 5V4m6 12V8"/></svg></h4>
                        <p><strong class="portal-value">{attainment}</strong></p>
                        <p>{target_total}</p>
                        {fixture_mode.then(|| view! { <p>{target_detail}</p> })}
                        <a class="workspace-shortcut" href="#/indikator-mutu/hasil-capaian">"Lihat capaian"</a>
                    </article>
                    <article class="portal-card">
                        <h4>"IKP terbaru"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3l9 4v6q0 5-9 9-9-4-9-9V7zM12 8v5m0 3h.01"/></svg></h4>
                        <p><strong class="portal-value">"—"</strong></p>
                        <p>"Belum tersedia"</p>
                        <a class="workspace-shortcut" href="#/keselamatan-pasien/incidents">"Buka register"</a>
                    </article>
                    <article class="portal-card">
                        <h4>"Kandidat FMEA Reaktif"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3L2 21h20zM12 10v4m0 3h.01"/></svg></h4>
                        <p><strong class="portal-value">"—"</strong></p>
                        <p>"Belum tersedia"</p>
                        <a class="workspace-shortcut" href="#/keselamatan-pasien/fmea-reactive">"Buka antrean FMEA"</a>
                    </article>
                    {staff.then(||view!{
                        <article class="portal-card" hidden=move||pic_reporting_active(&period.get())>
                            <h4>"RTL menunggu evaluasi"<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M12 6v6l4 2"/></svg></h4>
                            <p><strong class="portal-value">"—"</strong></p>
                            <p>"Belum tersedia"</p>
                            <a class="workspace-shortcut" href="#/program/recommendations">"Tinjau RTL"</a>
                        </article>
                    })}
                </div>
                <p id="dashboard-pic-transition" class="hint"
                    hidden=move || pic_reporting_active(&period.get())>
                    "Kepatuhan pelaporan PIC mulai dihitung pada 2027."
                </p>
                <div class="dashboard-detail">
                <section id="dashboard-management" hidden=move || !show_actions.get()>
                <h2 tabindex="-1" node_ref=priorities>"Perhatian manajemen"</h2>
                <div class="portal-tabs" role="group" aria-label="Filter antrean pekerjaan">
                    {[Filter::All, Filter::Attention, Filter::Unknown, Filter::Clear]
                        .into_iter().map(|item| view! {
                            <button type="button" class="secondary"
                                aria-pressed=move || (filter.get() == item).to_string()
                                on:click=move |_| {filter.set(item);selected.set(None);}>
                                {label(item)} " " {move || visible_actions(&scoped_actions(&period.get(), fixture_mode), item).len().to_string()}
                            </button>
                        }).collect_view()}
                </div>
                <p class="hint">"Filter menghitung kategori. Tanda — berarti data belum tersedia."</p>
                <div id="dashboard-action-list" class="portal-grid" aria-live="polite">
                    {move || { let actions = scoped_actions(&period.get(), fixture_mode); let mut visible = visible_actions(&actions, filter.get());
                        let term=query.get().trim().to_lowercase();
                        visible.retain(|item|item.label.to_lowercase().contains(&term)); if visible.is_empty() { return view! { <p class="hint">"Tidak ada kategori pada filter ini."</p> }.into_any(); } visible.into_iter().map(|action| {
                        let state = status(action.count);
                        view! {
                            <article class="portal-card dashboard-action">
                                <h4>{if staff {view!{
                                <button type="button" class="priority-item" aria-pressed=move||selected.get().is_some_and(|v|v.label==action.label).to_string()
                                    on:click=move|_|{selected.set(Some(action));panel.reveal();}>{action.label}</button>
                            }.into_any()}else{action.label.into_any()}}</h4>
                                <p class="dashboard-action-count"><strong class="portal-value">
                                    {action.count.map(|count| count.to_string()).unwrap_or_else(|| "—".to_owned())}
                                </strong></p>
                                <p class="dashboard-action-state">{label(state)}</p>
                                <a class="workspace-shortcut" href=action.href aria-label=format!("Buka {}", action.label)>"Buka →"</a>
                            </article>
                        }
                    }).collect_view().into_any() }}
                </div>
                </section>
                <div class="dashboard-insights">
                <section id="dashboard-trend" hidden=move || !show_trend.get()>
                    <h2 tabindex="-1" node_ref=trend>"Tren pemenuhan standar mutu"</h2>
                    <p class="hint">"Belum ada rangkaian hasil bulanan yang dapat ditampilkan. Bulan tanpa nilai bukan nol."</p>
                    <a class="workspace-shortcut" href="#/indikator-mutu/hasil-capaian">"Hasil capaian"</a>
                </section>
                <section id="dashboard-pic-progress" hidden=move || !show_progress.get() || !pic_reporting_active(&period.get())>
                    <h2>"Progres pelaporan PIC"</h2>
                    <p class="hint">"Belum ada riwayat tanggal input yang dapat ditampilkan."</p>
                    <a class="workspace-shortcut" href="#/indikator-mutu/monitoring/kinerja-pic">"Monitoring PIC"</a>
                </section>
                <section id="dashboard-pic-activity" hidden=move || !show_activity.get() || !pic_reporting_active(&period.get())>
                    <h2>"Pelaporan PIC terbaru"</h2>
                    <p class="hint">"Belum ada aktivitas terverifikasi yang dapat ditampilkan."</p>
                    <a class="workspace-shortcut" href="#/indikator-mutu/monitoring/kinerja-pic">"Lihat semua"</a>
                </section>
                {(!fixture_mode && !staff).then(|| view! {
                    <section id="dashboard-source-status" aria-label="Ketersediaan data dashboard">
                        <h2>"Status sumber data"</h2>
                        <p role="status">{move || if pic_reporting_active(&period.get()) { "0 dari 4 sumber terhubung" } else { "0 dari 3 sumber terhubung" }}</p>
                        <ul>
                            <li hidden=move || !pic_reporting_active(&period.get())>"Pelaporan PIC — belum terhubung"</li>
                            <li>"Capaian indikator — belum terhubung"</li>
                            <li>"Keselamatan pasien — belum terhubung"</li>
                            <li>"Antrean operasional — belum terhubung"</li>
                        </ul>
                        <p class="hint">"— = belum tersedia, bukan nol."</p>
                    </section>
                })}
                </div>
                </div>
                </div>
                {staff.then(||view!{
                    <crate::adaptive_layout::ContextPanel panel=panel title="Detail prioritas">
                        <span class="context-tag">{move||period.get()}</span>
                        {move || {
                            let current=selected.get().unwrap_or_else(||scoped_actions(&period.get(),false)[0]);
                            view!{
                                <h3>{current.label}</h3>
                                <span class="context-label">"Ringkasan"</span>
                                <p>"Data resmi untuk periode ini belum tersedia. Buka modul terkait untuk meninjau sumber dan lembar kerja."</p>
                                <div class="priority-stats">
                                    <div><span>"Jumlah"</span><strong>"—"</strong></div>
                                    <div><span>"Status"</span><strong>{label(status(current.count))}</strong></div>
                                </div>
                                <a class="detail-link" href=current.href>"Buka modul"<span aria-hidden="true">"→"</span></a>
                            }
                        }}
                        <p class="context-note">"Ringkasan hanya menampilkan data agregat. Tanda — berarti data belum tersedia."</p>
                    </crate::adaptive_layout::ContextPanel>
                })}
                </div>
                <nav class="dashboard-links" aria-label="Analisis lanjutan">
                    <a class="workspace-shortcut" href="#/analitik-rumah-sakit">"Analitik lengkap"</a>
                    <a class="workspace-shortcut" href="#/nara-ai">"NARA"</a>
                </nav>
                {fixture_mode.then(|| view! { <p><a class="workspace-shortcut" href="#preview">"Laboratorium kalkulasi"</a></p> })}
            </section>
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use ui::ActionableDashboard;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_groups_preserve_source_order_and_unknown_is_not_zero() {
        assert_eq!(status(None), Filter::Unknown);
        assert_eq!(status(Some(0)), Filter::Clear);
        assert_eq!(status(Some(1)), Filter::Attention);
        let all = visible_actions(&ACTIONS, Filter::All);
        assert_eq!(all.len(), 8);
        assert_eq!(visible_actions(&ACTIONS, Filter::Attention).len(), 4);
        assert_eq!(visible_actions(&ACTIONS, Filter::Unknown).len(), 2);
        assert_eq!(visible_actions(&ACTIONS, Filter::Clear).len(), 2);
        assert_eq!(all[0].label, ACTIONS[0].label);
        assert_eq!(all[3].label, ACTIONS[7].label);
        assert_eq!(all[4].label, ACTIONS[3].label);
        assert_eq!(all[6].label, ACTIONS[4].label);
    }

    #[test]
    fn target_percentage_includes_unknown_profiles_but_all_unknown_is_unavailable() {
        let summary = summarize_targets(&TARGETS);
        assert_eq!(
            (summary.total, summary.met, summary.miss, summary.unknown),
            (6, 2, 3, 1)
        );
        assert_eq!(summary.percentage, Some(100.0 * 2.0 / 6.0));
        assert_eq!(summarize_targets(&[None, None]).percentage, None);
        assert_eq!(summarize_targets(&[]).percentage, None);
        assert_eq!(
            summarize_targets(&[Some(false), None]).percentage,
            Some(0.0)
        );
    }

    #[test]
    fn pic_summary_counts_unique_people_and_partial_assignments() {
        let summary = summarize_pic(&PIC_ASSIGNMENTS);
        assert_eq!(
            (
                summary.total,
                summary.reported,
                summary.missing,
                summary.partial
            ),
            (5, 3, 2, 1)
        );
        assert_eq!(summarize_pic(&[]).total, 0);
    }

    #[test]
    fn pic_transition_requires_valid_month_and_starts_january_2027() {
        assert!(!pic_reporting_active("2026-12"));
        assert!(pic_reporting_active("2027-01"));
        assert!(pic_reporting_active("2027-01-01"));
        assert!(!pic_reporting_active("2027-00"));
        assert!(!pic_reporting_active("2027-13"));
        assert!(!pic_reporting_active("2027-01-02"));
        assert!(!pic_reporting_active(""));
        assert!(!pic_reporting_active("２０２７-01"));
        assert_eq!(period_actions("2026-12").len(), 7);
        assert_eq!(period_actions("2027-01").len(), 8);
    }

    #[test]
    fn recent_periods_cross_year_boundary_without_future_months() {
        let periods = recent_months(2026, 12);
        assert_eq!(periods.len(), 12);
        assert_eq!(periods[0], ("2026-12".into(), "Desember 2026".into()));
        assert_eq!(periods[11].0, "2026-01");
        assert_eq!(recent_months(2027, 1)[1].0, "2026-12");
        assert!(recent_months(2027, 13).is_empty());
    }

    #[test]
    fn hosted_action_counts_are_never_fabricated() {
        let actions = scoped_actions("2027-01", false);
        assert_eq!(visible_actions(&actions, Filter::Unknown).len(), 8);
        assert!(visible_actions(&actions, Filter::Clear).is_empty());
        assert!(visible_actions(&actions, Filter::Attention).is_empty());
        assert_eq!(scoped_actions("2026-12", false).len(), 7);
    }

    #[test]
    fn each_fixture_has_an_explicit_workspace_route() {
        for action in ACTIONS {
            assert!(action.href.starts_with("#/"));
            assert_ne!(action.href, "#/dashboard");
        }
    }
}
