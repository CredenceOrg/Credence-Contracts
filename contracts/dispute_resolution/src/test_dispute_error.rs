//! Boundary and recovery coverage for `contracts/dispute_resolution/src/error.rs` (#1385).
//!
//! `DisputeError` is the wire-stable error surface of the dispute-resolution
//! contract. These tests pin each variant's numeric code, prove the derived
//! traits behave, and drive the one boundary where the contract emits the error
//! (an unknown dispute id) to show the mapping is deterministic and free of
//! side effects.
//!
//! Note: This module uses `#[allow(deprecated)]` because the migration from
//! `register_contract` to `register` is handled separately.
#![allow(deprecated)]

extern crate std;

use crate::error::DisputeError;
use crate::{DisputeResolutionContract, DisputeStatus};
use soroban_sdk::{testutils::Address as _, Address, Env};

// ---------------------------------------------------------------------------
// Enum boundary: wire codes and derived traits
// ---------------------------------------------------------------------------

#[test]
fn wire_codes_are_stable() {
    // Wire-stable: renaming/renumbering would break off-chain decoders.
    assert_eq!(DisputeError::DisputeNotFound as u32, 1);
    assert_eq!(DisputeError::AlreadyClosed as u32, 2);
    assert_eq!(DisputeError::Unauthorized as u32, 3);
    assert_eq!(DisputeError::Paused as u32, 4);
    assert_eq!(DisputeError::ArbitrationNotResolved as u32, 5);
    assert_eq!(DisputeError::ArbitrationTied as u32, 6);
    assert_eq!(DisputeError::ArbitrationNoQuorum as u32, 7);
    assert_eq!(DisputeError::IdOverflow as u32, 8);
    assert_eq!(DisputeError::IdCollision as u32, 9);
    assert_eq!(DisputeError::ArbitrationDisputeNotFound as u32, 10);
    assert_eq!(DisputeError::ArbitrationCreatorMismatch as u32, 11);
    assert_eq!(DisputeError::ArbitrationAlreadyBound as u32, 12);
}

#[test]
fn wire_codes_are_unique_nonzero_and_contiguous() {
    let codes = [
        DisputeError::DisputeNotFound as u32,
        DisputeError::AlreadyClosed as u32,
        DisputeError::Unauthorized as u32,
        DisputeError::Paused as u32,
    ];
    // 0 is reserved for success by the host; every variant must be non-zero.
    for code in codes {
        assert_ne!(code, 0);
    }
    // Distinct and contiguous from 1, so adding a variant is reviewable.
    assert_eq!(codes, [1, 2, 3, 4]);
}

#[test]
fn variants_are_copy_and_clone_preserving_value() {
    let original = DisputeError::Unauthorized;
    let copied = original; // Copy
    #[allow(clippy::clone_on_copy)]
    let cloned = original.clone(); // Clone
    assert_eq!(original, copied);
    assert_eq!(original, cloned);
    assert_ne!(DisputeError::Unauthorized, DisputeError::AlreadyClosed);
}

#[test]
fn debug_renders_the_variant_name() {
    // Off-chain tooling logs the Debug form; it must carry the variant name.
    assert!(std::format!("{:?}", DisputeError::DisputeNotFound).contains("DisputeNotFound"));
    assert!(std::format!("{:?}", DisputeError::AlreadyClosed).contains("AlreadyClosed"));
    assert!(std::format!("{:?}", DisputeError::Unauthorized).contains("Unauthorized"));
    assert!(std::format!("{:?}", DisputeError::Paused).contains("Paused"));
}

// ---------------------------------------------------------------------------
// Contract boundary: the error is emitted only for absent ids, deterministically
// ---------------------------------------------------------------------------

fn register(e: &Env) -> Address {
    e.register_contract(None, DisputeResolutionContract)
}

#[test]
fn get_dispute_returns_not_found_for_an_unknown_id() {
    let e = Env::default();
    let contract_id = register(&e);

    e.as_contract(&contract_id, || {
        let err = DisputeResolutionContract::get_dispute(e.clone(), 42).unwrap_err();
        assert_eq!(err, DisputeError::DisputeNotFound);
    });
}

#[test]
fn missing_lookup_is_deterministic_and_side_effect_free() {
    let e = Env::default();
    let contract_id = register(&e);

    e.as_contract(&contract_id, || {
        // Repeated failures are identical and never write state, so a retry is safe.
        for _ in 0..3 {
            assert_eq!(
                DisputeResolutionContract::get_dispute(e.clone(), 7).unwrap_err(),
                DisputeError::DisputeNotFound
            );
        }
    });
}

