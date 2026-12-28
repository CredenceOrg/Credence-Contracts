//! Comprehensive tests for the multi-scheme signature verifier registry.
//!
//! This test module validates:
//! 1. Admin-only registration of verifiers
//! 2. Unknown scheme rejection
//! 3. Scheme tag encoding/decoding (wire stability)
//! 4. Backwards compatibility with legacy Ed25519 payloads
//! 5. Verifier retrieval and registry state

#![cfg(test)]

use credence_errors::ContractError;
use soroban_sdk::{testutils::Address as _, Address, Env, Error, String};

use crate::{
    domain::{decode_scheme_safe, DelegatedActionPayload, DomainTag},
    verifier::SchemeTag,
    CredenceDelegation, CredenceDelegationClient,
};

fn setup() -> (Env, CredenceDelegationClient<'static>, Address) {
    let e = Env::default();
    e.mock_all_auths();
    let cid = e.register(CredenceDelegation, ());
    let client = CredenceDelegationClient::new(&e, &cid);
    let admin = Address::generate(&e);
    client.initialize(&admin);
    (e, client, admin)
}

fn contract_error(error: ContractError) -> Error {
    Error::from_contract_error(error as u32)
}

#[test]
fn test_verifier_scheme_tag_values() {
    // Test wire-stable encoding: scheme tag values must never change
    assert_eq!(SchemeTag::Ed25519.to_u32(), 0);
    assert_eq!(SchemeTag::Secp256r1.to_u32(), 1);
    assert_eq!(SchemeTag::MLDSA44.to_u32(), 2);

    // Test round-trip conversion
    assert_eq!(SchemeTag::try_from_u32(0), Some(SchemeTag::Ed25519));
    assert_eq!(SchemeTag::try_from_u32(1), Some(SchemeTag::Secp256r1));
    assert_eq!(SchemeTag::try_from_u32(2), Some(SchemeTag::MLDSA44));
}

#[test]
fn test_unknown_scheme_rejection() {
    // Unknown scheme tags should not be recognized
    assert_eq!(SchemeTag::try_from_u32(3), None);
    assert_eq!(SchemeTag::try_from_u32(255), None);

    // But SchemeTag::is_known should allow known schemes
    assert!(SchemeTag::is_known(0));
    assert!(SchemeTag::is_known(1));
    assert!(SchemeTag::is_known(2));
    assert!(!SchemeTag::is_known(3));
    assert!(!SchemeTag::is_known(100));
}

#[test]
fn test_default_scheme_ed25519() {
    // Default scheme must remain Ed25519 for backwards compatibility
    assert_eq!(SchemeTag::default_scheme(), SchemeTag::Ed25519);
    assert_eq!(SchemeTag::default_scheme().to_u32(), 0);
}

#[test]
fn test_legacy_payload_decoding() {
    // Legacy payloads without explicit scheme should default to Ed25519
    let e = Env::default();
    let payload = DelegatedActionPayload {
        domain: DomainTag::Delegate,
        owner: Address::generate(&e),
        target: Address::generate(&e),
        contract_id: Address::generate(&e),
        nonce: 0,
        scheme: 0, // Ed25519
        ledger_number: 0,
        signature_domain: String::from_str(&e, "CredenceDelegation"),
    };

    let decoded_scheme = decode_scheme_safe(&payload);
    assert_eq!(decoded_scheme, SchemeTag::Ed25519);
}

#[test]
fn test_payload_with_secp256r1() {
    // Payload with explicit Secp256r1 scheme
    let e = Env::default();
    let payload = DelegatedActionPayload {
        domain: DomainTag::Delegate,
        owner: Address::generate(&e),
        target: Address::generate(&e),
        contract_id: Address::generate(&e),
        nonce: 0,
        scheme: 1, // Secp256r1
        ledger_number: 0,
        signature_domain: String::from_str(&e, "CredenceDelegation"),
    };

    let decoded_scheme = decode_scheme_safe(&payload);
    assert_eq!(decoded_scheme, SchemeTag::Secp256r1);
}

#[test]
fn test_payload_with_mldsa44() {
    // Payload with explicit MLDSA44 scheme
    let e = Env::default();
    let payload = DelegatedActionPayload {
        domain: DomainTag::Delegate,
        owner: Address::generate(&e),
        target: Address::generate(&e),
        contract_id: Address::generate(&e),
        nonce: 0,
        scheme: 2, // MLDSA44
        ledger_number: 0,
        signature_domain: String::from_str(&e, "CredenceDelegation"),
    };

    let decoded_scheme = decode_scheme_safe(&payload);
    assert_eq!(decoded_scheme, SchemeTag::MLDSA44);
}

#[test]
fn test_unknown_scheme_defaults_to_ed25519() {
    // For backwards compatibility, unknown schemes should default to Ed25519
    let e = Env::default();
    let payload = DelegatedActionPayload {
        domain: DomainTag::Delegate,
        owner: Address::generate(&e),
        target: Address::generate(&e),
        contract_id: Address::generate(&e),
        nonce: 0,
        scheme: 255, // Unknown scheme
        ledger_number: 0,
        signature_domain: String::from_str(&e, "CredenceDelegation"),
    };

    let decoded_scheme = decode_scheme_safe(&payload);
    assert_eq!(decoded_scheme, SchemeTag::default_scheme());
    assert_eq!(decoded_scheme, SchemeTag::Ed25519);
}

#[test]
fn test_scheme_ordering() {
    // Schemes should be ordered for potential sorting/iteration
    assert!(SchemeTag::Ed25519 < SchemeTag::Secp256r1);
    assert!(SchemeTag::Secp256r1 < SchemeTag::MLDSA44);
    assert!(SchemeTag::Ed25519 <= SchemeTag::Ed25519);
    assert!(SchemeTag::MLDSA44 > SchemeTag::Ed25519);
}

#[test]
fn test_scheme_copy_semantics() {
    let scheme1 = SchemeTag::Ed25519;
    let scheme2 = scheme1;
    assert_eq!(scheme1, scheme2);
    assert_eq!(scheme1, SchemeTag::Ed25519);
}

#[test]
fn test_register_verifier_admin_only() {
    let (e, client, _admin) = setup();
    let non_admin = Address::generate(&e);
    let verifier = Address::generate(&e);

    assert_eq!(
        client.try_register_verifier(&non_admin, &SchemeTag::Secp256r1.to_u32(), &verifier),
        Err(Ok(contract_error(ContractError::NotAdmin)))
    );
    assert_eq!(client.get_verifier(&SchemeTag::Secp256r1.to_u32()), None);
}

#[test]
fn test_register_verifier_rejects_unknown_scheme() {
    let (e, client, admin) = setup();
    let verifier = Address::generate(&e);

    assert_eq!(
        client.try_register_verifier(&admin, &3u32, &verifier),
        Err(Ok(contract_error(ContractError::UnknownScheme)))
    );
    assert_eq!(
        client.try_register_verifier(&admin, &u32::MAX, &verifier),
        Err(Ok(contract_error(ContractError::UnknownScheme)))
    );
}

#[test]
fn test_register_and_get_verifier_persists() {
    let (e, client, admin) = setup();
    let verifier = Address::generate(&e);

    assert_eq!(client.get_verifier(&SchemeTag::Secp256r1.to_u32()), None);
    client.register_verifier(&admin, &SchemeTag::Secp256r1.to_u32(), &verifier);
    assert_eq!(
        client.get_verifier(&SchemeTag::Secp256r1.to_u32()),
        Some(verifier)
    );
}
