//! Tests for call-bound operations: a queued operation is bound to a concrete
//! `(target, func, args)` triple and `execute_operation` invokes it.

use super::*;
use soroban_sdk::{
    contract, contractimpl,
    testutils::{storage::Persistent as _, Address as _, Ledger},
    xdr::ToXdr,
    Address, Bytes, BytesN, Env, IntoVal, Symbol, TryFromVal, Val, Vec,
};

// ?? mock target contract ?????????????????????????????????????????????????

#[contract]
pub struct MockTarget;

#[contractimpl]
impl MockTarget {
    /// The timelock contract address is this contract's admin, so the target
    /// authorizes the timelock (the caller) exactly like a real integration.
    pub fn initialize(e: Env, admin: Address) {
        e.storage()
            .instance()
            .set(&Symbol::new(&e, "admin"), &admin);
        e.storage()
            .instance()
            .set(&Symbol::new(&e, "value"), &0_u32);
        e.storage()
            .instance()
            .set(&Symbol::new(&e, "calls"), &0_u32);
    }

    pub fn set_value(e: Env, value: u32) {
        let admin: Address = e
            .storage()
            .instance()
            .get(&Symbol::new(&e, "admin"))
            .unwrap();
        admin.require_auth();
        e.storage()
            .instance()
            .set(&Symbol::new(&e, "value"), &value);
        let calls: u32 = e
            .storage()
            .instance()
            .get(&Symbol::new(&e, "calls"))
            .unwrap_or(0);
        e.storage()
            .instance()
            .set(&Symbol::new(&e, "calls"), &(calls + 1));
    }

    pub fn get_value(e: Env) -> u32 {
        e.storage()
            .instance()
            .get(&Symbol::new(&e, "value"))
            .unwrap()
    }

    pub fn call_count(e: Env) -> u32 {
        e.storage()
            .instance()
            .get(&Symbol::new(&e, "calls"))
            .unwrap_or(0)
    }

    pub fn panic_call(_e: Env) {
        panic!("target panicked");
    }
}

fn setup() -> (Env, TimelockContractClient<'static>, Address) {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let contract_id = env.register(TimelockContract, ());
    let client = TimelockContractClient::new(&env, &contract_id);
    client.initialize(&admin);
    (env, client, admin)
}

/// Registers the mock target with the timelock as its admin.
fn setup_with_target() -> (
    Env,
    TimelockContractClient<'static>,
    Address,
    MockTargetClient<'static>,
) {
    let (env, client, admin) = setup();
    let target_id = env.register(MockTarget, ());
    let target = MockTargetClient::new(&env, &target_id);
    target.initialize(&client.address);
    // A real target keeps its own instance entry alive; the mock does not, so
    // tests that advance the ledger extend it here to keep the target callable.
    env.as_contract(&target_id, || {
        env.storage()
            .instance()
            .extend_ttl(STORAGE_TTL_EXTEND_TO / 2, STORAGE_TTL_EXTEND_TO);
    });
    (env, client, admin, target)
}

fn args_u32(env: &Env, value: u32) -> Vec<Val> {
    Vec::from_array(env, [value.into_val(env)])
}

fn empty_args(env: &Env) -> Vec<Val> {
    Vec::new(env)
}

// ?? acceptance criteria ??????????????????????????????????????????????????

#[test]
fn call_bound_op_invokes_target() {
    let (env, client, admin, target) = setup_with_target();
    let func = Symbol::new(&env, "set_value");
    let args = args_u32(&env, 7);
    let salt = BytesN::from_array(&env, &[1; 32]);

    let op_id = client.queue_call(
        &admin,
        &target.address,
        &func,
        &args,
        &salt,
        &min_delay_seconds(),
    );
    let op = client.get_operation(&op_id).unwrap();

    // The queued call is inspectable and bound to the operation.
    let call = client.get_call(&op_id).unwrap();
    assert_eq!(call.target, target.address);
    assert_eq!(call.func, func);
    assert_eq!(call.args, args);
    assert_eq!(
        client.hash_call(&call.target, &call.func, &call.args, &call.salt),
        op.op_hash
    );

    env.ledger().with_mut(|li| li.timestamp = op.eta);
    client.execute_operation(&op_id);

    assert_eq!(target.get_value(), 7);
    assert_eq!(target.call_count(), 1);
    assert_eq!(
        client.get_operation(&op_id).unwrap().status,
        OperationStatus::Executed
    );
}

