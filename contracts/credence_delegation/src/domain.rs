//! Domain-separated payload for delegated action signatures.
//!
//! Without explicit domain separation a signature created for one function
//! (e.g. `delegate`) could be replayed against a different function
//! (e.g. `revoke_delegation`) because both consume the same nonce namespace.
//!
//! This module introduces a [`DomainTag`] enum that labels *which* function
//! domain owns a given signature, and a [`DelegatedActionPayload`] struct that
//! binds together:
//!
//! * `domain`       — the specific action type / function domain
//! * `owner`        — the principal whose authority is being invoked
//! * `target`       — the address being acted upon (delegate or subject)
//! * `contract_id`  — the current contract's address (chain / deployment context)
//! * `nonce`        — monotonically increasing per-owner counter
//! * `scheme`       — the signature scheme (Ed25519, Secp256r1, MLDSA44)
//!
//! Signature verification must hash *all* of these fields together.  A
//! signature produced for `domain = Delegate` will be structurally incompatible
//! with a `revoke_delegation` call even if the nonce happens to match.
//!
//! ## Multi-Scheme Support
//!
//! The `scheme` field enables support for post-quantum cryptographic algorithms.
//! Legacy payloads created before multi-scheme support default to Ed25519 when
//! the scheme field is absent, preserving backwards compatibility. Clients
//! transmitting payloads should always set the scheme explicitly.

use credence_errors::ContractError;
use soroban_sdk::{
    contracttype, panic_with_error, xdr::ToXdr, Address, Bytes, Env, IntoVal, String, Val, Vec,
};

pub use crate::verifier::SchemeTag;

/// Signature domain identifier for the CredenceDelegation contract.
///
/// This constant binds signatures to this specific contract, preventing
/// cross-contract replay attacks where a signature intended for one contract
/// could be replayed against another. Each contract in the Credence system
/// has a unique signature domain constant.
///
/// # Security
///
/// Without domain separation, a signature created for contract A could be
/// replayed against contract B if both contracts share the same nonce namespace
/// and signature verification logic. By including this domain in the signed
/// payload hash, we ensure signatures are only valid for their intended contract.
///
/// # Value
///
/// The domain is a human-readable string that uniquely identifies this contract
/// within the Credence system. It should be included in the signed payload hash
/// along with other payload fields (nonce, deadline, etc.).
pub const SIGNATURE_DOMAIN: &str = "CredenceDelegation";

/// Labels each function domain that accepts a delegated (off-chain) signature.
///
/// Adding a new domain here forces a compile-time decision at every match site,
/// making it impossible to silently forget a function.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum DomainTag {
    /// Matches `delegate(…)` — creates or replaces a delegation entry.
    Delegate,
    /// Matches `revoke_delegation(…)` — revokes an existing delegation.
    RevokeDelegation,
    /// Matches `revoke_attestation(…)` — revokes an attestation-type delegation.
    RevokeAttestation,
}

