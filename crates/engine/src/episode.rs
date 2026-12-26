//! Multi-year (2026 & 2027) logbook draft contract shared by the form and the authenticated Worker.
//! Supports all 38 hospital units across all 5 measurement grains.
use crate::encounter_trace::history_iso_day;
use crate::logbook_form::Grain;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const MAX_BODY_BYTES: usize = 32_768;
pub const PATH: &str = "/api/v1/quality/episode-drafts";
pub const LAYOUTS: &str = include_str!("../../../apps/web/src/logbook-layout.json");
pub const SUPPORTED_YEARS: [i32; 2] = [2026, 2027];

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

pub fn room_grain(room: u32) -> Option<Grain> {
    Some(match room {
        5 => Grain::DailyMetric,
        11 => Grain::ProviderDay,
        1 | 3 | 29 => Grain::Event,
        2 | 15 | 16 | 17 | 28 | 30 | 38 => Grain::Activity,
        4 | 6..=10 | 12..=14 | 18..=27 | 31..=37 => Grain::PatientEpisode,
        _ => return None,
    })
}

/// Primary date/timestamp field for each of the 38 hospital rooms.
pub fn admission(room: u32) -> Option<&'static str> {
    Some(match room {
        1 => "Tanggal Aduan",
        2 => "Tanggal Keluhan",
        3 => "Tanggal Permintaan",
        4 | 7 | 8 | 9 | 13 | 14 | 18..=27 | 32 | 33 | 36 | 37 => "Tanggal Masuk",
        5 | 11 | 38 => "Tanggal pengamatan",
        6 => "Waktu Masuk",
        10 => "Waktu Permintaan",
        12 => "Tanggal Dilayani",
        15 => "Tanggal Pertemuan",
        16 => "Tanggal Pengamatan",
        17 => "Tanggal Pengukuran",
        28 => "Tanggal Audit",
        29 => "Tanggal Lapor",
        30 => "Tanggal Mulai Praktek",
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

/// Required non-empty input fields per unit according to its measurement grain.
pub fn required_fields(room: u32) -> Vec<&'static str> {
    let Some(date_key) = admission(room) else {
        return Vec::new();
    };
    match room_grain(room) {
        Some(Grain::PatientEpisode) => vec!["Nama Pasien", medical_number(room), date_key],
        Some(Grain::Event) => match room {
            1 | 3 => vec!["Nama Pasien", date_key],
            29 => vec!["Insiden yang Terjadi", date_key],
            _ => vec![date_key],
        },
        Some(Grain::Activity) => match room {
            2 => vec!["Gangguan IT", date_key],
            15 => vec!["Nama Pertemuan Ilmiah", date_key],
            16 => vec![date_key, "Area Pengamatan"],
            17 => vec![date_key, "Metode/Area Survei"],
            28 => vec![date_key, "Uraian Temuan Audit"],
            30 => vec!["Nama Mahasiswa", date_key],
            38 => vec![date_key, "Catatan kegiatan"],
            _ => vec![date_key],
        },
        Some(Grain::DailyMetric) => vec![date_key, "Alur layanan"],
        Some(Grain::ProviderDay) => vec![date_key, "Klinik", "Dokter"],
        None => Vec::new(),
    }
}

/// Return the dropdown options configured for a `select` field in `logbook-layout.json`.
pub fn field_options(room: u32, field: &str) -> Vec<String> {
    let Ok(schema) = serde_json::from_str::<Value>(LAYOUTS) else {
        return Vec::new();
    };
    schema[room.to_string()]["fieldOptions"][field]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub room: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_year: Option<i32>,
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

fn valid_field(kind: &str, s: &str, allowed_options: Option<&[Value]>) -> bool {
    if s.is_empty() {
        return true;
    }
    if s.contains('\0') || s.len() > 2048 {
        return false;
    }
    match kind {
        "select" => match allowed_options {
            Some(opts) if !opts.is_empty() => opts.iter().any(|o| o.as_str() == Some(s)),
            _ => true,
        },
        "date" => history_iso_day(s) == Some(s),
        "time" => crate::logbook_form::clock(s),
        "datetime-local" => {
            s.len() == 16
                && s.as_bytes()[10] == b'T'
                && history_iso_day(s).is_some()
                && crate::logbook_form::clock(&s[11..])
        }
        "number" => s.parse::<f64>().is_ok_and(|n| n.is_finite() && n >= 0.),
        "text" | "textarea" | "computed" => true,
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
    pub fn effective_year(&self) -> i32 {
        self.profile_year.unwrap_or(2026)
    }

    pub fn valid(&self) -> bool {
        self.validate().is_ok()
    }

    /// Return the field name only. Never echo clinical values in validation errors.
    pub fn validate(&self) -> Result<(), Invalid<'_>> {
        let key = admission(self.room).ok_or(Invalid::Unit)?;
        let year = self.effective_year();
        if !SUPPORTED_YEARS.contains(&year) {
            return Err(Invalid::AdmissionYear);
        }
        let Some(d) = &self.save else { return Ok(()) };
        let fields = &d.fields;
        let get = |k: &str| fields.get(k).map(String::as_str).unwrap_or_default();
        for required in required_fields(self.room) {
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
        let room_schema = &schema[self.room.to_string()];
        let layout = room_schema["fields"].as_array().ok_or(Invalid::Unit)?;
        let field_opts = room_schema.get("fieldOptions");
        for (name, s) in fields {
            let field = layout
                .iter()
                .find(|v| v[0] == *name)
                .ok_or(Invalid::Metadata)?;
            let kind = field[1].as_str().unwrap_or_default();
            let allowed = field_opts
                .and_then(|o| o.get(name))
                .and_then(Value::as_array)
                .map(Vec::as_slice);
            if !valid_field(kind, s, allowed) {
                return Err(Invalid::Field(name));
            }
        }
        let date = history_iso_day(get(key)).ok_or(Invalid::Field(key))?;
        let year_prefix = format!("{year}-");
        if !date.starts_with(&year_prefix) {
            return Err(Invalid::AdmissionYear);
        }
        if !get("Tanggal Lahir").is_empty() && get("Tanggal Lahir") > date {
            return Err(Invalid::Chronology("Tanggal Lahir"));
        }
        for (field, earliest) in [
            ("Tanggal Keluar", date),
            ("Tanggal Pelaporan", date),
            ("Tanggal Tindak Lanjut", get(key)),
            ("Tanggal Selesai Praktek", date),
            ("Waktu Transfer", get(key)),
        ] {
            if !get(field).is_empty() && get(field) < earliest {
                return Err(Invalid::Chronology(field));
            }
        }
        let room_prefix = format!("{}.", self.room);
        let room_2027_prefix = format!("IND2027-R{:02}-", self.room);
        if !d.answers.iter().all(|(k, a)| {
            let valid_code = k.len() <= 24
                && (k.strip_prefix(&room_prefix).is_some_and(|suffix| {
                    !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
                }) || k.strip_prefix(&room_2027_prefix).is_some_and(|suffix| {
                    !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
                }));
            valid_code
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

    fn sample_with_year(room: u32, year: i32) -> Request {
        let schema: Value = serde_json::from_str(LAYOUTS).unwrap();
        let layout = schema[room.to_string()]["fields"].as_array().unwrap();
        let date_key = admission(room).unwrap();
        let date_kind = layout
            .iter()
            .find(|v| v[0] == date_key)
            .and_then(|v| v[1].as_str())
            .unwrap_or("date");
        let entry = if date_kind == "datetime-local" {
            format!("{year}-02-03T14:25")
        } else {
            format!("{year}-02-03")
        };
        let mut fields = serde_json::Map::new();
        for req in required_fields(room) {
            if req == date_key {
                fields.insert(req.into(), json!(entry));
            } else if let Some(first_opt) = field_options(room, req).into_iter().next() {
                fields.insert(req.into(), json!(first_opt));
            } else {
                fields.insert(req.into(), json!("Synthetic"));
            }
        }
        serde_json::from_value(json!({
            "room": room,
            "profile_year": year,
            "save": {
                "id": "00000000-0000-4000-9000-000000000001",
                "revision": 0,
                "catalog": "a".repeat(64),
                "fields": fields,
                "answers": {}
            }
        }))
        .unwrap()
    }

    fn sample(room: u32) -> Request {
        sample_with_year(room, 2026)
    }

    #[test]
    fn all_38_units_work_across_2026_and_2027() {
        assert_eq!((1..=38).filter(|n| admission(*n).is_some()).count(), 38);
        assert_eq!((1..=38).filter(|n| room_grain(*n).is_some()).count(), 38);
        for year in [2026, 2027] {
            for room in 1..=38 {
                let mut input = sample_with_year(room, year);
                assert_eq!(input.validate(), Ok(()), "room={room} year={year}");
                for name in required_fields(room) {
                    let fields = &mut input.save.as_mut().unwrap().fields;
                    let original = fields.insert(name.into(), "  ".into()).unwrap();
                    assert_eq!(
                        input.validate(),
                        Err(Invalid::Required(name)),
                        "room={room} req={name}"
                    );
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
                *entry = entry.replace(&year.to_string(), "2025");
                assert_eq!(
                    input.validate(),
                    Err(Invalid::AdmissionYear),
                    "room={room} year={year}"
                );
            }
        }
    }

    #[test]
    fn dynamic_select_validation_uses_layout_options() {
        // Room 1 Level Masalah: Ringan/Sedang/Berat from 2027 Excel
        let mut r1 = sample_with_year(1, 2027);
        r1.save
            .as_mut()
            .unwrap()
            .fields
            .insert("Level Masalah".into(), "Ringan".into());
        assert_eq!(r1.validate(), Ok(()));
        r1.save
            .as_mut()
            .unwrap()
            .fields
            .insert("Level Masalah".into(), "InvalidLevel".into());
        assert_eq!(r1.validate(), Err(Invalid::Field("Level Masalah")));

        // Room 4 Jenis Tindakan: Elektif | Cyto
        let mut r4 = sample_with_year(4, 2027);
        r4.save
            .as_mut()
            .unwrap()
            .fields
            .insert("Jenis Tindakan".into(), "Elektif".into());
        assert_eq!(r4.validate(), Ok(()));
        r4.save
            .as_mut()
            .unwrap()
            .fields
            .insert("Jenis Tindakan".into(), "Unknown".into());
        assert_eq!(r4.validate(), Err(Invalid::Field("Jenis Tindakan")));

        // Room 27 Status Pulang & flexible DPJP staff name
        let mut r27 = sample_with_year(27, 2027);
        r27.save
            .as_mut()
            .unwrap()
            .fields
            .insert("Status Pulang".into(), "Pulang APS".into());
        r27.save
            .as_mut()
            .unwrap()
            .fields
            .insert("DPJP".into(), "dr. Contoh Spesialis".into());
        assert_eq!(r27.validate(), Ok(()));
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
        let opts = [json!("Elektif"), json!("Cyto")];
        assert!(
            valid_field("select", "Elektif", Some(&opts))
                && valid_field("select", "Cyto", Some(&opts))
        );
        assert!(!valid_field("select", "Unknown", Some(&opts)));
        let schema: Value = serde_json::from_str(LAYOUTS).unwrap();
        for room in 1..=38 {
            let layout = &schema[room.to_string()]["fields"];
            for k in required_fields(room) {
                assert!(
                    layout.as_array().unwrap().iter().any(|f| f[0] == k),
                    "room {room} missing required field {k}"
                );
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
        // Invalid room > 38 rejected
        input.room = 99;
        assert!(!input.valid());
    }
}
