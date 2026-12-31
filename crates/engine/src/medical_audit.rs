#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

pub const EXCLUDED_NON_AUDIT_CODES: [&str; 5] = ["6.5", "7.1", "25.13", "28.1", "37.9"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportingWindow {
    KemenkesJanNov,
    InternalJanDes,
}

impl ReportingWindow {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::KemenkesJanNov => "kemenkes_jan_nov",
            Self::InternalJanDes => "internal_jan_des",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        if s == "internal_jan_des" {
            Self::InternalJanDes
        } else {
            Self::KemenkesJanNov
        }
    }

    pub fn cutoff_bounds(self, year: i32) -> (String, String) {
        let start = format!("{year:04}-01-01");
        let end = match self {
            Self::KemenkesJanNov => format!("{year:04}-11-30"),
            Self::InternalJanDes => format!("{year:04}-12-31"),
        };
        (start, end)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::KemenkesJanNov => "Pelaporan Kemenkes (1 Jan – 30 Nov)",
            Self::InternalJanDes => "Laporan Tahunan RS (1 Jan – 31 Des)",
        }
    }

    pub fn is_date_in_window(self, year: i32, iso_date: &str) -> bool {
        let trimmed = iso_date.trim();
        if trimmed.len() < 10 {
            return false;
        }
        let date_part = &trimmed[..10];
        let (start, end) = self.cutoff_bounds(year);
        date_part >= start.as_str() && date_part <= end.as_str()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OfficialTopicDef {
    pub topic_id: &'static str,
    pub topic_name: &'static str,
    pub sheet_name: &'static str,
    pub unit_hint: &'static str,
    pub criteria_codes: &'static [&'static str],
}

pub const OFFICIAL_TOPICS: [OfficialTopicDef; 9] = [
    OfficialTopicDef {
        topic_id: "audit-stemi",
        topic_name: "Audit Medis STEMI",
        sheet_name: "STEMI",
        unit_hint: "ICVCU / Kardiologi",
        criteria_codes: &["26.1", "26.2", "26.3", "26.8", "26.14", "26.15"],
    },
    OfficialTopicDef {
        topic_id: "audit-stroke",
        topic_name: "Audit Medis Stroke Iskemik",
        sheet_name: "Stroke Iskemik",
        unit_hint: "Stroke Unit / Neurologi",
        criteria_codes: &["26.9", "26.10", "26.11", "26.12", "26.13"],
    },
    OfficialTopicDef {
        topic_id: "audit-sc",
        topic_name: "Audit Medis Sectio Caesarea Elektif",
        sheet_name: "SC Elektif",
        unit_hint: "Kebidanan & Kandungan",
        criteria_codes: &["19.1", "19.2", "19.3", "19.4", "19.5", "19.10"],
    },
    OfficialTopicDef {
        topic_id: "audit-asfiksia",
        topic_name: "Audit Medis Asfiksia Neonatorum",
        sheet_name: "Asfiksia Neonatorum",
        unit_hint: "Perinatologi / NICU",
        criteria_codes: &["20.1", "20.2", "20.3", "20.4", "20.5", "20.10"],
    },
    OfficialTopicDef {
        topic_id: "audit-tb",
        topic_name: "Audit Medis Tuberkulosis",
        sheet_name: "Tuberkulosis",
        unit_hint: "Paru / Rawat Inap",
        criteria_codes: &["24.1", "24.2", "24.3", "24.4"],
    },
    OfficialTopicDef {
        topic_id: "audit-sirosis",
        topic_name: "Audit Medis Sirosis",
        sheet_name: "Sirosis",
        unit_hint: "Penyakit Dalam",
        criteria_codes: &["25.1", "25.2", "25.3", "25.4", "25.8", "25.16"],
    },
    OfficialTopicDef {
        topic_id: "audit-pgta",
        topic_name: "Audit Medis Penyakit Ginjal Tahap Akhir / PGTA",
        sheet_name: "PGTA",
        unit_hint: "Penyakit Dalam / Hemodialisa",
        criteria_codes: &["25.5", "25.6", "25.7", "25.14", "25.15", "25.17"],
    },
    OfficialTopicDef {
        topic_id: "audit-dm",
        topic_name: "Audit Medis Diabetes Mellitus",
        sheet_name: "Diabetes Mellitus",
        unit_hint: "Penyakit Dalam / Endokrin",
        criteria_codes: &["27.2", "27.3", "27.4", "27.5", "27.11"],
    },
    OfficialTopicDef {
        topic_id: "audit-mammae",
        topic_name: "Audit Medis Carcinoma Mammae",
        sheet_name: "Ca Mammae",
        unit_hint: "Bedah Onkologi",
        criteria_codes: &["34.1", "34.2", "34.3", "34.4", "34.5", "34.6"],
    },
];