/// Typed payload that must be hashed and signed by `owner` before a relayer
/// can submit a delegated action on their behalf.
///
/// The payload fields are bound into a canonical XDR digest for registered
/// non-Ed25519 verifiers. Ed25519 remains authorized by Soroban's built-in
/// `owner.require_auth()` mechanism.
///
/// ## Backwards Compatibility
///
/// Payloads created before multi-scheme support may lack an explicit `scheme`
/// field. During decoding, if the scheme is absent or invalid, [`decode_scheme_safe`]
/// defaults to Ed25519, ensuring that existing delegated payloads continue to verify
/// without modification.
///
/// Wire-stability note: The `scheme` field value must never be reinterpreted
/// or renumbered after deployment. Old signatures must remain verifiable even
/// after the contract supports new schemes.
///
/// ## Staleness Guard
///
/// The `ledger_number` field records the **Stellar ledger sequence number** at
/// which the payload was signed. On execution the contract compares it to
/// `e.ledger().sequence()` and rejects payloads where
/// `sequence - ledger_number > MAX_PAYLOAD_AGE_LEDGERS`.
///
/// Without this bound an attacker who captures a signed-but-unsubmitted
/// payload (e.g. via a network-layer intercept or a mempool watch) can hold
/// it and replay it arbitrarily far in the future, until the owner happens to
/// consume the nonce by other means. The staleness window limits that replay
/// opportunity to a short forward-only interval (~17 min at 5 s/ledger).
#[contracttype]
#[derive(Clone, Debug)]
pub struct DelegatedActionPayload {
    /// Which function this payload authorises.
    pub domain: DomainTag,
    /// The account whose authority is being delegated / invoked.
    pub owner: Address,
    /// The address the action targets (the delegate or subject address).
    pub target: Address,
    /// The contract address (deployment / chain context).
    pub contract_id: Address,
    /// Owner's current nonce — consumed on success.
    pub nonce: u64,
    /// The signature scheme: Ed25519, Secp256r1, or MLDSA44.
    /// Defaults to Ed25519 for backwards compatibility with legacy payloads.
    pub scheme: u32,
    /// Stellar ledger sequence number at signature time.
    ///
    /// The contract rejects payloads where
    /// `e.ledger().sequence() - ledger_number > MAX_PAYLOAD_AGE_LEDGERS`.
    /// Clients should populate this with `e.ledger().sequence()` (or the
    /// sequence returned by the Horizon `/ledgers/latest` endpoint) at the
    /// moment the payload is constructed and signed.
    pub ledger_number: u32,
    /// Signature domain string (e.g. "CredenceDelegation").
    /// Bound into the signed hash to prevent cross-contract replay.
    pub signature_domain: String,
}

/// Validates that the fields in `payload` match the parameters supplied at the
/// call site, and that the `domain` tag is exactly `expected_domain`.
///
/// Panics with a descriptive, wire-stable delegation error code on any mismatch.
/// This preserves audit trail clarity by making every distinguishable payload
/// failure mode observable as a distinct `ContractError`.
///
/// - Domain mismatch => `DomainMismatch` (504)
/// - Owner mismatch  => `OwnerMismatch` (505)
/// - Target mismatch => `TargetMismatch` (506)
/// - Contract ID mismatch => `ContractIdMismatch` (507)
/// - Signature domain mismatch => `DomainMismatch` (504)
pub fn verify_payload(
    e: &Env,
    payload: &DelegatedActionPayload,
    expected_domain: DomainTag,
    caller_owner: &Address,
    caller_target: &Address,
) {
    if payload.domain != expected_domain {
        panic_with_error!(e, ContractError::DomainMismatch);
    }
    if &payload.owner != caller_owner {
        panic_with_error!(e, ContractError::OwnerMismatch);
    }
    if &payload.target != caller_target {
        panic_with_error!(e, ContractError::TargetMismatch);
    }
    if payload.contract_id != e.current_contract_address() {
        panic_with_error!(e, ContractError::ContractIdMismatch);
    }
    if payload.signature_domain != String::from_str(e, SIGNATURE_DOMAIN) {
        panic_with_error!(e, ContractError::DomainMismatch);
    }
}

/// Hash the canonical signed authorization fields for a relayed action.
///
/// The hash is SHA-256 over the XDR encoding of a Soroban `Vec<Val>` with
/// fields in this order: signature domain, stable domain tag (`0` delegate,
/// `1` revoke delegation, `2` revoke attestation), owner, target, contract ID,
/// nonce, scheme, signing ledger sequence, and stable delegation type (`0`
/// attestation, `1` management). Delegate actions append `expires_at`; revoke
/// actions do not. The delegation type is included so a signature cannot be
/// reused to change the permission scope.
pub fn delegated_action_digest(
    e: &Env,
    payload: &DelegatedActionPayload,
    delegation_type: &crate::DelegationType,
    expires_at: Option<u64>,
) -> Bytes {
    let domain_tag = match &payload.domain {
        DomainTag::Delegate => 0_u32,
        DomainTag::RevokeDelegation => 1_u32,
        DomainTag::RevokeAttestation => 2_u32,
    };
    let delegation_type_tag = match delegation_type {
        crate::DelegationType::Attestation => 0_u32,
        crate::DelegationType::Management => 1_u32,
    };

    let mut fields: Vec<Val> = Vec::new(e);
    fields.push_back(payload.signature_domain.clone().into_val(e));
    fields.push_back(domain_tag.into_val(e));
    fields.push_back(payload.owner.clone().into_val(e));
    fields.push_back(payload.target.clone().into_val(e));
    fields.push_back(payload.contract_id.clone().into_val(e));
    fields.push_back(payload.nonce.into_val(e));
    fields.push_back(payload.scheme.into_val(e));
    fields.push_back(payload.ledger_number.into_val(e));
    fields.push_back(delegation_type_tag.into_val(e));
    if let Some(expires_at) = expires_at {
        fields.push_back(expires_at.into_val(e));
    }

    let digest = e.crypto().sha256(&fields.to_val().to_xdr(e));
    Bytes::from_slice(e, &digest.to_array())
}

