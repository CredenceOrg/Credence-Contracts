//! Tests for the per-owner delegation index and paginated owner view (issue #1921).

use super::*;
use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::Env;

const EXPIRES_AT: u64 = 10_000;

fn setup() -> (Env, CredenceDelegationClient<'static>) {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = e.register(CredenceDelegation, ());
    let client = CredenceDelegationClient::new(&e, &contract_id);
    let admin = Address::generate(&e);
    client.initialize(&admin);
    (e, client)
}

fn add_delegation(
    client: &CredenceDelegationClient<'_>,
    owner: &Address,
    delegate: &Address,
    delegation_type: DelegationType,
    nonce: u64,
) {
    client.delegate(owner, delegate, &delegation_type, &EXPIRES_AT, &nonce);
}

// ---------------------------------------------------------------------------
// Pagination boundaries
// ---------------------------------------------------------------------------

#[test]
fn test_pagination_boundaries() {
    let (e, client) = setup();
    let owner = Address::generate(&e);

    for i in 0..60_u64 {
        let d = Address::generate(&e);
        add_delegation(&client, &owner, &d, DelegationType::Attestation, i);
    }

    assert_eq!(client.get_delegation_count(&owner), 60);

    // limit over the cap is clamped to MAX_DELEGATIONS_PAGE_LIMIT (50)
    let full_page = client.get_delegations_by_owner(&owner, &0_u32, &100_u32);
    assert_eq!(full_page.len(), 50);

    // second page returns the remaining entries
    let second_page = client.get_delegations_by_owner(&owner, &50_u32, &100_u32);
    assert_eq!(second_page.len(), 10);

    // limit 0 returns an empty page
    let empty = client.get_delegations_by_owner(&owner, &0_u32, &0_u32);
    assert_eq!(empty.len(), 0);

    // start == count is out of range
    let err = client
        .try_get_delegations_by_owner(&owner, &60_u32, &10_u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(ContractError::CursorOutOfRange as u32)
    );

    // start > count is also out of range
    assert!(client
        .try_get_delegations_by_owner(&owner, &99_u32, &10_u32)
        .is_err());
}

#[test]
fn test_empty_owner_query_is_cursor_out_of_range() {
    let (e, client) = setup();
    let owner = Address::generate(&e);
    assert_eq!(client.get_delegation_count(&owner), 0);
    let err = client
        .try_get_delegations_by_owner(&owner, &0_u32, &10_u32)
        .unwrap_err()
        .unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(ContractError::CursorOutOfRange as u32)
    );
}

// ---------------------------------------------------------------------------
// Swap-and-pop on cleanup
// ---------------------------------------------------------------------------

#[test]
fn test_cleanup_swap_and_pop_keeps_dense_index() {
    let (e, client) = setup();
    let owner = Address::generate(&e);
    let a = Address::generate(&e);
    let b = Address::generate(&e);
    let c = Address::generate(&e);

    add_delegation(&client, &owner, &a, DelegationType::Attestation, 0);
    add_delegation(&client, &owner, &b, DelegationType::Management, 1);
    add_delegation(&client, &owner, &c, DelegationType::Attestation, 2);
    assert_eq!(client.get_delegation_count(&owner), 3);

    // Expire all delegations and clean up the middle entry (index 1).
    e.ledger().with_mut(|li| li.timestamp = EXPIRES_AT);
    client.cleanup_expired(&owner, &b, &DelegationType::Management);

    assert_eq!(client.get_delegation_count(&owner), 2);
    let page = client.get_delegations_by_owner(&owner, &0_u32, &10_u32);
    assert_eq!(page.len(), 2);
    let mut found_a = false;
    let mut found_c = false;
    for i in 0..page.len() {
        let entry = page.get(i).unwrap();
        if entry.delegate == a {
            found_a = true;
            assert_eq!(entry.delegation_type, DelegationType::Attestation);
        } else if entry.delegate == c {
            found_c = true;
            assert_eq!(entry.delegation_type, DelegationType::Attestation);
        } else {
            panic!("cleaned delegation must not appear in index");
        }
    }
    assert!(found_a && found_c);

    // Cleaning up the last remaining entry shrinks the index to one.
    client.cleanup_expired(&owner, &c, &DelegationType::Attestation);
    assert_eq!(client.get_delegation_count(&owner), 1);
    let page = client.get_delegations_by_owner(&owner, &0_u32, &10_u32);
    assert_eq!(page.len(), 1);
    assert_eq!(page.get(0).unwrap().delegate, a);

    // And then to zero.
    client.cleanup_expired(&owner, &a, &DelegationType::Attestation);
    assert_eq!(client.get_delegation_count(&owner), 0);
    assert!(client
        .try_get_delegations_by_owner(&owner, &0_u32, &10_u32)
        .is_err());
}

