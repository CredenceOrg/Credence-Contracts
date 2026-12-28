//! Storage-location and legacy-migration tests for arbitration vote data.
//!
//! Per-dispute and per-voter keys (`DisputeVotes`, `VoterCounter`,
//! `DisputeVoters`, `VoterCasted`, `RoundOneVoter`, `ActiveDispute`) live in
//! persistent storage. Instance storage is a single ledger entry loaded on
//! every invocation, so it must stay flat no matter how many votes are cast.
//!
//! These tests pin two properties:
//!
//! 1. Voting never writes any vote-scoped key into instance storage, and the
//!    set of instance-held keys is unchanged across many votes.
//! 2. Vote data seeded in instance storage the way pre-migration disputes were
//!    written is still honoured on read (tallies, quorum counting, has-voted,
//!    round-one exclusion, active-dispute guard) and still resolves.

use super::*;
use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::{Address, Env, Map, String, Vec};
use status::{ArbitrationError, DisputeStatus};

/// Advance the ledger by `secs`, keeping the persistent-entry TTL bounds the
/// vote-storage helpers rely on above their half-life threshold.
fn advance(e: &Env, secs: u64) {
    e.ledger().set(soroban_sdk::testutils::LedgerInfo {
        timestamp: e.ledger().timestamp() + secs,
        protocol_version: 22,
        sequence_number: 1,
        network_id: [0; 32],
        base_reserve: 10,
        min_temp_entry_ttl: 16,
        min_persistent_entry_ttl: 16,
        max_entry_ttl: 1000,
    });
}

struct Setup<'a> {
    env: Env,
    admin: Address,
    creator: Address,
    client: CredenceArbitrationClient<'a>,
}

fn setup() -> Setup<'static> {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let creator = Address::generate(&env);
    let contract_id = env.register(CredenceArbitration, ());
    let client = CredenceArbitrationClient::new(&env, &contract_id);
    client.initialize(&admin);
    Setup {
        env,
        admin,
        creator,
        client,
    }
}

/// Register `count` arbitrators with weight 10 and return their addresses.
fn register_arbitrators(s: &Setup, count: usize) -> Vec<Address> {
    let mut voters = Vec::new(&s.env);
    for _ in 0..count {
        let arb = Address::generate(&s.env);
        s.client.register_arbitrator(&arb, &10_i128);
        voters.push_back(arb);
    }
    voters
}

fn open_dispute(s: &Setup) -> u64 {
    s.client.create_dispute(
        &s.creator,
        &String::from_str(&s.env, "vote storage dispute"),
        &3600_u64,
    )
}

/// The instance-storage footprint of a dispute lifecycle: which contract-wide
/// and dispute-scoped keys instance storage currently holds. Votes must not
/// change this vector, which is how "instance storage stays flat" is pinned.
fn instance_footprint(s: &Setup, dispute_id: u64, voters: &Vec<Address>) -> Vec<bool> {
    let env = &s.env;
    let keys = [
        DataKey::Admin,
        DataKey::Paused,
        DataKey::ArbitratorRegistry,
        DataKey::DisputeCounter,
        DataKey::MinTotalWeight,
        DataKey::MinVoters,
        DataKey::AppealWindow,
        DataKey::Dispute(dispute_id),
        DataKey::DisputeVotes(dispute_id),
        DataKey::VoterCounter(dispute_id),
        DataKey::DisputeVoters(dispute_id),
        DataKey::RoundOneVoter(dispute_id, s.creator.clone()),
        DataKey::ActiveDispute(s.creator.clone()),
    ];
    let mut footprint = Vec::new(env);
    env.as_contract(&s.client.address, || {
        for key in keys.iter() {
            footprint.push_back(env.storage().instance().has(key));
        }
        for voter in voters.iter() {
            footprint.push_back(
                env.storage()
                    .instance()
                    .has(&DataKey::VoterCasted(dispute_id, voter.clone())),
            );
            footprint.push_back(
                env.storage()
                    .instance()
                    .has(&DataKey::Arbitrator(voter.clone())),
            );
        }
    });
    footprint
}

