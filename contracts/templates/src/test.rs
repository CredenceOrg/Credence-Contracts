use super::*;
use soroban_sdk::testutils::storage::{Instance as _, Persistent as _};
use soroban_sdk::testutils::{Address as _, Events as _, Ledger};
use soroban_sdk::{Env, TryFromVal};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn setup(e: &Env) -> (Address, Address, TemplateContractClient<'_>) {
    let admin = Address::generate(e);
    let contract_id = e.register(TemplateContract, ());
    let client = TemplateContractClient::new(e, &contract_id);
    client.initialize(&admin);
    (admin, contract_id, client)
}

fn advance_time(e: &Env, secs: u64) {
    e.ledger().set(soroban_sdk::testutils::LedgerInfo {
        timestamp: e.ledger().timestamp() + secs,
        protocol_version: 22,
        sequence_number: e.ledger().sequence() + 1,
        network_id: [0; 32],
        base_reserve: 10,
        min_temp_entry_ttl: 16,
        min_persistent_entry_ttl: 16,
        max_entry_ttl: 1000,
    });
}

fn record_is_stored(e: &Env, contract_id: &Address, owner: &Address) -> bool {
    e.as_contract(contract_id, || {
        e.storage()
            .persistent()
            .has(&DataKey::Record(owner.clone()))
    })
}

#[test]
fn template_error_discriminants_are_stable() {
    assert_eq!(TemplateError::RecordNotFound as u32, 1);
    assert_eq!(TemplateError::RecordExpired as u32, 2);
    assert_eq!(TemplateError::RecordNotExpired as u32, 3);
}

// ---------------------------------------------------------------------------
// initialize
// ---------------------------------------------------------------------------

#[test]
fn test_initialize_sets_admin() {
    let e = Env::default();
    e.mock_all_auths();
    let (admin, _, client) = setup(&e);
    assert_eq!(client.get_admin(), admin);
}

#[test]
fn test_initialize_requires_proposed_admin_auth() {
    let e = Env::default();
    e.mock_all_auths();
    let admin = Address::generate(&e);
    let contract_id = e.register(TemplateContract, ());
    let client = TemplateContractClient::new(&e, &contract_id);

    client.initialize(&admin);

    assert!(e.auths().iter().any(|(address, _)| address == &admin));
}

#[test]
#[should_panic(expected = "Error(Contract, #5)")]
fn test_initialize_twice_panics() {
    let e = Env::default();
    e.mock_all_auths();
    let (admin, _, client) = setup(&e);
    client.initialize(&admin); // second call must panic
}

// ---------------------------------------------------------------------------
// set_record
// ---------------------------------------------------------------------------

#[test]
fn test_set_record_stores_value_and_timestamp() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    advance_time(&e, 100);

    client.set_record(&owner, &42, &0);

    let rec = client.get_record(&owner);
    assert_eq!(rec.value, 42);
    assert_eq!(rec.updated_at, e.ledger().timestamp());
}

#[test]
fn test_set_record_overwrites_previous() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    client.set_record(&owner, &10, &0);
    advance_time(&e, 50);
    client.set_record(&owner, &99, &0);

    assert_eq!(client.get_record(&owner).value, 99);
}

#[test]
fn test_set_record_requires_admin_auth() {
    let e = Env::default();
    // Do NOT mock_all_auths — let the SDK enforce auth.
    let admin = Address::generate(&e);
    let contract_id = e.register(TemplateContract, ());
    let client = TemplateContractClient::new(&e, &contract_id);

    // initialize needs auth for the event publish path; mock just for setup.
    e.mock_all_auths();
    client.initialize(&admin);

    // Now clear mocks and verify that set_record checks admin auth.
    // The easiest way in the Soroban test harness is to confirm the auth
    // requirement is present by inspecting auths after a mocked call.
    let owner = Address::generate(&e);
    client.set_record(&owner, &1, &0);

    let auths = e.auths();
    // At least one auth entry must be for the admin address.
    assert!(auths.iter().any(|(addr, _)| addr == &admin));
}

// ---------------------------------------------------------------------------
// has_record / get_record
// ---------------------------------------------------------------------------

#[test]
fn test_has_record_false_before_set() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    assert!(!client.has_record(&owner));
}

#[test]
fn test_has_record_true_after_set() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    client.set_record(&owner, &7, &0);
    assert!(client.has_record(&owner));
}