/// Safely decode a scheme tag from the payload, defaulting to Ed25519 for
/// backwards compatibility with legacy payloads.
///
/// This function is used during deserialization to handle payloads created
/// before multi-scheme support. If the scheme field is absent or contains
/// an unrecognized value, it defaults to Ed25519.
///
/// For strict validation (rejecting unknown schemes), use
/// [`verify_scheme_supported`] after calling this function.
pub fn decode_scheme_safe(payload: &DelegatedActionPayload) -> SchemeTag {
    match SchemeTag::try_from_u32(payload.scheme) {
        Some(scheme) => scheme,
        None => SchemeTag::default_scheme(),
    }
}

/// Verify that the payload's scheme is a known and supported value.
///
/// Panics with `UnknownScheme` if the scheme is not recognized.
/// Call this after decoding to enforce strict validation.
pub fn verify_scheme_supported(e: &Env, scheme: u32) {
    if !SchemeTag::is_known(scheme) {
        panic_with_error!(e, ContractError::UnknownScheme);
    }
}

// ---------------------------------------------------------------------------
// Staleness guard
// ---------------------------------------------------------------------------

/// Maximum age, in ledgers, that a `DelegatedActionPayload` may be at
/// execution time.
///
/// A payload is rejected when `e.ledger().sequence() - payload.ledger_number`
/// exceeds this threshold.
///
/// ## Threat mitigated
///
/// An attacker who captures a valid signed payload (e.g. via a network-layer
/// intercept, a compromised relayer, or a mempool watch) can hold it and
/// submit it at any future ledger — silently performing the action on behalf
/// of the signer — as long as:
///   (a) the nonce has not been consumed by another operation, and
///   (b) there is no time-to-live baked into the payload.
///
/// Bounding `ledger_number` to a short forward-only window closes that gap:
/// even a perfectly captured payload expires on-chain after at most
/// `MAX_PAYLOAD_AGE_LEDGERS` ledgers (~17 min at 5 s/ledger for 200 ledgers).
///
/// ## Value choice
///
/// 200 ledgers ≈ 1 000 seconds (≈ 17 minutes) at the 5 s target close time.
/// This is long enough for any realistic relayer latency or brief network
/// partition, but short enough that captured payloads cannot be held for hours.
///
/// If operational requirements change (e.g. very slow networks), the constant
/// can be increased by contract upgrade without touching the wire format.
pub const MAX_PAYLOAD_AGE_LEDGERS: u32 = 200;

/// Assert that `payload.ledger_number` is within the allowed staleness window.
///
/// Rejects the payload when the current ledger sequence exceeds
/// `payload.ledger_number + MAX_PAYLOAD_AGE_LEDGERS`.
///
/// Also rejects the payload when `payload.ledger_number` exceeds the current
/// ledger sequence (i.e. the payload claims to have been signed in the future).
/// This is a defence-in-depth check: without it, `current.saturating_sub(signed_at)`
/// would yield 0 for any future value, making the payload appear perpetually
/// fresh and allowing indefinite replay.
///
/// Callers must invoke this **after** `verify_payload` (domain/owner/target
/// binding) and **before** nonce consumption so that a stale payload does not
/// burn a nonce slot.
///
/// # Panics
/// * [`ContractError::TimestampInFuture`] when `payload.ledger_number > e.ledger().sequence()`.
/// * [`ContractError::PayloadTooOld`] when
///   `current_sequence - ledger_number > MAX_PAYLOAD_AGE_LEDGERS`.
pub fn check_payload_age(e: &Env, payload: &DelegatedActionPayload) {
    let current = e.ledger().sequence();
    let signed_at = payload.ledger_number;
    // Reject future-dated payloads first.  Without this guard,
    // saturating_sub would yield 0 for any signed_at > current, making
    // the payload appear fresh even though it carries an impossible future
    // ledger number (issue #797).
    if signed_at > current {
        panic_with_error!(e, ContractError::TimestampInFuture);
    }
    // Now current >= signed_at is guaranteed, so subtraction is safe.
    if current.saturating_sub(signed_at) > MAX_PAYLOAD_AGE_LEDGERS {
        panic_with_error!(e, ContractError::PayloadTooOld);
    }
}

