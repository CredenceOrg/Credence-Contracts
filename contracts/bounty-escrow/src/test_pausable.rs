#![cfg(test)]

use crate::*;
use soroban_sdk::testutils::{Address as _, Ledger};
use soroban_sdk::{token, Address, Env};

struct Fixture {
    env: Env,
    client: BountyEscrowClient<'static>,
    admin: Address,
    depositor: Address,
    beneficiary: Address,
}

fn setup() -> Fixture {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|ledger| ledger.timestamp = 1_000);
    let admin = Address::generate(&env);
    let depositor = Address::generate(&env);
    let beneficiary = Address::generate(&env);
    let token_id = env.register_stellar_asset_contract_v2(Address::generate(&env));
    token::StellarAssetClient::new(&env, &token_id.address()).mint(&depositor, &100_000);
    let contract_id = env.register(BountyEscrow, ());
    let client = BountyEscrowClient::new(&env, &contract_id);
    client.initialize(&admin, &token_id.address());
    Fixture {
        env,
        client,
        admin,
        depositor,
        beneficiary,
    }
}

#[test]
fn admin_can_pause_and_unpause_when_threshold_is_zero() {
    let f = setup();
    assert_eq!(f.client.get_pause_state().threshold, 0);
    assert_eq!(f.client.pause(&f.admin), None);
    assert!(f.client.is_paused());
    assert_eq!(f.client.unpause(&f.admin), None);
    assert!(!f.client.is_paused());
}

#[test]
fn pause_proposal_requires_multiple_signers() {
    let f = setup();
    let one = Address::generate(&f.env);
    let two = Address::generate(&f.env);
    f.client.set_pause_signer(&f.admin, &one, &true);
    f.client.set_pause_signer(&f.admin, &two, &true);
    f.client.set_pause_threshold(&f.admin, &2);
    let proposal = f.client.pause(&one).unwrap();
    assert!(f.client.try_execute_pause_proposal(&proposal).is_err());
    f.client.approve_pause_proposal(&two, &proposal);
    f.client.execute_pause_proposal(&proposal);
    assert!(f.client.is_paused());
}

#[test]
fn lock_and_release_are_blocked_while_refund_remains_available() {
    let f = setup();
    let id = f.client.lock(&f.depositor, &f.beneficiary, &1_000, &2_000);
    f.client.pause(&f.admin);
    assert!(f
        .client
        .try_lock(&f.depositor, &f.beneficiary, &100, &2_000)
        .is_err());
    assert!(f.client.try_release(&f.depositor, &id).is_err());
    f.env.ledger().with_mut(|ledger| ledger.timestamp = 2_000);
    f.client.refund(&id, &1_000);
    assert_eq!(
        f.client.get_escrow(&id).unwrap().status,
        EscrowStatus::Refunded
    );
}
