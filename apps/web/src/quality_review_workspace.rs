//! Read-only synthetic quality and linked risk evidence reviews.
use aureka_engine::{
    clinical_contracts,
    logbook::{self, Evidence, EvidenceBatch},
    profile_versions,
};
use leptos::prelude::*;
use serde_json::{Value, json};
fn profiles(ambiguous: bool) -> Vec<Value> {
    let mut rows = vec![
        json!({"id":"SYN-V1","code":"SYN-Q01","room_id":30,"profile_year":2026,"version":1,"title":"Kelengkapan dokumentasi contoh","indicator_type":"IMP-Unit","category":"Dokumentasi","unit_of_measure":"%","target_text":"90%","target_operator":">=","target_value":90,"numerator_definition":"Dokumen contoh lengkap","denominator_definition":"Dokumen contoh diperiksa","measurement_grain":"activity","schema_json":{"measurement_type":"ratio","indicator_direction":"positive"},"status":"archived","is_active":false}),
        json!({"id":"SYN-V2","code":"SYN-Q01","room_id":30,"profile_year":2026,"version":2,"title":"Kelengkapan dokumentasi contoh","indicator_type":"IMP-Unit","category":"Dokumentasi","unit_of_measure":"%","target_text":"95%","target_operator":">=","target_value":95,"numerator_definition":"Dokumen contoh lengkap dan diverifikasi","denominator_definition":"Dokumen contoh diperiksa","measurement_grain":"activity","schema_json":{"measurement_type":"ratio","indicator_direction":"positive"},"status":"published","is_active":true}),
    ];
    if ambiguous {
        let mut duplicate = rows[1].clone();
        duplicate["id"] = json!("SYN-DUP");
        rows.push(duplicate);
    }
    rows
}
#[component]
fn ProfileReview() -> impl IntoView {
    let changes = RwSignal::new(true);
    let ambiguous = RwSignal::new(false);
    let reverse = RwSignal::new(false);
    view! {<section class="portal workspace-form" id="profile-version-review">
        <h2>"Profil indikator · Perbandingan versi"</h2><p class="hint">"Data contoh. Profil indikator belum diterbitkan."</p>
        <div class="portal-grid">
            <label class="form-check"><input type="checkbox" prop:checked=move||changes.get() on:change=move|ev|changes.set(event_target_checked(&ev))/>"Hanya perubahan"</label>
            <label class="form-check"><input type="checkbox" prop:checked=move||reverse.get() on:change=move|ev|reverse.set(event_target_checked(&ev))/>"Balik versi pembanding"</label>
            <label class="form-check"><input type="checkbox" prop:checked=move||ambiguous.get() on:change=move|ev|ambiguous.set(event_target_checked(&ev))/>"Periksa versi ganda"</label>
        </div>
        {move||{let rows=profiles(ambiguous.get());let history=profile_versions::resolve(&rows,&rows[1]);
            if history.ambiguous{return view!{<p role="status">"Riwayat ambigu; perbandingan dihentikan."</p>}.into_any();}
            let (a,b)=if reverse.get(){(&rows[1],&rows[0])}else{(&rows[0],&rows[1])};
            let Some(diff)=profile_versions::compare(a,b)else{return view!{<p>"Versi tidak dapat dibandingkan."</p>}.into_any();};
            view!{<p>{format!("{} versi teridentifikasi · {} perubahan",history.rows.len(),diff.iter().filter(|d|d.changed).count())}</p>
                <div class="table-scroll"><table class="portal-table"><thead><tr><th>"Atribut"</th><th>{if reverse.get(){"Versi 2"}else{"Versi 1"}}</th><th>{if reverse.get(){"Versi 1"}else{"Versi 2"}}</th><th>"Status"</th></tr></thead><tbody>
                {diff.into_iter().filter(|d|!changes.get()||d.changed).map(|d|view!{<tr><th scope="row">{d.label}</th><td>{d.before}</td><td>{d.after}</td><td>{if d.changed{"Berubah"}else{"Tetap"}}</td></tr>}).collect_view()}
                </tbody></table></div>}.into_any()
        }}
    </section>}
}
fn evidence(state: &str) -> Evidence {
    Evidence {
        status: if state == "validated" {
            "validated"
        } else if state == "draft" {
            "draft"
        } else {
            "ready"
        }
        .into(),
        archived: state == "archived",
        review_required: if state == "review_unknown" {
            None
        } else {
            Some(state == "review")
        },
        has_record_date: state != "missing_date",
        active_room: state != "inactive_room",
        response_pending: state == "pending",
        profile_mismatch: state == "profile_mismatch",
        source_warning: state == "source_warning",
        has_response_evidence: state != "no_evidence" && state != "provider_day",
        verified_provider_day: state == "provider_day",
    }
}
#[component]
fn LogbookReview() -> impl IntoView {
    let records = RwSignal::new(vec![
        "ready".to_owned(),
        "validated".into(),
        "review".into(),
        "source_warning".into(),
        "archived".into(),
    ]);
    let choice = RwSignal::new("ready".to_owned());
    #[cfg(feature = "quality-ci")]
    let editor = crate::logbook_editor::isolated_editor();
    #[cfg(not(feature = "quality-ci"))]
    let editor = ();
    view! {<section class="portal workspace-form" id="logbook-evidence-review">
        {editor}
        <h2>"Rekonsiliasi bukti logbook"</h2><p class="hint">"Data contoh. Pemeriksaan bukti bukan keputusan validasi."</p>
        <label hidden=!crate::staging_session::local_origin()>"Skenario bukti"<select prop:value=move||choice.get() on:change=move|ev|choice.set(event_target_value(&ev))>
            {["ready","validated","draft","review","review_unknown","missing_date","inactive_room","pending","profile_mismatch","source_warning","no_evidence","provider_day","archived"].into_iter().map(|s|view!{<option value=s>{s}</option>}).collect_view()}
        </select></label>
        <div class="actions"><button type="button" disabled=move||{records.get().len()>=200} on:click=move|_|{if records.get_untracked().len()<200{records.update(|r|r.push(choice.get_untracked()));}}>"Tambah bukti contoh"</button><button type="button" class="secondary" on:click=move|_|records.set(Vec::new())>"Kosongkan contoh"</button></div>
        {move||{let batch=EvidenceBatch{year:2026,room_id:Some(30),records:records.get().iter().map(|s|evidence(s)).collect()};let p=logbook::preview_evidence(&batch);
            view!{<div class="portal-grid">{[("Bukti nonarsip",p.total),("Eligible teknis",p.eligible),("Tervalidasi",p.validated)].into_iter().map(|(label,n)|view!{<article class="portal-card"><h3>{label}</h3><strong class="portal-value">{n}</strong></article>}).collect_view()}</div>
                <table class="portal-table"><thead><tr><th>"Status pemeriksaan"</th><th>"Jumlah contoh"</th></tr></thead><tbody>{p.states.into_iter().map(|s|view!{<tr><th scope="row">{s.state}</th><td>{s.count}</td></tr>}).collect_view()}</tbody></table>}
        }}
        <p>"Pemetaan, koreksi respons dan konfirmasi validasi belum tersedia."</p>
    </section>}
}
fn risk_fixture(scenario: &str) -> Value {
    let evaluated = scenario == "evaluated" || scenario == "invalid";
    json!({"risk_id":"SYN-RISK","basis":"linked_evaluation_evidence_v1","baseline":18,"residual":if evaluated{json!(9)}else{Value::Null},"fmea_count":1,"action_count":1,"evaluated_count":if evaluated{1}else{0},"effective_count":if scenario=="invalid"{2}else if evaluated{1}else{0},"plans":[{"id":"SYN-RTP","plan_code":"RTP-CONTOH","status":"Open","target_likelihood":2,"target_impact":3}],"actions":[{"id":"SYN-ACT","title":"Perbaikan proses contoh","status":if evaluated{"terverifikasi"}else{"berjalan"},"improvement_method":"PDSA","due_date":"2026-12-31","result":if evaluated{json!("efektif")}else{Value::Null},"decision":if evaluated{json!("ditutup")}else{Value::Null},"evaluated_at":if evaluated{json!("2026-12-10")}else{Value::Null},"sources":[{"kind":"risk","id":"SYN-RISK"},{"kind":"mitigation","id":"SYN-RTP"}]}]})
}
fn display(v: &Value) -> String {
    v.as_str()
        .map(str::to_owned)
        .or_else(|| v.as_u64().map(|n| n.to_string()))
        .unwrap_or_else(|| "—".into())
}
#[component]
pub fn RiskEffectiveness() -> impl IntoView {
    let scenario = RwSignal::new("pending".to_owned());
    view! {<section class="portal workspace-form" id="risk-effectiveness"><h2>"Evaluasi efektivitas pengendalian risiko"</h2><p class="hint">"Data contoh risiko–FMEA–RTP–RTL. Penurunan skor tidak membuktikan efektivitas tanpa evaluasi."</p>
        <label>"Skenario"<select prop:value=move||scenario.get() on:change=move|ev|scenario.set(event_target_value(&ev))><option value="pending">"Belum dievaluasi"</option><option value="evaluated">"Evaluasi contoh tersedia"</option><option value="invalid">"Agregat inkonsisten"</option></select></label>
        {move||{let v=risk_fixture(&scenario.get());if !clinical_contracts::risk_effectiveness(&v,"SYN-RISK"){return view!{<p role="status">"Agregat ditolak karena tidak konsisten."</p>}.into_any();}
            let plans=v["plans"].as_array().cloned().unwrap_or_default();let acts=v["actions"].as_array().cloned().unwrap_or_default();
            view!{<div class="portal-grid">{[("Risiko awal","baseline"),("Residual","residual"),("FMEA tertaut","fmea_count"),("RTL","action_count"),("Dievaluasi","evaluated_count"),("Efektif","effective_count")].into_iter().map(|(l,k)|view!{<article class="portal-card"><h3>{l}</h3><strong class="portal-value">{display(&v[k])}</strong></article>}).collect_view()}</div>
                <h3>"Rencana tindak pengendalian"</h3><div class="table-scroll"><table class="portal-table"><thead><tr><th>"RTP"</th><th>"Status"</th><th>"Target kemungkinan"</th><th>"Target dampak"</th></tr></thead><tbody>{plans.into_iter().map(|p|view!{<tr><td>{display(&p["plan_code"])}</td><td>{display(&p["status"])}</td><td>{display(&p["target_likelihood"])}</td><td>{display(&p["target_impact"])}</td></tr>}).collect_view()}</tbody></table></div>
                <h3>"RTL tertaut"</h3><div class="table-scroll"><table class="portal-table"><thead><tr><th>"Tindakan"</th><th>"Metode"</th><th>"Relasi sumber"</th><th>"Evaluasi"</th><th>"Keputusan"</th></tr></thead><tbody>{acts.into_iter().map(|a|{let sources=a["sources"].as_array().into_iter().flatten().map(|s|display(&s["kind"])).collect::<Vec<_>>().join(", ");view!{<tr><td>{display(&a["title"])}</td><td>{display(&a["improvement_method"])}</td><td>{sources}</td><td>{display(&a["result"])}</td><td>{display(&a["decision"])}</td></tr>}}).collect_view()}</tbody></table></div>
            }.into_any()
        }}
    </section>}
}
#[component]
pub fn QualityReview(section: String) -> impl IntoView {
    if section == "profile-indicators" {
        view! {<ProfileReview/>}.into_any()
    } else {
        view! {<LogbookReview/>}.into_any()
    }
}
