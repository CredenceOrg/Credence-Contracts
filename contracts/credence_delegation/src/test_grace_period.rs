//! Boundary tests for the configurable post-expiry revocation grace window.

use super::*;
use soroban_sdk::testutils::{Address as _, Events as _, Ledger as _};
use soroban_sdk::Env;

const ERR_NOT_ADMIN: u32 = 100;
const ERR_REVOCATION_GRACE_EXPIRED: u32 = 508;

fn setup() -> (Env, CredenceDelegationClient<'static>, Address) {
    let e = Env::default();
    e.mock_all_auths();
    let contract_id = e.register(CredenceDelegation, ());
    let client = CredenceDelegationClient::new(&e, &contract_id);
    let admin = Address::generate(&e);
    client.initialize(&admin);
    (e, client, admin)
}

#[test]
fn grace_zero_preserves_hard_cliff_status_and_unlimited_late_revoke() {
    let (e, client, admin) = setup();
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);
    let expires_at = 100_u64;

    // Verify the default grace period is non-zero (standard grace window).
    assert_eq!(
        client.get_revocation_grace_period(),
        DEFAULT_REVOCATION_GRACE_PERIOD
    );

    // Explicitly set grace to 0 to test the legacy hard-cliff behaviour.
    client.set_revocation_grace_period(&admin, &0_u64);
    assert_eq!(client.get_revocation_grace_period(), 0);

    client.delegate(
        &owner,
        &delegate,
        &DelegationType::Attestation,
        &expires_at,
        &0_u64,
    );

    e.ledger().with_mut(|li| {
        li.timestamp = expires_at - 1;
    });
    assert!(client.is_valid_delegate(&owner, &delegate, &DelegationType::Attestation));
    assert_eq!(
        client
            .get_delegation_summary(&owner, &delegate, &DelegationType::Attestation)
            .status,
        DelegationStatus::Active
    );

    e.ledger().with_mut(|li| {
        li.timestamp = expires_at;
    });
    assert!(!client.is_valid_delegate(&owner, &delegate, &DelegationType::Attestation));
    assert_eq!(
        client
            .get_delegation_summary(&owner, &delegate, &DelegationType::Attestation)
            .status,
        DelegationStatus::Expired
    );
    assert_eq!(
        client.get_attestation_status(&owner, &delegate),
        AttestationStatus::Expired
    );

    e.ledger().with_mut(|li| {
        li.timestamp = expires_at + 1_000;
    });
    client.revoke_delegation(&owner, &delegate, &DelegationType::Attestation, &1_u64);

    let d = client.get_delegation(&owner, &delegate, &DelegationType::Attestation);
    assert!(d.revoked);
    assert_eq!(d.revoked_at, expires_at + 1_000);
    assert_eq!(
        client
            .get_delegation_summary(&owner, &delegate, &DelegationType::Attestation)
            .status,
        DelegationStatus::Revoked
    );
}

#[test]
fn in_grace_status_without_authority() {
    let (e, client, admin) = setup();
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);
    let expires_at = 1_000_u64;
    let grace = 60_u64;

    client.set_revocation_grace_period(&admin, &grace);
    client.delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expires_at,
        &0_u64,
    );

    e.ledger().with_mut(|li| {
        li.timestamp = expires_at;
    });
    let summary = client.get_delegation_summary(&owner, &delegate, &DelegationType::Management);
    assert_eq!(summary.status, DelegationStatus::InGrace);
    assert!(!summary.is_valid);
    assert!(!client.is_valid_delegate(&owner, &delegate, &DelegationType::Management));

    e.ledger().with_mut(|li| {
        li.timestamp = expires_at + grace;
    });
    let summary_at_end =
        client.get_delegation_summary(&owner, &delegate, &DelegationType::Management);
    assert_eq!(summary_at_end.status, DelegationStatus::InGrace);
    assert!(!summary_at_end.is_valid);
}

#[test]
fn revoke_succeeds_within_grace_and_records_revoked_at() {
    let (e, client, admin) = setup();
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);
    let expires_at = 500_u64;
    let grace = 30_u64;

    client.set_revocation_grace_period(&admin, &grace);
    client.delegate(
        &owner,
        &delegate,
        &DelegationType::Attestation,
        &expires_at,
        &0_u64,
    );

    let revoke_at = expires_at + grace;
    e.ledger().with_mut(|li| {
        li.timestamp = revoke_at;
    });

    client.revoke_delegation(&owner, &delegate, &DelegationType::Attestation, &1_u64);
    let d = client.get_delegation(&owner, &delegate, &DelegationType::Attestation);
    assert!(d.revoked);
    assert_eq!(d.revoked_at, revoke_at);

    let summary = client.get_delegation_summary(&owner, &delegate, &DelegationType::Attestation);
    assert_eq!(summary.status, DelegationStatus::Revoked);
    assert_eq!(summary.revoked_at, revoke_at);
    assert_eq!(
        client.get_attestation_status(&owner, &delegate),
        AttestationStatus::Revoked
    );
}

