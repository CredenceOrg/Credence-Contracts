#![cfg(test)]

use crate::*;
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, Env, String, Vec};

fn setup(threshold: u32) -> (Env, CredenceMultiSigClient<'static>, Address, Vec<Address>) {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let id = env.register_contract(None, CredenceMultiSig);
    let client = CredenceMultiSigClient::new(&env, &id);
    let mut signers = Vec::new(&env);
    signers.push_back(Address::generate(&env));
    signers.push_back(Address::generate(&env));
    client.initialize(&admin, &signers, &threshold);
    (env, client, admin, signers)
}

fn approve(client: &CredenceMultiSigClient, signers: &Vec<Address>, id: u64) {
    for signer in signers.iter().take(2) {
        client.sign_proposal(&signer, &id);
    }
    client.execute_proposal(&id);
}

#[test]
fn governance_proposal_adds_signer_and_locks_admin_path() {
    let (env, client, admin, signers) = setup(2);
    client.lock_admin_governance(&admin);
    assert!(client.is_admin_governance_locked());
    let new_signer = Address::generate(&env);
    let id = client.submit_governance_proposal(
        &signers.get(0).unwrap(),
        &GovernanceAction::AddSigner(new_signer.clone()),
        &String::from_str(&env, "Add signer"),
        &0,
        &soroban_sdk::BytesN::from_array(&env, &[5; 32]),
    );
    approve(&client, &signers, id);
    assert!(client.is_signer(&new_signer));
    assert!(client
        .try_add_signer(&admin, &Address::generate(&env))
        .is_err());
}

#[test]
fn governance_proposal_removes_signer_and_auto_adjusts_threshold() {
    let (env, client, admin, signers) = setup(2);
    let extra = Address::generate(&env);
    client.add_signer(&admin, &extra);
    client.lock_admin_governance(&admin);
    let id = client.submit_governance_proposal(
        &signers.get(0).unwrap(),
        &GovernanceAction::RemoveSigner(extra.clone()),
        &String::from_str(&env, "Remove signer"),
        &0,
        &soroban_sdk::BytesN::from_array(&env, &[6; 32]),
    );
    approve(&client, &signers, id);
    assert!(!client.is_signer(&extra));
    assert_eq!(client.get_threshold(), 2);
    assert!(client.try_set_threshold(&admin, &1).is_err());
}

#[test]
fn governance_proposal_sets_threshold() {
    let (env, client, admin, signers) = setup(2);
    client.add_signer(&admin, &Address::generate(&env));
    client.lock_admin_governance(&admin);
    let id = client.submit_governance_proposal(
        &signers.get(0).unwrap(),
        &GovernanceAction::SetThreshold(3),
        &String::from_str(&env, "Set threshold"),
        &0,
        &soroban_sdk::BytesN::from_array(&env, &[7; 32]),
    );
    approve(&client, &signers, id);
    assert_eq!(client.get_threshold(), 3);
}