#[test]
fn test_get_record_returns_typed_error_when_missing() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    let err = client.try_get_record(&owner).unwrap_err().unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(TemplateError::RecordNotFound as u32)
    );
}

// ---------------------------------------------------------------------------
// remove_record
// ---------------------------------------------------------------------------

#[test]
fn test_remove_record_clears_entry() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    client.set_record(&owner, &5, &0);
    assert!(client.has_record(&owner));

    client.remove_record(&owner);
    assert!(!client.has_record(&owner));
}

#[test]
fn test_remove_nonexistent_record_is_noop() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    // Should not panic — removing a key that doesn't exist is a no-op.
    client.remove_record(&owner);
    assert!(!client.has_record(&owner));
}

// ---------------------------------------------------------------------------
// get_admin
// ---------------------------------------------------------------------------

#[test]
fn test_get_admin_returns_typed_error_before_init() {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = e.register(TemplateContract, ());
    let client = TemplateContractClient::new(&e, &contract_id);
    let err = client.try_get_admin().unwrap_err().unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(TemplateError::NotInitialized as u32)
    );
}

// ---------------------------------------------------------------------------
// Timestamp advancement
// ---------------------------------------------------------------------------

#[test]
fn test_updated_at_reflects_ledger_time() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);

    advance_time(&e, 1_000);
    client.set_record(&owner, &1, &0);
    let t1 = client.get_record(&owner).updated_at;

    advance_time(&e, 500);
    client.set_record(&owner, &2, &0);
    let t2 = client.get_record(&owner).updated_at;

    assert!(t2 > t1);
}

// ---------------------------------------------------------------------------
// Negative values
// ---------------------------------------------------------------------------

#[test]
fn test_set_record_accepts_negative_value() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    client.set_record(&owner, &-100, &0);
    assert_eq!(client.get_record(&owner).value, -100);
}

// ---------------------------------------------------------------------------
// Multiple independent owners
// ---------------------------------------------------------------------------

#[test]
fn test_multiple_owners_are_independent() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let a = Address::generate(&e);
    let b = Address::generate(&e);

    client.set_record(&a, &10, &0);
    client.set_record(&b, &20, &0);

    assert_eq!(client.get_record(&a).value, 10);
    assert_eq!(client.get_record(&b).value, 20);

    client.remove_record(&a);
    assert!(!client.has_record(&a));
    assert!(client.has_record(&b));
}

// ---------------------------------------------------------------------------
// Expiry
// ---------------------------------------------------------------------------

#[test]
fn test_expiry_pattern() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, contract_id, client) = setup(&e);

    let owner = Address::generate(&e);
    let now = e.ledger().timestamp();

    // Set a record that expires in 100 seconds
    client.set_record(&owner, &100, &(now + 100));

    assert!(client.has_record(&owner));
    assert!(!client.is_expired(&owner));

    // Advance exactly to expiry
    advance_time(&e, 100);

    assert!(client.is_expired(&owner));
    assert!(!client.has_record(&owner)); // read-only; expired records are not active
    assert!(record_is_stored(&e, &contract_id, &owner));

    client.purge_expired(&owner);

    // Now it's truly gone
    assert!(!client.is_expired(&owner));
    assert!(!record_is_stored(&e, &contract_id, &owner));
}

#[test]
fn test_get_expired_record_returns_typed_error_without_purging() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, contract_id, client) = setup(&e);

    let owner = Address::generate(&e);
    let now = e.ledger().timestamp();
    client.set_record(&owner, &100, &(now + 10));

    advance_time(&e, 10);
    let err = client.try_get_record(&owner).unwrap_err().unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(TemplateError::RecordExpired as u32)
    );
    assert!(record_is_stored(&e, &contract_id, &owner));
}

// ===========================================================================
// Boundary + recovery coverage (issue #1389)
// ===========================================================================

// ---------------------------------------------------------------------------
// Value boundaries (i128)
// ---------------------------------------------------------------------------

#[test]
fn test_set_record_accepts_zero_value() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    client.set_record(&owner, &0, &0);
    assert_eq!(client.get_record(&owner).value, 0);
    assert!(client.has_record(&owner));
}

#[test]
fn test_set_record_accepts_i128_max() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    client.set_record(&owner, &i128::MAX, &0);
    assert_eq!(client.get_record(&owner).value, i128::MAX);
}

#[test]
fn test_set_record_accepts_i128_min() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    client.set_record(&owner, &i128::MIN, &0);
    assert_eq!(client.get_record(&owner).value, i128::MIN);
}