#[test]
fn many_votes_keep_instance_storage_flat() {
    let s = setup();
    let voters = register_arbitrators(&s, 8);
    let dispute_id = open_dispute(&s);

    let before = instance_footprint(&s, dispute_id, &voters);

    for voter in voters.iter() {
        s.client.vote(&voter, &dispute_id, &1_u32);
    }

    let after = instance_footprint(&s, dispute_id, &voters);
    assert_eq!(before, after, "instance storage grew while votes were cast");

    // The vote data itself lives in persistent storage, not instance storage.
    s.env.as_contract(&s.client.address, || {
        assert!(s
            .env
            .storage()
            .persistent()
            .has(&DataKey::DisputeVotes(dispute_id)));
        assert!(s
            .env
            .storage()
            .persistent()
            .has(&DataKey::VoterCounter(dispute_id)));
        assert!(s
            .env
            .storage()
            .persistent()
            .has(&DataKey::DisputeVoters(dispute_id)));
        assert!(s
            .env
            .storage()
            .persistent()
            .has(&DataKey::ActiveDispute(s.creator.clone())));
        for voter in voters.iter() {
            assert!(s
                .env
                .storage()
                .persistent()
                .has(&DataKey::VoterCasted(dispute_id, voter.clone())));
            assert!(!s
                .env
                .storage()
                .instance()
                .has(&DataKey::VoterCasted(dispute_id, voter.clone())));
        }
    });

    // Tallies and voter flags are still readable through the public views.
    assert_eq!(s.client.get_tally(&dispute_id, &1_u32), 80_i128);
    assert_eq!(s.client.get_tally(&dispute_id, &2_u32), 0_i128);
    for voter in voters.iter() {
        assert!(s.client.has_voted(&dispute_id, &voter));
    }
}

#[test]
fn legacy_instance_vote_data_is_honoured_on_read_and_resolves() {
    let s = setup();
    let voters = register_arbitrators(&s, 2);
    let arb1 = voters.get(0).unwrap();
    let arb2 = voters.get(1).unwrap();

    // Quorum requires both voters, so resolution only succeeds if the legacy
    // instance-stored VoterCounter is honoured.
    s.client.set_quorum(&s.admin, &20_i128, &2_u32);

    // A third arbitrator is registered before the dispute is created so it is
    // part of the dispute's frozen weight snapshot and may vote later.
    let arb3 = Address::generate(&s.env);
    s.client.register_arbitrator(&arb3, &5_i128);

    let dispute_id = open_dispute(&s);
    s.client.vote(&arb1, &dispute_id, &1_u32);
    s.client.vote(&arb2, &dispute_id, &1_u32);

    // Rewrite the freshly written persistent vote data as legacy instance
    // data, exactly as a pre-migration deployment would have stored it.
    s.env.as_contract(&s.client.address, || {
        let votes_key = DataKey::DisputeVotes(dispute_id);
        let votes: Map<u32, i128> = s
            .env
            .storage()
            .persistent()
            .get(&votes_key)
            .expect("persistent tally");
        s.env.storage().persistent().remove(&votes_key);
        s.env.storage().instance().set(&votes_key, &votes);

        let counter_key = DataKey::VoterCounter(dispute_id);
        let counter: u32 = s
            .env
            .storage()
            .persistent()
            .get(&counter_key)
            .expect("persistent voter counter");
        s.env.storage().persistent().remove(&counter_key);
        s.env.storage().instance().set(&counter_key, &counter);

        let voters_key = DataKey::DisputeVoters(dispute_id);
        let stored_voters: Vec<Address> = s
            .env
            .storage()
            .persistent()
            .get(&voters_key)
            .expect("persistent voter list");
        s.env.storage().persistent().remove(&voters_key);
        s.env.storage().instance().set(&voters_key, &stored_voters);

        for voter in [arb1.clone(), arb2.clone()] {
            let casted_key = DataKey::VoterCasted(dispute_id, voter.clone());
            assert!(s.env.storage().persistent().has(&casted_key));
            s.env.storage().persistent().remove(&casted_key);
            s.env.storage().instance().set(&casted_key, &true);
        }
    });

    // Reads fall back to the legacy instance copies.
    assert_eq!(s.client.get_tally(&dispute_id, &1_u32), 20_i128);
    assert!(s.client.has_voted(&dispute_id, &arb1));
    assert!(s.client.has_voted(&dispute_id, &arb2));

    // A further vote migrates the tally to persistent storage while keeping
    // its legacy contribution, and honours the legacy AlreadyVoted flags.
    s.client.vote(&arb3, &dispute_id, &1_u32);
    assert_eq!(s.client.get_tally(&dispute_id, &1_u32), 25_i128);
    let err = s
        .client
        .try_vote(&arb1, &dispute_id, &1_u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::AlreadyVoted);

    // Resolution consumes the legacy tally and legacy voter count.
    advance(&s.env, 3601);
    let outcome = s.client.resolve_dispute(&dispute_id);
    assert_eq!(outcome, 1_u32);
    assert_eq!(
        s.client.get_dispute(&dispute_id).status,
        DisputeStatus::Resolved
    );
}

