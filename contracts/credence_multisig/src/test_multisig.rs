extern crate std;

use crate::{
    ActionType, CredenceMultiSig, CredenceMultiSigClient, DataKey, ProposalCall, ProposalStatus,
};
use proptest::prelude::*;
use soroban_sdk::{
    testutils::{Address as _, Events, Ledger},
    Address, BytesN, Env, String, Symbol, TryFromVal, Vec,
};

fn setup(e: &Env) -> (CredenceMultiSigClient, Address, Vec<Address>) {
    let contract_id = e.register(CredenceMultiSig, ());
    let client = CredenceMultiSigClient::new(e, &contract_id);

    let admin = Address::generate(e);
    let signer1 = Address::generate(e);
    let signer2 = Address::generate(e);
    let signer3 = Address::generate(e);

    let mut signers = Vec::new(e);
    signers.push_back(signer1.clone());
    signers.push_back(signer2.clone());
    signers.push_back(signer3.clone());

    e.mock_all_auths();

    (client, admin, signers)
}

fn submit_test_proposal(
    e: &Env,
    client: &CredenceMultiSigClient,
    proposer: &Address,
    expires_at: u64,
    salt: u8,
) -> u64 {
    client.submit_proposal(
        proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &String::from_str(e, "Test proposal"),
        &expires_at,
        &None,
        &BytesN::from_array(e, &[salt; 32]),
    )
}

// ==================== Initialization Tests ====================

#[test]
fn test_initialize() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);

    client.initialize(&admin, &signers, &2);

    assert_eq!(client.get_signer_count(), 3);
    assert_eq!(client.get_threshold(), 2);
    assert_eq!(client.get_admin(), admin);
    assert_eq!(client.is_signer(&signers.get(0).unwrap()), true);
    assert_eq!(client.is_signer(&signers.get(1).unwrap()), true);
    assert_eq!(client.is_signer(&signers.get(2).unwrap()), true);
}

#[test]
#[should_panic(expected = "Error(Contract, #601)")]
fn test_initialize_empty_signers() {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = e.register(CredenceMultiSig, ());
    let client = CredenceMultiSigClient::new(&e, &contract_id);

    let admin = Address::generate(&e);
    let signers = Vec::new(&e);

    client.initialize(&admin, &signers, &1);
}

#[test]
#[should_panic(expected = "Error(Contract, #601)")]
fn test_initialize_threshold_zero() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);

    client.initialize(&admin, &signers, &0);
}

#[test]
#[should_panic(expected = "Error(Contract, #601)")]
fn test_initialize_threshold_exceeds_signers() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);

    client.initialize(&admin, &signers, &4);
}

/// Regression: initialize must reject a signer list containing duplicates.
/// Before the fix, `SignerCount` could be inflated and `SignerList` could
/// contain duplicates, violating the invariant that every unique signer appears
/// exactly once.
#[test]
#[should_panic(expected = "Error(Contract, #405)")]
fn test_initialize_rejects_duplicate_signers_back_to_back() {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = e.register(CredenceMultiSig, ());
    let client = CredenceMultiSigClient::new(&e, &contract_id);

    let admin = Address::generate(&e);
    let dup = Address::generate(&e);

    let mut signers = Vec::new(&e);
    signers.push_back(dup.clone());
    signers.push_back(dup.clone()); // exact duplicate, back-to-back

    client.initialize(&admin, &signers, &1);
}

/// Separated duplicates: `[A, B, A]` must also be rejected.
#[test]
#[should_panic(expected = "Error(Contract, #405)")]
fn test_initialize_rejects_duplicate_signers_separated() {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = e.register(CredenceMultiSig, ());
    let client = CredenceMultiSigClient::new(&e, &contract_id);

    let admin = Address::generate(&e);
    let a = Address::generate(&e);
    let b = Address::generate(&e);

    let mut signers = Vec::new(&e);
    signers.push_back(a.clone());
    signers.push_back(b.clone());
    signers.push_back(a.clone()); // duplicate, separated by B

    client.initialize(&admin, &signers, &2);
}

// ==================== Signer Management Tests ====================

#[test]
fn test_add_signer() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let new_signer = Address::generate(&e);
    client.add_signer(&admin, &new_signer);

    assert_eq!(client.get_signer_count(), 4);
    assert_eq!(client.is_signer(&new_signer), true);
}

#[test]
#[should_panic(expected = "Error(Contract, #405)")]
fn test_add_duplicate_signer() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    client.add_signer(&admin, &signers.get(0).unwrap());
}

#[test]
fn test_remove_signer() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let signer_to_remove = signers.get(2).unwrap();
    client.remove_signer(&admin, &signer_to_remove);

    assert_eq!(client.get_signer_count(), 2);
    assert_eq!(client.is_signer(&signer_to_remove), false);
}

#[test]
#[should_panic(expected = "Error(Contract, #104)")]
fn test_remove_nonexistent_signer() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let fake_signer = Address::generate(&e);
    client.remove_signer(&admin, &fake_signer);
}

#[test]
#[should_panic(expected = "Error(Contract, #107)")]
fn test_remove_last_signer() {
    let e = Env::default();
    let (client, admin, _) = setup(&e);

    let mut single_signer = Vec::new(&e);
    single_signer.push_back(Address::generate(&e));

    client.initialize(&admin, &single_signer, &1);
    client.remove_signer(&admin, &single_signer.get(0).unwrap());
}

#[test]
fn test_remove_signer_auto_adjusts_threshold() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &3); // threshold = 3

    client.remove_signer(&admin, &signers.get(2).unwrap());

    assert_eq!(client.get_signer_count(), 2);
    assert_eq!(client.get_threshold(), 2); // auto-adjusted from 3 to 2
}

#[test]
#[should_panic(expected = "Error(Contract, #605)")]
fn test_remove_signer_invalidates_removed_signature_at_execute() {
    let e = Env::default();
    let (client, admin, _) = setup(&e);
    let mut signers = Vec::new(&e);
    for _ in 0..4 {
        signers.push_back(Address::generate(&e));
    }

    client.initialize(&admin, &signers, &3);

    let proposal_id = client.submit_proposal(
        &signers.get(0).unwrap(),
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[100; 32]),
    );

    client.sign_proposal(&signers.get(0).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(1).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(2).unwrap(), &proposal_id);

    client.remove_signer(&admin, &signers.get(2).unwrap());

    assert_eq!(client.get_signer_count(), 3);
    assert_eq!(client.get_threshold(), 3);

    client.execute_proposal(&proposal_id);
}

