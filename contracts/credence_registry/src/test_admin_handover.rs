#![cfg(test)]

//! Two-step admin handover tests for the CredenceRegistry.
//!
//! Covers:
//! - Happy path: propose → accept rotates admin
//! - Wrong acceptor is rejected
//! - Current admin can cancel a pending proposal
//! - Unauthorised cancel is rejected
//! - Re-proposal overwrites the previous candidate
//! - Old admin retains power until accept
//! - `transfer_admin` starts the two-step flow (does not rotate instantly)
//! - Paused contract blocks propose and accept
//! - `propose_admin` with self or the contract address is rejected

extern crate std;

use crate::*;
use credence_errors::ContractError;
use soroban_sdk::{
    testutils::{Address as _, MockAuth, MockAuthInvoke},
    Address, Env, Error, IntoVal,
};

fn contract_error(e: ContractError) -> Error {
    Error::from_contract_error(e as u32)
}

fn setup(env: &Env) -> (CredenceRegistryClient<'_>, Address) {
    env.mock_all_auths();
    let contract_id = env.register(CredenceRegistry, ());
    let client = CredenceRegistryClient::new(env, &contract_id);
    let admin = Address::generate(env);
    client.initialize(&admin);
    (client, admin)
}

// ---------------------------------------------------------------------------
// Happy path: propose → accept
// ---------------------------------------------------------------------------

#[test]
fn test_propose_and_accept_transfers_admin() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    let new_admin = Address::generate(&env);

    assert_eq!(client.get_admin(), admin);
    assert_eq!(client.get_pending_admin(), None);

    client.propose_admin(&new_admin);
    assert_eq!(client.get_pending_admin(), Some(new_admin.clone()));
    // Current admin must NOT have changed yet
    assert_eq!(client.get_admin(), admin);

    client.accept_admin();
    assert_eq!(client.get_admin(), new_admin);
    assert_eq!(client.get_pending_admin(), None);
}

// ---------------------------------------------------------------------------
// Old admin keeps power until accept
// ---------------------------------------------------------------------------

#[test]
fn test_old_admin_retains_power_until_accept() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let new_admin = Address::generate(&env);
    let identity = Address::generate(&env);
    let bond = Address::generate(&env);

    client.propose_admin(&new_admin);

    // Old admin can still register while proposal is pending
    client.register(&identity, &bond, &true);
    assert_eq!(client.get_bond_contract(&identity).identity, identity);
}

// ---------------------------------------------------------------------------
// Wrong acceptor is rejected
// ---------------------------------------------------------------------------

#[test]
fn test_wrong_acceptor_rejected() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    let new_admin = Address::generate(&env);
    let stranger = Address::generate(&env);

    client.propose_admin(&new_admin);

    // Current admin cannot accept on behalf of the proposed admin
    env.mock_auths(&[MockAuth {
        address: &admin,
        invoke: &MockAuthInvoke {
            contract: &client.address,
            fn_name: "accept_admin",
            args: ().into_val(&env),
            sub_invokes: &[],
        },
    }]);
    assert!(client.try_accept_admin().is_err());
    assert_eq!(client.get_admin(), admin);

    // Unrelated third party cannot accept either
    env.mock_auths(&[MockAuth {
        address: &stranger,
        invoke: &MockAuthInvoke {
            contract: &client.address,
            fn_name: "accept_admin",
            args: ().into_val(&env),
            sub_invokes: &[],
        },
    }]);
    assert!(client.try_accept_admin().is_err());
    assert_eq!(client.get_admin(), admin);
    assert_eq!(client.get_pending_admin(), Some(new_admin));
}

// ---------------------------------------------------------------------------
// Cancel proposal
// ---------------------------------------------------------------------------

#[test]
fn test_cancel_admin_proposal() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    let new_admin = Address::generate(&env);

    client.propose_admin(&new_admin);
    assert_eq!(client.get_pending_admin(), Some(new_admin.clone()));

    client.cancel_admin_proposal();
    assert_eq!(client.get_pending_admin(), None);
    assert_eq!(client.get_admin(), admin);

    // Accept after cancel must fail
    assert_eq!(
        client.try_accept_admin(),
        Err(Ok(contract_error(ContractError::NoPendingAdmin)))
    );

    // Second cancel must also fail
    assert_eq!(
        client.try_cancel_admin_proposal(),
        Err(Ok(contract_error(ContractError::NoPendingAdmin)))
    );
}

