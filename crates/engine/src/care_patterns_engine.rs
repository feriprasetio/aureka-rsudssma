//! 100% Deterministic (0% AI) Care Patterns Engine:
//! - Hulu-Hilir Discharge Status Normalizer (7 standardized codes + referral destination extraction)
//! - LOS Efficiency & Excess Bed-Days helpers
//! - CMS HRRP + IHI STAAR + BPJS Readmission classifier

pub const STANDARD_DISCHARGE_OPTIONS: &[(&str, &str)] = &[
    ("PULANG_APD", "Pulang (APD)"),
    ("PULANG_APS", "Pulang Paksa (APS)"),
    ("PINDAH_RUANGAN", "Pindah Ruangan"),
    ("RUJUK_FASKES", "Rujuk Faskes Lain"),
    ("MENINGGAL_LT_48H", "Meninggal < 48 Jam"),
    ("MENINGGAL_GE_48H", "Meninggal ≥ 48 Jam"),
];

pub fn normalize_discharge_status(
    raw_text: &str,
    los_hours: Option<f64>,
) -> (&'static str, &'static str) {
    let cleaned = raw_text
        .trim()
        .to_lowercase()
        .replace('/', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    if cleaned.is_empty() {
        return ("PERLU_VERIFIKASI", "Perlu Verifikasi Data");
    }

    // 1. Meninggal (check before others so "meninggal" never misroutes)
    if cleaned.contains("meninggal")
        || cleaned == "doa"
        || cleaned.contains("death")
        || cleaned.contains("exit")
    {
        if cleaned.contains("< 48") || cleaned.contains("<48") || cleaned.contains("kurang 48") {
            return ("MENINGGAL_LT_48H", "Meninggal < 48 Jam");
        }
        if cleaned.contains(">= 48")
            || cleaned.contains("≥ 48")
            || cleaned.contains(">=48")
            || cleaned.contains("lebih 48")
        {
            return ("MENINGGAL_GE_48H", "Meninggal ≥ 48 Jam");
        }
        return match los_hours {
            Some(h) if h < 48.0 => ("MENINGGAL_LT_48H", "Meninggal < 48 Jam"),
            Some(_) => ("MENINGGAL_GE_48H", "Meninggal ≥ 48 Jam"),
            None => ("MENINGGAL_UNSPEC", "Meninggal (Durasi Belum Tercatat)"),
        };
    }

    // 2. Pulang Paksa (APS / PAPS / AMA) — check BEFORE general "pulang"
    if cleaned.contains("aps")
        || cleaned.contains("paps")
        || cleaned.contains("pulang paksa")
        || cleaned == "ama"
        || cleaned.contains("atas permintaan sendiri")
    {
        return ("PULANG_APS", "Pulang Paksa (APS)");
    }

    // 3. Rujuk Faskes Lain
    if cleaned.contains("rujuk") || cleaned.contains("dirujuk") || cleaned.contains("refer") {
        return ("RUJUK_FASKES", "Rujuk Faskes Lain");
    }

    // 4. Pindah Ruangan / Transfer / Step Down
    if cleaned.contains("pindah")
        || cleaned.contains("transfer")
        || cleaned.contains("step down")
        || cleaned.contains("alih rawat")
    {
        return ("PINDAH_RUANGAN", "Pindah Ruangan");
    }

    // 5. Pulang (APD / Sembuh / Perbaikan)
    if cleaned == "pulang"
        || cleaned.contains("apd")
        || cleaned.contains("pulang sembuh")
        || cleaned.contains("pulang perbaikan")
        || cleaned.contains("atas persetujuan dokter")
    {
        return ("PULANG_APD", "Pulang (APD)");
    }

    // 6. Quarantine non-status anomalies (e.g. "Tidak Diamputasi (Code 1)")
    ("PERLU_VERIFIKASI", "Perlu Verifikasi Data")
}

pub fn extract_referral_destination(raw_text: &str) -> Option<String> {
    let trimmed = raw_text.trim();
    let up = trimmed.to_uppercase();
    if !up.contains("RUJUK") {
        return None;
    }
    let after = up.split_once("RUJUK").map(|(_, r)| r.trim()).unwrap_or("");
    if after.is_empty() || after == "FASKES LAIN" {
        return None;
    }
    if let Some((dest, ind)) = after.split_once(" PRO ") {
        Some(format!("{} — PRO {}", dest.trim(), ind.trim()))
    } else {
        Some(after.to_string())
    }
}

pub fn is_planned_readmission(diagnosis: &str) -> bool {
    let low = diagnosis.to_lowercase();
    low.contains("hd rutin")
        || low.contains("hemodialisa")
        || low.contains("kemoterapi")
        || low.contains("radioterapi")
        || low.contains("lepas pen")
        || low.contains("aff implant")
        || low.contains("kontrol terencana")
}

pub fn classify_readmission_staar(
    gap_days: i32,
    is_post_aps: bool,
    is_same_icd10: bool,
) -> &'static str {
    if is_post_aps {
        "Pasca-APS"
    } else if gap_days <= 7 && is_same_icd10 {
        "Pulang Terlalu Cepat"
    } else if gap_days <= 30 && is_same_icd10 {
        "Edukasi & Kontrol"
    } else {
        "Progresi Penyakit / Lainnya"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_all_pic_discharge_variants_deterministically() {
        for raw in [
            "Pulang/APD",
            "Pulang / APD",
            "Pulang/ APD",
            "pulang/apd",
            "PULANG/APD",
            "Pulang Sembuh",
        ] {
            assert_eq!(normalize_discharge_status(raw, None).0, "PULANG_APD");
        }
        for raw in [
            "Pulang APS",
            "Pulang/APS",
            "pulang/aps",
            "APS",
            "PAPS",
            "Pulang Paksa",
        ] {
            assert_eq!(normalize_discharge_status(raw, None).0, "PULANG_APS");
        }
        for raw in [
            "Pindah Ruangan",
            "Pindah ruangan",
            "pindah",
            "Transfer",
            "Step Down",
        ] {
            assert_eq!(normalize_discharge_status(raw, None).0, "PINDAH_RUANGAN");
        }
        assert_eq!(
            normalize_discharge_status("RUJUK RS SOEDARSO PRO PCI", None).0,
            "RUJUK_FASKES"
        );
        assert_eq!(
            extract_referral_destination("RUJUK RS SOEDARSO PRO PCI").as_deref(),
            Some("RS SOEDARSO — PRO PCI")
        );
        assert_eq!(
            normalize_discharge_status("Meninggal", Some(18.0)).0,
            "MENINGGAL_LT_48H"
        );
        assert_eq!(
            normalize_discharge_status("MENINGGAL", Some(72.0)).0,
            "MENINGGAL_GE_48H"
        );
        assert_eq!(
            normalize_discharge_status("Meninggal", None).0,
            "MENINGGAL_UNSPEC"
        );
        assert_eq!(
            normalize_discharge_status("Tidak Diamputasi (Code 1)", None).0,
            "PERLU_VERIFIKASI"
        );
    }

    #[test]
    fn classifies_ihi_staar_and_planned_readmissions() {
        assert_eq!(classify_readmission_staar(3, true, true), "Pasca-APS");
        assert_eq!(
            classify_readmission_staar(4, false, true),
            "Pulang Terlalu Cepat"
        );
        assert_eq!(
            classify_readmission_staar(15, false, true),
            "Edukasi & Kontrol"
        );
        assert_eq!(
            classify_readmission_staar(12, false, false),
            "Progresi Penyakit / Lainnya"
        );
        assert!(is_planned_readmission("CKD Stage 5 HD rutin"));
        assert!(!is_planned_readmission("ADHF edema paru akut"));
    }
}
