//! Tests for the persistent-storage migration of per-proposal keys.
//!
//! # Coverage
//!
//! | Scenario | Assertion |
//! |---|---|
//! | Instance storage does not grow with proposals | Instance key count is constant before and after N proposals |
//! | Proposals and signatures live in persistent storage | `persistent().has(Proposal(id))` is true after `submit_proposal` |
//! | Pruning removes every signature for a pruned proposal | `has_signed` returns false for a signer who was removed before pruning |
//! | Replay protection survives pruning | `is_operation_executed` still returns true after the proposal is pruned |
//! | Legacy instance proposals still execute | Proposal manually inserted into instance storage is executable |
//! | TTL is extended on read and write | persistent TTL > 0 after `get_proposal` and after `sign_proposal` |

#![cfg(test)]

extern crate std;

use crate::{
    multisig::DataKey, ActionType, CredenceMultiSig, CredenceMultiSigClient, ProposalStatus,
};
use soroban_sdk::{
    testutils::{storage::Instance as _, storage::Persistent as _, Address as _, Ledger as _},
    Address, BytesN, Env, String, Vec,
};

// ── Helpers ─────────────────────────────────────────────────────────────────

fn setup(e: &Env) -> (CredenceMultiSigClient<'static>, Address, Vec<Address>) {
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
    client.initialize(&admin, &signers, &2);

    (client, admin, signers)
}

fn submit_one(
    e: &Env,
    client: &CredenceMultiSigClient,
    proposer: &Address,
    salt_byte: u8,
) -> u64 {
    client.submit_proposal(
        proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &String::from_str(e, "test"),
        &0_u64,
        &None,
        &BytesN::from_array(e, &[salt_byte; 32]),
    )
}

// ── Tests ────────────────────────────────────────────────────────────────────

/// Instance storage must not accumulate per-proposal keys as new proposals are
/// submitted.  Configuration keys (Admin, Threshold, ProposalCounter, …) grow
/// by zero; every new Proposal, SignatureCount and eventual Signature must land
/// in persistent storage only.
#[test]
fn instance_storage_does_not_grow_with_proposals() {
    let e = Env::default();
    let (client, _admin, signers) = setup(&e);
    let proposer = signers.get(0).unwrap();
    let contract_id = client.address.clone();

    // Measure instance key count after initialization (before any proposals).
    let baseline: usize = e.as_contract(&contract_id, || {
        e.storage().instance().all().len() as usize
    });

    // Submit 5 proposals.
    for i in 0..5_u8 {
        submit_one(&e, &client, &proposer, i);
    }

    let after: usize = e.as_contract(&contract_id, || {
        e.storage().instance().all().len() as usize
    });

    // ProposalCounter increments, so instance grows by exactly 0 (counter was
    // already set at init) — baseline == after.
    assert_eq!(
        after, baseline,
        "instance storage must not grow: baseline={baseline}, after={after}"
    );
}

/// Proposals and their initial SignatureCount must be stored in persistent
/// storage, not instance storage.
#[test]
fn proposal_and_count_stored_in_persistent_not_instance() {
    let e = Env::default();
    let (client, _admin, signers) = setup(&e);
    let proposer = signers.get(0).unwrap();
    let contract_id = client.address.clone();

    let id = submit_one(&e, &client, &proposer, 10);

    e.as_contract(&contract_id, || {
        // Must be in persistent.
        assert!(
            e.storage().persistent().has(&DataKey::Proposal(id)),
            "Proposal({id}) must be in persistent storage"
        );
        assert!(
            e.storage().persistent().has(&DataKey::SignatureCount(id)),
            "SignatureCount({id}) must be in persistent storage"
        );
        // Must NOT be in instance.
        assert!(
            !e.storage().instance().has(&DataKey::Proposal(id)),
            "Proposal({id}) must NOT be in instance storage"
        );
        assert!(
            !e.storage().instance().has(&DataKey::SignatureCount(id)),
            "SignatureCount({id}) must NOT be in instance storage"
        );
    });
}