// ---------------------------------------------------------------------------
// expires_at boundaries
// ---------------------------------------------------------------------------

#[test]
fn test_expires_at_zero_never_expires() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    client.set_record(&owner, &1, &0); // 0 = never expires

    advance_time(&e, 1_000_000);
    assert!(!client.is_expired(&owner));
    assert!(client.has_record(&owner));
    assert_eq!(client.get_record(&owner).value, 1);
}

#[test]
fn test_record_not_expired_one_second_before_deadline() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    let now = e.ledger().timestamp();
    client.set_record(&owner, &7, &(now + 10));

    advance_time(&e, 9);
    assert!(!client.is_expired(&owner));
    assert!(client.has_record(&owner));
    assert_eq!(client.get_record(&owner).value, 7);
}

#[test]
fn set_record_rejects_past_expiry() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    advance_time(&e, 1_000);
    let err = client
        .try_set_record(&owner, &3, &999)
        .unwrap_err()
        .unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(TemplateError::ExpiryInPast as u32)
    );

    client.set_record(&owner, &3, &0);
    assert!(client.has_record(&owner));
}

#[test]
fn expired_get_record_has_no_side_effects() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, contract_id, client) = setup(&e);
    let owner = Address::generate(&e);

    client.set_record(&owner, &5, &100);
    advance_time(&e, 100);

    let err = client.try_get_record(&owner).unwrap_err().unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(TemplateError::RecordExpired as u32)
    );
    assert!(record_is_stored(&e, &contract_id, &owner));
}

#[test]
fn purge_expired_removes_record_and_emits_event() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, contract_id, client) = setup(&e);
    let owner = Address::generate(&e);

    client.set_record(&owner, &5, &100);
    advance_time(&e, 100);
    let _ = e.events().all();

    client.purge_expired(&owner);

    let events = e.events().all();
    assert!(
        events.iter().any(|event| {
            !event.1.is_empty()
                && Symbol::try_from_val(&e, &event.1.get(0).unwrap())
                    .is_ok_and(|name| name == Symbol::new(&e, "record_purged"))
        }),
        "record_purged event missing from {events:?}"
    );
    assert!(!client.has_record(&owner));
    assert!(!record_is_stored(&e, &contract_id, &owner));
}

#[test]
fn purge_unexpired_rejected() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, contract_id, client) = setup(&e);
    let owner = Address::generate(&e);

    client.set_record(&owner, &5, &100);
    advance_time(&e, 99);

    let err = client.try_purge_expired(&owner).unwrap_err().unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(TemplateError::RecordNotExpired as u32)
    );
    assert!(record_is_stored(&e, &contract_id, &owner));
}

#[test]
fn uninitialized_calls_return_typed_error() {
    let e = Env::default();
    let contract_id = e.register(TemplateContract, ());
    let client = TemplateContractClient::new(&e, &contract_id);

    let err = client.try_get_admin().unwrap_err().unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(TemplateError::NotInitialized as u32)
    );
}

// ---------------------------------------------------------------------------
// Uninitialized / permission failure paths
// ---------------------------------------------------------------------------

#[test]
fn test_set_record_returns_typed_error_before_init() {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = e.register(TemplateContract, ());
    let client = TemplateContractClient::new(&e, &contract_id);
    let owner = Address::generate(&e);
    let err = client.try_set_record(&owner, &1, &0).unwrap_err().unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(TemplateError::NotInitialized as u32)
    );
}

#[test]
fn test_remove_record_returns_typed_error_before_init() {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = e.register(TemplateContract, ());
    let client = TemplateContractClient::new(&e, &contract_id);
    let owner = Address::generate(&e);
    let err = client.try_remove_record(&owner).unwrap_err().unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(TemplateError::NotInitialized as u32)
    );
}

#[test]
fn test_remove_record_requires_admin_auth() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let contract_id = e.register(TemplateContract, ());
    let client = TemplateContractClient::new(&e, &contract_id);

    e.mock_all_auths();
    client.initialize(&admin);

    let owner = Address::generate(&e);
    client.set_record(&owner, &1, &0);
    client.remove_record(&owner);

    let auths = e.auths();
    assert!(auths.iter().any(|(addr, _)| addr == &admin));
}

// ---------------------------------------------------------------------------
// Admin transfer (success + auth invariant)
// ---------------------------------------------------------------------------