#[test]
fn revoke_after_grace_window_rejects() {
    let (e, client, admin) = setup();
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);
    let expires_at = 200_u64;
    let grace = 10_u64;

    client.set_revocation_grace_period(&admin, &grace);
    client.delegate(
        &owner,
        &delegate,
        &DelegationType::Management,
        &expires_at,
        &0_u64,
    );

    e.ledger().with_mut(|li| {
        li.timestamp = expires_at + grace + 1;
    });
    let err = client
        .try_revoke_delegation(&owner, &delegate, &DelegationType::Management, &1_u64)
        .unwrap_err()
        .unwrap();
    assert_eq!(
        err,
        soroban_sdk::Error::from_contract_error(ERR_REVOCATION_GRACE_EXPIRED)
    );
}

#[test]
fn active_revocation_always_allowed() {
    let (e, client, admin) = setup();
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);
    let expires_at = 10_000_u64;

    client.set_revocation_grace_period(&admin, &30_u64);
    client.delegate(
        &owner,
        &delegate,
        &DelegationType::Attestation,
        &expires_at,
        &0_u64,
    );

    client.revoke_delegation(&owner, &delegate, &DelegationType::Attestation, &1_u64);
    let d = client.get_delegation(&owner, &delegate, &DelegationType::Attestation);
    assert!(d.revoked);
    assert_eq!(d.revoked_at, 0);
}

#[test]
fn non_admin_cannot_set_grace_period() {
    let (e, client, _admin) = setup();
    let stranger = Address::generate(&e);
    let err = client
        .try_set_revocation_grace_period(&stranger, &60_u64)
        .unwrap_err()
        .unwrap();
    assert_eq!(err, soroban_sdk::Error::from_contract_error(ERR_NOT_ADMIN));
}

#[test]
fn admin_can_update_and_read_grace_period() {
    let (e, client, admin) = setup();
    let _ = e;
    assert_eq!(
        client.get_revocation_grace_period(),
        DEFAULT_REVOCATION_GRACE_PERIOD
    );
    client.set_revocation_grace_period(&admin, &120_u64);
    assert_eq!(client.get_revocation_grace_period(), 120_u64);
    client.set_revocation_grace_period(&admin, &0_u64);
    assert_eq!(client.get_revocation_grace_period(), 0);
}

#[test]
fn default_grace_window_provides_post_expiry_buffer() {
    let (e, client, _admin) = setup();
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);
    let expires_at = 1000_u64;

    // With the default grace window, status is InGrace immediately at
    // expires_at (not Expired), and late revocation is allowed within
    // the default window.
    assert_eq!(
        client.get_revocation_grace_period(),
        DEFAULT_REVOCATION_GRACE_PERIOD
    );

    client.delegate(
        &owner,
        &delegate,
        &DelegationType::Attestation,
        &expires_at,
        &0_u64,
    );

    e.ledger().with_mut(|li| {
        li.timestamp = expires_at;
    });
    assert_eq!(
        client.get_attestation_status(&owner, &delegate),
        AttestationStatus::InGrace
    );
    assert_eq!(
        client
            .get_delegation_summary(&owner, &delegate, &DelegationType::Attestation)
            .status,
        DelegationStatus::InGrace
    );

    // Within the default window (expires_at + DEFAULT_REVOCATION_GRACE_PERIOD),
    // late revocation is still permitted.
    let revoke_at = expires_at + DEFAULT_REVOCATION_GRACE_PERIOD;
    e.ledger().with_mut(|li| {
        li.timestamp = revoke_at;
    });
    client.revoke_delegation(&owner, &delegate, &DelegationType::Attestation, &1_u64);
    let d = client.get_delegation(&owner, &delegate, &DelegationType::Attestation);
    assert!(d.revoked);
    assert_eq!(d.revoked_at, revoke_at);

    // Past the default window, revocation panics.
    e.ledger().with_mut(|li| {
        li.timestamp = expires_at + DEFAULT_REVOCATION_GRACE_PERIOD + 1;
    });
    let res = client.try_revoke_delegation(&owner, &delegate, &DelegationType::Attestation, &2_u64);
    assert!(res.is_err());
}

