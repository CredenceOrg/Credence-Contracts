#![cfg(test)]

//! Lifecycle event and invalid-transition regression tests.
//!
//! Covers every valid transition and every invalid one to ensure the
//! status machine is exhaustive and cannot be bypassed.

use super::*;
use soroban_sdk::testutils::{Address as _, Ledger};
use soroban_sdk::{Address, Env, String};
use status::{ArbitrationError, DisputeStatus};

// ── helpers ──────────────────────────────────────────────────────────────────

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
    arb: Address,
    creator: Address,
    client: CredenceArbitrationClient<'a>,
}

fn setup() -> Setup<'static> {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let arb = Address::generate(&env);
    let creator = Address::generate(&env);
    let contract_id = env.register(CredenceArbitration, ());
    let client = CredenceArbitrationClient::new(&env, &contract_id);
    client.initialize(&admin);
    client.register_arbitrator(&arb, &10);
    Setup {
        env,
        admin,
        arb,
        creator,
        client,
    }
}

fn open_dispute(s: &Setup) -> u64 {
    let desc = String::from_str(&s.env, "test dispute");
    s.client.create_dispute(&s.creator, &desc, &3600)
}

// ── valid transition tests ────────────────────────────────────────────────────

#[test]
fn test_status_is_voting_after_creation() {
    let s = setup();
    let id = open_dispute(&s);
    let d = s.client.get_dispute(&id);
    assert_eq!(d.status, DisputeStatus::Voting);
}

#[test]
fn test_valid_transition_voting_to_resolved() {
    let s = setup();
    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1);
    advance(&s.env, 3601);
    s.client.resolve_dispute(&id);
    let d = s.client.get_dispute(&id);
    assert_eq!(d.status, DisputeStatus::Resolved);
}

#[test]
fn test_valid_transition_voting_to_cancelled_by_creator() {
    let s = setup();
    let id = open_dispute(&s);
    // Creator may cancel while no votes have been cast and voting is open.
    s.client.cancel_dispute(&s.creator, &id, &None);
    let d = s.client.get_dispute(&id);
    assert_eq!(d.status, DisputeStatus::Cancelled);
}

#[test]
fn test_valid_transition_voting_to_cancelled_by_admin() {
    let s = setup();
    let id = open_dispute(&s);
    // Admin moderation override is unconditional before resolution.
    s.client.cancel_dispute(&s.admin, &id, &None);
    let d = s.client.get_dispute(&id);
    assert_eq!(d.status, DisputeStatus::Cancelled);
}

#[test]
fn test_resolve_with_no_votes_gives_tied_state() {
    let s = setup();
    let id = open_dispute(&s);
    advance(&s.env, 3601);
    let outcome = s.client.resolve_dispute(&id);
    assert_eq!(outcome, 0);
    // No votes → implicit tie → Tied status, not Resolved
    assert_eq!(s.client.get_dispute(&id).status, DisputeStatus::Tied);
}

// ── invalid transition regression tests ──────────────────────────────────────

#[test]
fn test_invalid_resolve_while_voting_active() {
    let s = setup();
    let id = open_dispute(&s);
    // Voting period still active — cannot resolve yet
    let err = s.client.try_resolve_dispute(&id).unwrap_err().unwrap();
    assert_eq!(err, ArbitrationError::VotingNotEnded);
}

#[test]
fn test_create_dispute_rejects_when_creator_has_ongoing_dispute() {
    let s = setup();
    let _id = open_dispute(&s);

    let description = String::from_str(&s.env, "second dispute");
    let err = s
        .client
        .try_create_dispute(&s.creator, &description, &3600)
        .unwrap_err()
        .unwrap();

    assert_eq!(err, ArbitrationError::OngoingDispute);
}

