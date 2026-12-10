//! Local synthetic structured clinical/death audit form; not a clinical decision tool.
use leptos::prelude::*;
const PHASES: [(&str, &str); 5] = [
    ("admission", "Admisi dan perawatan awal"),
    ("ongoing", "Perawatan lanjutan"),
    ("procedure", "Perawatan selama prosedur"),
    ("perioperative", "Perioperatif / perawatan prosedural"),
    ("end_of_life", "Akhir hayat / pemulangan"),
];
const SCORES: [(&str, &str); 5] = [
    ("1", "1 · Sangat buruk"),
    ("2", "2 · Buruk"),
    ("3", "3 · Adekuat"),
    ("4", "4 · Baik"),
    ("5", "5 · Sangat baik"),
];
const AVOID: [(&str, &str); 6] = [
    ("1", "1 · Pasti dapat dicegah"),
    ("2", "2 · Sangat mungkin dapat dicegah"),
    ("3", "3 · Kemungkinan dapat dicegah >50%"),
    ("4", "4 · Kemungkinan dapat dicegah <50%"),
    ("5", "5 · Ada sedikit bukti dapat dicegah"),
    ("6", "6 · Pasti tidak dapat dicegah"),
];
#[component]
fn Score(value: RwSignal<String>, disabled: RwSignal<bool>) -> impl IntoView {
    view! {<select aria-label="Skor mutu pelayanan" disabled=move||disabled.get() prop:value=move||value.get() on:change=move|ev|value.set(event_target_value(&ev))><option value="">"Belum dinilai"</option>{SCORES.into_iter().map(|(v,l)|view!{<option value=v>{l}</option>}).collect_view()}</select>}
}
#[component]
pub fn ClinicalAuditWorkspace(section: String) -> impl IntoView {
    let death = section == "audit-death";
    let results = section == "result-clinical-death";
    let phases: [(RwSignal<String>, RwSignal<bool>, RwSignal<String>); 5] =
        std::array::from_fn(|_| {
            (
                RwSignal::new(String::new()),
                RwSignal::new(false),
                RwSignal::new(String::new()),
            )
        });
    let overall = RwSignal::new(String::new());
    let enabled = RwSignal::new(false);
    let avoid = RwSignal::new(String::new());
    let issue = RwSignal::new(String::new());
    let contribution = RwSignal::new(String::new());
    let background = RwSignal::new(String::new());
    let learning = RwSignal::new(String::new());
    let actions = RwSignal::new(String::new());
    let status = RwSignal::new(String::new());
    let valid = move || {
        !overall.get().is_empty()
            && phases
                .iter()
                .any(|(s, na, _)| !na.get() && !s.get().is_empty())
    };
    view! {
        <section id="clinical-audit-workspace" class="panel portal workspace-form">
            <h2>{if results{"Hasil capaian audit"}else if death{"Audit Kematian"}else{"Audit Klinis"}}</h2>
            <p class="hint">"Formulir contoh untuk migrasi UI. Jangan masukkan identitas, riwayat medis atau informasi pasien. Tidak ada pengajuan atau validasi klinis nyata."</p>
            {results.then(||view!{<p role="status">"Agregat audit terotorisasi belum tersedia; tidak ditampilkan sebagai nol."</p>})}
            {(!results).then(||view!{
                <label>"Latar belakang contoh"<textarea maxlength="1000" prop:value=move||background.get() on:input=move|ev|background.set(event_target_value(&ev))/></label>
                <h3>"Telaah fase perawatan"</h3>
                {PHASES.into_iter().enumerate().map(|(i,(key,label))|{let (score,na,comment)=phases[i];view!{
                    <article class="portal-card" data-phase=key><h4>{label}</h4>
                    <label class="form-check"><input type="checkbox" prop:checked=move||na.get() on:change=move|ev|{let b=event_target_checked(&ev);na.set(b);if b{score.set(String::new());}}/>"Tidak relevan"</label>
                    <div hidden=move||na.get()><label>"Skor fase"<Score value=score disabled=na/></label>
                    <label>"Catatan contoh"<textarea maxlength="500" prop:value=move||comment.get() on:input=move|ev|comment.set(event_target_value(&ev))/></label></div></article>
                }}).collect_view()}
                <div class="portal-grid">
                    <label>"Skor keseluruhan"<Score value=overall disabled=enabled/></label>
                    <label>"Masalah pelayanan teridentifikasi"<select prop:value=move||issue.get() on:change=move|ev|issue.set(event_target_value(&ev))><option value="">"Belum dinilai"</option><option value="yes">"Ya"</option><option value="no">"Tidak"</option><option value="uncertain">"Belum pasti"</option></select></label>
                    {death.then(||view!{
                        <label>"Kontribusi terhadap kematian"<select prop:value=move||contribution.get() on:change=move|ev|contribution.set(event_target_value(&ev))><option value="">"Belum dinilai"</option><option value="yes">"Ya"</option><option value="no">"Tidak"</option><option value="uncertain">"Belum pasti"</option><option value="not_applicable">"Tidak relevan"</option></select></label>
                        <label>"Keterhindaran kematian (opsional)"<select prop:value=move||avoid.get() on:change=move|ev|avoid.set(event_target_value(&ev))><option value="">"Belum dinilai"</option>{AVOID.into_iter().map(|(v,l)|view!{<option value=v>{l}</option>}).collect_view()}</select></label>
                    })}
                </div>
                <label>"Pembelajaran contoh"<textarea maxlength="1000" prop:value=move||learning.get() on:input=move|ev|learning.set(event_target_value(&ev))/></label>
                <label>"Rencana tindak lanjut contoh"<textarea maxlength="1000" prop:value=move||actions.get() on:input=move|ev|actions.set(event_target_value(&ev))/></label>
                <p role="status">{move||{let rated=phases.iter().filter(|(s,na,_)|!na.get()&&!s.get().is_empty()).count();format!("{rated}/5 fase dinilai · {}",status.get())}}</p>
                <div class="actions"><button type="button" class="secondary" on:click=move|_|status.set("Draf simulasi di sesi ini, tidak disimpan.".into())>"Tandai draf contoh"</button>
                <button type="button" disabled=move||!valid() on:click=move|_|status.set("Syarat minimum form contoh terpenuhi. Tidak ada pengajuan ke server.".into())>"Tinjau kelengkapan contoh"</button></div>
            })}
        </section>
    }
}
