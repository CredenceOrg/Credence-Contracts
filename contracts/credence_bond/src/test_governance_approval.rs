//! Comprehensive tests for governance approval for slashing (#7).
//! Covers multi-sig verification, vote tracking, quorum, delegation, and events.

use crate::test_helpers;
use crate::CredenceBondClient;
use soroban_sdk::testutils::{Address as _, Ledger};
use soroban_sdk::{Address, Env, Vec};

fn setup(e: &Env) -> (CredenceBondClient<'_>, Address, Address) {
    // Use helper that sets up token + bonded identity so governance tests can create bonds safely.
    let (client, admin, identity, ..) = test_helpers::setup_with_token(e);
    (client, admin, identity)
}

fn setup_with_bond_and_governance<'a>(
    e: &'a Env,
    governors: &[Address],
    quorum_bps: u32,
    min_governors: u32,
) -> (CredenceBondClient<'a>, Address, Address) {
    let (client, admin, identity) = setup(e);
    let treasury = Address::generate(e);
    client.set_slash_treasury(&admin, &treasury);
    client.create_bond(
        &identity,
        &1000000_i128,
        &credence_math::SECONDS_PER_DAY,
        &false,
        &0_u64,
    );
    test_helpers::advance_ledger_sequence(e);
    let mut gov_vec = Vec::new(e);
    for g in governors {
        gov_vec.push_back(g.clone());
    }
    client.initialize_governance(&admin, &gov_vec, &quorum_bps, &min_governors);
    (client, admin, identity)
}

#[test]
fn test_initialize_governance() {
    let e = Env::default();
    let (client, admin, _) = setup(&e);
    let g1 = Address::generate(&e);
    let g2 = Address::generate(&e);
    let governors = Vec::from_array(&e, [g1.clone(), g2.clone()]);
    client.initialize_governance(&admin, &governors, &5100_u32, &1_u32);
    let govs = client.get_governors();
    assert_eq!(govs.len(), 2);
    let (q, min) = client.get_quorum_config();
    assert_eq!(q, 5100);
    assert_eq!(min, 1);
}

#[test]
#[should_panic(expected = "not admin")]
fn test_initialize_governance_unauthorized() {
    let e = Env::default();
    let (client, _admin, _) = setup(&e);
    let other = Address::generate(&e);
    let governors = Vec::from_array(&e, [other.clone()]);
    client.initialize_governance(&other, &governors, &5100_u32, &1_u32);
}

#[test]
fn test_propose_slash() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, core::slice::from_ref(&g1), 5100, 1);
    let id = client.propose_slash(&admin, &identity, &100_i128);
    assert_eq!(id, 0);
    let prop = client.get_slash_proposal(&id);
    let prop = prop.unwrap();
    assert_eq!(prop.amount, 100);
    assert_eq!(prop.proposed_by, admin);
    assert_eq!(prop.identity, identity);
    assert!(matches!(
        prop.status,
        crate::governance_approval::ProposalStatus::Open
    ));
}

#[test]
fn test_vote_approve_and_execute() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, core::slice::from_ref(&g1), 5100, 1);
    let _id = client.propose_slash(&admin, &identity, &100_i128);
    client.governance_vote(&g1, &0_u64, &true);
    let bond = client.execute_slash_with_governance(&admin, &0_u64);
    assert_eq!(bond.slashed_amount, 100);

    // Execution routes through slashing::slash_bond, so slash history is recorded.
    assert_eq!(client.get_slash_count(&identity), 1);
    let history = client.get_slash_history_page(&identity, &0_u32, &10_u32);
    assert_eq!(history.len(), 1);
    let record = history.get(0).unwrap();
    assert_eq!(record.slash_amount, 100);
    assert_eq!(record.total_slashed_after, 100);
}

#[test]
#[should_panic(expected = "proposal not approved")]
fn test_vote_reject_then_execute_fails() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, core::slice::from_ref(&g1), 5100, 1);
    let _id = client.propose_slash(&admin, &identity, &100_i128);
    client.governance_vote(&g1, &0_u64, &false);
    client.execute_slash_with_governance(&admin, &0_u64);
}