#[test]
fn operations_page_includes_call_bound_ops_and_updated_statuses() {
    let (env, client, admin, target) = setup_with_target();
    let hash_only = BytesN::from_array(&env, &[10; 32]);
    let hash_only_id = client.queue_operation(&admin, &hash_only, &min_delay_seconds());
    let func = Symbol::new(&env, "set_value");
    let args = args_u32(&env, 7);
    let executed_id = client.queue_call(
        &admin,
        &target.address,
        &func,
        &args,
        &BytesN::from_array(&env, &[11; 32]),
        &min_delay_seconds(),
    );
    let cancelled_hash = BytesN::from_array(&env, &[12; 32]);
    let cancelled_hash_id = client.queue_operation(&admin, &cancelled_hash, &min_delay_seconds());
    let cancelled_id = client.queue_call(
        &admin,
        &target.address,
        &func,
        &args,
        &BytesN::from_array(&env, &[13; 32]),
        &min_delay_seconds(),
    );

    let executed = client.get_operation(&executed_id).unwrap();
    env.ledger().with_mut(|li| li.timestamp = executed.eta);
    client.execute_operation(&executed_id);
    client.cancel_operation(&admin, &cancelled_id);

    env.as_contract(&client.address, || {
        assert!(!env
            .storage()
            .instance()
            .has(&DataKey::Operation(executed_id)));
        assert!(!env
            .storage()
            .instance()
            .has(&DataKey::Operation(cancelled_id)));
    });

    let page = client.get_operations_page(&0, &10);
    assert_eq!(page.len(), 4);
    assert_eq!(page.get(0).unwrap().id, hash_only_id);
    assert_eq!(page.get(0).unwrap().status, OperationStatus::Pending);
    assert_eq!(page.get(1).unwrap().id, executed_id);
    assert_eq!(page.get(1).unwrap().status, OperationStatus::Executed);
    assert_eq!(page.get(2).unwrap().id, cancelled_hash_id);
    assert_eq!(page.get(2).unwrap().status, OperationStatus::Pending);
    assert_eq!(page.get(3).unwrap().id, cancelled_id);
    assert_eq!(page.get(3).unwrap().status, OperationStatus::Cancelled);
}

#[test]
fn operation_read_paths_include_legacy_instance_summaries() {
    let (env, client, _admin) = setup();
    let legacy = QueuedOperation {
        id: 0,
        op_hash: BytesN::from_array(&env, &[14; 32]),
        eta: 100,
        expires_at: 200,
        status: OperationStatus::Pending,
    };
    env.as_contract(&client.address, || {
        env.storage()
            .instance()
            .set(&DataKey::Operation(legacy.id), &legacy);
        env.storage()
            .instance()
            .set(&DataKey::OperationCounter, &1_u64);
    });

    assert_eq!(client.get_operation(&0), Some(legacy.clone()));
    assert_eq!(client.get_operations_page(&0, &10).get(0), Some(legacy));
}

#[test]
fn call_bound_op_not_before_eta() {
    let (env, client, admin, target) = setup_with_target();
    let func = Symbol::new(&env, "set_value");
    let args = args_u32(&env, 7);
    let salt = BytesN::from_array(&env, &[2; 32]);

    let op_id = client.queue_call(
        &admin,
        &target.address,
        &func,
        &args,
        &salt,
        &min_delay_seconds(),
    );
    let op = client.get_operation(&op_id).unwrap();

    env.ledger().with_mut(|li| li.timestamp = op.eta - 1);
    let res = client.try_execute_operation(&op_id);
    assert!(res.is_err(), "execution before ETA must fail");

    // Target is untouched and the operation is still pending.
    assert_eq!(target.get_value(), 0);
    assert_eq!(target.call_count(), 0);
    assert_eq!(
        client.get_operation(&op_id).unwrap().status,
        OperationStatus::Pending
    );
}