#[test]
fn test_transfer_admin_updates_admin() {
    let e = Env::default();
    e.mock_all_auths();
    let (admin, _, client) = setup(&e);

    let new_admin = Address::generate(&e);
    client.transfer_admin(&new_admin);

    assert_eq!(client.get_admin(), new_admin);
    assert_ne!(client.get_admin(), admin);
}

#[test]
fn test_transfer_admin_requires_current_admin_auth() {
    let e = Env::default();
    let admin = Address::generate(&e);
    let contract_id = e.register(TemplateContract, ());
    let client = TemplateContractClient::new(&e, &contract_id);

    e.mock_all_auths();
    client.initialize(&admin);

    let new_admin = Address::generate(&e);
    client.transfer_admin(&new_admin);

    let auths = e.auths();
    assert!(auths.iter().any(|(addr, _)| addr == &admin));
}

#[test]
fn test_new_admin_can_mutate_after_transfer() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let new_admin = Address::generate(&e);
    client.transfer_admin(&new_admin);

    let owner = Address::generate(&e);
    client.set_record(&owner, &55, &0);
    assert_eq!(client.get_record(&owner).value, 55);
}

// ---------------------------------------------------------------------------
// Duplicate / idempotent ops
// ---------------------------------------------------------------------------

#[test]
fn test_duplicate_set_record_same_value_is_idempotent() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    client.set_record(&owner, &42, &0);
    client.set_record(&owner, &42, &0);

    assert_eq!(client.get_record(&owner).value, 42);
    assert!(client.has_record(&owner));
}

#[test]
fn test_double_remove_is_safe() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    client.set_record(&owner, &1, &0);
    client.remove_record(&owner);
    client.remove_record(&owner); // second remove must not panic

    assert!(!client.has_record(&owner));
}

// ---------------------------------------------------------------------------
// Recovery after expiry purge (no silent data loss for other owners)
// ---------------------------------------------------------------------------

#[test]
fn test_recovery_set_record_after_expiry_purge() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    let now = e.ledger().timestamp();
    client.set_record(&owner, &10, &(now + 5));

    advance_time(&e, 5);
    // Reads only report that the record is inactive; setting a fresh record
    // overwrites the expired value.
    assert!(!client.has_record(&owner));

    // Recover: write a fresh non-expiring record
    client.set_record(&owner, &99, &0);
    assert!(client.has_record(&owner));
    assert_eq!(client.get_record(&owner).value, 99);
    assert!(!client.is_expired(&owner));
}

#[test]
fn test_get_expired_purges_then_recovery_succeeds() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, contract_id, client) = setup(&e);

    let owner = Address::generate(&e);
    let now = e.ledger().timestamp();
    client.set_record(&owner, &10, &(now + 3));

    advance_time(&e, 3);

    // A failed read leaves expired storage untouched; cleanup is explicit.
    assert!(!client.has_record(&owner));
    assert!(record_is_stored(&e, &contract_id, &owner));
    client.purge_expired(&owner);
    client.set_record(&owner, &20, &0);
    assert_eq!(client.get_record(&owner).value, 20);
}

#[test]
fn test_expiry_of_one_owner_does_not_affect_another() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let a = Address::generate(&e);
    let b = Address::generate(&e);
    let now = e.ledger().timestamp();

    client.set_record(&a, &1, &(now + 10)); // will expire
    client.set_record(&b, &2, &0); // never expires

    advance_time(&e, 10);

    assert!(!client.has_record(&a));
    assert!(client.has_record(&b));
    assert_eq!(client.get_record(&b).value, 2);
}

// ---------------------------------------------------------------------------
// Stale / sequential "concurrent" style ops (same owner)
// ---------------------------------------------------------------------------

#[test]
fn test_sequential_overwrites_keep_last_write_wins() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);

    client.set_record(&owner, &1, &0);
    client.set_record(&owner, &2, &0);
    client.set_record(&owner, &3, &0);

    assert_eq!(client.get_record(&owner).value, 3);
}

#[test]
fn test_remove_then_set_recovers_clean_state() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    client.set_record(&owner, &11, &0);
    client.remove_record(&owner);
    assert!(!client.has_record(&owner));

    client.set_record(&owner, &22, &0);
    assert_eq!(client.get_record(&owner).value, 22);
}

// ---------------------------------------------------------------------------
// Read helpers on missing / stale keys
// ---------------------------------------------------------------------------

#[test]
fn test_is_expired_false_when_no_record() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    assert!(!client.is_expired(&owner));
}

#[test]
fn test_is_expired_false_for_never_expiring_record() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    client.set_record(&owner, &1, &0);
    assert!(!client.is_expired(&owner));
}

