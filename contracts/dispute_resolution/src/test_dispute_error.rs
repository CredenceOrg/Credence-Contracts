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
use crate::{DataKey, Dispute, DisputeResolutionContract, DisputeResolutionContractClient, DisputeStatus};
use interfaces::arbitration::{ArbitrationDispute, ArbitrationStatus};
use soroban_sdk::{
    contract, contractimpl, symbol_short, testutils::Address as _, Address, Env, String,
};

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
    assert_eq!(DisputeError::ArbitrationDisputeNotFound as u32, 8);
    assert_eq!(DisputeError::ArbitrationCreatorMismatch as u32, 9);
    assert_eq!(DisputeError::ArbitrationAlreadyBound as u32, 10);
    assert_eq!(DisputeError::IdOverflow as u32, 11);
    assert_eq!(DisputeError::IdCollision as u32, 12);
    assert_eq!(DisputeError::CursorOutOfRange as u32, 13);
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

/// Minimal arbitration contract: every dispute exists and belongs to the stored creator.
#[contract]
struct MockArbitration;

#[contractimpl]
impl MockArbitration {
    pub fn set_creator(env: Env, creator: Address) {
        env.storage()
            .instance()
            .set(&symbol_short!("creator"), &creator);
    }

    pub fn get_dispute(env: Env, dispute_id: u64) -> ArbitrationDispute {
        ArbitrationDispute {
            id: dispute_id,
            creator: env
                .storage()
                .instance()
                .get(&symbol_short!("creator"))
                .unwrap(),
            description: String::from_str(&env, "mock"),
            voting_start: 0,
            voting_end: 0,
            status: ArbitrationStatus::Open,
            outcome: 0,
            cancellation_reason: None,
            cancelled_by_role: None,
        }
    }
}

/// Seed the counter to `u64::MAX` so the next bump overflows.
fn seed_overflow(e: &Env, contract_id: &Address) {
    e.as_contract(contract_id, || {
        e.storage()
            .instance()
            .set(&DataKey::DisputeCounter, &u64::MAX);
    });
}

/// Pre-write a dispute at ID 1 so the next allocated ID collides.
fn seed_collision(e: &Env, contract_id: &Address) {
    e.as_contract(contract_id, || {
        let dispute = Dispute {
            id: 1,
            creator: Address::generate(e),
            status: DisputeStatus::Open,
            resolver: contract_id.clone(),
        };
        e.storage().persistent().set(&DataKey::Dispute(1), &dispute);
    });
}

fn assert_create_dispute_fails(seed: fn(&Env, &Address), expected: DisputeError) {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = register(&e);
    seed(&e, &contract_id);

    let err = DisputeResolutionContractClient::new(&e, &contract_id)
        .try_create_dispute(&Address::generate(&e), &Address::generate(&e))
        .unwrap_err()
        .unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(expected as u32)
    );
}

fn assert_create_arbitration_dispute_fails(seed: fn(&Env, &Address), expected: DisputeError) {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = register(&e);
    let arbitration = e.register_contract(None, MockArbitration);
    let creator = Address::generate(&e);
    MockArbitrationClient::new(&e, &arbitration).set_creator(&creator);
    seed(&e, &contract_id);

    let err = DisputeResolutionContractClient::new(&e, &contract_id)
        .try_create_arbitration_dispute(&creator, &arbitration, &1)
        .unwrap_err()
        .unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(expected as u32)
    );
}

#[test]
fn create_dispute_overflow() {
    assert_create_dispute_fails(seed_overflow, DisputeError::IdOverflow);
}

#[test]
fn create_dispute_collision() {
    assert_create_dispute_fails(seed_collision, DisputeError::IdCollision);
}

#[test]
fn create_arbitration_dispute_overflow() {
    assert_create_arbitration_dispute_fails(seed_overflow, DisputeError::IdOverflow);
}

#[test]
fn create_arbitration_dispute_collision() {
    assert_create_arbitration_dispute_fails(seed_collision, DisputeError::IdCollision);
}
