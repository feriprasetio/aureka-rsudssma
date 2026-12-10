//! Reconciliation of already-scoped and normalized numeric facts.
//! This is not the full Realcost dashboard, import parser, or an access check.

use serde::{Deserialize, Serialize};

pub const COMPONENTS: usize = 18;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EpisodeFacts {
    pub tarif_rs: f64,
    pub tariff_inacbg: f64,
    pub total_tarif: f64,
    pub tarif_poli_eks: f64,
    pub billing_group_total_tarif_rs: Option<f64>,
    pub has_billing_group: bool,
    pub costs: [f64; COMPONENTS],
    pub billing: [Option<f64>; COMPONENTS],
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Reconciliation {
    pub component_total_mismatch_count: usize,
    pub component_total_mismatch_amount: f64,
    pub c2_billing_group_mismatch_count: usize,
    pub c2_total_tarif_mismatch_count: usize,
    pub total_tarif_vs_package_mismatch_count: usize,
}

fn finite(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

/// Apply the original Rp 1 tolerance and missing-billing rules without raw pointers.
/// Input order matters; do not parallelize the floating-point accumulation.
pub fn reconcile_episodes(rows: &[EpisodeFacts]) -> Reconciliation {
    let mut result = Reconciliation::default();
    for row in rows {
        let hospital = finite(row.tarif_rs);
        let mut component_total = 0.0;
        let mut billing_mismatch = false;
        for (&cost, &billing) in row.costs.iter().zip(&row.billing) {
            let cost = finite(cost);
            component_total += cost;
            if row.has_billing_group
                && billing.is_none_or(|amount| (finite(amount) - cost).abs() > 1.0)
            {
                billing_mismatch = true;
            }
        }
        let difference = component_total - hospital;
        if difference.abs() > 1.0 {
            result.component_total_mismatch_count += 1;
            result.component_total_mismatch_amount += difference;
        }
        if billing_mismatch {
            result.c2_billing_group_mismatch_count += 1;
        }
        if row
            .billing_group_total_tarif_rs
            .is_none_or(|amount| (finite(amount) - hospital).abs() > 1.0)
        {
            result.c2_total_tarif_mismatch_count += 1;
        }
        let package = finite(row.tariff_inacbg) + finite(row.tarif_poli_eks);
        if (finite(row.total_tarif) - package).abs() > 1.0 {
            result.total_tarif_vs_package_mismatch_count += 1;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_tolerance_and_missing_billing() {
        let mut row = EpisodeFacts {
            tarif_rs: 10.0,
            tariff_inacbg: 10.0,
            total_tarif: 11.0,
            tarif_poli_eks: 0.0,
            billing_group_total_tarif_rs: None,
            has_billing_group: true,
            costs: [0.0; COMPONENTS],
            billing: [Some(0.0); COMPONENTS],
        };
        row.costs[0] = 8.0;
        row.billing[0] = None;
        let result = reconcile_episodes(&[row]);
        assert_eq!(result.component_total_mismatch_count, 1);
        assert_eq!(result.component_total_mismatch_amount, -2.0);
        assert_eq!(result.c2_billing_group_mismatch_count, 1);
        assert_eq!(result.c2_total_tarif_mismatch_count, 1);
        assert_eq!(result.total_tarif_vs_package_mismatch_count, 0);
        assert_eq!(reconcile_episodes(&[]), Reconciliation::default());
    }
}