#[test]
fn test_has_record_after_explicit_remove() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, client) = setup(&e);

    let owner = Address::generate(&e);
    client.set_record(&owner, &1, &0);
    client.remove_record(&owner);
    assert!(!client.has_record(&owner));
    assert!(!client.is_expired(&owner));
}

// ---------------------------------------------------------------------------
// Storage location and TTL extension
// ---------------------------------------------------------------------------

fn advance_ledger_sequence(e: &Env, ledgers: u32) {
    e.ledger().with_mut(|li| {
        li.sequence_number += ledgers;
        li.max_entry_ttl = PERSISTENT_TTL_EXTEND_TO.max(INSTANCE_TTL_EXTEND_TO) + 1_000;
    });
}

#[test]
fn test_record_stored_in_persistent_not_instance() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, contract_id, client) = setup(&e);

    let owner = Address::generate(&e);
    client.set_record(&owner, &42, &0);

    let record_key = DataKey::Record(owner.clone());
    e.as_contract(&contract_id, || {
        assert!(e.storage().instance().has(&DataKey::Admin));
        assert!(!e.storage().persistent().has(&DataKey::Admin));
        assert!(e.storage().persistent().has(&record_key));
        assert!(!e.storage().instance().has(&record_key));
    });

    client.remove_record(&owner);
    e.as_contract(&contract_id, || {
        assert!(!e.storage().persistent().has(&record_key));
        assert!(!e.storage().instance().has(&record_key));
    });
}

#[test]
fn test_persistent_ttl_extended_on_write_and_live_reads() {
    let e = Env::default();
    e.mock_all_auths();
    e.ledger().with_mut(|li| {
        li.max_entry_ttl = PERSISTENT_TTL_EXTEND_TO + 1_000;
    });
    let (_, contract_id, client) = setup(&e);

    let owner = Address::generate(&e);
    let key = DataKey::Record(owner.clone());

    // Write extends persistent TTL to PERSISTENT_TTL_EXTEND_TO.
    client.set_record(&owner, &7, &0);
    let ttl_after_write = e.as_contract(&contract_id, || e.storage().persistent().get_ttl(&key));
    assert_eq!(ttl_after_write, PERSISTENT_TTL_EXTEND_TO);

    // Advance sequence so remaining TTL falls below threshold, then read via get_record.
    advance_ledger_sequence(&e, PERSISTENT_TTL_EXTEND_TO - PERSISTENT_TTL_THRESHOLD + 10);
    let ttl_before_get = e.as_contract(&contract_id, || e.storage().persistent().get_ttl(&key));
    assert!(ttl_before_get < PERSISTENT_TTL_THRESHOLD);

    assert_eq!(client.get_record(&owner).value, 7);
    let ttl_after_get = e.as_contract(&contract_id, || e.storage().persistent().get_ttl(&key));
    assert_eq!(ttl_after_get, PERSISTENT_TTL_EXTEND_TO);

    // Advance below threshold again, then read via has_record.
    advance_ledger_sequence(&e, PERSISTENT_TTL_EXTEND_TO - PERSISTENT_TTL_THRESHOLD + 10);
    assert!(client.has_record(&owner));
    let ttl_after_has = e.as_contract(&contract_id, || e.storage().persistent().get_ttl(&key));
    assert_eq!(ttl_after_has, PERSISTENT_TTL_EXTEND_TO);

    // Advance below threshold again, then read via is_expired on a live record.
    advance_ledger_sequence(&e, PERSISTENT_TTL_EXTEND_TO - PERSISTENT_TTL_THRESHOLD + 10);
    assert!(!client.is_expired(&owner));
    let ttl_after_is_expired =
        e.as_contract(&contract_id, || e.storage().persistent().get_ttl(&key));
    assert_eq!(ttl_after_is_expired, PERSISTENT_TTL_EXTEND_TO);
}