#[test]
fn test_create_dispute_recovers_from_stale_active_dispute_marker() {
    let s = setup();
    // A stale marker pointing at a dispute that no longer exists (it was
    // resolved, which clears the marker) must not lock the creator out
    // forever: the guard is keyed on the marker, so a marker whose target is
    // gone is treated as no active dispute.
    s.env.as_contract(&s.client.address, || {
        s.env
            .storage()
            .instance()
            .set(&DataKey::ActiveDispute(s.creator.clone()), &999u64);
    });

    let description = String::from_str(&s.env, "recovery dispute");
    let dispute_id = s.client.create_dispute(&s.creator, &description, &3600);

    let dispute = s.client.get_dispute(&dispute_id);
    assert_eq!(dispute.creator, s.creator);
    assert_eq!(dispute.status, DisputeStatus::Voting);
    s.env.as_contract(&cid, || {
        assert!(s
            .env
            .storage()
            .instance()
            .has(&DataKey::ActiveDispute(s.creator.clone())));
    });
}

#[test]
fn test_invalid_resolve_already_resolved() {
    let s = setup();
    let id = open_dispute(&s);
    advance(&s.env, 3601);
    s.client.resolve_dispute(&id);
    // Resolved → Resolving is not a valid transition
    let err = s.client.try_resolve_dispute(&id).unwrap_err().unwrap();
    assert_eq!(err, ArbitrationError::InvalidTransition);
}

#[test]
fn test_invalid_resolve_cancelled_dispute() {
    let s = setup();
    let id = open_dispute(&s);
    s.client.cancel_dispute(&s.creator, &id, &None);
    // Cancelled → Resolving is not valid
    let err = s.client.try_resolve_dispute(&id).unwrap_err().unwrap();
    assert_eq!(err, ArbitrationError::InvalidTransition);
}

#[test]
fn test_invalid_cancel_already_resolved() {
    let s = setup();
    let id = open_dispute(&s);
    // Resolved → Cancelled is not valid for any caller.
    advance(&s.env, 3601);
    s.client.resolve_dispute(&id);
    // After the voting window, a creator's cancel is blocked by the
    // creator guard (`CancelNotAllowed`) before the transition check runs.
    let err = s
        .client
        .try_cancel_dispute(&s.creator, &id, &None)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::CancelNotAllowed);
}

#[test]
fn test_invalid_cancel_already_cancelled() {
    let s = setup();
    let id = open_dispute(&s);
    // Cancelled → Cancelled is not valid for any caller.
    s.client.cancel_dispute(&s.creator, &id, &None);
    // Cancelled → Cancelled is not valid
    let err = s
        .client
        .try_cancel_dispute(&s.creator, &id, &None)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::InvalidTransition);
}

#[test]
fn test_invalid_vote_on_cancelled_dispute() {
    let s = setup();
    let id = open_dispute(&s);
    // Creator cancel with no votes is allowed; voting afterwards is not.
    s.client.cancel_dispute(&s.creator, &id, &None);
    let err = s.client.try_vote(&s.arb, &id, &1).unwrap_err().unwrap();
    assert_eq!(err, ArbitrationError::VotingInactive);
}

#[test]
fn test_invalid_vote_on_resolved_dispute() {
    let s = setup();
    let id = open_dispute(&s);
    advance(&s.env, 3601);
    s.client.resolve_dispute(&id);
    let err = s.client.try_vote(&s.arb, &id, &1).unwrap_err().unwrap();
    assert_eq!(err, ArbitrationError::VotingInactive);
}

#[test]
fn test_invalid_vote_after_voting_period_expired() {
    let s = setup();
    let id = open_dispute(&s);
    advance(&s.env, 3601); // past voting_end but not yet resolved
    let err = s.client.try_vote(&s.arb, &id, &1).unwrap_err().unwrap();
    assert_eq!(err, ArbitrationError::VotingInactive);
}

#[test]
fn test_invalid_cancel_by_non_creator_non_admin() {
    let s = setup();
    let id = open_dispute(&s);
    let stranger = Address::generate(&s.env);
    let err = s
        .client
        .try_cancel_dispute(&stranger, &id, &None)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::NotAuthorized);
}

