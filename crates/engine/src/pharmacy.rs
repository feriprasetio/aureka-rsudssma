//! Daily service metrics from pharmacy-logbook.ts. Combine counts before computing rates.
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Stream {
    #[serde(rename = "Rawat Jalan")]
    Outpatient,
    #[serde(rename = "Rawat Inap")]
    Inpatient,
}
#[derive(Debug, Default, Clone, Copy, Serialize)]
pub struct Metric {
    pub numerator: f64,
    pub denominator: f64,
    pub noncompliant: f64,
    pub observations: usize,
    pub rate: Option<f64>,
}
fn valid(n: f64, d: f64) -> bool {
    d.is_finite() && d > 0. && n.is_finite() && n >= 0. && n <= d
}
pub fn high_alert(noncompliant: Option<f64>, total: Option<f64>) -> Option<(f64, f64)> {
    let (bad, d) = (noncompliant?, total?);
    valid(bad, d).then_some((d - bad, d))
}
impl Metric {
    pub fn combined(self, other: Self) -> Self {
        let numerator = self.numerator + other.numerator;
        let denominator = self.denominator + other.denominator;
        Self {
            numerator,
            denominator,
            noncompliant: self.noncompliant + other.noncompliant,
            observations: self.observations + other.observations,
            rate: (denominator > 0.).then(|| numerator / denominator * 100.),
        }
    }
}
pub fn aggregate(rows: &[Value], code: &str, stream: Stream) -> Metric {
    let service = match stream {
        Stream::Outpatient => "Rawat Jalan",
        Stream::Inpatient => "Rawat Inap",
    };
    let mut totals = Metric::default();
    for row in rows {
        let status = row["databaseStatus"]
            .as_str()
            .unwrap_or_default()
            .to_lowercase();
        if !matches!(status.as_str(), "validated" | "ready")
            || row["formData"]["Alur layanan"].as_str().map(str::trim) != Some(service)
        {
            continue;
        }
        let v = &row["indicatorValues"][code];
        let (Some(n), Some(d)) = (v["numerator"].as_f64(), v["denominator"].as_f64()) else {
            continue;
        };
        if !valid(n, d) {
            continue;
        }
        let bad = if v["noncompliant"].is_null() {
            d - n
        } else {
            v["noncompliant"].as_f64().unwrap_or_default()
        };
        totals = totals.combined(Metric {
            numerator: n,
            denominator: d,
            noncompliant: if code == "5.3" && valid(bad, d) {
                bad
            } else {
                0.
            },
            observations: 1,
            rate: None,
        });
    }
    totals
}
