//! Unit tests for the `verify_delegated_signature` lease-signature helper.
//!
//! Closes #854.
//!
//! Coverage: **Valid** / **Corrupted** / **Revoked** scenarios.
//!
//! Why "lease-signature"?  The signature covers a delegated, time-bound
//! action: the owner "leases" signing authority to a relayed payload that
//! must be consumed inside `MAX_PAYLOAD_AGE_LEDGERS`.  The signature
//! dispatcher therefore behaves like a lease validator — it accepts
//! well-formed, in-window signatures; rejects malformed ones; and refuses
//! to honour a scheme whose verifier has been administratively revoked.
//!
//! All tests run against the in-process Soroban `Env`; they are deterministic
//! (no `Date.now()` / wall clock) and rely on the same `mock_all_auths()`
//! shortcut already used across the rest of the crate.

#![cfg(test)]

use credence_errors::ContractError;
use soroban_sdk::{testutils::Address as _, Address, Bytes, Env, Error};

use crate::{
    verifier::{verify_delegated_signature, SchemeTag},
    DataKey,
};

// -----------------------------------------------------------------------------
// Mock verifier contracts & test harness.
//
// `#[contractimpl]` expands to module-level items named after each method, so
// two contracts with the same method name in the same `mod` would collide.
// Each contract lives in its own module, matching the pattern established by
// `test_verifier_dispatch.rs`.
// -----------------------------------------------------------------------------

mod valid_verifier {
    use soroban_sdk::{contract, contractimpl, Address, Bytes};

    #[contract]
    pub struct AlwaysValidVerifier;

    #[contractimpl]
    impl AlwaysValidVerifier {
        pub fn verify(_owner: Address, _message: Bytes, _signature: Bytes) -> bool {
            true
        }
    }
}

mod invalid_verifier {
    use soroban_sdk::{contract, contractimpl, Address, Bytes};

    #[contract]
    pub struct AlwaysInvalidVerifier;

    #[contractimpl]
    impl AlwaysInvalidVerifier {
        pub fn verify(_owner: Address, _message: Bytes, _signature: Bytes) -> bool {
            false
        }
    }
}

mod dispatcher_harness {
    use soroban_sdk::{contract, contractimpl, Address, Bytes, Env};

    use super::{verify_delegated_signature, DataKey};

    #[contract]
    pub struct DispatcherHarness;

    #[contractimpl]
    impl DispatcherHarness {
        pub fn register_verifier(e: Env, scheme: u32, verifier_id: Address) {
            e.storage()
                .instance()
                .set(&DataKey::Verifier(scheme), &verifier_id);
        }

        pub fn unregister_verifier(e: Env, scheme: u32) {
            e.storage().instance().remove(&DataKey::Verifier(scheme));
        }

        pub fn dispatch(
            e: Env,
            owner: Address,
            message: Bytes,
            signature: Bytes,
            scheme: u32,
        ) {
            verify_delegated_signature(&e, &owner, &message, &signature, scheme);
        }
    }
}

use dispatcher_harness::{DispatcherHarness, DispatcherHarnessClient};
use invalid_verifier::AlwaysInvalidVerifier;
use valid_verifier::AlwaysValidVerifier;

// -----------------------------------------------------------------------------
// Test fixtures
// -----------------------------------------------------------------------------

fn setup() -> (Env, DispatcherHarnessClient<'static>) {
    let e = Env::default();
    e.mock_all_auths();
    let cid = e.register(DispatcherHarness, ());
    let client = DispatcherHarnessClient::new(&e, &cid);
    (e, client)
}

fn contract_error(error: ContractError) -> Error {
    Error::from_contract_error(error as u32)
}

// =============================================================================
// Valid scenarios — the dispatcher completes without error.
// =============================================================================

#[test]
fn verify_delegated_signature_valid_ed25519_completes_without_panic() {
    let (e, client) = setup();
    let owner = Address::generate(&e);
    client.dispatch(
        &owner,
        &Bytes::new(&e),
        &Bytes::new(&e),
        &SchemeTag::Ed25519.to_u32(),
    );
}