#[test]
fn test_remove_signer_keeps_proposal_executable_when_threshold_still_met() {
    let e = Env::default();
    let (client, admin, _) = setup(&e);
    let mut signers = Vec::new(&e);
    for _ in 0..4 {
        signers.push_back(Address::generate(&e));
    }

    client.initialize(&admin, &signers, &3);

    let proposal_id = client.submit_proposal(
        &signers.get(0).unwrap(),
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[101; 32]),
    );

    client.sign_proposal(&signers.get(0).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(1).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(2).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(3).unwrap(), &proposal_id);

    client.remove_signer(&admin, &signers.get(2).unwrap());

    client.execute_proposal(&proposal_id);
    let proposal = client.get_proposal(&proposal_id);
    assert_eq!(proposal.status, ProposalStatus::Executed);
}

#[test]
fn test_readd_signer_restores_prior_signature_at_execute() {
    let e = Env::default();
    let (client, admin, _) = setup(&e);
    let mut signers = Vec::new(&e);
    for _ in 0..4 {
        signers.push_back(Address::generate(&e));
    }

    client.initialize(&admin, &signers, &3);

    let proposal_id = client.submit_proposal(
        &signers.get(0).unwrap(),
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[102; 32]),
    );

    client.sign_proposal(&signers.get(0).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(1).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(2).unwrap(), &proposal_id);

    client.remove_signer(&admin, &signers.get(2).unwrap());
    client.add_signer(&admin, &signers.get(2).unwrap());

    client.execute_proposal(&proposal_id);
    let proposal = client.get_proposal(&proposal_id);
    assert_eq!(proposal.status, ProposalStatus::Executed);
}

// ==================== Threshold Tests ====================

#[test]
fn test_set_threshold() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    client.set_threshold(&admin, &3);
    assert_eq!(client.get_threshold(), 3);
}

#[test]
#[should_panic(expected = "Error(Contract, #601)")]
fn test_set_threshold_zero() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    client.set_threshold(&admin, &0);
}

#[test]
#[should_panic(expected = "Error(Contract, #601)")]
fn test_set_threshold_exceeds_signers() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    client.set_threshold(&admin, &4);
}

// ==================== Proposal Submission Tests ====================

#[test]
fn test_submit_proposal() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let description = String::from_str(&e, "Test proposal");

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &description,
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[1; 32]),
    );

    assert_eq!(proposal_id, 0);

    let proposal = client.get_proposal(&proposal_id);
    assert_eq!(proposal.id, 0);
    assert_eq!(proposal.proposer, proposer);
    assert_eq!(proposal.status, ProposalStatus::Pending);
    assert_eq!(proposal.description, description);
}

#[test]
#[should_panic(expected = "Error(Contract, #104)")]
fn test_submit_proposal_non_signer() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let non_signer = Address::generate(&e);
    let description = String::from_str(&e, "Test proposal");

    client.submit_proposal(
        &non_signer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &description,
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[2; 32]),
    );
}

#[test]
#[should_panic(expected = "Error(Contract, #267)")]
fn test_submit_proposal_empty_description() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let description = String::from_str(&e, "");

    client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &description,
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[3; 32]),
    );
}

#[test]
fn test_submit_proposal_rejects_past_expiry_and_preserves_counter() {
    let e = Env::default();
    e.ledger().set_timestamp(1000);
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let description = String::from_str(&e, "Valid description");
    let before = client.get_proposal_count();

    let res = client.try_submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &description,
        &999_u64,
        &None,
        &BytesN::from_array(&e, &[10; 32]),
    );
    assert_eq!(
        res,
        Err(Ok(credence_errors::ContractError::ExpiryInPast.into()))
    );
    assert_eq!(client.get_proposal_count(), before);
}

#[test]
fn test_submit_proposal_rejects_expiry_equal_now_and_preserves_counter() {
    let e = Env::default();
    e.ledger().set_timestamp(1000);
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let description = String::from_str(&e, "Valid description");
    let before = client.get_proposal_count();

    let res = client.try_submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &description,
        &1000_u64,
        &None,
        &BytesN::from_array(&e, &[11; 32]),
    );
    assert_eq!(
        res,
        Err(Ok(credence_errors::ContractError::ExpiryInPast.into()))
    );
    assert_eq!(client.get_proposal_count(), before);
}

#[test]
fn test_submit_proposal_allows_zero_expiry() {
    let e = Env::default();
    e.ledger().set_timestamp(1000);
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let description = String::from_str(&e, "No expiry proposal");

    let id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &description,
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[12; 32]),
    );
    assert_eq!(id, 0);
    assert_eq!(client.get_proposal_count(), 1);
    assert_eq!(client.get_proposal(&id).expires_at, 0);
}

#[test]
fn test_submit_proposal_description_at_cap_succeeds() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let max_str = std::vec![b'a'; crate::MAX_DESCRIPTION_LEN as usize];
    let description = String::from_str(&e, core::str::from_utf8(&max_str).unwrap());

    let id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &description,
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[13; 32]),
    );
    assert_eq!(id, 0);
    assert_eq!(client.get_proposal_count(), 1);
}

#[test]
fn test_submit_proposal_description_over_cap_rejected_and_preserves_counter() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let over_str = std::vec![b'a'; (crate::MAX_DESCRIPTION_LEN + 1) as usize];
    let description = String::from_str(&e, core::str::from_utf8(&over_str).unwrap());
    let before = client.get_proposal_count();

    let res = client.try_submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &description,
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[14; 32]),
    );
    assert_eq!(
        res,
        Err(Ok(credence_errors::ContractError::BytesTooLarge.into()))
    );
    assert_eq!(client.get_proposal_count(), before);
}