#[test]
fn call_bound_op_executes_once() {
    let (env, client, admin, target) = setup_with_target();
    let func = Symbol::new(&env, "set_value");
    let args = args_u32(&env, 7);
    let salt = BytesN::from_array(&env, &[3; 32]);

    let op_id = client.queue_call(
        &admin,
        &target.address,
        &func,
        &args,
        &salt,
        &min_delay_seconds(),
    );
    let op = client.get_operation(&op_id).unwrap();

    env.ledger().with_mut(|li| li.timestamp = op.eta);
    client.execute_operation(&op_id);

    let second = client.try_execute_operation(&op_id);
    assert!(second.is_err(), "an operation may only execute once");

    // The target was invoked exactly once.
    assert_eq!(target.call_count(), 1);
    assert!(client.is_operation_executed(&op.op_hash));
}

#[test]
fn failing_target_reverts_status() {
    let (env, client, admin, target) = setup_with_target();
    let func = Symbol::new(&env, "panic_call");
    let args = empty_args(&env);
    let salt = BytesN::from_array(&env, &[4; 32]);

    let op_id = client.queue_call(
        &admin,
        &target.address,
        &func,
        &args,
        &salt,
        &min_delay_seconds(),
    );
    let op = client.get_operation(&op_id).unwrap();

    env.ledger().with_mut(|li| li.timestamp = op.eta);
    let res = client.try_execute_operation(&op_id);
    assert!(res.is_err(), "a panicking target must revert the execution");

    // Effects written before the interaction were rolled back with the call.
    assert_eq!(
        client.get_operation(&op_id).unwrap().status,
        OperationStatus::Pending
    );
    assert!(!client.is_operation_executed(&op.op_hash));
}

#[test]
fn hash_binds_all_fields() {
    let (env, client, _admin, target) = setup_with_target();
    let other_target = Address::generate(&env);
    let func = Symbol::new(&env, "set_value");
    let other_func = Symbol::new(&env, "set_value_v2");
    let salt = BytesN::from_array(&env, &[1; 32]);
    let other_salt = BytesN::from_array(&env, &[2; 32]);
    let args = args_u32(&env, 7);

    let base = client.hash_call(&target.address, &func, &args, &salt);

    // Different target.
    assert_ne!(base, client.hash_call(&other_target, &func, &args, &salt));
    // Different func.
    assert_ne!(
        base,
        client.hash_call(&target.address, &other_func, &args, &salt)
    );
    // Different argument list length.
    assert_ne!(
        base,
        client.hash_call(&target.address, &func, &empty_args(&env), &salt)
    );
    // Different argument value (same length).
    assert_ne!(
        base,
        client.hash_call(&target.address, &func, &args_u32(&env, 8), &salt)
    );
    // Different salt.
    assert_ne!(
        base,
        client.hash_call(&target.address, &func, &args, &other_salt)
    );
    // Same inputs hash identically.
    assert_eq!(base, client.hash_call(&target.address, &func, &args, &salt));
}

// ?? hash pre-image pinning (#1963) ???????????????????????????????????????

/// Builds the documented pre-image by hand:
/// `xdr(network_id) || xdr(timelock_address) || xdr(target) || xdr(func) || xdr(args) || xdr(salt)`.
fn manual_preimage(
    env: &Env,
    timelock: &Address,
    target: &Address,
    func: &Symbol,
    args: &Vec<Val>,
    salt: &BytesN<32>,
) -> Bytes {
    let mut preimage = Bytes::new(env);
    preimage.append(&env.ledger().network_id().to_xdr(env));
    preimage.append(&timelock.to_xdr(env));
    preimage.append(&target.to_xdr(env));
    preimage.append(&func.to_xdr(env));
    preimage.append(&args.to_xdr(env));
    preimage.append(&salt.to_xdr(env));
    preimage
}