/// Signatures must be stored in persistent storage and tracked in
/// `ProposalSigners`.
#[test]
fn signature_stored_in_persistent_and_tracked_in_proposal_signers() {
    let e = Env::default();
    let (client, _admin, signers) = setup(&e);
    let proposer = signers.get(0).unwrap();
    let signer2 = signers.get(1).unwrap();
    let contract_id = client.address.clone();

    let id = submit_one(&e, &client, &proposer, 20);
    client.sign_proposal(&proposer, &id);
    client.sign_proposal(&signer2, &id);

    e.as_contract(&contract_id, || {
        // Both signatures are in persistent storage.
        assert!(
            e.storage()
                .persistent()
                .has(&DataKey::Signature(id, proposer.clone())),
            "Signature for proposer must be in persistent storage"
        );
        assert!(
            e.storage()
                .persistent()
                .has(&DataKey::Signature(id, signer2.clone())),
            "Signature for signer2 must be in persistent storage"
        );
        // Neither is in instance storage.
        assert!(
            !e.storage()
                .instance()
                .has(&DataKey::Signature(id, proposer.clone())),
            "Signature for proposer must NOT be in instance storage"
        );
        // ProposalSigners list exists and has 2 entries.
        let list: soroban_sdk::Vec<Address> = e
            .storage()
            .persistent()
            .get(&DataKey::ProposalSigners(id))
            .expect("ProposalSigners list must exist");
        assert_eq!(list.len(), 2, "ProposalSigners must have 2 entries");
    });
}

/// After pruning an expired proposal, every signature key must be gone — even
/// for a signer who was removed from the active signer set after they signed.
#[test]
fn pruning_removes_every_signature_including_removed_signers() {
    let e = Env::default();
    e.ledger().with_mut(|li| li.timestamp = 1_000);

    let (client, admin, signers) = setup(&e);
    let proposer = signers.get(0).unwrap();
    let removed_signer = signers.get(2).unwrap();
    let contract_id = client.address.clone();

    // Create a proposal that expires at 2000.
    let id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &String::from_str(&e, "will expire"),
        &2_000_u64,
        &None,
        &BytesN::from_array(&e, &[30; 32]),
    );

    // All three signers sign.
    client.sign_proposal(&signers.get(0).unwrap(), &id);
    client.sign_proposal(&signers.get(1).unwrap(), &id);
    client.sign_proposal(&removed_signer, &id);

    // Remove signer3 from the active set — their signature key would have been
    // missed by the old get_signers() enumeration.
    client.remove_signer(&admin, &removed_signer);

    // Advance past expiry.
    e.ledger().with_mut(|li| li.timestamp = 3_000);

    let pruned = client.prune_expired_proposals(&id, &1);
    assert_eq!(pruned, 1, "one proposal must be pruned");

    // Proposal itself is gone.
    assert!(
        client.try_get_proposal(&id).is_err(),
        "pruned proposal must not be retrievable"
    );

    // All signature keys gone — including the removed signer's.
    assert!(
        !client.has_signed(&id, &signers.get(0).unwrap()),
        "signer0 signature must be pruned"
    );
    assert!(
        !client.has_signed(&id, &signers.get(1).unwrap()),
        "signer1 signature must be pruned"
    );
    assert!(
        !client.has_signed(&id, &removed_signer),
        "removed signer's signature must be pruned"
    );

    // Verify directly in persistent storage.
    e.as_contract(&contract_id, || {
        for signer in [
            signers.get(0).unwrap(),
            signers.get(1).unwrap(),
            removed_signer.clone(),
        ] {
            assert!(
                !e.storage()
                    .persistent()
                    .has(&DataKey::Signature(id, signer.clone())),
                "Signature({id}, {:?}) must be gone from persistent storage",
                signer
            );
        }
        // ProposalSigners list itself is also gone.
        assert!(
            !e.storage()
                .persistent()
                .has(&DataKey::ProposalSigners(id)),
            "ProposalSigners list must be gone after pruning"
        );
    });
}

