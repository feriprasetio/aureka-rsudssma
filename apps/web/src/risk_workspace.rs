//! Modern PMKP Risk Register 2026 & 5x5 Risk Matrix workspace.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiskRegisterItem {
    pub no: u32,
    pub title: String,
    pub impact_desc: String,
    pub unit: String,
    pub probability: u8,
    pub impact: u8,
    pub score: u8,
    pub grading: String,
    pub category: String,
    pub rtp_activity: String,
    pub rtp_target_time: String,
    pub rtp_owner: String,
    pub rtp_target_score: String,
}

fn score(likelihood: u8, impact: u8) -> Option<u8> {
    aureka_engine::catalog_rules::calculate_risk_score(i32::from(likelihood), i32::from(impact))
        .and_then(|score| u8::try_from(score).ok())
}

fn level(score: u8) -> &'static str {
    aureka_engine::catalog_rules::risk_level(i32::from(score))
}

pub fn parse_risk_register_json(raw: &str) -> Result<Vec<RiskRegisterItem>, String> {
    let parsed: serde_json::Value =
        serde_json::from_str(raw).map_err(|err| format!("Gagal membaca JSON risiko: {err}"))?;
    let Some(array) = parsed.as_array() else {
        return Err("Format data risk register tidak valid (harus berupa array).".to_owned());
    };
    let mut items = Vec::with_capacity(array.len());
    for (idx, row) in array.iter().enumerate() {
        let str_field = |key: &str| {
            row.get(key)
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned()
        };
        let u8_field = |key: &str| {
            row.get(key)
                .and_then(serde_json::Value::as_u64)
                .and_then(|v| u8::try_from(v).ok())
                .unwrap_or(0)
        };
        let no = row
            .get("n")
            .and_then(serde_json::Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or_else(|| u32::try_from(idx + 1).unwrap_or(0));
        let probability = u8_field("p");
        let impact = u8_field("i");
        let raw_score = u8_field("s");
        let computed_score = if raw_score > 0 {
            raw_score
        } else {
            score(probability, impact).unwrap_or(0)
        };
        let raw_grading = str_field("g");
        let grading = if raw_grading.is_empty() {
            level(computed_score).to_owned()
        } else {
            raw_grading
        };
        items.push(RiskRegisterItem {
            no,
            title: str_field("t"),
            impact_desc: str_field("d"),
            unit: str_field("u"),
            probability,
            impact,
            score: computed_score,
            grading,
            category: str_field("c"),
            rtp_activity: str_field("ra"),
            rtp_target_time: str_field("rt"),
            rtp_owner: str_field("rp"),
            rtp_target_score: str_field("rs"),
        });
    }
    Ok(items)
}

#[cfg(target_arch = "wasm32")]
fn grading_class(grading: &str) -> &'static str {
    match grading {
        "Sangat Tinggi" => "rr-badge rr-badge-vh",
        "Tinggi" => "rr-badge rr-badge-h",
        "Sedang" => "rr-badge rr-badge-m",
        "Rendah" => "rr-badge rr-badge-l",
        _ => "rr-badge rr-badge-vl",
    }
}

#[cfg(target_arch = "wasm32")]
fn cell_tone_class(score_val: u8) -> &'static str {
    match score_val {
        20..=25 => "rr-cell-vh",
        15..=19 => "rr-cell-h",
        10..=14 => "rr-cell-m",
        5..=9 => "rr-cell-l",
        _ => "rr-cell-vl",
    }
}

#[cfg(target_arch = "wasm32")]
fn dash_if_empty(value: &str) -> &str {
    if value.trim().is_empty() { "-" } else { value }
}

#[cfg(target_arch = "wasm32")]
mod ui {
    use super::*;
    use leptos::prelude::*;
    use std::collections::BTreeSet;

    const PAGE_SIZE: usize = 25;

    const LIKELIHOOD: [&str; 5] = [
        "Jarang",
        "Kemungkinan kecil",
        "Kemungkinan sedang",
        "Kemungkinan besar",
        "Hampir pasti terjadi",
    ];
    const IMPACT: [&str; 5] = [
        "Tidak signifikan",
        "Kecil",
        "Sedang",
        "Besar",
        "Katastropik",
    ];

