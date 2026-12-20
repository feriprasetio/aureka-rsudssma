//! One observation per entry. Only the engine receives the derived monthly inputs.
//! The staff catalog has no SPM write capability. Never send these observations to a worksheet.
use aureka_engine::spm;
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Method {
    Ratio,
    WithoutEvent,
    Duration,
    Score,
    Value,
}
impl Method {
    fn for_profile(row: &Value) -> Option<Self> {
        if row["source_mode"] != "standalone" {
            return None;
        }
        match row["calculation_config"]["method"].as_str()? {
            "ratio" => Some(Self::Ratio),
            "no_event_rate" => Some(Self::WithoutEvent),
            "time_average" => Some(Self::Duration),
            "score_to_percent" => Some(Self::Score),
            "manual_value" => Some(Self::Value),
            _ => None,
        }
    }
    fn value(self, row: &Value, raw: &str) -> Option<f64> {
        let n = raw.trim().replace(',', ".").parse::<f64>().ok()?;
        if !n.is_finite() || n < 0. {
            return None;
        }
        match self {
            Self::Ratio | Self::WithoutEvent if n != 0. && n != 1. => None,
            Self::Score
                if n > row["calculation_config"]["scale_max"]
                    .as_f64()
                    .unwrap_or(4.) =>
            {
                None
            }
            _ => Some(n),
        }
    }
}

fn calculate(row: &Value, month: u8, observations: &[f64]) -> Option<spm::Totals> {
    let method = Method::for_profile(row)?;
    if observations.is_empty() || !(1..=12).contains(&month) {
        return None;
    }
    let count = observations.len();
    let total = observations.iter().sum::<f64>();
    if !total.is_finite() {
        return None;
    }
    let input = match method {
        Method::Value if count != 1 => return None,
        Method::Value => json!({"value":total}),
        Method::Score => json!({"score_mean":total/count as f64,"respondents":count}),
        _ => json!({"numerator":total,"denominator":count}),
    };
    Some(spm::calculate_month(row, &input, &Value::Null, month).totals)
}

#[cfg(target_arch = "wasm32")]
use leptos::prelude::*;

