#![cfg(test)]

use super::*;
use credence_errors::ContractError;
use interfaces::governable::GovernableClient;
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, Env, Error};

fn setup() -> (Env, Address, CredenceDelegationClient<'static>) {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let contract_id = env.register(CredenceDelegation, ());
    let client = CredenceDelegationClient::new(&env, &contract_id);
    client.initialize(&admin);
    (env, admin, client)
}

fn contract_error(error: ContractError) -> Error {
    Error::from_contract_error(error as u32)
}

#[test]
fn admin_transfer_requires_proposal_and_acceptance() {
    let (env, admin, client) = setup();
    let new_admin = Address::generate(&env);

    client.propose_admin(&admin, &new_admin);
    assert_eq!(client.get_admin(), admin);
    assert_eq!(client.get_pending_admin(), Some(new_admin.clone()));

    client.accept_admin(&new_admin);
    assert_eq!(client.get_admin(), new_admin);
    assert_eq!(client.get_pending_admin(), None);
}

#[test]
fn wrong_acceptor_is_rejected() {
    let (env, admin, client) = setup();
    let new_admin = Address::generate(&env);
    let wrong_admin = Address::generate(&env);

    client.propose_admin(&admin, &new_admin);
    assert_eq!(
        client.try_accept_admin(&wrong_admin),
        Err(Ok(contract_error(ContractError::NotAdmin)))
    );
    assert_eq!(client.get_admin(), admin);
    assert_eq!(client.get_pending_admin(), Some(new_admin));
}

#[test]
fn current_admin_can_cancel_proposal() {
    let (env, admin, client) = setup();
    let new_admin = Address::generate(&env);

    client.propose_admin(&admin, &new_admin);
    client.cancel_admin_proposal(&admin);

    assert_eq!(client.get_pending_admin(), None);
    assert_eq!(
        client.try_accept_admin(&new_admin),
        Err(Ok(contract_error(ContractError::NoPendingAdmin)))
    );
}

#[test]
fn proposing_current_admin_is_rejected() {
    let (_env, admin, client) = setup();

    assert_eq!(
        client.try_propose_admin(&admin, &admin),
        Err(Ok(contract_error(ContractError::AdminUnchanged)))
    );
}

#[test]
fn old_admin_loses_verifier_registration_rights_after_transfer() {
    let (env, old_admin, client) = setup();
    let new_admin = Address::generate(&env);
    let verifier = Address::generate(&env);

    client.propose_admin(&old_admin, &new_admin);
    client.accept_admin(&new_admin);

    assert_eq!(
        client.try_register_verifier(&old_admin, &0, &verifier),
        Err(Ok(contract_error(ContractError::NotAdmin)))
    );

    client.register_verifier(&new_admin, &0, &verifier);
    assert_eq!(client.get_verifier(&0), Some(verifier));
}

#[test]
fn governable_set_admin_only_proposes_transfer() {
    let (env, admin, client) = setup();
    let governable = GovernableClient::new(&env, &client.address);
    let new_admin = Address::generate(&env);

    governable.set_admin(&new_admin);

    assert_eq!(governable.get_admin(), admin);
    assert_eq!(client.get_pending_admin(), Some(new_admin));
}