#[test]
fn test_invalid_vote_outcome_zero() {
    let s = setup();
    let id = open_dispute(&s);
    let err = s.client.try_vote(&s.arb, &id, &0).unwrap_err().unwrap();
    assert_eq!(err, ArbitrationError::InvalidOutcome);
}

#[test]
fn test_invalid_double_initialize() {
    let s = setup();
    let err = s.client.try_initialize(&s.admin).unwrap_err().unwrap();
    assert_eq!(err, ArbitrationError::AlreadyInitialized);
}

#[test]
fn test_invalid_register_zero_weight() {
    let s = setup();
    let arb2 = Address::generate(&s.env);
    let err = s
        .client
        .try_register_arbitrator(&arb2, &0)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::WeightNotPositive);
}

#[test]
fn test_invalid_register_negative_weight() {
    let s = setup();
    let arb2 = Address::generate(&s.env);
    let err = s
        .client
        .try_register_arbitrator(&arb2, &-1)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::WeightNotPositive);
}

// ── quorum tests ──────────────────────────────────────────────────────────────

#[test]
fn test_resolve_finishes_when_weight_quorum_not_met() {
    let s = setup();
    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1); // weight = 10
    s.client.set_quorum(&s.admin, &100, &0); // need weight ≥ 100
    advance(&s.env, 3601);
    assert_eq!(s.client.resolve_dispute(&id), 0);
    assert_eq!(s.client.get_dispute(&id).status, DisputeStatus::NoQuorum);
}

#[test]
fn test_resolve_finishes_when_voter_quorum_not_met() {
    let s = setup();
    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1); // 1 voter
    s.client.set_quorum(&s.admin, &0, &2); // need ≥ 2 voters
    advance(&s.env, 3601);
    assert_eq!(s.client.resolve_dispute(&id), 0);
    assert_eq!(s.client.get_dispute(&id).status, DisputeStatus::NoQuorum);
}

#[test]
fn test_resolve_succeeds_when_both_quorum_conditions_met() {
    let s = setup();
    let arb2 = Address::generate(&s.env);
    s.client.register_arbitrator(&arb2, &5);
    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1); // weight 10, 1 voter
    s.client.vote(&arb2, &id, &2); // weight 5,  2 voters
    s.client.set_quorum(&s.admin, &10, &2); // need weight ≥ 10 AND voters ≥ 2
    advance(&s.env, 3601);
    let outcome = s.client.resolve_dispute(&id);
    assert_eq!(outcome, 1); // outcome 1 has weight 10 > weight 5
    assert_eq!(s.client.get_dispute(&id).status, DisputeStatus::Resolved);
}

#[test]
fn test_resolve_with_weight_quorum_met_but_voter_quorum_not() {
    let s = setup();
    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1); // weight 10, 1 voter
    s.client.set_quorum(&s.admin, &10, &2); // weight OK (10≥10), voters NOT (1<2)
    advance(&s.env, 3601);
    assert_eq!(s.client.resolve_dispute(&id), 0);
    assert_eq!(s.client.get_dispute(&id).status, DisputeStatus::NoQuorum);
}

#[test]
fn test_resolve_with_voter_quorum_met_but_weight_quorum_not() {
    let s = setup();
    let arb2 = Address::generate(&s.env);
    s.client.register_arbitrator(&arb2, &5);
    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1); // weight 10, 1 voter
    s.client.vote(&arb2, &id, &2); // weight 5,  2 voters
    s.client.set_quorum(&s.admin, &20, &2); // weight NOT (15<20), voters OK (2≥2)
    advance(&s.env, 3601);
    assert_eq!(s.client.resolve_dispute(&id), 0);
    assert_eq!(s.client.get_dispute(&id).status, DisputeStatus::NoQuorum);
}

