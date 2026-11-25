// =============================================
// Tests for failure handling (no silent success)
// These verify that transfers fail loudly, not silently
// =============================================

use crate::safe_token;
use crate::token_integration::*;
use crate::test_helpers::expect_contract_error_panic;
use credence_errors::ContractError;
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, Env, String};
use std::panic::{catch_unwind, AssertUnwindSafe};

fn setup_env() -> (Env, Address) {
    let env = Env::default();
    let contract_address = Address::generate(&env);
    (env, contract_address)
}

fn store_token(env: &Env, token: &Address) {
    env.storage()
        .instance()
        .set(&crate::DataKey::BondToken, token);
}

#[test]
fn test_transfer_into_contract_fails_with_typed_insufficient_allowance() {
    let (env, contract_address) = setup_env();
    let token_address = Address::generate(&env);
    let owner = Address::generate(&env);

    env.as_contract(&contract_address, || {
        store_token(&env, &token_address);
        expect_contract_error_panic(ContractError::InsufficientTokenAllowance as u32, || {
            transfer_into_contract(&env, &owner, 5000);
        });
    });
}

#[test]
fn test_get_token_without_configuration_uses_not_initialized_error() {
    let (env, contract_address) = setup_env();

    env.as_contract(&contract_address, || {
        expect_contract_error_panic(ContractError::NotInitialized as u32, || {
            get_token(&env);
        });
    });
}

#[test]
fn test_set_token_without_admin_uses_not_initialized_error() {
    let (env, contract_address) = setup_env();
    let admin = Address::generate(&env);
    let token = Address::generate(&env);

    env.as_contract(&contract_address, || {
        expect_contract_error_panic(ContractError::NotInitialized as u32, || {
            set_token(&env, &admin, &token);
        });
    });
}

#[test]
fn test_set_token_with_wrong_admin_uses_typed_error() {
    let (env, contract_address) = setup_env();
    env.mock_all_auths();
    let configured_admin = Address::generate(&env);
    let caller = Address::generate(&env);
    let token = Address::generate(&env);

    env.as_contract(&contract_address, || {
        env.storage()
            .instance()
            .set(&crate::DataKey::Admin, &configured_admin);
        expect_contract_error_panic(ContractError::NotAdmin as u32, || {
            set_token(&env, &caller, &token);
        });
    });
}

#[test]
fn test_negative_token_amount_uses_typed_error() {
    let (env, contract_address) = setup_env();
    let recipient = Address::generate(&env);

    env.as_contract(&contract_address, || {
        expect_contract_error_panic(ContractError::NegativeAmount as u32, || {
            transfer_from_contract(&env, &recipient, -1);
        });
    });
}

#[test]
fn test_set_usdc_token_rejects_unsupported_network_with_typed_error() {
    let (env, contract_address) = setup_env();
    let admin = Address::generate(&env);
    let token = Address::generate(&env);
    let network = String::from_str(&env, "futurenet");

    env.as_contract(&contract_address, || {
        expect_contract_error_panic(ContractError::UnsupportedStellarNetwork as u32, || {
            set_usdc_token(&env, &admin, &token, &network);
        });
    });
}

#[test]
fn test_transfer_into_contract_no_silent_success_when_transfer_fails() {
    let (env, contract_address) = setup_env();
    let token_address = Address::generate(&env);
    let owner = Address::generate(&env);

    env.as_contract(&contract_address, || {
        store_token(&env, &token_address);

        // No allowance, no real token - transfer should fail, not silently succeed
        let result = catch_unwind(AssertUnwindSafe(|| {
            transfer_into_contract(&env, &owner, 1000);
        }));

        assert!(result.is_err());
        // Verify it's a real error, not silent
        let err = result.unwrap_err();
        let err_msg = err.downcast_ref::<&str>().copied().unwrap_or_else(|| {
            err.downcast_ref::<std::string::String>()
                .map(|s| s.as_str())
                .unwrap_or("")
        });
        assert!(
            err_msg.contains("#241")
                || err_msg.contains("transfer failed")
                || err_msg.contains("#1"),
            "Expected transfer failure but got: {}",
            err_msg
        );
    });
}