#[test]
fn status_transitions_at_each_boundary() {
    let (e, client, admin) = setup();
    let owner = Address::generate(&e);
    let delegate = Address::generate(&e);
    let expires_at = 1_000_u64;
    let grace = 100_u64;

    client.set_revocation_grace_period(&admin, &grace);
    client.delegate(
        &owner,
        &delegate,
        &DelegationType::Attestation,
        &expires_at,
        &0_u64,
    );

    e.ledger().with_mut(|li| {
        li.timestamp = expires_at - 1;
    });
    assert_eq!(
        client
            .get_delegation_summary(&owner, &delegate, &DelegationType::Attestation)
            .status,
        DelegationStatus::Active
    );

    e.ledger().with_mut(|li| {
        li.timestamp = expires_at;
    });
    assert_eq!(
        client.get_attestation_status(&owner, &delegate),
        AttestationStatus::InGrace
    );

    e.ledger().with_mut(|li| {
        li.timestamp = expires_at + grace + 1;
    });
    assert_eq!(
        client.get_attestation_status(&owner, &delegate),
        AttestationStatus::Expired
    );
}

// ---------------------------------------------------------------------------
// MAX_REVOCATION_GRACE_PERIOD bound and grace_period_set event tests
// ---------------------------------------------------------------------------

#[test]
fn set_grace_period_at_max_accepted() {
    let (e, client, admin) = setup();
    let _ = e;
    // MAX_REVOCATION_GRACE_PERIOD (7 days) must be accepted.
    client.set_revocation_grace_period(&admin, &MAX_REVOCATION_GRACE_PERIOD);
    assert_eq!(client.get_revocation_grace_period(), MAX_REVOCATION_GRACE_PERIOD);
}

#[test]
#[should_panic(expected = "Error(Contract, #516)")]
fn set_grace_period_above_max_rejected() {
    let (e, client, admin) = setup();
    let _ = e;
    // MAX_REVOCATION_GRACE_PERIOD + 1 must be rejected with ParameterOutOfBounds.
    client.set_revocation_grace_period(&admin, &(MAX_REVOCATION_GRACE_PERIOD + 1));
}

#[test]
#[should_panic(expected = "Error(Contract, #516)")]
fn set_grace_period_u64_max_rejected() {
    let (e, client, admin) = setup();
    let _ = e;
    // u64::MAX must be rejected — it would make every delegation stay InGrace forever.
    client.set_revocation_grace_period(&admin, &u64::MAX);
}

#[test]
fn set_grace_period_emits_event_with_old_and_new() {
    let (e, client, admin) = setup();

    // Start from the default, then change to 60 s.
    let old = DEFAULT_REVOCATION_GRACE_PERIOD;
    let new = 60_u64;
    client.set_revocation_grace_period(&admin, &new);

    // The last event must be `grace_period_set` carrying (old, new).
    let events = e.events().all();
    assert!(!events.is_empty(), "expected at least one event");
    let (_, topics, data) = events.last().unwrap();

    // Topics: (Symbol("grace_period_set"), admin_address)
    let topic_sym: soroban_sdk::Symbol = topics.get(0).unwrap();
    assert_eq!(topic_sym, soroban_sdk::Symbol::new(&e, "grace_period_set"));

    // Data: (old_grace, new_grace)
    let (emitted_old, emitted_new): (u64, u64) =
        soroban_sdk::FromVal::from_val(&e, &data);
    assert_eq!(emitted_old, old);
    assert_eq!(emitted_new, new);
}

#[test]
fn set_grace_period_event_tracks_successive_changes() {
    let (e, client, admin) = setup();

    // First change: default → 120 s.
    client.set_revocation_grace_period(&admin, &120_u64);
    // Second change: 120 → 0.
    client.set_revocation_grace_period(&admin, &0_u64);

    let events = e.events().all();
    let grace_sym = soroban_sdk::Symbol::new(&e, "grace_period_set");

    let grace_events: std::vec::Vec<_> = events
        .iter()
        .filter(|(_, topics, _)| {
            topics
                .get(0)
                .map(|s: soroban_sdk::Symbol| s == grace_sym)
                .unwrap_or(false)
        })
        .collect();

    assert_eq!(grace_events.len(), 2);

    let (_, _, data1) = &grace_events[0];
    let (old1, new1): (u64, u64) = soroban_sdk::FromVal::from_val(&e, data1);
    assert_eq!(old1, DEFAULT_REVOCATION_GRACE_PERIOD);
    assert_eq!(new1, 120_u64);

    let (_, _, data2) = &grace_events[1];
    let (old2, new2): (u64, u64) = soroban_sdk::FromVal::from_val(&e, data2);
    assert_eq!(old2, 120_u64);
    assert_eq!(new2, 0_u64);
}
