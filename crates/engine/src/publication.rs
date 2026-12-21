//! Pure public publication projection from the pinned AUREKA source.
//! This does not authorize publication, query records or expose a public route.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const NATIONAL: [(&str, &str); 13] = [
    ("KKT", "Kepatuhan Kebersihan Tangan"),
    ("KPAPD", "Kepatuhan Penggunaan Alat Pelindung Diri"),
    ("KIP", "Kepatuhan Identifikasi Pasien"),
    ("WTSC", "Waktu Tanggap Seksio Sesarea Emergensi"),
    ("WTRJ", "Waktu Tunggu Rawat Jalan"),
    ("POE", "Penundaan Operasi Elektif"),
    ("KWVD", "Kepatuhan Waktu Visite Dokter"),
    ("PHKL", "Pelaporan Hasil Kritis Laboratorium"),
    ("KF", "Kepatuhan Penggunaan Formularium Nasional"),
    ("KCP", "Kepatuhan terhadap Clinical Pathway"),
    ("KPRPJ", "Kepatuhan Upaya Pencegahan Risiko Pasien Jatuh"),
    ("KWTK", "Kecepatan Waktu Tanggap terhadap Komplain"),
    ("IKP", "Kepuasan Pasien"),
];

/// Editorial partition from lib/aureka/public-indicator-clusters.ts.
pub const NATIONAL_GROUPS: [(&str, &[&str]); 4] = [
    ("Pencegahan Infeksi", &["KKT", "KPAPD"]),
    ("Ketepatan Waktu", &["WTSC", "WTRJ", "POE", "KWVD", "PHKL"]),
    ("Kepatuhan Klinis", &["KF", "KCP"]),
    ("Keselamatan dan Kepuasan", &["KIP", "KPRPJ", "KWTK", "IKP"]),
];

pub fn national_catalog(query: &str, group: Option<usize>) -> Vec<(&'static str, &'static str)> {
    let query = query.to_lowercase();
    NATIONAL
        .into_iter()
        .filter(|(code, title)| {
            let text = format!("{code} {title}").to_lowercase();
            group.is_none_or(|i| {
                NATIONAL_GROUPS
                    .get(i)
                    .is_some_and(|(_, codes)| codes.contains(code))
            }) && query.split_whitespace().all(|term| text.contains(term))
        })
        .collect()
}

fn normalized(value: &str) -> String {
    let mut result = String::new();
    let mut separator = false;
    for c in value.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            if separator && !result.is_empty() {
                result.push(' ');
            }
            result.push(c);
            separator = false;
        } else {
            separator = true;
        }
    }
    result
}

pub fn national_code(title: &str) -> Option<&'static str> {
    let key = normalized(title);
    NATIONAL
        .iter()
        .find(|(_, name)| normalized(name) == key)
        .map(|(code, _)| *code)
        .or(match key.as_str() {
            "kecepatan respon terhadap komplain" => Some("KWTK"),
            "kepatuhan jam visite dokter spesialis" => Some("KWVD"),
            "kepatuhan upaya pencegahan risiko cedera akibat pasien jatuh" => Some("KPRPJ"),
            "indeks kepuasan pasien" => Some("IKP"),
            "waktu tanggap operasi sectio caesarea emergency" => Some("WTSC"),
            "waktu lapor hasil tes kritis laboratorium" => Some("PHKL"),
            _ => None,
        })
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PublicCount {
    pub label: String,
    pub count: f64,
}

/// Suppress the entire partition if any positive cell is below five, labels
/// repeat, counts are invalid, or all cells are zero. Never suppress only one
/// small cell and reveal it through totals of the remaining cells.
pub fn safe_partition(rows: &[PublicCount]) -> Vec<PublicCount> {
    let mut labels = BTreeSet::new();
    if rows.iter().any(|r| {
        !labels.insert(&r.label)
            || !(0.0..=9_007_199_254_740_991.0).contains(&r.count)
            || r.count.fract() != 0.0
            || (r.count > 0.0 && r.count < 5.0)
    }) || !rows.iter().any(|r| r.count > 0.0)
    {
        return Vec::new();
    }
    rows.to_vec()
}

#[derive(Debug, Deserialize)]
pub struct Profile {
    pub title: String,
    pub code: String,
    pub indicator_type: String,
    pub target_value: Value,
    pub target_operator: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Monthly {
    pub month: i32,
    pub validated_records: u64,
    pub mean: Option<f64>,
    pub rate: Option<f64>,
    pub numerator: Option<f64>,
    pub denominator: Option<f64>,
    pub observations: u64,
}

#[derive(Debug, Deserialize)]
pub struct IndicatorResult {
    pub profile: Profile,
    pub monthly: Vec<Monthly>,
    pub continuous: bool,
    pub unit: String,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct PublishedIndicator {
    pub code: &'static str,
    pub title: &'static str,
    pub actual: f64,
    pub target: f64,
    pub operator: String,
    pub unit: String,
    pub period: String,
    pub numerator: Option<f64>,
    pub denominator: Option<f64>,
    pub source: String,
    pub status: &'static str,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Publication {
    pub indicators: Vec<PublishedIndicator>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PublicationError {
    Month,
    Mapping,
    Duplicate,
    Incomplete,
    NoPublishableResult,
}

impl PublicationError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::Month => "Bulan tidak valid.",
            Self::Mapping => "Pemetaan profil INM belum lengkap. Tinjau master indikator.",
            Self::Duplicate => {
                "Profil INM ganda. Rekonsiliasi definisi dan unit sebelum publikasi."
            }
            Self::Incomplete => {
                "Cakupan 13 profil INM belum lengkap atau akses sumber tidak memadai."
            }
            Self::NoPublishableResult => {
                "Belum ada hasil INM tervalidasi yang memenuhi syarat publikasi pada periode ini."
            }
        }
    }
}

