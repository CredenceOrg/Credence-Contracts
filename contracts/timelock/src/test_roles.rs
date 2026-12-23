use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    Address, BytesN, Env,
};

fn setup() -> (Env, TimelockContractClient<'static>, Address) {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let contract_id = env.register(TimelockContract, ());
    let client = TimelockContractClient::new(&env, &contract_id);
    client.initialize(&admin);
    (env, client, admin)
}

// ---------------------------------------------------------------------------
// Bootstrap: admin has all three roles after initialize
// ---------------------------------------------------------------------------

#[test]
fn admin_has_all_roles_after_initialize() {
    let (_, client, admin) = setup();
    assert!(client.has_role(&TimelockRole::Proposer, &admin));
    assert!(client.has_role(&TimelockRole::Executor, &admin));
    assert!(client.has_role(&TimelockRole::Canceller, &admin));
}

// ---------------------------------------------------------------------------
// Proposer role gate
// ---------------------------------------------------------------------------

#[test]
fn non_proposer_cannot_queue() {
    let (env, client, _admin) = setup();
    let non_proposer = Address::generate(&env);
    let op_hash = BytesN::from_array(&env, &[1; 32]);

    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.queue_operation(&non_proposer, &op_hash, &min_delay_seconds());
    }));
    assert!(res.is_err(), "non-proposer must be rejected");
}

#[test]
fn proposer_role_allows_queue() {
    let (env, client, admin) = setup();
    let proposer = Address::generate(&env);
    client.grant_role(&admin, &TimelockRole::Proposer, &proposer);
    let op_hash = BytesN::from_array(&env, &[2; 32]);

    let op_id = client.queue_operation(&proposer, &op_hash, &min_delay_seconds());
    let op = client.get_operation(&op_id).unwrap();
    assert_eq!(op.status, OperationStatus::Pending);
}

// ---------------------------------------------------------------------------
// Canceller role gate
// ---------------------------------------------------------------------------

#[test]
fn non_canceller_cannot_cancel() {
    let (env, client, admin) = setup();
    let op_hash = BytesN::from_array(&env, &[3; 32]);
    let op_id = client.queue_operation(&admin, &op_hash, &min_delay_seconds());

    let non_canceller = Address::generate(&env);
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.cancel_operation(&non_canceller, &op_id);
    }));
    assert!(res.is_err(), "non-canceller must be rejected");
}

#[test]
fn canceller_without_proposer_role_cannot_queue() {
    let (env, client, admin) = setup();
    let canceller = Address::generate(&env);
    client.grant_role(&admin, &TimelockRole::Canceller, &canceller);

    let op_hash = BytesN::from_array(&env, &[4; 32]);
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.queue_operation(&canceller, &op_hash, &min_delay_seconds());
    }));
    assert!(res.is_err(), "canceller without proposer role must not queue");
}

// ---------------------------------------------------------------------------
// Restricted execution (OpenExecution = false)
// ---------------------------------------------------------------------------

#[test]
fn restricted_execution_requires_executor_role() {
    let (env, client, admin) = setup();
    client.set_open_execution(&admin, &false);

    let op_hash = BytesN::from_array(&env, &[5; 32]);
    let op_id = client.queue_operation(&admin, &op_hash, &min_delay_seconds());
    let op = client.get_operation(&op_id).unwrap();
    env.ledger().with_mut(|li| li.timestamp = op.eta);

    // Permissionless execute_operation must fail when OpenExecution=false
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.execute_operation(&op_id);
    }));
    assert!(res.is_err(), "execute_operation must fail when OpenExecution=false");

    // execute_operation_as with executor role succeeds
    let executor = Address::generate(&env);
    client.grant_role(&admin, &TimelockRole::Executor, &executor);
    client.execute_operation_as(&executor, &op_id);
    assert_eq!(
        client.get_operation(&op_id).unwrap().status,
        OperationStatus::Executed
    );
}

#[test]
fn non_executor_cannot_execute_when_restricted() {
    let (env, client, admin) = setup();
    client.set_open_execution(&admin, &false);

    let op_hash = BytesN::from_array(&env, &[6; 32]);
    let op_id = client.queue_operation(&admin, &op_hash, &min_delay_seconds());
    let op = client.get_operation(&op_id).unwrap();
    env.ledger().with_mut(|li| li.timestamp = op.eta);

    let non_executor = Address::generate(&env);
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.execute_operation_as(&non_executor, &op_id);
    }));
    assert!(res.is_err(), "non-executor must be rejected with restricted execution");
}

// ---------------------------------------------------------------------------
// finalize_roles: direct grant rejected after finalize
// ---------------------------------------------------------------------------

#[test]
fn direct_grant_rejected_after_finalize() {
    let (env, client, admin) = setup();
    client.finalize_roles(&admin);

    let new_addr = Address::generate(&env);
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.grant_role(&admin, &TimelockRole::Proposer, &new_addr);
    }));
    assert!(res.is_err(), "direct grant must fail after finalize_roles");
}

// ---------------------------------------------------------------------------
// Open execution (default): execute_operation remains permissionless
// ---------------------------------------------------------------------------

#[test]
fn permissionless_execution_works_by_default() {
    let (env, client, admin) = setup();
    let op_hash = BytesN::from_array(&env, &[7; 32]);
    let op_id = client.queue_operation(&admin, &op_hash, &min_delay_seconds());
    let op = client.get_operation(&op_id).unwrap();
    env.ledger().with_mut(|li| li.timestamp = op.eta);

    // Any caller can execute when OpenExecution=true (default)
    client.execute_operation(&op_id);
    assert_eq!(
        client.get_operation(&op_id).unwrap().status,
        OperationStatus::Executed
    );
}