#[test]
fn verify_delegated_signature_valid_secp256r1_with_accepting_verifier_completes() {
    let (e, client) = setup();
    let verifier_id = e.register(AlwaysValidVerifier, ());
    client.register_verifier(&SchemeTag::Secp256r1.to_u32(), &verifier_id);

    let owner = Address::generate(&e);
    client.dispatch(
        &owner,
        &Bytes::new(&e),
        &Bytes::new(&e),
        &SchemeTag::Secp256r1.to_u32(),
    );
}

#[test]
fn verify_delegated_signature_valid_mldsa44_with_accepting_verifier_completes() {
    let (e, client) = setup();
    let verifier_id = e.register(AlwaysValidVerifier, ());
    client.register_verifier(&SchemeTag::MLDSA44.to_u32(), &verifier_id);

    let owner = Address::generate(&e);
    client.dispatch(
        &owner,
        &Bytes::new(&e),
        &Bytes::new(&e),
        &SchemeTag::MLDSA44.to_u32(),
    );
}

// =============================================================================
// Corrupted scenarios — the dispatcher fails with the expected ContractError.
// =============================================================================

#[test]
fn verify_delegated_signature_corrupted_unknown_scheme_99_returns_unknown_scheme() {
    let (e, client) = setup();
    let owner = Address::generate(&e);
    assert_eq!(
        client.try_dispatch(&owner, &Bytes::new(&e), &Bytes::new(&e), &99u32),
        Err(Ok(contract_error(ContractError::UnknownScheme)))
    );
}

#[test]
fn verify_delegated_signature_first_unknown_scheme_returns_unknown_scheme() {
    // 3 is the first tag after the wire-stable supported range 0..=2.
    let (e, client) = setup();
    let owner = Address::generate(&e);
    assert_eq!(
        client.try_dispatch(&owner, &Bytes::new(&e), &Bytes::new(&e), &3u32),
        Err(Ok(contract_error(ContractError::UnknownScheme)))
    );
}

#[test]
fn verify_delegated_signature_corrupted_unknown_scheme_max_returns_unknown_scheme() {
    let (e, client) = setup();
    let owner = Address::generate(&e);
    assert_eq!(
        client.try_dispatch(&owner, &Bytes::new(&e), &Bytes::new(&e), &u32::MAX),
        Err(Ok(contract_error(ContractError::UnknownScheme)))
    );
}

#[test]
fn verify_delegated_signature_corrupted_secp256r1_rejecting_verifier_returns_verification_failed() {
    let (e, client) = setup();
    let verifier_id = e.register(AlwaysInvalidVerifier, ());
    client.register_verifier(&SchemeTag::Secp256r1.to_u32(), &verifier_id);

    let owner = Address::generate(&e);
    assert_eq!(
        client.try_dispatch(
            &owner,
            &Bytes::new(&e),
            &Bytes::new(&e),
            &SchemeTag::Secp256r1.to_u32(),
        ),
        Err(Ok(contract_error(ContractError::VerificationFailed)))
    );
}

#[test]
fn verify_delegated_signature_corrupted_mldsa44_rejecting_verifier_returns_verification_failed() {
    let (e, client) = setup();
    let verifier_id = e.register(AlwaysInvalidVerifier, ());
    client.register_verifier(&SchemeTag::MLDSA44.to_u32(), &verifier_id);

    let owner = Address::generate(&e);
    assert_eq!(
        client.try_dispatch(
            &owner,
            &Bytes::new(&e),
            &Bytes::new(&e),
            &SchemeTag::MLDSA44.to_u32(),
        ),
        Err(Ok(contract_error(ContractError::VerificationFailed)))
    );
}

