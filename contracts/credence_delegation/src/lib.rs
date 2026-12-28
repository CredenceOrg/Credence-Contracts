#![no_std]
#![deny(clippy::float_arithmetic)]
// `clippy::disallowed_macros` belongs to the `restriction` group. It is
// denied only for non-test builds (cargo build --release / WASM build);
// tests stay free to use format!/write! for diagnostics.
#![cfg_attr(not(test), deny(clippy::disallowed_macros))]

use credence_errors::ContractError;
use interfaces::governable::Governable;
use soroban_sdk::panic_with_error;
use soroban_sdk::{
    contract, contractimpl, contracttype, Address, Env, String, Symbol, TryFromVal, Val, Vec,
};
use soroban_sdk::{contract, contractimpl, contracttype, Address, Bytes, Env, Symbol, Vec};

use soroban_sdk::String;

pub mod audit;
pub mod domain;
pub mod nonce;
pub mod pausable;
pub mod verifier;

pub use domain::{DelegatedActionPayload, DomainTag, SIGNATURE_DOMAIN};
pub use pausable::PauseProposalView;
pub use verifier::SchemeTag;

/// Monotonic counter for intentional on-chain ABI (`contractspecv0`) changes.
///
/// Increment this whenever the pinned spec snapshot in
/// `tests/spec_xdr_regression.rs` is refreshed so CI can distinguish deliberate
/// interface bumps from accidental drift.
pub const CONTRACT_SPEC_VERSION: u32 = 3;

// ---------------------------------------------------------------------------
// Contract types
// ---------------------------------------------------------------------------

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum DelegationType {
    Attestation,
    Management,
}

/// Lifecycle status for a delegation record.
///
/// `InGrace` is informational only: it does **not** confer delegate authority.
/// Authorization checks use [`Self::is_valid_delegate`], which remains a hard
/// cliff at `expires_at`.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum DelegationStatus {
    Active,
    InGrace,
    Expired,
    Revoked,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum AttestationStatus {
    Active,
    InGrace,
    Expired,
    Revoked,
    NotFound,
}

/// Pre-v2 layout — used only for lazy-migration reads of entries stored before
/// `revoked_at` and `scheme` were added.
///
/// **Do not use for writes.**  All new writes go through [`Delegation`].
#[contracttype]
#[derive(Clone, Debug)]
pub struct LegacyDelegation {
    pub owner: Address,
    pub delegate: Address,
    pub delegation_type: DelegationType,
    pub expires_at: u64,
    pub revoked: bool,
}

/// A stored delegation record.
///
/// ## Wire layout (Soroban XDR, field-order stable)
/// | # | Field           | Type   | Notes                                         |
/// |---|-----------------|--------|-----------------------------------------------|
/// | 0 | `owner`         | Address| —                                             |
/// | 1 | `delegate`      | Address| —                                             |
/// | 2 | `delegation_type`| DelegationType | —                                    |
/// | 3 | `expires_at`    | u64    | —                                             |
/// | 4 | `revoked`       | bool   | —                                             |
/// | 5 | `revoked_at`    | u64    | Added v2. `0` = not revoked (sentinel).       |
/// | 6 | `scheme`        | u32    | Added v2. `0` = Ed25519 (legacy default).     |
///
/// ## Legacy-entry defaults
/// Entries written before v2 lack fields 5–6.  [`load_delegation`] reads them
/// as [`LegacyDelegation`] and re-saves the upgraded struct with
/// `revoked_at = 0` and `scheme = 0`.  Subsequent reads see the v2 layout.
#[contracttype]
#[derive(Clone, Debug)]
pub struct Delegation {
    pub owner: Address,
    pub delegate: Address,
    pub delegation_type: DelegationType,
    pub expires_at: u64,
    pub revoked: bool,
    /// Ledger timestamp when revocation occurred; `0` while not revoked.
    pub revoked_at: u64,
    /// Signature scheme tag recorded when the delegation was created;
    /// `0` = Ed25519 (legacy default).
    pub scheme: u32,
}

/// Aggregated view of a delegation's state for indexers and off-chain tools.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct DelegationSummary {
    pub is_valid: bool,
    pub status: DelegationStatus,
    pub time_to_expiry: u64,
    pub delegation_type: DelegationType,
    pub revoked_at: u64,
    pub scheme: u32,
}

/// One entry in a page returned by [`CredenceDelegation::get_delegations_by_owner`].
///
/// Carries the identity of the delegated key (`delegate` + `delegation_type`)
/// alongside the aggregated [`DelegationSummary`] for that delegation.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct DelegationSummaryEntry {
    pub delegate: Address,
    pub delegation_type: DelegationType,
    pub summary: DelegationSummary,
}

// ---------------------------------------------------------------------------
// Storage keys
// ---------------------------------------------------------------------------

/// Storage-key discriminator for every persistent/instance entry this contract
/// writes.
///
/// # Wire stability — keys are permanent
/// Each variant's Soroban (`#[contracttype]`) encoding is the literal ledger key
/// under which its data lives. Unlike a `bincode`/`#[repr(u32)]` enum, a
/// `#[contracttype]` enum is keyed by the **variant name** (encoded as a
/// `Symbol`) plus its field shape — never by declaration order. Therefore:
/// * **Renaming** a variant, or **changing its field count/types**, changes the
///   encoded key and **orphans every existing ledger entry** for it. Never do
///   this for a deployed contract.
/// * **Reordering** variants is encoding-stable (the key is name-based), but
///   keep them ordered for readability and to match the fingerprint snapshot.
/// * **Appending** a new variant is safe.
///
/// The encoded bytes of every variant are pinned in
/// `tests/datakey_fingerprint.rs`; any rename/retype that moves a key fails CI.
/// See `docs/datakey-fingerprint.md`.
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// Admin address with power to initialize and override.
    Admin,
    /// Boolean flag: true if contract actions are currently paused.
    Paused,
    /// Boolean flag per signer: true if address is an authorized pause signer.
    PauseSigner(Address),
    /// Current number of authorized pause signers (cached for no-lockout check).
    PauseSignerCount,
    /// Minimum approvals required to execute a pause or unpause proposal.
    PauseThreshold,
    /// Monotonically increasing counter for allocating unique proposal IDs.
    PauseProposalCounter,
    /// Maps proposal ID to PauseAction value (1=Pause, 2=Unpause).
    PauseProposal(u64),
    /// Maps (proposal ID, signer) to boolean: true if signer approved this proposal.
    PauseApproval(u64, Address),
    /// Current approval count for a given proposal ID.
    PauseApprovalCount(u64),
    Delegation(Address, Address, DelegationType),
    /// Per-identity nonce for replay prevention.
    Nonce(Address),
    /// Verifier ID for a given signature scheme tag (scheme -> Address).
    /// Maps scheme tag (Ed25519=0, Secp256r1=1, MLDSA44=2) to a verifier address.
    Verifier(u32),
    /// Admin-configured post-expiry window (seconds) for late revocation and
    /// `InGrace` status reporting. Unset defaults to
    /// [DEFAULT_REVOCATION_GRACE_PERIOD] (`300` seconds / 5 minutes).
    /// Set to `0` for the legacy hard-cliff expiry with unlimited
    /// post-expiry revocation.
    RevocationGracePeriod,
    /// Number of delegations currently indexed for an owner.
    OwnerDelegationCount(Address),
    /// Dense per-owner index entry: maps (owner, idx) to `(delegate, delegation_type)`.
    OwnerDelegationAt(Address, u32),
    /// Admin candidate awaiting acceptance of a two-step admin transfer.
    PendingAdmin,
}

