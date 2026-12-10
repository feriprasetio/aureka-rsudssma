//! Synthetic dashboard presentation slice. No clinical records or API access.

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
    pub fn ActionableDashboard() -> impl IntoView {
        let filter = RwSignal::new(Filter::Attention);
        view! {
            <section id="actionable-dashboard" class="panel" aria-labelledby="dashboard-title">
                <p class="eyebrow">"DASHBOARD / CONTOH SINTETIS"</p>
                <h1 id="dashboard-title">"Dashboard mutu & keselamatan pasien"</h1>
                <p class="intro">"Periode fiktif: Januari 2027 · Bukan data rumah sakit"</p>
                <p class="notice" role="note">
                    "Pratinjau tampilan antrean. Semua angka merupakan contoh; belum ada koneksi data atau pemeriksaan hak akses produksi."
                </p>
                <h2>"Perhatian manajemen"</h2>
                <div class="portal-tabs" role="group" aria-label="Filter antrean pekerjaan">
                    {[Filter::All, Filter::Attention, Filter::Unknown, Filter::Clear]
                        .into_iter().map(|item| view! {
                            <button type="button" class="secondary"
                                aria-pressed=move || (filter.get() == item).to_string()
                                on:click=move |_| filter.set(item)>
                                {label(item)} " " {visible_actions(&ACTIONS, item).len()}
                            </button>
                        }).collect_view()}
                </div>
                <p class="hint">"Jumlah pada filter adalah kategori pekerjaan, bukan jumlah kasus gabungan. — = belum tersedia, bukan nol."</p>
                <div id="dashboard-action-list" class="portal-grid" aria-live="polite">
                    {move || visible_actions(&ACTIONS, filter.get()).into_iter().map(|action| {
                        let state = status(action.count);
                        view! {
                            <article class="portal-card dashboard-action">
                                <h4>{action.label}</h4>
                                <p><strong class="portal-value">
                                    {action.count.map(|count| count.to_string()).unwrap_or_else(|| "—".to_owned())}
                                </strong></p>
                                <p>{label(state)}</p>
                                <a class="workspace-shortcut" href=action.href>"Buka ruang kerja (simulasi)"</a>
                            </article>
                        }
                    }).collect_view()}
                </div>
                <p><a class="workspace-shortcut" href="#preview">"Buka laboratorium sintetis"</a></p>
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
    fn each_fixture_has_an_explicit_workspace_route() {
        for action in ACTIONS {
            assert!(action.href.starts_with("#/"));
            assert_ne!(action.href, "#/dashboard");
        }
    }
}
