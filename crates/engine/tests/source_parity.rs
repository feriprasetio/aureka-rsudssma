use aureka_engine::{
    SPM_MONTH_VALUES,
    logbook::{EvidenceBatch, Preview, preview_evidence},
    ordered_sum,
    realcost::{EpisodeFacts, Reconciliation, reconcile_episodes},
    rollup_spm,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    sums: Vec<SumCase>,
    spm: Vec<SpmCase>,
    realcost: Vec<RealcostCase>,
    logbook: Vec<LogbookCase>,
}

#[derive(Deserialize)]
struct SumCase {
    input: Vec<f64>,
    expected: f64,
}

#[derive(Deserialize)]
struct SpmCase {
    input: Vec<Vec<f64>>,
    expected: Vec<f64>,
}

#[derive(Deserialize)]
struct RealcostCase {
    input: Vec<EpisodeFacts>,
    expected: Reconciliation,
}

#[derive(Deserialize)]
struct LogbookCase {
    input: EvidenceBatch,
    expected: Preview,
}

#[test]
#[ignore = "requires synthetic fixtures generated from the exact pinned source in CI"]
fn source_kernel_parity() {
    let path = std::env::var("AUREKA_ENGINE_FIXTURE").expect("fixture path required");
    let fixture: Fixture =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(fixture.sums.len() >= 10);
    assert!(fixture.spm.len() >= 5);
    assert!(fixture.realcost.len() >= 5);
    assert!(fixture.logbook.len() >= 5);
    let counts = [
        fixture.sums.len(),
        fixture.spm.len(),
        fixture.realcost.len(),
        fixture.logbook.len(),
    ];
    for case in fixture.sums {
        assert_eq!(ordered_sum(&case.input), case.expected);
    }
    for case in fixture.spm {
        let profiles: Vec<[f64; SPM_MONTH_VALUES]> = case
            .input
            .into_iter()
            .map(|row| row.try_into().unwrap())
            .collect();
        assert_eq!(rollup_spm(&profiles).as_slice(), case.expected);
    }
    for case in fixture.realcost {
        assert_eq!(reconcile_episodes(&case.input), case.expected);
    }
    for case in fixture.logbook {
        assert_eq!(preview_evidence(&case.input), case.expected);
    }
    println!("AUREKA_ENGINE_PARITY={counts:?}");
}