#[test]
fn test_resolve_legacy_quorum_unset_behaviour() {
    // Default (0, 0) — no quorum gate, preserves legacy behaviour
    let s = setup();
    let id = open_dispute(&s);
    // No quorum configured; resolve with no votes should result in Tied
    advance(&s.env, 3601);
    let outcome = s.client.resolve_dispute(&id);
    assert_eq!(outcome, 0);
    assert_eq!(s.client.get_dispute(&id).status, DisputeStatus::Tied);
}

// ── require_transition unit tests (status module) ────────────────────────────

#[test]
fn test_status_machine_all_valid_transitions() {
    use status::require_transition;
    assert!(require_transition(DisputeStatus::Open, DisputeStatus::Voting).is_ok());
    assert!(require_transition(DisputeStatus::Open, DisputeStatus::Cancelled).is_ok());
    assert!(require_transition(DisputeStatus::Voting, DisputeStatus::Resolving).is_ok());
    assert!(require_transition(DisputeStatus::Voting, DisputeStatus::Cancelled).is_ok());
    assert!(require_transition(DisputeStatus::Resolving, DisputeStatus::Resolved).is_ok());
    assert!(require_transition(DisputeStatus::Resolving, DisputeStatus::Tied).is_ok());
    assert!(require_transition(DisputeStatus::Resolving, DisputeStatus::NoQuorum).is_ok());
    assert!(require_transition(DisputeStatus::NoQuorum, DisputeStatus::Archived).is_ok());
}

#[test]
fn test_status_machine_all_invalid_transitions() {
    use status::require_transition;
    let invalid = [
        (DisputeStatus::Open, DisputeStatus::Resolving),
        (DisputeStatus::Open, DisputeStatus::Resolved),
        (DisputeStatus::Open, DisputeStatus::Tied),
        (DisputeStatus::Voting, DisputeStatus::Open),
        (DisputeStatus::Voting, DisputeStatus::Resolved),
        (DisputeStatus::Voting, DisputeStatus::Tied),
        (DisputeStatus::Voting, DisputeStatus::NoQuorum),
        (DisputeStatus::Resolving, DisputeStatus::Open),
        (DisputeStatus::Resolving, DisputeStatus::Voting),
        (DisputeStatus::Resolving, DisputeStatus::Cancelled),
        (DisputeStatus::NoQuorum, DisputeStatus::Voting),
        (DisputeStatus::NoQuorum, DisputeStatus::Resolved),
        (DisputeStatus::Resolved, DisputeStatus::Open),
        (DisputeStatus::Resolved, DisputeStatus::Voting),
        (DisputeStatus::Resolved, DisputeStatus::Resolving),
        (DisputeStatus::Resolved, DisputeStatus::Cancelled),
        (DisputeStatus::Resolved, DisputeStatus::Tied),
        (DisputeStatus::Tied, DisputeStatus::Open),
        (DisputeStatus::Tied, DisputeStatus::Voting),
        (DisputeStatus::Tied, DisputeStatus::Resolving),
        (DisputeStatus::Tied, DisputeStatus::Resolved),
        (DisputeStatus::Tied, DisputeStatus::Cancelled),
        (DisputeStatus::Cancelled, DisputeStatus::Open),
        (DisputeStatus::Cancelled, DisputeStatus::Voting),
        (DisputeStatus::Cancelled, DisputeStatus::Resolving),
        (DisputeStatus::Cancelled, DisputeStatus::Resolved),
        (DisputeStatus::Cancelled, DisputeStatus::Tied),
    ];
    for (from, to) in invalid {
        assert_eq!(
            require_transition(from, to),
            Err(ArbitrationError::InvalidTransition),
            "expected InvalidTransition for {:?} → {:?}",
            from,
            to
        );
    }
}

// ── require_kept_promise unit tests ──────────────────────────────────────────

#[test]
fn test_require_kept_promise_returns_ok_when_promised_matches_actual() {
    use status::require_kept_promise;
    assert!(require_kept_promise(1, 1).is_ok());
    assert!(require_kept_promise(0, 0).is_ok());
    assert!(require_kept_promise(42, 42).is_ok());
}