// ---------------------------------------------------------------------------
// Contract implementation
// ---------------------------------------------------------------------------

const STORAGE_TTL_EXTEND_TO: u32 = 31_536_000;

fn bump_instance_ttl(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(STORAGE_TTL_EXTEND_TO / 2, STORAGE_TTL_EXTEND_TO);
}

#[contract]
pub struct CredenceDelegation;

/// Maximum number of nonces that a single `invalidate_nonce_range` call may
/// skip.  Bounding the span prevents gas-exhaustion and ensures the nonce
/// stream advances at a predictable pace.
///
/// **Replay-window proof (informal):**
/// After `invalidate_nonce_range(identity, new_nonce)` succeeds, the stored
/// nonce is exactly `new_nonce`.  `consume_nonce` only accepts a value equal
/// to the stored nonce, so any payload whose `nonce` field satisfies
/// `nonce < new_nonce` will be rejected with `InvalidNonce`.  Because nonces
/// are strictly monotone, the half-open range `[0, new_nonce)` is permanently
/// unspendable for `identity`.  No pre-signed payload can escape invalidation
/// regardless of when it was produced.
///
/// The cap `MAX_NONCE_INVALIDATION_SPAN` limits a single jump to 10 000
/// nonces.  Larger ranges must be done in multiple calls, each bounded by
/// the same cap.
const MAX_NONCE_INVALIDATION_SPAN: u64 = 10_000;

/// Maximum lifetime, in seconds, allowed for a newly created delegation.
///
/// A delegation's `expires_at` must satisfy:
/// `now < expires_at <= now + MAX_DELEGATION_DURATION`.
/// The default bound is 365 days and prevents effectively never-expiring
/// delegations such as `u64::MAX`.
pub const MAX_DELEGATION_DURATION: u64 = 365 * 24 * 60 * 60;

/// Standard post-expiry grace window in seconds (5 minutes).
///
/// When `revocation_grace_period` is unset (no stored value), this
/// default provides a buffer after `expires_at` during which the
/// delegation remains in `InGrace` status and late revocation is
/// still permitted.  Explicitly setting the grace period to `0`
/// restores the legacy hard-cliff behaviour (immediate `Expired`
/// status at `expires_at`, unlimited post-expiry revocation).
pub const DEFAULT_REVOCATION_GRACE_PERIOD: u64 = 300;

/// Maximum grace period that `set_revocation_grace_period` will accept.
///
/// Capped at 7 days (7 × 86 400 s = 604 800 s).  Values above this limit
/// would allow `delegation_status` to report `InGrace` for weeks, effectively
/// keeping every expired delegation alive in the grace window indefinitely.
/// A value of `u64::MAX` would make `expires_at.saturating_add(grace)` wrap
/// to `u64::MAX` and cause every delegation to stay `InGrace` forever.
///
/// The 7-day cap is consistent with common short-lived attestation lifecycles
/// and leaves room for operational grace without the security risk of an
/// unbounded window.
pub const MAX_REVOCATION_GRACE_PERIOD: u64 = 7 * 24 * 60 * 60; // 604_800 seconds
/// Maximum number of delegation records an owner may hold at once.
///
/// Enforced on creation with [`ContractError::StorageCapReached`] so the
/// per-owner index stays bounded and paginated reads have predictable cost.
pub const MAX_DELEGATIONS_PER_OWNER: u32 = 256;

/// Maximum number of entries returned by a single `get_delegations_by_owner` page.
pub const MAX_DELEGATIONS_PAGE_LIMIT: u32 = 50;

#[contractimpl]
impl CredenceDelegation {
    /// Return the contract version.
    pub fn version(e: Env) -> String {
        String::from_str(&e, credence_errors::VERSION)
    }

    /// Initialize the contract with an admin address.
    pub fn initialize(e: Env, admin: Address) {
        bump_instance_ttl(&e);
        credence_errors::require_contract_uninitialized(
            &e,
            e.storage().instance().has(&DataKey::Admin),
        );
        e.storage().instance().set(&DataKey::Admin, &admin);
        e.storage().instance().set(&DataKey::Paused, &false);
        e.storage()
            .instance()
            .set(&DataKey::PauseSignerCount, &0_u32);
        e.storage().instance().set(&DataKey::PauseThreshold, &0_u32);
        e.storage()
            .instance()
            .set(&DataKey::PauseProposalCounter, &0_u64);
    }

    /// Propose a new admin. The current admin remains active until the
    /// proposed admin accepts the transfer.
    pub fn propose_admin(e: Env, current_admin: Address, new_admin: Address) {
        bump_instance_ttl(&e);
        current_admin.require_auth();
        Self::require_admin(&e, &current_admin);

        if new_admin == current_admin {
            panic_with_error!(&e, ContractError::AdminUnchanged);
        }

        e.storage()
            .instance()
            .set(&DataKey::PendingAdmin, &new_admin);
        e.events().publish(
            (Symbol::new(&e, "admin_proposed"),),
            (current_admin, new_admin),
        );
    }

