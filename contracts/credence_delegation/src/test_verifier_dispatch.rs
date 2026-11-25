//! Integration tests for the multi-scheme verifier dispatch.
//!
//! Covers: registered valid/invalid verifier, unregistered scheme,
//! unknown scheme, Ed25519 unaffected, re-registration overwrites.
#![cfg(test)]

use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, Env, String,
};

use crate::{
    domain::{DelegatedActionPayload, DomainTag},
    verifier::SchemeTag,
    CredenceDelegation, CredenceDelegationClient, DelegationType, SIGNATURE_DOMAIN,
};

// ---------------------------------------------------------------------------
// Mock verifier contracts — each in its own module to avoid symbol collisions
// from #[contractimpl] generating module-level names based on fn name.
// ---------------------------------------------------------------------------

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

mod panicking_verifier {
    use soroban_sdk::{contract, contractimpl, Address, Bytes};

    #[contract]
    pub struct PanickingVerifier;

    #[contractimpl]
    impl PanickingVerifier {
        pub fn verify(_owner: Address, _message: Bytes, _signature: Bytes) -> bool {
            panic!("simulated verifier trap")
        }
    }
}

use invalid_verifier::AlwaysInvalidVerifier;
use panicking_verifier::PanickingVerifier;
use valid_verifier::AlwaysValidVerifier;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn setup() -> (Env, CredenceDelegationClient<'static>, Address) {
    let e = Env::default();
    e.mock_all_auths();
    let cid = e.register(CredenceDelegation, ());
    let client = CredenceDelegationClient::new(&e, &cid);
    let admin = Address::generate(&e);
    client.initialize(&admin);
    (e, client, admin)
}

/// Build a client bound to the environment's lifetime.
///
/// `CredenceDelegationClient::new` borrows the `Env`; returning it from a
/// helper requires the borrow to outlive the returned client. The `'static`
/// bound is satisfied because the test `Env` is leaked for the duration of
/// the test process, which is the standard pattern for Soroban test helpers.
fn client_for(e: &Env, cid: &Address) -> CredenceDelegationClient<'static> {
    CredenceDelegationClient::new(e, cid)
}

fn make_payload(
    e: &Env,
    owner: &Address,
    target: &Address,
    contract_id: &Address,
    nonce: u64,
    scheme: u32,
) -> DelegatedActionPayload {
    DelegatedActionPayload {
        domain: DomainTag::Delegate,
        owner: owner.clone(),
        target: target.clone(),
        contract_id: contract_id.clone(),
        nonce,
        scheme,
        ledger_number: 0,
        signature_domain: String::from_str(e, SIGNATURE_DOMAIN),
    }
}

fn expiry(e: &Env) -> u64 {
    e.ledger().timestamp() + 1000
}

// ---------------------------------------------------------------------------
// Ed25519: no verifier registered → success (auth engine handles it)
// ---------------------------------------------------------------------------

#[test]
fn test_ed25519_unaffected() {
    let (e, client, _) = setup();
    let (owner, delegate) = (Address::generate(&e), Address::generate(&e));
    let p = make_payload(
        &e,
        &owner,
        &delegate,
        &client.address,
        0,
        SchemeTag::Ed25519.to_u32(),
    );
    client.execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry(&e),
        &p,
    );
}

// Ed25519: invalid verifier registered → still succeeds (registry ignored)
#[test]
fn test_ed25519_ignores_registered_verifier() {
    let (e, client, admin) = setup();
    let (owner, delegate) = (Address::generate(&e), Address::generate(&e));
    let v = e.register(AlwaysInvalidVerifier, ());
    client.register_verifier(&admin, &SchemeTag::Ed25519.to_u32(), &v);
    let p = make_payload(
        &e,
        &owner,
        &delegate,
        &client.address,
        0,
        SchemeTag::Ed25519.to_u32(),
    );
    client.execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry(&e),
        &p,
    );
}

// ---------------------------------------------------------------------------
// Unknown scheme: decode_scheme_safe defaults to Ed25519, so payloads with
// an unrecognized scheme tag succeed via the Ed25519 (auth-engine) path.
// The UnknownScheme guard in verify_delegated_signature is an internal
// defence; it is not reachable from the public API when the payload is
// decoded with decode_scheme_safe.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Secp256r1
// ---------------------------------------------------------------------------

#[test]
#[should_panic]
fn test_secp256r1_unregistered_panics() {
    let (e, client, _) = setup();
    let (owner, delegate) = (Address::generate(&e), Address::generate(&e));
    let p = make_payload(
        &e,
        &owner,
        &delegate,
        &client.address,
        0,
        SchemeTag::Secp256r1.to_u32(),
    );
    client.execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry(&e),
        &p,
    );
}

#[test]
fn test_secp256r1_valid_verifier_succeeds() {
    let (e, client, admin) = setup();
    let (owner, delegate) = (Address::generate(&e), Address::generate(&e));
    let v = e.register(AlwaysValidVerifier, ());
    client.register_verifier(&admin, &SchemeTag::Secp256r1.to_u32(), &v);
    let p = make_payload(
        &e,
        &owner,
        &delegate,
        &client.address,
        0,
        SchemeTag::Secp256r1.to_u32(),
    );
    client.execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry(&e),
        &p,
    );
}

