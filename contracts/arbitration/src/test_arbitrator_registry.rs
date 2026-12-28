//! Tests for the indexed arbitrator registry (issue #1942).
//!
//! Covers: cap enforcement, re-registering an existing arbitrator at the cap
//! (weight update allowed), swap-and-pop ordering, pagination after removals,
//! snapshot correctness with the indexed layout, and chunked migration.

use super::*;
use soroban_sdk::testutils::{Address as _, Ledger};
use soroban_sdk::{Address, Env, String};
use status::ArbitrationError;

fn advance(e: &Env, secs: u64) {
    e.ledger().set(soroban_sdk::testutils::LedgerInfo {
        timestamp: e.ledger().timestamp() + secs,
        protocol_version: 22,
        sequence_number: 1,
        network_id: [0; 32],
        base_reserve: 10,
        min_temp_entry_ttl: 16,
        min_persistent_entry_ttl: 16,
        max_entry_ttl: 10_000_000,
    });
}

struct Setup<'a> {
    env: Env,
    admin: Address,
    client: CredenceArbitrationClient<'a>,
}

fn setup() -> Setup<'static> {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let contract_id = env.register(CredenceArbitration, ());
    let client = CredenceArbitrationClient::new(&env, &contract_id);
    client.initialize(&admin);
    Setup { env, admin, client }
}

// ---------------------------------------------------------------------------
// Cap enforcement
// ---------------------------------------------------------------------------

#[test]
fn cap_blocks_new_registration_when_full() {
    let s = setup();
    // Set a small cap so the test runs fast.
    s.client.set_max_arbitrators(&s.admin, &3);
    assert_eq!(s.client.get_max_arbitrators(), 3);

    let a = Address::generate(&s.env);
    let b = Address::generate(&s.env);
    let c = Address::generate(&s.env);
    s.client.register_arbitrator(&a, &10);
    s.client.register_arbitrator(&b, &20);
    s.client.register_arbitrator(&c, &30);

    // Fourth new address must fail.
    let d = Address::generate(&s.env);
    let err = s
        .client
        .try_register_arbitrator(&d, &40)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::ArbitratorCapReached);
}

#[test]
fn weight_update_allowed_when_at_cap() {
    let s = setup();
    s.client.set_max_arbitrators(&s.admin, &2);

    let a = Address::generate(&s.env);
    let b = Address::generate(&s.env);
    s.client.register_arbitrator(&a, &10);
    s.client.register_arbitrator(&b, &20);

    // Re-registering an existing arbitrator must succeed even at the cap.
    s.client.register_arbitrator(&a, &99);
    assert_eq!(s.client.get_arbitrator_weight(&a), 99);

    // A brand-new address is still blocked.
    let c = Address::generate(&s.env);
    let err = s
        .client
        .try_register_arbitrator(&c, &5)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::ArbitratorCapReached);
}

#[test]
fn unregister_frees_one_slot() {
    let s = setup();
    s.client.set_max_arbitrators(&s.admin, &2);

    let a = Address::generate(&s.env);
    let b = Address::generate(&s.env);
    s.client.register_arbitrator(&a, &10);
    s.client.register_arbitrator(&b, &20);

    // At cap; unregister a → free one slot.
    s.client.unregister_arbitrator(&a);

    let c = Address::generate(&s.env);
    s.client.register_arbitrator(&c, &30);
    assert_eq!(s.client.get_arbitrator_weight(&c), 30);
}

// ---------------------------------------------------------------------------
// Swap-and-pop ordering
// ---------------------------------------------------------------------------

#[test]
fn swap_and_pop_fills_gap_with_tail() {
    let s = setup();

    let a = Address::generate(&s.env);
    let b = Address::generate(&s.env);
    let c = Address::generate(&s.env);
    s.client.register_arbitrator(&a, &1);
    s.client.register_arbitrator(&b, &2);
    s.client.register_arbitrator(&c, &3);

    // Remove middle element (b); c should move to slot 1.
    s.client.unregister_arbitrator(&b);

    let (page, next) = s.client.get_arbitrators_page(&0, &10);
    assert_eq!(next, None);
    assert_eq!(page.len(), 2);
    // a stays at slot 0; c fills slot 1 (swap-and-pop).
    assert!(page.contains(&a));
    assert!(page.contains(&c));
    assert!(!page.contains(&b));
}

