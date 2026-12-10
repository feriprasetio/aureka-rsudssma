use aureka_engine::inm_source_projection::{SourceProjection, project_internal_page};
use serde_json::Value;

#[test]
#[ignore = "requires isolated PostgreSQL source fixture"]
fn source_inm_projection_parity() {
    let path = std::env::var("AUREKA_INM_SOURCE_FIXTURE").unwrap();
    let f: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cases = f["cases"].as_array().unwrap();
    assert!(cases.len() >= 3);
    let mut total = 0;
    for c in cases {
        let full = project_internal_page(
            &c["effective"],
            &f["profiles"],
            SourceProjection::EffectiveFull,
        )
        .unwrap();
        let slim = project_internal_page(
            &c["effective"],
            &f["profiles"],
            SourceProjection::CandidateMinimal,
        )
        .unwrap();
        assert_eq!(full, c["effective"], "effective: {}", c["name"]);
        assert_eq!(slim, c["candidate"], "candidate: {}", c["name"]);
        total += full.as_array().unwrap().len();
    }
    assert!(total >= 9);
    println!("AUREKA_INM_SOURCE_PROJECTION_PARITY={total}");
}
