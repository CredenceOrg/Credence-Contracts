//! Event schema regression tests for dispute-resolution lifecycle events.

use super::*;
use credence_arbitration::{CredenceArbitration, CredenceArbitrationClient};
use soroban_sdk::{
    testutils::{Address as _, Events as _, Ledger},
    Address, Env, String, Symbol, TryFromVal, Val,
};

fn setup() -> (Env, Address, Address, Address) {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register(DisputeResolutionContract, ());
    let creator = Address::generate(&env);
    let resolver = Address::generate(&env);
    (env, contract_id, creator, resolver)
}

fn assert_event_schema<T>(env: &Env, event_index: u32, name: &str, id: u64, expected_data: T)
where
    T: TryFromVal<Env, Val> + PartialEq + core::fmt::Debug,
{
    let events = env.events().all();
    let event = events.get(event_index).expect("event exists");
    let topics = event.1;
    assert_eq!(topics.len(), 2, "{name} must have two topics");

    let event_name = Symbol::try_from_val(env, &topics.get(0).unwrap()).unwrap();
    assert_eq!(event_name, Symbol::new(env, name));
    let event_id = u64::try_from_val(env, &topics.get(1).unwrap()).unwrap();
    assert_eq!(event_id, id);

    let data = T::try_from_val(env, &event.2).unwrap();
    assert_eq!(data, expected_data);
}

/// Advance the ledger clock so an arbitration voting window can elapse.
fn advance(env: &Env, secs: u64) {
    env.ledger().set(soroban_sdk::testutils::LedgerInfo {
        timestamp: env.ledger().timestamp() + secs,
        protocol_version: 22,
        sequence_number: 1,
        network_id: [0; 32],
        base_reserve: 10,
        min_temp_entry_ttl: 16,
        min_persistent_entry_ttl: 16,
        max_entry_ttl: 1000,
    });
}

/// Registers and initializes the real arbitration contract, then drives one
/// arbitration dispute owned by `creator` to a final `Resolved` ruling with
/// outcome `1`.
fn setup_resolved_arbitration(env: &Env, creator: &Address) -> (Address, u64, u32) {
    let arbitration_id = env.register(CredenceArbitration, ());
    let arbitration = CredenceArbitrationClient::new(env, &arbitration_id);
    let admin = Address::generate(env);
    arbitration.initialize(&admin);

    let arbitrator = Address::generate(env);
    arbitration.register_arbitrator(&arbitrator, &10);

    let arbitration_dispute_id =
        arbitration.create_dispute(creator, &String::from_str(env, "arb dispute"), &3600);
    arbitration.vote(&arbitrator, &arbitration_dispute_id, &1);

    advance(env, 3601);
    let outcome = arbitration.resolve_dispute(&arbitration_dispute_id);
    assert_eq!(outcome, 1);

    (arbitration_id, arbitration_dispute_id, outcome)
}

#[test]
fn created_event_schema_is_pinned() {
    let (env, contract_id, creator, resolver) = setup();
    let id = env.as_contract(&contract_id, || {
        DisputeResolutionContract::create_dispute(env.clone(), creator.clone(), resolver.clone())
    });

    assert_eq!(env.events().all().len(), 1);
    assert_event_schema(&env, 0, "created", id, (creator, resolver));
}

#[test]
fn resolved_event_schema_is_pinned() {
    let (env, contract_id, creator, resolver) = setup();
    let id = env.as_contract(&contract_id, || {
        DisputeResolutionContract::create_dispute(env.clone(), creator.clone(), resolver.clone())
    });

    env.as_contract(&contract_id, || {
        DisputeResolutionContract::resolve(env.clone(), resolver.clone(), id).unwrap();
    });

    // `events().all()` reports only the most recent invocation's events.
    assert_eq!(env.events().all().len(), 1);
    assert_event_schema(&env, 0, "resolved", id, (creator, resolver));
}