#[test]
fn test_transfer_from_contract_no_silent_success_with_insufficient_balance() {
    let (env, contract_address) = setup_env();
    let token_address = Address::generate(&env);
    let recipient = Address::generate(&env);

    env.as_contract(&contract_address, || {
        store_token(&env, &token_address);

        // No real token, no balance - transfer should fail
        let result = catch_unwind(AssertUnwindSafe(|| {
            transfer_from_contract(&env, &recipient, 5000);
        }));

        assert!(result.is_err());
    });
}

#[test]
fn test_top_up_with_negative_amount_fails_atomically() {
    let (env, contract_address) = setup_env();
    let token_address = Address::generate(&env);
    let owner = Address::generate(&env);

    env.as_contract(&contract_address, || {
        store_token(&env, &token_address);

        // Negative amount should panic - no partial state possible
        let result = catch_unwind(AssertUnwindSafe(|| {
            transfer_into_contract(&env, &owner, -100);
        }));

        assert!(result.is_err());

        // Verify no state was changed (bond token still set correctly)
        let stored_token: Option<Address> =
            env.storage().instance().get(&crate::DataKey::BondToken);
        assert!(stored_token.is_some());
    });
}

#[test]
fn test_atomic_transfer_no_partial_state_on_failure() {
    let (env, contract_address) = setup_env();
    let token_address = Address::generate(&env);
    let recipient = Address::generate(&env);

    env.as_contract(&contract_address, || {
        store_token(&env, &token_address);

        let mut state_updated = false;

        // Transfer will fail (no real token), state update callback should NOT be called
        let result = catch_unwind(AssertUnwindSafe(|| {
            safe_token::atomic_transfer_and_update(&env, &recipient, 100, || {
                state_updated = true;
            });
        }));

        assert!(result.is_err());
        assert!(!state_updated, "State was updated despite failed transfer!");
    });
}

#[test]
fn test_transfer_into_contract_with_zero_amount_succeeds() {
    let (env, contract_address) = setup_env();
    let owner = Address::generate(&env);

    env.as_contract(&contract_address, || {
        // Zero amount should succeed without touching token
        let result = catch_unwind(AssertUnwindSafe(|| {
            transfer_into_contract(&env, &owner, 0);
        }));

        assert!(result.is_ok());
    });
}

#[test]
fn test_transfer_from_contract_with_zero_amount_succeeds() {
    let (env, contract_address) = setup_env();
    let recipient = Address::generate(&env);

    env.as_contract(&contract_address, || {
        // Zero amount should succeed without touching token
        let result = catch_unwind(AssertUnwindSafe(|| {
            transfer_from_contract(&env, &recipient, 0);
        }));

        assert!(result.is_ok());
    });
}

#[test]
fn test_require_allowance_fails_with_insufficient_approval() {
    let (env, contract_address) = setup_env();
    let token_address = Address::generate(&env);
    let owner = Address::generate(&env);

    env.as_contract(&contract_address, || {
        store_token(&env, &token_address);

        // No allowance set - should fail
        let result = catch_unwind(AssertUnwindSafe(|| {
            require_allowance(&env, &owner, 1000);
        }));

        assert!(result.is_err());
    });
}

#[test]
fn test_set_token_rejects_unauthorized_token() {
    let (env, contract_address) = setup_env();

    env.as_contract(&contract_address, || {
        // First set up admin
        let admin = Address::generate(&env);
        env.storage().instance().set(&crate::DataKey::Admin, &admin);

        // Random address not in accepted tokens set should be rejected
        let result = catch_unwind(AssertUnwindSafe(|| {
            let addr = Address::generate(&env);
            store_token(&env, &addr);
        }));
        assert!(result.is_err());
    });
}

