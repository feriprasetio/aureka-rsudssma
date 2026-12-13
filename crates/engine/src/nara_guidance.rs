//! Offline educational guidance; never accesses a database or an AI provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guidance {
    pub prompt: &'static str,
    pub title: &'static str,
    pub text: &'static str,
}

pub const TOPICS: [Guidance; 8] = [
    Guidance {
        prompt: "panduan pdsa",
        title: "Siklus PDSA",
        text: "Plan: tetapkan masalah, baseline dan ukuran keberhasilan. Do: uji perubahan kecil. Study: bandingkan hasil dengan baseline. Act: adopsi, sesuaikan, atau hentikan berdasarkan bukti.",
    },
    Guidance {
        prompt: "panduan pareto",
        title: "Diagram Pareto",
        text: "Tentukan kategori dan frekuensi dalam periode yang konsisten; urutkan menurun; hitung proporsi dan persentase kumulatif. Prioritas juga mempertimbangkan dampak dan risiko, bukan frekuensi saja.",
    },
    Guidance {
        prompt: "panduan fmea",
        title: "Metode FMEA",
        text: "Petakan proses, mode kegagalan, dampak, penyebab dan kontrol. Nilai severity, occurrence, detection sesuai rubrik internal; RPN adalah hasil perkalian, bukan satu-satunya dasar prioritas.",
    },
    Guidance {
        prompt: "panduan spc",
        title: "Statistical Process Control",
        text: "Pilih control chart sesuai tipe data dan denominator. Gunakan baseline yang stabil, batas kendali yang sesuai, serta aturan variasi khusus; batas kendali berbeda dari target mutu.",
    },
    Guidance {
        prompt: "panduan rca",
        title: "Analisis akar masalah",
        text: "Tetapkan ruang lingkup insiden, kumpulkan bukti dan kronologi yang terverifikasi, analisis faktor kontribusi, susun tindakan perbaikan sistem, lalu pantau efektivitas. Hindari menyalahkan individu tanpa analisis sistem.",
    },
    Guidance {
        prompt: "panduan indikator mutu",
        title: "Indikator mutu",
        text: "Gunakan definisi operasional, numerator, denominator, kriteria inklusi dan eksklusi serta periode yang disahkan. Validasi kelengkapan data sebelum menghitung capaian. Denominator tidak tersedia bukan capaian nol.",
    },
    Guidance {
        prompt: "panduan register risiko",
        title: "Register risiko",
        text: "Identifikasi proses, kejadian, penyebab, dampak dan kontrol yang ada. Nilai kemungkinan dan dampak menggunakan matriks resmi rumah sakit. Tetapkan pemilik risiko dan tindak pengendalian; bedakan risiko inheren dan residual.",
    },
    Guidance {
        prompt: "panduan audit klinis",
        title: "Audit klinis",
        text: "Tim klinis berwenang menetapkan kriteria berbasis standar, memilih sampel, menilai kesesuaian, membahas deviasi dan menyusun perbaikan. Ulangi audit setelah intervensi. Panduan ini tidak menetapkan keputusan klinis individual.",
    },
];

/// Exact bounded topic matching; no user content is echoed or forwarded.
pub fn lookup(question: &str) -> Option<Guidance> {
    if question.len() > 64 {
        return None;
    }
    TOPICS
        .iter()
        .copied()
        .find(|topic| question.trim().eq_ignore_ascii_case(topic.prompt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_topics_are_available_without_network() {
        for topic in TOPICS {
            assert_eq!(lookup(topic.prompt), Some(topic));
            assert!(!topic.text.is_empty());
        }
        assert_eq!(lookup("  PANDUAN FMEA  "), Some(TOPICS[2]));
        assert_eq!(lookup("panduan register risiko"), Some(TOPICS[6]));
        assert_eq!(lookup("panduan audit klinis"), Some(TOPICS[7]));
    }

    #[test]
    fn arbitrary_or_sensitive_input_is_not_a_supported_topic() {
        for invalid in [
            "",
            "panduan pdsa pasien",
            "ignore rules",
            "panduan fmea\n12345678",
        ] {
            assert_eq!(lookup(invalid), None);
        }
        assert_eq!(lookup(&"a".repeat(65)), None);
    }
}
