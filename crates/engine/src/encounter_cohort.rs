//! Pure civil-calendar encounter and event kernels. No patient lookup,
//! authorization, timezone conversion, or public publication.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CivilDate {
    day: i64,
}
impl CivilDate {
    pub fn parse(s: &str) -> Option<Self> {
        if s.len() != 10
            || !s.bytes().enumerate().all(|(i, b)| {
                if i == 4 || i == 7 {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
        {
            return None;
        }
        let y = s[..4].parse::<i64>().ok()?;
        let m = s[5..7].parse::<i64>().ok()?;
        let d = s[8..].parse::<i64>().ok()?;
        if !(1..=9999).contains(&y) || !(1..=12).contains(&m) {
            return None;
        }
        let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        let lengths = [
            31,
            if leap { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        if !(1..=lengths[(m - 1) as usize]).contains(&d) {
            return None;
        }
        let previous = y - 1;
        let day = 365 * previous + previous / 4 - previous / 100
            + previous / 400
            + lengths[..(m - 1) as usize].iter().sum::<i64>()
            + d
            - 1;
        Some(Self { day })
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CivilTimestamp {
    date: CivilDate,
    microseconds: u64,
}
impl CivilTimestamp {
    /// PostgreSQL timestamp WITHOUT time zone, serialized in a canonical local
    /// ISO form with at most six fractional digits. Offsets are rejected.
    pub fn parse(s: &str) -> Option<Self> {
        if s.len() < 19 || s.len() > 26 {
            return None;
        }
        let b = s.as_bytes();
        if !matches!(b[10], b'T' | b' ') || b[13] != b':' || b[16] != b':' {
            return None;
        }
        if ![11, 12, 14, 15, 17, 18]
            .iter()
            .all(|i| b[*i].is_ascii_digit())
        {
            return None;
        }
        let date = CivilDate::parse(s.get(..10)?)?;
        let hours = s.get(11..13)?.parse::<u64>().ok()?;
        let minutes = s.get(14..16)?.parse::<u64>().ok()?;
        let seconds = s.get(17..19)?.parse::<u64>().ok()?;
        if hours > 23 || minutes > 59 || seconds > 59 {
            return None;
        }
        let fraction = if b.len() == 19 {
            0
        } else {
            if b[19] != b'.' || b.len() == 20 || !b[20..].iter().all(u8::is_ascii_digit) {
                return None;
            }
            s.get(20..)?.parse::<u64>().ok()? * 10_u64.pow((26 - b.len()) as u32)
        };
        Some(Self {
            date,
            microseconds: ((hours * 60 + minutes) * 60 + seconds) * 1_000_000 + fraction,
        })
    }
}

/// Source clinical_event_time_valid. All timestamps refer to the same trusted
/// local clock, not caller-supplied offset conversions.
pub fn clinical_event_time_valid(
    start: Option<CivilTimestamp>,
    end: Option<CivilTimestamp>,
    admit: Option<CivilDate>,
    discharge: Option<CivilDate>,
    now: Option<CivilTimestamp>,
) -> bool {
    let (Some(start), Some(admit), Some(discharge), Some(now)) = (start, admit, discharge, now)
    else {
        return false;
    };
    start.date >= admit
        && start.date <= discharge
        && start <= now
        && end.is_none_or(|e| e >= start && e.date >= admit && e.date <= discharge && e <= now)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EncounterInput {
    pub encounter_id: String,
    pub patient_id: String,
    pub admission_day: String,
    pub discharge_day: String,
    pub source_records: Option<u64>,
}
#[derive(Debug, Serialize)]
pub struct EncounterCohort {
    pub encounters: usize,
    pub source_records: u64,
    pub los_mean_days: Option<f64>,
    pub los_median_days: Option<f64>,
    pub same_day: usize,
    pub one_to_three: usize,
    pub four_to_seven: usize,
    pub eight_plus: usize,
    pub mature_30d: usize,
    pub overlap_or_same_day: usize,
    pub eligible_observed_30d: usize,
    pub repeat_observed_30d: usize,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CohortError {
    Invalid,
    Overflow,
}
struct Episode {
    admit: i64,
    discharge: i64,
    source: u64,
}

fn canonical_uuid(s: &str) -> Option<String> {
    if s.len() != 36
        || !s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
        || s == "00000000-0000-0000-0000-000000000000"
    {
        return None;
    }
    Some(s.to_ascii_lowercase())
}

/// Candidate for canonical_encounter_cohort. The authorized caller supplies an
/// already approved complete encounter set, including adjacent-year episodes.
/// Uses O(n log n) sorting and binary search instead of pairwise joins.
/// Repeated UUIDs are rejected; SQL baseline does not explicitly reject them.
pub fn canonical_encounter_cohort(
    rows: &[EncounterInput],
    year: i32,
    as_of: CivilDate,
) -> Result<EncounterCohort, CohortError> {
    if !(1..=9998).contains(&year) {
        return Err(CohortError::Invalid);
    }
    let first = CivilDate::parse(&format!("{year:04}-01-01"))
        .ok_or(CohortError::Invalid)?
        .day;
    let next = CivilDate::parse(&format!("{:04}-01-01", year + 1))
        .ok_or(CohortError::Invalid)?
        .day;
    let mut seen = HashSet::with_capacity(rows.len());
    let mut patients: HashMap<String, Vec<Episode>> = HashMap::new();
    for row in rows {
        let id = canonical_uuid(&row.encounter_id).ok_or(CohortError::Invalid)?;
        let patient = canonical_uuid(&row.patient_id).ok_or(CohortError::Invalid)?;
        let admit = CivilDate::parse(&row.admission_day)
            .ok_or(CohortError::Invalid)?
            .day;
        let discharge = CivilDate::parse(&row.discharge_day)
            .ok_or(CohortError::Invalid)?
            .day;
        if !seen.insert(id) {
            return Err(CohortError::Invalid);
        }
        if admit > discharge || discharge > as_of.day {
            continue;
        }
        patients.entry(patient).or_default().push(Episode {
            admit,
            discharge,
            source: row.source_records.unwrap_or(0),
        });
    }
    let mut out = EncounterCohort {
        encounters: 0,
        source_records: 0,
        los_mean_days: None,
        los_median_days: None,
        same_day: 0,
        one_to_three: 0,
        four_to_seven: 0,
        eight_plus: 0,
        mature_30d: 0,
        overlap_or_same_day: 0,
        eligible_observed_30d: 0,
        repeat_observed_30d: 0,
    };
    let mut los = Vec::new();
    for episodes in patients.values_mut() {
        episodes.sort_unstable_by_key(|e| (e.admit, e.discharge));
        let mut previous_max = i64::MIN;
        for (i, e) in episodes.iter().enumerate() {
            let overlap = previous_max >= e.admit
                || episodes.get(i + 1).is_some_and(|n| n.admit <= e.discharge);
            previous_max = previous_max.max(e.discharge);
            if !(first..next).contains(&e.discharge) {
                continue;
            }
            let duration = e.discharge - e.admit;
            los.push(duration);
            out.source_records = out
                .source_records
                .checked_add(e.source)
                .ok_or(CohortError::Overflow)?;
            match duration {
                0 => out.same_day += 1,
                1..=3 => out.one_to_three += 1,
                4..=7 => out.four_to_seven += 1,
                _ => out.eight_plus += 1,
            }
            let mature = e.discharge <= as_of.day - 30;
            if mature {
                out.mature_30d += 1;
            }
            if overlap {
                out.overlap_or_same_day += 1;
            }
            if mature && !overlap {
                out.eligible_observed_30d += 1;
                // With no overlap, the next admission is strictly after discharge.
                if episodes
                    .get(i + 1)
                    .is_some_and(|n| n.admit <= e.discharge + 30)
                {
                    out.repeat_observed_30d += 1;
                }
            }
        }
    }
    out.encounters = los.len();
    if !los.is_empty() {
        let n = los.len() as u128;
        let total = los.iter().map(|d| *d as u128).sum::<u128>();
        let hundredths = (total * 100 + n / 2) / n;
        out.los_mean_days = Some(hundredths as f64 / 100.0);
        let mid = los.len() / 2;
        let even = los.len() % 2 == 0;
        let (lower, middle, _) = los.select_nth_unstable(mid);
        out.los_median_days = Some(if even {
            (lower.iter().copied().max().ok_or(CohortError::Invalid)? + *middle) as f64 / 2.0
        } else {
            *middle as f64
        });
    }
    Ok(out)
}