#[test]
fn legacy_instance_round_one_marker_blocks_round_two_vote() {
    let s = setup();
    let voters = register_arbitrators(&s, 2);
    let arb1 = voters.get(0).unwrap();
    let arb3 = voters.get(1).unwrap();

    s.client.set_quorum(&s.admin, &1_i128, &1_u32);
    s.client
        .set_appeal_config(&s.admin, &3600_u64, &2_i128, &2_u32);

    let dispute_id = open_dispute(&s);
    s.client.vote(&arb1, &dispute_id, &1_u32);
    advance(&s.env, 3601);
    s.client.resolve_dispute(&dispute_id);
    assert_eq!(
        s.client.get_dispute(&dispute_id).status,
        DisputeStatus::Resolved
    );

    advance(&s.env, 1);
    s.client.appeal_dispute(&s.creator, &dispute_id, &3600);
    assert_eq!(
        s.client.get_dispute(&dispute_id).status,
        DisputeStatus::Appealed
    );

    // Replace the round-one marker with a legacy instance-stored copy.
    s.env.as_contract(&s.client.address, || {
        let round_one_key = DataKey::RoundOneVoter(dispute_id, arb1.clone());
        assert!(s.env.storage().persistent().has(&round_one_key));
        s.env.storage().persistent().remove(&round_one_key);
        s.env.storage().instance().set(&round_one_key, &true);
    });

    let err = s
        .client
        .try_vote(&arb1, &dispute_id, &1_u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::ArbitratorVotedInRoundOne);

    // A fresh arbitrator is still admitted in round two.
    s.client.vote(&arb3, &dispute_id, &2_u32);
    assert_eq!(s.client.get_tally(&dispute_id, &2_u32), 10_i128);
}

#[test]
fn legacy_instance_active_dispute_marker_still_guards_creation() {
    let s = setup();
    register_arbitrators(&s, 1);
    let dispute_id = open_dispute(&s);

    // Replace the persistent guard with a legacy instance-stored copy.
    s.env.as_contract(&s.client.address, || {
        let guard_key = DataKey::ActiveDispute(s.creator.clone());
        assert!(s.env.storage().persistent().has(&guard_key));
        s.env.storage().persistent().remove(&guard_key);
        s.env.storage().instance().set(&guard_key, &dispute_id);
    });

    let err = s
        .client
        .try_create_dispute(
            &s.creator,
            &String::from_str(&s.env, "second dispute"),
            &3600_u64,
        )
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::OngoingDispute);

    // Resolving clears the guard in both stores, so the creator recovers.
    advance(&s.env, 3601);
    s.client.resolve_dispute(&dispute_id);
    let second = s.client.create_dispute(
        &s.creator,
        &String::from_str(&s.env, "second dispute"),
        &3600_u64,
    );
    assert_ne!(second, dispute_id);
    s.env.as_contract(&s.client.address, || {
        assert!(s
            .env
            .storage()
            .persistent()
            .has(&DataKey::ActiveDispute(s.creator.clone())));
        assert!(!s
            .env
            .storage()
            .instance()
            .has(&DataKey::ActiveDispute(s.creator.clone())));
    });
}

