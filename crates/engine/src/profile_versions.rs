//! Read-only comparison of already authorized profile metadata.
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;

fn safe_positive(v: &Value) -> Option<u64> {
    let n = v.as_f64()?;
    (n.fract() == 0.0 && (1.0..=9_007_199_254_740_991.0).contains(&n)).then_some(n as u64)
}

fn identity_number(v: &Value) -> Option<u64> {
    if let Some(s) = v.as_str() {
        return safe_positive(&serde_json::json!(s.trim().parse::<f64>().ok()?));
    }
    safe_positive(v)
}

fn identity(row: &Value) -> Option<(&str, u64, u64)> {
    let code = row["code"].as_str().filter(|s| !s.is_empty())?;
    let room = identity_number(&row["room_id"])?;
    let year = identity_number(&row["profile_year"]).filter(|v| *v >= 1900)?;
    Some((code, room, year))
}

#[derive(Debug, Serialize)]
pub struct Versions<'a> {
    pub rows: Vec<&'a Value>,
    pub ambiguous: bool,
}

pub fn resolve<'a>(rows: &'a [Value], anchor: &Value) -> Versions<'a> {
    let empty = Versions {
        rows: Vec::new(),
        ambiguous: false,
    };
    let Some(key) = identity(anchor) else {
        return empty;
    };
    let Some(id) = anchor["id"].as_str() else {
        return empty;
    };
    if !rows
        .iter()
        .any(|r| r["id"].as_str() == Some(id) && identity(r) == Some(key))
    {
        return empty;
    }
    let mut matching: Vec<_> = rows.iter().filter(|r| identity(r) == Some(key)).collect();
    let mut ids = BTreeSet::new();
    let mut versions = BTreeSet::new();
    if matching.iter().any(|r| {
        !r["id"]
            .as_str()
            .is_some_and(|id| !id.is_empty() && ids.insert(id))
            || !safe_positive(&r["version"]).is_some_and(|v| versions.insert(v))
    }) {
        return Versions {
            rows: Vec::new(),
            ambiguous: true,
        };
    }
    matching.sort_by_key(|r| std::cmp::Reverse(safe_positive(&r["version"])));
    Versions {
        rows: matching,
        ambiguous: false,
    }
}

#[derive(Debug, Serialize)]
pub struct Difference {
    pub label: &'static str,
    pub before: String,
    pub after: String,
    pub changed: bool,
}

fn printable(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "Belum tercatat".into(),
        Some(Value::String(s)) if s.is_empty() => "Belum tercatat".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => n.as_f64().map(|n| n.to_string()).unwrap_or_default(),
        _ => "Metadata terstruktur".into(),
    }
}

fn describe(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "Belum tercatat".into(),
        Some(Value::Array(a)) => format!("{} pilihan", a.len()),
        _ => "Metadata tersimpan".into(),
    }
}

fn equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| equal(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| equal(v, w)))
        }
        _ => a == b,
    }
}

fn changed(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => !equal(a, b),
        (None, None) => false,
        _ => true,
    }
}

pub fn compare(before: &Value, after: &Value) -> Option<Vec<Difference>> {
    let key = identity(before)?;
    let a = safe_positive(&before["version"])?;
    let b = safe_positive(&after["version"])?;
    if identity(after) != Some(key) || before.get("id") == after.get("id") || a == b {
        return None;
    }
    let fields = [
        ("Nama indikator", "title", false),
        ("Program", "indicator_type", false),
        ("Kategori", "category", false),
        ("Satuan", "unit_of_measure", false),
        ("Target", "target_text", false),
        ("Operator target", "target_operator", false),
        ("Nilai target", "target_value", false),
        ("Definisi pembilang", "numerator_definition", false),
        ("Definisi penyebut", "denominator_definition", false),
        ("Grain pengukuran", "measurement_grain", false),
        ("Metode pengukuran", "measurement_type", true),
        ("Arah indikator", "indicator_direction", true),
        ("Status target", "target_status", true),
        ("Dasar target", "target_basis", true),
        ("Status versi saat ini", "status", false),
        ("Aktif saat ini", "is_active", false),
    ];
    let mut result = Vec::with_capacity(18);
    for (label, key, nested) in fields {
        let a = if nested {
            before["schema_json"].get(key)
        } else {
            before.get(key)
        };
        let b = if nested {
            after["schema_json"].get(key)
        } else {
            after.get(key)
        };
        result.push(Difference {
            label,
            before: printable(a),
            after: printable(b),
            changed: changed(a, b),
        });
    }
    for (key, label) in [
        ("schema_json", "Konfigurasi pengukuran (JSON)"),
        ("options_json", "Pilihan respons (JSON)"),
    ] {
        let a = before.get(key);
        let b = after.get(key);
        result.push(Difference {
            label,
            before: describe(a),
            after: describe(b),
            changed: changed(a, b),
        });
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn duplicate_versions_are_ambiguous() {
        let a = json!({"id":"a","code":"X","room_id":1,"profile_year":2026,"version":1});
        let mut b = a.clone();
        b["id"] = json!("b");
        assert!(resolve(&[a.clone(), b], &a).ambiguous);
    }
}
