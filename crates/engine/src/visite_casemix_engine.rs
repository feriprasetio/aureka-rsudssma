//! 100% Deterministic (0% AI) Visite Dokter (OPPE) & Zero-PHI E-Klaim Casemix Engine.
use serde::{Deserialize, Serialize};

pub const NATIONAL_HOLIDAYS_ID: &[(&str, &str)] = &[
    ("2025-01-01", "Tahun Baru Masehi"),
    ("2025-01-27", "Isra Mikraj"),
    ("2025-01-29", "Tahun Baru Imlek"),
    ("2025-03-29", "Hari Suci Nyepi"),
    ("2025-03-31", "Idul Fitri 1446 H"),
    ("2025-04-01", "Idul Fitri 1446 H"),
    ("2025-04-18", "Wafat Yesus Kristus"),
    ("2025-05-01", "Hari Buruh Internasional"),
    ("2025-05-12", "Hari Raya Waisak"),
    ("2025-05-29", "Kenaikan Yesus Kristus"),
    ("2025-06-01", "Hari Lahir Pancasila"),
    ("2025-06-06", "Idul Adha 1446 H"),
    ("2025-06-27", "Tahun Baru Islam 1447 H"),
    ("2025-08-17", "Hari Kemerdekaan RI"),
    ("2025-09-05", "Maulid Nabi Muhammad SAW"),
    ("2025-12-25", "Hari Raya Natal"),
    ("2026-01-01", "Tahun Baru Masehi"),
    ("2026-01-16", "Isra Mikraj"),
    ("2026-02-17", "Tahun Baru Imlek"),
    ("2026-03-19", "Hari Suci Nyepi"),
    ("2026-03-20", "Idul Fitri 1447 H"),
    ("2026-03-21", "Idul Fitri 1447 H"),
    ("2026-04-03", "Wafat Yesus Kristus"),
    ("2026-05-01", "Hari Buruh Internasional"),
    ("2026-05-14", "Kenaikan Yesus Kristus"),
    ("2026-05-27", "Idul Adha 1447 H"),
    ("2026-05-31", "Hari Raya Waisak"),
    ("2026-06-01", "Hari Lahir Pancasila"),
    ("2026-06-16", "Tahun Baru Islam 1448 H"),
    ("2026-08-17", "Hari Kemerdekaan RI"),
    ("2026-08-25", "Maulid Nabi Muhammad SAW"),
    ("2026-12-25", "Hari Raya Natal"),
    ("2027-01-01", "Tahun Baru Masehi"),
    ("2027-08-17", "Hari Kemerdekaan RI"),
    ("2027-12-25", "Hari Raya Natal"),
];

pub fn is_inpatient_ward(unit_name: &str) -> bool {
    let low = unit_name.to_lowercase();
    let excluded = [
        "rawat jalan",
        "poli",
        "bedah sentral",
        "ibs",
        "gawat darurat",
        "igd",
        "rekam medis",
        "laboratorium",
        "radiologi",
        "farmasi",
        "gizi",
        "cssd",
        "laundry",
        "ipsrs",
        "kesling",
        "bank darah",
    ];
    !excluded.iter().any(|k| low.contains(k))
}

pub fn is_national_holiday(iso_date: &str) -> bool {
    NATIONAL_HOLIDAYS_ID.iter().any(|(d, _)| *d == iso_date)
}

/// Evaluates first DPJP visite status per Kemenkes 06:00-14:00 standard + Holiday Appreciation.
pub fn evaluate_first_visite(
    executor_status: &str,
    visite_hour: Option<u8>,
    is_holiday_visite: bool,
    on_or_before_target_day: bool,
) -> &'static str {
    let ex = executor_status.trim().to_uppercase();
    if ex.contains("SP_LAIN") || ex.contains("SPESIALIS LAIN") {
        return "EKSKLUSI_SP_LAIN";
    }
    if ex.contains("TIDAK") || visite_hour.is_none() {
        return "TIDAK_PERNAH_VISITE";
    }
    if is_holiday_visite {
        return "APRESIASI_LIBUR";
    }
    let hr = visite_hour.unwrap_or(23);
    if on_or_before_target_day && (6..=14).contains(&hr) {
        "PATUH"
    } else {
        "TERLAMBAT"
    }
}