#[test]
fn swap_and_pop_last_element_removes_cleanly() {
    let s = setup();

    let a = Address::generate(&s.env);
    let b = Address::generate(&s.env);
    s.client.register_arbitrator(&a, &1);
    s.client.register_arbitrator(&b, &2);

    // Remove the tail — no swap needed.
    s.client.unregister_arbitrator(&b);

    let (page, next) = s.client.get_arbitrators_page(&0, &10);
    assert_eq!(next, None);
    assert_eq!(page.len(), 1);
    assert_eq!(page.get(0).unwrap(), a);
}

#[test]
fn swap_and_pop_only_element() {
    let s = setup();

    let a = Address::generate(&s.env);
    s.client.register_arbitrator(&a, &5);
    s.client.unregister_arbitrator(&a);

    // Registry is empty; cursor 0 is out of range.
    let err = s
        .client
        .try_get_arbitrators_page(&0, &10)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::CursorOutOfRange);
}

// ---------------------------------------------------------------------------
// Pagination after removals
// ---------------------------------------------------------------------------

#[test]
fn pagination_is_gapless_after_multiple_removals() {
    let s = setup();

    let mut arbs = soroban_sdk::Vec::new(&s.env);
    for _ in 0..6 {
        let a = Address::generate(&s.env);
        arbs.push_back(a.clone());
        s.client.register_arbitrator(&a, &10);
    }

    // Remove elements at original positions 1 and 3.
    s.client.unregister_arbitrator(&arbs.get(1).unwrap());
    s.client.unregister_arbitrator(&arbs.get(3).unwrap());

    // Collect all pages.
    let mut all = soroban_sdk::Vec::new(&s.env);
    let mut cursor = 0u32;
    loop {
        let (page, next) = s.client.get_arbitrators_page(&cursor, &3);
        for addr in page.iter() {
            all.push_back(addr);
        }
        match next {
            Some(n) => cursor = n,
            None => break,
        }
    }

    // 4 entries remain; no duplicates; no gaps.
    assert_eq!(all.len(), 4);
    // Each surviving address appears exactly once.
    for addr in all.iter() {
        let mut count = 0u32;
        for a in all.iter() {
            if a == addr {
                count += 1;
            }
        }
        assert_eq!(count, 1);
    }
}

// ---------------------------------------------------------------------------
// Snapshot correctness
// ---------------------------------------------------------------------------

#[test]
fn snapshot_uses_indexed_weights() {
    let s = setup();

    let arb1 = Address::generate(&s.env);
    let arb2 = Address::generate(&s.env);
    let creator = Address::generate(&s.env);

    s.client.register_arbitrator(&arb1, &10);
    s.client.register_arbitrator(&arb2, &25);

    let dispute_id = s
        .client
        .create_dispute(&creator, &String::from_str(&s.env, "snap"), &3600);

    // Update arb1 weight after snapshot; tally must still reflect snapshot value.
    s.client.register_arbitrator(&arb1, &99);

    s.client.vote(&arb1, &dispute_id, &1);
    s.client.vote(&arb2, &dispute_id, &2);

    assert_eq!(s.client.get_tally(&dispute_id, &1), 10);
    assert_eq!(s.client.get_tally(&dispute_id, &2), 25);

    advance(&s.env, 3601);
    assert_eq!(s.client.resolve_dispute(&dispute_id), 2);
}

#[test]
fn snapshot_excludes_arbitrators_registered_after_dispute() {
    let s = setup();

    let arb1 = Address::generate(&s.env);
    let late = Address::generate(&s.env);
    let creator = Address::generate(&s.env);

    s.client.register_arbitrator(&arb1, &10);
    let dispute_id = s
        .client
        .create_dispute(&creator, &String::from_str(&s.env, "late"), &3600);

    // Register late arbitrator after dispute creation.
    s.client.register_arbitrator(&late, &100);

    let err = s
        .client
        .try_vote(&late, &dispute_id, &1)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::NotArbitrator);
}

// ---------------------------------------------------------------------------
// Migration in chunks
// ---------------------------------------------------------------------------

