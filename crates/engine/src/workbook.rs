//! Row materiality, not an XLSX parser or import permission check.
use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;

pub fn excel_error(value: &Value) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    value.as_str().is_some_and(|s| {
        RE.get_or_init(|| {
            Regex::new(r"(?i)^#(?:REF!|VALUE!|NUM!|NAME\?|DIV/0!|N/A|NULL!|SPILL!|CALC!)(?:\s|$)")
                .unwrap()
        })
        .is_match(s.trim())
    })
}

pub fn material_row(values: &Value, fields: &[String], observations: &[String]) -> bool {
    fields
        .iter()
        .chain(observations)
        .filter(|k| !k.is_empty())
        .any(|k| {
            let v = &values[k];
            !excel_error(v)
                && match v {
                    Value::Number(n) => n.as_f64().is_some_and(f64::is_finite),
                    Value::Bool(_) => true,
                    Value::String(s) => !s.trim().is_empty(),
                    _ => false,
                }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_configured_fields_establish_material_row() {
        let fields = ["value".to_owned()];
        assert!(!material_row(
            &json!({"number": 1, "value": "#REF!"}),
            &fields,
            &[]
        ));
        assert!(material_row(&json!({"value": 0}), &fields, &[]));
        assert!(material_row(&json!({"value": false}), &fields, &[]));
    }
}
