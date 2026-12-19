use aureka_contracts::appearance::{Appearance, FIELDS, KEY, LEGACY_MOTION, LEGACY_SIZE};
use serde_json::{Value, json};

#[test]
fn only_canonical_choices_are_serializable() {
    let defaults = Appearance::default();
    let mut prefs = defaults;
    assert_eq!(FIELDS.len(), 10);
    for field in FIELDS {
        assert_eq!(defaults.value(field.key), field.default);
        assert!(field.choices.iter().any(|&(v, _)| v == field.default));
        assert!(!prefs.set(field.key, "obsolete"));
        for &(id, _) in field.choices {
            assert!(prefs.set(field.key, id));
            assert_eq!(json!(prefs)[field.key], id);
        }
    }
    assert!(!prefs.set("unknown", "off"));
    assert_eq!(json!(prefs).as_object().unwrap().len(), FIELDS.len());
}

#[test]
fn restricted_storage_falls_back_atomically() {
    for blocked in [KEY, LEGACY_SIZE, LEGACY_MOTION] {
        let actual = Appearance::read(
            |key| {
                if key == blocked {
                    return Err(());
                }
                Ok(match key {
                    LEGACY_SIZE => Some("besar".into()),
                    LEGACY_MOTION => Some("off".into()),
                    _ => None,
                })
            },
            |_| unreachable!(),
        );
        assert_eq!(actual, Appearance::default());
    }
}

#[test]
#[ignore = "requires the pinned TypeScript reader"]
fn source_appearance_parity() {
    let path = std::env::var("AUREKA_APPEARANCE_FIXTURE").unwrap();
    let cases: Vec<Value> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    for row in &cases {
        let prefs = Appearance::read(
            |key| Ok::<_, ()>(row["storage"][key].as_str().map(str::to_owned)),
            |raw| {
                let mut prefs = Appearance::default();
                let parsed: Value = serde_json::from_str(raw).unwrap_or_default();
                for field in FIELDS {
                    if let Some(choice) = parsed[field.key].as_str() {
                        prefs.set(field.key, choice);
                    }
                }
                prefs
            },
        );
        assert_eq!(json!(prefs), row["expected"], "{row}");
        for field in FIELDS {
            assert_eq!(row["attributes"][field.attribute], prefs.value(field.key));
        }
    }
    assert!(cases.len() >= 90);
    println!("AUREKA_APPEARANCE_PARITY={}", cases.len());
}