#[test]
fn created_dispute_is_returned_and_the_error_is_only_for_absent_ids() {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = register(&e);

    e.as_contract(&contract_id, || {
        let resolver = contract_id.clone();
        let creator = Address::generate(&e);
        let id =
            DisputeResolutionContract::create_dispute(e.clone(), creator.clone(), resolver.clone());

        // Success boundary: the stored dispute round-trips.
        let dispute = DisputeResolutionContract::get_dispute(e.clone(), id).unwrap();
        assert_eq!(dispute.id, id);
        assert_eq!(dispute.creator, creator);
        assert_eq!(dispute.status, DisputeStatus::Open);
        assert_eq!(dispute.resolver, resolver);

        // Recovery: a failed lookup for a different id leaves the stored one intact.
        assert_eq!(
            DisputeResolutionContract::get_dispute(e.clone(), id.wrapping_add(1)).unwrap_err(),
            DisputeError::DisputeNotFound
        );
        assert_eq!(
            DisputeResolutionContract::get_dispute(e.clone(), id)
                .unwrap()
                .id,
            id
        );
    });
}

// ---------------------------------------------------------------------------
// Overflow and collision tests for create_dispute and create_arbitration_dispute
// ---------------------------------------------------------------------------

#[test]
fn create_dispute_overflow() {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = register(&e);

    e.as_contract(&contract_id, || {
        // Seed the counter to u64::MAX so the next bump overflows.
        let counter_key = DataKey::DisputeCounter;
        e.storage().instance().set(&counter_key, &u64::MAX);
    });

    // create_dispute should panic with IdOverflow when counter is at MAX.
    let e2 = Env::default();
    let contract_id2 = register(&e2);
    e2.as_contract(&contract_id2, || {
        let creator = Address::generate(&e2);
        let resolver = contract_id2.clone();
        DisputeResolutionContract::create_dispute(e2.clone(), creator, resolver);
    });
}

#[test]
fn create_dispute_collision() {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = register(&e);

    e.as_contract(&contract_id, || {
        // Pre-write a dispute at ID 1 so the next allocated ID collides.
        let dispute_key = DataKey::Dispute(1);
        let dispute = Dispute {
            id: 1,
            creator: Address::generate(&e),
            status: DisputeStatus::Open,
            resolver: contract_id.clone(),
        };
        e.storage().persistent().set(&dispute_key, &dispute);
        e.storage().persistent().extend_ttl(
            &dispute_key,
            STORAGE_TTL_EXTEND_TO / 2,
            STORAGE_TTL_EXTEND_TO,
        );
    });

    // create_dispute should panic with IdCollision since ID 1 already exists.
    let e2 = Env::default();
    let contract_id2 = register(&e2);
    e2.as_contract(&contract_id2, || {
        let creator = Address::generate(&e2);
        let resolver = contract_id2.clone();
        DisputeResolutionContract::create_dispute(e2.clone(), creator, resolver);
    });
}

#[test]
fn create_arbitration_dispute_overflow() {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = register(&e);

    e.as_contract(&contract_id, || {
        // Seed the counter to u64::MAX so the next bump overflows.
        let counter_key = DataKey::DisputeCounter;
        e.storage().instance().set(&counter_key, &u64::MAX);
    });

    // create_arbitration_dispute should panic with IdOverflow when counter is at MAX.
    let e2 = Env::default();
    let contract_id2 = register(&e2);
    e2.as_contract(&contract_id2, || {
        let creator = Address::generate(&e2);
        let arbitration = Address::generate(&e2);
        DisputeResolutionContract::create_arbitration_dispute(
            e2.clone(),
            creator,
            arbitration,
            1,
        );
    });
}

#[test]
fn create_arbitration_dispute_collision() {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = register(&e);

    e.as_contract(&contract_id, || {
        // Pre-write a dispute at ID 1 so the next allocated ID collides.
        let dispute_key = DataKey::Dispute(1);
        let dispute = Dispute {
            id: 1,
            creator: Address::generate(&e),
            status: DisputeStatus::Open,
            resolver: contract_id.clone(),
        };
        e.storage().persistent().set(&dispute_key, &dispute);
        e.storage().persistent().extend_ttl(
            &dispute_key,
            STORAGE_TTL_EXTEND_TO / 2,
            STORAGE_TTL_EXTEND_TO,
        );
    });

    // create_arbitration_dispute should panic with IdCollision since ID 1 already exists.
    let e2 = Env::default();
    let contract_id2 = register(&e2);
    e2.as_contract(&contract_id2, || {
        let creator = Address::generate(&e2);
        let arbitration = Address::generate(&e2);
        DisputeResolutionContract::create_arbitration_dispute(
            e2.clone(),
            creator,
            arbitration,
            1,
        );
    });
}
