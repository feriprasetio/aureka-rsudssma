use aureka_contracts::{Module, navigation::resolve_workspace_hash};
use serde_json::Value;

#[test]
fn fallback_and_cross_module_aliases() {
    assert_eq!(resolve_workspace_hash("#unknown").module, Module::Home);
    assert_eq!(
        resolve_workspace_hash("#MUTU-KLINIS/OPPE-FPPE").module,
        Module::Staff
    );
    assert_eq!(
        resolve_workspace_hash("#pasien/register-pasien/pola-perawatan/los").section,
        "los"
    );
    assert_eq!(
        resolve_workspace_hash("#peningkatan-kinerja-klinis/clinical-pathway/manual").section,
        "pathway-manual"
    );
}

#[test]
#[ignore = "requires fixture generated from exact pinned source in CI"]
fn pinned_source_routes_match() {
    let fixture = std::env::var("AUREKA_ROUTE_FIXTURE").expect("source fixture required");
    let raw = std::fs::read_to_string(fixture).expect("read source fixture");
    let rows: Vec<Value> = serde_json::from_str(&raw).expect("valid fixture");
    assert!(rows.len() >= 1000, "fixture coverage unexpectedly small");
    for row in &rows {
        let route = row["hash"].as_str().expect("hash string");
        let actual = serde_json::to_value(resolve_workspace_hash(route)).unwrap();
        assert_eq!(actual, row["expected"], "route: {route}");
    }
    println!("AUREKA_SOURCE_ROUTE_PARITY={}", rows.len());
}
