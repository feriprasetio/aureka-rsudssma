//! Patient-episode draft contract shared by the form and the authenticated Worker.
//! Only single-grain, categorical 2026 layouts with an identified admission field.
use crate::encounter_trace::history_iso_day;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const MAX_BODY_BYTES: usize = 32_768;
pub const PATH: &str = "/api/v1/quality/episode-drafts";
pub const LAYOUTS: &str = include_str!("../../../apps/web/src/logbook-layout.json");

// Source QualityIndicatorWorkspace.normalizedDiagnosis, in source precedence order.
pub const DIAGNOSIS: [&str; 6] = [
    "Diagnosa Tegak",
    "Diagnosa",
    "Diagnosa IGD",
    "Diagnosa Pasien",
    "Diagnosis Medis",
    "Diagnosa Operasi",
];

impl Draft {
    pub fn eligible(&self, checks: &Value) -> bool {
        let dx = DIAGNOSIS
            .iter()
            .find_map(|key| self.fields.get(*key))
            .map(String::as_str)
            .unwrap_or_default();
        checks.as_object().is_some_and(|categories| {
            categories.len() == self.answers.len()
                && self.answers.keys().all(|code| {
                    categories
                        .get(code)
                        .and_then(Value::as_str)
                        .is_some_and(|category| crate::logbook_form::applicable(category, dx))
                })
        })
    }
}

pub fn admission(room: u32) -> Option<&'static str> {
    Some(match room {
        6 => "Waktu Masuk",
        4 | 7 | 14 | 18..=24 | 26 | 27 | 32 | 36 => "Tanggal Masuk",
        12 => "Tanggal Dilayani",
        31 => "Tanggal Berkunjung",
        34 => "Tanggal Kunjungan",
        35 => "Tanggal Visite",
        _ => return None,
    })
}

pub fn medical_number(room: u32) -> &'static str {
    if room == 36 {
        "No. RM"
    } else {
        "No. Rekam Medis"
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub room: u32,
    pub save: Option<Draft>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub id: String,
    pub revision: u32,
    pub catalog: String,
    pub fields: BTreeMap<String, String>,
    pub answers: BTreeMap<String, Answer>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub answer: String,
    pub code: Option<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_text: Option<String>,
}

fn valid_field(kind: &str, s: &str) -> bool {
    if s.is_empty() {
        return true;
    }
    if s.contains('\0') || s.len() > 2048 {
        return false;
    }
    match kind {
        "select" => matches!(s, "Elektif" | "Cyto"),
        "date" => history_iso_day(s) == Some(s),
        "datetime-local" => {
            s.len() == 16
                && s.as_bytes()[10] == b'T'
                && history_iso_day(s).is_some()
                && crate::logbook_form::clock(&s[11..])
        }
        "number" => s.parse::<f64>().is_ok_and(|n| n.is_finite() && n >= 0.),
        "text" | "textarea" => true,
        _ => false,
    }
}

