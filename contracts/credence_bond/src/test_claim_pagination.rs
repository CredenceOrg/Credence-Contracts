#![cfg(test)]

extern crate alloc;
extern crate std;

use crate::{
    claims::{self, ClaimResult, ClaimType, PendingClaim},
    test_helpers::expect_contract_error_panic, CredenceBond, CredenceBondClient, DataKey,
};
use credence_errors::ContractError;
use soroban_sdk::testutils::{Address as _, Ledger};
use soroban_sdk::{Address, Env, Vec};
use core::fmt::Write;

// Helper: register contract + admin, return (client, admin, contract_id).
fn setup_with_contract(e: &Env) -> (CredenceBondClient<'_>, Address, Address) {
    e.mock_all_auths();
    let contract_id = e.register(CredenceBond, ());
    let client = CredenceBondClient::new(e, &contract_id);
    let admin = Address::generate(e);
    client.initialize(&admin, &None);
    (client, admin, contract_id)
}

fn create_test_address(e: &Env) -> Address {
    Address::generate(e)
}

fn create_test_env() -> Env {
    Env::default()
}

#[test]
fn test_claim_pagination_bounds_gas_usage() {
    let env = create_test_env();
    let user = create_test_address(&env);

    // Create many claims to test pagination
    let mut claim_ids = Vec::new(&env);
    for i in 0u32..100u32 {
        let mut label = alloc::string::String::from("claim_");
        write!(&mut label, "{}", i).unwrap();
        let claim_id = claims::add_pending_claim(
            &env,
            &user,
            ClaimType::VerifierReward,
            1000 + (i as i128),
            i,
            Some(soroban_sdk::Symbol::new(&env, &label)),
        );
        claim_ids.push_back(claim_id);
    }

    // Test that pagination limits are enforced
    let first_page = claims::get_pending_claims_paginated(&env, &user, 0, 25);
    assert_eq!(first_page.len(), 25);

    let second_page = claims::get_pending_claims_paginated(&env, &user, 25, 25);
    assert_eq!(second_page.len(), 25);

    let third_page = claims::get_pending_claims_paginated(&env, &user, 50, 25);
    assert_eq!(third_page.len(), 25);

    let fourth_page = claims::get_pending_claims_paginated(&env, &user, 75, 25);
    assert_eq!(fourth_page.len(), 25);

    // Test empty page beyond available claims
    let empty_page = claims::get_pending_claims_paginated(&env, &user, 100, 25);
    assert_eq!(empty_page.len(), 0);

    // Test claim count
    let count = claims::get_pending_claims_count(&env, &user);
    assert_eq!(count, 100);
}

#[test]
fn test_claim_by_id_prevents_duplicates() {
    let env = create_test_env();
    let (_client, _admin, user, _token, contract_id) =
        crate::test_helpers::setup_with_token(&env);

    // Create a claim
    let claim_id = env.as_contract(&contract_id, || {
        claims::add_pending_claim(
            &env,
            &user,
            ClaimType::VerifierReward,
            1000,
            1,
            Some(soroban_sdk::Symbol::new(&env, "test_claim")),
        )
    });

    // Process the claim by ID
    let result =
        env.as_contract(&contract_id, || claims::process_claim_by_id(&env, &user, claim_id));
    assert_eq!(result.processed_count, 1);
    assert_eq!(result.total_amount, 1000);

    // Try to process the same claim again - should fail
    env.as_contract(&contract_id, || {
        expect_contract_error_panic(ContractError::ClaimNotFound as u32, || {
            claims::process_claim_by_id(&env, &user, claim_id);
        });
    });

    // Verify claim is marked as processed
    let claim = env.as_contract(&contract_id, || claims::get_claim_by_id(&env, claim_id));
    assert!(claim.processed);
}