#[test]
fn migrate_moves_legacy_entries_to_persistent_storage() {
    let s = setup();
    let contract_id = s.env.register(CredenceArbitration, ());
    let client = CredenceArbitrationClient::new(&s.env, &contract_id);
    client.initialize(&s.admin);

    // Inject legacy instance-storage entries directly (simulating pre-upgrade state).
    let arb1 = Address::generate(&s.env);
    let arb2 = Address::generate(&s.env);
    let arb3 = Address::generate(&s.env);
    s.env.as_contract(&contract_id, || {
        s.env
            .storage()
            .instance()
            .set(&DataKey::Arbitrator(arb1.clone()), &10_i128);
        s.env
            .storage()
            .instance()
            .set(&DataKey::Arbitrator(arb2.clone()), &20_i128);
        s.env
            .storage()
            .instance()
            .set(&DataKey::Arbitrator(arb3.clone()), &30_i128);
        // Build the legacy flat registry Vec.
        let mut reg = soroban_sdk::Vec::new(&s.env);
        reg.push_back(arb1.clone());
        reg.push_back(arb2.clone());
        reg.push_back(arb3.clone());
        s.env
            .storage()
            .instance()
            .set(&DataKey::ArbitratorRegistry, &reg);
    });

    // Migrate in two chunks: first 2, then remainder.
    let (count1, next1) = client.migrate_arbitrator_registry(&s.admin, &0, &2);
    assert_eq!(count1, 2);
    assert_eq!(next1, Some(2));

    let (count2, next2) = client.migrate_arbitrator_registry(&s.admin, &2, &2);
    assert_eq!(count2, 1);
    assert_eq!(next2, None);

    // All three should now be readable via get_arbitrator_weight.
    assert_eq!(client.get_arbitrator_weight(&arb1), 10);
    assert_eq!(client.get_arbitrator_weight(&arb2), 20);
    assert_eq!(client.get_arbitrator_weight(&arb3), 30);

    // And visible through pagination.
    let (page, next) = client.get_arbitrators_page(&0, &10);
    assert_eq!(page.len(), 3);
    assert_eq!(next, None);
}

#[test]
fn migrate_respects_cap() {
    let s = setup();
    let contract_id = s.env.register(CredenceArbitration, ());
    let client = CredenceArbitrationClient::new(&s.env, &contract_id);
    client.initialize(&s.admin);

    let arb1 = Address::generate(&s.env);
    let arb2 = Address::generate(&s.env);
    s.env.as_contract(&contract_id, || {
        s.env
            .storage()
            .instance()
            .set(&DataKey::Arbitrator(arb1.clone()), &10_i128);
        s.env
            .storage()
            .instance()
            .set(&DataKey::Arbitrator(arb2.clone()), &20_i128);
        let mut reg = soroban_sdk::Vec::new(&s.env);
        reg.push_back(arb1.clone());
        reg.push_back(arb2.clone());
        s.env
            .storage()
            .instance()
            .set(&DataKey::ArbitratorRegistry, &reg);
        // Set cap to 1 so the second migration entry hits the limit.
        s.env
            .storage()
            .instance()
            .set(&DataKey::MaxArbitrators, &1_u32);
    });

    let err = client
        .try_migrate_arbitrator_registry(&s.admin, &0, &10)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, ArbitrationError::ArbitratorCapReached);
}

#[test]
fn migrate_empty_registry_returns_none() {
    let s = setup();
    let (count, next) = s.client.migrate_arbitrator_registry(&s.admin, &0, &10);
    assert_eq!(count, 0);
    assert_eq!(next, None);
}

#[test]
fn migrate_skips_already_indexed_entries() {
    let s = setup();
    let contract_id = s.env.register(CredenceArbitration, ());
    let client = CredenceArbitrationClient::new(&s.env, &contract_id);
    client.initialize(&s.admin);

    let arb1 = Address::generate(&s.env);
    // Register arb1 through the normal path (already indexed).
    client.register_arbitrator(&arb1, &50);

    // Also inject it in the legacy Vec as if it pre-exists.
    s.env.as_contract(&contract_id, || {
        s.env
            .storage()
            .instance()
            .set(&DataKey::Arbitrator(arb1.clone()), &10_i128);
        let mut reg = soroban_sdk::Vec::new(&s.env);
        reg.push_back(arb1.clone());
        s.env
            .storage()
            .instance()
            .set(&DataKey::ArbitratorRegistry, &reg);
    });

    let (count, next) = client.migrate_arbitrator_registry(&s.admin, &0, &10);
    // Already indexed → skipped, not double-counted.
    assert_eq!(count, 0);
    assert_eq!(next, None);

    // Weight stays at the value set by the normal registration (50), not the legacy 10.
    assert_eq!(client.get_arbitrator_weight(&arb1), 50);
}