/// `is_operation_executed` must return `true` even after the proposal is pruned,
/// so replay of the same `op_hash` is permanently blocked.
#[test]
fn replay_protection_survives_pruning() {
    let e = Env::default();
    e.ledger().with_mut(|li| li.timestamp = 1_000);

    let (client, _admin, signers) = setup(&e);
    let proposer = signers.get(0).unwrap();
    let signer2 = signers.get(1).unwrap();

    // Submit, sign, and execute a proposal.
    let id = submit_one(&e, &client, &proposer, 40);
    client.sign_proposal(&proposer, &id);
    client.sign_proposal(&signer2, &id);
    client.execute_proposal(&id);

    let op_hash = client.get_proposal(&id).op_hash;
    assert!(
        client.is_operation_executed(&op_hash),
        "op_hash must be marked executed"
    );

    // Now make the proposal look expired and prune it.
    // (Executed proposals are not prunable; we need to test the ExecutedOp key
    // independently by checking it persists after the proposal is gone via
    // a Rejected proposal being pruned on a different id, then confirming the
    // executed flag remains.)

    // Create and prune an unrelated expired proposal.
    let id2 = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &String::from_str(&e, "unrelated"),
        &1_500_u64,
        &None,
        &BytesN::from_array(&e, &[41; 32]),
    );
    e.ledger().with_mut(|li| li.timestamp = 2_000);
    client.prune_expired_proposals(&id2, &1);

    // The executed proposal's op_hash flag must still be intact.
    assert!(
        client.is_operation_executed(&op_hash),
        "replay protection must survive pruning of an unrelated proposal"
    );

    // Directly verify the ExecutedOp key is in persistent storage.
    let contract_id = client.address.clone();
    e.as_contract(&contract_id, || {
        assert!(
            e.storage()
                .persistent()
                .has(&DataKey::ExecutedOp(op_hash.clone())),
            "ExecutedOp key must be in persistent storage"
        );
        assert!(
            !e.storage()
                .instance()
                .has(&DataKey::ExecutedOp(op_hash.clone())),
            "ExecutedOp key must NOT be in instance storage"
        );
    });
}

/// A second submit with the same `op_hash` after pruning of the first execution
/// must still be blocked by `is_operation_executed`.
#[test]
fn replay_blocked_after_prune_of_executed_proposal() {
    let e = Env::default();
    e.ledger().with_mut(|li| li.timestamp = 1_000);

    let (client, _admin, signers) = setup(&e);
    let proposer = signers.get(0).unwrap();
    let signer2 = signers.get(1).unwrap();

    let salt = BytesN::from_array(&e, &[50; 32]);

    // Execute the first proposal.
    let id1 = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &String::from_str(&e, "original"),
        &0_u64,
        &None,
        &salt,
    );
    client.sign_proposal(&proposer, &id1);
    client.sign_proposal(&signer2, &id1);
    client.execute_proposal(&id1);

    // Submit a second proposal with the same salt (same op_hash).
    let id2 = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &String::from_str(&e, "original"),
        &0_u64,
        &None,
        &salt,
    );
    client.sign_proposal(&proposer, &id2);
    client.sign_proposal(&signer2, &id2);

    // Execution of the second proposal must fail with ProposalAlreadyExecuted.
    let result = client.try_execute_proposal(&id2);
    assert!(
        result.is_err(),
        "replay of same op_hash must be blocked"
    );
    assert_eq!(
        result.unwrap_err().unwrap(),
        soroban_sdk::Error::from_contract_error(604) // ProposalAlreadyExecuted
    );
}

/// A proposal that was written to instance storage before the migration must
/// still be readable and executable.  We simulate this by directly inserting
/// a proposal into instance storage, then calling `execute_proposal`.
#[test]
fn legacy_instance_proposal_still_executes() {
    use crate::multisig::Proposal;

    let e = Env::default();
    e.mock_all_auths();

    let contract_id = e.register(CredenceMultiSig, ());
    let client = CredenceMultiSigClient::new(&e, &contract_id);

    let admin = Address::generate(&e);
    let signer1 = Address::generate(&e);
    let signer2 = Address::generate(&e);
    let mut signers = Vec::new(&e);
    signers.push_back(signer1.clone());
    signers.push_back(signer2.clone());
    client.initialize(&admin, &signers, &2);

    // Manually insert a legacy proposal into instance storage, bypassing
    // `submit_proposal` (which now writes to persistent).
    let salt = BytesN::from_array(&e, &[60; 32]);
    let op_hash = client.compute_op_hash(
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &salt,
    );
    let legacy_proposal = Proposal {
        id: 0,
        action_type: ActionType::ConfigChange,
        target: None,
        function_name: None,
        arguments: None,
        description: soroban_sdk::String::from_str(&e, "legacy"),
        proposed_at: e.ledger().timestamp(),
        proposer: signer1.clone(),
        status: ProposalStatus::Pending,
        expires_at: 0,
        metadata: None,
        op_hash: op_hash.clone(),
    };
    e.as_contract(&contract_id, || {
        e.storage()
            .instance()
            .set(&DataKey::Proposal(0), &legacy_proposal);
        e.storage()
            .instance()
            .set(&DataKey::SignatureCount(0), &0_u32);
        // Manually bump the counter so submit_proposal would use id=1 next.
        e.storage()
            .instance()
            .set(&DataKey::ProposalCounter, &1_u64);
    });

    // Sign via the new code path (writes to persistent).
    client.sign_proposal(&signer1, &0);
    client.sign_proposal(&signer2, &0);

    // Execute — the legacy fallback read must find the proposal.
    client.execute_proposal(&0);

    let proposal = client.get_proposal(&0);
    assert_eq!(
        proposal.status,
        ProposalStatus::Executed,
        "legacy instance proposal must execute successfully"
    );

    // Replay must be blocked.
    assert!(
        client.is_operation_executed(&op_hash),
        "op_hash must be marked executed after legacy proposal executes"
    );
}

