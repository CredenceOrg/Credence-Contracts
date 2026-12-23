//! Integration tests for the multi-scheme verifier dispatch.
//!
//! Covers: registered valid/invalid verifier, unregistered scheme,
//! unknown scheme, Ed25519 unaffected, re-registration overwrites.
#![cfg(test)]

use soroban_sdk::{testutils::Address as _, Address, Bytes, Env, String};

use crate::{
    domain::{self, DelegatedActionPayload, DomainTag},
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

mod digest_bound_verifier {
    use soroban_sdk::{contract, contractimpl, Address, Bytes, Env, Symbol};

    #[contract]
    pub struct DigestBoundVerifier;

    #[contractimpl]
    impl DigestBoundVerifier {
        pub fn set_expected(e: Env, message: Bytes, signature: Bytes) {
            e.storage()
                .instance()
                .set(&Symbol::new(&e, "message"), &message);
            e.storage()
                .instance()
                .set(&Symbol::new(&e, "signature"), &signature);
        }

        pub fn verify(e: Env, _owner: Address, message: Bytes, signature: Bytes) -> bool {
            let expected_message: Option<Bytes> =
                e.storage().instance().get(&Symbol::new(&e, "message"));
            let expected_signature: Option<Bytes> =
                e.storage().instance().get(&Symbol::new(&e, "signature"));
            message.len() == 32
                && expected_message == Some(message)
                && expected_signature == Some(signature)
        }
    }
}

use digest_bound_verifier::{DigestBoundVerifier, DigestBoundVerifierClient};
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

fn register_digest_verifier(e: &Env, digest: &Bytes, signature: &Bytes) -> Address {
    let verifier = e.register(DigestBoundVerifier, ());
    DigestBoundVerifierClient::new(e, &verifier).set_expected(digest, signature);
    verifier
}

fn make_payload(
    e: &Env,
    owner: &Address,
    target: &Address,
    contract_id: &Address,
    nonce: u64,
    scheme: u32,
) -> DelegatedActionPayload {
    make_payload_for_domain(
        e,
        DomainTag::Delegate,
        owner,
        target,
        contract_id,
        nonce,
        scheme,
    )
}

fn make_payload_for_domain(
    e: &Env,
    domain: DomainTag,
    owner: &Address,
    target: &Address,
    contract_id: &Address,
    nonce: u64,
    scheme: u32,
) -> DelegatedActionPayload {
    DelegatedActionPayload {
        domain,
        owner: owner.clone(),
        target: target.clone(),
        contract_id: contract_id.clone(),
        nonce,
        scheme,
        ledger_number: e.ledger().sequence(),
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
        &Bytes::new(&e),
    );
}

#[test]
fn test_ed25519_still_requires_soroban_auth() {
    let (e, client, _) = setup();
    let (owner, delegate) = (Address::generate(&e), Address::generate(&e));
    let payload = make_payload(
        &e,
        &owner,
        &delegate,
        &client.address,
        0,
        SchemeTag::Ed25519.to_u32(),
    );
    e.mock_auths(&[]);

    let result = client.try_execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry(&e),
        &payload,
        &Bytes::new(&e),
    );
    assert!(
        result.is_err(),
        "Ed25519 remains authorized by Soroban auth"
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
        &Bytes::from_slice(&e, &[1]),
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
        &Bytes::from_slice(&e, &[1]),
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
        &Bytes::from_slice(&e, &[1]),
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
        &Bytes::from_slice(&e, &[1]),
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
        &Bytes::from_slice(&e, &[1]),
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
        &Bytes::from_slice(&e, &[1]),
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
        &Bytes::from_slice(&e, &[1]),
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
        &Bytes::from_slice(&e, &[1]),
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
        &Bytes::from_slice(&e, &[1]),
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
        &Bytes::from_slice(&e, &[1]),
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
        &Bytes::from_slice(&e, &[1]),
    );

    assert_eq!(client.get_nonce(&owner), 1);
    assert!(client.is_valid_delegate(&owner, &delegate, &DelegationType::Management));
}

#[test]
fn test_digest_signature_dispatch_binds_payload_and_replay_nonce() {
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
    let digest =
        domain::delegated_action_digest(&e, &payload, &DelegationType::Management, Some(expiry));
    let signature = Bytes::from_slice(&e, &[0x5a; 64]);
    let verifier = register_digest_verifier(&e, &digest, &signature);
    client.register_verifier(&admin, &SchemeTag::Secp256r1.to_u32(), &verifier);
    e.mock_auths(&[]);
    client.execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry,
        &payload,
        &signature,
    );
    assert_eq!(client.get_nonce(&owner), 1);

    let mut replay = payload.clone();
    replay.nonce = 1;
    let result = client.try_execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry,
        &replay,
        &signature,
    );
    assert!(
        result.is_err(),
        "a signature for nonce 0 must not verify nonce 1"
    );
    assert_eq!(client.get_nonce(&owner), 1);
}