#[cfg(test)]
mod digest_tests {
    use super::*;
    use crate::DelegationType;
    use soroban_sdk::testutils::Address as _;

    fn management_digest(e: &Env, payload: &DelegatedActionPayload) -> Bytes {
        delegated_action_digest(e, payload, &DelegationType::Management, Some(1_700_000_123))
    }

    #[test]
    fn delegated_action_digest_has_pinned_xdr_vector() {
        let e = Env::default();
        let payload = DelegatedActionPayload {
            domain: DomainTag::Delegate,
            owner: Address::from_str(
                &e,
                "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAD2KM",
            ),
            target: Address::from_str(
                &e,
                "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAFCT4",
            ),
            contract_id: Address::from_str(
                &e,
                "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAHK3M",
            ),
            nonce: 7,
            scheme: SchemeTag::Secp256r1.to_u32(),
            ledger_number: 1234,
            signature_domain: String::from_str(&e, SIGNATURE_DOMAIN),
        };
        let digest = delegated_action_digest(
            &e,
            &payload,
            &DelegationType::Management,
            Some(1_700_000_123),
        );

        assert_eq!(
            digest,
            Bytes::from_slice(
                &e,
                &[
                    0x47, 0x2b, 0xf0, 0x11, 0x12, 0xfa, 0x0c, 0xa5, 0xbe, 0x0e, 0x50, 0xca, 0xcb,
                    0x45, 0xb4, 0x8c, 0x3a, 0x58, 0x39, 0xe1, 0x8d, 0xe3, 0xf3, 0xec, 0x37, 0x09,
                    0x16, 0x6c, 0xe8, 0xba, 0x80, 0x0a,
                ],
            )
        );
    }

    #[test]
    fn delegated_action_digest_binds_scope_and_expiry() {
        let e = Env::default();
        let payload = DelegatedActionPayload {
            domain: DomainTag::Delegate,
            owner: Address::generate(&e),
            target: Address::generate(&e),
            contract_id: Address::generate(&e),
            nonce: 7,
            scheme: SchemeTag::Secp256r1.to_u32(),
            ledger_number: 1234,
            signature_domain: String::from_str(&e, SIGNATURE_DOMAIN),
        };
        let management = management_digest(&e, &payload);
        let attestation = delegated_action_digest(
            &e,
            &payload,
            &DelegationType::Attestation,
            Some(1_700_000_123),
        );
        let later_expiry = delegated_action_digest(
            &e,
            &payload,
            &DelegationType::Management,
            Some(1_700_000_124),
        );

        assert_ne!(management, attestation);
        assert_ne!(management, later_expiry);

        let mut changed = payload.clone();
        changed.owner = Address::generate(&e);
        assert_ne!(management, management_digest(&e, &changed));

        changed = payload.clone();
        changed.target = Address::generate(&e);
        assert_ne!(management, management_digest(&e, &changed));

        changed = payload.clone();
        changed.contract_id = Address::generate(&e);
        assert_ne!(management, management_digest(&e, &changed));

        changed = payload.clone();
        changed.nonce += 1;
        assert_ne!(management, management_digest(&e, &changed));

        changed = payload.clone();
        changed.scheme += 1;
        assert_ne!(management, management_digest(&e, &changed));

        changed = payload.clone();
        changed.ledger_number += 1;
        assert_ne!(management, management_digest(&e, &changed));

        changed = payload.clone();
        changed.domain = DomainTag::RevokeDelegation;
        assert_ne!(management, management_digest(&e, &changed));

        changed = payload.clone();
        changed.signature_domain = String::from_str(&e, "OtherDomain");
        assert_ne!(management, management_digest(&e, &changed));
    }
}
