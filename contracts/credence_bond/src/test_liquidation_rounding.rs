//! Regression tests for liquidation slash-ratio rounding.

#![cfg(test)]

use crate::liquidation_scanner::{self, ScanResult};
use crate::{CredenceBond, DataKey, IdentityBond};
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, Env};

fn scan_with_bond(bonded: i128, slashed: i128, min_slash_ratio_bps: u32) -> ScanResult {
    let e = Env::default();
    e.mock_all_auths();

    let contract_id = e.register(CredenceBond, ());
    let identity = Address::generate(&e);
    let keeper = Address::generate(&e);

    e.as_contract(&contract_id, || {
        let bond = IdentityBond {
            identity: identity.clone(),
            bonded_amount: bonded,
            bond_start: 1_000,
            bond_duration: 86_400,
            slashed_amount: slashed,
            active: true,
            is_rolling: false,
            withdrawal_requested_at: 0,
            notice_period_duration: 0,
        };
        e.storage()
            .instance()
            .set(&DataKey::Bond(identity.clone()), &bond);
        liquidation_scanner::register_bond_holder(&e, &identity);
    });

    e.as_contract(&contract_id, || {
        liquidation_scanner::scan_liquidation_candidates(
            &e,
            &keeper,
            0,
            200,
            min_slash_ratio_bps,
            0,
        )
    })
}

#[test]
fn rounding_up_includes_threshold_boundary_candidates() {
    for (bonded, slashed, threshold) in [(3, 2, 6667), (10_001, 5_001, 5001), (7, 3, 4286)] {
        assert_eq!(
            scan_with_bond(bonded, slashed, threshold).candidates.len(),
            1
        );
    }
}

#[test]
fn exact_and_below_threshold_ratios_are_classified_correctly() {
    assert_eq!(scan_with_bond(100, 50, 5000).candidates.len(), 1);
    assert_eq!(scan_with_bond(100, 40, 5000).candidates.len(), 0);
}
