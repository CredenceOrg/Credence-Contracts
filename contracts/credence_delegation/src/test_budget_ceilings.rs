//! Per-entrypoint resource-budget ceiling tests for `CredenceDelegation`.
//!
//! Each test exercises one write-path entrypoint, resets the Soroban budget
//! snapshot immediately before the call, then asserts that the recorded CPU
//! and memory costs fall within the pre-defined ceiling from
//! [`test_budget_helper::budget_ceilings`].
//!
//! See `docs/budget-ceilings.md` for the full ceiling table and the
//! methodology used to derive the values.
//!
//! # Running
//!
//! ```sh
//! cargo test -p credence_delegation budget
//! cargo test -p credence_delegation --locked budget
//! ```
//!
//! # How ceilings are enforced
//!
//! Every test calls [`assert_budget_under`] after the target entrypoint. If a
//! future change (new storage key, extra event, heavier cryptography) inflates
//! the cost beyond the ceiling, the test panics with a message containing
//! `"budget ceiling EXCEEDED"`, making the regression immediately actionable
//! in CI.

#![cfg(test)]
extern crate std;

use crate::{
    domain::{DelegatedActionPayload, DomainTag},
    test_budget_helper::{assert_budget_under, budget_ceilings, BudgetCeiling},
    verifier::SchemeTag,
    CredenceDelegation, CredenceDelegationClient, DelegationType, SIGNATURE_DOMAIN,
};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, Env, String,
};

// ---------------------------------------------------------------------------
// Internal setup helpers
// ---------------------------------------------------------------------------

/// Deploy and initialize a fresh `CredenceDelegation` contract with mocked auths.
fn setup(e: &Env) -> (CredenceDelegationClient<'_>, Address, Address) {
    e.mock_all_auths();
    let contract_id = e.register(CredenceDelegation, ());
    let client = CredenceDelegationClient::new(e, &contract_id);
    let admin = Address::generate(e);
    client.initialize(&admin);
    (client, admin, contract_id)
}

/// Build a valid Ed25519 `DelegatedActionPayload` for the given parameters.
fn make_payload(
    e: &Env,
    domain: DomainTag,
    owner: &Address,
    target: &Address,
    contract_id: &Address,
    nonce: u64,
) -> DelegatedActionPayload {
    DelegatedActionPayload {
        domain,
        owner: owner.clone(),
        target: target.clone(),
        contract_id: contract_id.clone(),
        nonce,
        scheme: SchemeTag::Ed25519.to_u32(),
        ledger_number: e.ledger().sequence(),
        signature_domain: String::from_str(e, SIGNATURE_DOMAIN),
    }
}

/// Advance the ledger timestamp by `seconds`.
fn advance_time(e: &Env, seconds: u64) {
    e.ledger().with_mut(|li| {
        li.timestamp = li.timestamp.saturating_add(seconds);
    });
}

// ---------------------------------------------------------------------------
// delegate
// ---------------------------------------------------------------------------

/// Budget ceiling: `delegate` – create a standard delegation.
#[test]
fn budget_delegate() {
    let e = Env::default();
    let (client, _admin, _contract_id) = setup(&e);
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);
    let expires_at = e.ledger().timestamp() + 86_400;

    e.cost_estimate().budget().reset_default();
    client.delegate(
        &owner,
        &delegate,
        &DelegationType::Attestation,
        &expires_at,
        &0_u64,
    );
    assert_budget_under(&e, budget_ceilings::DELEGATE);
}

// ---------------------------------------------------------------------------
// revoke_delegation
// ---------------------------------------------------------------------------

/// Budget ceiling: `revoke_delegation` – revoke an active delegation.
#[test]
fn budget_revoke_delegation() {
    let e = Env::default();
    let (client, _admin, _contract_id) = setup(&e);
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);
    let expires_at = e.ledger().timestamp() + 86_400;
    client.delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expires_at,
        &0_u64,
    );

    e.cost_estimate().budget().reset_default();
    client.revoke_delegation(&owner, &delegate, &DelegationType::Management, &1_u64);
    assert_budget_under(&e, budget_ceilings::REVOKE_DELEGATION);
}

// ---------------------------------------------------------------------------
// revoke_attestation
// ---------------------------------------------------------------------------

/// Budget ceiling: `revoke_attestation` – revoke an active attestation delegation.
#[test]
fn budget_revoke_attestation() {
    let e = Env::default();
    let (client, _admin, _contract_id) = setup(&e);
    let attester = Address::generate(&e);
    let subject = Address::generate(&e);
    let expires_at = e.ledger().timestamp() + 86_400;
    client.delegate(
        &attester,
        &subject,
        &DelegationType::Attestation,
        &expires_at,
        &0_u64,
    );

    e.cost_estimate().budget().reset_default();
    client.revoke_attestation(&attester, &subject, &1_u64);
    assert_budget_under(&e, budget_ceilings::REVOKE_ATTESTATION);
}