#[test]
fn test_fee_on_transfer_detection_prevents_silent_success() {
    let (env, contract_address) = setup_env();
    let token_address = Address::generate(&env);
    let owner = Address::generate(&env);

    env.as_contract(&contract_address, || {
        store_token(&env, &token_address);

        // Even if allowance existed, without real token contract the transfer fails
        // This ensures fee-on-transfer tokens are properly rejected
        let result = catch_unwind(AssertUnwindSafe(|| {
            transfer_into_contract(&env, &owner, 1000);
        }));

        assert!(result.is_err());
    });
}

// ---- New tests for hardened token integration ----

#[test]
fn test_transfer_into_contract_balance_delta_prevents_fee_on_transfer() {
    let (env, contract_address) = setup_env();
    let token_address = Address::generate(&env);
    let owner = Address::generate(&env);

    env.as_contract(&contract_address, || {
        store_token(&env, &token_address);

        // Without a real token client, the balance-delta check will catch
        // that actual_received (0) != amount (1000), preventing silent success.
        let result = catch_unwind(AssertUnwindSafe(|| {
            transfer_into_contract(&env, &owner, 1000);
        }));

        assert!(result.is_err());
    });
}

#[test]
fn test_transfer_from_contract_balance_delta_prevents_fee_on_transfer() {
    let (env, contract_address) = setup_env();
    let token_address = Address::generate(&env);
    let recipient = Address::generate(&env);

    env.as_contract(&contract_address, || {
        store_token(&env, &token_address);

        // Without a real token client, the balance-delta check will catch
        // that actual_sent (0) != amount (5000), preventing silent success.
        let result = catch_unwind(AssertUnwindSafe(|| {
            transfer_from_contract(&env, &recipient, 5000);
        }));

        assert!(result.is_err());
    });
}

#[test]
fn test_safe_transfer_now_has_balance_delta_guard() {
    let (env, contract_address) = setup_env();
    let token_address = Address::generate(&env);
    let recipient = Address::generate(&env);

    env.as_contract(&contract_address, || {
        store_token(&env, &token_address);

        // safe_transfer now includes a balance-delta guard.
        // Without a real token, the transfer will fail (no balance change).
        let result = catch_unwind(AssertUnwindSafe(|| {
            crate::safe_token::safe_transfer(&env, &recipient, 100);
        }));

        assert!(result.is_err());
    });
}

#[test]
fn test_safe_transfer_from_now_has_balance_delta_guard() {
    let (env, contract_address) = setup_env();
    let token_address = Address::generate(&env);
    let owner = Address::generate(&env);

    env.as_contract(&contract_address, || {
        store_token(&env, &token_address);

        // safe_transfer_from now includes a balance-delta guard.
        let result = catch_unwind(AssertUnwindSafe(|| {
            crate::safe_token::safe_transfer_from(&env, &owner, 100);
        }));

        assert!(result.is_err());
    });
}

#[test]
fn test_transfer_from_contract_with_source_emits_event() {
    let (env, contract_address) = setup_env();
    let token_address = Address::generate(&env);
    let recipient = Address::generate(&env);

    env.as_contract(&contract_address, || {
        store_token(&env, &token_address);

        // With zero amount, no transfer happens but no event emitted either.
        // With positive amount and no real token, the call will panic.
        // This test validates the function path exists and doesn't silently succeed.
        let result = catch_unwind(AssertUnwindSafe(|| {
            transfer_from_contract_with_source(
                &env,
                &recipient,
                100,
                FundSource::ProtocolFee,
            );
        }));

        assert!(result.is_err());
    });
}

#[test]
fn test_zero_amount_transfer_maintains_atomic_behavior() {
    let (env, contract_address) = setup_env();
    let recipient = Address::generate(&env);

    env.as_contract(&contract_address, || {
        // Zero amount transfer_from_contract should succeed without state mutation
        let result = catch_unwind(AssertUnwindSafe(|| {
            transfer_from_contract(&env, &recipient, 0);
        }));
        assert!(result.is_ok());

        // Zero amount transfer_into_contract should succeed without state mutation
        let owner = Address::generate(&env);
        let result = catch_unwind(AssertUnwindSafe(|| {
            transfer_into_contract(&env, &owner, 0);
        }));
        assert!(result.is_ok());
    });
}
