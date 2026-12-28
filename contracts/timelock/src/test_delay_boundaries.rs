use super::*;
use soroban_sdk::testutils::{Address as _, Ledger};

const NOW: u64 = 1_000;

fn setup() -> (Env, TimelockContractClient<'static>, Address) {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|ledger| ledger.timestamp = NOW);
    let admin = Address::generate(&env);
    let contract_id = env.register(TimelockContract, ());
    let client = TimelockContractClient::new(&env, &contract_id);
    client.initialize(&admin);
    (env, client, admin)
}

fn assert_pending(client: &TimelockContractClient<'_>, id: u64, delay: u64) {
    let operation = client.get_operation(&id).unwrap();
    assert_eq!(operation.id, id);
    assert_eq!(operation.status, OperationStatus::Pending);
    assert_eq!(operation.eta, NOW + delay);
    assert_eq!(operation.expires_at, NOW + delay + GRACE_PERIOD);
}

#[test]
fn minimum_delay_is_86400_seconds() {
    assert_eq!(min_delay_seconds(), 86_400);
}

#[test]
fn queue_operation_rejects_minimum_minus_one() {
    let (env, client, admin) = setup();
    let hash = BytesN::from_array(&env, &[1; 32]);
    assert_eq!(
        client.try_queue_operation(&admin, &hash, &(min_delay_seconds() - 1)),
        Err(Ok(soroban_sdk::Error::from_contract_error(
            ContractError::TimelockNotReady as u32
        )))
    );
    assert_eq!(client.get_operation_count(), 0);
}

fn assert_queue_operation_accepts(delay: u64) {
    let (env, client, admin) = setup();
    let hash = BytesN::from_array(&env, &[1; 32]);
    let id = client.queue_operation(&admin, &hash, &delay);
    assert_pending(&client, id, delay);
}

#[test]
fn queue_operation_accepts_exact_minimum() {
    assert_queue_operation_accepts(min_delay_seconds());
}

#[test]
fn queue_operation_accepts_minimum_plus_one() {
    assert_queue_operation_accepts(min_delay_seconds() + 1);
}

#[test]
fn queue_call_rejects_minimum_minus_one() {
    let (env, client, admin) = setup();
    assert_eq!(
        client.try_queue_call(
            &admin,
            &Address::generate(&env),
            &Symbol::new(&env, "update"),
            &Vec::new(&env),
            &BytesN::from_array(&env, &[1; 32]),
            &(min_delay_seconds() - 1),
        ),
        Err(Ok(soroban_sdk::Error::from_contract_error(
            ContractError::TimelockNotReady as u32
        )))
    );
    assert_eq!(client.get_operation_count(), 0);
}

fn assert_queue_call_accepts(delay: u64) {
    let (env, client, admin) = setup();
    let id = client.queue_call(
        &admin,
        &Address::generate(&env),
        &Symbol::new(&env, "update"),
        &Vec::new(&env),
        &BytesN::from_array(&env, &[1; 32]),
        &delay,
    );
    assert_pending(&client, id, delay);
    assert!(client.get_call(&id).is_some());
}

#[test]
fn queue_call_accepts_exact_minimum() {
    assert_queue_call_accepts(min_delay_seconds());
}

#[test]
fn queue_call_accepts_minimum_plus_one() {
    assert_queue_call_accepts(min_delay_seconds() + 1);
}

#[test]
fn is_ready_at_eta_but_not_one_second_before() {
    let eta = NOW + min_delay_seconds();
    assert!(!is_ready(eta, eta - 1));
    assert!(is_ready(eta, eta));
}

#[test]
fn grace_period_accepts_inclusive_bounds() {
    let (env, client, admin) = setup();
    for grace in [MIN_GRACE_PERIOD, MAX_GRACE_PERIOD] {
        client.set_grace_period(&admin, &grace);
        assert_eq!(client.get_grace_period(), grace);
        let hash = BytesN::from_array(&env, &[if grace == MIN_GRACE_PERIOD { 1 } else { 2 }; 32]);
        let id = client.queue_operation(&admin, &hash, &min_delay_seconds());
        let operation = client.get_operation(&id).unwrap();
        assert_eq!(operation.expires_at, operation.eta + grace);
    }
}

#[test]
fn invalid_grace_preserves_configured_value() {
    let (_env, client, admin) = setup();
    client.set_grace_period(&admin, &MIN_GRACE_PERIOD);
    for grace in [0, MIN_GRACE_PERIOD - 1, MAX_GRACE_PERIOD + 1, u64::MAX] {
        assert_eq!(
            client.try_set_grace_period(&admin, &grace),
            Err(Ok(soroban_sdk::Error::from_contract_error(
                ContractError::ParameterOutOfBounds as u32
            )))
        );
        assert_eq!(client.get_grace_period(), MIN_GRACE_PERIOD);
    }
}

#[test]
fn queue_operation_accepts_maximum_delay() {
    assert_queue_operation_accepts(MAX_DELAY);
}

#[test]
fn queue_call_accepts_maximum_delay() {
    assert_queue_call_accepts(MAX_DELAY);
}

#[test]
fn queue_operation_rejects_excessive_delay_without_allocating_id() {
    let (env, client, admin) = setup();
    let hash = BytesN::from_array(&env, &[1; 32]);
    for delay in [MAX_DELAY + 1, u64::MAX] {
        assert_eq!(
            client.try_queue_operation(&admin, &hash, &delay),
            Err(Ok(soroban_sdk::Error::from_contract_error(
                ContractError::ParameterOutOfBounds as u32
            )))
        );
        assert_eq!(client.get_operation_count(), 0);
    }
    let id = client.queue_operation(&admin, &hash, &MAX_DELAY);
    assert_pending(&client, id, MAX_DELAY);
    assert_eq!(client.get_operation_count(), 1);
}

#[test]
fn queue_call_rejects_excessive_delay_without_allocating_id() {
    let (env, client, admin) = setup();
    for delay in [MAX_DELAY + 1, u64::MAX] {
        assert_eq!(
            client.try_queue_call(
                &admin,
                &Address::generate(&env),
                &Symbol::new(&env, "update"),
                &Vec::new(&env),
                &BytesN::from_array(&env, &[1; 32]),
                &delay,
            ),
            Err(Ok(soroban_sdk::Error::from_contract_error(
                ContractError::ParameterOutOfBounds as u32
            )))
        );
        assert_eq!(client.get_operation_count(), 0);
    }
}

#[test]
fn batch_rejects_excessive_delay_atomically() {
    let (env, client, admin) = setup();
    let mut calls = Vec::new(&env);
    for (salt, delay) in [(1, MAX_DELAY), (2, MAX_DELAY + 1)] {
        calls.push_back(CallRequest {
            target: Address::generate(&env),
            func: Symbol::new(&env, "update"),
            args: Vec::new(&env),
            salt: BytesN::from_array(&env, &[salt; 32]),
            delay,
        });
    }
    assert_eq!(
        client.try_queue_calls(&admin, &calls),
        Err(Ok(soroban_sdk::Error::from_contract_error(
            ContractError::ParameterOutOfBounds as u32
        )))
    );
    assert_eq!(client.get_operation_count(), 0);
}