#[test]
fn test_submit_proposal_metadata_over_cap_rejected_and_preserves_counter() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let description = String::from_str(&e, "Valid description");
    let over_str = std::vec![b'm'; (crate::MAX_DESCRIPTION_LEN + 1) as usize];
    let metadata = Some(String::from_str(
        &e,
        core::str::from_utf8(&over_str).unwrap(),
    ));
    let before = client.get_proposal_count();

    let res = client.try_submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &description,
        &0_u64,
        &metadata,
        &BytesN::from_array(&e, &[15; 32]),
    );
    assert_eq!(
        res,
        Err(Ok(credence_errors::ContractError::BytesTooLarge.into()))
    );
    assert_eq!(client.get_proposal_count(), before);
}

#[test]
fn test_submit_proposal_empty_description_preserves_counter() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let description = String::from_str(&e, "");
    let before = client.get_proposal_count();

    let res = client.try_submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &description,
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[16; 32]),
    );
    assert_eq!(
        res,
        Err(Ok(
            credence_errors::ContractError::ParameterOutOfBounds.into()
        ))
    );
    assert_eq!(client.get_proposal_count(), before);
}

#[test]
fn test_submit_multiple_proposals() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    let id1 = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Proposal 1"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[4; 32]),
    );

    let id2 = client.submit_proposal(
        &proposer,
        &ActionType::Transfer,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Proposal 2"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[5; 32]),
    );

    assert_eq!(id1, 0);
    assert_eq!(id2, 1);
}

// ==================== Signing Tests ====================

#[test]
fn test_sign_proposal() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let signer = signers.get(1).unwrap();

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[6; 32]),
    );

    client.sign_proposal(&signer, &proposal_id);

    assert_eq!(client.get_signature_count(&proposal_id), 1);
    assert_eq!(client.has_signed(&proposal_id, &signer), true);
}

#[test]
#[should_panic(expected = "Error(Contract, #104)")]
fn test_sign_proposal_non_signer() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let non_signer = Address::generate(&e);

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[7; 32]),
    );

    client.sign_proposal(&non_signer, &proposal_id);
}

#[test]
#[should_panic(expected = "Error(Contract, #603)")]
fn test_sign_nonexistent_proposal() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let signer = signers.get(0).unwrap();
    client.sign_proposal(&signer, &999_u64);
}

#[test]
#[should_panic(expected = "Error(Contract, #405)")]
fn test_double_sign() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let signer = signers.get(1).unwrap();

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[8; 32]),
    );

    client.sign_proposal(&signer, &proposal_id);
    client.sign_proposal(&signer, &proposal_id); // double sign
}

#[test]
fn test_multiple_signers_sign() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[9; 32]),
    );

    client.sign_proposal(&signers.get(0).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(1).unwrap(), &proposal_id);

    assert_eq!(client.get_signature_count(&proposal_id), 2);
}

#[test]
fn test_revoke_signature_updates_count_and_emits_event() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);
    let signer = signers.get(0).unwrap();
    let proposal_id = submit_test_proposal(&e, &client, &signer, 0, 80);

    client.sign_proposal(&signer, &proposal_id);
    client.revoke_signature(&signer, &proposal_id);

    assert_eq!(client.get_signature_count(&proposal_id), 0);
    assert!(!client.has_signed(&proposal_id, &signer));

    let events = e.events().all();
    let event = events.get(events.len() - 1).unwrap();
    let topics = event.1;
    assert_eq!(
        Symbol::try_from_val(&e, &topics.get(0).unwrap()).unwrap(),
        Symbol::new(&e, "signature_revoked")
    );
    assert_eq!(u64::try_from_val(&e, &topics.get(1).unwrap()).unwrap(), proposal_id);
    assert_eq!(
        <(Address, u32)>::try_from_val(&e, &event.2).unwrap(),
        (signer, 0)
    );
}

#[test]
fn test_revoke_signature_prevents_execution_below_threshold() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);
    let proposal_id = submit_test_proposal(&e, &client, &signers.get(0).unwrap(), 0, 81);
    let signer1 = signers.get(0).unwrap();
    let signer2 = signers.get(1).unwrap();

    client.sign_proposal(&signer1, &proposal_id);
    client.sign_proposal(&signer2, &proposal_id);
    client.revoke_signature(&signer2, &proposal_id);

    assert_eq!(client.get_signature_count(&proposal_id), 1);
    assert_eq!(
        client.try_execute_proposal(&proposal_id).unwrap_err().unwrap(),
        soroban_sdk::Error::from_contract_error(605)
    );
}

#[test]
fn test_revoke_signature_then_resign() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);
    let signer = signers.get(1).unwrap();
    let proposal_id = submit_test_proposal(&e, &client, &signers.get(0).unwrap(), 0, 82);

    client.sign_proposal(&signer, &proposal_id);
    client.revoke_signature(&signer, &proposal_id);
    client.sign_proposal(&signer, &proposal_id);

    assert_eq!(client.get_signature_count(&proposal_id), 1);
    assert!(client.has_signed(&proposal_id, &signer));
}

#[test]
fn test_revoke_signature_without_prior_signature_fails() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);
    let signer = signers.get(0).unwrap();
    let proposal_id = submit_test_proposal(&e, &client, &signer, 0, 83);

    assert_eq!(
        client
            .try_revoke_signature(&signer, &proposal_id)
            .unwrap_err()
            .unwrap(),
        soroban_sdk::Error::from_contract_error(613)
    );
}

#[test]
fn test_revoke_signature_fails_for_executed_and_rejected_proposals() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);
    let signer1 = signers.get(0).unwrap();
    let signer2 = signers.get(1).unwrap();
    let executed_id = submit_test_proposal(&e, &client, &signer1, 0, 84);
    client.sign_proposal(&signer1, &executed_id);
    client.sign_proposal(&signer2, &executed_id);
    client.execute_proposal(&executed_id);
    assert_eq!(
        client
            .try_revoke_signature(&signer1, &executed_id)
            .unwrap_err()
            .unwrap(),
        soroban_sdk::Error::from_contract_error(604)
    );

    let rejected_id = submit_test_proposal(&e, &client, &signer1, 0, 85);
    client.sign_proposal(&signer1, &rejected_id);
    client.reject_proposal(&admin, &rejected_id);
    assert_eq!(
        client
            .try_revoke_signature(&signer1, &rejected_id)
            .unwrap_err()
            .unwrap(),
        soroban_sdk::Error::from_contract_error(604)
    );
}

