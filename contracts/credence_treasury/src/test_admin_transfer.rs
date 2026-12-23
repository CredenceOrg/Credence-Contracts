#![cfg(test)]

//! Tests for the two-step treasury admin transfer: propose → accept / cancel.

use crate::treasury::*;
use crate::CredenceTreasury;
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, Env};

fn setup(env: &Env) -> (CredenceTreasuryClient<'_>, Address, Address) {
    env.mock_all_auths();
    let contract_id = env.register(CredenceTreasury, ());
    let client = CredenceTreasuryClient::new(env, &contract_id);
    let admin = Address::generate(env);
    let token = Address::generate(env);
    client.initialize(&admin, &token);
    (client, admin, token)
}

// ---------------------------------------------------------------------------
// propose / accept
// ---------------------------------------------------------------------------

#[test]
fn test_propose_and_accept_admin() {
    let env = Env::default();
    let (client, admin, _) = setup(&env);
    let new_admin = Address::generate(&env);

    // propose_admin records the pending admin
    client.propose_admin(&new_admin);
    assert_eq!(client.get_pending_admin(), Some(new_admin.clone()));

    // current admin is unchanged until accept
    assert_eq!(client.get_admin(), admin);

    // new_admin accepts
    client.accept_admin(&new_admin);
    assert_eq!(client.get_admin(), new_admin);
    assert_eq!(client.get_pending_admin(), None);
}

#[test]
fn test_wrong_acceptor_rejected() {
    let env = Env::default();
    let (client, _, _) = setup(&env);
    let new_admin = Address::generate(&env);
    let rogue = Address::generate(&env);

    client.propose_admin(&new_admin);

    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.accept_admin(&rogue);
    }));
    assert!(res.is_err(), "wrong acceptor must be rejected");

    // pending admin is still set
    assert_eq!(client.get_pending_admin(), Some(new_admin));
}

#[test]
fn test_accept_without_proposal_rejected() {
    let env = Env::default();
    let (client, _, _) = setup(&env);
    let addr = Address::generate(&env);

    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.accept_admin(&addr);
    }));
    assert!(res.is_err(), "accept with no pending proposal must panic");
}

// ---------------------------------------------------------------------------
// cancel
// ---------------------------------------------------------------------------

#[test]
fn test_cancel_admin_proposal() {
    let env = Env::default();
    let (client, admin, _) = setup(&env);
    let new_admin = Address::generate(&env);

    client.propose_admin(&new_admin);
    assert!(client.get_pending_admin().is_some());

    client.cancel_admin_proposal();
    assert_eq!(client.get_pending_admin(), None);
    // current admin is unchanged
    assert_eq!(client.get_admin(), admin);
}

#[test]
fn test_cancel_without_proposal_rejected() {
    let env = Env::default();
    let (client, _, _) = setup(&env);

    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.cancel_admin_proposal();
    }));
    assert!(res.is_err(), "cancel with no pending proposal must panic");
}

// ---------------------------------------------------------------------------
// re-propose
// ---------------------------------------------------------------------------

#[test]
fn test_re_propose_overwrites_pending() {
    let env = Env::default();
    let (client, _, _) = setup(&env);
    let first = Address::generate(&env);
    let second = Address::generate(&env);

    client.propose_admin(&first);
    assert_eq!(client.get_pending_admin(), Some(first.clone()));

    // proposing a second time replaces the pending admin
    client.propose_admin(&second);
    assert_eq!(client.get_pending_admin(), Some(second.clone()));

    // first can no longer accept
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.accept_admin(&first);
    }));
    assert!(res.is_err(), "first (overwritten) pending admin must be rejected");
}

// ---------------------------------------------------------------------------
// old admin retains power until accept
// ---------------------------------------------------------------------------

#[test]
fn test_old_admin_keeps_power_before_accept() {
    let env = Env::default();
    let (client, admin, _) = setup(&env);
    let new_admin = Address::generate(&env);

    client.propose_admin(&new_admin);

    // old admin can still perform admin actions (e.g. set_min_liquidity)
    client.set_min_liquidity(&admin, &500_i128);
    assert_eq!(client.get_min_liquidity(), 500);
}

#[test]
fn test_old_admin_loses_power_after_accept() {
    let env = Env::default();
    let (client, admin, _) = setup(&env);
    let new_admin = Address::generate(&env);

    client.propose_admin(&new_admin);
    client.accept_admin(&new_admin);

    // old admin can no longer perform admin actions
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.set_min_liquidity(&admin, &999_i128);
    }));
    assert!(res.is_err(), "old admin must lose privileges after accept");
}

// ---------------------------------------------------------------------------
// propose_admin guards: AdminUnchanged and InvalidAdminAddress
// ---------------------------------------------------------------------------

#[test]
fn test_propose_same_admin_rejected() {
    let env = Env::default();
    let (client, admin, _) = setup(&env);

    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.propose_admin(&admin);
    }));
    assert!(res.is_err(), "proposing current admin as new admin must panic");
}

// ---------------------------------------------------------------------------
// transfer_admin is an alias for propose_admin
// ---------------------------------------------------------------------------

#[test]
fn test_transfer_admin_routes_through_propose() {
    let env = Env::default();
    let (client, admin, _) = setup(&env);
    let new_admin = Address::generate(&env);

    // transfer_admin should not complete the transfer on its own
    client.transfer_admin(&new_admin);
    // admin is still the old one
    assert_eq!(client.get_admin(), admin);
    // pending is set
    assert_eq!(client.get_pending_admin(), Some(new_admin.clone()));
    // accept completes it
    client.accept_admin(&new_admin);
    assert_eq!(client.get_admin(), new_admin);
}