#[test]
fn test_quorum_two_of_three() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let g2 = Address::generate(&e);
    let g3 = Address::generate(&e);
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, &[g1.clone(), g2.clone(), g3.clone()], 6600, 2);
    let _id = client.propose_slash(&admin, &identity, &50_i128);
    client.governance_vote(&g1, &0_u64, &true);
    client.governance_vote(&g2, &0_u64, &true);
    let bond = client.execute_slash_with_governance(&admin, &0_u64);
    assert_eq!(bond.slashed_amount, 50);
}

#[test]
fn test_delegate_vote() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let g2 = Address::generate(&e);
    let delegate_to = Address::generate(&e);
    let (client, admin, identity) = setup_with_bond_and_governance(&e, &[g1.clone(), g2.clone()], 5100, 1);
    client.governance_delegate(&g1, &delegate_to);
    let _id = client.propose_slash(&admin, &identity, &75_i128);
    client.governance_vote(&delegate_to, &0_u64, &true);
    client.governance_vote(&g2, &0_u64, &true);
    let bond = client.execute_slash_with_governance(&admin, &0_u64);
    assert_eq!(bond.slashed_amount, 75);
}

#[test]
fn test_get_governance_vote() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, core::slice::from_ref(&g1), 5100, 1);
    client.propose_slash(&admin, &identity, &10_i128);
    assert!(client.get_governance_vote(&0_u64, &g1).is_none());
    client.governance_vote(&g1, &0_u64, &true);
    assert_eq!(client.get_governance_vote(&0_u64, &g1), Some(true));
}

#[test]
#[should_panic(expected = "already voted")]
fn test_double_vote_rejected() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, core::slice::from_ref(&g1), 5100, 1);
    client.propose_slash(&admin, &identity, &10_i128);
    client.governance_vote(&g1, &0_u64, &true);
    client.governance_vote(&g1, &0_u64, &false);
}

#[test]
#[should_panic(expected = "not a governor or delegate")]
fn test_non_governor_cannot_vote() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, core::slice::from_ref(&g1), 5100, 1);
    client.propose_slash(&admin, &identity, &10_i128);
    let other = Address::generate(&e);
    client.governance_vote(&other, &0_u64, &true);
}

#[test]
#[should_panic(expected = "only proposer can execute")]
fn test_only_proposer_executes() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let g2 = Address::generate(&e);
    let (client, admin, identity) = setup_with_bond_and_governance(&e, &[g1.clone(), g2.clone()], 5100, 1);
    client.propose_slash(&admin, &identity, &50_i128);
    client.governance_vote(&g1, &0_u64, &true);
    client.governance_vote(&g2, &0_u64, &true);
    client.execute_slash_with_governance(&g1, &0_u64);
}

// ============================================================================
// Regression: checked arithmetic in quorum calculation (issue fix)
// ============================================================================

/// `is_approved` computes `total * quorum_bps / BPS_DENOMINATOR`.
/// Before the fix this used bare `*` and `/` operators; the fix uses
/// `.checked_mul()` / `.checked_div()` surfacing `ContractError::Overflow`.
///
/// This test verifies that a 3-of-3 approval with `quorum_bps = 10_000`
/// (100 %) passes correctly — confirming the refactoring does not change the
/// gate semantics.
#[test]
fn test_quorum_checked_mul_div_exact_100_percent() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let g2 = Address::generate(&e);
    let g3 = Address::generate(&e);
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, &[g1.clone(), g2.clone(), g3.clone()], 10_000, 3);

    let _id = client.propose_slash(&admin, &identity, &100_i128);
    client.governance_vote(&g1, &0_u64, &true);
    client.governance_vote(&g2, &0_u64, &true);
    client.governance_vote(&g3, &0_u64, &true);

    let bond = client.execute_slash_with_governance(&admin, &0_u64);
    assert_eq!(bond.slashed_amount, 100);
}

