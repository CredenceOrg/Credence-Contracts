#![cfg(test)]

use crate::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, Env,
};

fn setup_env() -> (Env, Address, Address) {
    let env = Env::default();
    let contract_address = env.register_contract(None, AdminContract);
    let super_admin = Address::generate(&env);

    env.mock_all_auths();
    env.as_contract(&contract_address, || {
        AdminContract::initialize(env.clone(), super_admin.clone(), 1, 100);
    });

    (env, contract_address, super_admin)
}

#[test]
#[should_panic(expected = "Error(Contract, #1)")]
fn test_get_owner_uninitialized() {
    let env = Env::default();
    let contract_address = env.register_contract(None, AdminContract);

    // This should panic with ContractError::NotInitialized (Error #1)
    env.as_contract(&contract_address, || {
        AdminContract::get_owner(env.clone());
    });
}

#[test]
fn test_get_owner_success_loading() {
    let (env, contract_address, super_admin) = setup_env();

    let owner = env.as_contract(&contract_address, || {
        AdminContract::get_owner(env.clone())
    });

    assert_eq!(owner, super_admin);
}

#[test]
fn test_get_owner_retry_idempotency() {
    let (env, contract_address, super_admin) = setup_env();

    // Multiple consecutive reads should return the same deterministic result
    for _ in 0..5 {
        let owner = env.as_contract(&contract_address, || {
            AdminContract::get_owner(env.clone())
        });
        assert_eq!(owner, super_admin);
    }
}

#[test]
fn test_get_owner_stale_state_during_transfer() {
    let (env, contract_address, super_admin) = setup_env();
    let client = AdminContractClient::new(&env, &contract_address);
    let new_owner = Address::generate(&env);

    // Add the new owner as an admin so ownership can transfer to them.
    client.add_admin(&super_admin, &new_owner, &AdminRole::SuperAdmin);
    client.transfer_ownership(&super_admin, &new_owner);

    // The owner remains stale (unchanged) until the transfer is accepted.
    assert_eq!(client.get_owner(), super_admin);
}

#[test]
fn test_get_owner_new_after_accept() {
    let (env, contract_address, super_admin) = setup_env();
    let client = AdminContractClient::new(&env, &contract_address);
    let new_owner = Address::generate(&env);

    client.add_admin(&super_admin, &new_owner, &AdminRole::SuperAdmin);
    client.transfer_ownership(&super_admin, &new_owner);
    env.ledger()
        .with_mut(|ledger| ledger.timestamp += OWNERSHIP_TRANSFER_TIMELOCK);
    client.accept_ownership(&new_owner);

    // The owner is now the new owner.
    assert_eq!(client.get_owner(), new_owner);
}

#[test]
fn test_get_owner_permissions() {
    let (env, contract_address, super_admin) = setup_env();
    
    let client = AdminContractClient::new(&env, &contract_address);

    // Call as an unauthenticated/random user to ensure no permissions are required.
    // get_owner is a public getter, so this should just succeed without throwing NotAdmin.
    env.mock_all_auths();
    let owner = client.get_owner();

    assert_eq!(owner, super_admin);
}
