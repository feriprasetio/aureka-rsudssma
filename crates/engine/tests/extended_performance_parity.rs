//! Synthetic regression cases for allocation and scan optimizations.
use aureka_engine::{governance, oppe_score, tabular};
use serde_json::{Value, json};

#[test]
fn csv_keeps_escaping_and_empty_rows() {
    let header = vec![json!("a"), json!("b")];
    let rows = vec![
        vec![json!("a;b"), json!("quote\""), json!("\r\n")],
        vec![],
        vec![json!("=SUM(1)"), json!(-1.5), Value::Null],
    ];
    let legacy = format!(
        "\u{feff}{}",
        std::iter::once(header.as_slice())
            .chain(rows.iter().map(Vec::as_slice))
            .map(|r| r
                .iter()
                .map(tabular::csv_cell)
                .collect::<Vec<_>>()
                .join(";"))
            .collect::<Vec<_>>()
            .join("\r\n")
    );
    assert_eq!(tabular::csv_table(&header, &rows), legacy);
}

#[test]
fn oppe_keeps_exclusions_and_unknown_status() {
    let items = [
        ("meetings_annual", "pending"),
        ("a", "good"),
        ("b", "needs_review"),
        ("c", "insufficient_data"),
        ("d", "unknown"),
    ]
    .map(|(id, status)| oppe_score::ManualItem {
        id: id.into(),
        status: status.into(),
    });
    let result = oppe_score::manual(&items, 3);
    assert_eq!(result.score, Some(50.0));
    assert_eq!((result.applicable, result.assessed), (4, 4));
    assert!(!result.complete);
    let result = oppe_score::manual(&items, 4);
    assert_eq!((result.applicable, result.assessed), (5, 4));
    assert!(!result.complete);
    assert_eq!(oppe_score::manual(&[], 1).score, None);
}

#[test]
fn governance_keeps_status_semantics() {
    let action = |status: &str, date: Option<&str>| governance::Action {
        recommendation_id: None,
        status: status.into(),
        due_date: date.map(str::to_owned),
        improvement_method: "PDSA".into(),
        cycle_plan: "Plan".into(),
        cycle_do: "Do".into(),
        cycle_study_check: "Study".into(),
        cycle_act: "Act".into(),
    };
    let rows = [
        action("terbuka", Some("2026-01-01")),
        action("selesai", Some("2026-01-01")),
        action("unknown", None),
        action("berjalan", Some("invalid")),
    ];
    let out = governance::review(&rows, "2026-12-11");
    assert_eq!(
        (out.total, out.other, out.overdue, out.without_due),
        (4, 1, 1, 1)
    );
    assert_eq!(out.unlinked, 4);
    assert_eq!(out.incomplete_cycle, 0);
}
