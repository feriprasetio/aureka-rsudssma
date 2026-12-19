use aureka_contracts::{Module, access::WorkspaceContext};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Case<'a> {
    context: WorkspaceContext,
    module: Module,
    section: &'a str,
    expected: Option<&'a str>,
}

#[test]
#[ignore = "requires generated fixtures from pinned source"]
fn source_access_parity() {
    let path = std::env::var("AUREKA_ACCESS_FIXTURE").unwrap();
    let fixture = std::fs::read(path).unwrap();
    let cases: Vec<Case<'_>> = serde_json::from_slice(&fixture).unwrap();
    let mut grid = std::collections::BTreeSet::new();
    for case in &cases {
        let Case {
            context,
            module,
            section,
            expected,
        } = *case;
        grid.insert((context.role as u8, context.room_id));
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
                blocked.accepted_section(module, section).is_none(),
                "{case:?}"
            );
        }
        let actual = context.accepted_section(module, section);
        assert_eq!(actual.as_deref(), expected, "{case:?}");
    }
    assert_eq!(grid.len(), 8 * 39);
    assert_eq!(cases.len(), 8 * 39 * 16 * 78);
    println!("AUREKA_ACCESS_PARITY={}", cases.len());
}