#[test]
fn test_expired_record_reads_do_not_extend_persistent_ttl() {
    let e = Env::default();
    e.mock_all_auths();
    e.ledger().with_mut(|li| {
        li.max_entry_ttl = PERSISTENT_TTL_EXTEND_TO + 1_000;
    });
    let (_, contract_id, client) = setup(&e);

    let owner = Address::generate(&e);
    let key = DataKey::Record(owner.clone());
    let now = e.ledger().timestamp();
    client.set_record(&owner, &10, &(now + 100));

    // Expire the record and drop its remaining TTL below the threshold.
    e.ledger().with_mut(|li| {
        li.timestamp += 100;
        li.sequence_number += PERSISTENT_TTL_EXTEND_TO - PERSISTENT_TTL_THRESHOLD + 10;
    });
    let ttl_before = e.as_contract(&contract_id, || e.storage().persistent().get_ttl(&key));
    assert!(ttl_before < PERSISTENT_TTL_THRESHOLD);

    assert!(!client.has_record(&owner));
    assert!(client.is_expired(&owner));

    let ttl_after = e.as_contract(&contract_id, || e.storage().persistent().get_ttl(&key));
    assert_eq!(ttl_after, ttl_before);
}

#[test]
fn test_instance_ttl_extended_on_every_entrypoint() {
    let e = Env::default();
    e.mock_all_auths();
    e.ledger().with_mut(|li| {
        li.max_entry_ttl = INSTANCE_TTL_EXTEND_TO + 1_000;
    });

    let (_, contract_id, client) = setup(&e);
    let instance_ttl =
        |env: &Env| env.as_contract(&contract_id, || env.storage().instance().get_ttl());

    // initialize
    assert_eq!(instance_ttl(&e), INSTANCE_TTL_EXTEND_TO);

    let owner = Address::generate(&e);
    let expiring_owner = Address::generate(&e);
    let drop_step = INSTANCE_TTL_EXTEND_TO - INSTANCE_TTL_THRESHOLD + 10;

    // set_record
    advance_ledger_sequence(&e, drop_step);
    assert!(instance_ttl(&e) < INSTANCE_TTL_THRESHOLD);
    client.set_record(&owner, &1, &0);
    assert_eq!(instance_ttl(&e), INSTANCE_TTL_EXTEND_TO);

    // get_record
    advance_ledger_sequence(&e, drop_step);
    assert!(instance_ttl(&e) < INSTANCE_TTL_THRESHOLD);
    let _ = client.get_record(&owner);
    assert_eq!(instance_ttl(&e), INSTANCE_TTL_EXTEND_TO);

    // has_record
    advance_ledger_sequence(&e, drop_step);
    assert!(instance_ttl(&e) < INSTANCE_TTL_THRESHOLD);
    assert!(client.has_record(&owner));
    assert_eq!(instance_ttl(&e), INSTANCE_TTL_EXTEND_TO);

    // is_expired
    advance_ledger_sequence(&e, drop_step);
    assert!(instance_ttl(&e) < INSTANCE_TTL_THRESHOLD);
    assert!(!client.is_expired(&owner));
    assert_eq!(instance_ttl(&e), INSTANCE_TTL_EXTEND_TO);

    // remove_record (run while owner's persistent record is still live)
    advance_ledger_sequence(&e, drop_step);
    assert!(instance_ttl(&e) < INSTANCE_TTL_THRESHOLD);
    client.remove_record(&owner);
    assert_eq!(instance_ttl(&e), INSTANCE_TTL_EXTEND_TO);

    // get_admin
    advance_ledger_sequence(&e, drop_step);
    assert!(instance_ttl(&e) < INSTANCE_TTL_THRESHOLD);
    let _ = client.get_admin();
    assert_eq!(instance_ttl(&e), INSTANCE_TTL_EXTEND_TO);

    // purge_expired
    let now = e.ledger().timestamp();
    client.set_record(&expiring_owner, &2, &(now + 50));
    e.ledger().with_mut(|li| {
        li.timestamp += 50;
        li.sequence_number += drop_step;
    });
    assert!(instance_ttl(&e) < INSTANCE_TTL_THRESHOLD);
    client.purge_expired(&expiring_owner);
    assert_eq!(instance_ttl(&e), INSTANCE_TTL_EXTEND_TO);

    // transfer_admin
    let next_admin = Address::generate(&e);
    advance_ledger_sequence(&e, drop_step);
    assert!(instance_ttl(&e) < INSTANCE_TTL_THRESHOLD);
    client.transfer_admin(&next_admin);
    assert_eq!(instance_ttl(&e), INSTANCE_TTL_EXTEND_TO);

    // set_admin
    let final_admin = Address::generate(&e);
    advance_ledger_sequence(&e, drop_step);
    assert!(instance_ttl(&e) < INSTANCE_TTL_THRESHOLD);
    client.set_admin(&final_admin);
    assert_eq!(instance_ttl(&e), INSTANCE_TTL_EXTEND_TO);
}

// Keep this file's test list self-contained.