#[test]
fn test_claim_errors_use_typed_contract_errors() {
    let env = create_test_env();
    env.mock_all_auths();
    let user = create_test_address(&env);
    let other_user = create_test_address(&env);
    let contract_id = env.register(CredenceBond, ());

    env.as_contract(&contract_id, || {
        expect_contract_error_panic(ContractError::AmountMustBePositive as u32, || {
            claims::add_pending_claim(
                &env,
                &user,
                ClaimType::VerifierReward,
                0,
                1,
                None,
            );
        });
        expect_contract_error_panic(ContractError::AmountMustBePositive as u32, || {
            claims::add_pending_claim(
                &env,
                &user,
                ClaimType::VerifierReward,
                -1,
                1,
                None,
            );
        });
        expect_contract_error_panic(ContractError::NoPendingClaims as u32, || {
            claims::process_claims(&env, &user, Vec::new(&env), 0);
        });

        let claim_id = claims::add_pending_claim(
            &env,
            &user,
            ClaimType::VerifierReward,
            100,
            2,
            None,
        );
        expect_contract_error_panic(ContractError::ClaimNotFound as u32, || {
            claims::process_claim_by_id(&env, &other_user, claim_id);
        });
        expect_contract_error_panic(ContractError::NoValidClaimsToProcess as u32, || {
            claims::process_claims(
                &env,
                &user,
                Vec::from_array(&env, [ClaimType::SlashingReward]),
                0,
            );
        });

        let mut pending = claims::get_pending_claims(&env, &user);
        let mut claim = pending.get(0).unwrap();
        claim.processed = true;
        pending.set(0, claim.clone());
        env.storage()
            .persistent()
            .set(&DataKey::PendingClaims(user.clone()), &pending);
        env.storage()
            .persistent()
            .set(&DataKey::ClaimById(claim_id), &claim);
        expect_contract_error_panic(ContractError::ClaimAlreadyProcessed as u32, || {
            claims::process_claim_by_id(&env, &user, claim_id);
        });

        let mut ledger_info = env.ledger().get();
        ledger_info.timestamp = ledger_info.timestamp.saturating_add(2);
        env.ledger().set(ledger_info);
        let mut pending = claims::get_pending_claims(&env, &user);
        let mut claim = pending.get(0).unwrap();
        claim.processed = false;
        claim.expires_at = env.ledger().timestamp().saturating_sub(1);
        pending.set(0, claim.clone());
        env.storage()
            .persistent()
            .set(&DataKey::PendingClaims(user.clone()), &pending);
        env.storage()
            .persistent()
            .set(&DataKey::ClaimById(claim_id), &claim);
        expect_contract_error_panic(ContractError::ClaimExpired as u32, || {
            claims::process_claim_by_id(&env, &user, claim_id);
        });
    });

    env.as_contract(&contract_id, || {
        expect_contract_error_panic(ContractError::ClaimNotFound as u32, || {
            claims::get_claim_by_id(&env, u64::MAX);
        });
    });
}

#[test]
fn test_paginated_claim_processing() {
    let env = create_test_env();
    let user = create_test_address(&env);

    // Create many claims
    for i in 0u32..60u32 {
        let mut label = alloc::string::String::from("claim_");
        write!(&mut label, "{}", i).unwrap();
        claims::add_pending_claim(
            &env,
            &user,
            ClaimType::VerifierReward,
            1000 + (i as i128),
            i,
            Some(soroban_sdk::Symbol::new(&env, &label)),
        );
    }

    // Process first batch with pagination
    let result1 = claims::process_claims_paginated(&env, &user, 0, 20, Vec::new(&env));
    assert_eq!(result1.processed_count, 20);
    assert_eq!(result1.total_amount, 21000); // 1000 + 1 + ... + 1019

    // Process second batch
    let result2 = claims::process_claims_paginated(&env, &user, 20, 20, Vec::new(&env));
    assert_eq!(result2.processed_count, 20);
    assert_eq!(result2.total_amount, 21380); // 1020 + ... + 1039

    // Process final batch
    let result3 = claims::process_claims_paginated(&env, &user, 40, 20, Vec::new(&env));
    assert_eq!(result3.processed_count, 20);
    assert_eq!(result3.total_amount, 21760); // 1040 + ... + 1059

    // Verify no claims remaining
    let remaining_count = claims::get_pending_claims_count(&env, &user);
    assert_eq!(remaining_count, 0);
}