#[cfg(target_arch = "wasm32")]
#[component]
pub fn SpmLogbook(indicator: Value) -> impl IntoView {
    let Some(method) = Method::for_profile(&indicator) else {
        return view!{<p>"Pengukuran mengikuti logbook sumber. "<a href="#/indikator-mutu/form-logbook">"Lihat logbook unit"</a></p>}.into_any();
    };
    let year = indicator["profile_year"].to_string();
    let unit = indicator["unit_of_measure"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    let description = match method {
        Method::Duration => format!("Durasi per layanan ({unit})"),
        Method::Value => format!("Nilai bulan ini ({unit})"),
        Method::Score => "Skor per responden".to_owned(),
        _ => "Hasil pengamatan".to_owned(),
    };
    let labels = if method == Method::WithoutEvent {
        ["Ada kejadian", "Tanpa kejadian"]
    } else {
        ["Tidak memenuhi", "Memenuhi"]
    };
    let month = RwSignal::new(1u8);
    let draft = RwSignal::new(String::new());
    let entries = RwSignal::new(vec![Vec::<f64>::new(); 12]);
    let choice = matches!(method, Method::Ratio | Method::WithoutEvent);
    let profile = StoredValue::new(indicator);
    let parsed = move || profile.with_value(|p| method.value(p, &draft.get()));
    let current = move || entries.with(|all| all[month.get() as usize - 1].clone());
    let single = method == Method::Value;
    let add = move |_| {
        let Some(value) = parsed() else { return };
        let index = month.get_untracked() as usize - 1;
        entries.update(|all| {
            if single {
                all[index].clear()
            }
            all[index].push(value);
        });
        draft.set(String::new());
    };
    view!{
        <fieldset class="spm-logbook">
            <legend>"Logbook SPM · "{year}</legend>
            <p class="hint">"Pratinjau perhitungan. Catatan hanya tersedia selama tampilan ini terbuka dan tidak masuk laporan resmi."</p>
            <label>"Bulan pengamatan"
                <select on:change=move|ev|{
                    if let Ok(m @ 1..=12)=event_target_value(&ev).parse::<u8>(){
                        month.set(m);draft.set(String::new());
                    }
                }>
                    {["Januari","Februari","Maret","April","Mei","Juni","Juli","Agustus","September","Oktober","November","Desember"].into_iter().enumerate().map(|(i,name)|view!{<option value=(i+1).to_string()>{name}</option>}).collect_view()}
                </select>
            </label>
            <div class="spm-row">
                <label>{description}
                {if choice {
                    view!{<select on:change=move|ev|draft.set(event_target_value(&ev)) prop:value=move||draft.get()>
                       <option value="">"Pilih hasil"</option><option value="1">{labels[1]}</option><option value="0">{labels[0]}</option>
                    </select>}.into_any()
                }else{
                    view!{<input type="number" min="0" step="any" inputmode="decimal" autocomplete="off" prop:value=move||draft.get() on:input=move|ev|draft.set(event_target_value(&ev))/>}.into_any()
                }}</label>
                <button type="button" disabled=move||parsed().is_none() on:click=add>
                    {move||if single && !current().is_empty(){"Ganti nilai"}else{"Tambah catatan"}}
                </button>
            </div>
            {move||(!draft.get().is_empty() && parsed().is_none()).then(||view!{<p role="alert">"Periksa batas nilai pengamatan."</p>})}
            <output aria-live="polite">{move||{
                let rows=current();
                if rows.is_empty(){return "Belum ada catatan bulan ini.".to_owned()}
                let totals=profile.with_value(|p|calculate(p,month.get(),&rows));
                if let Some(t)=totals && let Some(value)=t.value {
                    let status=match t.target_met{Some(true)=>"Target tercapai",Some(false)=>"Target belum tercapai",None=>"Target belum ditetapkan"};
                    format!("{} catatan · {} {} · {status}",rows.len(),value.to_string().replace('.',","),unit)
                }else{"Hasil belum dapat dihitung.".to_owned()}
            }}</output>
            <div class="table-scroll staff-table observations" role="region" tabindex="0" aria-label="Catatan SPM">
            <table class="portal-table" aria-label="Catatan SPM">
            <thead><tr><th scope="col">"No."</th><th scope="col">"Pengamatan"</th><th scope="col">"Tindakan"</th></tr></thead>
            <tbody>{move||current().into_iter().enumerate().map(|(i,v)|{
                let display=if choice{labels[v as usize].to_owned()}else{v.to_string().replace('.',",")};
                view!{<tr><td>{i+1}</td><td>{display}</td><td><button type="button" aria-label=format!("Hapus catatan {}",i+1) on:click=move|_|{
                    let idx=month.get_untracked() as usize-1;
                    entries.update(|all|{all[idx].remove(i);});
                }>"Hapus"</button></td></tr>}
            }).collect_view()}</tbody></table></div>
        </fieldset>
    }.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn observations_supply_the_existing_month_engine() {
        for (method, rows, expected) in [
            ("ratio", vec![1., 1., 0., 1., 1.], 0.8),
            ("no_event_rate", vec![0., 1.], 0.5),
            ("time_average", vec![100., 50.], 75.),
            ("manual_value", vec![75.], 75.),
            ("score_to_percent", vec![2., 4.], 75.),
        ] {
            let row = json!({"source_mode":"standalone","target_operator":"≥","target_value":expected,"calculation_config":{"method":method,"scale_max":4}});
            assert!(calculate(&row, 1, &[]).is_none());
            let r = calculate(&row, 2, &rows).unwrap();
            assert_eq!(r.value, Some(expected));
            assert_eq!(r.target_met, Some(true));
            let mode = Method::for_profile(&row).unwrap();
            for bad in ["", "NaN", "inf", "-1"] {
                assert_eq!(mode.value(&row, bad), None);
            }
            assert_eq!(mode.value(&row, "0"), Some(0.));
        }
    }
    #[test]
    fn no_manual_aggregate_fallback() {
        for mode in ["quality_linked", "quality_denominator_linked", "other"] {
            assert!(
                Method::for_profile(
                    &json!({"source_mode":mode,"calculation_config":{"method":"ratio"}})
                )
                .is_none()
            );
        }
        assert!(Method::Score.value(&json!({}), "5").is_none());
        assert!(Method::Ratio.value(&json!({}), "3").is_none());
        assert!(Method::WithoutEvent.value(&json!({}), "0.1").is_none());
        assert!(
            calculate(
                &json!({"source_mode":"standalone","calculation_config":{"method":"manual_value"}}),
                1,
                &[1., 2.]
            )
            .is_none()
        );
    }
}