    /// Accept the pending admin proposal. The proposed address must
    /// authenticate this call.
    pub fn accept_admin(e: Env, new_admin: Address) {
        bump_instance_ttl(&e);
        let pending_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::PendingAdmin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NoPendingAdmin));
        new_admin.require_auth();
        if new_admin != pending_admin {
            panic_with_error!(&e, ContractError::NotAdmin);
        }

        let current_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NotInitialized));
        e.storage().instance().set(&DataKey::Admin, &new_admin);
        e.storage().instance().remove(&DataKey::PendingAdmin);
        e.events().publish(
            (Symbol::new(&e, "admin_transferred"),),
            (current_admin, new_admin),
        );
    }

    /// Cancel an outstanding admin transfer proposal.
    pub fn cancel_admin_proposal(e: Env, current_admin: Address) {
        bump_instance_ttl(&e);
        current_admin.require_auth();
        Self::require_admin(&e, &current_admin);
        let pending_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::PendingAdmin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NoPendingAdmin));

        e.storage().instance().remove(&DataKey::PendingAdmin);
        e.events().publish(
            (Symbol::new(&e, "admin_proposal_cancelled"),),
            (current_admin, pending_admin),
        );
    }

    /// Return the pending admin candidate, if a transfer is in progress.
    pub fn get_pending_admin(e: Env) -> Option<Address> {
        bump_instance_ttl(&e);
        e.storage().instance().get(&DataKey::PendingAdmin)
    }

    // -----------------------------------------------------------------------
    // Direct (auth-required) entry points — updated for unified nonce verification
    // -----------------------------------------------------------------------

    /// Create a delegation from owner to delegate with a given type and expiry.
    ///
    /// The owner must be the transaction signer. `expires_at` must be greater
    /// than the current ledger timestamp and no later than
    /// `now + MAX_DELEGATION_DURATION`.
    ///
    /// # Expiry Validation (Boundary Enforcement)
    /// - **Lower bound**: `expires_at > now` (strictly greater) — prevents already-expired or
    ///   never-expiring delegations from creation. Rejects equality at boundary.
    /// - **Upper bound**: `expires_at ≤ now + MAX_DELEGATION_DURATION` — prevents unreasonably
    ///   distant expirations that could enable indefinite delegations.
    /// - **u64::MAX case**: Always rejected via upper bound check (treating it as effectively
    ///   infinite expiry).
    /// - **Rejects before state**: Expiry validation occurs before nonce consumption, so an
    ///   invalid expiry does not burn a nonce or create a delegation entry.
    pub fn delegate(
        e: Env,
        owner: Address,
        delegate: Address,
        delegation_type: DelegationType,
        expires_at: u64,
        nonce: u64,
    ) -> Delegation {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        owner.require_auth();

        Self::validate_delegation_expiry(&e, expires_at);

        // Consume nonce so direct-path and delegated-path actions share a
        // single monotone sequence.  This ensures invalidate_nonce_range
        // blocks both interaction types uniformly.
        nonce::consume_nonce(&e, &owner, nonce);

        Self::store_delegation(&e, owner, delegate, delegation_type, expires_at, 0)
    }

    /// Revoke an existing delegation. Only the owner can revoke.
    ///
    /// Active delegations may always be revoked. After `expires_at`, revocation
    /// is allowed while `now <= expires_at + revocation_grace_period` when
    /// `revocation_grace_period > 0`. When the grace period is at its default
    /// ([DEFAULT_REVOCATION_GRACE_PERIOD] = 300 s), post-expiry revocation is
    /// permitted for up to that window after `expires_at`. When the grace period
    /// is explicitly set to `0`, post-expiry revocation remains permitted at any
    /// time (legacy behaviour).
    /// The real `revoked_at` timestamp is persisted on the delegation record.
    pub fn revoke_delegation(
        e: Env,
        owner: Address,
        delegate: Address,
        delegation_type: DelegationType,
        nonce: u64,
    ) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        owner.require_auth();

        // Enforce centralized sequential replay tracking
        nonce::consume_nonce(&e, &owner, nonce);

        Self::mark_delegation_revoked(&e, owner, delegate, delegation_type, "delegation");
    }

    /// Revoke an attestation-type delegation. Only the original attester can revoke and must provide the correct current nonce.
    pub fn revoke_attestation(e: Env, attester: Address, subject: Address, nonce: u64) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        attester.require_auth();

        // Enforce centralized sequential replay tracking
        nonce::consume_nonce(&e, &attester, nonce);

        Self::mark_delegation_revoked(
            &e,
            attester,
            subject,
            DelegationType::Attestation,
            "attestation",
        );
    }

    // -----------------------------------------------------------------------
    // Delegated (relayer) entry points — explicit domain-separated payload
    // -----------------------------------------------------------------------

    /// Relayer-friendly variant of `delegate`.
    ///
    /// A relayer submits a [`DelegatedActionPayload`] that was produced and
    /// signed off-chain by `owner`.  The payload must carry:
    ///
    /// * `domain = DomainTag::Delegate` — prevents replay in revoke functions
    /// * `owner`      — the actual authority
    /// * `target`     — must equal `delegate`
    /// * `contract_id`— must match this deployment (prevents cross-contract replay)
    /// * `nonce`      — consumed and incremented on success
    ///
    /// Ed25519 payloads are authorized through Soroban's `owner.require_auth()`.
    /// Secp256r1 and MLDSA44 use the separate `signature` argument and a
    /// registered verifier. The same expiry bounds as [`Self::delegate`] apply
    /// before nonce consumption, so invalid expiries cannot burn a relayed
    /// payload's nonce.
    ///
    /// # Expiry Validation (Boundary Enforcement)
    /// - **Lower bound**: `expires_at > now` (strictly greater)
    /// - **Upper bound**: `expires_at ≤ now + MAX_DELEGATION_DURATION`
    /// - **Monotonic ledger safety**: Timestamp is captured once at validation entry;
    ///   this test harness verifies no code path drifts with mid-call ledger advances.
    pub fn execute_delegated_delegate(
        e: Env,
        owner: Address,
        delegate: Address,
        delegation_type: DelegationType,
        expires_at: u64,
        payload: DelegatedActionPayload,
        signature: Bytes,
    ) -> Delegation {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);

        // Domain-separated payload verification
        domain::verify_payload(&e, &payload, DomainTag::Delegate, &owner, &delegate);

        // Staleness guard: reject payloads signed more than MAX_PAYLOAD_AGE_LEDGERS ago.
        // Placed after verify_payload (so we know this payload was intended for this call)
        // but before nonce consumption (so a stale payload does not burn a nonce slot).
        domain::check_payload_age(&e, &payload);

        // Ed25519 uses Soroban auth; other schemes dispatch to their verifier.
        let scheme = domain::decode_scheme_safe(&payload);
        let digest =
            domain::delegated_action_digest(&e, &payload, &delegation_type, Some(expires_at));
        verifier::verify_delegated_signature(&e, &owner, &digest, &signature, scheme.to_u32());

        Self::validate_delegation_expiry(&e, expires_at);

        // Nonce consumption (replay prevention)
        nonce::consume_nonce(&e, &owner, payload.nonce);

        Self::store_delegation(
            &e,
            owner,
            delegate,
            delegation_type,
            expires_at,
            payload.scheme,
        )
    }

    /// Relayer-friendly variant of `revoke_delegation`.
    ///
    /// Payload domain must be `DomainTag::RevokeDelegation` — a signature
    /// produced for `execute_delegated_delegate` cannot be replayed here.
    /// The signature is passed separately from the payload. Ed25519 uses
    /// `owner.require_auth()`; Secp256r1 and MLDSA44 use the registered verifier.
    ///
    /// Validation order is explicit and security-critical:
    /// 1. Domain-separated payload verification
    /// 2. Nonce consumption (replay prevention)
    /// 3. State transition (`mark_delegation_revoked`)
    ///
    /// This ordering ensures a replayed revoke payload fails with
    /// `InvalidNonce` if the payload nonce has already been consumed,
    /// even when the underlying delegation record is already revoked.
    pub fn execute_delegated_revoke(
        e: Env,
        owner: Address,
        delegate: Address,
        delegation_type: DelegationType,
        payload: DelegatedActionPayload,
        signature: Bytes,
    ) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);

        domain::verify_payload(&e, &payload, DomainTag::RevokeDelegation, &owner, &delegate);

        // Staleness guard: reject payloads signed more than MAX_PAYLOAD_AGE_LEDGERS ago.
        domain::check_payload_age(&e, &payload);

        // Signature scheme dispatch for non-Ed25519 schemes.
        let scheme = domain::decode_scheme_safe(&payload);
        let digest = domain::delegated_action_digest(&e, &payload, &delegation_type, None);
        verifier::verify_delegated_signature(&e, &owner, &digest, &signature, scheme.to_u32());

        nonce::consume_nonce(&e, &owner, payload.nonce);

        Self::mark_delegation_revoked(&e, owner, delegate, delegation_type, "delegation");
    }

    /// Relayer-friendly variant of `revoke_attestation`.
    ///
    /// Payload domain must be `DomainTag::RevokeAttestation`.
    /// The signature is passed separately from the payload. Ed25519 uses
    /// `attester.require_auth()`; Secp256r1 and MLDSA44 use the registered verifier.
    ///
    /// Validation order is explicit and security-critical:
    /// 1. Domain-separated payload verification
    /// 2. Nonce consumption (replay prevention)
    /// 3. State transition (`mark_delegation_revoked`)
    ///
    /// This ordering ensures a replayed revoke-attest payload fails with
    /// `InvalidNonce` if the payload nonce has already been consumed,
    /// even when the attestation has already been revoked.
    pub fn execute_delegated_revoke_attest(
        e: Env,
        attester: Address,
        subject: Address,
        payload: DelegatedActionPayload,
        signature: Bytes,
    ) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);

        domain::verify_payload(
            &e,
            &payload,
            DomainTag::RevokeAttestation,
            &attester,
            &subject,
        );

        // Staleness guard: reject payloads signed more than MAX_PAYLOAD_AGE_LEDGERS ago.
        domain::check_payload_age(&e, &payload);

        // Signature scheme dispatch for non-Ed25519 schemes.
        let scheme = domain::decode_scheme_safe(&payload);
        let delegation_type = DelegationType::Attestation;
        let digest = domain::delegated_action_digest(&e, &payload, &delegation_type, None);
        verifier::verify_delegated_signature(&e, &attester, &digest, &signature, scheme.to_u32());

        nonce::consume_nonce(&e, &attester, payload.nonce);

        Self::mark_delegation_revoked(
            &e,
            attester,
            subject,
            delegation_type,
            "attestation",
        );
    }

    /// Provides a derived summary of a delegation's current status.
    ///
    /// This is a read-only view that aggregates validity, explicit lifecycle
    /// status (`Active` / `InGrace` / `Expired` / `Revoked`), time-to-expiry,
    /// and metadata into a single struct. Useful for indexers.
    ///
    /// # Authority vs audit semantics
    /// `is_valid` and [`Self::is_valid_delegate`] are identical for authorization:
    /// both are `false` once `now >= expires_at`, even during `InGrace`.
    /// `status == InGrace` is informational only and does not re-grant authority.
    pub fn get_delegation_summary(
        e: Env,
        owner: Address,
        delegate: Address,
        delegation_type: DelegationType,
    ) -> DelegationSummary {
        bump_instance_ttl(&e);
        let d = Self::get_delegation(e.clone(), owner, delegate, delegation_type);
        let now = e.ledger().timestamp();
        let grace = Self::revocation_grace_period(&e);
        let status = Self::delegation_status(&d, now, grace);
        let is_valid = !d.revoked && d.expires_at > now;

        DelegationSummary {
            is_valid,
            status,
            time_to_expiry: d.expires_at.saturating_sub(now),
            delegation_type: d.delegation_type,
            revoked_at: d.revoked_at,
            scheme: d.scheme,
        }
    }

    /// Return the number of delegation records currently indexed for `owner`.
    ///
    /// The count includes revoked records (which remain stored until cleaned
    /// up) and is the number of entries addressable via
    /// [`Self::get_delegations_by_owner`].
    pub fn get_delegation_count(e: Env, owner: Address) -> u32 {
        bump_instance_ttl(&e);
        let key = DataKey::OwnerDelegationCount(owner);
        let count: u32 = e.storage().persistent().get(&key).unwrap_or(0);
        nonce::bump_owner_delegation_index_ttl(&e, &key, 0);
        count
    }

    /// Return a page of an owner's delegations with their current summaries.
    ///
    /// `start` is a zero-based index into the dense per-owner index; `limit` is
    /// capped at [`MAX_DELEGATIONS_PAGE_LIMIT`] (50). A `limit` of `0` returns
    /// an empty vector. `start >= get_delegation_count(owner)` panics with
    /// [`ContractError::CursorOutOfRange`].
    pub fn get_delegations_by_owner(
        e: Env,
        owner: Address,
        start: u32,
        limit: u32,
    ) -> Vec<DelegationSummaryEntry> {
        bump_instance_ttl(&e);
        let count_key = DataKey::OwnerDelegationCount(owner.clone());
        let count: u32 = e.storage().persistent().get(&count_key).unwrap_or(0);

        if start >= count {
            panic_with_error!(&e, ContractError::CursorOutOfRange);
        }
        nonce::bump_owner_delegation_index_ttl(&e, &count_key, 0);

        let mut out = Vec::new(&e);
        if limit == 0 {
            return out;
        }

        let effective_limit = limit.min(MAX_DELEGATIONS_PAGE_LIMIT);
        let end = start.saturating_add(effective_limit).min(count);
        let now = e.ledger().timestamp();
        let grace = Self::revocation_grace_period(&e);

        let mut idx = start;
        while idx < end {
            let idx_key = DataKey::OwnerDelegationAt(owner.clone(), idx);
            if let Some((delegate, delegation_type)) = e
                .storage()
                .persistent()
                .get::<_, (Address, DelegationType)>(&idx_key)
            {
                let d_key =
                    DataKey::Delegation(owner.clone(), delegate.clone(), delegation_type.clone());
                if let Some(d) = Self::load_delegation(&e, &d_key) {
                    nonce::bump_delegation_ttl(&e, &d_key, d.expires_at);
                    nonce::bump_owner_delegation_index_ttl(&e, &idx_key, d.expires_at);
                    let status = Self::delegation_status(&d, now, grace);
                    let summary = DelegationSummary {
                        is_valid: !d.revoked && d.expires_at > now,
                        status,
                        time_to_expiry: d.expires_at.saturating_sub(now),
                        delegation_type: delegation_type.clone(),
                        revoked_at: d.revoked_at,
                        scheme: 0,
                    };
                    out.push_back(DelegationSummaryEntry {
                        delegate,
                        delegation_type,
                        summary,
                    });
                }
            }
            idx += 1;
        }
        out
    }

    /// Removes an expired delegation record from storage.
    ///
    /// # Gating & Permissions Choice
    /// This function is permissionless: anyone can call it to clean up expired entries
    /// and reclaim storage rent. Gating it behind `owner.require_auth()` is not preferred
    /// here because delegations are time-bounded by design. Once a delegation is expired,
    /// it has no authority and cannot be revived. Allowing anyone to clean up expired entries
    /// lets the contract remain lean without placing the operational/gas burden solely
    /// on the owner.
    ///
    /// # Revocation Grace Window
    /// Unrevoked delegations cannot be cleaned while within the post-expiry revocation
    /// grace window (`InGrace`, i.e., `now <= expires_at + revocation_grace_period` when
    /// `revocation_grace_period > 0`). This preserves `InGrace` status views and allows
    /// the owner to record an explicit late revocation before the record is deleted.
    /// When `revocation_grace_period == 0`, or when the delegation has already been
    /// revoked, cleanup is permitted as soon as `now >= expires_at`.
    ///
    /// # Errors
    /// - `ContractError::DelegationNotFound` if the delegation entry does not exist.
    /// - `ContractError::DelegationNotExpired` if the delegation has not yet expired
    ///   (`now < expires_at`), or if an unrevoked delegation is still within the
    ///   revocation grace window (`now <= expires_at + revocation_grace_period` when
    ///   `revocation_grace_period > 0`).
    pub fn cleanup_expired(
        e: Env,
        owner: Address,
        delegate: Address,
        delegation_type: DelegationType,
    ) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);

        let key = DataKey::Delegation(owner.clone(), delegate.clone(), delegation_type.clone());
        let d: Delegation = Self::load_delegation(&e, &key)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::DelegationNotFound));

        let now = e.ledger().timestamp();
        if now < d.expires_at {
            panic_with_error!(&e, ContractError::DelegationNotExpired);
        }
        if !d.revoked {
            let grace = Self::revocation_grace_period(&e);
            if grace > 0 {
                let grace_end = d.expires_at.saturating_add(grace);
                if now <= grace_end {
                    panic_with_error!(&e, ContractError::DelegationNotExpired);
                }
            }
        }

        e.storage().persistent().remove(&key);
        Self::unindex_delegation(&e, &owner, &delegate, &delegation_type);

        e.events().publish(
            (Symbol::new(&e, "delegation_cleaned"), owner, delegate),
            delegation_type,
        );
    }

    /// Retrieve a stored delegation.
    pub fn get_delegation(
        e: Env,
        owner: Address,
        delegate: Address,
        delegation_type: DelegationType,
    ) -> Delegation {
        bump_instance_ttl(&e);
        let key = DataKey::Delegation(owner, delegate, delegation_type);
        let d: Delegation = Self::load_delegation(&e, &key)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::DelegationNotFound));
        nonce::bump_delegation_ttl(&e, &key, d.expires_at);
        d
    }

    /// Check whether a delegate is currently valid (not revoked, not expired).
    ///
    /// Delegations expire exactly at `expires_at`: the record is valid only
    /// while `e.ledger().timestamp() < expires_at`.
    ///
    /// # Expiry boundary and grace window
    /// - At `timestamp == expires_at` exactly, the delegation is already invalid.
    /// - Returns `false` when `e.ledger().timestamp() >= expires_at`.
    /// - The configurable `revocation_grace_period` affects audit status and
    ///   late-revocation eligibility only; it does **not** extend authority.
    pub fn is_valid_delegate(
        e: Env,
        owner: Address,
        delegate: Address,
        delegation_type: DelegationType,
    ) -> bool {
        bump_instance_ttl(&e);
        let key = DataKey::Delegation(owner, delegate, delegation_type);
        match Self::load_delegation(&e, &key) {
            Some(d) => {
                nonce::bump_delegation_ttl(&e, &key, d.expires_at);
                // Validity check: not revoked AND expires_at > current timestamp (strictly greater)
                !d.revoked && d.expires_at > e.ledger().timestamp()
            }
            None => false,
        }
    }

    /// Assert that the delegation identified by `(owner, delegate, delegation_type)`
    /// is currently active: not revoked and not expired.
    ///
    /// Panics with [`ContractError::DelegationNotFound`] when no delegation
    /// record exists for the key.
    /// Panics with [`ContractError::DelegationInactive`] when the delegation is
    /// revoked or expired.
    ///
    /// Use this as a pre-condition guard before executing any delegated action
    /// to guarantee the delegation is still valid at the time of execution.
    /// Centralising the check here prevents callers from accidentally skipping
    /// the revocation/expiry verification.
    pub fn check_delegation_active(
        e: Env,
        owner: Address,
        delegate: Address,
        delegation_type: DelegationType,
    ) {
        bump_instance_ttl(&e);
        let key = DataKey::Delegation(owner, delegate, delegation_type);
        let d: Delegation = Self::load_delegation(&e, &key)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::DelegationNotFound));
        nonce::bump_delegation_ttl(&e, &key, d.expires_at);
        Self::verify_delegation_active(&e, &d);
    }

    pub fn get_attestation_status(
        e: Env,
        attester: Address,
        subject: Address,
    ) -> AttestationStatus {
        bump_instance_ttl(&e);
        let key = DataKey::Delegation(attester, subject, DelegationType::Attestation);
        match Self::load_delegation(&e, &key) {
            Some(d) => {
                nonce::bump_delegation_ttl(&e, &key, d.expires_at);
                let now = e.ledger().timestamp();
                let grace = Self::revocation_grace_period(&e);
                match Self::delegation_status(&d, now, grace) {
                    DelegationStatus::Active => AttestationStatus::Active,
                    DelegationStatus::InGrace => AttestationStatus::InGrace,
                    DelegationStatus::Expired => AttestationStatus::Expired,
                    DelegationStatus::Revoked => AttestationStatus::Revoked,
                }
            }
            None => AttestationStatus::NotFound,
        }
    }

    /// Configure the post-expiry grace window for late revocation and `InGrace`
    /// status reporting. Only the admin may call. A value of `0` restores the
    /// legacy hard-cliff expiry with unlimited post-expiry revocation.
    ///
    /// When unset, the default grace window is [DEFAULT_REVOCATION_GRACE_PERIOD]
    /// (`300` seconds / 5 minutes).
    ///
    /// # Bounds
    /// `grace_seconds` must be at most [MAX_REVOCATION_GRACE_PERIOD] (7 days /
    /// 604 800 s).  Larger values are rejected with
    /// [`ContractError::ParameterOutOfBounds`] to prevent an unbounded window
    /// from keeping every expired delegation in `InGrace` status forever.
    ///
    /// # Events
    /// Emits a `grace_period_set` event with `(old_grace, new_grace)` as the
    /// data so indexers can track when the window changes.
    pub fn set_revocation_grace_period(e: Env, admin: Address, grace_seconds: u64) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        Self::require_admin(&e, &admin);
        if grace_seconds > MAX_REVOCATION_GRACE_PERIOD {
            panic_with_error!(&e, ContractError::ParameterOutOfBounds);
        }
        let old_grace = Self::revocation_grace_period(&e);
        e.storage()
            .instance()
            .set(&DataKey::RevocationGracePeriod, &grace_seconds);
        e.events().publish(
            (Symbol::new(&e, "grace_period_set"), admin),
            (old_grace, grace_seconds),
        );
    }

    /// Return the configured post-expiry grace window in seconds.
    ///
    /// Returns [DEFAULT_REVOCATION_GRACE_PERIOD] (`300`) when unset.
    /// Set to `0` to restore the legacy hard-cliff behaviour.
    pub fn get_revocation_grace_period(e: Env) -> u64 {
        bump_instance_ttl(&e);
        Self::revocation_grace_period(&e)
    }

    /// Return the current nonce for `identity`.  Relayers query this before
    /// building the off-chain payload.
    pub fn get_nonce(e: Env, identity: Address) -> u64 {
        bump_instance_ttl(&e);
        nonce::get_nonce(&e, &identity)
    }

    /// Invalidate a bounded range of nonces for compromised-key recovery.
    ///
    /// Advances nonce to `new_nonce`, invalidating all payloads signed with
    /// nonces in `[current_nonce, new_nonce)`.
    ///
    /// Security properties:
    /// - Only `identity` can invalidate its own nonce stream.
    /// - Nonce remains strictly monotonic (`new_nonce` must be greater).
    /// - Range size is capped to keep gas predictable.
    pub fn invalidate_nonce_range(e: Env, identity: Address, new_nonce: u64) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        identity.require_auth();
        let (from_nonce, to_nonce) =
            nonce::invalidate_nonce_range(&e, &identity, new_nonce, MAX_NONCE_INVALIDATION_SPAN);
        e.events().publish(
            (Symbol::new(&e, "nonce_invalidated"), identity),
            (from_nonce, to_nonce),
        );
    }

    // -----------------------------------------------------------------------
    // Verifier scheme registry (admin-controlled, post-quantum support)
    // -----------------------------------------------------------------------

    /// Register a verifier for a given signature scheme.
    ///
    /// Only the admin can register verifiers. Each scheme (Ed25519, Secp256r1,
    /// MLDSA44) is mapped to a verifier address. Registration emits a
    /// `verifier_registered` event for audit trail tracking.
    ///
    /// New verifiers can be registered at any time, enabling the contract to
    /// support additional cryptographic schemes after deployment. A scheme that
    /// already has a registered verifier can be re-registered with a new one
    /// (updating the mapping).
    ///
    /// # Arguments
    /// * `admin` - Must be the contract admin (checked via `require_auth()`)
    /// * `scheme` - The signature scheme tag (0=Ed25519, 1=Secp256r1, 2=MLDSA44)
    /// * `verifier_id` - Address of the verifier contract/module
    ///
    /// # Errors
    /// * `NotAdmin` - if `admin` is not the contract admin
    /// * `UnknownScheme` - if scheme is not a recognized value
    pub fn register_verifier(e: Env, admin: Address, scheme: u32, verifier_id: Address) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        admin.require_auth();

        // Check that only the admin can register verifiers
        let stored_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NotInitialized));
        if admin != stored_admin {
            panic_with_error!(&e, ContractError::NotAdmin);
        }

        // Validate scheme is known
        verifier::validate_scheme_registered(&e, scheme);

        // Register the verifier
        let key = DataKey::Verifier(scheme);
        e.storage().instance().set(&key, &verifier_id);

        // Emit audit event
        verifier::emit_verifier_registered(&e, scheme, &verifier_id, &admin);

        e.events().publish(
            (Symbol::new(&e, "verifier_registered"), scheme),
            verifier_id,
        );
    }

    /// Retrieve the registered verifier for a given signature scheme.
    ///
    /// Returns the address of the verifier contract/module for the scheme.
    /// If no verifier is registered for the scheme, returns `None`.
    ///
    /// Clients can use this to check scheme support before submitting
    /// delegated payloads.
    pub fn get_verifier(e: Env, scheme: u32) -> Option<Address> {
        bump_instance_ttl(&e);
        e.storage().instance().get(&DataKey::Verifier(scheme))
    }

    // -----------------------------------------------------------------------
    // Pausable pass-throughs
    // -----------------------------------------------------------------------

    pub fn pause(e: Env, caller: Address) -> Option<u64> {
        bump_instance_ttl(&e);
        pausable::pause(&e, &caller)
    }

    pub fn unpause(e: Env, caller: Address) -> Option<u64> {
        bump_instance_ttl(&e);
        pausable::unpause(&e, &caller)
    }

    pub fn is_paused(e: Env) -> bool {
        bump_instance_ttl(&e);
        pausable::is_paused(&e)
    }

    pub fn set_pause_signer(e: Env, admin: Address, signer: Address, enabled: bool) {
        bump_instance_ttl(&e);
        pausable::set_pause_signer(&e, &admin, &signer, enabled)
    }

    pub fn set_pause_threshold(e: Env, admin: Address, threshold: u32) {
        bump_instance_ttl(&e);
        pausable::set_pause_threshold(&e, &admin, threshold)
    }

    pub fn approve_pause_proposal(e: Env, signer: Address, proposal_id: u64) {
        bump_instance_ttl(&e);
        pausable::approve_pause_proposal(&e, &signer, proposal_id)
    }

    pub fn execute_pause_proposal(e: Env, proposal_id: u64) {
        bump_instance_ttl(&e);
        pausable::execute_pause_proposal(&e, proposal_id)
    }

    /// Read-only, structured view of an in-flight (or executed) pause proposal,
    /// for operator monitoring. Aggregates the four proposal storage entries
    /// (counter, action payload, per-signer approvals, approval count) into a
    /// single [`PauseProposalView`].
    ///
    /// Performs no `require_auth` and mutates nothing — safe to expose publicly.
    ///
    /// `signers` is the candidate set used to resolve `approved_by`; pass the
    /// addresses you want checked (Soroban storage cannot enumerate keys). The
    /// `action`, `approvals`, and `executed` fields are independent of it.
    pub fn get_pause_proposal_state(
        e: Env,
        proposal_id: u64,
        signers: Vec<Address>,
    ) -> PauseProposalView {
        bump_instance_ttl(&e);
        pausable::get_pause_proposal_state(&e, proposal_id, &signers)
    }

    /// Compatibility shim: resolve a proposal that was recorded under a
    /// counter-based ID (issued before the hash-derivation migration).
    ///
    /// Returns the raw action value (`1` = Pause, `2` = Unpause) if the
    /// proposal is still in storage, or `ContractError::ProposalNotFound`
    /// if no proposal exists under that ID. Does **not** panic.
    ///
    /// New code should use [`get_pause_proposal_state`] with a hash-derived ID
    /// instead. This entry point exists solely for backward compatibility with
    /// clients that persisted counter-based IDs before the migration.
    pub fn get_proposal_by_legacy_id(e: Env, legacy_id: u64) -> u32 {
        bump_instance_ttl(&e);
        pausable::get_proposal_by_legacy_id(&e, legacy_id)
            .unwrap_or_else(|err| panic_with_error!(&e, err))
    }

    // -----------------------------------------------------------------------
    // Private helpers
    // -----------------------------------------------------------------------

    /// Enforce expiry boundary constraints for delegation creation.
    ///
    /// # Constraints
    ///
    /// All delegations must satisfy: `now < expires_at ≤ now + MAX_DELEGATION_DURATION`.
    ///
    /// ## Lower Bound (Strict >)
    /// Rejects `expires_at <= now`, preventing:
    /// - Already-expired delegations
    /// - Zero-duration delegations
    /// - Re-activation of time-traveled expirations
    ///
    /// Error on violation: `ContractError::ExpiryInPast` (#500).
    ///
    /// ### Boundary Test Cases
    /// - `expires_at = now - 1` → REJECT (in past)
    /// - `expires_at = now` → REJECT (exact equality)
    /// - `expires_at = now + 1` → ACCEPT (strict >)
    ///
    /// ## Upper Bound (Saturating +)
    /// Rejects `expires_at > now + MAX_DELEGATION_DURATION`, where
    /// `MAX_DELEGATION_DURATION = 365 * 24 * 60 * 60 ≈ 31,536,000 seconds`.
    ///
    /// Prevents effectively indefinite delegations like `u64::MAX`.
    ///
    /// Error on violation: `ContractError::DelegationExpiryTooLong` (#503).
    ///
    /// ### Boundary Test Cases
    /// - `expires_at = now + MAX_DELEGATION_DURATION` → ACCEPT (saturating boundary)
    /// - `expires_at = now + MAX_DELEGATION_DURATION + 1` → REJECT (over max)
    /// - `expires_at = u64::MAX` → REJECT (far exceeds max)
    ///
    /// ## Monotonic Ledger Safety
    /// The ledger timestamp is captured once at function entry via `e.ledger().timestamp()`.
    /// All downstream callers get the same snapshot, so:
    /// - No code path can drift via mid-call ledger advances.
    /// - Validation result is deterministic even if ledger advances afterward.
    ///
    /// This harness validates this property with sequences of advancing ledger
    /// timestamps and verifies the rejection set remains stable.
    /// Load a delegation from storage.
    ///
    /// Returns `Some(Delegation)` if the entry exists, `None` if absent.
    ///
    /// ## Legacy entries (v1 → v2 migration)
    /// [`LegacyDelegation`] documents the pre-v2 on-disk layout. Entries written
    /// before `revoked_at` and `scheme` were added are decoded as
    /// `LegacyDelegation`, upgraded with `revoked_at = 0` and `scheme = 0`, and
    /// re-saved in the current `Delegation` layout so subsequent reads take the
    /// fast path.
    fn load_delegation(e: &Env, key: &DataKey) -> Option<Delegation> {
        let raw: Val = e.storage().persistent().get::<_, Val>(key)?;
        if let Ok(d) = Delegation::try_from_val(e, &raw) {
            return Some(d);
        }
        let legacy: LegacyDelegation = LegacyDelegation::try_from_val(e, &raw)
            .unwrap_or_else(|_| panic!("delegation record has unrecognised layout"));
        let upgraded = Delegation {
            owner: legacy.owner,
            delegate: legacy.delegate,
            delegation_type: legacy.delegation_type,
            expires_at: legacy.expires_at,
            revoked: legacy.revoked,
            revoked_at: 0,
            scheme: 0,
        };
        e.storage().persistent().set(key, &upgraded);
        nonce::bump_delegation_ttl(e, key, upgraded.expires_at);
        Some(upgraded)
    }

    fn validate_delegation_expiry(e: &Env, expires_at: u64) {
        let now = e.ledger().timestamp();
        // Lower bound check: expires_at must be STRICTLY GREATER than now (not equal)
        if expires_at <= now {
            panic_with_error!(e, ContractError::ExpiryInPast);
        }

        // Upper bound check: expires_at must not exceed now + MAX_DELEGATION_DURATION
        // Using saturating_add prevents overflow and simplifies comparison
        let max_expires_at = now.saturating_add(MAX_DELEGATION_DURATION);
        if expires_at > max_expires_at {
            panic_with_error!(e, ContractError::DelegationExpiryTooLong);
        }
    }

    fn store_delegation(
        e: &Env,
        owner: Address,
        delegate: Address,
        delegation_type: DelegationType,
        expires_at: u64,
        _scheme: u32,
    ) -> Delegation {
        let key = DataKey::Delegation(owner.clone(), delegate.clone(), delegation_type.clone());
        let d = Delegation {
            owner: owner.clone(),
            delegate: delegate.clone(),
            delegation_type: delegation_type.clone(),
            expires_at,
            revoked: false,
            revoked_at: 0,
            scheme,
        };
        Self::index_delegation(e, &owner, &delegate, &delegation_type, expires_at);
        e.storage().persistent().set(&key, &d);
        nonce::bump_delegation_ttl(e, &key, expires_at);
        // Bump nonce TTL to at least cover this delegation's lifetime.
        let nonce_key = DataKey::Nonce(owner.clone());
        nonce::bump_nonce_ttl(e, &nonce_key, expires_at);
        e.events()
            .publish((Symbol::new(e, "delegation_created"),), d.clone());
        d
    }

    /// Insert `(delegate, delegation_type)` into the owner's dense index if it
    /// is not already present, enforcing [`MAX_DELEGATIONS_PER_OWNER`].
    ///
    /// Re-delegating an existing key (including after revocation) finds the
    /// existing slot and only refreshes its TTL, so no duplicate is created.
    fn index_delegation(
        e: &Env,
        owner: &Address,
        delegate: &Address,
        delegation_type: &DelegationType,
        expires_at: u64,
    ) {
        let count_key = DataKey::OwnerDelegationCount(owner.clone());
        let count: u32 = e.storage().persistent().get(&count_key).unwrap_or(0);

        if let Some(idx) =
            Self::find_owner_delegation_index(e, owner, delegate, delegation_type, count)
        {
            let entry_key = DataKey::OwnerDelegationAt(owner.clone(), idx);
            nonce::bump_owner_delegation_index_ttl(e, &entry_key, expires_at);
            nonce::bump_owner_delegation_index_ttl(e, &count_key, expires_at);
            return;
        }

        if count >= MAX_DELEGATIONS_PER_OWNER {
            panic_with_error!(e, ContractError::StorageCapReached);
        }

        let entry_key = DataKey::OwnerDelegationAt(owner.clone(), count);
        e.storage()
            .persistent()
            .set(&entry_key, &(delegate.clone(), delegation_type.clone()));
        let new_count = count
            .checked_add(1)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::Overflow));
        e.storage().persistent().set(&count_key, &new_count);
        nonce::bump_owner_delegation_index_ttl(e, &entry_key, expires_at);
        nonce::bump_owner_delegation_index_ttl(e, &count_key, expires_at);
    }

    /// Remove `(delegate, delegation_type)` from the owner's dense index using
    /// swap-and-pop, keeping the index contiguous.
    ///
    /// Records created before the index existed have no slot; removal is a
    /// no-op for them so cleanup still succeeds.
    fn unindex_delegation(
        e: &Env,
        owner: &Address,
        delegate: &Address,
        delegation_type: &DelegationType,
    ) {
        let count_key = DataKey::OwnerDelegationCount(owner.clone());
        let count: u32 = e.storage().persistent().get(&count_key).unwrap_or(0);
        if count == 0 {
            return;
        }

        let idx = match Self::find_owner_delegation_index(
            e,
            owner,
            delegate,
            delegation_type,
            count,
        ) {
            Some(idx) => idx,
            None => return,
        };

        let last_idx = count - 1;
        if idx != last_idx {
            let last_key = DataKey::OwnerDelegationAt(owner.clone(), last_idx);
            if let Some(last) = e
                .storage()
                .persistent()
                .get::<_, (Address, DelegationType)>(&last_key)
            {
                let idx_key = DataKey::OwnerDelegationAt(owner.clone(), idx);
                e.storage().persistent().set(&idx_key, &last);
                let moved_expiry = Self::owner_entry_expiry(e, owner, &last);
                nonce::bump_owner_delegation_index_ttl(e, &idx_key, moved_expiry);
            }
            e.storage().persistent().remove(&last_key);
        } else {
            let idx_key = DataKey::OwnerDelegationAt(owner.clone(), idx);
            e.storage().persistent().remove(&idx_key);
        }

        let new_count = count - 1;
        if new_count == 0 {
            e.storage().persistent().remove(&count_key);
        } else {
            e.storage().persistent().set(&count_key, &new_count);
            nonce::bump_owner_delegation_index_ttl(e, &count_key, 0);
        }
    }

    /// Scan the dense owner index for `(delegate, delegation_type)`.
    fn find_owner_delegation_index(
        e: &Env,
        owner: &Address,
        delegate: &Address,
        delegation_type: &DelegationType,
        count: u32,
    ) -> Option<u32> {
        let mut idx = 0;
        while idx < count {
            let key = DataKey::OwnerDelegationAt(owner.clone(), idx);
            if let Some((d, t)) = e
                .storage()
                .persistent()
                .get::<_, (Address, DelegationType)>(&key)
            {
                if d == *delegate && t == *delegation_type {
                    return Some(idx);
                }
            }
            idx += 1;
        }
        None
    }

    /// Return the expiry of the delegation referenced by an index entry, or
    /// `0` if the record is missing.
    fn owner_entry_expiry(e: &Env, owner: &Address, entry: &(Address, DelegationType)) -> u64 {
        let key = DataKey::Delegation(owner.clone(), entry.0.clone(), entry.1.clone());
        match Self::load_delegation(e, &key) {
            Some(d) => d.expires_at,
            None => 0,
        }
    }

    fn mark_delegation_revoked(
        e: &Env,
        owner: Address,
        delegate: Address,
        delegation_type: DelegationType,
        _kind: &'static str,
    ) {
        let key = DataKey::Delegation(owner.clone(), delegate.clone(), delegation_type.clone());
        let mut d: Delegation = Self::load_delegation(e, &key)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::DelegationNotFound));

        if d.revoked {
            panic_with_error!(e, ContractError::AlreadyRevoked);
        }

        let now = e.ledger().timestamp();
        Self::require_revocation_allowed(e, &d, now);

        d.revoked = true;
        d.revoked_at = now;
        e.storage().persistent().set(&key, &d);
        nonce::bump_delegation_ttl(e, &key, d.expires_at);
        e.events()
            .publish((Symbol::new(e, "delegation_revoked"),), d);
    }

    fn require_admin(e: &Env, admin: &Address) {
        credence_errors::require_admin!(e, admin, DataKey::Admin);
    }

    fn revocation_grace_period(e: &Env) -> u64 {
        e.storage()
            .instance()
            .get(&DataKey::RevocationGracePeriod)
            .unwrap_or(DEFAULT_REVOCATION_GRACE_PERIOD)
    }

    /// Derive the audit lifecycle status for a delegation at `now`.
    fn delegation_status(d: &Delegation, now: u64, grace: u64) -> DelegationStatus {
        if d.revoked {
            return DelegationStatus::Revoked;
        }
        if now < d.expires_at {
            return DelegationStatus::Active;
        }
        if grace > 0 {
            let grace_end = d.expires_at.saturating_add(grace);
            if now <= grace_end {
                return DelegationStatus::InGrace;
            }
        }
        DelegationStatus::Expired
    }

    /// Enforce post-expiry revocation bounds when a grace window is configured.
    fn require_revocation_allowed(e: &Env, d: &Delegation, now: u64) {
        if now < d.expires_at {
            return;
        }
        let grace = Self::revocation_grace_period(e);
        if grace == 0 {
            return;
        }
        let grace_end = d.expires_at.saturating_add(grace);
        if now > grace_end {
            panic_with_error!(e, ContractError::RevocationGraceExpired);
        }
    }

    /// Assert that `delegation` is currently active (not revoked, not expired).
    ///
    /// # Threat being mitigated
    ///
    /// Without this guard a caller could present a delegation that has already
    /// expired or been explicitly revoked and still have it accepted as valid
    /// authority. An attacker who obtains a leaked delegation record could:
    ///
    /// 1. Use an expired delegation long after the owner intended it to stop
    ///    being valid.
    /// 2. Continue using a delegation after the owner revoked it (e.g. after a
    ///    key compromise).
    ///
    /// By calling `verify_delegation_active` at every authorisation point,
    /// enforcement is centralised in a single place rather than scattered across
    /// callers, reducing the risk of a missed check.
    ///
    /// # Errors
    /// * [`ContractError::DelegationInactive`] if `delegation.revoked == true`
    ///   **or** if `delegation.expires_at <= now`.
    ///
    /// The caller receives a single typed error regardless of whether the
    /// delegation is expired or revoked so that error-handling paths remain
    /// simple while still surfacing a wire-stable code for monitoring.
    fn verify_delegation_active(e: &Env, delegation: &Delegation) {
        let now = e.ledger().timestamp();
        if delegation.revoked || delegation.expires_at <= now {
            panic_with_error!(e, ContractError::DelegationInactive);
        }
    }
}