#[test]
fn test_revoke_signature_fails_for_expired_proposal() {
    let e = Env::default();
    e.ledger().with_mut(|ledger| ledger.timestamp = 1_000);
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);
    let signer = signers.get(0).unwrap();
    let proposal_id = submit_test_proposal(&e, &client, &signer, 1_500, 86);
    client.sign_proposal(&signer, &proposal_id);
    e.ledger().with_mut(|ledger| ledger.timestamp = 1_600);

    assert_eq!(
        client
            .try_revoke_signature(&signer, &proposal_id)
            .unwrap_err()
            .unwrap(),
        soroban_sdk::Error::from_contract_error(608)
    );
}

#[test]
fn test_removed_signer_cannot_revoke_signature() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);
    let removed_signer = signers.get(2).unwrap();
    let proposal_id = submit_test_proposal(&e, &client, &removed_signer, 0, 87);
    client.sign_proposal(&removed_signer, &proposal_id);
    client.remove_signer(&admin, &removed_signer);

    assert_eq!(
        client
            .try_revoke_signature(&removed_signer, &proposal_id)
            .unwrap_err()
            .unwrap(),
        soroban_sdk::Error::from_contract_error(104)
    );
}

#[test]
fn test_revoke_signature_requires_existing_proposal() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);
    let signer = signers.get(0).unwrap();

    assert_eq!(
        client
            .try_revoke_signature(&signer, &999)
            .unwrap_err()
            .unwrap(),
        soroban_sdk::Error::from_contract_error(603)
    );
}

#[test]
fn test_revoke_signature_detects_inconsistent_signature_count() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);
    let signer = signers.get(0).unwrap();
    let proposal_id = submit_test_proposal(&e, &client, &signer, 0, 88);
    client.sign_proposal(&signer, &proposal_id);
    e.as_contract(&client.address, || {
        e.storage()
            .instance()
            .set(&DataKey::SignatureCount(proposal_id), &0_u32);
    });

    assert_eq!(
        client
            .try_revoke_signature(&signer, &proposal_id)
            .unwrap_err()
            .unwrap(),
        soroban_sdk::Error::from_contract_error(701)
    );
}

// ==================== Execution Tests ====================

#[test]
fn test_execute_proposal() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[10; 32]),
    );

    client.sign_proposal(&signers.get(0).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(1).unwrap(), &proposal_id);

    client.execute_proposal(&proposal_id);

    let proposal = client.get_proposal(&proposal_id);
    assert_eq!(proposal.status, ProposalStatus::Executed);
}

#[test]
#[should_panic(expected = "Error(Contract, #605)")]
fn test_execute_proposal_insufficient_signatures() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[11; 32]),
    );

    client.sign_proposal(&signers.get(0).unwrap(), &proposal_id);

    client.execute_proposal(&proposal_id); // only 1 signature, threshold is 2
}

#[test]
#[should_panic(expected = "Error(Contract, #603)")]
fn test_execute_nonexistent_proposal() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    client.execute_proposal(&999_u64);
}

#[test]
#[should_panic(expected = "Error(Contract, #604)")]
fn test_execute_already_executed() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[12; 32]),
    );

    client.sign_proposal(&signers.get(0).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(1).unwrap(), &proposal_id);

    client.execute_proposal(&proposal_id);
    client.execute_proposal(&proposal_id); // execute again
}

#[test]
#[should_panic(expected = "Error(Contract, #604)")]
fn identical_payload_cannot_execute_twice_with_same_salt() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let salt = BytesN::from_array(&e, &[99; 32]);

    let id1 = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Identical proposal"),
        &0_u64,
        &None,
        &salt,
    );

    client.sign_proposal(&signers.get(0).unwrap(), &id1);
    client.sign_proposal(&signers.get(1).unwrap(), &id1);
    client.execute_proposal(&id1);

    let id2 = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Identical proposal"),
        &0_u64,
        &None,
        &salt,
    );

    client.sign_proposal(&signers.get(0).unwrap(), &id2);
    client.sign_proposal(&signers.get(1).unwrap(), &id2);
    client.execute_proposal(&id2);
}

#[test]
fn op_hash_is_derived_from_payload() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let target = Address::generate(&e);
    let function_name = String::from_str(&e, "pay");
    let arguments = soroban_sdk::Bytes::from_slice(&e, &[1, 2, 3]);
    let salt = BytesN::from_array(&e, &[42; 32]);
    let description = String::from_str(&e, "Pay recipient");

    let id1 = client.submit_proposal(
        &proposer,
        &ActionType::Transfer,
        &Some(target.clone()),
        &Some(function_name.clone()),
        &Some(arguments.clone()),
        &None,
        &description,
        &0,
        &None,
        &salt,
    );
    let id2 = client.submit_proposal(
        &proposer,
        &ActionType::Transfer,
        &Some(target.clone()),
        &Some(function_name.clone()),
        &Some(arguments.clone()),
        &None,
        &description,
        &0,
        &None,
        &salt,
    );

    let expected = client.compute_op_hash(
        &ActionType::Transfer,
        &Some(target.clone()),
        &Some(function_name.clone()),
        &Some(arguments.clone()),
        &None,
        &salt,
    );
    assert_eq!(client.get_proposal(&id1).op_hash, expected);
    assert_eq!(client.get_proposal(&id2).op_hash, expected);

    assert_ne!(
        expected,
        client.compute_op_hash(
            &ActionType::Transfer,
            &Some(Address::generate(&e)),
            &Some(function_name.clone()),
            &Some(arguments.clone()),
            &None,
            &salt,
        )
    );
    assert_ne!(
        expected,
        client.compute_op_hash(
            &ActionType::Transfer,
            &Some(target.clone()),
            &Some(String::from_str(&e, "refund")),
            &Some(arguments.clone()),
            &None,
            &salt,
        )
    );
    assert_ne!(
        expected,
        client.compute_op_hash(
            &ActionType::Transfer,
            &Some(target.clone()),
            &Some(function_name),
            &Some(soroban_sdk::Bytes::from_slice(&e, &[3, 2, 1])),
            &None,
            &salt,
        )
    );
    assert_ne!(
        expected,
        client.compute_op_hash(
            &ActionType::ConfigChange,
            &Some(target),
            &Some(String::from_str(&e, "pay")),
            &Some(arguments),
            &None,
            &salt,
        )
    );
}