pub fn is_official_medical_audit_indicator(code: &str, indicator_type: &str) -> bool {
    let trimmed_code = code.trim();
    if EXCLUDED_NON_AUDIT_CODES.contains(&trimmed_code) {
        return false;
    }
    let lower_type = indicator_type.trim().to_ascii_lowercase();
    if !lower_type.starts_with("imp-unit audit medis") {
        return false;
    }
    topic_for_code(trimmed_code).is_some()
}

pub fn topic_for_code(code: &str) -> Option<&'static OfficialTopicDef> {
    let trimmed = code.trim();
    OFFICIAL_TOPICS
        .iter()
        .find(|t| t.criteria_codes.contains(&trimmed))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReasonCount {
    pub reason: String,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CriterionInput {
    pub indicator_id: String,
    pub code: String,
    pub title: String,
    pub indicator_type: String,
    pub unit_name: String,
    pub code1: u64,
    pub code2: u64,
    pub code3: u64,
    pub uncoded: u64,
    pub pending: u64,
    pub last_data_date: Option<String>,
    #[serde(default)]
    pub code2_reasons: Vec<ReasonCount>,
    #[serde(default)]
    pub code3_reasons: Vec<ReasonCount>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CriterionAggregate {
    pub indicator_id: String,
    pub code: String,
    pub title: String,
    pub unit_name: String,
    pub sample_count: u64,
    pub code1: u64,
    pub code2: u64,
    pub code3: u64,
    pub uncoded: u64,
    pub pending: u64,
    pub tanpa_code: u64,
    pub kesesuaian_pct: f64,
    pub ketidaksesuaian_pct: f64,
    pub last_data_date: Option<String>,
    pub code2_reasons: Vec<ReasonCount>,
    pub code3_reasons: Vec<ReasonCount>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GuardrailFinding {
    pub id: String,
    pub severity: String,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopicAggregate {
    pub topic_id: String,
    pub topic_name: String,
    pub sheet_name: String,
    pub unit_name: String,
    pub criteria_count: usize,
    pub max_sample_n: u64,
    pub avg_kesesuaian_pct: f64,
    pub avg_ketidaksesuaian_pct: f64,
    pub last_data_date: Option<String>,
    pub criteria: Vec<CriterionAggregate>,
    pub guardrails: Vec<GuardrailFinding>,
    pub validation_status: String,
    pub nara_source_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MedicalAuditSummary {
    pub year: i32,
    pub reporting_window: ReportingWindow,
    pub cutoff_start: String,
    pub cutoff_end: String,
    pub total_criteria: usize,
    pub total_max_sample: u64,
    pub overall_avg_kesesuaian: f64,
    pub overall_avg_ketidaksesuaian: f64,
    pub count_perlu_cek: usize,
    pub count_tertinggal: usize,
    pub count_lengkap: usize,
    pub topics: Vec<TopicAggregate>,
}

pub fn round_pct(val: f64) -> f64 {
    if !val.is_finite() {
        return 0.0;
    }
    (val * 100.0).round() / 100.0
}

fn parse_ymd(date_str: &str) -> Option<(i32, u32, u32)> {
    let s = date_str.trim();
    if s.len() < 10 {
        return None;
    }
    let y = s[0..4].parse::<i32>().ok()?;
    let m = s[5..7].parse::<u32>().ok()?;
    let d = s[8..10].parse::<u32>().ok()?;
    Some((y, m, d))
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn days_between_iso(earlier: &str, later: &str) -> Option<i64> {
    let (y1, m1, d1) = parse_ymd(earlier)?;
    let (y2, m2, d2) = parse_ymd(later)?;
    Some(days_from_civil(y2, m2, d2) - days_from_civil(y1, m1, d1))
}

pub fn compute_nara_source_hash(
    topic_id: &str,
    year: i32,
    window: ReportingWindow,
    criteria: &[CriterionAggregate],
) -> String {
    let mut canonical = format!("{topic_id}|{year}|{}", window.as_str());
    for c in criteria {
        canonical.push_str(&format!(
            "|{}:{},{},{},{},{},{}",
            c.code, c.sample_count, c.code1, c.code2, c.code3, c.uncoded, c.pending
        ));
    }
    sha256_hex(canonical.as_bytes())
}

pub fn aggregate_medical_audit(
    year: i32,
    window: ReportingWindow,
    raw_criteria: &[CriterionInput],
) -> MedicalAuditSummary {
    let (cutoff_start, cutoff_end) = window.cutoff_bounds(year);

    let filtered: Vec<&CriterionInput> = raw_criteria
        .iter()
        .filter(|c| is_official_medical_audit_indicator(&c.code, &c.indicator_type))
        .collect();

    let global_max_date = filtered
        .iter()
        .filter_map(|c| c.last_data_date.as_deref())
        .max()
        .map(ToOwned::to_owned);

    let freshness_ref_date = global_max_date
        .as_deref()
        .unwrap_or(cutoff_end.as_str())
        .to_string();

    let mut topics = Vec::with_capacity(OFFICIAL_TOPICS.len());

    for def in OFFICIAL_TOPICS {
        let mut criteria = Vec::with_capacity(def.criteria_codes.len());
        let mut unit_name = def.unit_hint.to_string();

        for &code in def.criteria_codes {
            if let Some(inp) = filtered.iter().find(|c| c.code.trim() == code) {
                if !inp.unit_name.trim().is_empty() {
                    unit_name = inp.unit_name.clone();
                }
                let sample_count = inp.code1 + inp.code2 + inp.code3 + inp.uncoded + inp.pending;
                let tanpa_code = inp.uncoded + inp.pending;
                let kesesuaian_pct = if sample_count == 0 {
                    0.0
                } else {
                    round_pct(((inp.code1 + inp.code2) as f64 / sample_count as f64) * 100.0)
                };
                let ketidaksesuaian_pct = if sample_count == 0 {
                    0.0
                } else {
                    round_pct((inp.code3 as f64 / sample_count as f64) * 100.0)
                };
                criteria.push(CriterionAggregate {
                    indicator_id: inp.indicator_id.clone(),
                    code: inp.code.clone(),
                    title: inp.title.clone(),
                    unit_name: inp.unit_name.clone(),
                    sample_count,
                    code1: inp.code1,
                    code2: inp.code2,
                    code3: inp.code3,
                    uncoded: inp.uncoded,
                    pending: inp.pending,
                    tanpa_code,
                    kesesuaian_pct,
                    ketidaksesuaian_pct,
                    last_data_date: inp.last_data_date.clone(),
                    code2_reasons: inp.code2_reasons.clone(),
                    code3_reasons: inp.code3_reasons.clone(),
                });
            } else {
                criteria.push(CriterionAggregate {
                    indicator_id: String::new(),
                    code: code.to_string(),
                    title: format!("Kriteria {code}"),
                    unit_name: unit_name.clone(),
                    sample_count: 0,
                    code1: 0,
                    code2: 0,
                    code3: 0,
                    uncoded: 0,
                    pending: 0,
                    tanpa_code: 0,
                    kesesuaian_pct: 0.0,
                    ketidaksesuaian_pct: 0.0,
                    last_data_date: None,
                    code2_reasons: Vec::new(),
                    code3_reasons: Vec::new(),
                });
            }
        }

        let criteria_count = criteria.len();
        let max_sample_n = criteria.iter().map(|c| c.sample_count).max().unwrap_or(0);
        let avg_kesesuaian_pct = if criteria_count == 0 {
            0.0
        } else {
            round_pct(
                criteria.iter().map(|c| c.kesesuaian_pct).sum::<f64>() / criteria_count as f64,
            )
        };
        let avg_ketidaksesuaian_pct = if criteria_count == 0 {
            0.0
        } else {
            round_pct(
                criteria.iter().map(|c| c.ketidaksesuaian_pct).sum::<f64>() / criteria_count as f64,
            )
        };
        let last_data_date = criteria
            .iter()
            .filter_map(|c| c.last_data_date.as_deref())
            .max()
            .map(ToOwned::to_owned);

        let mut guardrails = Vec::new();

        let total_tanpa_code: u64 = criteria.iter().map(|c| c.tanpa_code).sum();
        if total_tanpa_code > 0 {
            guardrails.push(GuardrailFinding {
                id: "balance_check".to_string(),
                severity: "red".to_string(),
                title: "Balance Check (Tanpa Code > 0)".to_string(),
                detail: format!(
                    "Terdapat {total_tanpa_code} entri tanpa kode / pending sehingga Code 1 + Code 2 + Code 3 < N."
                ),
            });
        }

        if max_sample_n > 0 {
            let low_uniform: Vec<&str> = criteria
                .iter()
                .filter(|c| {
                    c.sample_count > 0 && (c.sample_count as f64) < 0.8 * (max_sample_n as f64)
                })
                .map(|c| c.code.as_str())
                .collect();
            if !low_uniform.is_empty() {
                guardrails.push(GuardrailFinding {
                    id: "uniformity_check".to_string(),
                    severity: "amber".to_string(),
                    title: "Uniformity Check (Sampel Tidak Seragam)".to_string(),
                    detail: format!(
                        "Kriteria {} memiliki N < 80% dari Maks N ({max_sample_n}).",
                        low_uniform.join(", ")
                    ),
                });
            }
        }

        let skewed: Vec<&str> = criteria
            .iter()
            .filter(|c| c.sample_count >= 20 && (c.code2 as f64 / c.sample_count as f64) > 0.8)
            .map(|c| c.code.as_str())
            .collect();
        if !skewed.is_empty() {
            guardrails.push(GuardrailFinding {
                id: "code2_skew_check".to_string(),
                severity: "amber".to_string(),
                title: "Code 2 Skew Check (> 80%)".to_string(),
                detail: format!(
                    "Kriteria {} memiliki proporsi Code 2 > 80% (N >= 20); periksa indikasi populasi non-diagnosis.",
                    skewed.join(", ")
                ),
            });
        }

        let is_stale_freshness = match last_data_date.as_deref() {
            Some(d) => days_between_iso(d, &freshness_ref_date).unwrap_or(0) > 30,
            None => false,
        };
        if is_stale_freshness {
            guardrails.push(GuardrailFinding {
                id: "freshness_check".to_string(),
                severity: "orange".to_string(),
                title: "Freshness Check (Data Tertinggal > 30 Hari)".to_string(),
                detail: format!(
                    "Data terakhir {} tertinggal > 30 hari dari referensi periode ({freshness_ref_date}).",
                    last_data_date.as_deref().unwrap_or("—")
                ),
            });
        }

        let zero_codes: Vec<&str> = criteria
            .iter()
            .filter(|c| c.sample_count == 0)
            .map(|c| c.code.as_str())
            .collect();
        if !zero_codes.is_empty() {
            guardrails.push(GuardrailFinding {
                id: "zero_sample_check".to_string(),
                severity: "slate".to_string(),
                title: "Zero Sample Check (N = 0)".to_string(),
                detail: format!(
                    "Kriteria {} belum memiliki sampel (N = 0).",
                    zero_codes.join(", ")
                ),
            });
        }

        let validation_status = if guardrails
            .iter()
            .any(|g| g.severity == "red" || g.severity == "amber")
        {
            "PERLU_CEK".to_string()
        } else if guardrails
            .iter()
            .any(|g| g.severity == "orange" || g.severity == "slate")
        {
            "TERTINGGAL".to_string()
        } else {
            "LENGKAP".to_string()
        };

        let nara_source_hash = compute_nara_source_hash(def.topic_id, year, window, &criteria);

        topics.push(TopicAggregate {
            topic_id: def.topic_id.to_string(),
            topic_name: def.topic_name.to_string(),
            sheet_name: def.sheet_name.to_string(),
            unit_name,
            criteria_count,
            max_sample_n,
            avg_kesesuaian_pct,
            avg_ketidaksesuaian_pct,
            last_data_date,
            criteria,
            guardrails,
            validation_status,
            nara_source_hash,
        });
    }

    let total_criteria: usize = topics.iter().map(|t| t.criteria_count).sum();
    let total_max_sample: u64 = topics.iter().map(|t| t.max_sample_n).sum();
    let overall_avg_kesesuaian = if topics.is_empty() {
        0.0
    } else {
        round_pct(topics.iter().map(|t| t.avg_kesesuaian_pct).sum::<f64>() / topics.len() as f64)
    };
    let overall_avg_ketidaksesuaian = if topics.is_empty() {
        0.0
    } else {
        round_pct(
            topics
                .iter()
                .map(|t| t.avg_ketidaksesuaian_pct)
                .sum::<f64>()
                / topics.len() as f64,
        )
    };
    let count_perlu_cek = topics
        .iter()
        .filter(|t| t.validation_status == "PERLU_CEK")
        .count();
    let count_tertinggal = topics
        .iter()
        .filter(|t| t.validation_status == "TERTINGGAL")
        .count();
    let count_lengkap = topics
        .iter()
        .filter(|t| t.validation_status == "LENGKAP")
        .count();

    MedicalAuditSummary {
        year,
        reporting_window: window,
        cutoff_start,
        cutoff_end,
        total_criteria,
        total_max_sample,
        overall_avg_kesesuaian,
        overall_avg_ketidaksesuaian,
        count_perlu_cek,
        count_tertinggal,
        count_lengkap,
        topics,
    }
}

pub fn build_nara_structured_brief(
    topic: &TopicAggregate,
    year: i32,
    window: ReportingWindow,
) -> String {
    let mut out = format!(
        "Susun telaah Audit Medis formal gaya pelaporan Kemenkes RI untuk:\n\
         Topik: {}\nUnit/SMF: {}\nTahun: {}\nPeriode: {}\n\
         Ringkasan: Maks N = {}, Rata-rata Kesesuaian = {:.2}%, Rata-rata Ketidaksesuaian = {:.2}%\n\n\
         Tabel Kriteria:\n",
        topic.topic_name,
        topic.unit_name,
        year,
        window.label(),
        topic.max_sample_n,
        topic.avg_kesesuaian_pct,
        topic.avg_ketidaksesuaian_pct
    );

    for c in &topic.criteria {
        out.push_str(&format!(
            "- [{}] {} | N={} | Code1={} | Code2={} | Code3={} | TanpaCode={} | Kesesuaian={:.2}% | Ketidaksesuaian={:.2}%\n",
            c.code, c.title, c.sample_count, c.code1, c.code2, c.code3, c.tanpa_code, c.kesesuaian_pct, c.ketidaksesuaian_pct
        ));
        if !c.code2_reasons.is_empty() {
            let r: Vec<String> = c
                .code2_reasons
                .iter()
                .take(5)
                .map(|x| format!("{} ({}x)", x.reason, x.count))
                .collect();
            out.push_str(&format!("  Alasan Code 2: {}\n", r.join("; ")));
        }
        if !c.code3_reasons.is_empty() {
            let r: Vec<String> = c
                .code3_reasons
                .iter()
                .take(5)
                .map(|x| format!("{} ({}x)", x.reason, x.count))
                .collect();
            out.push_str(&format!("  Alasan Code 3: {}\n", r.join("; ")));
        }
    }

    if !topic.guardrails.is_empty() {
        out.push_str("\nCatatan Validasi Otomatis:\n");
        for g in &topic.guardrails {
            out.push_str(&format!(
                "- [{}] {}: {}\n",
                g.severity.to_uppercase(),
                g.title,
                g.detail
            ));
        }
    }

    out.push_str(
        "\nInstruksi Output: Balas dalam Bahasa Indonesia formal dengan tepat 2 bagian jelas:\n\
         ANALISIS:\n(poin bullet objektif berdasarkan angka di atas, pisahkan catatan validasi data, jangan mengarang angka)\n\n\
         REKOMENDASI:\n(poin bullet tindak lanjut konkret untuk Komite Medik, SMF, dan PMKP)",
    );
    out
}

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut hex = String::with_capacity(64);
    for word in h {
        hex.push_str(&format!("{word:08x}"));
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::too_many_arguments)]
    fn sample_criterion(
        code: &str,
        indicator_type: &str,
        c1: u64,
        c2: u64,
        c3: u64,
        unc: u64,
        pen: u64,
        date: Option<&str>,
    ) -> CriterionInput {
        CriterionInput {
            indicator_id: format!("id-{code}"),
            code: code.to_string(),
            title: format!("Kriteria {code}"),
            indicator_type: indicator_type.to_string(),
            unit_name: "Unit Uji".to_string(),
            code1: c1,
            code2: c2,
            code3: c3,
            uncoded: unc,
            pending: pen,
            last_data_date: date.map(ToOwned::to_owned),
            code2_reasons: Vec::new(),
            code3_reasons: Vec::new(),
        }
    }

    #[test]
    fn strict_filter_returns_50_criteria_and_excludes_5_non_audit() {
        let total_def_criteria: usize =
            OFFICIAL_TOPICS.iter().map(|t| t.criteria_codes.len()).sum();
        assert_eq!(OFFICIAL_TOPICS.len(), 9);
        assert_eq!(total_def_criteria, 50);

        for excluded in EXCLUDED_NON_AUDIT_CODES {
            assert!(!is_official_medical_audit_indicator(
                excluded,
                "IMP-Unit Audit Medis STEMI"
            ));
        }
        assert!(is_official_medical_audit_indicator(
            "26.1",
            "IMP-Unit Audit Medis STEMI"
        ));
        assert!(!is_official_medical_audit_indicator(
            "26.1",
            "INM Clinical Pathway"
        ));

        let mut inputs = Vec::new();
        for def in OFFICIAL_TOPICS {
            for &code in def.criteria_codes {
                inputs.push(sample_criterion(
                    code,
                    "IMP-Unit Audit Medis",
                    8,
                    2,
                    0,
                    0,
                    0,
                    Some("2026-11-20"),
                ));
            }
        }
        for excluded in EXCLUDED_NON_AUDIT_CODES {
            inputs.push(sample_criterion(
                excluded,
                "IMP-Unit Audit Medis",
                99,
                0,
                0,
                0,
                0,
                Some("2026-11-20"),
            ));
        }

        let summary = aggregate_medical_audit(2026, ReportingWindow::KemenkesJanNov, &inputs);
        assert_eq!(summary.total_criteria, 50);
        assert_eq!(summary.topics.len(), 9);
        assert_eq!(summary.total_max_sample, 90);
    }

    #[test]
    fn kemenkes_formulas_and_zero_denominator_guard() {
        let inputs = vec![
            sample_criterion(
                "26.1",
                "IMP-Unit Audit Medis STEMI",
                7,
                2,
                1,
                0,
                0,
                Some("2026-11-25"),
            ),
            sample_criterion("26.2", "IMP-Unit Audit Medis STEMI", 0, 0, 0, 0, 0, None),
        ];
        let summary = aggregate_medical_audit(2026, ReportingWindow::KemenkesJanNov, &inputs);
        let stemi = summary
            .topics
            .iter()
            .find(|t| t.topic_id == "audit-stemi")
            .unwrap();
        let c1 = stemi.criteria.iter().find(|c| c.code == "26.1").unwrap();
        let c2 = stemi.criteria.iter().find(|c| c.code == "26.2").unwrap();

        assert_eq!(c1.sample_count, 10);
        assert_eq!(c1.kesesuaian_pct, 90.0);
        assert_eq!(c1.ketidaksesuaian_pct, 10.0);

        assert_eq!(c2.sample_count, 0);
        assert_eq!(c2.kesesuaian_pct, 0.0);
        assert_eq!(c2.ketidaksesuaian_pct, 0.0);
        assert!(!c2.kesesuaian_pct.is_nan());
    }

    #[test]
    fn dual_cutoff_date_window_behavior() {
        assert!(ReportingWindow::KemenkesJanNov.is_date_in_window(2026, "2026-11-30"));
        assert!(!ReportingWindow::KemenkesJanNov.is_date_in_window(2026, "2026-12-01"));
        assert!(ReportingWindow::InternalJanDes.is_date_in_window(2026, "2026-12-01"));
        assert!(ReportingWindow::InternalJanDes.is_date_in_window(2026, "2026-12-31"));
        assert!(!ReportingWindow::InternalJanDes.is_date_in_window(2026, "2027-01-01"));
    }

    #[test]
    fn all_five_guardrails_and_source_hash_change_detection() {
        let inputs = vec![
            sample_criterion(
                "26.1",
                "IMP-Unit Audit Medis STEMI",
                3,
                25,
                1,
                1,
                1,
                Some("2026-09-01"),
            ),
            sample_criterion(
                "26.2",
                "IMP-Unit Audit Medis STEMI",
                10,
                0,
                0,
                0,
                0,
                Some("2026-09-01"),
            ),
            sample_criterion(
                "24.1",
                "IMP-Unit Audit Medis TB",
                10,
                0,
                0,
                0,
                0,
                Some("2026-11-25"),
            ),
        ];
        let summary = aggregate_medical_audit(2026, ReportingWindow::KemenkesJanNov, &inputs);
        let stemi = summary
            .topics
            .iter()
            .find(|t| t.topic_id == "audit-stemi")
            .unwrap();

        let ids: Vec<&str> = stemi.guardrails.iter().map(|g| g.id.as_str()).collect();
        assert!(ids.contains(&"balance_check"));
        assert!(ids.contains(&"uniformity_check"));
        assert!(ids.contains(&"code2_skew_check"));
        assert!(ids.contains(&"freshness_check"));
        assert!(ids.contains(&"zero_sample_check"));
        assert_eq!(stemi.validation_status, "PERLU_CEK");

        let mut inputs2 = inputs.clone();
        inputs2[0].code1 += 1;
        let summary2 = aggregate_medical_audit(2026, ReportingWindow::KemenkesJanNov, &inputs2);
        let stemi2 = summary2
            .topics
            .iter()
            .find(|t| t.topic_id == "audit-stemi")
            .unwrap();
        assert_ne!(stemi.nara_source_hash, stemi2.nara_source_hash);
    }
}