// ---------------------------------------------------------------------------
// execute_delegated_delegate
// ---------------------------------------------------------------------------

/// Budget ceiling: `execute_delegated_delegate` – relayer-submitted delegation.
#[test]
fn budget_execute_delegated_delegate() {
    let e = Env::default();
    let (client, _admin, contract_id) = setup(&e);
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);
    let expires_at = e.ledger().timestamp() + 86_400;
    let payload = make_payload(
        &e,
        DomainTag::Delegate,
        &owner,
        &delegate,
        &contract_id,
        0_u64,
    );

    e.cost_estimate().budget().reset_default();
    client.execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Attestation,
        &expires_at,
        &payload,
    );
    assert_budget_under(&e, budget_ceilings::EXECUTE_DELEGATED_DELEGATE);
}

// ---------------------------------------------------------------------------
// execute_delegated_revoke
// ---------------------------------------------------------------------------

/// Budget ceiling: `execute_delegated_revoke` – relayer-submitted revocation.
#[test]
fn budget_execute_delegated_revoke() {
    let e = Env::default();
    let (client, _admin, contract_id) = setup(&e);
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);
    let expires_at = e.ledger().timestamp() + 86_400;
    client.delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expires_at,
        &0_u64,
    );
    let payload = make_payload(
        &e,
        DomainTag::RevokeDelegation,
        &owner,
        &delegate,
        &contract_id,
        1_u64,
    );

    e.cost_estimate().budget().reset_default();
    client.execute_delegated_revoke(
        &owner,
        &delegate,
        &DelegationType::Management,
        &payload,
    );
    assert_budget_under(&e, budget_ceilings::EXECUTE_DELEGATED_REVOKE);
}

// ---------------------------------------------------------------------------
// invalidate_nonce_range
// ---------------------------------------------------------------------------

/// Budget ceiling: `invalidate_nonce_range` – advance nonce stream by a bounded span.
#[test]
fn budget_invalidate_nonce_range() {
    let e = Env::default();
    let (client, _admin, _contract_id) = setup(&e);
    let identity = Address::generate(&e);

    e.cost_estimate().budget().reset_default();
    client.invalidate_nonce_range(&identity, &1_000_u64);
    assert_budget_under(&e, budget_ceilings::INVALIDATE_NONCE_RANGE);
}

// ---------------------------------------------------------------------------
// cleanup_expired
// ---------------------------------------------------------------------------

/// Budget ceiling: `cleanup_expired` – permissionless removal of an expired delegation.
#[test]
fn budget_cleanup_expired() {
    let e = Env::default();
    e.ledger().with_mut(|li| li.timestamp = 0);
    let (client, _admin, _contract_id) = setup(&e);
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);
    client.delegate(
        &owner,
        &delegate,
        &DelegationType::Attestation,
        &86_400_u64,
        &0_u64,
    );
    advance_time(&e, 86_401);

    e.cost_estimate().budget().reset_default();
    client.cleanup_expired(&owner, &delegate, &DelegationType::Attestation);
    assert_budget_under(&e, budget_ceilings::CLEANUP_EXPIRED);
}

// ---------------------------------------------------------------------------
// register_verifier
// ---------------------------------------------------------------------------

/// Budget ceiling: `register_verifier` – admin registers a verifier for a scheme.
#[test]
fn budget_register_verifier() {
    let e = Env::default();
    let (client, admin, _contract_id) = setup(&e);
    let verifier_id = Address::generate(&e);

    e.cost_estimate().budget().reset_default();
    client.register_verifier(&admin, &SchemeTag::Secp256r1.to_u32(), &verifier_id);
    assert_budget_under(&e, budget_ceilings::REGISTER_VERIFIER);
}

// ---------------------------------------------------------------------------
// Regression guard (deliberately exceeds ceiling — runs by default)
// ---------------------------------------------------------------------------

/// Regression guard: a deliberately tight ceiling (1 CPU unit, 1 mem byte)
/// must be exceeded by any real entrypoint call, proving that
/// `assert_budget_under` actually catches violations.
///
/// This test is **expected to panic** and is therefore marked `#[ignore]`.
/// Run it manually to verify the assertion mechanism:
///
/// ```sh
/// cargo test -p credence_delegation budget_regression_guard_fails -- --ignored
/// ```
///
/// CI output should include a "budget ceiling EXCEEDED" message, confirming
/// the guard would fire on a real regression.
#[test]
#[should_panic(expected = "budget ceiling EXCEEDED")]
fn budget_regression_guard_fails() {
    let e = Env::default();
    let (client, _admin, _contract_id) = setup(&e);
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);
    let expires_at = e.ledger().timestamp() + 86_400;

    let absurdly_tight = BudgetCeiling {
        cpu_max: 1,
        mem_max: 1,
    };

    e.cost_estimate().budget().reset_default();
    client.delegate(
        &owner,
        &delegate,
        &DelegationType::Attestation,
        &expires_at,
        &0_u64,
    );
    assert_budget_under(&e, absurdly_tight);
}