/// `hash_call` is exactly `sha256` over the documented pre-image, which
/// starts with the network id.
#[test]
fn hash_call_matches_manual_network_bound_preimage() {
    let (env, client, _admin, target) = setup_with_target();
    let func = Symbol::new(&env, "set_value");
    let args = args_u32(&env, 7);
    let salt = BytesN::from_array(&env, &[11; 32]);

    let expected: BytesN<32> = env
        .crypto()
        .sha256(&manual_preimage(
            &env,
            &client.address,
            &target.address,
            &func,
            &args,
            &salt,
        ))
        .to_bytes();

    assert_eq!(
        client.hash_call(&target.address, &func, &args, &salt),
        expected,
        "hash_call must equal sha256 of the network-id-bound pre-image"
    );

    // The same bytes hashed WITHOUT the leading network id must differ,
    // pinning that the network id genuinely participates in the pre-image.
    let mut without_network = Bytes::new(&env);
    without_network.append(&client.address.to_xdr(&env));
    without_network.append(&target.address.to_xdr(&env));
    without_network.append(&func.to_xdr(&env));
    without_network.append(&args.to_xdr(&env));
    without_network.append(&salt.to_xdr(&env));
    let legacy: BytesN<32> = env.crypto().sha256(&without_network).to_bytes();

    assert_ne!(
        client.hash_call(&target.address, &func, &args, &salt),
        legacy,
        "the network id must change the hash"
    );
}

/// `hash_call` delegates to the same pre-image helper the queue path uses.
#[test]
fn hash_call_delegates_to_compute_call_hash() {
    let (env, client, _admin, target) = setup_with_target();
    let func = Symbol::new(&env, "set_value");
    let args = args_u32(&env, 9);
    let salt = BytesN::from_array(&env, &[12; 32]);

    assert_eq!(
        client.hash_call(&target.address, &func, &args, &salt),
        compute_call_hash(&env, &target.address, &func, &args, &salt),
        "hash_call and the queue path must share one pre-image helper"
    );
}

/// The `op_hash` stored on a queued call-bound operation is exactly
/// `hash_call(target, func, args, salt)` for the same network.
#[test]
fn queued_op_hash_equals_hash_call() {
    let (env, client, admin, target) = setup_with_target();
    let func = Symbol::new(&env, "set_value");
    let args = args_u32(&env, 7);
    let salt = BytesN::from_array(&env, &[13; 32]);

    let op_id = client.queue_call(
        &admin,
        &target.address,
        &func,
        &args,
        &salt,
        &min_delay_seconds(),
    );
    let op = client.get_operation(&op_id).unwrap();

    assert_eq!(
        op.op_hash,
        client.hash_call(&target.address, &func, &args, &salt),
        "the queued operation's stored hash must equal hash_call"
    );
}

#[test]
fn cancelled_call_never_runs() {
    let (env, client, admin, target) = setup_with_target();
    let func = Symbol::new(&env, "set_value");
    let args = args_u32(&env, 7);
    let salt = BytesN::from_array(&env, &[5; 32]);

    let op_id = client.queue_call(
        &admin,
        &target.address,
        &func,
        &args,
        &salt,
        &min_delay_seconds(),
    );
    let op = client.get_operation(&op_id).unwrap();

    client.cancel_operation(&admin, &op_id);

    env.ledger().with_mut(|li| li.timestamp = op.eta);
    let res = client.try_execute_operation(&op_id);
    assert!(res.is_err(), "a cancelled call must never run");

    assert_eq!(target.get_value(), 0);
    assert_eq!(target.call_count(), 0);
    assert!(!client.is_operation_executed(&op.op_hash));
}

// ── TTL lifetime across the execution window ──────────────────────────────

/// Advance the ledger by `seconds` worth of ledgers (5 s per ledger).
///
/// Queued records are read at queue time only, so the test records are checked
/// after the chain has moved on with no read in between.
fn advance_ledger(env: &Env, seconds: u64) {
    let ledgers = (seconds / SECONDS_PER_LEDGER) as u32;
    env.ledger().with_mut(|li| {
        li.sequence_number += ledgers;
        li.timestamp += seconds;
    });
}

