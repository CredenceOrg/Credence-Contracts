//! Pagination and index coverage for creator and resolver dispute lookups.

use crate::{DataKey, DisputeError, DisputeResolutionContract, DisputeResolutionContractClient};
use credence_arbitration::{CredenceArbitration, CredenceArbitrationClient};
use soroban_sdk::{
    testutils::{storage::Persistent as _, Address as _, Ledger as _},
    Address, Env, String, Vec,
};

fn setup() -> (Env, Address, DisputeResolutionContractClient<'static>) {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register(DisputeResolutionContract, ());
    let client = DisputeResolutionContractClient::new(&env, &contract_id);
    (env, contract_id, client)
}

#[test]
fn multiple_creators_and_resolvers_are_indexed_independently() {
    let (env, _contract_id, client) = setup();
    let creator_a = Address::generate(&env);
    let creator_b = Address::generate(&env);
    let resolver_x = Address::generate(&env);
    let resolver_y = Address::generate(&env);

    let d0 = client.create_dispute(&creator_a, &resolver_x);
    let d1 = client.create_dispute(&creator_b, &resolver_x);
    let d2 = client.create_dispute(&creator_a, &resolver_y);
    let d3 = client.create_dispute(&creator_a, &creator_a);

    assert_eq!(
        client.get_disputes_by_creator(&creator_a, &0, &10),
        (Vec::from_array(&env, [d0, d2, d3]), None)
    );
    assert_eq!(
        client.get_disputes_by_creator(&creator_b, &0, &10),
        (Vec::from_array(&env, [d1]), None)
    );
    assert_eq!(
        client.get_disputes_by_resolver(&resolver_x, &0, &10),
        (Vec::from_array(&env, [d0, d1]), None)
    );
    assert_eq!(
        client.get_disputes_by_resolver(&resolver_y, &0, &10),
        (Vec::from_array(&env, [d2]), None)
    );
    assert_eq!(
        client.get_disputes_by_resolver(&creator_a, &0, &10),
        (Vec::from_array(&env, [d3]), None)
    );
}

#[test]
fn cursor_walk_reaches_none_in_creation_order() {
    let (env, _contract_id, client) = setup();
    let creator = Address::generate(&env);
    let other_creator = Address::generate(&env);
    let resolver = Address::generate(&env);
    let other_resolver = Address::generate(&env);

    let d0 = client.create_dispute(&creator, &resolver);
    let _noise_0 = client.create_dispute(&other_creator, &other_resolver);
    let d1 = client.create_dispute(&creator, &resolver);
    let d2 = client.create_dispute(&creator, &resolver);
    let _noise_1 = client.create_dispute(&other_creator, &other_resolver);
    let d3 = client.create_dispute(&creator, &resolver);
    let d4 = client.create_dispute(&creator, &resolver);

    let expected = Vec::from_array(&env, [d0, d1, d2, d3, d4]);

    let mut creator_walk = Vec::new(&env);
    let mut cursor = 0_u32;
    let mut pages = 0_u32;
    loop {
        let (page, next) = client.get_disputes_by_creator(&creator, &cursor, &2);
        pages += 1;
        for id in page.iter() {
            creator_walk.push_back(id);
        }
        match next {
            Some(next_cursor) => cursor = next_cursor,
            None => break,
        }
    }
    assert_eq!(pages, 3);
    assert_eq!(creator_walk, expected);

    let mut resolver_walk = Vec::new(&env);
    let mut cursor = 0_u32;
    let mut pages = 0_u32;
    loop {
        let (page, next) = client.get_disputes_by_resolver(&resolver, &cursor, &2);
        pages += 1;
        for id in page.iter() {
            resolver_walk.push_back(id);
        }
        match next {
            Some(next_cursor) => cursor = next_cursor,
            None => break,
        }
    }
    assert_eq!(pages, 3);
    assert_eq!(resolver_walk, expected);
}

#[test]
fn limit_zero_defaults_to_50() {
    let (env, _contract_id, client) = setup();
    let creator = Address::generate(&env);
    let resolver = Address::generate(&env);

    for _ in 0..55_u64 {
        client.create_dispute(&creator, &resolver);
    }

    let (page, next) = client.get_disputes_by_creator(&creator, &0, &0);
    assert_eq!(page.len(), 50);
    assert_eq!(page.get(0), Some(0));
    assert_eq!(page.get(49), Some(49));
    assert_eq!(next, Some(50));

    let (tail, next) = client.get_disputes_by_creator(&creator, &50, &0);
    assert_eq!(tail.len(), 5);
    assert_eq!(tail.get(0), Some(50));
    assert_eq!(tail.get(4), Some(54));
    assert_eq!(next, None);

    let (r_page, r_next) = client.get_disputes_by_resolver(&resolver, &0, &0);
    assert_eq!(r_page, page);
    assert_eq!(r_next, Some(50));

    let (r_tail, r_next) = client.get_disputes_by_resolver(&resolver, &50, &0);
    assert_eq!(r_tail, tail);
    assert_eq!(r_next, None);
}