/// With `quorum_bps = 5_001` (~50.01 %) and 3 governors, the quorum threshold
/// is `ceil(3 * 5_001 / 10_000)` = 2.  Two approvals must suffice; one must not.
///
/// Before the fix the bare `*` could wrap silently in release builds if `total`
/// were large enough; the fix surfaces `ContractError::Overflow` instead.
/// At small governor counts the arithmetic is well within range, verifying
/// the happy path is unchanged.
#[test]
fn test_quorum_checked_mul_div_majority_threshold() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let g2 = Address::generate(&e);
    let g3 = Address::generate(&e);
    // 5_001 bps ≈ 50.01 % — requires 2 out of 3 governors.
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, &[g1.clone(), g2.clone(), g3.clone()], 5_001, 1);

    let _id = client.propose_slash(&admin, &identity, &50_i128);
    client.governance_vote(&g1, &0_u64, &true);
    client.governance_vote(&g2, &0_u64, &true);
    // g3 abstains — 2 approve out of 3, majority holds.

    let bond = client.execute_slash_with_governance(&admin, &0_u64);
    assert_eq!(bond.slashed_amount, 50);
}

#[test]
#[should_panic(expected = "proposal not approved")]
fn test_execution_before_approval_fails() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let g2 = Address::generate(&e);
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, &[g1, g2], 5100, 1);
    client.propose_slash(&admin, &identity, &25_i128);
    client.execute_slash_with_governance(&admin, &0_u64);
}

#[test]
#[should_panic(expected = "proposal voting period expired")]
fn test_vote_after_expiry_rejected() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, core::slice::from_ref(&g1), 5100, 1);
    let _id = client.propose_slash(&admin, &identity, &10_i128);
    let proposal = client.get_slash_proposal(&0_u64).unwrap();
    e.ledger().with_mut(|l| {
        l.timestamp = proposal
            .proposed_at
            .saturating_add(crate::governance_approval::PROPOSAL_VOTING_PERIOD)
            .saturating_add(1);
    });
    client.governance_vote(&g1, &0_u64, &true);
}

#[test]
#[should_panic(expected = "proposal not approved")]
fn test_quorum_boundary_rounds_up() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let g2 = Address::generate(&e);
    let g3 = Address::generate(&e);
    // 51% of 3 governors = 1.53 -> threshold must round up to 2 votes.
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, &[g1.clone(), g2, g3], 5100, 1);
    client.propose_slash(&admin, &identity, &10_i128);
    client.governance_vote(&g1, &0_u64, &true);
    client.execute_slash_with_governance(&admin, &0_u64);
}

#[test]
fn test_delegation_chain() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let g2 = Address::generate(&e);
    let g3 = Address::generate(&e);
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, &[g1.clone(), g2.clone(), g3.clone()], 10_000, 3);
    client.governance_delegate(&g1, &g2);
    client.governance_delegate(&g2, &g3);
    client.propose_slash(&admin, &identity, &50_i128);
    client.governance_vote(&g3, &0_u64, &true);
    let bond = client.execute_slash_with_governance(&admin, &0_u64);
    assert_eq!(bond.slashed_amount, 50);
}

#[test]
fn test_admin_slash_allowed_without_governance_flag() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, core::slice::from_ref(&g1), 5100, 1);
    assert!(!client.slash_requires_governance());
    let bond = client.slash(&admin, &identity, &10_i128);
    assert_eq!(bond.slashed_amount, 10);
}

#[test]
#[should_panic(expected = "governance approval required")]
fn test_admin_slash_blocked_when_governance_required() {
    let e = Env::default();
    let g1 = Address::generate(&e);
    let (client, admin, identity) =
        setup_with_bond_and_governance(&e, core::slice::from_ref(&g1), 5100, 1);
    client.set_slash_requires_governance(&admin, &true);
    assert!(client.slash_requires_governance());
    client.slash(&admin, &identity, &10_i128);
}
