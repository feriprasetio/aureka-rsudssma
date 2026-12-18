//! Bounded, numeric-only worksheets. Only validated numeric rows are saved, never formulas or raw files.
use crate::clinical_pathway_advisory::{Measure, calculate};
use crate::spm_advisory::{annual_text, month_text, monthly};
use aureka_engine::{
    incident_grading as ikp, oppe_score, patient_analytics, realcost, risk_workflow, tabular,
};
use serde_json::json;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Coverage,
    Risk,
    Fmea,
    Incident,
    Spm,
    Pathway,
    Oppe,
    Cost,
}

impl Tool {
    pub(crate) fn spec(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Coverage => (
                "Cakupan pelayanan",
                "teramati;memenuhi_syarat",
                "Jumlah teramati tidak boleh melebihi jumlah yang memenuhi syarat.",
            ),
            Self::Risk => (
                "Skor risiko inheren",
                "kemungkinan;dampak",
                "Masukkan kedua faktor dengan skala 1–5. Status risiko tidak berubah.",
            ),
            Self::Fmea => (
                "Prioritas FMEA",
                "keparahan;kejadian;deteksi",
                "Masukkan ketiga faktor dengan skala 1–5.",
            ),
            Self::Incident => (
                "Grading insiden",
                "sentinel;kemungkinan;dampak",
                "Sentinel 1 untuk ya dan 0 untuk tidak. Kemungkinan 1–5 dari sangat jarang hingga sangat sering. Dampak 1–5 dari tidak signifikan hingga katastropik. Hasil perlu telaah tim keselamatan.",
            ),
            Self::Spm => (
                "Proporsi SPM",
                "bulan;pembilang;penyebut",
                "Satu baris per bulan (1–12). Bulan tanpa pengukuran dapat dilewati. Ringkasan menggunakan penyebut gabungan.",
            ),
            Self::Pathway => (
                "Kepatuhan layanan PPA",
                "patuh;tidak_patuh;tertunda;eksklusi_tervalidasi",
                "Masukkan empat jumlah 0–1.000 per kelompok layanan PPA. Hanya gunakan eksklusi tervalidasi.",
            ),
            Self::Oppe => (
                "Domain manual OPPE",
                "triwulan;baik;perlu_telaah;data_kurang;tertunda",
                "Jumlah butir yang berlaku per triwulan (1–4), maksimal 1.000 per kolom. Keluarkan rapat tahunan sebelum triwulan keempat. Hasil ini hanya untuk domain manual.",
            ),
            Self::Cost => (
                "Rekonsiliasi Real Cost",
                "tarif_rs;tarif_inacbg;total_tarif;poli_eks;total_billing;biaya_1;biaya_2;biaya_3;biaya_4;biaya_5;biaya_6;biaya_7;biaya_8;biaya_9;biaya_10;biaya_11;biaya_12;biaya_13;biaya_14;biaya_15;biaya_16;biaya_17;biaya_18;billing_1;billing_2;billing_3;billing_4;billing_5;billing_6;billing_7;billing_8;billing_9;billing_10;billing_11;billing_12;billing_13;billing_14;billing_15;billing_16;billing_17;billing_18",
                "Gunakan rupiah bulat untuk seluruh 18 pasang komponen biaya dan billing sesuai urutan sumber. Hanya untuk baris dengan rincian billing lengkap.",
            ),
        }
    }
}