    #[component]
    pub fn RiskWorkspace() -> impl IntoView {
        let active_tab = RwSignal::new("register".to_owned());
        let items = RwSignal::new(Vec::<RiskRegisterItem>::new());
        let loading = RwSignal::new(true);
        let error_msg = RwSignal::new(Option::<String>::None);

        // Register filters & UI state
        let search_query = RwSignal::new(String::new());
        let unit_filter = RwSignal::new(String::new());
        let category_filter = RwSignal::new(String::new());
        let grading_filter = RwSignal::new(String::new());
        let cell_filter = RwSignal::new(Option::<(u8, u8)>::None);
        let sort_by = RwSignal::new("score_desc".to_owned());
        let page = RwSignal::new(1_usize);
        let selected_no = RwSignal::new(Option::<u32>::None);
        let show_heatmap = RwSignal::new(true);

        // Calculator signals (preserved from source risk matrix)
        let likelihood = RwSignal::new(3_u8);
        let impact = RwSignal::new(3_u8);
        let residual_likelihood = RwSignal::new(0_u8);
        let residual_impact = RwSignal::new(0_u8);
        let inherent = move || score(likelihood.get(), impact.get());
        let residual = move || score(residual_likelihood.get(), residual_impact.get());

        // Fetch risk-register-2026.json on mount
        Effect::new(move |_| {
            wasm_bindgen_futures::spawn_local(async move {
                match gloo_net::http::Request::get("./risk-register-2026.json")
                    .send()
                    .await
                {
                    Ok(resp) if resp.ok() => match resp.text().await {
                        Ok(body) => match parse_risk_register_json(&body) {
                            Ok(parsed) => {
                                items.set(parsed);
                                error_msg.set(None);
                            }
                            Err(err) => error_msg.set(Some(err)),
                        },
                        Err(err) => {
                            error_msg.set(Some(format!("Gagal membaca respons data risiko: {err}")))
                        }
                    },
                    Ok(resp) => error_msg.set(Some(format!(
                        "Data risk register tidak dapat dimuat (HTTP {}).",
                        resp.status()
                    ))),
                    Err(err) => {
                        error_msg.set(Some(format!("Gagal memuat data risk register: {err}")))
                    }
                }
                loading.set(false);
            });
        });

        let units = Memo::new(move |_| {
            let set: BTreeSet<String> = items
                .get()
                .into_iter()
                .filter(|r| !r.unit.is_empty())
                .map(|r| r.unit)
                .collect();
            set.into_iter().collect::<Vec<_>>()
        });

        let categories = Memo::new(move |_| {
            let set: BTreeSet<String> = items
                .get()
                .into_iter()
                .filter(|r| !r.category.is_empty())
                .map(|r| r.category)
                .collect();
            set.into_iter().collect::<Vec<_>>()
        });

        let filtered_items = Memo::new(move |_| {
            let q = search_query.get().trim().to_lowercase();
            let u = unit_filter.get();
            let c = category_filter.get();
            let g = grading_filter.get();
            let cell = cell_filter.get();
            let sort = sort_by.get();

            let mut list: Vec<RiskRegisterItem> = items
                .get()
                .into_iter()
                .filter(|item| {
                    if !u.is_empty() && item.unit != u {
                        return false;
                    }
                    if !c.is_empty() && item.category != c {
                        return false;
                    }
                    if !g.is_empty() && item.grading != g {
                        return false;
                    }
                    if let Some((fp, fi)) = cell
                        && (item.probability != fp || item.impact != fi)
                    {
                        return false;
                    }
                    if !q.is_empty() {
                        let hay_no = item.no.to_string();
                        if !item.title.to_lowercase().contains(&q)
                            && !item.impact_desc.to_lowercase().contains(&q)
                            && !item.unit.to_lowercase().contains(&q)
                            && !item.category.to_lowercase().contains(&q)
                            && !hay_no.contains(&q)
                        {
                            return false;
                        }
                    }
                    true
                })
                .collect();

            match sort.as_str() {
                "score_asc" => list.sort_by(|a, b| a.score.cmp(&b.score).then(a.no.cmp(&b.no))),
                "no_asc" => list.sort_by_key(|a| a.no),
                "unit_asc" => list.sort_by(|a, b| {
                    a.unit
                        .cmp(&b.unit)
                        .then(b.score.cmp(&a.score))
                        .then(a.no.cmp(&b.no))
                }),
                _ => list.sort_by(|a, b| b.score.cmp(&a.score).then(a.no.cmp(&b.no))),
            }
            list
        });

        let summary_counts = Memo::new(move |_| {
            let all = items.get();
            let mut vh = 0_usize;
            let mut h = 0_usize;
            let mut m = 0_usize;
            let mut l = 0_usize;
            let mut unit_set = BTreeSet::new();
            for item in &all {
                match item.grading.as_str() {
                    "Sangat Tinggi" => vh += 1,
                    "Tinggi" => h += 1,
                    "Sedang" => m += 1,
                    _ => l += 1,
                }
                if !item.unit.is_empty() {
                    unit_set.insert(item.unit.as_str());
                }
            }
            (all.len(), vh, h, m, l, unit_set.len())
        });

        let matrix_counts = Memo::new(move |_| {
            let mut grid = [[0_usize; 5]; 5];
            let u = unit_filter.get();
            let c = category_filter.get();
            for item in items.get() {
                if !u.is_empty() && item.unit != u {
                    continue;
                }
                if !c.is_empty() && item.category != c {
                    continue;
                }
                if (1..=5).contains(&item.probability) && (1..=5).contains(&item.impact) {
                    grid[(item.probability - 1) as usize][(item.impact - 1) as usize] += 1;
                }
            }
            grid
        });

        let has_active_filters = move || {
            !search_query.get().trim().is_empty()
                || !unit_filter.get().is_empty()
                || !category_filter.get().is_empty()
                || !grading_filter.get().is_empty()
                || cell_filter.get().is_some()
        };

        let reset_filters = move |_| {
            search_query.set(String::new());
            unit_filter.set(String::new());
            category_filter.set(String::new());
            grading_filter.set(String::new());
            cell_filter.set(None);
            page.set(1);
        };

        let selected_item = Memo::new(move |_| {
            let target = selected_no.get()?;
            items.get().into_iter().find(|it| it.no == target)
        });

        view! {
            <section id="risk-workspace" class="rr-workspace" aria-label="Risk Register 2026">
                <header class="rr-header">
                    <div class="rr-header-copy">
                        <p class="rr-eyebrow">"PMKP • MANAJEMEN RISIKO 2026"</p>
                        <h2>"Risk Register RSUD Sultan Syarif Mohamad Alkadrie"</h2>
                        <p class="rr-subtitle">
                            "Inventarisasi risiko klinis, fasilitas, K3, dan operasional lintas unit beserta pemetaan matriks 5×5 dan rencana tindak pengendalian (RTP)."
                        </p>
                    </div>
                    <div class="rr-tabs" role="tablist" aria-label="Tampilan Risk Register">
                        <button
                            type="button"
                            role="tab"
                            class=move || if active_tab.get() == "register" { "rr-tab is-active" } else { "rr-tab" }
                            aria-selected=move || if active_tab.get() == "register" { "true" } else { "false" }
                            on:click=move |_| active_tab.set("register".to_owned())
                        >
                            "Daftar Risiko"
                        </button>
                        <button
                            type="button"
                            role="tab"
                            class=move || if active_tab.get() == "calculator" { "rr-tab is-active" } else { "rr-tab" }
                            aria-selected=move || if active_tab.get() == "calculator" { "true" } else { "false" }
                            on:click=move |_| active_tab.set("calculator".to_owned())
                        >
                            "Kalkulator Matriks"
                        </button>
                    </div>
                </header>

                {move || {
                    if active_tab.get() == "calculator" {
                        view! {
                            <div class="rr-calc-panel">
                                <div class="portal-grid">
                                    <article class="portal-card">
                                        <h4>"Risiko inheren"</h4>
                                        <label for="risk-likelihood">"Kemungkinan"</label>
                                        <select id="risk-likelihood" prop:value=move || likelihood.get().to_string()
                                            on:change=move |ev| likelihood.set(event_target_value(&ev).parse().unwrap_or(0))>
                                            {LIKELIHOOD.into_iter().enumerate().map(|(i, text)| view! {
                                                <option value=(i+1).to_string()>{format!("{} — {text}",i+1)}</option>
                                            }).collect_view()}
                                        </select>
                                        <label for="risk-impact">"Dampak"</label>
                                        <select id="risk-impact" prop:value=move || impact.get().to_string()
                                            on:change=move |ev| impact.set(event_target_value(&ev).parse().unwrap_or(0))>
                                            {IMPACT.into_iter().enumerate().map(|(i, text)| view! {
                                                <option value=(i+1).to_string()>{format!("{} — {text}",i+1)}</option>
                                            }).collect_view()}
                                        </select>
                                        <p id="risk-inherent" role="status" class="rr-calc-status">{move || inherent().map_or_else(
                                            || "Belum dinilai".to_owned(), |value| format!("{value} — {}",level(value)))}</p>
                                    </article>
                                    <article class="portal-card">
                                        <h4>"Risiko residual"</h4>
                                        <label for="risk-residual-likelihood">"Kemungkinan residual"</label>
                                        <select id="risk-residual-likelihood" prop:value=move || residual_likelihood.get().to_string()
                                            on:change=move |ev| residual_likelihood.set(event_target_value(&ev).parse().unwrap_or(0))>
                                            <option value="0">"Belum dinilai"</option>
                                            {LIKELIHOOD.into_iter().enumerate().map(|(i, text)| view! {
                                                <option value=(i+1).to_string()>{format!("{} — {text}",i+1)}</option>
                                            }).collect_view()}
                                        </select>
                                        <label for="risk-residual-impact">"Dampak residual"</label>
                                        <select id="risk-residual-impact" prop:value=move || residual_impact.get().to_string()
                                            on:change=move |ev| residual_impact.set(event_target_value(&ev).parse().unwrap_or(0))>
                                            <option value="0">"Belum dinilai"</option>
                                            {IMPACT.into_iter().enumerate().map(|(i, text)| view! {
                                                <option value=(i+1).to_string()>{format!("{} — {text}",i+1)}</option>
                                            }).collect_view()}
                                        </select>
                                        <p id="risk-residual" role="status" class="rr-calc-status">{move || residual().map_or_else(
                                            || "Belum dinilai".to_owned(), |value| format!("{value} — {}",level(value)))}</p>
                                    </article>
                                </div>
                                <div class="table-scroll">
                                    <table class="portal-table">
                                        <caption>"Skor sumber: baris kemungkinan, kolom dampak"</caption>
                                        <thead><tr><th scope="col">"Kemungkinan"</th>{(1..=5).map(|i|view!{<th scope="col">{i}</th>}).collect_view()}</tr></thead>
                                        <tbody>{(1_u8..=5).rev().map(|row|view!{
                                            <tr><th scope="row">{row}</th>{(1_u8..=5).map(|col|view!{
                                                <td title=level(score(row,col).unwrap_or(0))>{score(row,col)}</td>
                                            }).collect_view()}</tr>
                                        }).collect_view()}</tbody>
                                    </table>
                                </div>
                            </div>
                        }.into_any()
                    } else {
                        view! {
                            <div class="rr-kpi-grid" role="region" aria-label="Ringkasan Risk Register">
                                <button
                                    type="button"
                                    class=move || if grading_filter.get().is_empty() && cell_filter.get().is_none() { "rr-kpi-card is-selected" } else { "rr-kpi-card" }
                                    on:click=move |_| {
                                        grading_filter.set(String::new());
                                        cell_filter.set(None);
                                        page.set(1);
                                    }
                                >
                                    <span class="rr-kpi-label">"Total Risiko"</span>
                                    <strong class="rr-kpi-value">{move || summary_counts.get().0}</strong>
                                    <span class="rr-kpi-meta">{move || format!("{} unit terkait", summary_counts.get().5)}</span>
                                </button>
                                <button
                                    type="button"
                                    class=move || if grading_filter.get() == "Sangat Tinggi" { "rr-kpi-card rr-kpi-vh is-selected" } else { "rr-kpi-card rr-kpi-vh" }
                                    on:click=move |_| {
                                        grading_filter.set("Sangat Tinggi".to_owned());
                                        cell_filter.set(None);
                                        page.set(1);
                                    }
                                >
                                    <span class="rr-kpi-label">"Sangat Tinggi"</span>
                                    <strong class="rr-kpi-value">{move || summary_counts.get().1}</strong>
                                    <span class="rr-kpi-meta">"Skor 20–25"</span>
                                </button>
                                <button
                                    type="button"
                                    class=move || if grading_filter.get() == "Tinggi" { "rr-kpi-card rr-kpi-h is-selected" } else { "rr-kpi-card rr-kpi-h" }
                                    on:click=move |_| {
                                        grading_filter.set("Tinggi".to_owned());
                                        cell_filter.set(None);
                                        page.set(1);
                                    }
                                >
                                    <span class="rr-kpi-label">"Tinggi"</span>
                                    <strong class="rr-kpi-value">{move || summary_counts.get().2}</strong>
                                    <span class="rr-kpi-meta">"Skor 15–19"</span>
                                </button>
                                <button
                                    type="button"
                                    class=move || if grading_filter.get() == "Sedang" { "rr-kpi-card rr-kpi-m is-selected" } else { "rr-kpi-card rr-kpi-m" }
                                    on:click=move |_| {
                                        grading_filter.set("Sedang".to_owned());
                                        cell_filter.set(None);
                                        page.set(1);
                                    }
                                >
                                    <span class="rr-kpi-label">"Sedang"</span>
                                    <strong class="rr-kpi-value">{move || summary_counts.get().3}</strong>
                                    <span class="rr-kpi-meta">"Skor 10–14"</span>
                                </button>
                                <button
                                    type="button"
                                    class=move || if grading_filter.get() == "Rendah" { "rr-kpi-card rr-kpi-l is-selected" } else { "rr-kpi-card rr-kpi-l" }
                                    on:click=move |_| {
                                        grading_filter.set("Rendah".to_owned());
                                        cell_filter.set(None);
                                        page.set(1);
                                    }
                                >
                                    <span class="rr-kpi-label">"Rendah"</span>
                                    <strong class="rr-kpi-value">{move || summary_counts.get().4}</strong>
                                    <span class="rr-kpi-meta">"Skor 1–9"</span>
                                </button>
                            </div>

                            <div class="rr-heatmap-shell">
                                <div class="rr-heatmap-head">
                                    <div>
                                        <h3>"Peta Panas Matriks Risiko 5×5"</h3>
                                        <p class="rr-heatmap-sub">"Klik sel matriks untuk menyaring daftar risiko berdasarkan Kemungkinan (P) × Dampak (I)."</p>
                                    </div>
                                    <button
                                        type="button"
                                        class="rr-ghost-btn"
                                        on:click=move |_| show_heatmap.update(|v| *v = !*v)
                                    >
                                        {move || if show_heatmap.get() { "Sembunyikan peta" } else { "Tampilkan peta" }}
                                    </button>
                                </div>
                                {move || show_heatmap.get().then(|| view! {
                                    <div class="rr-matrix-wrap">
                                        <table class="rr-matrix" aria-label="Peta panas matriks risiko 5 kali 5">
                                            <thead>
                                                <tr>
                                                    <th scope="col" class="rr-matrix-corner">"P \\ I"</th>
                                                    <th scope="col">"1 • Tidak Signifikan"</th>
                                                    <th scope="col">"2 • Kecil"</th>
                                                    <th scope="col">"3 • Sedang"</th>
                                                    <th scope="col">"4 • Besar"</th>
                                                    <th scope="col">"5 • Katastropik"</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {(1_u8..=5).rev().map(|p| {
                                                    let p_label = LIKELIHOOD[(p - 1) as usize];
                                                    view! {
                                                        <tr>
                                                            <th scope="row" class="rr-matrix-rowhead">{format!("{p} • {p_label}")}</th>
                                                            {(1_u8..=5).map(|i| {
                                                                let s = score(p, i).unwrap_or(0);
                                                                let tone = cell_tone_class(s);
                                                                let is_active = move || cell_filter.get() == Some((p, i));
                                                                let count = move || matrix_counts.get()[(p - 1) as usize][(i - 1) as usize];
                                                                view! {
                                                                    <td>
                                                                        <button
                                                                            type="button"
                                                                            class=move || if is_active() { format!("rr-cell {tone} is-active") } else { format!("rr-cell {tone}") }
                                                                            title=format!("P={p}, I={i} • Skor {s} ({})", level(s))
                                                                            on:click=move |_| {
                                                                                if cell_filter.get() == Some((p, i)) {
                                                                                    cell_filter.set(None);
                                                                                } else {
                                                                                    cell_filter.set(Some((p, i)));
                                                                                    grading_filter.set(String::new());
                                                                                }
                                                                                page.set(1);
                                                                            }
                                                                        >
                                                                            <span class="rr-cell-count">{count}</span>
                                                                            <span class="rr-cell-score">{format!("Skor {s}")}</span>
                                                                        </button>
                                                                    </td>
                                                                }
                                                            }).collect_view()}
                                                        </tr>
                                                    }
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                })}
                            </div>

                            <div class="rr-toolbar" role="search" aria-label="Filter Risk Register">
                                <div class="rr-search-box">
                                    <label for="rr-search" class="rr-sr-only">"Cari risiko"</label>
                                    <input
                                        id="rr-search"
                                        type="search"
                                        placeholder="Cari risiko, dampak pasien, unit, atau nomor..."
                                        prop:value=move || search_query.get()
                                        on:input=move |ev| {
                                            search_query.set(event_target_value(&ev));
                                            page.set(1);
                                        }
                                    />
                                </div>
                                <div class="rr-filter-row">
                                    <select
                                        aria-label="Filter unit terkait"
                                        prop:value=move || unit_filter.get()
                                        on:change=move |ev| {
                                            unit_filter.set(event_target_value(&ev));
                                            page.set(1);
                                        }
                                    >
                                        <option value="">"Semua unit (54)"</option>
                                        {move || units.get().into_iter().map(|u| {
                                            let label = u.clone();
                                            view! { <option value=u>{label}</option> }
                                        }).collect_view()}
                                    </select>
                                    <select
                                        aria-label="Filter kategori risiko"
                                        prop:value=move || category_filter.get()
                                        on:change=move |ev| {
                                            category_filter.set(event_target_value(&ev));
                                            page.set(1);
                                        }
                                    >
                                        <option value="">"Semua kategori (13)"</option>
                                        {move || categories.get().into_iter().map(|c| {
                                            let label = c.clone();
                                            view! { <option value=c>{label}</option> }
                                        }).collect_view()}
                                    </select>
                                    <select
                                        aria-label="Filter grading risiko"
                                        prop:value=move || grading_filter.get()
                                        on:change=move |ev| {
                                            grading_filter.set(event_target_value(&ev));
                                            cell_filter.set(None);
                                            page.set(1);
                                        }
                                    >
                                        <option value="">"Semua grading"</option>
                                        <option value="Sangat Tinggi">"Sangat Tinggi"</option>
                                        <option value="Tinggi">"Tinggi"</option>
                                        <option value="Sedang">"Sedang"</option>
                                        <option value="Rendah">"Rendah"</option>
                                    </select>
                                    <select
                                        aria-label="Urutkan risiko"
                                        prop:value=move || sort_by.get()
                                        on:change=move |ev| {
                                            sort_by.set(event_target_value(&ev));
                                            page.set(1);
                                        }
                                    >
                                        <option value="score_desc">"Skor tertinggi"</option>
                                        <option value="score_asc">"Skor terendah"</option>
                                        <option value="unit_asc">"Unit (A–Z)"</option>
                                        <option value="no_asc">"Nomor urut"</option>
                                    </select>
                                    {move || has_active_filters().then(|| view! {
                                        <button type="button" class="rr-reset-btn" on:click=reset_filters>
                                            "Reset filter"
                                        </button>
                                    })}
                                </div>
                            </div>

                            {move || {
                                if loading.get() {
                                    return view! {
                                        <div class="rr-state-box" role="status">"Memuat data Risk Register 2026..."</div>
                                    }.into_any();
                                }
                                if let Some(err) = error_msg.get() {
                                    return view! {
                                        <div class="rr-state-box rr-state-error" role="alert">{err}</div>
                                    }.into_any();
                                }

                                let list = filtered_items.get();
                                let total = list.len();
                                if total == 0 {
                                    return view! {
                                        <div class="rr-state-box" role="status">
                                            "Tidak ada risiko yang cocok dengan filter saat ini."
                                        </div>
                                    }.into_any();
                                }

                                let total_pages = total.div_ceil(PAGE_SIZE).max(1);
                                let cur_page = page.get().clamp(1, total_pages);
                                let start = (cur_page - 1) * PAGE_SIZE;
                                let end = (start + PAGE_SIZE).min(total);
                                let slice = list[start..end].to_vec();

                                view! {
                                    <div class="rr-results-meta">
                                        <span>{format!("Menampilkan {}–{} dari {} risiko", start + 1, end, total)}</span>
                                        {move || cell_filter.get().map(|(fp, fi)| view! {
                                            <span class="rr-active-chip">
                                                {format!("Sel Matriks P={fp} × I={fi}")}
                                            </span>
                                        })}
                                    </div>

                                    {move || selected_item.get().map(|detail| view! {
                                        <aside class="rr-detail-card" aria-label="Detail Risiko Terpilih">
                                            <div class="rr-detail-head">
                                                <div>
                                                    <span class="rr-detail-no">{format!("Risiko #{}", detail.no)}</span>
                                                    <h3>{detail.title.clone()}</h3>
                                                </div>
                                                <button
                                                    type="button"
                                                    class="rr-ghost-btn"
                                                    on:click=move |_| selected_no.set(None)
                                                >
                                                    "Tutup"
                                                </button>
                                            </div>
                                            <p class="rr-detail-desc">{dash_if_empty(&detail.impact_desc).to_owned()}</p>
                                            <div class="rr-detail-meta-grid">
                                                <div>
                                                    <span class="rr-detail-k">"Unit Terkait"</span>
                                                    <strong>{dash_if_empty(&detail.unit).to_owned()}</strong>
                                                </div>
                                                <div>
                                                    <span class="rr-detail-k">"Kategori Risiko"</span>
                                                    <strong>{dash_if_empty(&detail.category).to_owned()}</strong>
                                                </div>
                                                <div>
                                                    <span class="rr-detail-k">"Penilaian (P × I)"</span>
                                                    <strong>{format!("P={} × I={} • Skor {}", detail.probability, detail.impact, detail.score)}</strong>
                                                </div>
                                                <div>
                                                    <span class="rr-detail-k">"Risk Grading"</span>
                                                    <span class=grading_class(&detail.grading)>{detail.grading.clone()}</span>
                                                </div>
                                            </div>
                                            <div class="rr-rtp-box">
                                                <h4>"Rencana Tindak Pengendalian (RTP)"</h4>
                                                <div class="rr-rtp-grid">
                                                    <div>
                                                        <span class="rr-detail-k">"Aktivitas Pengendalian"</span>
                                                        <p>{dash_if_empty(&detail.rtp_activity).to_owned()}</p>
                                                    </div>
                                                    <div>
                                                        <span class="rr-detail-k">"Target Waktu"</span>
                                                        <p>{dash_if_empty(&detail.rtp_target_time).to_owned()}</p>
                                                    </div>
                                                    <div>
                                                        <span class="rr-detail-k">"Penanggung Jawab"</span>
                                                        <p>{dash_if_empty(&detail.rtp_owner).to_owned()}</p>
                                                    </div>
                                                    <div>
                                                        <span class="rr-detail-k">"Target Penurunan Scoring"</span>
                                                        <p>{dash_if_empty(&detail.rtp_target_score).to_owned()}</p>
                                                    </div>
                                                </div>
                                            </div>
                                        </aside>
                                    })}

                                    <div class="rr-table-wrap">
                                        <table class="rr-table">
                                            <thead>
                                                <tr>
                                                    <th scope="col" class="rr-col-no">"No"</th>
                                                    <th scope="col">"Risiko Teridentifikasi & Dampak Pasien"</th>
                                                    <th scope="col">"Unit Terkait"</th>
                                                    <th scope="col">"Kategori"</th>
                                                    <th scope="col" class="rr-col-num">"P×I"</th>
                                                    <th scope="col" class="rr-col-score">"Skor & Grading"</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {slice.into_iter().map(|item| {
                                                    let row_no = item.no;
                                                    let is_sel = move || selected_no.get() == Some(row_no);
                                                    let badge_cls = grading_class(&item.grading);
                                                    view! {
                                                        <tr
                                                            class=move || if is_sel() { "rr-row is-selected" } else { "rr-row" }
                                                            on:click=move |_| {
                                                                if selected_no.get() == Some(row_no) {
                                                                    selected_no.set(None);
                                                                } else {
                                                                    selected_no.set(Some(row_no));
                                                                }
                                                            }
                                                        >
                                                            <td class="rr-col-no">{item.no}</td>
                                                            <td class="rr-col-title">
                                                                <strong class="rr-risk-title">{item.title}</strong>
                                                                <p class="rr-risk-desc">{dash_if_empty(&item.impact_desc).to_owned()}</p>
                                                            </td>
                                                            <td>
                                                                <span class="rr-unit-chip">{dash_if_empty(&item.unit).to_owned()}</span>
                                                            </td>
                                                            <td class="rr-col-cat">{dash_if_empty(&item.category).to_owned()}</td>
                                                            <td class="rr-col-num">{format!("{}×{}", item.probability, item.impact)}</td>
                                                            <td class="rr-col-score">
                                                                <div class="rr-score-stack">
                                                                    <span class="rr-score-num">{item.score}</span>
                                                                    <span class=badge_cls>{item.grading}</span>
                                                                </div>
                                                            </td>
                                                        </tr>
                                                    }
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>

                                    <nav class="rr-pagination" aria-label="Navigasi halaman Risk Register">
                                        <button
                                            type="button"
                                            class="rr-page-btn"
                                            disabled=move || cur_page <= 1
                                            on:click=move |_| page.set(cur_page.saturating_sub(1).max(1))
                                        >
                                            "Sebelumnya"
                                        </button>
                                        <span class="rr-page-info">{format!("Halaman {cur_page} dari {total_pages}")}</span>
                                        <button
                                            type="button"
                                            class="rr-page-btn"
                                            disabled=move || cur_page >= total_pages
                                            on:click=move |_| page.set((cur_page + 1).min(total_pages))
                                        >
                                            "Berikutnya"
                                        </button>
                                    </nav>
                                }.into_any()
                            }}
                        }.into_any()
                    }
                }}
            </section>
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use ui::RiskWorkspace;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_matrix_scores_are_unique_and_match_source_rows() {
        let mut values = Vec::new();
        for row in 1..=5 {
            for col in 1..=5 {
                values.push(score(row, col).unwrap());
            }
        }
        assert_eq!(
            values,
            vec![
                1, 3, 6, 12, 20, 2, 7, 11, 15, 21, 4, 9, 13, 18, 22, 5, 10, 16, 19, 24, 8, 14, 17,
                23, 25
            ]
        );
        values.sort_unstable();
        assert_eq!(values, (1..=25).collect::<Vec<_>>());
        assert_eq!(score(0, 1), None);
        assert_eq!(score(1, 0), None);
        assert_eq!(score(6, 1), None);
        assert_eq!(score(1, 6), None);
    }

    #[test]
    fn risk_level_boundaries_match_source() {
        for (value, expected) in [
            (1, "Sangat Rendah"),
            (4, "Sangat Rendah"),
            (5, "Rendah"),
            (9, "Rendah"),
            (10, "Sedang"),
            (14, "Sedang"),
            (15, "Tinggi"),
            (19, "Tinggi"),
            (20, "Sangat Tinggi"),
            (25, "Sangat Tinggi"),
        ] {
            assert_eq!(level(value), expected);
        }
    }

    #[test]
    fn parses_risk_register_json_records() {
        let sample = r#"[{"n":1,"t":"Kegagalan Proses Sterilisasi","d":"Infeksi silang","u":"CSSD","p":3,"i":5,"s":23,"g":"Sangat Tinggi","c":"Risiko Keselamatan Pasien (Klinis)","ra":"","rt":"","rp":"","rs":""}]"#;
        let parsed = parse_risk_register_json(sample).expect("valid json");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].no, 1);
        assert_eq!(parsed[0].title, "Kegagalan Proses Sterilisasi");
        assert_eq!(parsed[0].score, 23);
        assert_eq!(parsed[0].grading, "Sangat Tinggi");
    }
}