#[test]
fn call_bound_op_ttl_covers_its_execution_window() {
    let (env, client, admin, target) = setup_with_target();
    let func = Symbol::new(&env, "set_value");
    let args = args_u32(&env, 7);
    let salt = BytesN::from_array(&env, &[10; 32]);

    let op_id = client.queue_call(
        &admin,
        &target.address,
        &func,
        &args,
        &salt,
        &min_delay_seconds(),
    );
    let op = client.get_operation(&op_id).unwrap();

    // The TTL written at queue time must outlive `expires_at`, not just the
    // next few minutes, otherwise the record can archive before `eta`.
    let needed = ledgers_until(op.expires_at, env.ledger().timestamp());
    let ttl = env.as_contract(&client.address, || {
        env.storage()
            .persistent()
            .get_ttl(&DataKey::CallBoundOperation(op_id))
    });
    assert!(
        ttl >= needed,
        "record TTL {ttl} does not reach expires_at at {needed} ledgers"
    );

    // Let the whole minimum delay pass without touching the record.
    advance_ledger(&env, min_delay_seconds());

    // The record is still there after the delay, so execution succeeds.
    assert_eq!(
        client.get_operation(&op_id).unwrap().status,
        OperationStatus::Pending
    );
    client.execute_operation(&op_id);
    assert_eq!(target.get_value(), 7);
    assert_eq!(target.call_count(), 1);
    assert_eq!(
        client.get_operation(&op_id).unwrap().status,
        OperationStatus::Executed
    );
}

#[test]
fn hash_only_op_ttl_covers_its_execution_window() {
    let (env, client, admin, _target) = setup_with_target();
    let op_hash = BytesN::from_array(&env, &[11; 32]);

    let op_id = client.queue_operation(&admin, &op_hash, &min_delay_seconds());
    let op = client.get_operation(&op_id).unwrap();

    let needed = ledgers_until(op.expires_at, env.ledger().timestamp());
    let ttl = env.as_contract(&client.address, || {
        env.storage()
            .persistent()
            .get_ttl(&DataKey::Operation(op_id))
    });
    assert!(
        ttl >= needed,
        "record TTL {ttl} does not reach expires_at at {needed} ledgers"
    );

    advance_ledger(&env, min_delay_seconds());

    assert_eq!(
        client.get_operation(&op_id).unwrap().status,
        OperationStatus::Pending
    );
    client.execute_operation(&op_id);
    assert_eq!(
        client.get_operation(&op_id).unwrap().status,
        OperationStatus::Executed
    );
    assert!(client.is_operation_executed(&op_hash));
}

#[test]
fn ttl_covers_window_beyond_the_default_extend_to() {
    // A delay longer than the flat extend-to value must extend further, so the
    // record is still alive when its window opens.
    let long_delay = u64::from(PERSISTENT_TTL_EXTEND_TO) * SECONDS_PER_LEDGER * 2;
    let (env, client, admin, target) = setup_with_target();
    let func = Symbol::new(&env, "set_value");
    let args = args_u32(&env, 9);
    let salt = BytesN::from_array(&env, &[12; 32]);

    let op_id = client.queue_call(&admin, &target.address, &func, &args, &salt, &long_delay);
    let op = client.get_operation(&op_id).unwrap();

    let needed = ledgers_until(op.expires_at, env.ledger().timestamp());
    assert!(needed > PERSISTENT_TTL_EXTEND_TO);
    let ttl = env.as_contract(&client.address, || {
        env.storage()
            .persistent()
            .get_ttl(&DataKey::CallBoundOperation(op_id))
    });
    assert!(
        ttl >= needed,
        "record TTL {ttl} does not reach expires_at at {needed} ledgers"
    );
}

#[test]
fn ledgers_until_rounds_up_and_clamps_to_the_network_maximum() {
    // A 0 or past expiry needs no extra ledgers.
    assert_eq!(ledgers_until(100, 100), 0);
    assert_eq!(ledgers_until(99, 100), 0);
    // Part of a ledger still needs a whole ledger.
    assert_eq!(ledgers_until(106, 100), 2);
    assert_eq!(ledgers_until(105, 100), 1);
    // A window past the network maximum is clamped, never rejected.
    assert_eq!(ledgers_until(u64::MAX, 0), MAX_PERSISTENT_TTL);
}