#[derive(Debug)]
struct Sheet {
    cells: serde_json::Value,
    data: String,
    results: String,
    lines: Vec<String>,
    summary: String,
}
fn run(tool: Tool, input: &str) -> Result<Sheet, String> {
    if input.len() > 65536 {
        return Err("Ukuran maksimal 64 KiB.".into());
    }
    let header = tool.spec().1;
    let mut rows = input.trim_start_matches('\u{feff}').lines();
    if rows.next() != Some(header) {
        return Err("Nama atau urutan kolom tidak sesuai templat.".into());
    }
    let width = header.split(';').count();
    let mut data = Vec::new();
    let mut results = Vec::new();
    let mut lines = Vec::new();
    let mut months = Vec::new();
    let mut seen = [false; 12];
    for (i, row) in rows.enumerate() {
        if row.trim().is_empty() {
            continue;
        }
        if lines.len() >= 250 {
            return Err("Maksimal 250 baris data.".into());
        }
        let err = |why: &str| format!("Baris {} — {why}", i + 2);
        let nums = row
            .split(';')
            .map(|raw| {
                let v = raw.trim();
                v.parse::<u64>()
                    .ok()
                    .filter(|n| *n <= 1_000_000_000_000 && v.bytes().all(|b| b.is_ascii_digit()))
                    .ok_or_else(|| {
                        err("Gunakan bilangan bulat 0–1.000.000.000.000 tanpa pemisah ribuan.")
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if nums.len() != width {
            return Err(err("Jumlah kolom tidak sesuai templat."));
        }
        let factor = |n: u64| {
            if (1..=5).contains(&n) {
                Ok(n as i32)
            } else {
                Err(err("Skala harus 1–5."))
            }
        };
        let text = match tool {
            Tool::Coverage => {
                if nums[0] > nums[1] {
                    return Err(err("Jumlah teramati terlalu besar."));
                }
                patient_analytics::coverage(nums[0] as f64, nums[1] as f64)
                    .map_or_else(|| "Belum dapat dihitung".into(), |n| format!("{n:.2}%"))
            }
            Tool::Risk => {
                let r = risk_workflow::recalculate_risk_register(
                    factor(nums[0])?,
                    factor(nums[1])?,
                    None,
                    None,
                    "Open",
                )
                .map_err(|_| err("Risiko tidak valid."))?;
                format!("{} · {}", r.risk_score, r.risk_level)
            }
            Tool::Fmea => {
                let r = risk_workflow::recalculate_fmea(
                    factor(nums[0])?,
                    factor(nums[1])?,
                    factor(nums[2])?,
                )
                .map_err(|_| err("FMEA tidak valid."))?;
                format!("RPN {} · Prioritas {}", r.rpn, r.priority)
            }
            Tool::Incident => {
                if nums[0] > 1 {
                    return Err(err("Sentinel harus 0 atau 1."));
                }
                let input = ikp::IncidentInput {
                    incident_type: if nums[0] == 1 { "Sentinel" } else { "" }.into(),
                    likelihood: [
                        "Sangat jarang",
                        "Jarang",
                        "Mungkin",
                        "Sering",
                        "Sangat sering",
                    ][factor(nums[1])? as usize - 1]
                        .into(),
                    impact: [
                        "Tidak signifikan",
                        "Minor",
                        "Moderat",
                        "Mayor",
                        "Katastropik",
                    ][factor(nums[2])? as usize - 1]
                        .into(),
                };
                let r = ikp::grade(&input).ok_or_else(|| err("Grading tidak tersedia."))?;
                format!("{} · {} · {} · {}", r.label, r.level, r.action, r.deadline)
            }
            Tool::Spm => {
                if !(1..=12).contains(&nums[0])
                    || std::mem::replace(&mut seen[nums[0] as usize - 1], true)
                {
                    return Err(err("Bulan harus unik dari 1 hingga 12."));
                }
                if nums[1] > nums[2] {
                    return Err(err("Pembilang melebihi penyebut."));
                }
                let value = monthly(nums[0] as u8, &nums[1].to_string(), &nums[2].to_string());
                let text = month_text(&value);
                months.push(value);
                format!("Bulan {} · {text}", nums[0])
            }
            Tool::Pathway => {
                if nums.iter().any(|n| *n > 1000) {
                    return Err(err("Maksimal 1.000 per kolom."));
                }
                let rate = calculate(Measure::Ppa, std::array::from_fn(|i| nums[i] as usize));
                rate.percentage.map_or_else(
                    || "Belum dapat dihitung".into(),
                    |n| format!("{}/{} · {n:.2}%", rate.numerator, rate.denominator),
                )
            }
            Tool::Oppe => {
                if !(1..=4).contains(&nums[0]) || nums[1..].iter().any(|n| *n > 1000) {
                    return Err(err("Periksa triwulan dan jumlah butir."));
                }
                let r = oppe_score::manual_counts(
                    nums[1] as u32,
                    nums[2] as u32,
                    nums[3] as u32,
                    nums[4] as u32,
                )
                .ok_or_else(|| err("Jumlah butir terlalu besar."))?;
                format!(
                    "TW {} · {} · {}",
                    nums[0],
                    r.label,
                    r.score.map_or_else(|| "—".into(), |v| format!("{v:.2}%"))
                )
            }
            Tool::Cost => {
                let r = realcost::reconcile_episodes(&[realcost::EpisodeFacts {
                    tarif_rs: nums[0] as f64,
                    tariff_inacbg: nums[1] as f64,
                    total_tarif: nums[2] as f64,
                    tarif_poli_eks: nums[3] as f64,
                    billing_group_total_tarif_rs: Some(nums[4] as f64),
                    has_billing_group: true,
                    costs: std::array::from_fn(|j| nums[5 + j] as f64),
                    billing: std::array::from_fn(|j| Some(nums[23 + j] as f64)),
                }]);
                let failed = [
                    ("total komponen", r.component_total_mismatch_count),
                    ("komponen billing", r.c2_billing_group_mismatch_count),
                    ("total billing", r.c2_total_tarif_mismatch_count),
                    ("paket", r.total_tarif_vs_package_mismatch_count),
                ]
                .into_iter()
                .filter_map(|(label, n)| (n > 0).then_some(label))
                .collect::<Vec<_>>();
                if failed.is_empty() {
                    "Sesuai toleransi".into()
                } else {
                    format!("Periksa {}", failed.join(", "))
                }
            }
        };
        let values = nums.iter().map(|n| json!(n)).collect::<Vec<_>>();
        let mut result = values.clone();
        result.push(json!(text));
        results.push(result);
        data.push(values);
        lines.push(text);
    }
    if lines.is_empty() {
        return Err("Tambahkan setidaknya satu baris data.".into());
    }
    let mut headers = header.split(';').map(|s| json!(s)).collect::<Vec<_>>();
    let csv = tabular::csv_table(&headers, &data);
    let cells = serde_json::Value::Array(data.into_iter().map(serde_json::Value::Array).collect());
    headers.push(json!("hasil_lokal"));
    let results = tabular::csv_table(&headers, &results);
    let summary = if tool == Tool::Spm {
        annual_text(&months)
    } else {
        format!("{} baris dihitung", lines.len())
    };
    Ok(Sheet {
        cells,
        data: csv,
        results,
        lines,
        summary,
    })
}

#[cfg(target_arch = "wasm32")]
mod ui {
    use super::*;
    use crate::workbook_workspace::data_url;
    use aureka_contracts::{Module, navigation::Destination};
    use leptos::prelude::*;
    use wasm_bindgen_futures::JsFuture;

    pub fn for_route(dest: &Destination) -> Option<Tool> {
        use Module::*;
        Some(match (dest.module, dest.section.as_str()) {
            (Risk, "register" | "overview") => Tool::Risk,
            (Risk, "fmea" | "fmea-overview") | (Safety, "fmea-reactive") => Tool::Fmea,
            (Safety, "incidents" | "investigation") => Tool::Incident,
            (Clinical, "realcost") => Tool::Cost,
            (Clinical, "audit-pathway" | "pathway-analysis" | "pathway-manual") => Tool::Pathway,
            (Staff, "oppe-fppe") => Tool::Oppe,
            (Quality, "spm") => Tool::Spm,
            (Patients, "patterns" | "visite" | "pemulangan" | "readmisi")
            | (
                Quality,
                "quality-overview" | "result-unit" | "quality-reporting" | "audit-indicators",
            ) => Tool::Coverage,
            _ => return None,
        })
    }

    const TOOL_ROUTES: [&str; 8] = [
        "#/indikator-mutu/spm",
        "#/keselamatan-pasien/incidents",
        "#/manajemen-risiko/register",
        "#/manajemen-risiko/fmea",
        "#/peningkatan-kinerja-klinis/clinical-pathway",
        "#/peningkatan-kinerja-klinis/realcost",
        "#/sumber-daya-manusia/oppe-fppe",
        "#/pasien/statistik/ringkasan",
    ];

    #[component]
    pub fn ToolDirectory() -> impl IntoView {
        view! {
            <details class="tool-directory">
                <summary>"Alat hitung dan lembar kerja"</summary>
                <nav aria-label="Alat hitung">
                    {TOOL_ROUTES.into_iter().filter_map(|href|{
                        let tool=for_route(&aureka_contracts::navigation::resolve_workspace_hash(href))?;
                        Some(view!{<a href=href>{tool.spec().0}</a>})
                    }).collect_view()}
                </nav>
            </details>
        }
    }

    type Login = aureka_engine::native_session::Login;
    const INVALID: &str = "Respons lembar kerja tidak valid. Muat ulang lembar kerja.";
    const UNAVAILABLE: &str = "Koneksi terputus. Periksa jaringan, lalu muat ulang lembar kerja.";

    async fn exchange(
        token: &str,
        section: &str,
        month: &str,
        save: Option<(u64, serde_json::Value)>,
    ) -> Result<(u64, Vec<Vec<u64>>), &'static str> {
        let controller = web_sys::AbortController::new().map_err(|_| UNAVAILABLE)?;
        let signal = controller.signal();
        let timer = leptos::leptos_dom::helpers::set_timeout_with_handle(
            move || controller.abort(),
            std::time::Duration::from_secs(20),
        )
        .map_err(|_| UNAVAILABLE)?;
        let result = send(token, section, month, save, &signal).await;
        timer.clear();
        if signal.aborted() {
            return Err(
                "Waktu permintaan habis. Periksa versi terakhir sebelum menyimpan kembali.",
            );
        }
        result
    }

    async fn send(
        token: &str,
        section: &str,
        month: &str,
        save: Option<(u64, serde_json::Value)>,
        signal: &web_sys::AbortSignal,
    ) -> Result<(u64, Vec<Vec<u64>>), &'static str> {
        let origin = crate::native_session_client::managed_google_api().ok_or(UNAVAILABLE)?;
        let mut request = json!({"section":section,"month":month,"action":"load"});
        if let Some((version, rows)) = &save {
            request["action"] = json!("save");
            request["revision"] = json!(version);
            request["rows"] = rows.clone();
        }
        let response = gloo_net::http::Request::post(&format!("{origin}/api/v1/worksheets"))
            .abort_signal(Some(signal))
            .credentials(web_sys::RequestCredentials::Omit)
            .cache(web_sys::RequestCache::NoStore)
            .mode(web_sys::RequestMode::Cors)
            .redirect(web_sys::RequestRedirect::Error)
            .header("Authorization", &format!("Bearer {token}"))
            .json(&request)
            .map_err(|_| INVALID)?
            .send()
            .await
            .map_err(|_| UNAVAILABLE)?;
        match response.status() {
            200 => {}
            400 => return Err("Periksa periode, jumlah, dan nilai kolom."),
            401 | 403 => return Err("Sesi tidak aktif atau akses ditolak. Masuk kembali."),
            409 => {
                return Err(
                    "Versi berubah di perangkat lain. Ekspor perubahan Anda sebelum memuat ulang.",
                );
            }
            _ => return Err(UNAVAILABLE),
        }
        let body = response.text().await.map_err(|_| INVALID)?;
        if body.len() > 131072 {
            return Err(INVALID);
        }
        let mut value: serde_json::Value = serde_json::from_str(&body).map_err(|_| INVALID)?;
        let rev = value["revision"]
            .as_u64()
            .filter(|n| *n <= i32::MAX as u64)
            .ok_or(INVALID)?;
        if value["section"] != section
            || value["month"] != month
            || save
                .as_ref()
                .is_some_and(|(v, r)| rev != v + 1 || *r != value["rows"])
        {
            return Err(INVALID);
        }
        let rows: Vec<Vec<u64>> =
            serde_json::from_value(value["rows"].take()).map_err(|_| INVALID)?;
        if (rev == 0) != rows.is_empty() || rows.len() > 250 {
            return Err(INVALID);
        }
        Ok((rev, rows))
    }

    fn period_now() -> String {
        let pontianak = js_sys::Date::new(&(js_sys::Date::now() + 25_200_000.0).into());
        format!(
            "{:04}-{:02}",
            pontianak.get_utc_full_year(),
            pontianak.get_utc_month() + 1
        )
    }

    #[component]
    pub fn Worksheet(
        tool: Tool,
        panel: crate::adaptive_layout::DetailPanel,
        section: String,
        login: RwSignal<Option<Login>>,
    ) -> impl IntoView {
        let (title, header, help) = tool.spec();
        let blank = move || format!("{header}\n");
        let input = RwSignal::new(blank());
        let message = RwSignal::new(String::new());
        let output = RwSignal::new(None::<Sheet>);
        let generation = RwSignal::new(0u64);
        let reset = move || {
            panel.row.set(None);
            generation.update(|v| *v += 1);
            output.set(None);
            message.set(String::new());
        };
        let compute = move || {
            reset();
            match input.with_untracked(|text| run(tool, text)) {
                Ok(sheet) => {
                    message.set(sheet.summary.clone());
                    output.set(Some(sheet));
                }
                Err(e) => message.set(e),
            }
        };
        let draft = StoredValue::new(
            header
                .split(';')
                .map(|_| RwSignal::new(String::new()))
                .collect::<Vec<_>>(),
        );
        let clear_row = move || {
            draft.with_value(|fields| {
                for field in fields {
                    field.set(String::new())
                }
            })
        };
        let connected = crate::native_session_client::github_release_location();
        let key = StoredValue::new(section);
        let month = RwSignal::new(period_now());
        let scope = RwSignal::new(None::<(String, u64)>);
        let period_changed =
            move || scope.with(|s| s.as_ref().is_some_and(|(p, _)| *p != month.get()));
        let blocked = RwSignal::new(false);
        let cloud = RwSignal::new(String::new());
        let busy = RwSignal::new(false);
        let unsaved = RwSignal::new(false);
        let editing = RwSignal::new(None::<usize>);
        let pending = move || {
            editing.get().is_some()
                || draft.with_value(|fields| fields.iter().any(|f| !f.get().is_empty()))
        };
        let sync = move |save: bool| {
            if busy.get_untracked() || !connected || (save && blocked.get_untracked()) {
                return;
            }
            let period = month.get_untracked();
            if period.len() != 7 {
                cloud.set("Pilih bulan dan tahun.".into());
                return;
            }
            let Some(session) = login
                .get_untracked()
                .filter(|s| s.valid() && !s.session.must_change_password)
            else {
                cloud.set("Sesi tidak tersedia.".into());
                return;
            };
            let payload = if save {
                let Some((_, rev)) = scope.get_untracked().filter(|(p, _)| p == &period) else {
                    return;
                };
                let Some(rows) = output.with_untracked(|o| o.as_ref().map(|s| s.cells.clone()))
                else {
                    return;
                };
                Some((rev, rows))
            } else {
                if (unsaved.get_untracked() || pending())
                    && !window()
                        .confirm_with_message(
                            "Ganti perubahan yang belum disimpan dengan data tersimpan?",
                        )
                        .unwrap_or(false)
                {
                    return;
                }
                None
            };
            busy.set(true);
            generation.update(|v| *v += 1);
            let ticket = generation.get_untracked();
            cloud.set(if save { "Menyimpan…" } else { "Memuat…" }.into());
            let section = key.get_value();
            leptos::task::spawn_local(async move {
                let result = exchange(&session.access_token, &section, &period, payload).await;
                if generation.try_get_untracked() != Some(ticket) {
                    return;
                }
                busy.set(false);
                if !login.try_get_untracked().flatten().is_some_and(|v| {
                    v.access_token == session.access_token
                        && v.session.user_id == session.session.user_id
                        && v.session.primary_room_id == session.session.primary_room_id
                }) {
                    scope.set(None);
                    cloud.set("Sesi berubah. Muat kembali lembar kerja.".into());
                    return;
                }
                match result {
                    Err(e) => {
                        // An uncertain write or a conflict must be reconciled before retry.
                        if save {
                            blocked.set(true);
                        }
                        cloud.set(e.into());
                    }
                    Ok((rev, rows)) => {
                        let mut text = blank();
                        for row in &rows {
                            text.push_str(
                                &row.iter().map(u64::to_string).collect::<Vec<_>>().join(";"),
                            );
                            text.push('\n');
                        }
                        let sheet = if rows.is_empty() {
                            None
                        } else {
                            let Ok(sheet) = run(tool, &text) else {
                                cloud.set(INVALID.into());
                                return;
                            };
                            Some(sheet)
                        };
                        clear_row();
                        editing.set(None);
                        message.set(
                            sheet
                                .as_ref()
                                .map(|s| s.summary.clone())
                                .unwrap_or_default(),
                        );
                        panel.row.set(None);
                        input.set(text);
                        output.set(sheet);
                        scope.set(Some((period.clone(), rev)));
                        blocked.set(false);
                        unsaved.set(false);
                        cloud.set(if rev == 0 {
                            format!("Belum ada data untuk {period}.")
                        } else {
                            format!(
                                "{} · {period} · versi {rev}",
                                if save { "Tersimpan" } else { "Data dimuat" }
                            )
                        });
                    }
                }
            });
        };
        if connected {
            sync(false)
        }
        let append = move || {
            let line = draft.with_value(|fields| {
                fields
                    .iter()
                    .map(|f| f.get_untracked())
                    .collect::<Vec<_>>()
                    .join(";")
            });
            let next = input.with_untracked(|csv| {
                let mut rows = csv
                    .lines()
                    .filter(|s| !s.trim().is_empty())
                    .collect::<Vec<_>>();
                if let Some(i) = editing.get_untracked() {
                    if let Some(row) = rows.get_mut(i + 1) {
                        *row = &line;
                    }
                } else {
                    rows.push(&line)
                }
                rows.join("\n")
            });
            match run(tool, &next) {
                Ok(sheet) => {
                    generation.update(|v| *v += 1);
                    let i = editing.get_untracked().unwrap_or(sheet.lines.len() - 1);
                    panel.row.set(Some((i, sheet.lines[i].clone())));
                    editing.set(None);
                    unsaved.set(true);
                    clear_row();
                    input.set(next);
                    message.set(sheet.summary.clone());
                    output.set(Some(sheet));
                }
                Err(e) => message.set(e),
            }
        };
        let picker = NodeRef::<leptos::html::Input>::new();
        view! {
            <section class="local-sheet" aria-labelledby="sheet-title" data-unsaved=move || (unsaved.get()||pending()).to_string()>
                <header><h2 id="sheet-title">{title}</h2>
                <a download="aureka-templat.csv" href=data_url(&blank())>"Unduh templat"</a></header>
                <p>{help}</p>
                {if connected {view!{
                    <div class="neon-toolbar">
                        <label>"Periode lembar kerja"
                            <input type="month" min="2000-01" max="2099-12" disabled=move||busy.get()
                                prop:value=move||month.get() on:change=move|ev|month.set(event_target_value(&ev))/>
                        </label>
                        <button type="button" class="secondary" disabled=move||busy.get() on:click=move|_|sync(false)>"Muat ulang"</button>
                        <button type="button" id="sheet-save" disabled=move||busy.get()||blocked.get()||pending()||!unsaved.get()||output.with(|o|o.is_none())||!scope.with(|s|s.as_ref().is_some_and(|(p,_)|*p==month.get())) on:click=move|_|sync(true)>"Simpan"</button>
                    </div>
                    <p id="sheet-sync" aria-live="polite">{move||if period_changed()&&!busy.get(){format!("Periode aktif masih {}. {}",scope.get().unwrap().0,cloud.get())}else{cloud.get()}}</p>
                    <p class="hint">{move||if period_changed(){"Muat periode yang dipilih sebelum mengedit."}else if pending(){"Selesaikan isian baris sebelum menyimpan."}else if unsaved.get(){"Ada perubahan yang belum disimpan."}else{"Gunakan angka tanpa identitas. Lembar kerja bersifat pribadi untuk akun dan unit Anda."}}</p>
                }.into_any()}else{view!{<p class="hint">"Perhitungan hanya di perangkat ini. Ekspor hasil sebelum menutup halaman."</p>}.into_any()}}
                <fieldset class="sheet-body" hidden=period_changed disabled=move||busy.get()||period_changed()>
                <div class="sheet-layout">
                <div>
                    <details class="sheet-entry" open=tool!=Tool::Cost>
                        <summary>"Isi per kolom"</summary>
                        <form on:submit=move|ev|{ev.prevent_default();append();}>
                            <div class="sheet-fields">
                                {header.split(';').enumerate().map(|(i,column)|{
                                    let field=draft.with_value(|fields|fields[i]);
                                    let label=column.replace('_'," ");
                                    view!{<label>{label}
                                        <input type="number" inputmode="numeric" min="0" max="1000000000000" required=true step="1"
                                            autocomplete="off" prop:value=move||field.get()
                                            on:input=move|ev|{field.set(event_target_value(&ev));generation.update(|v|*v+=1);}/>
                                    </label>}
                                }).collect_view()}
                            </div>
                            <button type="submit">{move||if editing.get().is_some(){"Perbarui baris"}else{"Tambah dan hitung"}}</button>
                            <button type="button" class="secondary" hidden=move||!pending() on:click=move|_|{editing.set(None);clear_row();}>"Batal"</button>
                        </form>
                    </details>
                    <details id="sheet-csv"><summary>"Impor atau sunting CSV"</summary>
                    <label>"Buka CSV UTF-8 · 64 KiB, 250 baris"
                        <input type="file" accept=".csv,text/csv" node_ref=picker on:change=move |_|{
                            let Some(el)=picker.get_untracked() else{return};
                            let Some(file)=el.files().and_then(|list|list.get(0)) else{return};
                            el.set_value("");
                            generation.update(|v| *v+=1);
                            if !file.name().to_ascii_lowercase().ends_with(".csv")||file.size()<1.||file.size()>65536. {
                                message.set("Pilih CSV berukuran 1 byte–64 KiB.".into());return
                            }
                            let ticket=generation.get_untracked();
                            message.set("Membaca berkas…".into());
                            leptos::task::spawn_local(async move{
                                let text=JsFuture::from(file.text()).await.ok().and_then(|v|v.as_string());
                                if generation.try_get_untracked()!=Some(ticket){return}
                                if let Some(text)=text{
                                    match run(tool,&text){
                                        Ok(sheet)=>{panel.row.set(None);unsaved.set(true);editing.set(None);clear_row();input.set(text);message.set(sheet.summary.clone());output.set(Some(sheet));}
                                        Err(e)=>message.set(format!("{e} Berkas ditolak. Isi editor tetap.")),
                                    }
                                }else{message.set("Berkas tidak dapat dibaca.".into());}
                            });
                        }/>
                    </label>
                    <label>"Data dipisahkan titik koma"
                        <textarea id="sheet-input" spellcheck="false" rows="6" maxlength="65536"
                        prop:value=move||input.get() on:input=move|ev|{reset();editing.set(None);clear_row();unsaved.set(true);input.set(event_target_value(&ev));}/>
                    </label>
                    <div class="actions">
                        <button type="button" on:click=move|_|compute()>"Hitung lembar kerja"</button>
                        <button class="secondary" type="button" on:click=move|_|{reset();editing.set(None);clear_row();unsaved.set(true);input.set(blank());}>"Kosongkan"</button>
                    </div>
                    </details>
                </div>
                <aside>
                    <h3>"Hasil perhitungan"</h3>
                    <p role="status">{move||message.get()}</p>
                    {move||output.with(|o|o.as_ref().map(|sheet|view!{
                        <div class="actions">
                            <a href=data_url(&sheet.data) download="aureka-masukan.csv">"Ekspor masukan CSV"</a>
                            <a href=data_url(&sheet.results) download="aureka-hasil.csv">"Unduh hasil CSV"</a>
                        </div>

                    }))}
                </aside>
                </div>
                {move||output.with(|o|o.as_ref().map(|sheet|view!{
                    <div class="table-scroll sheet-table" tabindex="0" role="region" aria-label="Isi lembar kerja">
                    <table class="portal-table"><caption>"Isi lembar kerja"</caption>
                    <thead><tr><th>"Baris"</th>
                    {header.split(';').map(|h|view!{<th scope="col">{h.replace('_'," ")}</th>}).collect_view()}
                    <th>"Hasil"</th><th>"Tindakan"</th></tr></thead>
                    <tbody>{sheet.lines.iter().enumerate().map(|(i,result)|{
                        let row=sheet.cells[i].as_array().expect("validated numeric row");
                        let summary=result.clone();
                        view!{<tr>
                            <th scope="row"><button type="button" class="row-detail" aria-label=format!("Detail baris {}",i+1) on:click=move|_|{panel.row.set(Some((i,summary.clone())));panel.reveal();}>{i+1}</button></th>
                            {row.iter().map(|n|view!{<td>{n.to_string()}</td>}).collect_view()}
                            <td>{result.clone()}</td>
                            <td><button type="button" class="secondary" disabled=pending on:click=move|_|{
                                editing.set(Some(i));
                                output.with_untracked(|sheet|{if let Some(row)=sheet.as_ref().and_then(|sheet|sheet.cells[i].as_array()){draft.with_value(|fields|for(field,n) in fields.iter().zip(row){field.set(n.to_string());});}});
                                if let Some(form)=document().query_selector(".sheet-entry").ok().flatten(){
                                    let _=form.set_attribute("open","");
                                    form.scroll_into_view();
                                    if let Ok(Some(first))=document().query_selector(".sheet-entry input") {
                                        use web_sys::wasm_bindgen::JsCast;
                                        if let Ok(field)=first.dyn_into::<web_sys::HtmlInputElement>() {let _=field.focus();}
                                    }
                                }
                            }>"Edit"</button></td>
                        </tr>}
                    }).collect_view()}</tbody>
                    </table>
                    </div>
                }))}
                </fieldset>
            </section>
        }
    }
}
#[cfg(target_arch = "wasm32")]
pub use ui::{ToolDirectory, Worksheet, for_route};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_tools_round_trip() {
        for (tool, row, expected) in [
            (Tool::Coverage, "0;9", "0.00%"),
            (Tool::Incident, "1;1;1", "Merah"),
            (Tool::Risk, "1;1", "1"),
            (Tool::Fmea, "4;1;1", "Prioritas Tinggi"),
            (Tool::Spm, "1;1;1\n2;0;9", "100.00%"),
            (Tool::Pathway, "4;1;3;2", "80.00%"),
            (Tool::Oppe, "2;3;1;0;0", "75.00%"),
            (Tool::Cost, &["0"; 41].join(";"), "Sesuai toleransi"),
        ] {
            let sheet = run(tool, &format!("{}\n{row}", tool.spec().1)).unwrap();
            assert!(sheet.lines[0].contains(expected), "{tool:?}");
            assert!(sheet.cells.is_array());
            assert_eq!(run(tool, &sheet.data).unwrap().results, sheet.results);
            if tool == Tool::Spm {
                assert!(sheet.summary.contains("10.00%"))
            }
        }
    }
    #[test]
    fn invalid_batches_are_atomic() {
        for (t, row) in [
            (Tool::Spm, "1;0;1\n1;1;2"),
            (Tool::Risk, "4294967297;1"),
            (Tool::Coverage, "1;1\n=2;2"),
            (Tool::Fmea, "1;2;6"),
            (Tool::Pathway, "0;0;0;1001"),
            (Tool::Cost, "1;2"),
        ] {
            assert!(run(t, &format!("{}\n{row}", t.spec().1)).is_err());
        }
        assert!(
            run(Tool::Coverage, "teramati;memenuhi_syarat\n0;0")
                .unwrap()
                .lines[0]
                .contains("Belum")
        );
        assert!(
            run(
                Tool::Coverage,
                &format!("teramati;memenuhi_syarat\n{}", "1;1\n".repeat(251))
            )
            .is_err()
        );
    }
}