// ---------------------------------------------------------------------------
// Unauthorised cancel is rejected
// ---------------------------------------------------------------------------

#[test]
fn test_unauthorized_cancel_rejected() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    let new_admin = Address::generate(&env);
    let stranger = Address::generate(&env);

    client.propose_admin(&new_admin);

    // Proposed admin cannot cancel
    env.mock_auths(&[MockAuth {
        address: &new_admin,
        invoke: &MockAuthInvoke {
            contract: &client.address,
            fn_name: "cancel_admin_proposal",
            args: ().into_val(&env),
            sub_invokes: &[],
        },
    }]);
    assert!(client.try_cancel_admin_proposal().is_err());
    assert_eq!(client.get_pending_admin(), Some(new_admin.clone()));

    // Stranger cannot cancel
    env.mock_auths(&[MockAuth {
        address: &stranger,
        invoke: &MockAuthInvoke {
            contract: &client.address,
            fn_name: "cancel_admin_proposal",
            args: ().into_val(&env),
            sub_invokes: &[],
        },
    }]);
    assert!(client.try_cancel_admin_proposal().is_err());
    assert_eq!(client.get_admin(), admin);
    assert_eq!(client.get_pending_admin(), Some(new_admin));
}

// ---------------------------------------------------------------------------
// Re-proposal overwrites previous candidate
// ---------------------------------------------------------------------------

#[test]
fn test_re_propose_overwrites_candidate() {
    let env = Env::default();
    let (client, _admin) = setup(&env);
    let candidate1 = Address::generate(&env);
    let candidate2 = Address::generate(&env);

    client.propose_admin(&candidate1);
    assert_eq!(client.get_pending_admin(), Some(candidate1));

    client.propose_admin(&candidate2);
    assert_eq!(client.get_pending_admin(), Some(candidate2.clone()));

    client.accept_admin();
    assert_eq!(client.get_admin(), candidate2);
    assert_eq!(client.get_pending_admin(), None);
}

// ---------------------------------------------------------------------------
// transfer_admin starts the two-step flow (does not rotate instantly)
// ---------------------------------------------------------------------------

#[test]
fn test_transfer_admin_starts_two_step_flow() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    let new_admin = Address::generate(&env);

    client.transfer_admin(&new_admin);

    // Admin must NOT have changed immediately
    assert_eq!(client.get_admin(), admin);
    assert_eq!(client.get_pending_admin(), Some(new_admin.clone()));

    // The new admin must accept to complete
    client.accept_admin();
    assert_eq!(client.get_admin(), new_admin);
}

// ---------------------------------------------------------------------------
// propose_admin with self or contract address is rejected
// ---------------------------------------------------------------------------

#[test]
fn test_propose_self_or_contract_rejected() {
    let env = Env::default();
    let (client, admin) = setup(&env);

    assert_eq!(
        client.try_propose_admin(&admin),
        Err(Ok(contract_error(ContractError::AdminUnchanged)))
    );

    assert_eq!(
        client.try_propose_admin(&client.address),
        Err(Ok(contract_error(ContractError::InvalidAdminAddress)))
    );
}

// ---------------------------------------------------------------------------
// No-proposal accept and cancel fail
// ---------------------------------------------------------------------------

#[test]
fn test_accept_or_cancel_without_proposal_fails() {
    let env = Env::default();
    let (client, _admin) = setup(&env);

    assert_eq!(
        client.try_accept_admin(),
        Err(Ok(contract_error(ContractError::NoPendingAdmin)))
    );

    assert_eq!(
        client.try_cancel_admin_proposal(),
        Err(Ok(contract_error(ContractError::NoPendingAdmin)))
    );
}

// ---------------------------------------------------------------------------
// Paused contract blocks propose and accept
// ---------------------------------------------------------------------------

#[test]
fn test_paused_blocks_propose_and_accept() {
    let env = Env::default();
    let (client, admin) = setup(&env);
    let new_admin = Address::generate(&env);

    // First propose while not paused so we can test accept-while-paused too
    client.propose_admin(&new_admin);
    client.pause(&admin);

    // propose while paused must fail
    let another = Address::generate(&env);
    assert!(client.try_propose_admin(&another).is_err());

    // accept while paused must fail
    assert!(client.try_accept_admin().is_err());

    // admin is unchanged
    assert_eq!(client.get_admin(), admin);
    assert_eq!(client.get_pending_admin(), Some(new_admin));
}