fn is_inm(value: &str) -> bool {
    value
        .get(..3)
        .is_some_and(|p| p.eq_ignore_ascii_case("inm"))
        && value
            .as_bytes()
            .get(3)
            .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_')
}

// Support governed numeric targets, including the source's numeric string forms.
// Reject empty and nonfinite values; never turn missing targets into zero.
fn target_value(value: &Value) -> Option<f64> {
    let result = match value {
        Value::Number(n) => n.as_f64()?,
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Value::String(s) => {
            let s = s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
            if s.is_empty() {
                return None;
            }
            let radix = match s.get(..2) {
                Some("0x" | "0X") => Some(16),
                Some("0o" | "0O") => Some(8),
                Some("0b" | "0B") => Some(2),
                _ => None,
            };
            if let Some(radix) = radix {
                let digits = &s[2..];
                if digits.is_empty() {
                    return None;
                }
                digits.chars().try_fold(0.0, |sum, c| {
                    c.to_digit(radix)
                        .map(|n| sum * f64::from(radix) + f64::from(n))
                })?
            } else {
                s.parse::<f64>().ok()?
            }
        }
        _ => return None,
    };
    result.is_finite().then_some(result)
}

pub fn build_public_inm(
    results: &[IndicatorResult],
    year: i32,
    month: i32,
) -> Result<Publication, PublicationError> {
    use PublicationError::*;
    if !(1..=12).contains(&month) {
        return Err(Month);
    }
    let period = format!("{year}-{month:02}");
    let mut mapped = BTreeMap::new();
    for result in results.iter().filter(|r| is_inm(&r.profile.indicator_type)) {
        let code = national_code(&result.profile.title).ok_or(Mapping)?;
        if mapped.insert(code, result).is_some() {
            return Err(Duplicate);
        }
    }
    if mapped.len() != NATIONAL.len() {
        return Err(Incomplete);
    }

    let mut indicators = Vec::new();
    for (code, title) in NATIONAL {
        let result = mapped[code];
        let Some(m) = result.monthly.iter().find(|m| m.month == month) else {
            continue;
        };
        if m.validated_records < 1 {
            continue;
        }
        let actual = if result.continuous { m.mean } else { m.rate };
        let Some(actual) = actual.filter(|n| n.is_finite()) else {
            continue;
        };
        let Some(target) = target_value(&result.profile.target_value) else {
            continue;
        };
        let met = match result.profile.target_operator.as_str() {
            ">=" => actual >= target,
            ">" => actual > target,
            "<=" => actual <= target,
            "<" => actual < target,
            "=" => actual == target,
            _ => continue,
        };
        if result.continuous {
            if m.observations < 5 {
                continue;
            }
        } else if !m.numerator.is_some_and(f64::is_finite)
            || !m.denominator.is_some_and(|n| n.is_finite() && n >= 5.0)
        {
            continue;
        }
        indicators.push(PublishedIndicator {
            code,
            title,
            actual,
            target,
            operator: result.profile.target_operator.clone(),
            unit: if result.continuous {
                result.unit.clone()
            } else {
                "%".to_owned()
            },
            period: period.clone(),
            numerator: if result.continuous { None } else { m.numerator },
            denominator: if result.continuous {
                None
            } else {
                m.denominator
            },
            source: format!(
                "Indikator Mutu tervalidasi · profil {} · {period}",
                result.profile.code
            ),
            status: if met {
                "Memenuhi target"
            } else {
                "Belum memenuhi target"
            },
        });
    }
    if indicators.is_empty() {
        return Err(NoPublishableResult);
    }
    Ok(Publication { indicators })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_cells_suppress_entire_partition() {
        let rows = [
            PublicCount {
                label: "A".into(),
                count: 4.0,
            },
            PublicCount {
                label: "B".into(),
                count: 100.0,
            },
        ];
        assert!(safe_partition(&rows).is_empty());
        assert_eq!(safe_partition(&rows[1..]), rows[1..]);
    }

    #[test]
    fn incomplete_catalog_cannot_publish() {
        assert_eq!(
            build_public_inm(&[], 2026, 1),
            Err(PublicationError::Incomplete)
        );
        assert_eq!(build_public_inm(&[], 2026, 0), Err(PublicationError::Month));
    }
}