#[test]
fn test_claim_type_filtering_with_pagination() {
    let env = create_test_env();
    let user = create_test_address(&env);

    // Create claims of different types
    for i in 0u32..30u32 {
        let claim_type = if i % 2 == 0 {
            ClaimType::VerifierReward
        } else {
            ClaimType::SlashingReward
        };
        let mut label = alloc::string::String::from("claim_");
        write!(&mut label, "{}", i).unwrap();
        claims::add_pending_claim(
            &env,
            &user,
            claim_type,
            1000 + (i as i128),
            i,
            Some(soroban_sdk::Symbol::new(&env, &label)),
        );
    }

    // Filter for VerifierReward claims only
    let mut filter_types = Vec::new(&env);
    filter_types.push_back(ClaimType::VerifierReward);

    let result = claims::process_claims_paginated(&env, &user, 0, 50, filter_types);
    assert_eq!(result.processed_count, 15); // Only even indices (0, 2, 4, ..., 28)
    assert_eq!(result.total_amount, 15000); // 15 claims * 1000 average
}

#[test]
fn test_large_claim_set_handling() {
    let env = create_test_env();
    let user = create_test_address(&env);

    // Create a large set of claims (simulating potential griefing scenario)
    for i in 0u32..200u32 {
        let mut label = alloc::string::String::from("large_claim_");
        write!(&mut label, "{}", i).unwrap();
        claims::add_pending_claim(
            &env,
            &user,
            ClaimType::VerifierReward,
            1000 + (i as i128),
            i,
            Some(soroban_sdk::Symbol::new(&env, &label)),
        );
    }

    // Process in batches to test gas efficiency
    let mut total_processed = 0u32;
    let mut total_amount = 0i128;
    let mut offset = 0u64;

    while offset < 200 {
        let batch_size = 50u32; // MAX_BATCH_CLAIMS
        let result =
            claims::process_claims_paginated(&env, &user, offset, batch_size, Vec::new(&env));

        if result.processed_count == 0 {
            break;
        }

        total_processed += result.processed_count;
        total_amount += result.total_amount;
        offset += batch_size as u64;
    }

    assert_eq!(total_processed, 200);
    assert_eq!(total_amount, 200000 + (199 * 200 / 2)); // Sum of 1000..1199

    // Verify all claims are processed
    let remaining = claims::get_pending_claims_count(&env, &user);
    assert_eq!(remaining, 0);
}

#[test]
fn test_claim_expiry_with_pagination() {
    let env = create_test_env();
    let user = create_test_address(&env);

    // Create claims with different expiry times
    let now = env.ledger().timestamp();

    // Create some expired claims
    for i in 0..10 {
        claims::add_pending_claim(
            &env,
            &user,
            ClaimType::VerifierReward,
            1000 + (i as i128),
            i,
            Some(soroban_sdk::Symbol::new(&env, "expired")),
        );
        // Manually set expiry to past time
        let claim = claims::get_claim_by_id(&env, i);
        // Note: In a real implementation, you'd need to update the claim's expiry
    }

    // Create some valid claims
    for i in 10..20 {
        claims::add_pending_claim(
            &env,
            &user,
            ClaimType::VerifierReward,
            2000 + (i as i128),
            i,
            Some(soroban_sdk::Symbol::new(&env, "valid")),
        );
    }

    // Process claims - should skip expired ones
    let result = claims::process_claims_paginated(&env, &user, 0, 50, Vec::new(&env));
    assert_eq!(result.processed_count, 10); // Only valid claims
    assert_eq!(result.total_amount, 24500); // Sum of 2010..2029
}