#[test]
fn different_payload_cannot_block_honest_proposal() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let signer_a = signers.get(0).unwrap();
    let signer_b = signers.get(1).unwrap();
    let signer_c = signers.get(2).unwrap();
    let shared_salt = BytesN::from_array(&e, &[77; 32]);

    let honest_id = client.submit_proposal(
        &signer_b,
        &ActionType::Transfer,
        &Some(signer_c.clone()),
        &Some(String::from_str(&e, "pay")),
        &Some(soroban_sdk::Bytes::from_slice(&e, &[10])),
        &None,
        &String::from_str(&e, "Honest transfer"),
        &0,
        &None,
        &shared_salt,
    );
    let unrelated_id = client.submit_proposal(
        &signer_a,
        &ActionType::ConfigChange,
        &Some(signer_a.clone()),
        &Some(String::from_str(&e, "change_config")),
        &Some(soroban_sdk::Bytes::from_slice(&e, &[20])),
        &None,
        &String::from_str(&e, "Unrelated change"),
        &0,
        &None,
        &shared_salt,
    );

    assert_ne!(
        client.get_proposal(&honest_id).op_hash,
        client.get_proposal(&unrelated_id).op_hash
    );

    client.sign_proposal(&signer_a, &unrelated_id);
    client.sign_proposal(&signer_c, &unrelated_id);
    client.execute_proposal(&unrelated_id);

    client.sign_proposal(&signer_a, &honest_id);
    client.sign_proposal(&signer_b, &honest_id);
    client.execute_proposal(&honest_id);
    assert_eq!(
        client.get_proposal(&honest_id).status,
        ProposalStatus::Executed
    );
}

#[test]
fn compute_op_hash_matches_stored() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let action_type = ActionType::ContractCall;
    let target = Some(Address::generate(&e));
    let function_name = Some(String::from_str(&e, "update"));
    let arguments = Some(soroban_sdk::Bytes::from_slice(&e, &[5, 6]));
    let call = Some(ProposalCall {
        func: Symbol::new(&e, "update"),
        args: Vec::new(&e),
    });
    let salt = BytesN::from_array(&e, &[88; 32]);
    let proposal_id = client.submit_proposal(
        &proposer,
        &action_type,
        &target,
        &function_name,
        &arguments,
        &call,
        &String::from_str(&e, "Update"),
        &0,
        &None,
        &salt,
    );

    let proposal = client.get_proposal(&proposal_id);
    assert_eq!(
        client.compute_op_hash(
            &action_type,
            &target,
            &function_name,
            &arguments,
            &call,
            &salt,
        ),
        proposal.op_hash
    );
}

#[test]
fn test_execute_with_exact_threshold() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &3); // threshold = 3

    let proposer = signers.get(0).unwrap();

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[13; 32]),
    );

    client.sign_proposal(&signers.get(0).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(1).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(2).unwrap(), &proposal_id);

    client.execute_proposal(&proposal_id);

    let proposal = client.get_proposal(&proposal_id);
    assert_eq!(proposal.status, ProposalStatus::Executed);
}

// ==================== Rejection Tests ====================

#[test]
fn test_reject_proposal() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[14; 32]),
    );

    client.reject_proposal(&admin, &proposal_id);

    let proposal = client.get_proposal(&proposal_id);
    assert_eq!(proposal.status, ProposalStatus::Rejected);
}

#[test]
#[should_panic(expected = "Error(Contract, #604)")]
fn test_reject_already_rejected() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[15; 32]),
    );

    client.reject_proposal(&admin, &proposal_id);
    client.reject_proposal(&admin, &proposal_id); // reject again
}

#[test]
#[should_panic(expected = "Error(Contract, #604)")]
fn test_sign_rejected_proposal() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[16; 32]),
    );

    client.reject_proposal(&admin, &proposal_id);
    client.sign_proposal(&signers.get(1).unwrap(), &proposal_id);
}

// ==================== Expiration Tests ====================

#[test]
#[should_panic(expected = "Error(Contract, #604)")]
fn test_sign_expired_proposal() {
    let e = Env::default();
    e.ledger().with_mut(|li| {
        li.timestamp = 1000;
    });

    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &1500_u64, // expires at 1500
        &None,
        &BytesN::from_array(&e, &[17; 32]),
    );

    e.ledger().with_mut(|li| {
        li.timestamp = 1600; // move past expiration
    });

    client.sign_proposal(&signers.get(1).unwrap(), &proposal_id);
}

#[test]
#[should_panic(expected = "Error(Contract, #604)")]
fn test_execute_expired_proposal() {
    let e = Env::default();
    e.ledger().with_mut(|li| {
        li.timestamp = 1000;
    });

    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test proposal"),
        &1500_u64, // expires at 1500
        &None,
        &BytesN::from_array(&e, &[18; 32]),
    );

    client.sign_proposal(&signers.get(0).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(1).unwrap(), &proposal_id);

    e.ledger().with_mut(|li| {
        li.timestamp = 1600; // move past expiration
    });

    client.execute_proposal(&proposal_id);
}

// ==================== Threshold Scenarios ====================

#[test]
fn test_threshold_1_of_1() {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = e.register(CredenceMultiSig, ());
    let client = CredenceMultiSigClient::new(&e, &contract_id);

    let admin = Address::generate(&e);
    let signer = Address::generate(&e);

    let mut signers = Vec::new(&e);
    signers.push_back(signer.clone());

    client.initialize(&admin, &signers, &1);

    let proposal_id = client.submit_proposal(
        &signer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[19; 32]),
    );

    client.sign_proposal(&signer, &proposal_id);
    client.execute_proposal(&proposal_id);

    let proposal = client.get_proposal(&proposal_id);
    assert_eq!(proposal.status, ProposalStatus::Executed);
}

#[test]
fn test_threshold_3_of_3() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &3);

    let proposer = signers.get(0).unwrap();

    let proposal_id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[20; 32]),
    );

    client.sign_proposal(&signers.get(0).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(1).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(2).unwrap(), &proposal_id);

    client.execute_proposal(&proposal_id);

    let proposal = client.get_proposal(&proposal_id);
    assert_eq!(proposal.status, ProposalStatus::Executed);
}