#[test]
fn test_digest_signature_rejects_tampered_target() {
    let (e, client, admin) = setup();
    let (owner, target, tampered_target) = (
        Address::generate(&e),
        Address::generate(&e),
        Address::generate(&e),
    );
    let expiry = expiry(&e);

    let payload = make_payload(
        &e,
        &owner,
        &target,
        &client.address,
        0,
        SchemeTag::Secp256r1.to_u32(),
    );
    let digest =
        domain::delegated_action_digest(&e, &payload, &DelegationType::Management, Some(expiry));
    let signature = Bytes::from_slice(&e, &[0x5a; 64]);
    let verifier = register_digest_verifier(&e, &digest, &signature);
    client.register_verifier(&admin, &SchemeTag::Secp256r1.to_u32(), &verifier);
    let mut tampered = payload;
    tampered.target = tampered_target.clone();

    let result = client.try_execute_delegated_delegate(
        &owner,
        &tampered_target,
        &DelegationType::Management,
        &expiry,
        &tampered,
        &signature,
    );
    assert!(result.is_err(), "a signature for another target must fail");
    assert_eq!(client.get_nonce(&owner), 0);
}

#[test]
fn test_digest_signature_rejects_tampered_contract_id() {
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
    let digest =
        domain::delegated_action_digest(&e, &payload, &DelegationType::Management, Some(expiry));
    let signature = Bytes::from_slice(&e, &[0x5a; 64]);
    let verifier = register_digest_verifier(&e, &digest, &signature);
    client.register_verifier(&admin, &SchemeTag::Secp256r1.to_u32(), &verifier);
    let mut tampered = payload;
    tampered.contract_id = Address::generate(&e);

    let result = client.try_execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry,
        &tampered,
        &signature,
    );
    assert!(
        result.is_err(),
        "a signature for another contract must fail"
    );
    assert_eq!(client.get_nonce(&owner), 0);
}

#[test]
fn test_non_ed25519_rejects_empty_signature() {
    let (e, client, admin) = setup();
    let (owner, delegate) = (Address::generate(&e), Address::generate(&e));
    let verifier = e.register(AlwaysValidVerifier, ());
    client.register_verifier(&admin, &SchemeTag::Secp256r1.to_u32(), &verifier);
    let payload = make_payload(
        &e,
        &owner,
        &delegate,
        &client.address,
        0,
        SchemeTag::Secp256r1.to_u32(),
    );

    let result = client.try_execute_delegated_delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expiry(&e),
        &payload,
        &Bytes::new(&e),
    );
    assert!(
        result.is_err(),
        "empty non-Ed25519 signatures must be rejected"
    );
    assert_eq!(client.get_nonce(&owner), 0);
}

#[test]
#[should_panic(expected = "Error(Contract, #507)")]
fn test_non_ed25519_empty_signature_uses_verification_failed() {
    let (e, client, admin) = setup();
    let (owner, delegate) = (Address::generate(&e), Address::generate(&e));
    let verifier = e.register(AlwaysValidVerifier, ());
    client.register_verifier(&admin, &SchemeTag::Secp256r1.to_u32(), &verifier);
    let payload = make_payload(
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
        &payload,
        &Bytes::new(&e),
    );
}

#[test]
fn test_revoke_entrypoints_dispatch_digest_and_signature() {
    let (e, client, admin) = setup();
    let (owner, delegate) = (Address::generate(&e), Address::generate(&e));
    let expiry = expiry(&e);

    client.delegate(&owner, &delegate, &DelegationType::Management, &expiry, &0);
    let revoke_payload = make_payload_for_domain(
        &e,
        DomainTag::RevokeDelegation,
        &owner,
        &delegate,
        &client.address,
        1,
        SchemeTag::Secp256r1.to_u32(),
    );
    let revoke_digest =
        domain::delegated_action_digest(&e, &revoke_payload, &DelegationType::Management, None);
    let revoke_signature = Bytes::from_slice(&e, &[0x5a; 64]);
    let secp_verifier = register_digest_verifier(&e, &revoke_digest, &revoke_signature);
    client.register_verifier(&admin, &SchemeTag::Secp256r1.to_u32(), &secp_verifier);
    client.execute_delegated_revoke(
        &owner,
        &delegate,
        &DelegationType::Management,
        &revoke_payload,
        &revoke_signature,
    );
    assert!(!client.is_valid_delegate(&owner, &delegate, &DelegationType::Management));

    let attester = Address::generate(&e);
    let subject = Address::generate(&e);
    client.delegate(
        &attester,
        &subject,
        &DelegationType::Attestation,
        &expiry,
        &0,
    );
    let revoke_attestation_payload = make_payload_for_domain(
        &e,
        DomainTag::RevokeAttestation,
        &attester,
        &subject,
        &client.address,
        1,
        SchemeTag::MLDSA44.to_u32(),
    );
    let revoke_attestation_digest = domain::delegated_action_digest(
        &e,
        &revoke_attestation_payload,
        &DelegationType::Attestation,
        None,
    );
    let revoke_attestation_signature = Bytes::from_slice(&e, &[0x6b; 64]);
    let mldsa_verifier = register_digest_verifier(
        &e,
        &revoke_attestation_digest,
        &revoke_attestation_signature,
    );
    client.register_verifier(&admin, &SchemeTag::MLDSA44.to_u32(), &mldsa_verifier);
    client.execute_delegated_revoke_attest(
        &attester,
        &subject,
        &revoke_attestation_payload,
        &revoke_attestation_signature,
    );
    assert!(!client.is_valid_delegate(&attester, &subject, &DelegationType::Attestation));
}
