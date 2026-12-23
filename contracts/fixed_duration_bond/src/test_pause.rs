//! Emergency pause tests.
//!
//! Policy: `create_bond`, `withdraw_early` and `collect_fees` reject while
//! paused; `withdraw` stays open so owners can always exit matured bonds.

use super::*;
use soroban_sdk::testutils::{Address as _, Events as _, Ledger as _, MockAuth, MockAuthInvoke};
use soroban_sdk::{vec, IntoVal};

const DURATION: u64 = 86_400;
const AMOUNT: i128 = 1_000;

struct Setup<'a> {
    e: Env,
    admin: Address,
    token: token::Client<'a>,
    client: FixedDurationBondClient<'a>,
}

/// Contract with a 1% creation fee and a 10% early-exit penalty.
fn setup<'a>() -> Setup<'a> {
    let e = Env::default();
    e.mock_all_auths();

    let client = FixedDurationBondClient::new(&e, &e.register(FixedDurationBond, ()));
    let token = token::Client::new(&e, &e.register(MockStellarAsset, ()));
    let admin = Address::generate(&e);
    let treasury = Address::generate(&e);

    client.initialize(&admin, &token.address);
    client.set_fee_config(&admin, &treasury, &100_u32);
    client.set_penalty_config(&admin, &treasury, &1_000_u32);

    Setup {
        e,
        admin,
        token,
        client,
    }
}

#[test]
fn pause_and_unpause_toggle_state() {
    let s = setup();
    assert!(!s.client.is_paused());
    s.client.pause(&s.admin);
    assert!(s.client.is_paused());
    s.client.unpause(&s.admin);
    assert!(!s.client.is_paused());
}

#[test]
fn pause_blocks_create_bond() {
    let s = setup();
    let owner = Address::generate(&s.e);
    s.client.pause(&s.admin);
    assert_eq!(
        s.client.try_create_bond(&owner, &AMOUNT, &DURATION),
        Err(Ok(ContractError::ContractPaused.into()))
    );

    s.client.unpause(&s.admin);
    assert!(s.client.create_bond(&owner, &AMOUNT, &DURATION).active);
}

#[test]
fn pause_blocks_withdraw_early() {
    let s = setup();
    let owner = Address::generate(&s.e);
    let bond = s.client.create_bond(&owner, &AMOUNT, &DURATION);
    s.client.pause(&s.admin);
    assert_eq!(
        s.client.try_withdraw_early(&owner),
        Err(Ok(ContractError::ContractPaused.into()))
    );
    assert_eq!(s.client.get_bond(&owner), bond);

    s.client.unpause(&s.admin);
    assert!(!s.client.withdraw_early(&owner).active);
}

#[test]
fn pause_blocks_collect_fees() {
    let s = setup();
    let owner = Address::generate(&s.e);
    s.client.create_bond(&owner, &AMOUNT, &DURATION);
    s.client.pause(&s.admin);
    assert_eq!(
        s.client.try_collect_fees(&s.admin, &s.admin),
        Err(Ok(ContractError::ContractPaused.into()))
    );

    // Accrued fees survive the rejected call.
    s.client.unpause(&s.admin);
    assert_eq!(s.client.collect_fees(&s.admin, &s.admin), 10);
}

#[test]
fn pause_allows_withdraw_of_matured_bond() {
    let s = setup();
    let owner = Address::generate(&s.e);
    let bond = s.client.create_bond(&owner, &AMOUNT, &DURATION);
    s.client.pause(&s.admin);

    // The lock period is still enforced while paused.
    assert_eq!(
        s.client.try_withdraw(&owner),
        Err(Ok(ContractError::LockupNotExpired.into()))
    );

    s.e.ledger().with_mut(|li| li.timestamp = bond.bond_expiry);
    let before = s.token.balance(&owner);
    s.client.withdraw(&owner);
    assert_eq!(s.token.balance(&owner) - before, bond.amount);
    assert!(s.client.is_paused());
}

#[test]
fn pause_and_unpause_reject_non_admin() {
    let s = setup();
    let other = Address::generate(&s.e);
    assert_eq!(
        s.client.try_pause(&other),
        Err(Ok(ContractError::NotAdmin.into()))
    );
    assert!(!s.client.is_paused());

    s.client.pause(&s.admin);
    assert_eq!(
        s.client.try_unpause(&other),
        Err(Ok(ContractError::NotAdmin.into()))
    );
    assert!(s.client.is_paused());
}

/// Naming the admin is not enough: the admin must have authorized the call.
#[test]
fn pause_requires_admin_signature() {
    let s = setup();
    let other = Address::generate(&s.e);
    s.e.mock_auths(&[MockAuth {
        address: &other,
        invoke: &MockAuthInvoke {
            contract: &s.client.address,
            fn_name: "pause",
            args: (&s.admin,).into_val(&s.e),
            sub_invokes: &[],
        },
    }]);
    assert!(s.client.try_pause(&s.admin).is_err());
    assert!(!s.client.is_paused());
}

/// Each transition emits one event; repeated calls succeed and emit nothing.
#[test]
fn pause_and_unpause_are_idempotent_and_emit_once() {
    let s = setup();
    let expected = |name: &str| {
        vec![
            &s.e,
            (
                s.client.address.clone(),
                (Symbol::new(&s.e, name),).into_val(&s.e),
                s.admin.into_val(&s.e),
            ),
        ]
    };
    // `events().all()` holds only the events of the most recent call.
    s.client.pause(&s.admin);
    assert_eq!(s.e.events().all(), expected("paused"));
    s.client.pause(&s.admin);
    assert_eq!(s.e.events().all().len(), 0);
    assert!(s.client.is_paused());

    s.client.unpause(&s.admin);
    assert_eq!(s.e.events().all(), expected("unpaused"));
    s.client.unpause(&s.admin);
    assert_eq!(s.e.events().all().len(), 0);
    assert!(!s.client.is_paused());
}