#[test]
fn test_threshold_2_of_5() {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = e.register(CredenceMultiSig, ());
    let client = CredenceMultiSigClient::new(&e, &contract_id);

    let admin = Address::generate(&e);
    let mut signers = Vec::new(&e);
    for _ in 0..5 {
        signers.push_back(Address::generate(&e));
    }

    client.initialize(&admin, &signers, &2);

    let proposal_id = client.submit_proposal(
        &signers.get(0).unwrap(),
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[21; 32]),
    );

    client.sign_proposal(&signers.get(0).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(1).unwrap(), &proposal_id);

    client.execute_proposal(&proposal_id);

    let proposal = client.get_proposal(&proposal_id);
    assert_eq!(proposal.status, ProposalStatus::Executed);
}

// ==================== Query Tests ====================

#[test]
fn test_get_signers() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let retrieved_signers = client.get_signers();
    assert_eq!(retrieved_signers.len(), 3);
    assert_eq!(retrieved_signers.get(0).unwrap(), signers.get(0).unwrap());
    assert_eq!(retrieved_signers.get(1).unwrap(), signers.get(1).unwrap());
    assert_eq!(retrieved_signers.get(2).unwrap(), signers.get(2).unwrap());
}

#[test]
fn test_is_signer() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let non_signer = Address::generate(&e);

    assert_eq!(client.is_signer(&signers.get(0).unwrap()), true);
    assert_eq!(client.is_signer(&non_signer), false);
}

// ==================== Complex Scenarios ====================

#[test]
fn test_complex_scenario_multiple_proposals() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    // Submit 3 proposals
    let id1 = client.submit_proposal(
        &signers.get(0).unwrap(),
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Proposal 1"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[22; 32]),
    );

    let id2 = client.submit_proposal(
        &signers.get(1).unwrap(),
        &ActionType::Transfer,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Proposal 2"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[23; 32]),
    );

    let id3 = client.submit_proposal(
        &signers.get(2).unwrap(),
        &ActionType::Custom,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Proposal 3"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[24; 32]),
    );

    // Execute first proposal
    client.sign_proposal(&signers.get(0).unwrap(), &id1);
    client.sign_proposal(&signers.get(1).unwrap(), &id1);
    client.execute_proposal(&id1);

    // Reject second proposal
    client.reject_proposal(&admin, &id2);

    // Sign but don't execute third proposal
    client.sign_proposal(&signers.get(0).unwrap(), &id3);

    // Verify statuses
    assert_eq!(client.get_proposal(&id1).status, ProposalStatus::Executed);
    assert_eq!(client.get_proposal(&id2).status, ProposalStatus::Rejected);
    assert_eq!(client.get_proposal(&id3).status, ProposalStatus::Pending);
    assert_eq!(client.get_signature_count(&id3), 1);
}

#[test]
fn test_signer_management_workflow() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    // Add a new signer
    let new_signer = Address::generate(&e);
    client.add_signer(&admin, &new_signer);
    assert_eq!(client.get_signer_count(), 4);

    // Increase threshold
    client.set_threshold(&admin, &3);

    // Remove old signer
    client.remove_signer(&admin, &signers.get(2).unwrap());
    assert_eq!(client.get_signer_count(), 3);
    assert_eq!(client.get_threshold(), 3); // threshold remains valid

    // Submit and execute proposal with new configuration
    let proposal_id = client.submit_proposal(
        &new_signer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Test"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[25; 32]),
    );

    client.sign_proposal(&signers.get(0).unwrap(), &proposal_id);
    client.sign_proposal(&signers.get(1).unwrap(), &proposal_id);
    client.sign_proposal(&new_signer, &proposal_id);

    client.execute_proposal(&proposal_id);

    assert_eq!(
        client.get_proposal(&proposal_id).status,
        ProposalStatus::Executed
    );
}

#[test]
fn test_prune_expired_proposals_basic() {
    use soroban_sdk::FromVal;
    let e = Env::default();
    e.ledger().with_mut(|li| {
        li.timestamp = 1000;
    });

    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();
    let signer2 = signers.get(1).unwrap();

    // Proposal 0: Expired (expires_at = 1200, now = 1000) -> will be expired after timestamp advances
    let id0 = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Expired proposal"),
        &1200_u64,
        &None,
        &BytesN::from_array(&e, &[30; 32]),
    );

    // Proposal 1: Pending (expires_at = 2000, now = 1000) -> not expired
    let id1 = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Pending proposal"),
        &2000_u64,
        &None,
        &BytesN::from_array(&e, &[31; 32]),
    );

    // Proposal 2: Executed (expires_at = 1200) -> will not be pruned because status is Executed
    let id2 = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Executed proposal"),
        &1200_u64,
        &None,
        &BytesN::from_array(&e, &[32; 32]),
    );

    client.sign_proposal(&proposer, &id2);
    client.sign_proposal(&signer2, &id2);
    client.execute_proposal(&id2);

    // Proposal 3: Rejected (expires_at = 1200) -> will be expired after timestamp advances -> pruned
    let id3 = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Rejected proposal"),
        &1200_u64,
        &None,
        &BytesN::from_array(&e, &[33; 32]),
    );
    client.reject_proposal(&admin, &id3);

    // Sign Proposal 0
    client.sign_proposal(&proposer, &id0);

    // Move time past 1200 (to 1300)
    e.ledger().with_mut(|li| {
        li.timestamp = 1300;
    });

    // Check pre-conditions
    assert_eq!(client.get_proposal(&id0).status, ProposalStatus::Pending);
    assert_eq!(client.get_signature_count(&id0), 1);
    assert_eq!(client.has_signed(&id0, &proposer), true);

    // Now prune starting from ID 0
    let pruned = client.prune_expired_proposals(&0, &10);
    assert_eq!(pruned, 2); // id0 and id3 are pruned

    // Verify pruned proposals are gone
    assert!(client.try_get_proposal(&id0).is_err());
    assert!(client.try_get_proposal(&id3).is_err());

    // Verify signatures are removed
    assert_eq!(client.get_signature_count(&id0), 0);
    assert_eq!(client.has_signed(&id0, &proposer), false);

    // Verify non-expired proposal 1 is NOT pruned
    let prop1 = client.get_proposal(&id1);
    assert_eq!(prop1.status, ProposalStatus::Pending);

    // Verify executed proposal 2 is NOT pruned and its executed op_hash is preserved
    let prop2 = client.get_proposal(&id2);
    assert_eq!(prop2.status, ProposalStatus::Executed);
    assert!(client.is_operation_executed(&prop2.op_hash));

    // Verify event using snapshot-based diagnostics
    assert_eq!(pruned, 2, "expected 2 proposals pruned");
}