#[derive(Debug, PartialEq)]
pub enum Invalid<'a> {
    Unit,
    Metadata,
    Required(&'static str),
    Field(&'a str),
    AdmissionYear,
    Chronology(&'static str),
    Answer,
}

impl Request {
    pub fn valid(&self) -> bool {
        self.validate().is_ok()
    }

    /// Return the field name only. Never echo clinical values in validation errors.
    pub fn validate(&self) -> Result<(), Invalid<'_>> {
        let key = admission(self.room).ok_or(Invalid::Unit)?;
        let Some(d) = &self.save else { return Ok(()) };
        let fields = &d.fields;
        let get = |k: &str| fields.get(k).map(String::as_str).unwrap_or_default();
        for required in ["Nama Pasien", medical_number(self.room), key] {
            if get(required).trim().is_empty() {
                return Err(Invalid::Required(required));
            }
        }
        if d.catalog.len() != 64
            || !d.catalog.bytes().all(|b| b.is_ascii_hexdigit())
            || d.revision >= i32::MAX as u32
            || d.id.len() != 36
            || d.answers.len() > 64
        {
            return Err(Invalid::Metadata);
        }
        let schema = serde_json::from_str::<Value>(LAYOUTS).map_err(|_| Invalid::Unit)?;
        let layout = schema[self.room.to_string()]["fields"]
            .as_array()
            .ok_or(Invalid::Unit)?;
        for (name, s) in fields {
            let field = layout
                .iter()
                .find(|v| v[0] == *name && v[1] != "computed")
                .ok_or(Invalid::Metadata)?;
            if !valid_field(field[1].as_str().unwrap_or_default(), s) {
                return Err(Invalid::Field(name));
            }
        }
        let date = history_iso_day(get(key)).ok_or(Invalid::Field(key))?;
        if !date.starts_with("2026-") {
            return Err(Invalid::AdmissionYear);
        }
        if get("Tanggal Lahir") > date {
            return Err(Invalid::Chronology("Tanggal Lahir"));
        }
        for (field, earliest) in [
            ("Tanggal Keluar", date),
            ("Tanggal Pelaporan", date),
            ("Waktu Transfer", get(key)),
        ] {
            if !get(field).is_empty() && get(field) < earliest {
                return Err(Invalid::Chronology(field));
            }
        }
        if !d.answers.iter().all(|(k, a)| {
            k.len() <= 24
                && k.strip_prefix(&format!("{}.", self.room))
                    .is_some_and(|suffix| {
                        !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
                    })
                && !a.answer.trim().is_empty()
                && !a.answer.contains('\0')
                && a.answer.len() <= 2048
                && a.free_text.as_ref().is_none_or(|s| {
                    s.len() <= 512
                        && !s.contains('\0')
                        && match a.code {
                            Some(1) => s.is_empty(),
                            Some(3) => !s.trim().is_empty(),
                            _ => false,
                        }
                })
                && matches!(a.code, None | Some(1..=3))
        }) {
            return Err(Invalid::Answer);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn sample(room: u32) -> Request {
        let entry = if room == 6 {
            "2026-02-03T14:25"
        } else {
            "2026-02-03"
        };
        serde_json::from_value(json!({
            "room":room, "save":{
                "id":"00000000-0000-4000-9000-000000000001","revision":0,"catalog":"a".repeat(64),
                "fields":{"Nama Pasien":"Synthetic",(medical_number(room)):"001",(admission(room).unwrap()):entry},
                "answers":{}
            }
        })).unwrap()
    }

    #[test]
    fn all_draft_units_report_required_fields_and_year() {
        for room in (1..=38).filter(|n| admission(*n).is_some()) {
            let mut input = sample(room);
            assert_eq!(input.validate(), Ok(()));
            for name in [
                "Nama Pasien",
                medical_number(room),
                admission(room).unwrap(),
            ] {
                let fields = &mut input.save.as_mut().unwrap().fields;
                let original = fields.insert(name.into(), "  ".into()).unwrap();
                assert_eq!(input.validate(), Err(Invalid::Required(name)));
                input
                    .save
                    .as_mut()
                    .unwrap()
                    .fields
                    .insert(name.into(), original);
            }
            let entry = input
                .save
                .as_mut()
                .unwrap()
                .fields
                .get_mut(admission(room).unwrap())
                .unwrap();
            *entry = entry.replace("2026", "2025");
            assert_eq!(input.validate(), Err(Invalid::AdmissionYear));
        }
    }

    #[test]
    fn time_order_and_utf8_limits_are_specific() {
        let mut input = sample(6);
        for (value, expected) in [
            (
                "2026-02-03T14:24",
                Err(Invalid::Chronology("Waktu Transfer")),
            ),
            ("2026-02-03T14:25", Ok(())),
            ("2026-02-03T14:60", Err(Invalid::Field("Waktu Transfer"))),
        ] {
            input
                .save
                .as_mut()
                .unwrap()
                .fields
                .insert("Waktu Transfer".into(), value.into());
            assert_eq!(input.validate(), expected);
        }
        let mut input = sample(22);
        for (key, label, code, detail, ok) in [
            ("22.2", "Synthetic", 3, "é".repeat(256), true),
            ("22.2", "Synthetic", 3, "é".repeat(257), false),
            ("22.2", "Synthetic", 3, " \t".into(), false),
            ("22.2", "Synthetic", 1, String::new(), true),
            ("22.2", "Synthetic", 1, "stale".into(), false),
            ("22.2", "x\0y", 3, "item".into(), false),
            ("22.", "Synthetic", 3, "item".into(), false),
            ("22.x", "Synthetic", 3, "item".into(), false),
        ] {
            input.save.as_mut().unwrap().answers = BTreeMap::from([(
                key.to_owned(),
                Answer {
                    answer: label.to_owned(),
                    code: Some(code),
                    free_text: Some(detail),
                },
            )]);
            assert_eq!(
                input.validate(),
                if ok { Ok(()) } else { Err(Invalid::Answer) }
            );
        }
    }

    #[test]
    fn layouts_and_closed_request() {
        assert!(valid_field("select", "Elektif") && valid_field("select", "Cyto"));
        assert!(!valid_field("select", "Unknown"));
        assert_eq!((1..=38).filter(|&n| admission(n).is_some()).count(), 19);
        let schema: Value = serde_json::from_str(LAYOUTS).unwrap();
        for room in 1..=38 {
            let Some(field) = admission(room) else {
                continue;
            };
            let layout = &schema[room.to_string()]["fields"];
            for k in ["Nama Pasien", medical_number(room), field] {
                assert!(layout.as_array().unwrap().iter().any(|f| f[0] == k));
            }
        }
        for bad in [
            json!({"room":6,"actor":"other"}),
            json!({"room":6,"status":"ready"}),
            json!({"room":6,"save":{"numerator":1}}),
        ] {
            assert!(serde_json::from_value::<Request>(bad).is_err());
        }
        let mut input:Request=serde_json::from_value(json!({"room":6,"save":{"id":"00000000-0000-4000-9000-000000000001","revision":0,"catalog":"a".repeat(64),"fields":{"Nama Pasien":"Synthetic","No. Rekam Medis":"000001","Waktu Masuk":"2026-02-28T12:00"},"answers":{}}})).unwrap();
        assert!(input.valid());
        for (k, v) in [
            ("Waktu Transfer", "2026-02-28T10:00"),
            ("Waktu Masuk", "2026-02-29T12:00"),
            ("Waktu Masuk", "2026-01-01T25:00"),
            ("status", "ready"),
            ("No. Rekam Medis", " "),
        ] {
            let old = input
                .save
                .as_mut()
                .unwrap()
                .fields
                .insert(k.into(), v.into());
            assert!(!input.valid(), "{k}");
            let f = &mut input.save.as_mut().unwrap().fields;
            f.remove(k);
            if let Some(old) = old {
                f.insert(k.into(), old);
            }
        }
        let draft = input.save.as_mut().unwrap();
        draft.answers.insert(
            "6.1".into(),
            Answer {
                answer: "Synthetic".into(),
                code: Some(1),
                free_text: None,
            },
        );
        let audit = json!({"6.1":"IMP-Unit Audit Medis Stroke"});
        assert!(!draft.eligible(&audit));
        for field in DIAGNOSIS {
            draft.fields.insert(field.into(), "stroke".into());
            assert!(draft.eligible(&audit));
            assert!(!draft.eligible(&json!({"6.2":"IMP"})));
            draft.fields.remove(field);
        }
        input.room = 5;
        assert!(!input.valid());
    }
}