#[contractimpl]
impl Governable for CredenceDelegation {
    fn get_admin(e: Env) -> Address {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NotInitialized))
    }

    fn set_admin(e: Env, new_admin: Address) {
        let current_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NotInitialized));
        Self::propose_admin(e, current_admin, new_admin);
    }
}

#[cfg(test)]
mod test;

#[cfg(test)]
mod test_admin_transfer;

#[cfg(test)]
mod test_pausable;

#[cfg(test)]
mod test_pausable_failure_boundaries;

#[cfg(test)]
mod test_pause_snapshots;

#[cfg(test)]
mod test_pause_signer_invariant;

#[cfg(test)]
mod test_proposal_id_derivation;

#[cfg(test)]
mod test_owner_index;

#[cfg(test)]
mod test_delegation_ttl;

#[cfg(test)]
mod test_domain_separation;

#[cfg(test)]
mod test_domain_boundaries;

#[cfg(test)]
mod test_pause_proposal_view;

#[cfg(test)]
mod test_expiry_boundary;

#[cfg(test)]
mod test_verifier_dispatch;

#[cfg(test)]
mod test_auth;

#[cfg(test)]
mod test_require_matching_contract_id;

#[cfg(test)]
mod test_operator_epoch_guard;

#[cfg(test)]
mod test_boundary_recovery;

#[cfg(test)]
mod test_nonce_replay;

#[cfg(test)]
mod test_payload_staleness;

#[cfg(test)]
mod test_events_schema;

#[cfg(test)]
mod test_summary;
mod test_budget_helper;

#[cfg(test)]
mod test_budget_ceilings;

#[cfg(test)]
mod test_verifier;

#[cfg(test)]
mod test_lease_signature;

#[cfg(test)]
mod test_verify_delegation_active;