#[test]
fn limit_is_clamped_at_hard_cap_of_200() {
    let (env, _contract_id, client) = setup();
    let creator = Address::generate(&env);
    let resolver = Address::generate(&env);

    for _ in 0..205_u64 {
        client.create_dispute(&creator, &resolver);
    }

    let (page, next) = client.get_disputes_by_creator(&creator, &0, &500);
    assert_eq!(page.len(), 200);
    assert_eq!(page.get(0), Some(0));
    assert_eq!(page.get(199), Some(199));
    assert_eq!(next, Some(200));

    let (tail, next) = client.get_disputes_by_creator(&creator, &200, &u32::MAX);
    assert_eq!(tail.len(), 5);
    assert_eq!(tail.get(0), Some(200));
    assert_eq!(tail.get(4), Some(204));
    assert_eq!(next, None);

    let (r_page, r_next) = client.get_disputes_by_resolver(&resolver, &0, &u32::MAX);
    assert_eq!(r_page, page);
    assert_eq!(r_next, Some(200));

    let (r_tail, r_next) = client.get_disputes_by_resolver(&resolver, &200, &500);
    assert_eq!(r_tail, tail);
    assert_eq!(r_next, None);
}

#[test]
fn out_of_range_cursor_returns_cursor_out_of_range_error() {
    let (env, _contract_id, client) = setup();
    let creator = Address::generate(&env);
    let resolver = Address::generate(&env);

    assert_eq!(
        client
            .try_get_disputes_by_creator(&creator, &0, &10)
            .unwrap_err()
            .unwrap(),
        DisputeError::CursorOutOfRange
    );
    assert_eq!(
        client
            .try_get_disputes_by_resolver(&resolver, &0, &10)
            .unwrap_err()
            .unwrap(),
        DisputeError::CursorOutOfRange
    );

    client.create_dispute(&creator, &resolver);

    for bad_cursor in [1_u32, 2_u32, u32::MAX] {
        assert_eq!(
            client
                .try_get_disputes_by_creator(&creator, &bad_cursor, &10)
                .unwrap_err()
                .unwrap(),
            DisputeError::CursorOutOfRange
        );
        assert_eq!(
            client
                .try_get_disputes_by_resolver(&resolver, &bad_cursor, &10)
                .unwrap_err()
                .unwrap(),
            DisputeError::CursorOutOfRange
        );
    }
}

#[test]
fn arbitration_dispute_is_indexed_under_creator_and_arbitration_contract() {
    let (env, _contract_id, client) = setup();
    let arbitration_id = env.register(CredenceArbitration, ());
    let arbitration = CredenceArbitrationClient::new(&env, &arbitration_id);
    let admin = Address::generate(&env);
    arbitration.initialize(&admin);

    let creator = Address::generate(&env);
    let plain_resolver = Address::generate(&env);

    let plain_id = client.create_dispute(&creator, &plain_resolver);
    let arb_dispute_id =
        arbitration.create_dispute(&creator, &String::from_str(&env, "bound"), &3600);
    let bound_id = client.create_arbitration_dispute(&creator, &arbitration_id, &arb_dispute_id);

    assert_eq!(
        client.get_disputes_by_creator(&creator, &0, &10),
        (Vec::from_array(&env, [plain_id, bound_id]), None)
    );
    assert_eq!(
        client.get_disputes_by_resolver(&arbitration_id, &0, &10),
        (Vec::from_array(&env, [bound_id]), None)
    );
    assert_eq!(
        client.get_disputes_by_resolver(&plain_resolver, &0, &10),
        (Vec::from_array(&env, [plain_id]), None)
    );
}

#[test]
fn index_entries_and_counts_refresh_persistent_ttl() {
    let (env, contract_id, client) = setup();
    env.ledger()
        .with_mut(|ledger| ledger.min_persistent_entry_ttl = 100);

    let creator = Address::generate(&env);
    let resolver = Address::generate(&env);
    let id = client.create_dispute(&creator, &resolver);

    let creator_count_key = DataKey::CreatorDisputeCount(creator.clone());
    let creator_entry_key = DataKey::CreatorDispute(creator.clone(), 0);
    let resolver_count_key = DataKey::ResolverDisputeCount(resolver.clone());
    let resolver_entry_key = DataKey::ResolverDispute(resolver.clone(), 0);

    env.ledger()
        .with_mut(|ledger| ledger.sequence_number += 2000);
    let (cc_before, ce_before, rc_before, re_before) = env.as_contract(&contract_id, || {
        (
            env.storage().persistent().get_ttl(&creator_count_key),
            env.storage().persistent().get_ttl(&creator_entry_key),
            env.storage().persistent().get_ttl(&resolver_count_key),
            env.storage().persistent().get_ttl(&resolver_entry_key),
        )
    });

    assert_eq!(
        client.get_disputes_by_creator(&creator, &0, &10),
        (Vec::from_array(&env, [id]), None)
    );
    assert_eq!(
        client.get_disputes_by_resolver(&resolver, &0, &10),
        (Vec::from_array(&env, [id]), None)
    );

    env.as_contract(&contract_id, || {
        assert!(env.storage().persistent().get_ttl(&creator_count_key) > cc_before);
        assert!(env.storage().persistent().get_ttl(&creator_entry_key) > ce_before);
        assert!(env.storage().persistent().get_ttl(&resolver_count_key) > rc_before);
        assert!(env.storage().persistent().get_ttl(&resolver_entry_key) > re_before);
    });
}