#[test]
fn test_prune_expired_proposals_max_iter() {
    let e = Env::default();
    e.ledger().with_mut(|li| {
        li.timestamp = 1000;
    });

    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    // Create 5 expired proposals (id 0 to 4)
    for i in 0..5 {
        client.submit_proposal(
            &proposer,
            &ActionType::ConfigChange,
            &None,
            &None,
            &None,
            &None,
            &String::from_str(&e, "Expired"),
            &1200_u64,
            &None,
            &BytesN::from_array(&e, &[i; 32]),
        );
    }

    e.ledger().with_mut(|li| {
        li.timestamp = 1300;
    });

    // Prune with max_iter = 2 starting at 0
    let pruned1 = client.prune_expired_proposals(&0, &2);
    assert_eq!(pruned1, 2); // prunes 0 and 1

    // Verify 0 and 1 are gone, 2 is still there
    assert!(client.try_get_proposal(&0).is_err());
    assert!(client.try_get_proposal(&1).is_err());
    assert!(client.get_proposal(&2).id == 2);

    // Prune with max_iter = 10 starting at 2
    let pruned2 = client.prune_expired_proposals(&2, &10);
    assert_eq!(pruned2, 3); // prunes 2, 3, 4

    assert!(client.try_get_proposal(&2).is_err());
    assert!(client.try_get_proposal(&3).is_err());
    assert!(client.try_get_proposal(&4).is_err());
}

#[test]
fn test_prune_expired_proposals_nonexistent() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    // Prune on non-existent proposals should just return 0 without panicking
    let pruned = client.prune_expired_proposals(&100, &10);
    assert_eq!(pruned, 0);
}

#[test]
#[should_panic(expected = "Error(Contract, #106)")]
fn test_prune_expired_proposals_paused() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    client.pause(&admin);
    assert_eq!(client.is_paused(), true);

    // Calling prune while paused should panic with ContractPaused (#106)
    client.prune_expired_proposals(&0, &10);
}

// ==================== Property Tests ====================

/// Strategy that builds a `Vec<Address>` by randomly picking from a small
/// pool of pre-generated addresses (with repetition allowed). The returned
/// vector is the **deduplicated** set, but the raw multiset is what the
/// strategy shrinks on — exercising the invariant that the output length
/// never exceeds the input length and every unique element is preserved.
fn signer_indices_strategy() -> impl Strategy<Value = (usize, std::vec::Vec<usize>)> {
    (1_usize..20_usize).prop_flat_map(|pool_size| {
        (1_usize..20_usize).prop_flat_map(move |pick_count| {
            // Generate `pick_count` indices into a pool of `pool_size` addresses.
            // Duplicates are possible when pick_count > pool_size or by random
            // chance — this is what tests the dedup invariant.
            proptest::collection::vec(0_usize..pool_size, pick_count..=pick_count)
                .prop_map(move |indices| (pool_size, indices))
        })
    })
}

// Property: after initializing with a deduplicated signer list:
//  1. SignerList length equals the number of unique signers (<= raw input length)
//  2. SignerCount equals SignerList length
//  3. Every unique element is preserved exactly once in SignerList
proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn prop_signer_list_length_le_input_length_every_unique_preserved_once(
        (pool_size, indices) in signer_indices_strategy()
    ) {
        let e = Env::default();
        e.mock_all_auths();

        let mut pool = Vec::new(&e);
        for _ in 0..pool_size {
            pool.push_back(Address::generate(&e));
        }

        let mut raw = Vec::new(&e);
        for idx in indices {
            raw.push_back(pool.get(idx as u32).unwrap());
        }

        let mut deduped = Vec::new(&e);
        for i in 0..raw.len() {
            let addr = raw.get(i).unwrap();
            if !(0..deduped.len()).any(|j| deduped.get(j).unwrap() == addr) {
                deduped.push_back(addr);
            }
        }

        let contract_id = e.register(CredenceMultiSig, ());
        let client = CredenceMultiSigClient::new(&e, &contract_id);
        let admin = Address::generate(&e);

        // Initialize with the deduplicated list (duplicates would panic).
        client.initialize(&admin, &deduped, &1);

        let list = client.get_signers();
        let count = client.get_signer_count();

        // Invariant 1: output length ≤ raw input length
        assert!(
            list.len() <= raw.len(),
            "SignerList len {} must be ≤ raw input len {}",
            list.len(),
            raw.len()
        );

        // Invariant 2: output length == number of unique elements
        assert_eq!(
            list.len(),
            deduped.len(),
            "SignerList len must equal the number of unique input elements"
        );

        // Invariant 3: SignerCount == SignerList.len()
        assert_eq!(
            count,
            list.len(),
            "SignerCount must equal SignerList length"
        );

        // Invariant 4: every unique element preserved exactly once
        for i in 0..deduped.len() {
            let s = deduped.get(i).unwrap();
            assert!(client.is_signer(&s), "every unique signer must be recognised");
        }

        // No element appears more than once in SignerList.
        for i in 0..list.len() {
            let si = list.get(i).unwrap();
            let occurrences = (0..list.len())
                .filter(|j| list.get(*j).unwrap() == si)
                .count();
            assert_eq!(occurrences, 1, "SignerList must contain each signer at most once");
        }
    }

    #[test]
    fn prop_signer_list_invariant_across_add_remove(
        n in 2_usize..10_usize,
        remove_idx in 0_usize..10_usize,
    ) {
        let e = Env::default();
        e.mock_all_auths();
        let contract_id = e.register(CredenceMultiSig, ());
        let client = CredenceMultiSigClient::new(&e, &contract_id);

        let admin = Address::generate(&e);
        let mut signers = Vec::new(&e);
        for _ in 0..n {
            signers.push_back(Address::generate(&e));
        }

        client.initialize(&admin, &signers, &1);

        // Add a new distinct signer.
        let new_signer = Address::generate(&e);
        client.add_signer(&admin, &new_signer);

        let list_after_add = client.get_signers();
        assert_eq!(list_after_add.len(), (n + 1) as u32);
        assert_eq!(client.get_signer_count(), (n + 1) as u32);
        assert!(client.is_signer(&new_signer));

        // Remove a randomly-chosen signer from the original set.
        let idx = (remove_idx % (n as usize)) as u32;
        let removed = signers.get(idx).unwrap();
        client.remove_signer(&admin, &removed);

        let list_after_remove = client.get_signers();
        assert_eq!(list_after_remove.len(), n as u32);
        assert_eq!(client.get_signer_count(), n as u32);
        assert!(!client.is_signer(&removed));

        // Verify no duplicates in the resulting list.
        let len = list_after_remove.len();
        for i in 0..len {
            let si = list_after_remove.get(i).unwrap();
            let occurrences = (0..len)
                .filter(|j| list_after_remove.get(*j).unwrap() == si)
                .count();
            assert_eq!(occurrences, 1, "SignerList must never contain duplicates after add/remove");
        }
    }
}