#[test]
fn test_require_kept_promise_returns_error_when_promised_differs_from_actual() {
    use status::{require_kept_promise, ArbitrationError};
    assert_eq!(
        require_kept_promise(1, 2),
        Err(ArbitrationError::PromiseNotKept)
    );
    assert_eq!(
        require_kept_promise(0, 1),
        Err(ArbitrationError::PromiseNotKept)
    );
    assert_eq!(
        require_kept_promise(42, 0),
        Err(ArbitrationError::PromiseNotKept)
    );
}

#[test]
fn test_require_kept_promise_returns_error_when_promised_is_zero_and_actual_nonzero() {
    use status::{require_kept_promise, ArbitrationError};
    assert_eq!(
        require_kept_promise(0, 99),
        Err(ArbitrationError::PromiseNotKept)
    );
}

#[test]
fn test_require_kept_promise_returns_ok_for_identical_boundary_values() {
    use status::require_kept_promise;
    assert!(require_kept_promise(u32::MAX, u32::MAX).is_ok());
    assert!(require_kept_promise(u32::MIN, u32::MIN).is_ok());
}

#[test]
fn test_cancel_with_reason_and_role() {
    let s = setup();
    let id = open_dispute(&s);
    // No votes cast yet, so the creator may cancel.
    let reason = Some(String::from_str(&s.env, "Dispute invalid"));
    s.client.cancel_dispute(&s.creator, &id, &reason);

    let d = s.client.get_dispute(&id);
    assert_eq!(d.status, DisputeStatus::Cancelled);
    assert_eq!(d.cancellation_reason, reason);
    assert_eq!(
        d.cancelled_by_role,
        Some(soroban_sdk::Symbol::short("creator"))
    );
}

#[test]
fn test_cancel_admin_role() {
    let s = setup();
    let id = open_dispute(&s);
    let reason = Some(String::from_str(&s.env, "Admin override"));
    s.client.cancel_dispute(&s.admin, &id, &reason);

    let d = s.client.get_dispute(&id);
    assert_eq!(d.status, DisputeStatus::Cancelled);
    assert_eq!(
        d.cancelled_by_role,
        Some(soroban_sdk::Symbol::short("admin"))
    );
}

#[test]
fn test_cancel_reason_too_long() {
    let s = setup();
    let id = open_dispute(&s);
    // No votes cast yet, so the creator reaches the reason-length check.
    // Create a string of length 257
    let arr = [b'A'; 257];
    let long_str = core::str::from_utf8(&arr).unwrap();
    let reason = Some(soroban_sdk::String::from_str(&s.env, long_str));
    let err = s
        .client
        .try_cancel_dispute(&s.creator, &id, &reason)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::ReasonTooLong);
}

// ── tie scenario tests ────────────────────────────────────────────────────────

#[test]
fn test_tie_two_outcomes_equal_weight() {
    let s = setup();
    let arb2 = Address::generate(&s.env);
    s.client.register_arbitrator(&arb2, &10); // Same weight as arb1

    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1); // outcome 1, weight 10
    s.client.vote(&arb2, &id, &2); // outcome 2, weight 10 (tie)

    assert_eq!(s.client.get_tally(&id, &1), 10);
    assert_eq!(s.client.get_tally(&id, &2), 10);

    advance(&s.env, 3601);
    let outcome = s.client.resolve_dispute(&id);

    assert_eq!(outcome, 0); // Tie returns 0
    let dispute = s.client.get_dispute(&id);
    assert_eq!(dispute.status, DisputeStatus::Tied);
    assert_eq!(dispute.outcome, 0); // outcome 0 only valid in Tied state
}

#[test]
fn test_tie_three_outcomes_equal_weight() {
    let s = setup();
    let arb2 = Address::generate(&s.env);
    let arb3 = Address::generate(&s.env);
    s.client.register_arbitrator(&arb2, &10);
    s.client.register_arbitrator(&arb3, &10);

    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1); // outcome 1, weight 10
    s.client.vote(&arb2, &id, &2); // outcome 2, weight 10 → tie
    s.client.vote(&arb3, &id, &3); // outcome 3, weight 10 → tie

    advance(&s.env, 3601);
    let outcome = s.client.resolve_dispute(&id);

    assert_eq!(outcome, 0);
    let dispute = s.client.get_dispute(&id);
    assert_eq!(dispute.status, DisputeStatus::Tied);
}