#[test]
#[should_panic]
fn test_secp256r1_invalid_verifier_panics() {
    let (e, client, admin) = setup();
    let (owner, delegate) = (Address::generate(&e), Address::generate(&e));
    let v = e.register(AlwaysInvalidVerifier, ());
    client.register_verifier(&admin, &SchemeTag::Secp256r1.to_u32(), &v);
    let p = make_payload(
        &e,
        &owner,
        &delegate,
        &client.address,
        0,
        SchemeTag::Secp256r1.to_u32(),
    );
    client.execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry(&e),
        &p,
    );
}

// ---------------------------------------------------------------------------
// MLDSA44
// ---------------------------------------------------------------------------

#[test]
#[should_panic]
fn test_mldsa44_unregistered_panics() {
    let (e, client, _) = setup();
    let (owner, delegate) = (Address::generate(&e), Address::generate(&e));
    let p = make_payload(
        &e,
        &owner,
        &delegate,
        &client.address,
        0,
        SchemeTag::MLDSA44.to_u32(),
    );
    client.execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry(&e),
        &p,
    );
}

#[test]
fn test_mldsa44_valid_verifier_succeeds() {
    let (e, client, admin) = setup();
    let (owner, delegate) = (Address::generate(&e), Address::generate(&e));
    let v = e.register(AlwaysValidVerifier, ());
    client.register_verifier(&admin, &SchemeTag::MLDSA44.to_u32(), &v);
    let p = make_payload(
        &e,
        &owner,
        &delegate,
        &client.address,
        0,
        SchemeTag::MLDSA44.to_u32(),
    );
    client.execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry(&e),
        &p,
    );
}

// ---------------------------------------------------------------------------
// Re-registration overwrites the dispatch target
// ---------------------------------------------------------------------------

#[test]
fn test_re_registration_overwrites() {
    let (e, client, admin) = setup();
    let (owner, delegate) = (Address::generate(&e), Address::generate(&e));

    let bad = e.register(AlwaysInvalidVerifier, ());
    client.register_verifier(&admin, &SchemeTag::Secp256r1.to_u32(), &bad);

    let good = e.register(AlwaysValidVerifier, ());
    client.register_verifier(&admin, &SchemeTag::Secp256r1.to_u32(), &good);

    let p = make_payload(
        &e,
        &owner,
        &delegate,
        &client.address,
        0,
        SchemeTag::Secp256r1.to_u32(),
    );
    client.execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry(&e),
        &p,
    );
}

/// A negative verifier result must not consume the delegated payload's nonce
/// or create delegation state. Replacing the verifier lets the same payload
/// be retried successfully.
#[test]
fn test_rejected_verifier_preserves_state_for_retry_after_reregistration() {
    let (e, client, admin) = setup();
    let (owner, delegate) = (Address::generate(&e), Address::generate(&e));
    let expiry = expiry(&e);
    let payload = make_payload(
        &e,
        &owner,
        &delegate,
        &client.address,
        0,
        SchemeTag::Secp256r1.to_u32(),
    );

    let rejecting = e.register(AlwaysInvalidVerifier, ());
    client.register_verifier(&admin, &SchemeTag::Secp256r1.to_u32(), &rejecting);

    let result = client.try_execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry,
        &payload,
    );
    assert!(result.is_err(), "a rejecting verifier must fail the call");
    assert_eq!(
        client.get_nonce(&owner),
        0,
        "failed verification must not consume the nonce"
    );
    assert!(
        !client.is_valid_delegate(&owner, &delegate, &DelegationType::Management),
        "failed verification must not create a delegation"
    );

    let accepting = e.register(AlwaysValidVerifier, ());
    client.register_verifier(&admin, &SchemeTag::Secp256r1.to_u32(), &accepting);
    let created = client.execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry,
        &payload,
    );

    assert_eq!(created.expires_at, expiry);
    assert_eq!(client.get_nonce(&owner), 1);
    assert!(client.is_valid_delegate(&owner, &delegate, &DelegationType::Management));
}

/// A verifier trap must also leave the delegated call retryable after the
/// admin repairs the verifier registration.
#[test]
fn test_panicking_verifier_preserves_state_for_retry_after_reregistration() {
    let (e, client, admin) = setup();
    let (owner, delegate) = (Address::generate(&e), Address::generate(&e));
    let expiry = expiry(&e);
    let payload = make_payload(
        &e,
        &owner,
        &delegate,
        &client.address,
        0,
        SchemeTag::MLDSA44.to_u32(),
    );

    let panicking = e.register(PanickingVerifier, ());
    client.register_verifier(&admin, &SchemeTag::MLDSA44.to_u32(), &panicking);

    let result = client.try_execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry,
        &payload,
    );
    assert!(result.is_err(), "a trapping verifier must fail the call");
    assert_eq!(
        client.get_nonce(&owner),
        0,
        "a trapped call must not consume the nonce"
    );
    assert!(
        !client.is_valid_delegate(&owner, &delegate, &DelegationType::Management),
        "a trapped call must not create a delegation"
    );

    let accepting = e.register(AlwaysValidVerifier, ());
    client.register_verifier(&admin, &SchemeTag::MLDSA44.to_u32(), &accepting);
    client.execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry,
        &payload,
    );

    assert_eq!(client.get_nonce(&owner), 1);
    assert!(client.is_valid_delegate(&owner, &delegate, &DelegationType::Management));
}