// ---------------------------------------------------------------------------
// Per-owner cap
// ---------------------------------------------------------------------------

#[test]
fn test_per_owner_cap_enforced() {
    let (e, client) = setup();
    let owner = Address::generate(&e);
    let mut nonce = 0_u64;

    for _ in 0..MAX_DELEGATIONS_PER_OWNER {
        let d = Address::generate(&e);
        add_delegation(&client, &owner, &d, DelegationType::Attestation, nonce);
        nonce += 1;
    }
    assert_eq!(
        client.get_delegation_count(&owner),
        MAX_DELEGATIONS_PER_OWNER
    );

    let extra = Address::generate(&e);
    let err = client
        .try_delegate(
            &owner,
            &extra,
            &DelegationType::Attestation,
            &EXPIRES_AT,
            &nonce,
        )
        .unwrap_err()
        .unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(ContractError::StorageCapReached as u32)
    );
    assert_eq!(
        client.get_delegation_count(&owner),
        MAX_DELEGATIONS_PER_OWNER
    );
}

// ---------------------------------------------------------------------------
// Re-delegation does not duplicate
// ---------------------------------------------------------------------------

#[test]
fn test_redelegate_after_revoke_does_not_duplicate() {
    let (e, client) = setup();
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);

    add_delegation(&client, &owner, &delegate, DelegationType::Attestation, 0);
    client.revoke_delegation(&owner, &delegate, &DelegationType::Attestation, &1_u64);
    assert_eq!(client.get_delegation_count(&owner), 1);

    // Re-delegate the exact same (delegate, type) after revocation.
    add_delegation(&client, &owner, &delegate, DelegationType::Attestation, 2);

    assert_eq!(client.get_delegation_count(&owner), 1);
    let page = client.get_delegations_by_owner(&owner, &0_u32, &10_u32);
    assert_eq!(page.len(), 1);
    let entry = page.get(0).unwrap();
    assert_eq!(entry.delegate, delegate);
    assert_eq!(entry.delegation_type, DelegationType::Attestation);
    assert!(entry.summary.is_valid);
    assert_eq!(entry.summary.status, DelegationStatus::Active);
}

#[test]
fn test_duplicate_key_update_does_not_add_index_entry() {
    let (e, client) = setup();
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);

    add_delegation(&client, &owner, &delegate, DelegationType::Management, 0);
    add_delegation(&client, &owner, &delegate, DelegationType::Management, 1);
    assert_eq!(client.get_delegation_count(&owner), 1);

    // Same delegate, different type is a distinct delegation and index slot.
    add_delegation(&client, &owner, &delegate, DelegationType::Attestation, 2);
    assert_eq!(client.get_delegation_count(&owner), 2);
}

// ---------------------------------------------------------------------------
// Budget test for a full page
// ---------------------------------------------------------------------------

#[test]
fn test_full_page_budget() {
    let (e, client) = setup();
    let owner = Address::generate(&e);
    for i in 0..MAX_DELEGATIONS_PAGE_LIMIT as u64 {
        let d = Address::generate(&e);
        add_delegation(&client, &owner, &d, DelegationType::Attestation, i);
    }

    e.cost_estimate().budget().reset_default();
    let page = client.get_delegations_by_owner(&owner, &0_u32, &MAX_DELEGATIONS_PAGE_LIMIT);
    let budget = e.cost_estimate().budget();

    assert_eq!(page.len(), MAX_DELEGATIONS_PAGE_LIMIT);
    assert!(
        budget.cpu_instruction_cost() <= 200_000_000,
        "full page cpu cost exceeded budget: {}",
        budget.cpu_instruction_cost()
    );
    assert!(
        budget.memory_bytes_cost() <= 4_000_000,
        "full page memory cost exceeded budget: {}",
        budget.memory_bytes_cost()
    );
}