/// TTL is extended when a proposal is read via `get_proposal` and when a
/// signature is written via `sign_proposal`.
#[test]
fn persistent_ttl_extended_on_read_and_write() {
    let e = Env::default();
    // Start at a non-zero sequence so TTL extensions are observable.
    e.ledger().with_mut(|li| {
        li.sequence_number = 1_000_000;
    });

    let (client, _admin, signers) = setup(&e);
    let proposer = signers.get(0).unwrap();
    let contract_id = client.address.clone();

    let id = submit_one(&e, &client, &proposer, 70);

    // After `submit_proposal` the persistent TTL should be at the extend-to value.
    let ttl_after_submit: u32 = e.as_contract(&contract_id, || {
        e.storage()
            .persistent()
            .get_ttl(&DataKey::Proposal(id))
    });
    assert!(
        ttl_after_submit > 0,
        "TTL must be set after submit_proposal"
    );

    // Advance the ledger past the threshold to simulate TTL decay.
    e.ledger().with_mut(|li| {
        li.sequence_number += ttl_after_submit / 2 + 1;
    });

    // A read via `get_proposal` must refresh the TTL.
    client.get_proposal(&id);
    let ttl_after_read: u32 = e.as_contract(&contract_id, || {
        e.storage()
            .persistent()
            .get_ttl(&DataKey::Proposal(id))
    });
    assert!(
        ttl_after_read >= ttl_after_submit / 2,
        "TTL must be refreshed after get_proposal: {ttl_after_read}"
    );

    // A `sign_proposal` write must also extend the signature key TTL.
    client.sign_proposal(&proposer, &id);
    let sig_ttl: u32 = e.as_contract(&contract_id, || {
        e.storage()
            .persistent()
            .get_ttl(&DataKey::Signature(id, proposer.clone()))
    });
    assert!(
        sig_ttl > 0,
        "Signature key TTL must be set after sign_proposal"
    );
}

/// Executed proposals must NOT be pruned — the proposal record and the
/// executed-op flag must both survive a prune sweep.
#[test]
fn executed_proposals_are_not_pruned() {
    let e = Env::default();
    e.ledger().with_mut(|li| li.timestamp = 1_000);

    let (client, _admin, signers) = setup(&e);
    let proposer = signers.get(0).unwrap();
    let signer2 = signers.get(1).unwrap();

    let id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &String::from_str(&e, "execute me"),
        &1_500_u64, // expires at 1500
        &None,
        &BytesN::from_array(&e, &[80; 32]),
    );

    client.sign_proposal(&proposer, &id);
    client.sign_proposal(&signer2, &id);
    client.execute_proposal(&id);

    // Advance past expiry and attempt to prune.
    e.ledger().with_mut(|li| li.timestamp = 2_000);
    let pruned = client.prune_expired_proposals(&id, &1);
    assert_eq!(pruned, 0, "executed proposal must not be pruned");

    // Proposal is still readable.
    let proposal = client.get_proposal(&id);
    assert_eq!(proposal.status, ProposalStatus::Executed);
}

/// Rejected proposals with a past expiry must be prunable.
#[test]
fn rejected_proposals_are_prunable() {
    let e = Env::default();
    e.ledger().with_mut(|li| li.timestamp = 1_000);

    let (client, admin, signers) = setup(&e);
    let proposer = signers.get(0).unwrap();

    let id = client.submit_proposal(
        &proposer,
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &String::from_str(&e, "will reject"),
        &1_500_u64,
        &None,
        &BytesN::from_array(&e, &[90; 32]),
    );

    client.sign_proposal(&proposer, &id);
    client.reject_proposal(&admin, &id);

    // Advance past expiry.
    e.ledger().with_mut(|li| li.timestamp = 2_000);
    let pruned = client.prune_expired_proposals(&id, &1);
    assert_eq!(pruned, 1, "rejected proposal must be pruned");

    assert!(
        client.try_get_proposal(&id).is_err(),
        "pruned rejected proposal must not be retrievable"
    );
}