#[test]
fn test_tie_multiple_votes_same_outcome_then_tie() {
    let s = setup();
    let arb2 = Address::generate(&s.env);
    let arb3 = Address::generate(&s.env);
    s.client.register_arbitrator(&arb2, &5);
    s.client.register_arbitrator(&arb3, &10);

    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1); // outcome 1, weight 10
    s.client.vote(&arb2, &id, &1); // outcome 1, weight 5 (cumulative: 15)
    s.client.vote(&arb3, &id, &2); // outcome 2, weight 10 → tie at max_weight=15 then max_weight=10

    // At this point: outcome 1 = 15, outcome 2 = 10 (clear winner)
    advance(&s.env, 3601);
    let outcome = s.client.resolve_dispute(&id);

    assert_eq!(outcome, 1); // outcome 1 has higher total weight
    assert_eq!(s.client.get_dispute(&id).status, DisputeStatus::Resolved);
}

#[test]
fn test_tied_dispute_cannot_be_resolved_twice() {
    let s = setup();
    let arb2 = Address::generate(&s.env);
    s.client.register_arbitrator(&arb2, &10);

    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1);
    s.client.vote(&arb2, &id, &2);

    advance(&s.env, 3601);
    s.client.resolve_dispute(&id);

    // Tied → further attempts to resolve fail with InvalidTransition
    let err = s.client.try_resolve_dispute(&id).unwrap_err().unwrap();
    assert_eq!(err, ArbitrationError::InvalidTransition);
}

#[test]
fn test_cant_vote_on_tied_dispute() {
    let s = setup();
    let arb2 = Address::generate(&s.env);
    s.client.register_arbitrator(&arb2, &10);

    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1);
    s.client.vote(&arb2, &id, &2);

    advance(&s.env, 3601);
    s.client.resolve_dispute(&id);

    // Dispute is now Tied; cannot vote
    let err = s.client.try_vote(&s.arb, &id, &3).unwrap_err().unwrap();
    assert_eq!(err, ArbitrationError::VotingInactive);
}

#[test]
fn test_cant_cancel_tied_dispute() {
    let s = setup();
    let arb2 = Address::generate(&s.env);
    s.client.register_arbitrator(&arb2, &10);

    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1);
    s.client.vote(&arb2, &id, &2);

    advance(&s.env, 3601);
    s.client.resolve_dispute(&id);

    // Dispute is now Tied; cannot cancel
    let reason = Some(String::from_str(&s.env, "Cancelling tied dispute"));
    let err = s
        .client
        .try_cancel_dispute(&s.admin, &id, &reason)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::InvalidTransition);
}

#[test]
fn test_clear_winner_outcomes_not_tied() {
    let s = setup();
    let arb2 = Address::generate(&s.env);
    s.client.register_arbitrator(&arb2, &5);

    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1); // outcome 1, weight 10
    s.client.vote(&arb2, &id, &2); // outcome 2, weight 5

    advance(&s.env, 3601);
    let outcome = s.client.resolve_dispute(&id);

    assert_eq!(outcome, 1); // Clear winner
    let dispute = s.client.get_dispute(&id);
    assert_eq!(dispute.status, DisputeStatus::Resolved); // Not Tied
    assert_eq!(dispute.outcome, 1); // outcome 1 is valid (non-zero)
}

// ── dispute-lease guard tests ───────────────────────────────────────────────
// Active dispute blocks; resolved allows.

#[test]
fn require_dispute_resolved_allows_resolved_state() {
    use status::require_dispute_resolved;
    assert!(require_dispute_resolved(&DisputeStatus::Resolved).is_ok());
}