#[test]
fn closed_event_schema_is_pinned() {
    let (env, contract_id, creator, resolver) = setup();
    let id = env.as_contract(&contract_id, || {
        DisputeResolutionContract::create_dispute(env.clone(), creator.clone(), resolver.clone())
    });

    env.as_contract(&contract_id, || {
        DisputeResolutionContract::close(env.clone(), resolver.clone(), id).unwrap();
    });

    // `events().all()` reports only the most recent invocation's events.
    assert_eq!(env.events().all().len(), 1);
    assert_event_schema(&env, 0, "closed", id, (creator, resolver));
}

#[test]
fn failed_transitions_emit_no_events() {
    let (env, contract_id, creator, resolver) = setup();
    let id = env.as_contract(&contract_id, || {
        DisputeResolutionContract::create_dispute(env.clone(), creator, resolver.clone())
    });
    let stranger = Address::generate(&env);

    env.as_contract(&contract_id, || {
        assert_eq!(
            DisputeResolutionContract::resolve(env.clone(), stranger.clone(), id),
            Err(DisputeError::Unauthorized)
        );
    });
    assert_eq!(env.events().all().len(), 0);

    env.as_contract(&contract_id, || {
        DisputeResolutionContract::resolve(env.clone(), resolver.clone(), id).unwrap();
    });
    assert_eq!(env.events().all().len(), 1);

    env.as_contract(&contract_id, || {
        assert_eq!(
            DisputeResolutionContract::resolve(env.clone(), resolver.clone(), id),
            Err(DisputeError::AlreadyClosed)
        );
        assert_eq!(
            DisputeResolutionContract::close(env.clone(), stranger.clone(), id),
            Err(DisputeError::Unauthorized)
        );
    });
    assert_eq!(env.events().all().len(), 0);

    env.as_contract(&contract_id, || {
        DisputeResolutionContract::close(env.clone(), resolver.clone(), id).unwrap();
    });
    assert_eq!(env.events().all().len(), 1);

    env.as_contract(&contract_id, || {
        assert_eq!(
            DisputeResolutionContract::close(env.clone(), resolver.clone(), id),
            Err(DisputeError::AlreadyClosed)
        );
    });
    assert_eq!(env.events().all().len(), 0);
}

#[test]
fn arb_bound_event_schema_is_pinned() {
    let (env, contract_id, creator, _resolver) = setup();
    let (arbitration_id, arbitration_dispute_id, _outcome) =
        setup_resolved_arbitration(&env, &creator);

    let id = env.as_contract(&contract_id, || {
        DisputeResolutionContract::create_arbitration_dispute(
            env.clone(),
            creator.clone(),
            arbitration_id.clone(),
            arbitration_dispute_id,
        )
    });

    // `create_arbitration_dispute` emits `created` then `arb_bound`.
    let events = env.events().all();
    assert_eq!(events.len(), 2);
    assert_event_schema(&env, 0, "created", id, (creator, arbitration_id.clone()));
    assert_event_schema(
        &env,
        1,
        "arb_bound",
        id,
        (arbitration_id, arbitration_dispute_id),
    );
}

#[test]
fn arb_res_event_schema_is_pinned() {
    let (env, contract_id, creator, _resolver) = setup();
    let (arbitration_id, arbitration_dispute_id, outcome) =
        setup_resolved_arbitration(&env, &creator);

    let id = env.as_contract(&contract_id, || {
        DisputeResolutionContract::create_arbitration_dispute(
            env.clone(),
            creator.clone(),
            arbitration_id.clone(),
            arbitration_dispute_id,
        )
    });

    env.as_contract(&contract_id, || {
        DisputeResolutionContract::resolve(env.clone(), arbitration_id.clone(), id).unwrap();
    });

    // Resolving an arbitration-backed dispute emits `resolved` then `arb_res`.
    let events = env.events().all();
    assert_eq!(events.len(), 2);
    assert_event_schema(&env, 0, "resolved", id, (creator, arbitration_id));
    assert_event_schema(&env, 1, "arb_res", id, (arbitration_dispute_id, outcome));
}
