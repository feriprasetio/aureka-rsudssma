//! Stateless manual proportion simulation, not an official SPM indicator record.
use aureka_engine::spm::{self, Monthly, Status};
use serde_json::{Value, json};

fn indicator() -> Value {
    json!({
        "source_mode": "standalone",
        "calculation_config": {
            "method": "ratio", "multiplier": 100, "result_unit": "%",
            "aggregation": "weighted_ratio"
        }
    })
}

fn count(raw: &str) -> Result<Option<u64>, ()> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    raw.parse::<u64>()
        .ok()
        .filter(|n| *n <= 9_007_199_254_740_991)
        .map(Some)
        .ok_or(())
}

pub(crate) fn monthly(month: u8, numerator: &str, denominator: &str) -> Result<Monthly, ()> {
    let input = json!({
        "numerator": count(numerator)?,
        "denominator": count(denominator)?
    });
    Ok(spm::calculate_month(
        &indicator(),
        &input,
        &Value::Null,
        month,
    ))
}

pub(crate) fn month_text(month: &Result<Monthly, ()>) -> String {
    match month {
        Ok(row) if row.totals.status != Status::Invalid => row
            .totals
            .value
            .map_or_else(|| "Belum dapat dihitung".into(), |v| format!("{v:.2}%")),
        _ => "Masukan tidak valid".into(),
    }
}

pub(crate) fn annual_text(rows: &[Result<Monthly, ()>]) -> String {
    if rows.iter().any(|row| {
        !row.as_ref()
            .is_ok_and(|m| m.totals.status != Status::Invalid)
    }) {
        return "Perbaiki masukan tidak valid sebelum menghitung ringkasan.".into();
    }
    let monthly: Vec<_> = rows
        .iter()
        .filter_map(|row| row.as_ref().ok())
        .cloned()
        .collect();
    let measured = monthly.iter().filter(|m| m.totals.value.is_some()).count();
    let totals = spm::aggregate_months(&indicator(), &monthly);
    if totals.status == Status::Invalid {
        return "Ringkasan tidak valid.".into();
    }
    totals.value.map_or_else(
        || "Belum dapat dihitung".into(),
        |value| format!("{value:.2}% · {measured}/12 bulan terukur"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_proportion_uses_pooled_denominators_and_keeps_missing_distinct() {
        let rows = [
            monthly(1, "1", "1"),
            monthly(2, "0", "9"),
            monthly(3, "", ""),
        ];
        assert_eq!(month_text(&rows[1]), "0.00%");
        assert_eq!(month_text(&rows[2]), "Belum dapat dihitung");
        assert_eq!(annual_text(&rows), "10.00% · 2/12 bulan terukur");
        assert_eq!(month_text(&monthly(4, "0", "0")), "Belum dapat dihitung");
    }

    #[test]
    fn invalid_counts_block_summary_instead_of_silently_discarding() {
        for (n, d) in [
            ("-1", "10"),
            ("11", "10"),
            ("1.5", "10"),
            ("9007199254740992", "10"),
        ] {
            let rows = [monthly(1, "1", "1"), monthly(2, n, d)];
            assert_eq!(month_text(&rows[1]), "Masukan tidak valid");
            assert!(annual_text(&rows).starts_with("Perbaiki"));
        }
    }
}