#[test]
fn require_dispute_resolved_allows_cancelled_state() {
    use status::require_dispute_resolved;
    assert!(require_dispute_resolved(&DisputeStatus::Cancelled).is_ok());
}

#[test]
fn require_dispute_resolved_allows_tied_state() {
    use status::require_dispute_resolved;
    assert!(require_dispute_resolved(&DisputeStatus::Tied).is_ok());
}

#[test]
fn require_dispute_resolved_rejects_open_state() {
    use status::{require_dispute_resolved, ArbitrationError};
    assert_eq!(
        require_dispute_resolved(&DisputeStatus::Open),
        Err(ArbitrationError::DisputeActive)
    );
}

#[test]
fn require_dispute_resolved_rejects_voting_state() {
    use status::{require_dispute_resolved, ArbitrationError};
    assert_eq!(
        require_dispute_resolved(&DisputeStatus::Voting),
        Err(ArbitrationError::DisputeActive)
    );
}

#[test]
fn require_dispute_resolved_rejects_resolving_state() {
    use status::{require_dispute_resolved, ArbitrationError};
    assert_eq!(
        require_dispute_resolved(&DisputeStatus::Resolving),
        Err(ArbitrationError::DisputeActive)
    );
}

// ── integration-style: dispute lifecycle with the guard ────────────────────

#[test]
fn dispute_lease_guard_blocks_operations_when_dispute_active() {
    // Active dispute (Voting) → guard rejects
    let s = setup();
    let id = open_dispute(&s);
    let dispute = s.client.get_dispute(&id);
    assert_eq!(dispute.status, DisputeStatus::Voting);
    assert_eq!(
        status::require_dispute_resolved(&dispute.status),
        Err(ArbitrationError::DisputeActive)
    );
}

#[test]
fn dispute_lease_guard_allows_operations_when_dispute_resolved() {
    // Resolved dispute → guard allows
    let s = setup();
    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1);
    advance(&s.env, 3601);
    s.client.resolve_dispute(&id);
    let dispute = s.client.get_dispute(&id);
    assert_eq!(dispute.status, DisputeStatus::Resolved);
    assert!(status::require_dispute_resolved(&dispute.status).is_ok());
}

#[test]
fn dispute_lease_guard_allows_operations_when_dispute_cancelled() {
    // Cancelled dispute → guard allows
    let s = setup();
    let id = open_dispute(&s);
    // No votes cast yet, so the creator may cancel.
    s.client.cancel_dispute(&s.creator, &id, &None);
    let dispute = s.client.get_dispute(&id);
    assert_eq!(dispute.status, DisputeStatus::Cancelled);
    assert!(status::require_dispute_resolved(&dispute.status).is_ok());
}

#[test]
fn dispute_lease_guard_allows_operations_when_dispute_tied() {
    // Tied dispute → guard allows
    let s = setup();
    let id = open_dispute(&s);
    advance(&s.env, 3601);
    s.client.resolve_dispute(&id);
    let dispute = s.client.get_dispute(&id);
    assert_eq!(dispute.status, DisputeStatus::Tied);
    assert!(status::require_dispute_resolved(&dispute.status).is_ok());
}

// ── adversarial state preservation regression tests ──────────────────────────

#[test]
fn test_invalid_vote_duplicate_preserves_state() {
    let s = setup();
    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &1); // initial vote
    let initial_tally = s.client.get_tally(&id, &1);

    // retry same vote
    let err = s.client.try_vote(&s.arb, &id, &1).unwrap_err().unwrap();
    assert_eq!(err, ArbitrationError::AlreadyVoted);

    // tally unchanged
    assert_eq!(s.client.get_tally(&id, &1), initial_tally);
}

#[test]
fn test_invalid_resolve_preserves_state() {
    let s = setup();
    let id = open_dispute(&s);

    let err = s.client.try_resolve_dispute(&id).unwrap_err().unwrap();
    assert_eq!(err, ArbitrationError::VotingNotEnded);

    let d = s.client.get_dispute(&id);
    assert_eq!(d.status, DisputeStatus::Voting);
    assert_eq!(d.outcome, 0);
}

