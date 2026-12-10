//! Synthetic OPPE and governance scoring, no staff identity or database.
use aureka_engine::{
    governance::{Action, review},
    oppe_score::{ClinicalItem, ManualItem, build},
};
use leptos::prelude::*;

#[component]
pub fn GovernancePreview() -> impl IntoView {
    let state = RwSignal::new("terbuka".to_owned());
    let due = RwSignal::new("2026-12-01".to_owned());
    let completed = RwSignal::new(false);
    let result = move || {
        review(
            &[Action {
                recommendation_id: Some("synthetic".into()),
                status: state.get(),
                due_date: Some(due.get()),
                improvement_method: "PDSA".into(),
                cycle_plan: "Contoh".into(),
                cycle_do: "Contoh".into(),
                cycle_study_check: if completed.get() {
                    "Contoh".into()
                } else {
                    String::new()
                },
                cycle_act: if completed.get() {
                    "Contoh".into()
                } else {
                    String::new()
                },
            }],
            "2026-12-10",
        )
    };
    view! {
        <section id="governance-preview" class="panel portal workspace-form">
            <h2>"Tata kelola — tinjauan PDSA sintetis"</h2><p class="hint">"Tanggal contoh: 10 Desember 2026. Tidak mengubah tindak lanjut RS."</p>
            <div class="portal-grid">
                <label>"Status"<select id="gov-status" prop:value=move||state.get() on:change=move|ev|state.set(event_target_value(&ev))>{["terbuka","berjalan","selesai","terverifikasi","dibatalkan"].into_iter().map(|s|view!{<option value=s>{s}</option>}).collect_view()}</select></label>
                <label>"Tenggat"<input id="gov-due" type="date" prop:value=move||due.get() on:input=move|ev|due.set(event_target_value(&ev))/></label>
                <label class="form-check"><input id="gov-complete" type="checkbox" prop:checked=move||completed.get() on:change=move|ev|completed.set(event_target_checked(&ev))/>"Siklus PDSA lengkap"</label>
            </div>
            <p id="gov-summary" role="status">{move||{let r=result();format!("Lewat tenggat: {} · Tanpa tenggat: {} · Siklus belum lengkap: {}",r.overdue,r.without_due,r.incomplete_cycle)}}</p>
        </section>
    }
}

#[component]
pub fn OppePreview() -> impl IntoView {
    let behavior = RwSignal::new("good".to_owned());
    let professional = RwSignal::new("good".to_owned());
    let clinical = RwSignal::new("met".to_owned());
    let critical = RwSignal::new("standard".to_owned());
    view! {
        <section id="oppe-preview" class="panel portal workspace-form">
            <h2>"OPPE — skor tiga ranah sintetis"</h2><p class="hint">"Ringkasan contoh, bukan penilaian staf atau keputusan kewenangan klinis."</p>
            <div class="portal-grid">
                <label>"Perilaku"<select id="oppe-behavior" prop:value=move||behavior.get() on:change=move|ev|behavior.set(event_target_value(&ev))>{["good","needs_review","pending","na","insufficient_data"].into_iter().map(|s|view!{<option value=s>{s}</option>}).collect_view()}</select></label>
                <label>"Profesionalisme"<select id="oppe-professional" prop:value=move||professional.get() on:change=move|ev|professional.set(event_target_value(&ev))>{["good","needs_review","pending","na","insufficient_data"].into_iter().map(|s|view!{<option value=s>{s}</option>}).collect_view()}</select></label>
                <label>"Indikator klinis"<select id="oppe-clinical" prop:value=move||clinical.get() on:change=move|ev|clinical.set(event_target_value(&ev))><option value="met">"Memenuhi"</option><option value="not_met">"Tidak memenuhi"</option><option value="missing">"Data belum cukup"</option></select></label>
                <label>"Kritikalitas"<select id="oppe-critical" prop:value=move||critical.get() on:change=move|ev|critical.set(event_target_value(&ev))>{["standard","high","critical"].into_iter().map(|s|view!{<option value=s>{s}</option>}).collect_view()}</select></label>
            </div>
            <p id="oppe-summary" role="status">{move||{
                let c=clinical.get();
                let items=[ClinicalItem{profile_id:"synthetic".into(),code:"SYN".into(),title:"Contoh".into(),reason:"Contoh sintetis".into(),status:match c.as_str(){"met"=>"meets_target","not_met"=>"below_target",_=>"insufficient_data"}.into(),target_met:match c.as_str(){"met"=>Some(true),"not_met"=>Some(false),_=>None},criticality:critical.get()}];
                let b=[ManualItem{id:"b".into(),status:behavior.get()}];
                let p=[ManualItem{id:"p".into(),status:professional.get()}];
                let score=build(&b,&p,&items,4);
                format!("{} · {} · {}",score.overall.map(|n|format!("{n:.2}%")).unwrap_or_else(||"Belum dapat dihitung".into()),score.category,if score.needs_review{"Perlu tinjauan"}else{"Belum menjadi keputusan klinis"})
            }}</p>
        </section>
    }
}