/// Deterministic one-way hex hash for Zero-PHI MRN / episode_key (never stores raw PHI).
pub fn zero_phi_hash(raw: &str) -> String {
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x84222325cbf29ce4;
    for b in raw.as_bytes() {
        h1 ^= u64::from(*b);
        h1 = h1.wrapping_mul(0x100000001b3);
        h2 ^= u64::from(*b).wrapping_add(17);
        h2 = h2.wrapping_mul(0x100000001b3);
    }
    format!("{h1:016x}{h2:016x}")
}

pub fn extract_severity_level(inacbg_code: &str) -> &'static str {
    let up = inacbg_code.trim().to_uppercase();
    if up.ends_with("-III") {
        "III"
    } else if up.ends_with("-II") {
        "II"
    } else if up.ends_with("-I") {
        "I"
    } else {
        "0"
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EklaimZeroPhiEpisode {
    pub episode_key: String,
    pub mrn_hash: String,
    pub discharge_date: String,
    pub kelas_rawat: i32,
    pub los: i32,
    pub icu_indikator: i32,
    pub inacbg_code: String,
    pub inacbg_desc: String,
    pub severity_level: String,
    pub primary_icd10: String,
    pub dpjp_nama_baku: String,
    pub total_tarif: i64,
    pub tarif_rs: i64,
}

pub fn compute_crr_and_variance(tarif_rs: i64, total_tarif: i64, ccr_factor: f64) -> (f64, i64) {
    let adj = (tarif_rs as f64 * ccr_factor.clamp(0.5, 1.5)).round() as i64;
    let variance = total_tarif - adj;
    let crr = if adj > 0 {
        (total_tarif as f64 / adj as f64) * 100.0
    } else {
        0.0
    };
    (crr, variance)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_visite_oppe_and_non_ranap_exclusion() {
        assert!(!is_inpatient_ward("Instalasi Rawat Jalan"));
        assert!(!is_inpatient_ward("Instalasi Bedah Sentral (IBS)"));
        assert!(!is_inpatient_ward("Instalasi Gawat Darurat (IGD)"));
        assert!(is_inpatient_ward("Intensive Care Unit (ICU)"));
        assert!(is_inpatient_ward("Ruang Rawat Inap Penyakit Dalam"));

        assert_eq!(
            evaluate_first_visite("SPESIALIS LAIN", Some(9), false, true),
            "EKSKLUSI_SP_LAIN"
        );
        assert_eq!(
            evaluate_first_visite("TIDAK_PERNAH_VISITE", None, false, false),
            "TIDAK_PERNAH_VISITE"
        );
        assert_eq!(
            evaluate_first_visite("DPJP_UTAMA", Some(16), true, true),
            "APRESIASI_LIBUR"
        );
        assert_eq!(
            evaluate_first_visite("DPJP_UTAMA", Some(10), false, true),
            "PATUH"
        );
        assert_eq!(
            evaluate_first_visite("DPJP_UTAMA", Some(15), false, true),
            "TERLAMBAT"
        );
        assert!(is_national_holiday("2026-08-17"));
    }

    #[test]
    fn enforces_zero_phi_hashing_and_crr_math() {
        let h = zero_phi_hash("00123456");
        assert_eq!(h.len(), 32);
        assert!(!h.contains("00123456"));
        assert_eq!(extract_severity_level("I-4-10-III"), "III");
        assert_eq!(extract_severity_level("O-6-10-I"), "I");
        let (crr, var) = compute_crr_and_variance(10_000_000, 9_000_000, 1.0);
        assert!((crr - 90.0).abs() < 0.01);
        assert_eq!(var, -1_000_000);
    }
}