#[test]
fn archive_and_reopen_clear_vote_keys_from_both_stores() {
    let s = setup();
    let voters = register_arbitrators(&s, 2);
    let arb1 = voters.get(0).unwrap();
    let arb2 = voters.get(1).unwrap();

    s.client.set_quorum(&s.admin, &1_i128, &1_u32);
    s.client
        .set_appeal_config(&s.admin, &3600_u64, &2_i128, &2_u32);

    let dispute_id = open_dispute(&s);
    s.client.vote(&arb1, &dispute_id, &1_u32);
    advance(&s.env, 3601);
    s.client.resolve_dispute(&dispute_id);

    // Appeal so a round-one marker exists; round two then ends NoQuorum
    // because arb1 is excluded and the appeal quorum needs two fresh voters.
    advance(&s.env, 1);
    s.client.appeal_dispute(&s.creator, &dispute_id, &3600);
    s.client.vote(&arb2, &dispute_id, &2_u32);
    advance(&s.env, 3601);
    s.client.resolve_dispute(&dispute_id);
    assert_eq!(
        s.client.get_dispute(&dispute_id).status,
        DisputeStatus::NoQuorum
    );

    s.client.archive_dispute(&s.admin, &dispute_id);
    assert_eq!(
        s.client.get_dispute(&dispute_id).status,
        DisputeStatus::Archived
    );

    let vote_keys = |env: &Env, store: &str| {
        let mut hits = Vec::new(env);
        env.as_contract(&s.client.address, || {
            for key in [
                DataKey::DisputeVotes(dispute_id),
                DataKey::VoterCounter(dispute_id),
                DataKey::DisputeVoters(dispute_id),
                DataKey::VoterCasted(dispute_id, arb1.clone()),
                DataKey::VoterCasted(dispute_id, arb2.clone()),
                DataKey::RoundOneVoter(dispute_id, arb1.clone()),
                DataKey::RoundOneVoter(dispute_id, arb2.clone()),
            ]
            .into_iter()
            {
                let present = match store {
                    "persistent" => env.storage().persistent().has(&key),
                    _ => env.storage().instance().has(&key),
                };
                hits.push_back(present);
            }
        });
        hits
    };

    let persistent_hits = vote_keys(&s.env, "persistent");
    let instance_hits = vote_keys(&s.env, "instance");
    for present in persistent_hits.iter() {
        assert!(
            !present,
            "archived dispute left vote data in persistent storage"
        );
    }
    for present in instance_hits.iter() {
        assert!(
            !present,
            "archived dispute left vote data in instance storage"
        );
    }

    // Reopen starts from clean vote state: both arbitrators may vote again and
    // the new votes land in persistent storage only.
    s.client.reopen_dispute(&s.admin, &dispute_id, &3600);
    s.client.vote(&arb1, &dispute_id, &2_u32);
    assert_eq!(s.client.get_tally(&dispute_id, &2_u32), 10_i128);
    let err = s
        .client
        .try_vote(&arb1, &dispute_id, &2_u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::AlreadyVoted);
    s.env.as_contract(&s.client.address, || {
        assert!(s
            .env
            .storage()
            .persistent()
            .has(&DataKey::VoterCasted(dispute_id, arb1.clone())));
        assert!(!s
            .env
            .storage()
            .instance()
            .has(&DataKey::VoterCasted(dispute_id, arb1.clone())));
    });
}
