//! Tests for the bounded liquidation scanner (issue #1925).

#![cfg(test)]

use crate::liquidation_scanner::{self, MAX_ITER_HARD_CAP};
use crate::{CredenceBond, CredenceBondClient, DataKey, IdentityBond};
use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::{Address, Env, Vec};

const BOND_AMOUNT: i128 = 1_000_000_000_000_000_000;

fn setup(e: &Env) -> (CredenceBondClient<'_>, Address, Address) {
    e.mock_all_auths();
    let contract_id = e.register(CredenceBond, ());
    let client = CredenceBondClient::new(e, &contract_id);
    let admin = Address::generate(e);
    client.initialize(&admin, &None);
    (client, admin, contract_id)
}

fn register_holders(e: &Env, contract_id: &Address, count: u32) {
    let mut holders = Vec::new(e);
    for _ in 0..count {
        holders.push_back(Address::generate(e));
    }
    e.as_contract(contract_id, || {
        for identity in holders.iter() {
            liquidation_scanner::register_bond_holder(&e, &identity);
        }
    });
}

#[test]
fn registry_tracks_create_top_up_and_withdrawal() {
    let e = Env::default();
    let (client, admin, _) = setup(&e);
    let identity = Address::generate(&e);

    client.create_bond(&identity, &BOND_AMOUNT, &10, &false, &0);
    assert_eq!(client.get_bond_holder_count(), 1);

    client.top_up(&identity, &BOND_AMOUNT);
    assert_eq!(client.get_bond_holder_count(), 1);

    e.ledger()
        .with_mut(|ledger| ledger.timestamp = ledger.timestamp.saturating_add(10));
    client.withdraw_bond(&identity);
    assert_eq!(client.get_bond_holder_count(), 0);

    let expired_identity = Address::generate(&e);
    client.create_bond(&expired_identity, &BOND_AMOUNT, &10, &false, &0);
    assert_eq!(client.get_bond_holder_count(), 1);
    e.ledger()
        .with_mut(|ledger| ledger.timestamp = ledger.timestamp.saturating_add(10));
    client.liquidate(&admin, &expired_identity);
    assert_eq!(client.get_bond_holder_count(), 0);
}

#[test]
fn batch_created_bonds_are_registered() {
    let e = Env::default();
    let (client, _, _) = setup(&e);
    let mut params = Vec::new(&e);
    for _ in 0..3 {
        params.push_back(crate::batch::BatchBondParams {
            identity: Address::generate(&e),
            amount: BOND_AMOUNT,
            duration: 10,
            is_rolling: false,
            notice_period_duration: 0,
        });
    }

    client.create_batch_bonds(&params);
    assert_eq!(client.get_bond_holder_count(), 3);
}

#[test]
fn scan_finds_fully_slashed_bonds_and_persists_keeper_cursor() {
    let e = Env::default();
    let (client, _, contract_id) = setup(&e);
    let identity = Address::generate(&e);
    let keeper = Address::generate(&e);
    e.as_contract(&contract_id, || {
        let bond = IdentityBond {
            identity: identity.clone(),
            bonded_amount: BOND_AMOUNT,
            bond_start: 0,
            bond_duration: 100,
            slashed_amount: BOND_AMOUNT,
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

    let result = client.scan_liquidation_candidates(&keeper, &0, &10, &0);
    assert_eq!(result.candidates.len(), 1);
    assert!(result.done);
    assert_eq!(result.generation, 1);
    assert_eq!(client.get_keeper_cursor(&keeper), 0);
}

#[test]
fn scan_finds_expired_fixed_duration_bonds() {
    let e = Env::default();
    let (client, _, _) = setup(&e);
    let identity = Address::generate(&e);
    let keeper = Address::generate(&e);

    client.create_bond(&identity, &BOND_AMOUNT, &10, &false, &0);
    e.ledger()
        .with_mut(|ledger| ledger.timestamp = ledger.timestamp.saturating_add(10));

    let result = client.scan_liquidation_candidates(&keeper, &0, &10, &0);
    assert_eq!(result.candidates.len(), 1);
    assert_eq!(result.candidates.get(0).unwrap().identity, identity);
}

#[test]
#[should_panic(expected = "HostError: Error(Contract, #235)")]
fn registry_change_invalidates_continuation_generation() {
    let e = Env::default();
    let (client, _, contract_id) = setup(&e);
    let keeper = Address::generate(&e);
    register_holders(&e, &contract_id, 3);

    let first_page = client.scan_liquidation_candidates(&keeper, &0, &1, &0);
    assert_eq!(client.get_keeper_cursor(&keeper), 1);
    register_holders(&e, &contract_id, 1);

    client.scan_liquidation_candidates(
        &keeper,
        &first_page.next_cursor,
        &1,
        &first_page.generation,
    );
}

#[test]
fn max_iter_hard_cap_scans_a_full_page_within_soroban_budget() {
    let e = Env::default();
    let (client, _, contract_id) = setup(&e);
    let keeper = Address::generate(&e);
    register_holders(&e, &contract_id, MAX_ITER_HARD_CAP);

    e.cost_estimate().budget().reset_default();
    let result = client.scan_liquidation_candidates(&keeper, &0, &(MAX_ITER_HARD_CAP + 1), &0);

    assert!(result.done);
    assert_eq!(result.registry_size, MAX_ITER_HARD_CAP);
    assert!(
        e.cost_estimate().budget().cpu_instruction_cost() < 100_000_000,
        "a full hard-cap scan must remain under Soroban's per-transaction CPU budget"
    );
}