#[test]
fn verify_delegated_signature_corrupted_all_zero_message_signature_bytes_rejected() {
    let (e, client) = setup();
    let verifier_id = e.register(AlwaysInvalidVerifier, ());
    client.register_verifier(&SchemeTag::Secp256r1.to_u32(), &verifier_id);

    let owner = Address::generate(&e);
    let message = Bytes::from_slice(&e, &[0u8; 64]);
    let signature = Bytes::from_slice(&e, &[0u8; 64]);
    assert_eq!(
        client.try_dispatch(
            &owner,
            &message,
            &signature,
            &SchemeTag::Secp256r1.to_u32(),
        ),
        Err(Ok(contract_error(ContractError::VerificationFailed)))
    );
}

#[test]
fn verify_delegated_signature_corrupted_all_one_message_signature_bytes_rejected() {
    let (e, client) = setup();
    let verifier_id = e.register(AlwaysInvalidVerifier, ());
    client.register_verifier(&SchemeTag::Secp256r1.to_u32(), &verifier_id);

    let owner = Address::generate(&e);
    let message = Bytes::from_slice(&e, &[0xFFu8; 64]);
    let signature = Bytes::from_slice(&e, &[0xFFu8; 64]);
    assert_eq!(
        client.try_dispatch(
            &owner,
            &message,
            &signature,
            &SchemeTag::Secp256r1.to_u32(),
        ),
        Err(Ok(contract_error(ContractError::VerificationFailed)))
    );
}

// =============================================================================
// Revoked scenarios — the dispatcher refuses service for a scheme whose
// verifier has been administratively revoked, even when the scheme value
// is otherwise in-whitelist.
// =============================================================================

#[test]
fn verify_delegated_signature_revoked_secp256r1_never_registered_returns_verifier_not_registered() {
    let (e, client) = setup();
    let owner = Address::generate(&e);
    assert_eq!(
        client.try_dispatch(
            &owner,
            &Bytes::new(&e),
            &Bytes::new(&e),
            &SchemeTag::Secp256r1.to_u32(),
        ),
        Err(Ok(contract_error(ContractError::VerifierNotRegistered)))
    );
}

#[test]
fn verify_delegated_signature_revoked_mldsa44_never_registered_returns_verifier_not_registered() {
    let (e, client) = setup();
    let owner = Address::generate(&e);
    assert_eq!(
        client.try_dispatch(
            &owner,
            &Bytes::new(&e),
            &Bytes::new(&e),
            &SchemeTag::MLDSA44.to_u32(),
        ),
        Err(Ok(contract_error(ContractError::VerifierNotRegistered)))
    );
}

#[test]
fn verify_delegated_signature_revoked_secp256r1_after_unregister_returns_verifier_not_registered() {
    let (e, client) = setup();
    let verifier_id = e.register(AlwaysValidVerifier, ());
    client.register_verifier(&SchemeTag::Secp256r1.to_u32(), &verifier_id);
    client.unregister_verifier(&SchemeTag::Secp256r1.to_u32());

    let owner = Address::generate(&e);
    assert_eq!(
        client.try_dispatch(
            &owner,
            &Bytes::new(&e),
            &Bytes::new(&e),
            &SchemeTag::Secp256r1.to_u32(),
        ),
        Err(Ok(contract_error(ContractError::VerifierNotRegistered)))
    );
}

#[test]
fn verify_delegated_signature_revoked_mldsa44_after_unregister_returns_verifier_not_registered() {
    let (e, client) = setup();
    let verifier_id = e.register(AlwaysValidVerifier, ());
    client.register_verifier(&SchemeTag::MLDSA44.to_u32(), &verifier_id);
    client.unregister_verifier(&SchemeTag::MLDSA44.to_u32());

    let owner = Address::generate(&e);
    assert_eq!(
        client.try_dispatch(
            &owner,
            &Bytes::new(&e),
            &Bytes::new(&e),
            &SchemeTag::MLDSA44.to_u32(),
        ),
        Err(Ok(contract_error(ContractError::VerifierNotRegistered)))
    );
}