#[test]
fn test_invalid_cancel_preserves_state() {
    let s = setup();
    let id = open_dispute(&s);
    // Resolve first so the dispute is no longer cancellable.
    advance(&s.env, 3601);
    s.client.resolve_dispute(&id);

    let initial_dispute = s.client.get_dispute(&id);

    // now Resolved; the creator's cancel is blocked by the creator guard.
    let err = s
        .client
        .try_cancel_dispute(&s.creator, &id, &None)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::CancelNotAllowed);

    let d = s.client.get_dispute(&id);
    assert_eq!(d.status, initial_dispute.status);
    assert_eq!(d.cancellation_reason, initial_dispute.cancellation_reason);
}

// ── creator cancellation / conflict-of-interest tests ────────────────────────

#[test]
fn creator_cancel_before_any_vote_ok() {
    let s = setup();
    let id = open_dispute(&s);
    s.client.cancel_dispute(&s.creator, &id, &None);
    assert_eq!(s.client.get_dispute(&id).status, DisputeStatus::Cancelled);
}

#[test]
fn creator_cancel_after_vote_rejected() {
    let s = setup();
    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &2);

    let err = s
        .client
        .try_cancel_dispute(&s.creator, &id, &None)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::CancelNotAllowed);

    // Status stays Voting and the ActiveDispute guard is still in place.
    assert_eq!(s.client.get_dispute(&id).status, DisputeStatus::Voting);
    let description = String::from_str(&s.env, "second dispute");
    let err = s
        .client
        .try_create_dispute(&s.creator, &description, &3600)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::OngoingDispute);
}

#[test]
fn creator_cancel_after_deadline_rejected() {
    let s = setup();
    let id = open_dispute(&s);
    advance(&s.env, 3601);

    let err = s
        .client
        .try_cancel_dispute(&s.creator, &id, &None)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::CancelNotAllowed);
    assert_eq!(s.client.get_dispute(&id).status, DisputeStatus::Voting);
}

#[test]
fn admin_cancel_after_votes_ok() {
    let s = setup();
    let id = open_dispute(&s);
    s.client.vote(&s.arb, &id, &2);

    s.client.cancel_dispute(&s.admin, &id, &None);
    let d = s.client.get_dispute(&id);
    assert_eq!(d.status, DisputeStatus::Cancelled);
    assert_eq!(
        d.cancelled_by_role,
        Some(soroban_sdk::Symbol::short("admin"))
    );
}

#[test]
fn creator_cannot_vote_own_dispute() {
    let s = setup();
    s.client.register_arbitrator(&s.creator, &10);
    let id = open_dispute(&s);

    let err = s.client.try_vote(&s.creator, &id, &1).unwrap_err().unwrap();
    assert_eq!(err, ArbitrationError::ConflictOfInterest);

    assert!(!s.client.has_voted(&id, &s.creator));
    assert_eq!(s.client.get_tally(&id, &1), 0);
}

#[test]
fn test_invalid_vote_after_expiry_preserves_state() {
    let s = setup();
    let id = open_dispute(&s);
    advance(&s.env, 3601);

    let initial_tally = s.client.get_tally(&id, &1);
    let err = s.client.try_vote(&s.arb, &id, &1).unwrap_err().unwrap();
    assert_eq!(err, ArbitrationError::VotingInactive);

    assert_eq!(s.client.get_tally(&id, &1), initial_tally);
}

#[test]
fn test_unauthorized_cancel_preserves_state() {
    let s = setup();
    let id = open_dispute(&s);
    let stranger = Address::generate(&s.env);

    let err = s
        .client
        .try_cancel_dispute(&stranger, &id, &None)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::NotAuthorized);

    let d = s.client.get_dispute(&id);
    assert_eq!(d.status, DisputeStatus::Voting);
}
