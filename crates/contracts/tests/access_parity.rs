use aureka_contracts::{Module, access::WorkspaceContext};
use serde_json::Value;

#[test]
#[ignore = "requires generated fixtures from pinned source"]
fn source_access_parity() {
    let path = std::env::var("AUREKA_ACCESS_FIXTURE").unwrap();
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cases = fixture.as_array().unwrap();
    let mut grid = std::collections::BTreeSet::new();
    for case in cases {
        let context: WorkspaceContext = serde_json::from_value(case["context"].clone()).unwrap();
        grid.insert((case["context"]["role"].as_str().unwrap(), context.room_id));
        for blocked in [
            WorkspaceContext {
                active: false,
                ..context
            },
            WorkspaceContext {
                permissions_ready: false,
                ..context
            },
            WorkspaceContext {
                password_change_required: true,
                ..context
            },
        ] {
            assert!(
                blocked
                    .accepted_section(
                        serde_json::from_value(case["module"].clone()).unwrap(),
                        case["section"].as_str().unwrap()
                    )
                    .is_none()
            );
        }
        let module: Module = serde_json::from_value(case["module"].clone()).unwrap();
        let section = case["section"].as_str().unwrap();
        let actual = context.accepted_section(module, section);
        assert_eq!(actual.as_deref(), case["expected"].as_str(), "{case}");
    }
    assert_eq!(grid.len(), 8 * 39);
    assert_eq!(cases.len(), 8 * 39 * 16 * 78);
    println!("AUREKA_ACCESS_PARITY={}", cases.len());
}