// ── supporting behaviour ─────────────────────────────────────────────────

#[test]
fn queue_call_requires_admin() {
    let (env, client, _admin, target) = setup_with_target();
    let stranger = Address::generate(&env);
    let func = Symbol::new(&env, "set_value");
    let args = args_u32(&env, 7);
    let salt = BytesN::from_array(&env, &[8; 32]);

    let res = client.try_queue_call(
        &stranger,
        &target.address,
        &func,
        &args,
        &salt,
        &min_delay_seconds(),
    );
    assert!(res.is_err(), "only the admin may queue calls");
}

#[test]
fn queue_call_obeys_minimum_delay() {
    let (env, client, admin, target) = setup_with_target();
    let func = Symbol::new(&env, "set_value");
    let args = args_u32(&env, 7);
    let salt = BytesN::from_array(&env, &[9; 32]);

    let res = client.try_queue_call(
        &admin,
        &target.address,
        &func,
        &args,
        &salt,
        &(min_delay_seconds() - 1),
    );
    assert!(res.is_err(), "delays below the minimum must be rejected");
}

#[test]
fn hash_only_operation_still_has_no_call() {
    let (env, client, admin, _target) = setup_with_target();
    let op_hash = BytesN::from_array(&env, &[42; 32]);

    let op_id = client.queue_operation(&admin, &op_hash, &min_delay_seconds());
    assert!(client.get_call(&op_id).is_none());

    let op = client.get_operation(&op_id).unwrap();
    env.ledger().with_mut(|li| li.timestamp = op.eta);
    client.execute_operation(&op_id);

    assert_eq!(
        client.get_operation(&op_id).unwrap().status,
        OperationStatus::Executed
    );
    assert!(client.is_operation_executed(&op_hash));
}

#[test]
fn call_bound_execution_emits_target_and_func() {
    use soroban_sdk::testutils::Events as _;

    let (env, client, admin, target) = setup_with_target();
    let func = Symbol::new(&env, "set_value");
    let args = args_u32(&env, 7);
    let salt = BytesN::from_array(&env, &[6; 32]);

    let op_id = client.queue_call(
        &admin,
        &target.address,
        &func,
        &args,
        &salt,
        &min_delay_seconds(),
    );
    let op = client.get_operation(&op_id).unwrap();

    env.ledger().with_mut(|li| li.timestamp = op.eta);
    let _ = env.events().all();
    client.execute_operation(&op_id);

    let all = env.events().all();
    assert_eq!(all.len(), 2, "call-bound execute emits two events");
    let executed_event = all.iter().next().unwrap();
    assert_eq!(executed_event.1.len(), 2);
    let executed_topics = executed_event.1;
    let event_name: Symbol = Symbol::try_from_val(&env, &executed_topics.get(0).unwrap()).unwrap();
    assert_eq!(event_name, Symbol::new(&env, "operation_executed"));
    let op_id_emitted: u64 = u64::try_from_val(&env, &executed_topics.get(1).unwrap()).unwrap();
    assert_eq!(op_id_emitted, op_id);
    let hash: BytesN<32> = BytesN::try_from_val(&env, &executed_event.2).unwrap();

    let call_event = all.iter().nth(1).unwrap();
    assert_eq!(call_event.1.len(), 2);
    let call_topics = call_event.1;
    let call_event_name: Symbol = Symbol::try_from_val(&env, &call_topics.get(0).unwrap()).unwrap();
    assert_eq!(call_event_name, Symbol::new(&env, "call_executed"));
    let (emitted_target, emitted_func): (Address, Symbol) =
        <(Address, Symbol)>::try_from_val(&env, &call_event.2).unwrap();
    assert_eq!(hash, op.op_hash);
    assert_eq!(emitted_target, target.address);
    assert_eq!(emitted_func, func);
}
