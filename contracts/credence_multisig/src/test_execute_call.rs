#![cfg(test)]

//! Tests for executable `ActionType::ContractCall` proposals.

use crate::{ActionType, CredenceMultiSig, CredenceMultiSigClient, ProposalCall, ProposalStatus};
use soroban_sdk::{
    contract, contractimpl,
    testutils::{Address as _, Events as _},
    Address, BytesN, Env, IntoVal, String, Symbol, TryFromVal, Val, Vec,
};

#[contract]
pub struct MockTarget;

#[contractimpl]
impl MockTarget {
    pub fn record(e: Env, value: u32, tag: Symbol) {
        e.storage()
            .instance()
            .set(&Symbol::new(&e, "value"), &value);
        e.storage().instance().set(&Symbol::new(&e, "tag"), &tag);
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
            .unwrap_or(0)
    }

    pub fn get_tag(e: Env) -> Symbol {
        e.storage()
            .instance()
            .get(&Symbol::new(&e, "tag"))
            .unwrap_or_else(|| Symbol::new(&e, "none"))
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

fn setup(e: &Env) -> (CredenceMultiSigClient<'_>, Address, Vec<Address>) {
    e.mock_all_auths();
    let contract_id = e.register(CredenceMultiSig, ());
    let client = CredenceMultiSigClient::new(e, &contract_id);
    let admin = Address::generate(e);

    let mut signers = Vec::new(e);
    signers.push_back(Address::generate(e));
    signers.push_back(Address::generate(e));

    client.initialize(&admin, &signers, &2);
    (client, admin, signers)
}

fn record_call(e: &Env, value: u32) -> ProposalCall {
    let tag = Symbol::new(e, "tag");
    ProposalCall {
        func: Symbol::new(e, "record"),
        args: Vec::from_array(e, [value.into_val(e), tag.into_val(e)]),
    }
}

fn submit_call(
    e: &Env,
    client: &CredenceMultiSigClient<'_>,
    proposer: &Address,
    target: &Address,
    call: &ProposalCall,
    salt: BytesN<32>,
) -> u64 {
    client.submit_proposal(
        proposer,
        &ActionType::ContractCall,
        &Some(target.clone()),
        &None,
        &None,
        &Some(call.clone()),
        &String::from_str(e, "Contract call proposal"),
        &0,
        &None,
        &salt,
    )
}

fn sign_all(client: &CredenceMultiSigClient<'_>, signers: &Vec<Address>, id: u64) {
    for signer in signers.iter() {
        client.sign_proposal(&signer, &id);
    }
}

#[test]
fn contract_call_executes_target_with_arguments() {
    let e = Env::default();
    let (client, _admin, signers) = setup(&e);
    let target_id = e.register(MockTarget, ());
    let target = MockTargetClient::new(&e, &target_id);
    let call = record_call(&e, 42);

    let id = submit_call(
        &e,
        &client,
        &signers.get(0).unwrap(),
        &target.address,
        &call,
        BytesN::from_array(&e, &[1; 32]),
    );
    sign_all(&client, &signers, id);

    client.execute_proposal(&id);

    assert_eq!(target.get_value(), 42);
    assert_eq!(target.get_tag(), Symbol::new(&e, "tag"));
    assert_eq!(target.call_count(), 1);

    let proposal = client.get_proposal(&id);
    assert_eq!(proposal.status, ProposalStatus::Executed);
    assert_eq!(client.get_proposal_call(&id), Some(call));
    assert!(client.is_operation_executed(&proposal.op_hash));
}

#[test]
fn contract_call_execution_emits_call_event() {
    let e = Env::default();
    let (client, _admin, signers) = setup(&e);
    let target_id = e.register(MockTarget, ());
    let target = MockTargetClient::new(&e, &target_id);
    let call = record_call(&e, 7);

    let id = submit_call(
        &e,
        &client,
        &signers.get(0).unwrap(),
        &target.address,
        &call,
        BytesN::from_array(&e, &[2; 32]),
    );
    sign_all(&client, &signers, id);

    let _ = e.events().all();
    client.execute_proposal(&id);

    let all = e.events().all();
    let last = all.get(all.len() - 1).unwrap();
    let topics = last.1;
    let name: Symbol = Symbol::try_from_val(&e, &topics.get(0).unwrap()).unwrap();
    let emitted_id: u64 = u64::try_from_val(&e, &topics.get(1).unwrap()).unwrap();
    let (emitted_target, emitted_func): (Address, Symbol) =
        <(Address, Symbol)>::try_from_val(&e, &last.2).unwrap();

    assert_eq!(name, Symbol::new(&e, "proposal_call_executed"));
    assert_eq!(emitted_id, id);
    assert_eq!(emitted_target, target.address);
    assert_eq!(emitted_func, call.func);
}

#[test]
fn failed_target_call_keeps_proposal_pending_and_unexecuted() {
    let e = Env::default();
    let (client, _admin, signers) = setup(&e);
    let target_id = e.register(MockTarget, ());
    let target = MockTargetClient::new(&e, &target_id);
    let call = ProposalCall {
        func: Symbol::new(&e, "panic_call"),
        args: Vec::new(&e),
    };

    let id = submit_call(
        &e,
        &client,
        &signers.get(0).unwrap(),
        &target.address,
        &call,
        BytesN::from_array(&e, &[3; 32]),
    );
    sign_all(&client, &signers, id);
    let op_hash = client.get_proposal(&id).op_hash;

    let res = client.try_execute_proposal(&id);
    assert!(res.is_err(), "a panicking target must revert execution");

    let proposal = client.get_proposal(&id);
    assert_eq!(proposal.status, ProposalStatus::Pending);
    assert!(!client.is_operation_executed(&op_hash));
}

#[test]
fn executed_call_cannot_be_replayed() {
    let e = Env::default();
    let (client, _admin, signers) = setup(&e);
    let target_id = e.register(MockTarget, ());
    let target = MockTargetClient::new(&e, &target_id);
    let call = record_call(&e, 9);
    let salt = BytesN::from_array(&e, &[4; 32]);

    let first = submit_call(
        &e,
        &client,
        &signers.get(0).unwrap(),
        &target.address,
        &call,
        salt.clone(),
    );
    let second = submit_call(
        &e,
        &client,
        &signers.get(1).unwrap(),
        &target.address,
        &call,
        salt,
    );
    sign_all(&client, &signers, first);
    sign_all(&client, &signers, second);

    client.execute_proposal(&first);
    assert_eq!(target.call_count(), 1);

    let replay = client.try_execute_proposal(&second);
    assert!(replay.is_err(), "same op hash must not execute twice");
    assert_eq!(target.call_count(), 1);
    assert_eq!(client.get_proposal(&second).status, ProposalStatus::Pending);
}

#[test]
fn execute_call_rejected_below_threshold() {
    let e = Env::default();
    let (client, _admin, signers) = setup(&e);
    let target_id = e.register(MockTarget, ());
    let target = MockTargetClient::new(&e, &target_id);
    let call = record_call(&e, 5);

    let id = submit_call(
        &e,
        &client,
        &signers.get(0).unwrap(),
        &target.address,
        &call,
        BytesN::from_array(&e, &[5; 32]),
    );
    client.sign_proposal(&signers.get(0).unwrap(), &id);

    let res = client.try_execute_proposal(&id);
    assert!(res.is_err(), "threshold must be met before the call runs");
    assert_eq!(target.call_count(), 0);
    assert_eq!(client.get_proposal(&id).status, ProposalStatus::Pending);
}

#[test]
fn changed_call_argument_changes_op_hash() {
    let e = Env::default();
    let (client, _admin, signers) = setup(&e);
    let target_id = e.register(MockTarget, ());
    let target = MockTargetClient::new(&e, &target_id);
    let salt = BytesN::from_array(&e, &[6; 32]);

    let id_a = submit_call(
        &e,
        &client,
        &signers.get(0).unwrap(),
        &target.address,
        &record_call(&e, 1),
        salt.clone(),
    );
    let id_b = submit_call(
        &e,
        &client,
        &signers.get(1).unwrap(),
        &target.address,
        &record_call(&e, 2),
        salt,
    );

    let proposal_a = client.get_proposal(&id_a);
    let proposal_b = client.get_proposal(&id_b);
    assert_ne!(proposal_a.op_hash, proposal_b.op_hash);
}

#[test]
fn non_contract_call_remains_mark_only() {
    let e = Env::default();
    let (client, _admin, signers) = setup(&e);
    let target_id = e.register(MockTarget, ());
    let target = MockTargetClient::new(&e, &target_id);

    let id = client.submit_proposal(
        &signers.get(0).unwrap(),
        &ActionType::ConfigChange,
        &Some(target.address.clone()),
        &None,
        &None,
        &None,
        &String::from_str(&e, "Config change"),
        &0,
        &None,
        &BytesN::from_array(&e, &[7; 32]),
    );
    sign_all(&client, &signers, id);

    client.execute_proposal(&id);

    assert_eq!(client.get_proposal(&id).status, ProposalStatus::Executed);
    assert_eq!(target.call_count(), 0);
}

#[test]
fn contract_call_requires_target_and_call() {
    let e = Env::default();
    let (client, _admin, signers) = setup(&e);
    let target_id = e.register(MockTarget, ());
    let proposer = signers.get(0).unwrap();

    let no_target = client.try_submit_proposal(
        &proposer,
        &ActionType::ContractCall,
        &None,
        &None,
        &None,
        &Some(record_call(&e, 1)),
        &String::from_str(&e, "Missing target"),
        &0,
        &None,
        &BytesN::from_array(&e, &[8; 32]),
    );
    assert!(no_target.is_err());

    let no_call = client.try_submit_proposal(
        &proposer,
        &ActionType::ContractCall,
        &Some(target_id),
        &None,
        &None,
        &None,
        &String::from_str(&e, "Missing call"),
        &0,
        &None,
        &BytesN::from_array(&e, &[9; 32]),
    );
    assert!(no_call.is_err());
}

#[test]
fn non_contract_call_rejects_call_payload() {
    let e = Env::default();
    let (client, _admin, signers) = setup(&e);

    let res = client.try_submit_proposal(
        &signers.get(0).unwrap(),
        &ActionType::ConfigChange,
        &None,
        &None,
        &None,
        &Some(record_call(&e, 1)),
        &String::from_str(&e, "Unexpected call"),
        &0,
        &None,
        &BytesN::from_array(&e, &[10; 32]),
    );
    assert!(res.is_err());
}

#[test]
fn contract_call_rejects_self_target() {
    let e = Env::default();
    let (client, _admin, signers) = setup(&e);

    let res = client.try_submit_proposal(
        &signers.get(0).unwrap(),
        &ActionType::ContractCall,
        &Some(client.address.clone()),
        &None,
        &None,
        &Some(ProposalCall {
            func: Symbol::new(&e, "pause"),
            args: Vec::new(&e),
        }),
        &String::from_str(&e, "Self call"),
        &0,
        &None,
        &BytesN::from_array(&e, &[11; 32]),
    );
    assert!(res.is_err(), "self-targeted calls are rejected");
}