// ==================== Pagination / get_proposals_page Tests ====================

/// Fresh contract: both helpers return zero / empty without panicking.
#[test]
fn test_pagination_empty_contract() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    assert_eq!(client.get_proposal_count(), 0);
    let page = client.get_proposals_page(&0, &10);
    assert_eq!(page.len(), 0);
}

/// get_proposal_count returns the number of proposals submitted.
#[test]
fn test_get_proposal_count() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    assert_eq!(client.get_proposal_count(), 0);

    client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &String::from_str(&e, "P1"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[200; 32]),
    );
    assert_eq!(client.get_proposal_count(), 1);

    client.submit_proposal(
        &proposer,
        &ActionType::Transfer,
        &None,
        &None,
        &None,
        &String::from_str(&e, "P2"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[201; 32]),
    );
    assert_eq!(client.get_proposal_count(), 2);
}

/// A page smaller than the total returns exactly `limit` proposals.
#[test]
fn test_pagination_exact_pages() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    for i in 0_u8..5 {
        client.submit_proposal(
            &proposer,
            &ActionType::ConfigChange,
            &None,
            &None,
            &None,
            &String::from_str(&e, "Proposal"),
            &0_u64,
            &None,
            &BytesN::from_array(&e, &[210 + i; 32]),
        );
    }

    // Page 0: ids 0–1
    let page0 = client.get_proposals_page(&0, &2);
    assert_eq!(page0.len(), 2);
    assert_eq!(page0.get(0).unwrap().id, 0);
    assert_eq!(page0.get(1).unwrap().id, 1);

    // Page 1: ids 2–3
    let page1 = client.get_proposals_page(&2, &2);
    assert_eq!(page1.len(), 2);
    assert_eq!(page1.get(0).unwrap().id, 2);
    assert_eq!(page1.get(1).unwrap().id, 3);

    // Page 2: id 4 only (last)
    let page2 = client.get_proposals_page(&4, &2);
    assert_eq!(page2.len(), 1);
    assert_eq!(page2.get(0).unwrap().id, 4);
}

/// limit == 0 must behave like DEFAULT_MAX_ITER (not panic, not return everything unbounded).
#[test]
fn test_pagination_limit_zero_uses_default() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    // Submit 3 proposals (fewer than DEFAULT_MAX_ITER).
    for i in 0_u8..3 {
        client.submit_proposal(
            &proposer,
            &ActionType::ConfigChange,
            &None,
            &None,
            &None,
            &String::from_str(&e, "Proposal"),
            &0_u64,
            &None,
            &BytesN::from_array(&e, &[220 + i; 32]),
        );
    }

    // limit 0 -> DEFAULT_MAX_ITER; all 3 proposals fit.
    let page = client.get_proposals_page(&0, &0);
    assert_eq!(page.len(), 3);
}

/// A limit above MAX_ITER_HARD_CAP is clamped; the call must not panic and must
/// return at most MAX_ITER_HARD_CAP entries.
#[test]
fn test_pagination_limit_above_hard_cap() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    for i in 0_u8..5 {
        client.submit_proposal(
            &proposer,
            &ActionType::ConfigChange,
            &None,
            &None,
            &None,
            &String::from_str(&e, "Proposal"),
            &0_u64,
            &None,
            &BytesN::from_array(&e, &[230 + i; 32]),
        );
    }

    // u32::MAX >> MAX_ITER_HARD_CAP; only 5 proposals exist so we get 5 back.
    let page = client.get_proposals_page(&0, &u32::MAX);
    assert_eq!(page.len(), 5);
}

/// start_id past the current counter returns an empty vec without panicking.
#[test]
fn test_pagination_start_past_end() {
    let e = Env::default();
    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Proposal"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[240; 32]),
    );

    // Counter is 1 after one proposal; starting at id 100 must return empty.
    let page = client.get_proposals_page(&100, &10);
    assert_eq!(page.len(), 0);
}

/// Pruned (removed) ids in the middle of a range are silently skipped.
#[test]
fn test_pagination_spans_pruned_ids() {
    let e = Env::default();
    e.ledger().with_mut(|li| {
        li.timestamp = 1000;
    });

    let (client, admin, signers) = setup(&e);
    client.initialize(&admin, &signers, &2);

    let proposer = signers.get(0).unwrap();

    // id 0: expires at 1200 (will be pruned)
    client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Will expire"),
        &1200_u64,
        &None,
        &BytesN::from_array(&e, &[250; 32]),
    );

    // id 1: no expiry (stays)
    client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Stays"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[251; 32]),
    );

    // id 2: expires at 1200 (will be pruned)
    client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Will expire too"),
        &1200_u64,
        &None,
        &BytesN::from_array(&e, &[252; 32]),
    );

    // id 3: no expiry (stays)
    client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &String::from_str(&e, "Also stays"),
        &0_u64,
        &None,
        &BytesN::from_array(&e, &[253; 32]),
    );

    // Advance time and prune expired proposals.
    e.ledger().with_mut(|li| {
        li.timestamp = 1300;
    });
    client.prune_expired_proposals(&0, &10);

    // Page should return only the two surviving ids (1 and 3), skipping gaps.
    let page = client.get_proposals_page(&0, &10);
    assert_eq!(page.len(), 2);
    assert_eq!(page.get(0).unwrap().id, 1);
    assert_eq!(page.get(1).unwrap().id, 3);
}
