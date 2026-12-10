//! Patient analytics, fictional aggregate fixtures only. No personal records or API access.
use aureka_engine::{clinical_contracts, encounter_trace, patient_analytics};
use leptos::prelude::*;
use serde_json::{Value, json};
fn n(v: &Value, k: &str) -> String {
    v[k].as_u64()
        .map(|x| x.to_string())
        .unwrap_or_else(|| "—".into())
}
fn metric(v: &Value, k: &str) -> String {
    v[k].as_f64()
        .map(|x| format!("{x:.2}"))
        .unwrap_or_else(|| "—".into())
}
fn encounters(year: i32, room: u64, scenario: &str) -> Value {
    let e = if scenario == "empty" { 0 } else { 20 };
    let count = |n| if e == 0 { 0 } else { n };
    json!({"year":year,"room_id":if scenario=="wrong"{room+1}else{room},"basis":"approved_encounter_discharge_year_v1","as_of":format!("{year}-12-31"),"encounters":e,"source_records":count(24),"same_day":count(2),"one_to_three":count(8),"four_to_seven":count(6),"eight_plus":count(4),"mature_30d":count(18),"overlap_or_same_day":count(2),"eligible_observed_30d":count(16),"repeat_observed_30d":count(3),"los_mean_days":(e>0).then_some(4.5),"los_median_days":(e>0).then_some(3.0)})
}
fn events(year: i32, room: u64, scenario: &str) -> Value {
    json!({"year":year,"room_id":if scenario=="wrong"{room+1}else{room},"basis":"reviewed_actual_event_observations_v1","named_allowed":false,"doctors":[],"kinds":if scenario=="empty"{json!([])}else{json!([
        {"kind":"visite","n":15,"mean_minutes":null,"median_minutes":null},
        {"kind":"discharge","n":8,"mean_minutes":62.5,"median_minutes":55.0},
        {"kind":"laboratory","n":4,"mean_minutes":null,"median_minutes":null},
        {"kind":"radiology","n":6,"mean_minutes":41.0,"median_minutes":38.0},
        {"kind":"pharmacy","n":7,"mean_minutes":27.0,"median_minutes":25.0}
    ])}})
}
#[derive(Clone, Copy)]
struct Cohort {
    code: &'static str,
    title: &'static str,
    n: u64,
    validated: u64,
    proposed: u64,
    closed: u64,
    los: Option<[f64; 4]>,
}
// Fictional counts; code labels identify classifications, not actual patient observations.
const COHORTS: [Cohort; 3] = [
    Cohort {
        code: "I10",
        title: "Hipertensi esensial",
        n: 8,
        validated: 5,
        proposed: 3,
        closed: 6,
        los: Some([4.5, 4.0, 2.0, 6.0]),
    },
    Cohort {
        code: "E11",
        title: "Diabetes melitus tipe 2",
        n: 6,
        validated: 4,
        proposed: 2,
        closed: 3,
        los: None,
    },
    Cohort {
        code: "J18",
        title: "Pneumonia",
        n: 3,
        validated: 2,
        proposed: 1,
        closed: 2,
        los: None,
    },
];
fn cohort_valid(c: Cohort) -> bool {
    c.validated.checked_add(c.proposed) == Some(c.n)
        && c.closed <= c.n
        && match c.los {
            None => c.closed < 5,
            Some([mean, median, p25, p75]) => {
                c.closed >= 5
                    && [mean, median, p25, p75]
                        .iter()
                        .all(|x| x.is_finite() && *x >= 0.0)
                    && p25 <= median
                    && median <= p75
            }
        }
}
#[component]
fn CaseMix(scenario: RwSignal<String>) -> impl IntoView {
    let query = RwSignal::new(String::new());
    view! {
        <section class="portal-card" id="case-mix-synthetic"><h3>"Case Mix Klinis · ICD-10 dan LOS"</h3>
        <p>"Kelompok multi-label deskriptif, termasuk usulan kode yang belum tervalidasi. Jumlah antar kode dapat tumpang tindih. Kelompok n < 5 disembunyikan; statistik LOS juga memerlukan minimal lima episode dengan data LOS."</p>
        <label>"Cari kode atau diagnosis"<input type="search" prop:value=move||query.get() on:input=move|ev|query.set(event_target_value(&ev))/></label>
        {move||{
            let state=scenario.get();
            if state=="wrong"{return view!{<p role="status">"Cakupan contoh tidak cocok."</p>}.into_any();}
            let q=query.get().to_lowercase();
            let rows=COHORTS.into_iter().filter(|c|state!="empty"&&cohort_valid(*c)&&c.n>=5&&q.split_whitespace().all(|term|format!("{} {}",c.code,c.title).to_lowercase().contains(term))).collect::<Vec<_>>();
            if rows.is_empty(){return view!{<p>"Tidak ada kelompok contoh yang dapat ditampilkan."</p>}.into_any();}
            view!{<div class="table-scroll"><table class="portal-table"><thead><tr><th>"Kode"</th><th>"Judul kode"</th><th>"Catatan"</th><th>"Tervalidasi"</th><th>"Usulan"</th><th>"Jumlah LOS"</th><th>"Rerata LOS"</th><th>"Median (P25–P75)"</th></tr></thead><tbody>
            {rows.into_iter().map(|c|view!{<tr><th scope="row">{c.code}</th><td>{c.title}</td><td>{c.n}</td><td>{c.validated}</td><td>{c.proposed}</td><td>{c.closed}</td><td>{c.los.map(|x|format!("{:.1}",x[0])).unwrap_or_else(||"—".into())}</td><td>{c.los.map(|x|format!("{:.1} ({:.1}–{:.1})",x[1],x[2],x[3])).unwrap_or_else(||"—".into())}</td></tr>}).collect_view()}
            </tbody></table></div>}.into_any()
        }}
        </section>
    }
}
#[component]
pub fn PatientPatterns(section: String) -> impl IntoView {
    let year = RwSignal::new("2026".to_owned());
    let unit = RwSignal::new("30".to_owned());
    let scenario = RwSignal::new("standard".to_owned());
    let directory = section == "directory";
    let overview = section == "patterns";
    let readmission = section == "readmisi";
    let visite = section == "visite";
    let discharge = section == "pemulangan";
    let case_mix = section == "case-mix";
    view! {
        <section class="panel portal workspace-form" id="patient-patterns">
            <h2>{match section.as_str(){"directory"=>"Direktori pasien","readmisi"=>"Readmisi","visite"=>"Pola visite dokter","pemulangan"=>"Pola pemulangan","case-mix"=>"Case Mix Klinis",_=>"Pola perawatan"}}</h2>
            <p class="hint">"Agregat fiktif, bukan data rumah sakit. Tidak ada identitas, nomor rekam medis, atau kewenangan klinis."</p>
            {directory.then(||view!{<p role="status">"Direktori produksi belum tersedia. Pencarian pasien dan akses profil longitudinal memerlukan sesi, tujuan akses, dan API terotorisasi."</p>})}
            {(!directory).then(||view!{
                <div class="portal-grid"><label>"Tahun contoh"<select prop:value=move||year.get() on:change=move|ev|year.set(event_target_value(&ev))>{["2026","2027"].into_iter().map(|y|view!{<option value=y>{y}</option>}).collect_view()}</select></label>
                <label>"Unit contoh"<select prop:value=move||unit.get() on:change=move|ev|unit.set(event_target_value(&ev))><option value="30">"Unit A"</option><option value="31">"Unit B"</option></select></label>
                <label>"Skenario agregat"<select prop:value=move||scenario.get() on:change=move|ev|scenario.set(event_target_value(&ev))><option value="standard">"Tersedia"</option><option value="empty">"Nihil"</option><option value="wrong">"Lingkup tidak cocok"</option></select></label></div>
                {(overview||readmission).then(||view!{
                    <article class="portal-card"><h3>"Kunjungan ulang teramati ≤30 hari"</h3><p>"Bukan angka readmisi klinis resmi; hanya encounter selesai yang disetujui, dengan jendela observasi yang matang. Transfer dan kunjungan terencana belum terkonfirmasi."</p>
                    {move||{let y=year.get().parse::<i32>().unwrap_or(2026);let u=unit.get().parse::<u64>().unwrap_or(30);let v=encounters(y,u,&scenario.get());
                        if !encounter_trace::approved_encounters(&v,y,Some(u)){return view!{<p role="status">"Agregat tidak sesuai lingkup."</p>}.into_any();}
                        let observed=v["repeat_observed_30d"].as_f64().unwrap_or(0.0);let eligible=v["eligible_observed_30d"].as_f64().unwrap_or(0.0);
                        let rate=patient_analytics::coverage(observed,eligible).map(|n|format!("{n:.1}%")).unwrap_or_else(||"Belum dapat dihitung".into());
                        view!{<div class="portal-grid">{[("Encounter disetujui",n(&v,"encounters")),("Jendela matang",n(&v,"mature_30d")),("Overlap / hari sama",n(&v,"overlap_or_same_day")),("Eligible teramati",n(&v,"eligible_observed_30d")),("Kunjungan ulang teramati",n(&v,"repeat_observed_30d")),("Proporsi teramati",rate)].into_iter().map(|(l,val)|view!{<article class="portal-card"><h4>{l}</h4><strong class="portal-value">{val}</strong></article>}).collect_view()}</div>}.into_any()
                    }}</article>
                })}
                {(overview||visite||discharge).then(||view!{
                    <article class="portal-card"><h3>{if visite{"Visite aktual"}else if discharge{"Keputusan pulang hingga keluar"}else{"Interval pelayanan aktual"}}</h3><p>"Hanya observasi yang disetujui; rerata dan median tidak ditampilkan bila kurang dari lima observasi. Nama dokter tidak tersedia."</p>
                    {move||{let y=year.get().parse::<i32>().unwrap_or(2026);let u=unit.get().parse::<u64>().unwrap_or(30);let v=events(y,u,&scenario.get());
                        if !clinical_contracts::clinical_event_summary(&v,y,Some(u)){return view!{<p role="status">"Agregat tidak sesuai lingkup."</p>}.into_any();}
                        let rows=v["kinds"].as_array().cloned().unwrap_or_default().into_iter().filter(|r|overview||(visite&&r["kind"]=="visite")||(discharge&&r["kind"]=="discharge")).collect::<Vec<_>>();
                        if rows.is_empty(){return view!{<p>"Belum ada observasi contoh."</p>}.into_any();}
                        view!{<div class="table-scroll"><table class="portal-table"><thead><tr><th>"Kejadian"</th><th>"Observasi"</th><th>"Rerata (menit)"</th><th>"Median (menit)"</th></tr></thead><tbody>{rows.into_iter().map(|r|{let label=match r["kind"].as_str().unwrap_or(""){"visite"=>"Visite","discharge"=>"Pemulangan","laboratory"=>"Laboratorium","radiology"=>"Radiologi","pharmacy"=>"Farmasi",_=>"—"};view!{<tr><td>{label}</td><td>{n(&r,"n")}</td><td>{metric(&r,"mean_minutes")}</td><td>{metric(&r,"median_minutes")}</td></tr>}}).collect_view()}</tbody></table></div>}.into_any()
                    }}</article>
                })}
                {(overview||case_mix).then(||view!{<CaseMix scenario=scenario/>})}
            })}
        </section>
    }
}
