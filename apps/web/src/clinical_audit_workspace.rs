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
// A local form completeness check, not a clinical score or approval rule.
#[derive(Debug, PartialEq, Eq)]
struct PhaseCounts {
    rated: usize,
    excluded: usize,
    pending: usize,
}

impl PhaseCounts {
    fn review_ready(&self, overall_rated: bool) -> bool {
        overall_rated && self.rated > 0 && self.pending == 0
    }
}

fn phase_counts(phases: impl Iterator<Item = (bool, bool)>) -> PhaseCounts {
    let mut counts = PhaseCounts {
        rated: 0,
        excluded: 0,
        pending: 0,
    };
    for (rated, excluded) in phases {
        if excluded {
            counts.excluded += 1;
        } else if rated {
            counts.rated += 1;
        } else {
            counts.pending += 1;
        }
    }
    counts
}

#[component]
fn Score(
    value: RwSignal<String>,
    disabled: RwSignal<bool>,
    status: RwSignal<String>,
) -> impl IntoView {
    view! {<select aria-label="Skor mutu pelayanan" disabled=move||disabled.get() prop:value=move||value.get() on:change=move|ev|{value.set(event_target_value(&ev));status.set(String::new());}><option value="">"Belum dinilai"</option>{SCORES.into_iter().map(|(v,l)|view!{<option value=v>{l}</option>}).collect_view()}</select>}
}
#[component]
pub fn ClinicalAuditWorkspace(
    section: String,
    #[prop(default = false)] production: bool,
) -> impl IntoView {
    if production {
        let title = match section.as_str() {
            "clinical" => "Register Audit Klinis",
            "death" | "audit-death" => "Telaah Audit Mortalitas",
            _ => "Telaah Audit Medis",
        };
        return view! {
            <section class="card aureka-empty-module" id="clinical-audit-empty">
                <div class="aureka-empty-module-head">
                    <h2>{title}</h2>
                    <span class="chip info">"Dalam persiapan integrasi"</span>
                </div>
                <p>"Belum ada data tercatat untuk periode ini. Modul sedang disiapkan untuk sinkronisasi data."</p>
            </section>
        }
        .into_any();
    }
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
    let counts = move || {
        phase_counts(
            phases
                .iter()
                .map(|(score, excluded, _)| (!score.get().is_empty(), excluded.get())),
        )
    };
    let valid = move || counts().review_ready(!overall.get().is_empty());
    view! {
        <section id="clinical-audit-workspace" class="panel portal workspace-form">
            <h2>{if results{"Hasil capaian audit"}else if death{"Audit Kematian"}else{"Audit Klinis"}}</h2>
            <p class="hint">"Gunakan data contoh tanpa identitas pasien. Draf tidak tersimpan."</p>
            {results.then(||view!{<p role="status">"Agregat audit terotorisasi belum tersedia; tidak ditampilkan sebagai nol."</p>})}
            {(!results).then(||view!{
                <label>"Latar belakang contoh"<textarea maxlength="1000" prop:value=move||background.get() on:input=move|ev|{background.set(event_target_value(&ev));status.set(String::new());}/></label>
                <h3>"Telaah fase perawatan"</h3>
                {PHASES.into_iter().enumerate().map(|(i,(key,label))|{let (score,na,comment)=phases[i];view!{
                    <article class="portal-card" data-phase=key><h4>{label}</h4>
                    <label class="form-check"><input type="checkbox" prop:checked=move||na.get() on:change=move|ev|{let b=event_target_checked(&ev);na.set(b);if b{score.set(String::new());}status.set(String::new());}/>"Tidak relevan"</label>
                    <div hidden=move||na.get()><label>"Skor fase"<Score value=score disabled=na status=status/></label>
                    <label>"Catatan contoh"<textarea maxlength="500" prop:value=move||comment.get() on:input=move|ev|{comment.set(event_target_value(&ev));status.set(String::new());}/></label></div></article>
                }}).collect_view()}
                <div class="portal-grid">
                    <label>"Skor keseluruhan"<Score value=overall disabled=enabled status=status/></label>
                    <label>"Masalah pelayanan teridentifikasi"<select prop:value=move||issue.get() on:change=move|ev|{issue.set(event_target_value(&ev));status.set(String::new());}><option value="">"Belum dinilai"</option><option value="yes">"Ya"</option><option value="no">"Tidak"</option><option value="uncertain">"Belum pasti"</option></select></label>
                    {death.then(||view!{
                        <label>"Kontribusi terhadap kematian"<select prop:value=move||contribution.get() on:change=move|ev|{contribution.set(event_target_value(&ev));status.set(String::new());}><option value="">"Belum dinilai"</option><option value="yes">"Ya"</option><option value="no">"Tidak"</option><option value="uncertain">"Belum pasti"</option><option value="not_applicable">"Tidak relevan"</option></select></label>
                        <label>"Keterhindaran kematian (opsional)"<select prop:value=move||avoid.get() on:change=move|ev|{avoid.set(event_target_value(&ev));status.set(String::new());}><option value="">"Belum dinilai"</option>{AVOID.into_iter().map(|(v,l)|view!{<option value=v>{l}</option>}).collect_view()}</select></label>
                    })}
                </div>
                <label>"Pembelajaran contoh"<textarea maxlength="1000" prop:value=move||learning.get() on:input=move|ev|{learning.set(event_target_value(&ev));status.set(String::new());}/></label>
                <label>"Rencana tindak lanjut contoh"<textarea maxlength="1000" prop:value=move||actions.get() on:input=move|ev|{actions.set(event_target_value(&ev));status.set(String::new());}/></label>
                <p role="status">{move||{let c=counts();format!("{} dinilai · {} tidak relevan · {} belum dinilai. {}",c.rated,c.excluded,c.pending,status.get())}}</p>
                <p class="hint">"Tinjauan kelengkapan lokal memerlukan skor keseluruhan, minimal satu fase dinilai, dan status eksplisit untuk semua fase. Ini bukan validasi klinis atau persetujuan resmi."</p>
                <div class="actions"><button type="button" class="secondary" on:click=move|_|status.set("Draf belum tersimpan.".into())>"Tandai draf contoh"</button>
                <button type="button" disabled=move||!valid() on:click=move|_|status.set("Kelengkapan formulir diperiksa. Belum diajukan.".into())>"Tinjau kelengkapan contoh"</button></div>
            })}
        </section>
    }.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_counts_distinguish_pending_and_excluded() {
        let counts = phase_counts([(true, false), (false, true), (false, false)].into_iter());
        assert_eq!(
            counts,
            PhaseCounts {
                rated: 1,
                excluded: 1,
                pending: 1,
            }
        );
        assert!(!counts.review_ready(true));
    }

    #[test]
    fn excluded_phase_cannot_contribute_a_rating() {
        let counts = phase_counts([(true, true)].into_iter());
        assert_eq!(counts.rated, 0);
        assert_eq!(counts.excluded, 1);
        assert!(!counts.review_ready(true));
    }

    #[test]
    fn review_requires_overall_and_at_least_one_rated_phase() {
        let counts = phase_counts([(true, false), (false, true)].into_iter());
        assert!(!counts.review_ready(false));
        assert!(counts.review_ready(true));
    }
}
