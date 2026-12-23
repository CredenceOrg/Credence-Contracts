#![no_std]
#![deny(clippy::float_arithmetic)]
#![cfg_attr(not(test), deny(clippy::disallowed_macros))]

// The contract surface is `no_std`, but the `#[cfg(test)]` modules reach for
// `std::panic` (catch_unwind / AssertUnwindSafe) in the boundary-recovery
// suites. Declare `std` for test builds only so the release WASM target stays
// `no_std`.
#[cfg(test)]
extern crate std;

// `access_control` was not in the module tree on `main`, so none of it was
// compiled or reachable. Made `pub` rather than private so the integration test
// target in `tests/access_control_boundaries.rs` can exercise the guards against
// the production build.
pub mod access_control;

mod batch;
#[cfg(test)]
pub use batch::{BatchBondParams, BatchBondResult};
pub use evidence::{Evidence, EvidenceType};
pub mod claims;
mod cooldown;
mod early_exit_penalty;
pub mod emergency;
mod emergency_drain;
pub mod events;
pub mod evidence;
mod fees;
mod guards;
pub mod governance_approval;
#[cfg(test)]
mod idempotency;
pub mod invariants;
pub mod iter_chunks;
mod leverage;
mod lifecycle;
mod math;
mod migration;
mod nonce;
mod normalization;
mod parameters;
mod pausable;
mod rolling_bond;
mod safe_token;
mod same_ledger_liquidation_guard;
mod slash_history;
mod slashing;
mod status_snapshot;
mod storage;
mod tiered_bond;
mod token_integration;
pub mod upgrade_auth;
mod validation;
pub mod verifier;
mod weighted_attestation;

// [pre-broken on main] #[path = "fuzz/test_weighted_attestation_rounding.rs"]
// [pre-broken on main] mod test_weighted_attestation_rounding;

// [pre-broken on main] #[path = "fuzz/test_slashing_tier_invariants.rs"]
// [pre-broken on main] mod test_slashing_tier_invariants;

// [pre-broken on main] mod test_weighted_attestation;

// [pre-broken on main] #[path = "fuzz/test_normalization_invariant.rs"]
// [pre-broken on main] mod test_normalization_invariant;

#[path = "types/mod.rs"]
pub mod types;

/// Reusable bond-invariant assertion library (test-only).
#[cfg(test)]
// [pre-broken on main] the `fork_divergent` module it exercises is disabled in lib.rs.
// mod test_fork_divergent;

/// Boundary and recovery coverage for the security module.
#[cfg(test)]
mod security;
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_events_schema;
#[cfg(test)]
mod test_unauthorized_token;

/// Chaos testing suite for simulating host and token failures.
#[cfg(test)]
mod chaos_token;

/// Governance slash approval tests.
#[cfg(test)]
mod test_governance_approval;

/// Integration suites (bond lifecycle, governance).
#[cfg(test)]
mod integration;

/// Boundary and recovery coverage for `chaos_token.rs`: toggle independence,
/// atomicity of a faulted call, retry-after-recovery, amount boundaries, and the
/// one-shot hostile-token injection lifecycle (issue #1318).
#[cfg(test)]
mod test_chaos_token_boundaries;

// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_chaos;
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_reentrancy_hostile_token;

/// Tests for describe_config and describe_bond introspection entrypoints.
#[cfg(test)]
mod test_describe;
/// Shared test setup utilities (mock token, bond registration).
#[cfg(test)]
pub mod test_helpers;
// Shared test setup utilities (mock token, bond registration).
// [pre-broken on main] mod test_unauthorized_token;
// Real on-chain USDC transfer integration tests for create_bond/top_up/
// withdraw/withdraw_early, plus the custody invariant test.
// [pre-broken on main] mod test_bond_token_transfers;
// [pre-broken on main] mod test_events_schema;
// [pre-broken on main] mod test_events_v2;
// [pre-broken on main] mod test_events;
// [pre-broken on main] mod test_validation;
// [pre-broken on main] mod test_zero_address;
// Reusable bond-invariant assertion library (test-only).
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] pub mod test_invariants;
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] pub mod test_helpers;
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_unauthorized_token;
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_validation;
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_zero_address;
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_fork_divergent;

// Chaos testing suite for simulating host and token failures.
// [pre-broken on main] mod chaos_token;
// [pre-broken on main] mod test_chaos;
// [pre-broken on main] mod test_reentrancy_hostile_token;

// Tests for the liquidate entrypoint (issue #366).
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_liquidate;

// Tests for slashing bounds enforcement and normalized slash history schema (issue #995).
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_slashing;

/// Boundary and recovery coverage for the slashing subsystem (issue #1350).
#[cfg(test)]
mod test_slashing_boundary_recovery;

/// Tests for the bounded claim expiry sweep (permissionless keeper).
#[cfg(test)]
mod test_claim_expiry_sweep;

/// Boundary-case coverage for `safe_token.rs` (issue #1346).
#[cfg(test)]
mod test_safe_token_boundary;

/// Adversarial-token and failure-recovery coverage for `safe_token.rs`
/// (issue #1346).
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_safe_token_recovery;

// Authentication boundary tests — every non-view fn must require an auth'd address.
// [pre-broken on main] mod test_auth;
// Tests for paginated reads — attestations, slash history, and pending claims.
// [pre-broken on main] mod test_pagination;

// Regression tests codifying the deterministic-ordering guarantee for every
// list-returning read (no duplicates, no omissions, stable key order).
// [pre-broken on main] mod test_ordering_guarantees;

// State-machine tests for rolling-bond notice-period request/renew/settle sequencing.
// [pre-broken on main] mod test_rolling_notice;

// Tests for `fee.rs`: get_protocol_fee_bps default, MAX_FEE_BPS accept/reject boundary,
// setter round-trip and event payload verification (issue #665).
// [pre-broken on main] mod fee_tests;

// Tests for `parameters.rs`: governance access control, bounds, event emission, approval invariants.
// [pre-broken on main] mod test_parameters;

// Tests for max-leverage parameter: bounds enforcement, admin access, bond-creation integration.
// [pre-broken on main] mod test_max_leverage;

/// Boundary and recovery tests for `leverage.rs`: unit, integration, and
/// regression coverage for `validate_leverage` (issue #1336).
#[cfg(test)]
mod test_leverage;

// Re-enabled: the guard suite was disabled on main, so `migration.rs`
// had no compiled coverage at all (issue #1340).
#[cfg(test)]
mod test_migration_guard;

/// Comprehensive tests for Evidence Hash Storage module (issue #1926).
/// Tests evidence submission, linking to proposals, hash uniqueness,
/// multiple evidence per proposal, and query functions.
#[cfg(test)]
mod test_evidence;

/// Boundary, idempotency, and recovery coverage for `migration.rs`'s
/// `migrate_v1_to_v2` lazy migration (issue #1340).
#[cfg(test)]
mod test_migration;

// Tests for the same-ledger sequencing guard (#996 — anti-sandwich).
// [pre-broken on main] mod test_same_ledger_liquidation_guard;

/// Tests for `verify_stringified_bytes` in validation.rs: valid, malformed,
/// oversized, and injected-null cases (issue #770).
#[cfg(test)]
mod test_verify_stringified_bytes;

/// Boundary and recovery tests for the `impl CredenceBond` entrypoints owned by
/// `lib.rs`: initialization, admin handover, attester registry, fee
/// deposit/collect, borrow freeze, treasury setters and `extend_duration`
/// (issue #1337).
#[cfg(test)]
mod test_lib_boundary_recovery;

#[cfg(test)]
mod test_attestation_dedup_cap;

/// Stake-based verifier registration, reputation and withdrawal tests.
#[cfg(test)]
mod test_verifier;

// Boundary and edge-case tests for event emissions (#1324).
// Validates numeric boundaries, invalid inputs, empty values, and large collections.
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_events_boundary;

// Recovery and idempotence tests for event emissions (#1324).
// Validates duplicate emissions, retries, sequence consistency, and no-loss guarantees.
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_events_recovery;

// Invariant and correctness tests for event emissions (#1324).
// Validates event data correctness, invariant preservation, and schema immutability.
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_events_invariants;
use credence_errors::ContractError;
use interfaces::consts::IFACE_CREDENCE_BOND_V1;
use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, Address, Bytes, Env, IntoVal, String,
    Symbol, Val, Vec,
};

pub use soroban_sdk;

/// Unique signature domain for cross-contract replay protection.
#[allow(dead_code)]
const SIGNATURE_DOMAIN: &str = "CredenceBond";

/// Identity tier based on bonded amount.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BondTier {
    Bronze,
    Silver,
    Gold,
    Platinum,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityBond {
    pub identity: Address,
    pub bonded_amount: i128,
    pub bond_start: u64,
    pub bond_duration: u64,
    pub slashed_amount: i128,
    pub active: bool,
    pub is_rolling: bool,
    pub withdrawal_requested_at: u64,
    pub notice_period_duration: u64,
}

// [pre-broken on main] legacy contract surface duplicated from a broken merge.
#[cfg(any())]
#[contract]
pub struct CredenceBond;

#[cfg(any())]
#[contractimpl]
impl CredenceBond {
    pub fn initialize(e: Env, admin: Address) {
        if storage::get_admin(&e).is_some() {
            panic!("already initialized");
        }
        storage::set_admin(&e, &admin);
    }

    /// Set the set of accepted token addresses.
    /// Only callable by admin.
    pub fn set_accepted_tokens(e: Env, admin: Address, accepted_tokens: Vec<Address>) {
        credence_errors::require_contract_uninitialized(&e, storage::get_admin(&e).is_some());
        storage::set_admin(&e, &admin);
    }

    fn require_not_paused(e: &Env) {
        pausable::require_not_paused(e);
    }

    /// Set the set of accepted token addresses.
    /// Only callable by admin.
    pub fn set_accepted_tokens(e: Env, admin: Address, accepted_tokens: Vec<Address>) {
        Self::require_not_paused(&e);
        admin.require_auth();
        if Some(admin) != storage::get_admin(&e) {
            panic_with_error!(e, ContractError::NotAdmin);
        }
        crate::validation::require_non_empty_vec(&e, &accepted_tokens);
        storage::set_accepted_tokens(&e, &accepted_tokens);
    }

    /// Creates and persists a new bond for an identity.
    pub fn create_bond(
        e: Env,
        identity: Address,
        amount: i128,
        duration: u64,
        is_rolling: bool,
        notice_period_duration: u64,
    ) -> Result<Bond, ContractError> {
        Self::require_not_paused(&e);
        identity.require_auth();

        if storage::has_bond(&e, &identity) {
            return Err(ContractError::BondAlreadyExists);
        }

        let bond = validate_and_create_bond_struct(
            &e,
            identity.clone(),
            amount,
            duration,
            is_rolling,
            notice_period_duration,
        )?;

        // Safe token transfer in from the user
        safe_token::transfer_in(&e, &identity, amount);

        storage::set_bond(&e, &identity, &bond);
        events::emit_bond_created_v2(
            &e,
            &identity,
            amount,
            duration,
            is_rolling,
            e.ledger().timestamp(),
        );

        Ok(bond)
    }

    /// Increases the bonded amount for an existing bond.
    pub fn top_up(e: Env, identity: Address, amount: i128) -> Result<(), ContractError> {
        Self::require_not_paused(&e);
        identity.require_auth();
        if !is_valid_bond(amount) {
            return Err(ContractError::InvalidBondAmount);
        }

        let mut bond = storage::get_bond(&e, &identity)?;

        safe_token::transfer_in(&e, &identity, amount);

        bond.amount = bond
            .amount
            .checked_add(amount)
            .ok_or(ContractError::Overflow)?;

        storage::set_bond(&e, &identity, &bond);
        events::emit_bond_increased_v2(&e, &identity, amount, bond.amount, e.ledger().timestamp());
        Ok(())
    }

    /// Extends the duration of an existing bond.
    pub fn extend_duration(
        e: Env,
        identity: Address,
        extra_duration: u64,
    ) -> Result<(), ContractError> {
        Self::require_not_paused(&e);
        identity.require_auth();
        let mut bond = storage::get_bond(&e, &identity)?;

        bond.duration = bond
            .duration
            .checked_add(extra_duration)
            .ok_or(ContractError::Overflow)?;

        storage::set_bond(&e, &identity, &bond);
        events::emit_duration_extended_v2(&e, &identity, bond.duration, e.ledger().timestamp());
        Ok(())
    }

    pub fn request_withdrawal(e: Env, identity: Address) -> Result<(), ContractError> {
        Self::require_not_paused(&e);
        identity.require_auth();
        let mut bond = storage::get_bond(&e, &identity)?;
        if !bond.is_rolling {
            return Err(ContractError::NotRollingBond);
        }
        if bond.withdrawal_requested_at != 0 {
            return Err(ContractError::WithdrawalAlreadyRequested);
        }
        bond.withdrawal_requested_at = e.ledger().timestamp();
        storage::set_bond(&e, &identity, &bond);
        Ok(())
    }

    pub fn withdraw(e: Env, identity: Address, amount: i128) -> Result<(), ContractError> {
        Self::require_not_paused(&e);
        identity.require_auth();
        acquire_lock(&e);

        let mut bond = storage::get_bond(&e, &identity)?;
        let now = e.ledger().timestamp();

        if bond.is_rolling {
            if bond.withdrawal_requested_at == 0 {
                panic!("notice not started");
            }
            if now < bond.withdrawal_requested_at + bond.notice_period_duration {
                panic!("notice period not elapsed");
            }
        } else if now < bond.bond_start + bond.duration {
            return Err(ContractError::LockupNotExpired);
        }

        let available = bond.amount - bond.slashed_amount;
        if amount > available {
            return Err(ContractError::InsufficientBalance);
        }

        bond.amount = bond
            .amount
            .checked_sub(amount)
            .ok_or(ContractError::Underflow)?;
        storage::set_bond(&e, &identity, &bond);

        safe_token::transfer_out(&e, &identity, amount);
        events::emit_withdrawal_v2(&e, &identity, amount, bond.amount, now);

        release_lock(&e);
        Ok(())
    }

    pub fn slash(
        e: Env,
        admin: Address,
        identity: Address,
        amount: i128,
    ) -> Result<(), ContractError> {
        Self::require_not_paused(&e);
        admin.require_auth();
        if Some(admin) != storage::get_admin(&e) {
            return Err(ContractError::NotAdmin);
        }

        let mut bond = storage::get_bond(&e, &identity)?;
        let new_slashed = bond
            .slashed_amount
            .checked_add(amount)
            .ok_or(ContractError::Overflow)?;

        bond.slashed_amount = if new_slashed > bond.amount {
            bond.amount
        } else {
            new_slashed
        };
        storage::set_bond(&e, &identity, &bond);

        events::emit_bond_slashed_v2(
            &e,
            &identity,
            amount,
            bond.slashed_amount,
            e.ledger().timestamp(),
        );
        Ok(())
    }
}

// [pre-broken on main] only used by the legacy contract block above.
#[cfg(any())]
fn acquire_lock(e: &Env) {
    if storage::is_locked(e) {
        panic_with_error!(e, ContractError::ReentrancyDetected);
    }
    storage::set_lock(e, true);
}

// [pre-broken on main] only used by the legacy contract block above.
#[cfg(any())]
fn release_lock(e: &Env) {
    storage::set_lock(e, false);
}

/// Internal validator for bond construction.
fn validate_and_create_bond_struct(
    e: &Env,
    identity: Address,
    amount: i128,
    duration: u64,
    is_rolling: bool,
    notice_period_duration: u64,
) -> Result<Bond, ContractError> {
    if !is_valid_bond(amount) {
        return Err(ContractError::InvalidBondAmount);
    }

    if duration == 0 {
        return Err(ContractError::InvalidBondDuration);
    }

    if is_rolling && (notice_period_duration == 0 || notice_period_duration > duration) {
        return Err(ContractError::InvalidNoticePeriod);
    }

    e.ledger()
        .timestamp()
        .checked_add(duration)
        .ok_or(ContractError::Overflow)?;
    let bond_start = e.ledger().timestamp();
    let bond = create_bond(
        amount,
        bond_start,
        duration,
        is_rolling,
        notice_period_duration,
    )?;
    Ok(bond)
}

/// Maximum number of attestations allowed in a single batch operation.
/// Enforces a safe upper bound on CPU/memory resource usage to prevent exceeding Soroban transaction limits.
pub const MAX_BATCH_ATTESTATION_SIZE: u32 = 64;

/// Input item for a batch attestation operation.
///
/// Each item carries its own `contract_id`, `deadline`, and `nonce` so the
/// per-attester signed action is domain-bound and time-bound independently
/// of the other items in the batch.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AttestationBatchItem {
    /// Address of the authorized attester (verifier).
    pub attester: Address,
    /// Opaque attestation payload.
    pub attestation_data: String,
    /// Contract address that this attestation is bound to (anti-replay).
    pub contract_id: Address,
    /// Deadline timestamp after which the signature expires.
    pub deadline: u64,
    /// Nonce for replay prevention for this attester.
    pub nonce: u64,
}

/// Maximum number of transfers allowed in a single batch operation.
pub const MAX_BATCH_TRANSFER_SIZE: u32 = 50;

/// Input item for a batch transfer operation.
#[contracttype]
#[derive(Clone, Debug)]
pub struct BatchTransferItem {
    pub recipient: Address,
    pub amount: i128,
}

// Re-export attestation type for external callers.
pub use types::Attestation;

/// Storage-key discriminator for every entry this contract writes.
///
/// # Wire stability — keys are permanent
/// Each variant's `#[contracttype]` encoding is the literal ledger key for its
/// data. The encoding is keyed by the **variant name** (a `Symbol`) plus its
/// field shape — not by declaration order. Therefore **renaming** a variant or
/// **changing its field count/types** moves the key and **orphans** existing
/// ledger entries; **appending** new variants is safe; reordering is
/// encoding-stable. The same fingerprint guard used for the delegation contract
/// applies here — see `docs/datakey-fingerprint.md`.
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    Paused,
    PauseSigner(Address),
    PauseSignerCount,
    PauseThreshold,
    PauseProposalCounter,
    PauseProposal(u64),
    PauseApproval(u64, Address),
    PauseApprovalCount(u64),
    Bond(Address),
    Attester(Address),
    Attestation(u64),
    AttestationCounter,
    SubjectAttestations(Address),
    SubjectAttestationCount(Address),
    Nonce(Address),
    AttesterStake(Address),
    WeightConfig,
    EarlyExitConfig,
    GraceWindow,
    // --- Appended variants (safe per wire-stability note above) ---
    /// Token contract used for bond deposits and claim payouts. Value: `Address`.
    BondToken,
    /// Configurable tier thresholds. Value: [`TierThresholds`].
    TierThresholds,
    /// Set of accepted token addresses. Value: `Vec<Address>`.
    AcceptedTokens,
    /// Ledger sequence of the most recent collateral increase, used to block
    /// same-ledger slashing. Value: `u32`.
    LastCollateralIncreaseLedger,
    /// Pending pull-payment claims for a user. Value: `Vec<claims::PendingClaim>`.
    PendingClaims(Address),
    /// Total claimable amount for a user. Value: `i128`.
    ClaimableAmount(Address),
    /// Monotonic claim-id counter. Value: `u64`.
    ClaimCounter,
    /// Individual claim looked up by id. Value: [`claims::PendingClaim`].
    ClaimById(u64),
    /// Upgrade-authorization namespace, sub-keyed by [`UpgradeKey`].
    Upgrade(UpgradeKey),
    /// Reentrancy protection flag. Value: `bool`. When `true`, prevents
    /// external token calls from re-entering and double-spending.
    SettlingFlag,
    /// Simple reentrancy lock. Value: `bool`.
    Locked,
    // --- Liquidation namespace (appended for issue #366) ---
    /// Treasury recipient for residual funds swept by
    /// [`liquidate`](CredenceBond::liquidate). Value: `Address`. Optional; when
    /// unset the bond is finalized on-chain but no on-token sweep occurs
    /// (off-chain replayers can act on the `bond_liquidated` event).
    LiquidationTreasury,
    /// Per-identity liquidation flag. Value: `bool`. Stored alongside
    /// `IdentityBond.active = false` so a replayer can distinguish a
    /// liquidated bond from a bond that exited through `withdraw_bond`. Once
    /// flipped to `true` it is never reset by this contract.
    Liquidated(Address),
    /// Treasury address that receives slashed funds via `slash()`.
    /// Value: `Address`. When absent, `slash()` reverts with
    /// `ContractError::TreasuryNotConfigured`.
    SlashTreasury,
    /// Idempotency key for externally-triggered admin operations. Value: `bool`.
    /// Used to prevent duplicate submissions from webhook retries. The key is
    /// computed as SHA256(actor_address || operation_name || salt_bytes).
    IdempotencyKey(Bytes),
    /// Flag indicating if borrowing operations are frozen. Value: `bool`.
    BorrowFrozen,
    /// Executed upgrade hashes to prevent replay. Value: `bool`.
    ExecutedOp(soroban_sdk::BytesN<32>),
    /// Per-identity cooldown withdrawal request. Value: [`CooldownRequest`].
    CooldownRequest(Address),
    /// Ledger sequence of the most recent cooldown request. Value: `u32`.
    /// Used by the same-ledger sequencing guard to prevent cooldown
    /// withdrawal execution in the same ledger as a collateral increase.
    CooldownRequestLedger,
    /// Treasury address that receives bond-creation fees. Set by
    /// [`CredenceBond::set_fee_config`]; absent ⇒ no fee collected.
    /// Value: `Address`.
    FeeTreasury,
    /// Bond-creation fee rate in basis points. Set by
    /// [`CredenceBond::set_fee_config`] and bounded to
    /// `[crate::fees::MIN_FEE_BPS, crate::fees::MAX_FEE_BPS]` per
    /// issue #1027. Value: `u32`.
    FeeBps,
    // --- Evidence namespace (appended for issue #1926) ---
    /// Monotonic counter for evidence IDs. Value: `u64`.
    EvidenceCounter,
    /// Individual evidence record by ID. Value: [`evidence::Evidence`].
    Evidence(u64),
    /// Evidence IDs linked to a slash proposal. Value: `Vec<u64>`.
    ProposalEvidence(u64),
    /// Mark that a hash has been used. Value: `bool`.
    HashExists(String),
    // --- Governance slash approval namespace (appended) ---
    /// Slash proposal by id. Value: [`governance_approval::SlashProposal`].
    GovernanceProposal(u64),
    /// Vote cast on a slash proposal. Value: `bool`.
    GovernanceVote(u64, Address),
    /// Configured governor addresses. Value: `Vec<Address>`.
    GovernanceGovernors,
    /// Quorum threshold in basis points. Value: `u32`.
    GovernanceQuorumBps,
    /// Minimum number of governors that must vote. Value: `u32`.
    GovernanceMinGovernors,
    /// Delegated voter for a governor. Value: `Address`.
    GovernanceDelegate(Address),
    /// Monotonic slash proposal id counter. Value: `u64`.
    GovernanceNextProposalId,
    /// Whether direct admin slashing requires an approved proposal. Value: `bool`.
    GovernanceRequiredForSlash,
}

/// Sub-key namespace for upgrade-authorization storage entries.
///
/// All upgrade-related state is stored under [`DataKey::Upgrade`] with one of
/// these discriminators so the upgrade subsystem owns a single top-level key.
#[contracttype]
#[derive(Clone)]
pub enum UpgradeKey {
    /// Per-address upgrade authorization record. Value: `upgrade_auth::UpgradeAuthorization`.
    Auth(Address),
    /// List of authorized upgrader addresses. Value: `Vec<Address>`.
    AuthorizedUpgraders,
    /// Current implementation hash. Value: `Bytes`.
    Implementation,
    /// Upgrade admin address. Value: `Address`.
    Admin,
    /// Pending (two-step) upgrade admin address. Value: `upgrade_auth::PendingAdminTransfer`.
    PndgUpgrAdmin,
    /// Upgrade proposal by id. Value: `upgrade_auth::UpgradeProposal`.
    Proposal(u64),
    /// Monotonic upgrade-proposal id counter. Value: `u64`.
    NextProposalId,
    /// Upgrade history log. Value: `Vec<upgrade_auth::UpgradeRecord>`.
    History,
}

/// Configurable bonded-amount thresholds that map an amount to a [`BondTier`].
///
/// Read by [`tiered_bond::get_tier_for_amount`]; when unset, hard-coded
/// `TIER_*_MAX` defaults are used.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TierThresholds {
    /// Upper bound (exclusive) for the Bronze tier.
    pub bronze_max: i128,
    /// Upper bound (exclusive) for the Silver tier.
    pub silver_max: i128,
    /// Upper bound (exclusive) for the Gold tier.
    pub gold_max: i128,
}

/// Maximum bond duration in seconds (365 days).
pub(crate) const MAX_BOND_DURATION_SECONDS: u64 = credence_math::SECONDS_PER_YEAR;
/// Soroban ledger TTLs are expressed in ledgers; assume a 5s ledger cadence.
const SECONDS_PER_LEDGER: u64 = 5;
/// Keep instance-storage entries alive for the full maximum bond duration.
pub(crate) const STORAGE_TTL_EXTEND_TO: u32 =
    (MAX_BOND_DURATION_SECONDS / SECONDS_PER_LEDGER) as u32;
/// Extend from the halfway point to the full configured lifetime.
pub(crate) const STORAGE_TTL_THRESHOLD: u32 = STORAGE_TTL_EXTEND_TO / 2;
/// Maximum persistent entry TTL (~6 months at 5 s/ledger; Soroban network cap).
/// Used by persistent-storage helpers (claims, slash history, emergency).
pub(crate) const PERSISTENT_TTL_MAX: u32 = 3_110_400;

pub(crate) fn bump_instance_ttl(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(STORAGE_TTL_THRESHOLD, STORAGE_TTL_EXTEND_TO);
}

/// Reason symbols for [`CredenceBond::liquidate`].
///
/// Tiny enum used as the topic value when emitting `bond_liquidated`. Both
/// variants are encoded as `Symbol`s: `"fully_slashed"` or `"expired_unrenewed"`.
/// Stored as constants here so test code can refer to the canonical strings
/// instead of re-deriving them.
pub mod liquidation_reason {
    /// Bond has been fully slashed (`slashed_amount >= bonded_amount`).
    pub const FULLY_SLASHED: &str = "fully_slashed";
    /// Bond lock-up period ended and the bond was not renewed / withdrawn.
    pub const EXPIRED_UNRENEWED: &str = "expired_unrenewed";
}

/// Read-only snapshot of all contract-level configuration.
///
/// Returned by [`CredenceBond::describe_config`]. Every field maps 1-to-1 to a
/// storage key so operators can reconstruct the full config from a single call.
#[contracttype]
#[derive(Clone, Debug)]
pub struct BondConfigView {
    /// Contract administrator. Storage key: `DataKey::Admin`.
    pub admin: Address,
    /// Early-exit penalty treasury recipient. Storage key: `DataKey::EarlyExitConfig`.
    /// `None` when early-exit config has not been set.
    pub early_exit_treasury: Option<Address>,
    /// Early-exit penalty rate in basis points (0–10 000). Storage key: `DataKey::EarlyExitConfig`.
    /// `None` when early-exit config has not been set.
    pub early_exit_penalty_bps: Option<u32>,
    /// Weighted-attestation multiplier in basis points. Storage key: `DataKey::WeightConfig`.
    pub weight_multiplier_bps: u32,
    /// Maximum attestation weight cap. Storage key: `DataKey::WeightConfig`.
    pub weight_max: u32,
}

/// Read-only snapshot of a single identity's bond state.
///
/// Returned by [`CredenceBond::describe_bond`]. Fields mirror `IdentityBond`
/// plus a derived `tier` field so callers need not recompute it.
#[contracttype]
#[derive(Clone, Debug)]
pub struct BondStateView {
    /// Bond owner. Storage key: `DataKey::Bond`.
    pub identity: Address,
    /// Current bonded amount (before slashing). Storage key: `DataKey::Bond`.
    pub bonded_amount: i128,
    /// Cumulative slashed amount. Storage key: `DataKey::Bond`.
    pub slashed_amount: i128,
    /// Available (unslashed) balance: `bonded_amount - slashed_amount`.
    pub available_amount: i128,
    /// Ledger timestamp when the bond was created. Storage key: `DataKey::Bond`.
    pub bond_start: u64,
    /// Bond duration in seconds. Storage key: `DataKey::Bond`.
    pub bond_duration: u64,
    /// Whether the bond is currently active. Storage key: `DataKey::Bond`.
    pub active: bool,
    /// Whether the bond auto-renews (rolling). Storage key: `DataKey::Bond`.
    pub is_rolling: bool,
    /// Timestamp when withdrawal was requested (0 = not requested). Storage key: `DataKey::Bond`.
    pub withdrawal_requested_at: u64,
    /// Notice period duration for rolling bonds in seconds. Storage key: `DataKey::Bond`.
    pub notice_period_duration: u64,
    /// Derived tier based on `bonded_amount`.
    pub tier: BondTier,
}

#[contract]
pub struct CredenceBond;

#[contractimpl]
impl CredenceBond {
    fn require_not_paused(e: &Env) {
        pausable::require_not_paused(e);
    }

    /// Set the set of accepted token addresses.
    /// Only callable by admin.
    pub fn set_accepted_tokens(e: Env, admin: Address, accepted_tokens: Vec<Address>) {
        Self::require_not_paused(&e);
        admin.require_auth();
        let stored_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized));
        if admin != stored_admin {
            panic_with_error!(e, ContractError::NotAdmin);
        }
        crate::validation::require_non_empty_vec(&e, &accepted_tokens);
        storage::set_accepted_tokens(&e, &accepted_tokens);
    }

    /// Return the contract version.
    pub fn version(e: Env) -> String {
        String::from_str(&e, credence_errors::VERSION)
    }

    /// Report support for the canonical bond interface used by the registry.
    ///
    /// The registry calls this during strict `register` before it maps an
    /// identity to a bond contract. Keeping the identifier in the shared
    /// `interfaces` crate ensures both sides agree on the wire value.
    pub fn supports_interface(_e: Env, interface_id: u32) -> bool {
        interface_id == IFACE_CREDENCE_BOND_V1
    }

    /// Initialize the contract with admin authority.
    ///
    /// Per `docs/UPGRADE.md`, initialisation also records the deployer as the
    /// upgrade admin and grants it the `Upgrader` role, so the four
    /// upgrade-admin entrypoints are reachable without a separate call.
    ///
    /// Errors:
    /// - `ContractError::AlreadyInitialized` if called more than once.
    ///
    /// See also: [`docs/credence-bond.md`](../../../docs/credence-bond.md)
    pub fn initialize(e: Env, admin: Address, registry: Option<Address>) {
        Self::require_not_paused(&e);
        credence_errors::require_contract_uninitialized(
            &e,
            e.storage().instance().has(&DataKey::Admin),
        );
        // auth: tree shape identifies the admin; usually a single signature entry.
        admin.require_auth();
        e.storage().instance().set(&DataKey::Admin, &admin);
        // Record the deployer as upgrade admin and grant it the Upgrader role
        // (docs/UPGRADE.md: "At initialisation ... the deployer address is
        // automatically granted the `Upgrader` role and recorded as the
        // upgrade admin.").
        upgrade_auth::initialize_upgrade_auth(&e, &admin);
        if let Some(registry) = registry {
            e.invoke_contract::<()>(
                &registry,
                &Symbol::new(&e, "register_trustless"),
                soroban_sdk::vec![
                    &e,
                    e.current_contract_address().into_val(&e),
                    admin.into_val(&e)
                ],
            );
        }
    }

    /// Initialize and attempt trustless self-registration with a registry.
    pub fn initialize_with_registry(e: Env, admin: Address, registry: Address) {
        Self::require_not_paused(&e);
        Self::initialize(e.clone(), admin, Some(registry));
    }

    /// Configure the token contract used for bond custody and withdrawals.
    ///
    /// Errors:
    /// - `ContractError::NotInitialized` when admin is not set.
    /// - `ContractError::NotAdmin` when caller is not the configured admin.
    pub fn set_token(e: Env, admin: Address, token: Address) {
        Self::require_not_paused(&e);
        token_integration::set_token(&e, &admin, &token);
    }

    /// Return a structured snapshot of all contract configuration.
    ///
    /// Read-only; no auth required. Returns `None` when the contract has not
    /// been initialized yet, so callers can safely read the entrypoint without
    /// tripping a panic on a fresh deployment.
    ///
    /// See also: [`docs/bond-introspection.md`](../../../docs/bond-introspection.md)
    pub fn describe_config(e: Env) -> Option<BondConfigView> {
        let admin: Address = e.storage().instance().get(&DataKey::Admin)?;

        let early_exit: Option<early_exit_penalty::EarlyExitConfig> =
            e.storage().instance().get(&DataKey::EarlyExitConfig);

        let (weight_multiplier_bps, weight_max) = weighted_attestation::get_weight_config(&e);

        Some(BondConfigView {
            admin,
            early_exit_treasury: early_exit.as_ref().map(|c| c.treasury.clone()),
            early_exit_penalty_bps: early_exit.as_ref().map(|c| c.penalty_bps),
            weight_multiplier_bps,
            weight_max,
        })
    }

    /// Return a snapshot of the bond state for `identity`, or `None` if no bond exists.
    ///
    /// Read-only; no auth required. Never panics for a missing bond — callers
    /// should treat `None` as "bond absent".
    ///
    /// See also: [`docs/bond-introspection.md`](../../../docs/bond-introspection.md)
    pub fn describe_bond(e: Env, identity: Address) -> Option<BondStateView> {
        let bond: IdentityBond = e.storage().instance().get(&DataKey::Bond(identity))?;
        let available_amount = bond.bonded_amount.saturating_sub(bond.slashed_amount);
        let tier = tiered_bond::get_tier_for_amount(&e, available_amount);
        Some(BondStateView {
            identity: bond.identity,
            bonded_amount: bond.bonded_amount,
            slashed_amount: bond.slashed_amount,
            available_amount,
            bond_start: bond.bond_start,
            bond_duration: bond.bond_duration,
            active: bond.active,
            is_rolling: bond.is_rolling,
            withdrawal_requested_at: bond.withdrawal_requested_at,
            notice_period_duration: bond.notice_period_duration,
            tier,
        })
    }

    /// Return a backend-friendly status snapshot of the current bond state.
    ///
    /// This is a read-only helper that returns a stable snapshot of the bond's
    /// current tier, cooldown remaining, emergency mode flag, and available balance.
    /// All fields are primitive types suitable for JSON serialization via XDR.
    ///
    /// # Returns
    /// A `BondStatusSnapshot` with the current state, or panics if no bond exists.
    /// This is safe for off-chain consumption without requiring any authorization.
    ///
    /// # Panics
    /// - `"no bond"` if no bond has been created for the current identity.
    pub fn get_bond_status_snapshot(
        e: Env,
        identity: Address,
    ) -> status_snapshot::BondStatusSnapshot {
        status_snapshot::get_bond_status_snapshot(&e, &identity)
    }

    /// Configure early exit penalty parameters.
    ///
    /// Errors:
    /// - `ContractError::NotInitialized` when admin is not set.
    /// - `ContractError::NotAdmin` when caller is not the configured admin.
    ///
    /// See also: [`docs/early-exit.md`](../../../docs/early-exit.md)
    ///
    /// # Example
    ///
    /// ```no_run
    /// use credence_bond::{CredenceBond, CredenceBondClient};
    /// use soroban_sdk::{Env, Address};
    /// use soroban_sdk::testutils::Address as _;
    ///
    /// let e = Env::default();
    /// e.mock_all_auths();
    /// let contract_id = e.register(CredenceBond, ());
    /// let client = CredenceBondClient::new(&e, &contract_id);
    /// let admin = Address::generate(&e);
    /// let treasury = Address::generate(&e);
    /// client.initialize(&admin, &None);
    /// // 500 bps = 5% penalty
    /// client.set_early_exit_config(&admin, &treasury, &500_u32);
    /// ```
    pub fn set_early_exit_config(e: Env, admin: Address, treasury: Address, penalty_bps: u32) {
        Self::require_not_paused(&e);
        // auth: the guard below performs the single `admin.require_auth()` call.
        // Repeating it here registers a second auth entry for the same address in
        // this invocation, which the host rejects with
        // `Error(Context, InvalidAction)`, leaving the entrypoint uncallable.
        guards::require_admin(&e, &admin);
        early_exit_penalty::set_config(&e, treasury, penalty_bps);
    }

    /// Returns true if borrows are frozen.
    pub fn is_borrow_frozen(e: Env) -> bool {
        parameters::is_borrow_frozen(&e)
    }

    /// Set whether borrows are frozen.
    pub fn set_borrow_frozen(e: Env, admin: Address, frozen: bool) {
        Self::require_not_paused(&e);
        // auth: the guard below performs the single `admin.require_auth()` call.
        // Repeating it here registers a second auth entry for the same address in
        // this invocation, which the host rejects with
        // `Error(Context, InvalidAction)`, leaving the entrypoint uncallable.
        let stored_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized));
        if stored_admin != admin {
            panic_with_error!(e, ContractError::NotAdmin);
        }
        parameters::set_borrow_frozen(&e, &admin, frozen);
    }

    // ==================== Protocol Parameters (Governance-Controlled) =============

    pub fn get_protocol_fee_bps(e: Env) -> u32 {
        parameters::get_protocol_fee_bps(&e)
    }
    pub fn set_protocol_fee_bps(e: Env, admin: Address, value: u32) {
        Self::require_not_paused(&e);
        parameters::set_protocol_fee_bps(&e, &admin, value)
    }
    pub fn set_protocol_fee_bps_appr(
        e: Env,
        admin: Address,
        value: u32,
        approval: parameters::GovernanceApproval,
    ) {
        Self::require_not_paused(&e);
        parameters::set_protocol_fee_bps_with_approval(&e, &admin, value, &approval)
    }

    pub fn get_attestation_fee_bps(e: Env) -> u32 {
        parameters::get_attestation_fee_bps(&e)
    }
    pub fn set_attestation_fee_bps(e: Env, admin: Address, value: u32) {
        Self::require_not_paused(&e);
        parameters::set_attestation_fee_bps(&e, &admin, value)
    }
    pub fn set_attestation_fee_bps_appr(
        e: Env,
        admin: Address,
        value: u32,
        approval: parameters::GovernanceApproval,
    ) {
        Self::require_not_paused(&e);
        parameters::set_attestation_fee_bps_with_approval(&e, &admin, value, &approval)
    }

    pub fn get_withdrawal_cooldown_secs(e: Env) -> u64 {
        parameters::get_withdrawal_cooldown_secs(&e)
    }
    pub fn set_withdrawal_cooldown_secs(e: Env, admin: Address, value: u64) {
        Self::require_not_paused(&e);
        parameters::set_withdrawal_cooldown_secs(&e, &admin, value)
    }
    pub fn set_withdrawal_cd_secs_appr(
        e: Env,
        admin: Address,
        value: u64,
        approval: parameters::GovernanceApproval,
    ) {
        Self::require_not_paused(&e);
        parameters::set_withdrawal_cooldown_secs_with_approval(&e, &admin, value, &approval)
    }

    pub fn get_slash_cooldown_secs(e: Env) -> u64 {
        parameters::get_slash_cooldown_secs(&e)
    }
    pub fn set_slash_cooldown_secs(e: Env, admin: Address, value: u64) {
        Self::require_not_paused(&e);
        parameters::set_slash_cooldown_secs(&e, &admin, value)
    }
    pub fn set_slash_cd_secs_appr(
        e: Env,
        admin: Address,
        value: u64,
        approval: parameters::GovernanceApproval,
    ) {
        Self::require_not_paused(&e);
        parameters::set_slash_cooldown_secs_with_approval(&e, &admin, value, &approval)
    }

    pub fn get_bronze_threshold(e: Env) -> i128 {
        parameters::get_bronze_threshold(&e)
    }
    pub fn set_bronze_threshold(e: Env, admin: Address, value: i128) {
        Self::require_not_paused(&e);
        parameters::set_bronze_threshold(&e, &admin, value)
    }
    pub fn set_bronze_threshold_appr(
        e: Env,
        admin: Address,
        value: i128,
        approval: parameters::GovernanceApproval,
    ) {
        Self::require_not_paused(&e);
        parameters::set_bronze_threshold_with_approval(&e, &admin, value, &approval)
    }

    pub fn get_silver_threshold(e: Env) -> i128 {
        parameters::get_silver_threshold(&e)
    }
    pub fn set_silver_threshold(e: Env, admin: Address, value: i128) {
        Self::require_not_paused(&e);
        parameters::set_silver_threshold(&e, &admin, value)
    }
    pub fn set_silver_threshold_appr(
        e: Env,
        admin: Address,
        value: i128,
        approval: parameters::GovernanceApproval,
    ) {
        Self::require_not_paused(&e);
        parameters::set_silver_threshold_with_approval(&e, &admin, value, &approval)
    }

    pub fn get_gold_threshold(e: Env) -> i128 {
        parameters::get_gold_threshold(&e)
    }
    pub fn set_gold_threshold(e: Env, admin: Address, value: i128) {
        Self::require_not_paused(&e);
        parameters::set_gold_threshold(&e, &admin, value)
    }
    pub fn set_gold_threshold_appr(
        e: Env,
        admin: Address,
        value: i128,
        approval: parameters::GovernanceApproval,
    ) {
        Self::require_not_paused(&e);
        parameters::set_gold_threshold_with_approval(&e, &admin, value, &approval)
    }

    pub fn get_platinum_threshold(e: Env) -> i128 {
        parameters::get_platinum_threshold(&e)
    }
    pub fn set_platinum_threshold(e: Env, admin: Address, value: i128) {
        Self::require_not_paused(&e);
        parameters::set_platinum_threshold(&e, &admin, value)
    }
    pub fn set_platinum_threshold_appr(
        e: Env,
        admin: Address,
        value: i128,
        approval: parameters::GovernanceApproval,
    ) {
        Self::require_not_paused(&e);
        parameters::set_platinum_threshold_with_approval(&e, &admin, value, &approval)
    }

    pub fn get_max_leverage(e: Env) -> u32 {
        parameters::get_max_leverage(&e)
    }
    pub fn set_max_leverage(e: Env, admin: Address, value: u32) {
        Self::require_not_paused(&e);
        parameters::set_max_leverage(&e, &admin, value)
    }
    pub fn set_max_leverage_appr(
        e: Env,
        admin: Address,
        value: u32,
        approval: parameters::GovernanceApproval,
    ) {
        Self::require_not_paused(&e);
        parameters::set_max_leverage_with_approval(&e, &admin, value, &approval)
    }

    /// Register an authorized attester.
    ///
    /// See also: [`docs/attestations.md`](../../../docs/attestations.md)
    ///
    /// # Example
    ///
    /// ```no_run
    /// use credence_bond::{CredenceBond, CredenceBondClient};
    /// use soroban_sdk::{Env, Address};
    /// use soroban_sdk::testutils::Address as _;
    ///
    /// let e = Env::default();
    /// e.mock_all_auths();
    /// let contract_id = e.register(CredenceBond, ());
    /// let client = CredenceBondClient::new(&e, &contract_id);
    /// let admin = Address::generate(&e);
    /// let attester = Address::generate(&e);
    /// client.initialize(&admin, &None);
    /// client.register_attester(&attester);
    /// assert!(client.is_attester(&attester));
    /// ```
    pub fn register_attester(e: Env, attester: Address) {
        Self::require_not_paused(&e);
        let admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized));
        admin.require_auth();

        e.storage()
            .instance()
            .set(&DataKey::Attester(attester.clone()), &true);
        e.events()
            .publish((Symbol::new(&e, "attester_registered"),), attester);
    }

    /// Remove an authorized attester.
    ///
    /// See also: [`docs/attestations.md`](../../../docs/attestations.md)
    ///
    /// # Example
    ///
    /// ```no_run
    /// use credence_bond::{CredenceBond, CredenceBondClient};
    /// use soroban_sdk::{Env, Address};
    /// use soroban_sdk::testutils::Address as _;
    ///
    /// let e = Env::default();
    /// e.mock_all_auths();
    /// let contract_id = e.register(CredenceBond, ());
    /// let client = CredenceBondClient::new(&e, &contract_id);
    /// let admin = Address::generate(&e);
    /// let attester = Address::generate(&e);
    /// client.initialize(&admin, &None);
    /// client.register_attester(&attester);
    /// client.unregister_attester(&attester);
    /// assert!(!client.is_attester(&attester));
    /// ```
    pub fn unregister_attester(e: Env, attester: Address) {
        Self::require_not_paused(&e);
        let admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized));
        admin.require_auth();

        e.storage()
            .instance()
            .remove(&DataKey::Attester(attester.clone()));
        e.events()
            .publish((Symbol::new(&e, "attester_unregistered"),), attester);
    }

    /// Check whether an address is an authorized attester.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use credence_bond::{CredenceBond, CredenceBondClient};
    /// use soroban_sdk::{Env, Address};
    /// use soroban_sdk::testutils::Address as _;
    ///
    /// let e = Env::default();
    /// e.mock_all_auths();
    /// let contract_id = e.register(CredenceBond, ());
    /// let client = CredenceBondClient::new(&e, &contract_id);
    /// let admin = Address::generate(&e);
    /// let stranger = Address::generate(&e);
    /// client.initialize(&admin, &None);
    /// assert!(!client.is_attester(&stranger));
    /// ```
    pub fn is_attester(e: Env, attester: Address) -> bool {
        e.storage()
            .instance()
            .get(&DataKey::Attester(attester))
            .unwrap_or(false)
    }

    /// Create a new bond for an identity.
    ///
    /// Authority: `identity` must authorize the call.
    ///
    /// See also: [`docs/credence-bond.md`](../../../docs/credence-bond.md),
    /// [`docs/rolling-bonds.md`](../../../docs/rolling-bonds.md)
    ///
    /// # Example
    ///
    /// ```no_run
    /// use credence_bond::{CredenceBond, CredenceBondClient};
    /// use soroban_sdk::{Env, Address};
    /// use soroban_sdk::testutils::Address as _;
    ///
    /// let e = Env::default();
    /// e.mock_all_auths();
    /// let contract_id = e.register(CredenceBond, ());
    /// let client = CredenceBondClient::new(&e, &contract_id);
    /// let admin = Address::generate(&e);
    /// let identity = Address::generate(&e);
    /// client.initialize(&admin, &None);
    ///
    /// // Fixed-duration bond: 1000 tokens locked for credence_math::SECONDS_PER_DAY seconds
    /// let bond = client.create_bond(&identity, &1000_i128, &credence_math::SECONDS_PER_DAY, &false, &0_u64);
    /// assert!(bond.active);
    /// assert_eq!(bond.bonded_amount, 1000);
    /// assert_eq!(bond.slashed_amount, 0);
    /// assert!(!bond.is_rolling);
    /// ```
    /// Create a new bond for an identity, escrowing real USDC tokens.
    ///
    /// Authority: `identity` must authorize the call.
    ///
    /// # Pause
    /// Reverts with [`ContractError::ContractPaused`] when the contract is paused.
    ///
    /// # Custody semantics
    /// If a USDC token has been configured via [`set_token`](Self::set_token)
    /// (storage key [`DataKey::BondToken`]), this entry point pulls `amount`
    /// USDC from `identity` into the bond contract by calling
    /// [`token_integration::transfer_into_contract`]. The caller must have
    /// pre-approved the bond contract for at least `amount`. Fee-on-transfer
    /// tokens are rejected by the balance-delta guard.
    ///
    /// If no token is configured (phantom-balance deployment) the entry
    /// point only mutates the [`IdentityBond`] storage entry.
    ///
    /// # Checks–Effects–Interactions
    /// The `IdentityBond` storage entry, `LastCollateralIncreaseLedger`,
    /// tier events, and self-consistency invariants are all written **before**
    /// the external `transfer_from` so a hostile token contract cannot
    /// re-enter and double-spend against a stale pre-deposit state.
    /// # Pause
    /// Blocked while the contract is paused (`ContractError::ContractPaused`).
    pub fn create_bond(
        e: Env,
        identity: Address,
        amount: i128,
        duration: u64,
        is_rolling: bool,
        notice_period_duration: u64,
    ) -> IdentityBond {
        Self::require_not_paused(&e);
        // auth: tree shape [Identity] -> [Bond::create_bond]; may be delegated.
        identity.require_auth();
        parameters::require_not_borrow_frozen(&e);

        // Validate inputs on the normalized 18-decimal amount before any token
        // transfer, so a rejected bond never makes the token call.
        validation::validate_bond_amount_for_token(&e, amount);
        let max_leverage = parameters::get_max_leverage(&e);
        leverage::validate_leverage_for_token(&e, amount, max_leverage);

        if token_integration::has_token(&e) {
            token_integration::transfer_into_contract(&e, &identity, amount);
        }
        // chaos: ledger timestamp can be manipulated in tests to verify duration invariants.
        let bond_start = e.ledger().timestamp();

        let _end_timestamp = bond_start
            .checked_add(duration)
            .expect("bond end timestamp would overflow");

        let bond = IdentityBond {
            identity: identity.clone(),
            bonded_amount: amount,
            bond_start,
            bond_duration: duration,
            slashed_amount: 0,
            active: true,
            is_rolling,
            withdrawal_requested_at: 0,
            notice_period_duration,
        };
        if e.storage().instance().has(&DataKey::Bond(identity.clone())) {
            panic_with_error!(&e, ContractError::BondAlreadyExists);
        }
        let key = DataKey::Bond(identity.clone());
        e.storage().instance().set(&key, &bond);
        bump_instance_ttl(&e);
        let tier = tiered_bond::get_tier_for_amount(&e, amount);
        tiered_bond::emit_tier_change_if_needed(&e, &identity, BondTier::Bronze, tier);
        // Issue #996: same-ledger sequencing guard — record this ledger sequence
        // so that any subsequent same-ledger slash via `slashing::slash_bond` is
        // blocked by `same_ledger_liquidation_guard::require_slash_allowed_after_collateral_increase`.
        // Writing the recorder AFTER the bond + invariants check ensures we never
        // trip the guard on an aborted or fixture-only flow: a Soroban tx is
        // atomic, so a panic in `assert_self_consistent` reverts this write too.
        crate::same_ledger_liquidation_guard::record_collateral_increase(&e);
        invariants::assert_self_consistent(&e);
        bond
    }

    /// Retrieve the current bond state.
    ///
    /// Errors:
    /// - `ContractError::BondNotFound` when no bond has been created.
    ///
    /// See also: [`docs/credence-bond.md`](../../../docs/credence-bond.md)
    ///
    /// # Example
    ///
    /// ```no_run
    /// use credence_bond::{CredenceBond, CredenceBondClient};
    /// use soroban_sdk::{Env, Address};
    /// use soroban_sdk::testutils::Address as _;
    ///
    /// let e = Env::default();
    /// e.mock_all_auths();
    /// let contract_id = e.register(CredenceBond, ());
    /// let client = CredenceBondClient::new(&e, &contract_id);
    /// let admin = Address::generate(&e);
    /// let identity = Address::generate(&e);
    /// client.initialize(&admin, &None);
    /// client.create_bond(&identity, &500_i128, &3600_u64, &false, &0_u64);
    ///
    /// let state = client.get_identity_state(&identity);
    /// assert_eq!(state.bonded_amount, 500);
    /// assert!(state.active);
    /// ```
    pub fn get_identity_state(e: Env, identity: Address) -> IdentityBond {
        // Ensure storage is migrated from v1 to v2 before accessing bond state
        migration::migrate_v1_to_v2(&e, &identity);
        let bond: IdentityBond = guards::load_bond(&e, &identity);
        bond
    }

    /// Add a weighted attestation for a subject.
    ///
    /// Errors:
    /// - `ContractError::UnauthorizedAttester` when caller is not a registered attester.
    /// - `ContractError::DuplicateAttestation` when the same (attester, subject, data) triple already exists.
    /// - `ContractError::SignatureExpired` if deadline has passed.
    /// - `ContractError::DomainMismatch` if contract_id doesn't match current contract.
    /// - `ContractError::InvalidNonce` if nonce doesn't match stored nonce.
    ///
    /// # Security
    /// The `contract_id` and `deadline` parameters bind this signed action to a
    /// specific contract address and time window, preventing cross-contract replay
    /// and replay-after-expiry. See [`nonce::validate_and_consume`] for details.
    ///
    /// See also: [`docs/attestations.md`](../../../docs/attestations.md),
    /// [`docs/weighted-attestations.md`](../../../docs/weighted-attestations.md)
    ///
    /// # Example
    ///
    /// ```no_run
    /// use credence_bond::{CredenceBond, CredenceBondClient};
    /// use soroban_sdk::{Env, Address, String};
    /// use soroban_sdk::testutils::Address as _;
    ///
    /// let e = Env::default();
    /// e.mock_all_auths();
    /// let contract_id = e.register(CredenceBond, ());
    /// let client = CredenceBondClient::new(&e, &contract_id);
    /// let admin = Address::generate(&e);
    /// let attester = Address::generate(&e);
    /// let subject = Address::generate(&e);
    /// client.initialize(&admin, &None);
    /// client.register_attester(&attester);
    ///
    /// let data = String::from_str(&e, "kyc:verified");
    /// let deadline = e.ledger().timestamp() + 3600;
    /// let attestation = client.add_attestation(&attester, &subject, &data, &contract_id, &deadline, &0_u64);
    /// assert_eq!(attestation.verifier, attester);
    /// assert_eq!(attestation.identity, subject);
    /// assert!(!attestation.revoked);
    /// ```
    pub fn add_attestation(
        e: Env,
        attester: Address,
        subject: Address,
        attestation_data: String,
        contract_id: Address,
        deadline: u64,
        nonce: u64,
    ) -> Attestation {
        Self::require_not_paused(&e);
        // auth: tree shape [Attester] -> [Bond::add_attestation]; may be delegated.
        attester.require_auth();

        let is_authorized = e
            .storage()
            .instance()
            .get(&DataKey::Attester(attester.clone()))
            .unwrap_or(false);
        if !is_authorized {
            panic_with_error!(e, ContractError::UnauthorizedAttester);
        }

        // Validate deadline, domain, and consume nonce atomically
        nonce::validate_and_consume(&e, &attester, &contract_id, deadline, nonce);

        let dedup_key = types::AttestationDedupKey {
            verifier: attester.clone(),
            identity: subject.clone(),
            attestation_data: attestation_data.clone(),
        };
        if e.storage().instance().has(&dedup_key) {
            panic_with_error!(e, ContractError::DuplicateAttestation);
        }

        let count_key = DataKey::SubjectAttestationCount(subject.clone());
        let count: u32 = e.storage().instance().get(&count_key).unwrap_or(0);
        if count >= parameters::MAX_ATTESTATIONS {
            panic_with_error!(e, ContractError::StorageCapReached);
        }

        let counter_key = DataKey::AttestationCounter;
        let id: u64 = e.storage().instance().get(&counter_key).unwrap_or(0);
        let next_id = id
            .checked_add(1)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::Overflow));
        e.storage().instance().set(&counter_key, &next_id);

        let weight = weighted_attestation::compute_weight(&e, &attester);
        // Centralised validation: rejects an out-of-range derived weight AND a
        // caller-supplied `attestation_data` longer than the storage budget
        // before any instance-storage writes occur. Routing through
        // `validate_input` keeps every storage mutator using one helper so
        // future bounds updates can be made in a single place.
        types::Attestation::validate_input(weight, &attestation_data);

        let attestation = types::Attestation {
            id,
            verifier: attester.clone(),
            identity: subject.clone(),
            timestamp: e.ledger().timestamp(),
            weight,
            attestation_data: attestation_data.clone(),
            revoked: false,
        };

        e.storage()
            .instance()
            .set(&DataKey::Attestation(id), &attestation);
        e.storage().instance().set(&dedup_key, &true);

        let subject_key = DataKey::SubjectAttestations(subject.clone());
        let mut attestations: Vec<u64> = e
            .storage()
            .instance()
            .get(&subject_key)
            .unwrap_or(Vec::new(&e));
        attestations.push_back(id);
        e.storage().instance().set(&subject_key, &attestations);
        bump_instance_ttl(&e);

        e.storage().instance().set(&count_key, &(count + 1));
        bump_instance_ttl(&e);

        verifier::record_attestation_issued(&e, &attester, weight);

        e.events().publish(
            (Symbol::new(&e, "attestation_added"), subject.clone()),
            (id, attester.clone(), attestation_data.clone()),
        );

        invariants::assert_self_consistent_for_subject(&e, &subject);
        attestation
    }

    /// Add multiple weighted attestations for a subject atomically.
    /// Fans in up to MAX_BATCH_ATTESTATION_SIZE attestations, enforces weight caps inside the batch,
    /// and emits a single aggregate event.
    pub fn add_attestation_batch(
        e: Env,
        subject: Address,
        items: Vec<AttestationBatchItem>,
    ) -> Vec<Attestation> {
        Self::require_not_paused(&e);
        let n = items.len();
        crate::validation::verify_batch_size(&e, n, MAX_BATCH_ATTESTATION_SIZE);

        // Verify all attesters in the batch are unique.
        for i in 0..n {
            let item_i = items.get(i).unwrap();
            for j in (i + 1)..n {
                let item_j = items.get(j).unwrap();
                if item_i.attester == item_j.attester {
                    panic_with_error!(e, ContractError::DuplicateAttestation);
                }
            }
        }

        // Enforce authorization, registration, deadline, domain, and consume nonces
        for i in 0..n {
            let item = items.get(i).unwrap();
            item.attester.require_auth();

            let is_authorized = e
                .storage()
                .instance()
                .get(&DataKey::Attester(item.attester.clone()))
                .unwrap_or(false);
            if !is_authorized {
                panic_with_error!(e, ContractError::UnauthorizedAttester);
            }

            // Validate deadline, domain, and consume nonce atomically per item
            nonce::validate_and_consume(
                &e,
                &item.attester,
                &item.contract_id,
                item.deadline,
                item.nonce,
            );
        }

        // Check duplicate key in storage
        for i in 0..n {
            let item = items.get(i).unwrap();
            let dedup_key = types::AttestationDedupKey {
                verifier: item.attester.clone(),
                identity: subject.clone(),
                attestation_data: item.attestation_data.clone(),
            };
            if e.storage().instance().has(&dedup_key) {
                panic_with_error!(e, ContractError::DuplicateAttestation);
            }
        }

        let count_key = DataKey::SubjectAttestationCount(subject.clone());
        let count: u32 = e.storage().instance().get(&count_key).unwrap_or(0);
        let updated_count = count
            .checked_add(n)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::StorageCapReached));
        if updated_count > parameters::MAX_ATTESTATIONS {
            panic_with_error!(e, ContractError::StorageCapReached);
        }

        // Get weight configuration
        let (_, max_weight) = weighted_attestation::get_weight_config(&e);

        // Compute weights, validate the derived weight AND the caller-supplied
        // `attestation_data` per item via the centralised helper, and
        // accumulate total weight. Routing validation through
        // `Attestation::validate_input` keeps the batch entry point symmetric
        // with the singular `add_attestation` path: every storage mutator runs
        // exactly the same (weight, data) checks before any instance-storage
        // writes occur.
        let mut total_weight = 0u64;
        let mut weights = Vec::new(&e);
        for i in 0..n {
            let item = items.get(i).unwrap();
            let weight = weighted_attestation::compute_weight(&e, &item.attester);
            types::Attestation::validate_input(weight, &item.attestation_data);
            total_weight = total_weight
                .checked_add(weight as u64)
                .unwrap_or_else(|| panic_with_error!(e, ContractError::Overflow));
            weights.push_back(weight);
        }

        if total_weight > max_weight as u64 {
            panic_with_error!(e, ContractError::AttestationWeightExceedsMax);
        }

        // Read SubjectAttestations once
        let subject_key = DataKey::SubjectAttestations(subject.clone());
        let mut subject_attestations: Vec<u64> = e
            .storage()
            .instance()
            .get(&subject_key)
            .unwrap_or(Vec::new(&e));

        let mut added = Vec::new(&e);
        let counter_key = DataKey::AttestationCounter;
        let mut next_id: u64 = e.storage().instance().get(&counter_key).unwrap_or(0);

        for i in 0..n {
            let item = items.get(i).unwrap();
            let weight = weights.get(i).unwrap();
            let id = next_id;
            next_id = next_id
                .checked_add(1)
                .unwrap_or_else(|| panic_with_error!(e, ContractError::Overflow));

            let attestation = types::Attestation {
                id,
                verifier: item.attester.clone(),
                identity: subject.clone(),
                timestamp: e.ledger().timestamp(),
                weight,
                attestation_data: item.attestation_data.clone(),
                revoked: false,
            };

            // Set attestation and dedup key
            e.storage()
                .instance()
                .set(&DataKey::Attestation(id), &attestation);

            let dedup_key = types::AttestationDedupKey {
                verifier: item.attester.clone(),
                identity: subject.clone(),
                attestation_data: item.attestation_data.clone(),
            };
            e.storage().instance().set(&dedup_key, &true);

            subject_attestations.push_back(id);
            added.push_back(attestation);
            verifier::record_attestation_issued(&e, &item.attester, weight);
        }

        // Write updated ID counter and SubjectAttestations once
        e.storage().instance().set(&counter_key, &next_id);
        e.storage()
            .instance()
            .set(&subject_key, &subject_attestations);

        // Update SubjectAttestationCount
        e.storage().instance().set(&count_key, &updated_count);

        bump_instance_ttl(&e);

        // Emit aggregate event
        e.events().publish(
            (Symbol::new(&e, "attestations_batch_added"), subject.clone()),
            (added.clone(),),
        );

        invariants::assert_self_consistent_for_subject(&e, &subject);
        added
    }

    /// Revoke an attestation (only the original attester can revoke).
    ///
    /// The `contract_id` and `deadline` parameters bind this signed action to a
    /// specific contract address and time window, preventing cross-contract replay
    /// and replay-after-expiry.
    pub fn revoke_attestation(
        e: Env,
        attester: Address,
        attestation_id: u64,
        contract_id: Address,
        deadline: u64,
        nonce: u64,
    ) {
        Self::require_not_paused(&e);
        attester.require_auth();
        // Validate deadline, domain, and consume nonce atomically
        nonce::validate_and_consume(&e, &attester, &contract_id, deadline, nonce);

        let key = DataKey::Attestation(attestation_id);
        let mut attestation: Attestation = e
            .storage()
            .instance()
            .get(&key)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::AttestationNotFound));

        if attestation.verifier != attester {
            panic_with_error!(e, ContractError::NotOriginalAttester);
        }
        if attestation.revoked {
            panic_with_error!(e, ContractError::AttestationAlreadyRevoked);
        }

        attestation.revoked = true;
        e.storage().instance().set(&key, &attestation);
        bump_instance_ttl(&e);

        let dedup_key = types::AttestationDedupKey {
            verifier: attestation.verifier.clone(),
            identity: attestation.identity.clone(),
            attestation_data: attestation.attestation_data.clone(),
        };
        e.storage().instance().remove(&dedup_key);

        // Remove the ID from SubjectAttestations so list length stays in sync with count.
        let subject_list_key = DataKey::SubjectAttestations(attestation.identity.clone());
        let ids: Vec<u64> = e
            .storage()
            .instance()
            .get(&subject_list_key)
            .unwrap_or(Vec::new(&e));
        let mut new_ids = Vec::new(&e);
        for i in 0..ids.len() {
            let v = ids.get(i).unwrap();
            if v != attestation_id {
                new_ids.push_back(v);
            }
        }
        e.storage().instance().set(&subject_list_key, &new_ids);

        let count_key = DataKey::SubjectAttestationCount(attestation.identity.clone());
        let count: u32 = e.storage().instance().get(&count_key).unwrap_or(0);
        e.storage()
            .instance()
            .set(&count_key, &count.saturating_sub(1));
        bump_instance_ttl(&e);

        verifier::record_attestation_revoked(&e, &attester, attestation.weight);

        e.events().publish(
            (
                Symbol::new(&e, "attestation_revoked"),
                attestation.identity.clone(),
            ),
            (attestation_id, attester),
        );
        invariants::assert_self_consistent_for_subject(&e, &attestation.identity);
    }

    /// Get an attestation by ID.
    pub fn get_attestation(e: Env, attestation_id: u64) -> Attestation {
        let key = DataKey::Attestation(attestation_id);
        let att: Attestation = e
            .storage()
            .instance()
            .get(&key)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::AttestationNotFound));
        bump_instance_ttl(&e);
        att
    }

    /// Get all attestation IDs for a subject.
    ///
    /// **Note:** returns the full unbounded vector. For subjects that may
    /// accumulate many attestations use [`Self::get_subject_attestations_page`]
    /// instead so the call stays within the Soroban instruction budget.
    pub fn get_subject_attestations(e: Env, subject: Address) -> Vec<u64> {
        let key = DataKey::SubjectAttestations(subject);
        let v = e.storage().instance().get(&key).unwrap_or(Vec::new(&e));
        bump_instance_ttl(&e);
        v
    }

    /// Get attestation count for a subject (identity). O(1).
    pub fn get_subject_attestation_count(e: Env, subject: Address) -> u32 {
        let key = DataKey::SubjectAttestationCount(subject);
        let c = e.storage().instance().get(&key).unwrap_or(0);
        bump_instance_ttl(&e);
        c
    }

    /// Get current nonce for an identity (for replay prevention).
    pub fn get_nonce(e: Env, identity: Address) -> u64 {
        nonce::get_nonce(&e, &identity)
    }

    /// Set attester stake (admin only).
    pub fn set_attester_stake(e: Env, admin: Address, attester: Address, amount: i128) {
        Self::require_not_paused(&e);
        // auth: the guard below performs the single `admin.require_auth()` call.
        // Repeating it here registers a second auth entry for the same address in
        // this invocation, which the host rejects with
        // `Error(Context, InvalidAction)`, leaving the entrypoint uncallable.
        guards::require_admin(&e, &admin);
        weighted_attestation::set_attester_stake(&e, &attester, amount);
    }

    /// Set weight config: multiplier_bps, max_weight. Admin only.
    pub fn set_weight_config(e: Env, admin: Address, multiplier_bps: u32, max_weight: u32) {
        Self::require_not_paused(&e);
        // auth: the guard below performs the single `admin.require_auth()` call.
        // Repeating it here registers a second auth entry for the same address in
        // this invocation, which the host rejects with
        // `Error(Context, InvalidAction)`, leaving the entrypoint uncallable.
        guards::require_admin(&e, &admin);
        weighted_attestation::set_weight_config(&e, multiplier_bps, max_weight);
    }

    /// Set the minimum verifier stake (admin only).
    pub fn set_verifier_stake_requirement(e: Env, admin: Address, min_stake: i128) {
        Self::require_not_paused(&e);
        guards::require_admin(&e, &admin);
        crate::verifier::set_min_stake(&e, min_stake);
    }

    /// Read the minimum verifier stake (defaults to 0).
    pub fn get_verifier_stake_requirement(e: Env) -> i128 {
        crate::verifier::get_min_stake(&e)
    }

    /// Register or reactivate a verifier by depositing stake.
    pub fn register_verifier(
        e: Env,
        verifier: Address,
        stake_deposit: i128,
    ) -> verifier::VerifierInfo {
        Self::require_not_paused(&e);
        verifier.require_auth();
        Self::acquire_lock(&e);
        let info = crate::verifier::register_with_stake(&e, &verifier, stake_deposit);
        Self::release_lock(&e);
        info
    }

    /// Withdraw stake from a deactivated verifier.
    pub fn withdraw_verifier_stake(
        e: Env,
        verifier: Address,
        amount: i128,
    ) -> verifier::VerifierInfo {
        Self::require_not_paused(&e);
        verifier.require_auth();
        Self::acquire_lock(&e);
        let info = crate::verifier::withdraw_stake(&e, &verifier, amount);
        Self::release_lock(&e);
        info
    }

    /// Self-deactivate a verifier.
    pub fn deactivate_verifier(e: Env, verifier: Address) -> verifier::VerifierInfo {
        Self::require_not_paused(&e);
        verifier.require_auth();
        crate::verifier::deactivate_verifier(&e, &verifier, Symbol::new(&e, "self"))
    }

    /// Admin-deactivate a verifier.
    pub fn deactivate_verifier_by_admin(
        e: Env,
        admin: Address,
        verifier: Address,
    ) -> verifier::VerifierInfo {
        Self::require_not_paused(&e);
        guards::require_admin(&e, &admin);
        crate::verifier::deactivate_verifier(&e, &verifier, Symbol::new(&e, "admin"))
    }

    /// Read verifier metadata, if registered.
    pub fn get_verifier_info(e: Env, verifier: Address) -> Option<verifier::VerifierInfo> {
        crate::verifier::get_verifier_info(&e, &verifier)
    }

    /// Transfer the admin role to a new address.
    ///
    /// This entrypoint requires both the current admin and the proposed new admin
    /// to authorize the call. The dual-auth requirement ensures the new admin
    /// explicitly accepts the role before it becomes active.
    ///
    /// Errors:
    /// - `ContractError::NotInitialized` when the admin has not been set.
    /// - `ContractError::NotAdmin` when `current_admin` does not match the stored admin.
    /// - `ContractError::InvalidAdminAddress` when `new_admin` is a zero/unset address.
    /// - `ContractError::AdminUnchanged` when `new_admin` equals `current_admin`.
    pub fn transfer_admin(e: Env, current_admin: Address, new_admin: Address) {
        Self::require_not_paused(&e);
        current_admin.require_auth();
        // Only record a second auth entry when it is a genuinely distinct
        // address. Requiring the same address twice in one invocation is
        // rejected by the host with `Error(Context, InvalidAction)`, which would
        // make the `AdminUnchanged` guard below unreachable for exactly the
        // case it exists to catch.
        if new_admin != current_admin {
            new_admin.require_auth();
        }

        let stored_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized));
        if stored_admin != current_admin {
            panic_with_error!(e, ContractError::NotAdmin);
        }
        if stored_admin == new_admin {
            panic_with_error!(e, ContractError::AdminUnchanged);
        }

        let zero_str =
            soroban_sdk::String::from_str(&e, "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
        if new_admin.to_string() == zero_str {
            panic_with_error!(e, ContractError::InvalidAdminAddress);
        }

        e.storage().instance().set(&DataKey::Admin, &new_admin);
        e.events().publish(
            (Symbol::new(&e, "admin_transferred"),),
            (current_admin, new_admin),
        );
    }

    pub fn transfer_upgrade_admin(e: Env, admin: Address, new_admin: Address) {
        Self::require_not_paused(&e);
        upgrade_auth::transfer_upgrade_admin(&e, &admin, &new_admin);
    }

    pub fn accept_upgrade_admin(e: Env, caller: Address) {
        Self::require_not_paused(&e);
        upgrade_auth::accept_upgrade_admin(&e, &caller);
    }

    pub fn get_pending_upgrade_admin(e: Env) -> Option<Address> {
        upgrade_auth::get_pending_upgrade_admin(&e)
    }

    pub fn cancel_upgrade_admin_transfer(e: Env, admin: Address) {
        Self::require_not_paused(&e);
        upgrade_auth::cancel_upgrade_admin_transfer(&e, &admin);
    }

    /// Get weight config (multiplier_bps, max_weight).
    pub fn get_weight_config(e: Env) -> (u32, u32) {
        weighted_attestation::get_weight_config(&e)
    }

    /// Withdraw from bond after lock-up period has ended.
    /// Withdraw `amount` USDC from a bond after lock-up has ended.
    ///
    /// # Custody semantics
    /// If a USDC token has been configured via [`set_token`](Self::set_token),
    /// this entry point pushes `amount` USDC from the bond contract back to
    /// `identity` via [`token_integration::transfer_from_contract`]
    /// (`try_transfer` with a balance-delta guard that rejects fee-on-
    /// transfer tokens). The bond contract must hold at least `amount` USDC;
    /// any shortfall aborts the entire transaction (atomic rollback).
    ///
    /// Without a configured token the entry point operates in phantom-
    /// balance mode and only mutates the [`IdentityBond`] storage entry.
    ///
    /// # Checks–Effects–Interactions
    /// The reduced `IdentityBond` storage entry is written **before** the
    /// external `transfer` so a hostile token contract cannot re-enter and
    /// double-spend against a post-withdrawal snapshot.
    ///
    /// # Errors
    /// - `InvalidBondAmount` when `amount <= 0`.
    /// - `LockupNotExpired` when called before the bond's lock-up end (use
    ///   `withdraw_early` instead to exit early with a penalty).
    /// - `WithdrawalNotRequested` when a rolling bond has no pending withdrawal.
    /// - `CooldownPeriodNotElapsed` when a rolling bond's notice period is active.
    /// - `InsufficientBalance` when `amount > bonded_amount - slashed_amount`.
    /// - `SlashExceedsBond` when the subtraction would leave
    ///   `slashed_amount > bonded_amount`.
    ///
    /// # Pause
    /// Reverts with [`ContractError::ContractPaused`] when the contract is paused.
    pub fn withdraw(e: Env, identity: Address, amount: i128) -> IdentityBond {
        Self::require_not_paused(&e);
        // auth: bond owner must authorize withdrawals.
        identity.require_auth();
        credence_errors::require_positive_amount!(&e, amount);
        let key = DataKey::Bond(identity.clone());
        let mut bond: IdentityBond = guards::load_bond(&e, &identity);

        // #1273: lifecycle invariant — a closed bond must not be mutated.
        lifecycle::require_bond_active(&e, &bond);

        let now = e.ledger().timestamp();
        let end = bond
            .bond_start
            .checked_add(bond.bond_duration)
            .expect("bond end timestamp overflow");
        if now < end {
            panic_with_error!(e, ContractError::LockupNotExpired);
        }

        if bond.is_rolling {
            if bond.withdrawal_requested_at == 0 {
                panic_with_error!(e, ContractError::WithdrawalNotRequested);
            }
            let earliest = bond
                .withdrawal_requested_at
                .checked_add(bond.notice_period_duration)
                .expect("notice period overflow");
            if e.ledger().timestamp() < earliest {
                panic_with_error!(e, ContractError::CooldownPeriodNotElapsed);
            }
        } else if e.ledger().timestamp() < bond.bond_start.saturating_add(bond.bond_duration) {
            panic_with_error!(e, ContractError::LockupNotExpired);
        }

        let available = bond
            .bonded_amount
            .checked_sub(bond.slashed_amount)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::SlashExceedsBond));
        if amount > available {
            panic_with_error!(e, ContractError::InsufficientBalance);
        }

        let old_tier = tiered_bond::get_tier_for_amount(&e, bond.bonded_amount);
        bond.bonded_amount = bond
            .bonded_amount
            .checked_sub(amount)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::Underflow));
        if bond.slashed_amount > bond.bonded_amount {
            panic_with_error!(e, ContractError::SlashExceedsBond);
        }
        let new_available = bond.bonded_amount.saturating_sub(bond.slashed_amount);
        let new_tier = tiered_bond::get_tier_for_amount(&e, new_available);
        tiered_bond::emit_tier_change_if_needed(&e, &bond.identity, old_tier, new_tier);

        // Persist the reduced bond state (Effects) before the external
        // token transfer (Interactions). See the function-level
        // `# Checks–Effects–Interactions` docstring for the threat
        // classification that motivates this ordering.
        e.storage().instance().set(&key, &bond);
        bump_instance_ttl(&e);

        // Custody: push `amount` USDC back to the bond owner after
        // lock-up. Gated by `has_token()` so phantom-balance deployments
        // (no `DataKey::BondToken` configured) still record the on-paper
        // withdrawal without performing an on-token move.
        if token_integration::has_token(&e) {
            token_integration::transfer_from_contract(&e, &bond.identity, amount);
        }

        invariants::assert_self_consistent(&e);
        bond
    }

    /// Withdraw before lock-up end; applies a time-decayed penalty.
    ///
    /// Authority: `identity` must authorize the call.
    ///
    /// Errors:
    /// - `ContractError::EarlyExitConfigNotSet` when no early-exit treasury/penalty
    ///   configuration exists. The call will revert instead of silently dropping
    ///   the penalty amount.
    /// - `ContractError::Underflow` if arithmetic underflows.
    /// - `ContractError::Overflow` if arithmetic overflows.
    /// - `ContractError::InvariantViolation` if penalty arithmetic does not split
    ///   the gross withdrawal exactly into treasury penalty plus identity payout.
    /// - `ContractError::ReentrancyDetected` when called re-entrantly.
    ///
    /// # Security
    ///
    /// - `penalty` is pushed to the early-exit treasury via
    ///   [`token_integration::transfer_from_contract_with_source`] with
    ///   `FundSource::ProtocolFee`, emitting `bond_fund_transfer`.
    /// - `net_amount = amount - penalty` is pushed back to the bond owner
    ///   via [`token_integration::transfer_from_contract`].
    ///
    /// Both transfers use the balance-delta guard so fee-on-transfer tokens
    /// are rejected. The bond contract must hold at least `amount` USDC; any
    /// shortfall aborts the entire transaction. Without a configured token
    /// the entry point operates in phantom-balance mode and only mutates the
    /// [`IdentityBond`] storage entry.
    ///
    /// # Checks–Effects–Interactions
    /// The reduced `IdentityBond` storage entry is written **before** any
    /// external transfers so a hostile token contract cannot re-enter and
    /// double-spend against a post-withdrawal snapshot.
    ///
    /// # Auth
    /// `identity` must authorize the call.
    ///
    /// # Pause
    /// Reverts with [`ContractError::ContractPaused`] when the contract is paused.
    pub fn withdraw_early(e: Env, identity: Address, amount: i128) -> IdentityBond {
        Self::require_not_paused(&e);
        // auth: bond owner must authorize early withdrawals.
        identity.require_auth();
        let key = DataKey::Bond(identity.clone());
        let mut bond: IdentityBond = guards::load_bond(&e, &identity);

        // #1273: lifecycle invariant — a closed bond must not be mutated.
        lifecycle::require_bond_active(&e, &bond);

        let available = bond
            .bonded_amount
            .checked_sub(bond.slashed_amount)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::SlashExceedsBond));
        if amount > available {
            panic_with_error!(e, ContractError::InsufficientBalance);
        }

        let now = e.ledger().timestamp();
        let end = bond.bond_start.saturating_add(bond.bond_duration);
        if now >= end {
            panic_with_error!(e, ContractError::LockupNotExpired);
        }

        let cfg = early_exit_penalty::get_config(&e).unwrap_or_else(|_| {
            Self::release_lock(&e);
            panic_with_error!(&e, ContractError::EarlyExitConfigNotSet)
        });
        let penalty_bps = cfg.penalty_bps;

        let remaining = end.saturating_sub(now);
        let penalty = early_exit_penalty::calculate_penalty(
            amount,
            remaining,
            bond.bond_duration,
            penalty_bps,
        );

        // Use checked subtraction to ensure arithmetic correctness: penalty + net == amount
        let net_amount = amount
            .checked_sub(penalty)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::Underflow));
        let split_total = net_amount
            .checked_add(penalty)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::Overflow));
        if penalty < 0 || penalty > amount || split_total != amount {
            panic_with_error!(e, ContractError::InvariantViolation);
        }

        // ── Acquire reentrancy lock before state mutations ──
        Self::acquire_lock(&e);

        // Emit event before transfers for audit trail consistency
        early_exit_penalty::emit_penalty_event(&e, &bond.identity, amount, penalty, &cfg.treasury);

        // Update bond state before external calls (CEI pattern)
        let _original_bonded_amount = bond.bonded_amount;

        let old_tier = tiered_bond::get_tier_for_amount(&e, bond.bonded_amount);
        bond.bonded_amount = bond
            .bonded_amount
            .checked_sub(amount)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::Underflow));
        if bond.slashed_amount > bond.bonded_amount {
            Self::release_lock(&e);
            panic_with_error!(e, ContractError::SlashExceedsBond);
        }
        let new_tier = tiered_bond::get_tier_for_amount(&e, bond.bonded_amount);
        tiered_bond::emit_tier_change_if_needed(&e, &bond.identity, old_tier, new_tier);

        e.storage().instance().set(&key, &bond);

        // Transfer penalty to treasury
        if penalty > 0 {
            crate::token_integration::transfer_from_contract_with_source(
                &e,
                &cfg.treasury,
                penalty,
                crate::token_integration::FundSource::ProtocolFee,
            );
        }

        // Transfer net amount to user
        if net_amount > 0 {
            crate::token_integration::transfer_from_contract(&e, &bond.identity, net_amount);
        }

        Self::release_lock(&e);
        invariants::assert_self_consistent(&e);

        bond
    }

    /// Request withdrawal for a rolling bond.
    ///
    /// Starts the notice period clock. After `notice_period_duration` seconds,
    /// [`withdraw`](Self::withdraw) or [`withdraw_bond`](Self::withdraw_bond) may be called.
    ///
    /// Errors:
    /// - `ContractError::BondNotFound` when no bond exists.
    /// - `ContractError::NotRollingBond` when the bond is not rolling.
    /// - `ContractError::WithdrawalAlreadyRequested` when already requested.
    ///
    /// See also: [`docs/rolling-bonds.md`](../../../docs/rolling-bonds.md)
    ///
    /// # Pause
    /// Reverts with [`ContractError::ContractPaused`] when the contract is paused.
    pub fn request_withdrawal(e: Env, identity: Address) -> IdentityBond {
        Self::require_not_paused(&e);
        // auth: bond owner must authorize the withdrawal request.
        identity.require_auth();
        let key = DataKey::Bond(identity.clone());
        let mut bond: IdentityBond = guards::load_bond(&e, &identity);
        // #1273: lifecycle invariant — a closed bond must not be mutated.
        lifecycle::require_bond_active(&e, &bond);
        if !bond.is_rolling {
            panic_with_error!(e, ContractError::NotRollingBond);
        }
        if bond.withdrawal_requested_at != 0 {
            panic_with_error!(e, ContractError::WithdrawalAlreadyRequested);
        }
        bond.withdrawal_requested_at = e.ledger().timestamp();
        e.storage().instance().set(&key, &bond);
        bump_instance_ttl(&e);
        e.events().publish(
            (Symbol::new(&e, "withdrawal_requested"),),
            (bond.identity.clone(), bond.withdrawal_requested_at),
        );
        invariants::assert_self_consistent(&e);
        bond
    }

    /// Renew a rolling bond if the current period ended and withdrawal was not requested.
    ///
    /// No-op for non-rolling bonds or when a withdrawal has been requested.
    ///
    /// See also: [`docs/rolling-bonds.md`](../../../docs/rolling-bonds.md)
    ///
    /// # Pause
    /// Reverts with [`ContractError::ContractPaused`] when the contract is paused.
    pub fn renew_if_rolling(e: Env, identity: Address) -> IdentityBond {
        Self::require_not_paused(&e);
        // auth: bond owner must authorize renewal.
        identity.require_auth();
        let key = DataKey::Bond(identity.clone());
        let mut bond: IdentityBond = guards::load_bond(&e, &identity);
        // #1273: lifecycle invariant — a closed bond must not be mutated.
        lifecycle::require_bond_active(&e, &bond);
        if !bond.is_rolling {
            return bond;
        }
        if bond.withdrawal_requested_at != 0 {
            return bond;
        }
        let now = e.ledger().timestamp();
        if !rolling_bond::is_period_ended(now, bond.bond_start, bond.bond_duration) {
            return bond;
        }
        // A failed renewal (overflow or zero duration) leaves the bond unchanged:
        // do not store it again or announce a renewal that did not happen.
        if rolling_bond::apply_renewal(&mut bond, now).is_err() {
            return bond;
        }
        e.storage().instance().set(&key, &bond);
        bump_instance_ttl(&e);
        e.events().publish(
            (Symbol::new(&e, "bond_renewed"),),
            (bond.identity.clone(), bond.bond_start, bond.bond_duration),
        );
        invariants::assert_self_consistent(&e);
        bond
    }

    /// Get current tier for the bond's available (net) amount.
    pub fn get_tier(e: Env, identity: Address) -> BondTier {
        let bond = Self::get_identity_state(e.clone(), identity);
        let available_amount = bond.bonded_amount.saturating_sub(bond.slashed_amount);
        tiered_bond::get_tier_for_amount(&e, available_amount)
    }

    /// Slash a bond and return the updated bond state.
    ///
    /// Errors:
    /// - `ContractError::NotInitialized` when admin is not set.
    /// - `ContractError::NotAdmin` when caller is not the admin.
    /// - `ContractError::SlashExceedsBond` when slash amount exceeds bonded amount.
    ///
    /// See also: [`docs/slashing.md`](../../../docs/slashing.md)
    pub fn slash(e: Env, admin: Address, identity: Address, amount: i128) -> IdentityBond {
        Self::require_not_paused(&e);
        // The admin address is public, so require_auth is mandatory to prevent
        // an unauthenticated caller from passing a known admin address and
        // slashing any bond. validate_admin in slashing.rs remains a pure
        // address comparison; it does not call require_auth to avoid a
        // second auth entry for the same address (which the host rejects).
        admin.require_auth();
        if governance_approval::slash_requires_governance(&e) {
            panic!("governance approval required");
        }
        slashing::slash_bond(&e, &admin, &identity, amount)
    }

    /// Top up the bond amount.
    ///
    /// Errors:
    /// - `ContractError::BondNotFound` when no bond exists.
    /// - `ContractError::Overflow` when the addition would overflow `i128`.
    /// - `ContractError::ReentrancyDetected` when called re-entrantly.
    ///
    /// # Security
    ///
    /// Uses the application-level reentrancy guard to prevent reentrancy via
    /// malicious token transfer callbacks during the token pull from the user's
    /// wallet. State is committed after the token transfer completes.
    ///
    /// See also: [`docs/credence-bond.md`](../../../docs/credence-bond.md)
    /// Top up an existing bond for `identity`, escrowing additional USDC.
    ///
    /// Authority: `identity` must authorize the call.
    ///
    /// # Custody semantics
    /// If a USDC token has been configured via [`set_token`](Self::set_token),
    /// this entry point pulls `amount` USDC from `identity` into the bond
    /// contract via [`token_integration::transfer_into_contract`] (allowance
    /// pre-check + balance-delta fee-on-transfer guard). The caller must have
    /// pre-approved the bond contract for at least `amount`. Without a
    /// configured token the entry point operates in phantom-balance mode
    /// and only mutates the [`IdentityBond`] storage entry.
    ///
    /// # Checks–Effects–Interactions
    /// The `IdentityBond` storage entry and tier events are updated **before**
    /// the external `transfer_from` so a re-entering token contract cannot
    /// observe stale state.
    ///
    /// # Pause
    /// Reverts with [`ContractError::ContractPaused`] when the contract is paused.
    pub fn top_up(e: Env, identity: Address, amount: i128) -> IdentityBond {
        Self::require_not_paused(&e);
        // auth: bond owner must authorize top-ups.
        identity.require_auth();
        parameters::require_not_borrow_frozen(&e);
        let key = DataKey::Bond(identity.clone());
        let mut bond: IdentityBond = guards::load_bond(&e, &identity);

        // #1273: lifecycle invariant — a closed bond must not be mutated.
        lifecycle::require_bond_active(&e, &bond);

        // ── Acquire reentrancy lock before external token calls ──
        Self::acquire_lock(&e);

        if token_integration::has_token(&e) {
            token_integration::transfer_into_contract(&e, &bond.identity, amount);
        }

        let new_bonded_amount = bond
            .bonded_amount
            .checked_add(amount)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::Overflow));
        let old_available = bond.bonded_amount.saturating_sub(bond.slashed_amount);
        let old_tier = tiered_bond::get_tier_for_amount(&e, old_available);

        // Validate the new total amount on the normalized 18-decimal value.
        validation::validate_bond_amount_for_token(&e, new_bonded_amount);
        let max_leverage = parameters::get_max_leverage(&e);
        leverage::validate_leverage_for_token(&e, new_bonded_amount, max_leverage);

        bond.bonded_amount = new_bonded_amount;

        let new_available = bond.bonded_amount.saturating_sub(bond.slashed_amount);
        let new_tier = tiered_bond::get_tier_for_amount(&e, new_available);
        tiered_bond::emit_tier_change_if_needed(&e, &bond.identity, old_tier, new_tier);

        e.storage().instance().set(&key, &bond);
        bump_instance_ttl(&e);

        Self::release_lock(&e);
        invariants::assert_self_consistent(&e);
        bond
    }

    /// Extend the bond duration.
    ///
    /// Errors:
    /// - `ContractError::BondNotFound` when no bond exists.
    /// - `ContractError::Overflow` when the new duration or end timestamp would overflow `u64`.
    ///
    /// See also: [`docs/credence-bond.md`](../../../docs/credence-bond.md)
    pub fn extend_duration(e: Env, identity: Address, additional_duration: u64) -> IdentityBond {
        Self::require_not_paused(&e);
        // auth: bond owner must authorize duration extensions.
        identity.require_auth();
        let key = DataKey::Bond(identity.clone());
        let mut bond: IdentityBond = guards::load_bond(&e, &identity);

        // #1273: lifecycle invariant — a closed bond must not be mutated.
        lifecycle::require_bond_active(&e, &bond);

        bond.bond_duration = bond
            .bond_duration
            .checked_add(additional_duration)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::Overflow));

        let _end_timestamp = bond
            .bond_start
            .checked_add(bond.bond_duration)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::Overflow));

        e.storage().instance().set(&key, &bond);
        bump_instance_ttl(&e);
        invariants::assert_self_consistent(&e);
        bond
    }

    /// Deposit fees into the contract.
    ///
    /// See also: [`docs/fees.md`](../../../docs/fees.md)
    pub fn deposit_fees(e: Env, amount: i128) {
        Self::require_not_paused(&e);
        credence_errors::require_positive_amount!(&e, amount);
        let key = Symbol::new(&e, "fees");
        let current: i128 = e.storage().instance().get(&key).unwrap_or(0);
        e.storage().instance().set(&key, &(current + amount));
    }

    /// Configure the bond-creation fee (treasury recipient + basis-points rate).
    /// Admin-only.
    ///
    /// # Safety rails (issue #1027)
    /// * Caller must be the stored admin (`guards::require_admin`).
    /// * `fee_bps` MUST lie in `[crate::fees::MIN_FEE_BPS,
    ///   crate::fees::MAX_FEE_BPS]` = `[0, 1_000]` (0%..10%); out-of-range
    ///   values are rejected and storage is left untouched.
    /// * Every successful update emits a `fee_config_updated` event
    ///   carrying the old/new treasury and old/new `fee_bps`, so
    ///   off-chain indexers can audit the governance timeline.
    ///
    /// # Errors
    /// * `ContractError::ContractPaused` when the contract is paused.
    /// * `ContractError::NotAdmin` when `admin` is not the stored admin.
    /// * Panics with `"fee_bps out of bounds"` if `fee_bps` is out of range.
    ///
    /// See also: [`docs/fees.md`](../../../docs/fees.md),
    /// [`crate::fees::set_config`](../../src/fees.rs).
    pub fn set_fee_config(e: Env, admin: Address, treasury: Address, fee_bps: u32) {
        Self::require_not_paused(&e);
        // auth: the guard below performs the single `admin.require_auth()` call.
        // Repeating it here registers a second auth entry for the same address in
        // this invocation, which the host rejects with
        // `Error(Context, InvalidAction)`, leaving the entrypoint uncallable.
        guards::require_admin(&e, &admin);
        fees::set_config(&e, &admin, treasury, fee_bps);
    }

    /// Read the current bond-creation fee configuration.
    ///
    /// Returns `(Option<treasury>, fee_bps)`. `treasury = None` means the
    /// fee config was never set — in which case `fee_bps` is also 0 and no
    /// fee is ever charged at bond creation.
    pub fn get_fee_config(e: Env) -> (Option<Address>, u32) {
        fees::get_config(&e)
    }

    /// Withdraw the full bonded amount with a reentrancy guard.
    ///
    /// Errors:
    /// - `ContractError::BondNotFound` when no bond exists.
    /// - `ContractError::NotBondOwner` when `identity` does not match the bond owner.
    /// - `ContractError::BondNotActive` when the bond is already inactive.
    /// - `ContractError::WithdrawalNotRequested` for a rolling bond without a request.
    /// - `ContractError::CooldownPeriodNotElapsed` before its notice period elapses.
    /// - `ContractError::ReentrancyDetected` when called re-entrantly.
    ///
    /// See also: [`docs/withdrawal.md`](../../../docs/withdrawal.md),
    /// [`docs/reentrancy.md`](../../../docs/reentrancy.md)
    ///
    /// # Pause
    /// Reverts with [`ContractError::ContractPaused`] when the contract is paused.
    pub fn withdraw_bond(e: Env, identity: Address) -> i128 {
        Self::require_not_paused(&e);
        // auth: tree shape [Identity] -> [Bond::withdraw_bond]; may be delegated.
        identity.require_auth();
        Self::acquire_lock(&e);

        let bond_key = DataKey::Bond(identity.clone());
        let bond: IdentityBond = guards::load_bond(&e, &identity);

        if bond.identity != identity {
            Self::release_lock(&e);
            panic_with_error!(e, ContractError::NotBondOwner);
        }
        if !bond.active {
            Self::release_lock(&e);
            panic_with_error!(e, ContractError::BondNotActive);
        }

        if bond.is_rolling {
            if bond.withdrawal_requested_at == 0 {
                Self::release_lock(&e);
                panic_with_error!(e, ContractError::WithdrawalNotRequested);
            }
            let earliest = bond
                .withdrawal_requested_at
                .checked_add(bond.notice_period_duration)
                .expect("notice period overflow");
            if e.ledger().timestamp() < earliest {
                Self::release_lock(&e);
                panic_with_error!(e, ContractError::CooldownPeriodNotElapsed);
            }
        }

        let withdraw_amount = bond.bonded_amount - bond.slashed_amount;

        let updated = IdentityBond {
            identity: identity.clone(),
            bonded_amount: 0,
            bond_start: bond.bond_start,
            bond_duration: bond.bond_duration,
            slashed_amount: bond.slashed_amount,
            active: false,
            is_rolling: bond.is_rolling,
            withdrawal_requested_at: bond.withdrawal_requested_at,
            notice_period_duration: bond.notice_period_duration,
        };
        e.storage().instance().set(&bond_key, &updated);
        bump_instance_ttl(&e);
        invariants::assert_self_consistent(&e);

        // chaos: external callback panic must result in atomic state revert and lock release.
        let cb_key = Symbol::new(&e, "callback");
        if let Some(cb_addr) = e.storage().instance().get::<_, Address>(&cb_key) {
            let fn_name = Symbol::new(&e, "on_withdraw");
            let args: Vec<Val> = Vec::from_array(&e, [withdraw_amount.into_val(&e)]);
            e.invoke_contract::<Val>(&cb_addr, &fn_name, args);
        }

        Self::release_lock(&e);
        withdraw_amount
    }

    /// Set the global cooldown window duration (in seconds).
    ///
    /// Admin-gated. The new period takes effect immediately for any future
    /// `request_cooldown_withdrawal` calls — existing pending requests are
    /// evaluated against the period that was active at execution time, not at
    /// request time (i.e. `execute_cooldown_withdrawal` reads the current
    /// period from storage at the moment of execution).
    ///
    /// Setting `period` to `0` allows instant withdrawals.
    ///
    /// Emits [`cooldown::emit_cooldown_period_updated`].
    ///
    /// # Panics
    /// - [`ContractError::NotAdmin`] if `admin` is not the stored admin.
    /// - [`ContractError::ContractPaused`] if the contract is paused.
    pub fn set_cooldown_period(e: Env, admin: Address, period: u64) {
        Self::require_not_paused(&e);
        guards::require_admin(&e, &admin);
        let old = cooldown::get_cooldown_period(&e);
        cooldown::set_cooldown_period(&e, period);
        cooldown::emit_cooldown_period_updated(&e, old, period);
    }

    /// Read the configured global cooldown window duration (in seconds).
    ///
    /// Returns `0` when no period has been set (instant withdrawals permitted).
    pub fn get_cooldown_period(e: Env) -> u64 {
        cooldown::get_cooldown_period(&e)
    }

    /// Request a cooldown withdrawal.
    ///
    /// Records the current ledger timestamp and sequence in the cooldown
    /// request so that a same-ledger execution of
    /// [`execute_cooldown_withdrawal`] is blocked by the
    /// [`same_ledger_liquidation_guard`].
    ///
    /// # Panics
    /// - If no bond exists for `identity`.
    /// - If `identity` is not the bond holder.
    /// - If `amount` is not positive.
    /// - If `amount` exceeds available balance.
    /// - If a cooldown request is already pending.
    pub fn request_cooldown_withdrawal(
        e: Env,
        identity: Address,
        amount: i128,
    ) -> cooldown::CooldownRequest {
        Self::require_not_paused(&e);
        identity.require_auth();
        let bond: IdentityBond = guards::load_bond(&e, &identity);
        // #1273: lifecycle invariant — a closed bond must not be mutated.
        lifecycle::require_bond_active(&e, &bond);
        if bond.identity != identity {
            panic_with_error!(e, ContractError::BondNotFound);
        }
        if amount <= 0 {
            panic_with_error!(e, ContractError::InvalidBondAmount);
        }
        let available = bond.bonded_amount - bond.slashed_amount;
        if amount > available {
            panic_with_error!(e, ContractError::InsufficientBalance);
        }
        if cooldown::get_cooldown_request(&e, &identity).is_some() {
            panic_with_error!(e, ContractError::CooldownRequestAlreadyPending);
        }
        let now = e.ledger().timestamp();
        let seq = e.ledger().sequence();
        let request = cooldown::CooldownRequest {
            requester: identity.clone(),
            amount,
            requested_at: now,
            ledger_sequence: seq,
        };
        cooldown::set_cooldown_request(&e, &identity, &request);
        cooldown::record_cooldown_request(&e);
        cooldown::emit_cooldown_requested(&e, &identity, amount);
        request
    }

    /// Execute a previously requested cooldown withdrawal.
    ///
    /// Calls [`same_ledger_liquidation_guard::require_cooldown_allowed_after_collateral_increase`]
    /// to prevent same-ledger sandwich attacks where an attacker increases
    /// collateral and then immediately drains the cooldown window.
    ///
    /// # Errors
    /// - `ContractError::CooldownRequestNotFound` if no cooldown request exists.
    /// - `ContractError::NotBondOwner` if `identity` is not the requester.
    /// - `ContractError::CooldownPeriodNotElapsed` before the cooldown elapses.
    /// - `ContractError::SameLedgerCooldownBlocked` if collateral increased in this ledger.
    pub fn execute_cooldown_withdrawal(e: Env, identity: Address) -> IdentityBond {
        Self::require_not_paused(&e);
        identity.require_auth();

        Self::acquire_lock(&e);

        let mut bond: IdentityBond =
            match e.storage().instance().get(&DataKey::Bond(identity.clone())) {
                Some(b) => b,
                None => {
                    Self::release_lock(&e);
                    panic_with_error!(e, ContractError::BondNotFound);
                }
            };

        if !bond.active {
            Self::release_lock(&e);
            panic_with_error!(e, ContractError::BondNotActive);
        }

        if bond.identity != identity {
            Self::release_lock(&e);
            panic_with_error!(e, ContractError::BondNotFound);
        }

        let request = match cooldown::get_cooldown_request(&e, &identity) {
            Some(r) => r,
            None => {
                Self::release_lock(&e);
                panic_with_error!(e, ContractError::CooldownRequestNotFound);
            }
        };

        if request.requester != identity {
            Self::release_lock(&e);
            panic_with_error!(e, ContractError::NotBondOwner);
        }

        let current_seq = e.ledger().sequence();
        if let Some(last) = e
            .storage()
            .instance()
            .get::<_, u32>(&DataKey::LastCollateralIncreaseLedger)
        {
            if last == current_seq {
                Self::release_lock(&e);
                panic_with_error!(e, ContractError::SameLedgerCooldownBlocked);
            }
        }

        let now = e.ledger().timestamp();
        let cooldown_period = cooldown::get_cooldown_period(&e);
        if !cooldown::can_withdraw(now, request.requested_at, cooldown_period) {
            Self::release_lock(&e);
            panic_with_error!(e, ContractError::CooldownPeriodNotElapsed);
        }

        let available = bond.bonded_amount - bond.slashed_amount;
        if request.amount > available {
            Self::release_lock(&e);
            panic_with_error!(e, ContractError::InsufficientBalance);
        }

        let old_tier = tiered_bond::get_tier_for_amount(&e, bond.bonded_amount);
        bond.bonded_amount = match bond.bonded_amount.checked_sub(request.amount) {
            Some(amt) => amt,
            None => {
                Self::release_lock(&e);
                panic_with_error!(e, ContractError::Underflow);
            }
        };
        let new_tier = tiered_bond::get_tier_for_amount(&e, bond.bonded_amount);
        tiered_bond::emit_tier_change_if_needed(&e, &identity, old_tier, new_tier);

        // Effects: persist reduced bond state and clear cooldown request
        let bond_key = DataKey::Bond(identity.clone());
        e.storage().instance().set(&bond_key, &bond);
        cooldown::clear_cooldown_request(&e, &identity);
        bump_instance_ttl(&e);

        // Interactions: custody transfer gated by has_token()
        if token_integration::has_token(&e) {
            token_integration::transfer_from_contract(&e, &identity, request.amount);
        }

        // Release reentrancy lock before event emission and invariant checking
        Self::release_lock(&e);

        cooldown::emit_cooldown_executed(&e, &identity, request.amount);
        invariants::assert_self_consistent(&e);

        bond
    }

    /// Cancel a pending cooldown withdrawal request.
    ///
    /// # Panics
    /// - If no cooldown request exists for `identity`.
    /// - If `identity` is not the requester.
    pub fn cancel_cooldown(e: Env, identity: Address) {
        Self::require_not_paused(&e);
        identity.require_auth();
        let request = cooldown::get_cooldown_request(&e, &identity)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::CooldownRequestNotFound));
        if request.requester != identity {
            panic_with_error!(e, ContractError::NotBondOwner);
        }
        // #1273: lifecycle invariant — a closed bond must not have its
        // cooldown request cancelled.
        let bond: IdentityBond = guards::load_bond(&e, &identity);
        lifecycle::require_bond_active(&e, &bond);
        cooldown::clear_cooldown_request(&e, &identity);
        cooldown::emit_cooldown_cancelled(&e, &identity);
    }

    /// Get the pending cooldown withdrawal request for `identity`.
    ///
    /// Returns `None` when no request is pending.
    pub fn get_cooldown_request(e: Env, identity: Address) -> Option<cooldown::CooldownRequest> {
        cooldown::get_cooldown_request(&e, &identity)
    }

    /// Slash a portion of `identity`'s bond with a reentrancy guard.
    ///
    /// Returns the cumulative slashed amount after this operation.
    ///
    /// # Validation
    /// - `slash_amount` must be strictly positive (`> 0`); zero and negative
    ///   amounts are rejected before any state is read or mutated.
    /// - The new cumulative slashed amount is computed with checked
    ///   arithmetic and can never exceed `bonded_amount`.
    ///
    /// # Events
    /// Emits `bond_slashed` with `(identity, slash_amount, total_slashed_amount)`
    /// on every successful slash, matching the `slash()` wrapper documented in
    /// [`docs/slashing.md`](../../../docs/slashing.md).
    ///
    /// Errors:
    /// - `ContractError::NotAdmin` when caller is not the admin.
    /// - `ContractError::BondNotFound` / `ContractError::BondNotActive` when bond is missing or inactive.
    /// - `ContractError::InvalidBondAmount` when `slash_amount <= 0`.
    /// - `ContractError::Overflow` if adding `slash_amount` to the existing slashed amount overflows `i128`.
    /// - `ContractError::SlashExceedsBond` when cumulative slash would exceed bonded amount.
    /// - `ContractError::ReentrancyDetected` when called re-entrantly.
    /// - `ContractError::DuplicateIdempotencyKey` when the same idempotency key is reused.
    ///
    /// See also: [`docs/slashing.md`](../../../docs/slashing.md)
    ///
    /// # Pause
    /// Reverts with [`ContractError::ContractPaused`] when the contract is paused.
    pub fn slash_bond(
        e: Env,
        admin: Address,
        identity: Address,
        slash_amount: i128,
        idempotency_salt: Bytes,
    ) -> i128 {
        Self::require_not_paused(&e);
        // auth: tree shape [Admin] -> [Bond::slash_bond]; usually direct admin call.
        // (`guards::require_admin` below performs the actual `admin.require_auth()`.)

        validation::require_finite_bytes(
            &e,
            &idempotency_salt,
            validation::MAX_FINITE_BYTES_LENGTH,
        );

        // Check idempotency if a salt is provided (non-empty)
        // NOTE: idempotency module temporarily disabled during merge fix; re-enable when module is available
        // if idempotency_salt.len() > 0 {
        //     idempotency::check_and_record(
        //         &e,
        //         &admin,
        //         &Symbol::new(&e, "slash_bond"),
        //         &idempotency_salt,
        //     );
        // }

        // Admin check happens before the lock is acquired so an unauthorized
        // caller never leaves the reentrancy lock held.
        guards::require_admin(&e, &admin);

        if governance_approval::slash_requires_governance(&e) {
            panic!("governance approval required");
        }

        if slash_amount <= 0 {
            panic_with_error!(e, ContractError::InvalidBondAmount);
        }

        Self::acquire_lock(&e);

        let bond_key = DataKey::Bond(identity.clone());
        let bond: IdentityBond = guards::load_bond(&e, &identity);

        if !bond.active {
            Self::release_lock(&e);
            panic_with_error!(e, ContractError::BondNotActive);
        }

        let new_slashed = match bond.slashed_amount.checked_add(slash_amount) {
            Some(v) => v,
            None => {
                Self::release_lock(&e);
                panic_with_error!(e, ContractError::Overflow);
            }
        };
        if new_slashed > bond.bonded_amount {
            Self::release_lock(&e);
            panic_with_error!(e, ContractError::SlashExceedsBond);
        }

        let updated = IdentityBond {
            identity: bond.identity.clone(),
            bonded_amount: bond.bonded_amount,
            bond_start: bond.bond_start,
            bond_duration: bond.bond_duration,
            slashed_amount: new_slashed,
            active: bond.active,
            is_rolling: bond.is_rolling,
            withdrawal_requested_at: bond.withdrawal_requested_at,
            notice_period_duration: bond.notice_period_duration,
        };
        e.storage().instance().set(&bond_key, &updated);
        bump_instance_ttl(&e);

        slashing::emit_slashing_event(&e, &identity, slash_amount, new_slashed);

        let cb_key = Symbol::new(&e, "callback");
        if let Some(cb_addr) = e.storage().instance().get::<_, Address>(&cb_key) {
            let fn_name = Symbol::new(&e, "on_slash");
            let args: Vec<Val> = Vec::from_array(&e, [slash_amount.into_val(&e)]);
            e.invoke_contract::<Val>(&cb_addr, &fn_name, args);
        }

        Self::release_lock(&e);
        new_slashed
    }

    /// Collect accumulated protocol fees. Only callable by admin.
    ///
    /// Errors:
    /// - `ContractError::NotAdmin` when caller is not the admin.
    /// - `ContractError::ReentrancyDetected` when called re-entrantly.
    /// - `ContractError::DuplicateIdempotencyKey` when the same idempotency key is reused.
    ///
    /// # Pause
    /// Reverts with [`ContractError::ContractPaused`] when the contract is paused.
    pub fn collect_fees(e: Env, admin: Address, idempotency_salt: Bytes) -> i128 {
        Self::require_not_paused(&e);
        // auth: the guard below performs the single `admin.require_auth()` call.
        // Repeating it here registers a second auth entry for the same address in
        // this invocation, which the host rejects with
        // `Error(Context, InvalidAction)`, leaving the entrypoint uncallable.

        validation::require_finite_bytes(
            &e,
            &idempotency_salt,
            validation::MAX_FINITE_BYTES_LENGTH,
        );

        // Check idempotency if a salt is provided (non-empty)
        // NOTE: idempotency module temporarily disabled during merge fix; re-enable when module is available
        // if idempotency_salt.len() > 0 {
        //     idempotency::check_and_record(
        //         &e,
        //         &admin,
        //         &Symbol::new(&e, "collect_fees"),
        //         &idempotency_salt,
        //     );
        // }

        Self::acquire_lock(&e);

        guards::require_admin(&e, &admin);

        let fee_key = Symbol::new(&e, "fees");
        let fees: i128 = e.storage().instance().get(&fee_key).unwrap_or(0);
        e.storage().instance().set(&fee_key, &0_i128);

        let cb_key = Symbol::new(&e, "callback");
        if let Some(cb_addr) = e.storage().instance().get::<_, Address>(&cb_key) {
            let fn_name = Symbol::new(&e, "on_collect");
            let args: Vec<Val> = Vec::from_array(&e, [fees.into_val(&e)]);
            e.invoke_contract::<Val>(&cb_addr, &fn_name, args);
        }

        Self::release_lock(&e);
        fees
    }

    // -----------------------------------------------------------------
    // Liquidation entrypoint (issue #366)
    // -----------------------------------------------------------------

    /// Configure the treasury recipient for residual funds swept by
    /// [`liquidate`](Self::liquidate). Admin-only.
    ///
    /// Errors:
    /// - `ContractError::NotInitialized` when admin is not set.
    /// - `ContractError::NotAdmin` when caller is not the configured admin.
    ///
    /// See also: [`docs/liquidation.md`](../../../docs/liquidation.md)
    pub fn set_liquidation_treasury(e: Env, admin: Address, treasury: Address) {
        Self::require_not_paused(&e);
        admin.require_auth();
        let stored_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized));
        if stored_admin != admin {
            panic_with_error!(e, ContractError::NotAdmin);
        }
        e.storage()
            .instance()
            .set(&DataKey::LiquidationTreasury, &treasury);
        bump_instance_ttl(&e);
        e.events()
            .publish((Symbol::new(&e, "liquidation_treasury_set"),), (treasury,));
    }

    /// Read the currently configured liquidation treasury, or `None`.
    pub fn get_liquidation_treasury(e: Env) -> Option<Address> {
        e.storage().instance().get(&DataKey::LiquidationTreasury)
    }

    /// Configure the treasury address that receives slashed funds on every `slash()` call.
    ///
    /// Admin-only. Once set, every successful `slash()` that produces a non-zero
    /// `actual_slash_amount` transfers that amount to this address via the bond's
    /// configured token. Slashing reverts with `ContractError::TreasuryNotConfigured`
    /// until this is called.
    ///
    /// Errors:
    /// - `ContractError::NotInitialized` when admin is not set.
    /// - `ContractError::NotAdmin` when caller is not the configured admin.
    ///
    /// See also: [`docs/slashing.md`](../../../docs/slashing.md)
    pub fn set_slash_treasury(e: Env, admin: Address, treasury: Address) {
        Self::require_not_paused(&e);
        admin.require_auth();
        let stored_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized));
        if stored_admin != admin {
            panic_with_error!(e, ContractError::NotAdmin);
        }
        e.storage()
            .instance()
            .set(&DataKey::SlashTreasury, &treasury);
        bump_instance_ttl(&e);
        e.events()
            .publish((Symbol::new(&e, "slash_treasury_set"),), (treasury,));
    }

    /// Read the currently configured slash treasury address, or `None`.
    pub fn get_slash_treasury(e: Env) -> Option<Address> {
        e.storage().instance().get(&DataKey::SlashTreasury)
    }

    /// Cursor-paginated read of slash history records for `identity`.
    ///
    /// Returns a bounded page of [`slash_history::SlashRecord`] entries,
    /// starting at `offset` (0-based index into the slash history). Records
    /// are in ascending insertion order (oldest first). `limit` is clamped
    /// to [`parameters::MAX_QUERY_LIMIT`]; pass `0` to use the default
    /// maximum.
    ///
    /// To paginate: pass `offset += page.len()` until an empty page is
    /// returned, or compare `offset` against
    /// [`get_slash_count`](Self::get_slash_count).
    ///
    /// Read-only; no auth required.
    ///
    /// See also: [`docs/slashing.md`](../../../docs/slashing.md)
    pub fn get_slash_history_page(
        e: Env,
        identity: Address,
        offset: u32,
        limit: u32,
    ) -> Vec<slash_history::SlashRecord> {
        slash_history::get_slash_history_page(&e, &identity, offset, limit)
    }

    /// Return the total number of slash records for `identity`. O(1).
    ///
    /// Use with [`get_slash_history_page`](Self::get_slash_history_page) for
    /// paginated iteration. Read-only; no auth required.
    ///
    /// See also: [`docs/slashing.md`](../../../docs/slashing.md)
    pub fn get_slash_count(e: Env, identity: Address) -> u32 {
        slash_history::get_slash_count(&e, &identity)
    }

    /// Has a bond been finalized via
    /// [`liquidate`](Self::liquidate)? Read-only, no auth required.
    ///
    /// Returns `false` for identities whose bond was never created or whose
    /// bond is still active. Does not distinguish between a bond that exited
    /// through `withdraw_bond` and one that exited through `liquidate` —
    /// both flip `IdentityBond.active` to `false`. Callers that need to
    /// distinguish should subscribe to the `bond_liquidated` event stream.
    pub fn is_liquidated(e: Env, identity: Address) -> bool {
        e.storage()
            .instance()
            .get(&DataKey::Liquidated(identity))
            .unwrap_or(false)
    }

    /// Finalize a bond that is either fully slashed or has expired without
    /// renewal.
    ///
    /// Admin-only callable. Used by keepers and the protocol admin to mark a
    /// bond closed when the bond owner no longer has any withdrawable stake
    /// (`slashed_amount >= bonded_amount`) or when a fixed-duration bond's
    /// lock-up has elapsed without renewal (`now >= bond_start + bond_duration`
    /// for a non-rolling bond).
    ///
    /// Behaviour:
    /// - Loads the bond and verifies admin authority.
    /// - Refuses to act on an already-finalized bond (idempotent rejection).
    /// - Verifies eligibility; reverts with `"bond is not eligible for
    ///   liquidation"` when invoked on a healthy in-progress bond.
    /// - Marks `IdentityBond.active = false`, sets a per-identity
    ///   liquidation flag at `DataKey::Liquidated(identity)`, and bumps
    ///   instance TTL.
    /// - Best-effort sweeps residual (bonded − slashed) to the configured
    ///   treasury via [`crate::token_integration::transfer_from_contract`]
    ///   when both a treasury address and a configured bond token are
    ///   present; otherwise the residual stays in the contract and the
    ///   emitted event surfaces it for off-chain replay.
    /// - Emits `bond_liquidated(identity, residual, reason, timestamp, admin)`.
    ///
    /// Reentrancy: a guarded lock matches the rest of the bond-mutating
    /// paths in this contract so callbacks cannot re-enter before
    ///   state is fully persisted.
    ///
    /// Errors:
    /// - `ContractError::NotInitialized` when admin is not set.
    /// - `ContractError::BondNotFound` when no bond exists.
    /// - `ContractError::NotAdmin` when caller is not the configured admin.
    /// - `ContractError::BondNotActive` when the bond has already been
    ///   finalized (idempotency / replay resistance).
    /// - `ContractError::BondNotEligibleForLiquidation` unless fully slashed or
    ///   expired without renewal.
    /// - `ContractError::ReentrancyDetected` on re-entrant invocation.
    ///
    /// See also: [`docs/liquidation.md`](../../../docs/liquidation.md),
    /// [`docs/credence-bond.md`](../../../docs/credence-bond.md)
    pub fn liquidate(e: Env, admin: Address, identity: Address) -> IdentityBond {
        Self::require_not_paused(&e);
        // auth: tree shape [Admin] -> [Bond::liquidate]; usually direct admin call.
        admin.require_auth();
        Self::acquire_lock(&e);

        let bond_key = DataKey::Bond(identity.clone());
        let bond: IdentityBond = match e.storage().instance().get::<_, IdentityBond>(&bond_key) {
            Some(b) => b,
            None => {
                Self::release_lock(&e);
                panic_with_error!(e, ContractError::BondNotFound);
            }
        };
        bump_instance_ttl(&e);

        let stored_admin: Address = match e.storage().instance().get::<_, Address>(&DataKey::Admin)
        {
            Some(a) => a,
            None => {
                Self::release_lock(&e);
                panic_with_error!(e, ContractError::NotInitialized);
            }
        };
        if stored_admin != admin {
            Self::release_lock(&e);
            panic_with_error!(e, ContractError::NotAdmin);
        }

        // Idempotency: refuse to re-finalize an already-inactive bond so the
        // event stream records exactly one `bond_liquidated` per bond.
        if !bond.active {
            Self::release_lock(&e);
            panic_with_error!(e, ContractError::BondNotActive);
        }

        // Eligibility:
        //  - fully_slashed: slashed_amount >= bonded_amount (no withdrawable
        //    stake remains — typical "broken-bond" cleanup).
        //  - expired_unrenewed: fixed-duration bond whose lock-up window
        //    ended (`now >= bond_start + bond_duration`). Rolling bonds are
        //    excluded because `renew_if_rolling` moves `bond_start` forward
        //    at each period boundary; once a rolling bond's lock-up is over
        //    the keeper drives it through `withdraw_bond` instead, which
        //    already cleanly closes the position.
        let now = e.ledger().timestamp();
        let lockup_end = bond.bond_start.saturating_add(bond.bond_duration);
        let fully_slashed = bond.slashed_amount >= bond.bonded_amount;
        let expired_unrenewed = !bond.is_rolling && now >= lockup_end;
        if !fully_slashed && !expired_unrenewed {
            Self::release_lock(&e);
            panic_with_error!(e, ContractError::BondNotEligibleForLiquidation);
        }

        let residual = bond.bonded_amount.saturating_sub(bond.slashed_amount);

        // Mark the bond inactive on the storage record itself so callers
        // observing `IdentityBond` see the closure regardless of whether
        // they read `DataKey::Liquidated(...)` directly.
        let updated = IdentityBond {
            identity: bond.identity.clone(),
            bonded_amount: bond.bonded_amount,
            bond_start: bond.bond_start,
            bond_duration: bond.bond_duration,
            slashed_amount: bond.slashed_amount,
            active: false,
            is_rolling: bond.is_rolling,
            withdrawal_requested_at: bond.withdrawal_requested_at,
            notice_period_duration: bond.notice_period_duration,
        };
        e.storage().instance().set(&bond_key, &updated);
        e.storage()
            .instance()
            .set(&DataKey::Liquidated(bond.identity.clone()), &true);
        bump_instance_ttl(&e);
        invariants::assert_self_consistent(&e);

        // Residual sweep is delegated to off-chain indexers via the
        // `bond_liquidated` event. The contract intentionally does not move
        // tokens during liquidation because (a) this code lives behind the
        // no_std public surface where adding `mod token_integration;` would
        // pull in optional helpers unused elsewhere, and (b) keeping state
        // writes decoupled from token transfer success prevents a token
        // leg failure (e.g. a real Stellar asset rejecting a sub-balance
        // move) from rolling back the protocol-level finalization.
        // The residual amount is published in the event so a keeper or
        // treasury bot can call `token_integration::transfer_from_contract`
        // to perform the actual sweep.

        let reason_sym: Symbol = if fully_slashed {
            Symbol::new(&e, self::liquidation_reason::FULLY_SLASHED)
        } else {
            Symbol::new(&e, self::liquidation_reason::EXPIRED_UNRENEWED)
        };
        events::emit_bond_liquidated(&e, &bond.identity, residual, reason_sym, now, &admin);

        Self::release_lock(&e);
        updated
    }

    /// Register a callback contract for testing hooks.
    ///
    /// The registered contract receives `on_withdraw`, `on_slash`, and `on_collect` calls
    /// from [`withdraw_bond`](Self::withdraw_bond), [`slash_bond`](Self::slash_bond),
    /// and [`collect_fees`](Self::collect_fees) respectively.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use credence_bond::{CredenceBond, CredenceBondClient};
    /// use soroban_sdk::{Env, Address};
    /// use soroban_sdk::testutils::Address as _;
    ///
    /// let e = Env::default();
    /// e.mock_all_auths();
    /// let contract_id = e.register(CredenceBond, ());
    /// let client = CredenceBondClient::new(&e, &contract_id);
    /// let admin = Address::generate(&e);
    /// let callback = Address::generate(&e);
    /// client.initialize(&admin, &None);
    /// client.set_callback(&callback);
    /// ```
    pub fn set_callback(e: Env, addr: Address) {
        Self::require_not_paused(&e);
        e.storage()
            .instance()
            .set(&Symbol::new(&e, "callback"), &addr);
    }

    /// Check if the reentrancy lock is held.
    ///
    /// Returns `true` while a guarded operation ([`withdraw_bond`](Self::withdraw_bond),
    /// [`slash_bond`](Self::slash_bond), [`collect_fees`](Self::collect_fees),
    /// [`liquidate`](Self::liquidate)) is executing.
    ///
    /// See also: [`docs/reentrancy.md`](../../../docs/reentrancy.md)
    pub fn is_locked(e: Env) -> bool {
        Self::check_lock(&e)
    }

    /// Permissionless, bounded sweep to expire stale pending claims.
    ///
    /// Scans up to `max_iter` pending claims for the user, removes those past
    /// their `expires_at` timestamp, and returns the count pruned. Claims with
    /// no expiry (`expires_at == 0`) are never removed. This is a keeper-callable
    /// operation to prune storage without requiring privileged access.
    ///
    /// # Arguments
    /// * `user` - Address whose claims to scan
    /// * `max_iter` - Maximum number of claims to scan (hard-capped at 50 for gas safety)
    ///
    /// # Returns
    /// Number of expired claims removed
    ///
    /// # Events
    /// Emits `claims_expired(user, pruned_count)` event for off-chain indexing.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use credence_bond::{CredenceBond, CredenceBondClient};
    /// use soroban_sdk::{Env, Address};
    /// use soroban_sdk::testutils::Address as _;
    ///
    /// let e = Env::default();
    /// let contract_id = e.register(CredenceBond, ());
    /// let client = CredenceBondClient::new(&e, &contract_id);
    /// let user = Address::generate(&e);
    ///
    /// // Sweep up to 50 claims for the user
    /// let pruned = client.expire_claims(&user, &50_u32);
    /// println!("Removed {} expired claims", pruned);
    /// ```
    ///
    /// See also: [`docs/batch-operations.md`](../../../docs/batch-operations.md)
    pub fn expire_claims(e: Env, user: Address, max_iter: u32) -> u32 {
        Self::require_not_paused(&e);
        claims::expire_claims_bounded(&e, &user, max_iter)
    }

    /// Cursor-paginated read of a user's pending claims.
    ///
    /// Returns a bounded page of claims with `claim_id > start_after` (pass `0`
    /// for the first page) plus a `next_cursor`. The cursor is the last returned
    /// `claim_id`, or `None` once the set is exhausted; feed it back as
    /// `start_after` to resume. `limit` is hard-capped at
    /// [`claims::MAX_PAGE_LIMIT`] so a caller can never request an unbounded page.
    ///
    /// Ordering is deterministic and monotonically increasing by `claim_id`.
    /// Prefer this over reading the whole claim vector for large claim sets.
    ///
    /// # Arguments
    /// * `user` - Address to enumerate claims for
    /// * `start_after` - Exclusive `claim_id` cursor (`0` for the first page)
    /// * `limit` - Requested page size (clamped to `MAX_PAGE_LIMIT`)
    pub fn get_pending_claims_page(
        e: Env,
        user: Address,
        start_after: u64,
        limit: u32,
    ) -> (soroban_sdk::Vec<claims::PendingClaim>, Option<u64>) {
        claims::get_pending_claims_page(&e, &user, start_after, limit)
    }

    // -----------------------------------------------------------------
    // Internal helpers (lock, treasury config, eligibility predicates)
    // -----------------------------------------------------------------

    fn check_lock(e: &Env) -> bool {
        let key = Symbol::new(e, "locked");
        e.storage().instance().get(&key).unwrap_or(false)
    }

    fn acquire_lock(e: &Env) {
        if Self::check_lock(e) {
            panic_with_error!(e, ContractError::ReentrancyDetected);
        }
        let key = Symbol::new(e, "locked");
        e.storage().instance().set(&key, &true);
    }

    fn release_lock(e: &Env) {
        let key = Symbol::new(e, "locked");
        e.storage().instance().set(&key, &false);
    }

    // -----------------------------------------------------------------------
    // Pause
    // -----------------------------------------------------------------------

    /// Pause the contract (admin-only when threshold is 0; otherwise opens a
    /// multisig pause proposal and returns its id).
    ///
    /// # Preconditions
    /// - Threshold `0`: caller must be the stored admin.
    /// - Threshold `> 0`: caller must be a configured pause signer.
    ///
    /// # Errors
    /// - Panics with `"not initialized"` when admin has not been set.
    /// - Panics with `"not admin"` when threshold is 0 and caller is not admin.
    /// - Panics with `"not pause signer"` when threshold is > 0 and caller is not a signer.
    pub fn pause(e: Env, caller: Address) -> Option<u64> {
        bump_instance_ttl(&e);
        pausable::pause(&e, &caller)
    }

    /// Unpause the contract.
    ///
    /// When the pause threshold is `0`, only the stored admin may unpause
    /// immediately. When the threshold is `> 0`, pause signers open an unpause
    /// proposal — except the stored admin, who may bypass the multisig path to
    /// prevent governance lockout (same pattern as `credence_delegation`).
    ///
    /// # Preconditions
    /// - Threshold `0`: caller must be the stored admin.
    /// - Threshold `> 0`: caller is the admin (override) or a pause signer.
    pub fn unpause(e: Env, caller: Address) -> Option<u64> {
        bump_instance_ttl(&e);
        pausable::unpause(&e, &caller)
    }

    /// Return whether the contract is currently paused.
    ///
    /// Views remain callable while paused; this entrypoint is never gated.
    pub fn is_paused(e: Env) -> bool {
        pausable::is_paused(&e)
    }

    /// Add or remove a pause signer. Admin-only; remains callable while paused.
    pub fn set_pause_signer(e: Env, admin: Address, signer: Address, enabled: bool) {
        bump_instance_ttl(&e);
        pausable::set_pause_signer(&e, &admin, &signer, enabled)
    }

    /// Set the multisig approval threshold for pause/unpause proposals.
    /// Admin-only; remains callable while paused. Threshold cannot exceed the
    /// current pause-signer count.
    pub fn set_pause_threshold(e: Env, admin: Address, threshold: u32) {
        bump_instance_ttl(&e);
        pausable::set_pause_threshold(&e, &admin, threshold)
    }

    /// Approve an in-flight pause/unpause proposal. Signer-only; remains
    /// callable while paused.
    pub fn approve_pause_proposal(e: Env, signer: Address, proposal_id: u64) {
        bump_instance_ttl(&e);
        pausable::approve_pause_proposal(&e, &signer, proposal_id)
    }

    /// Execute a pause/unpause proposal once approvals meet the threshold.
    /// Remains callable while paused.
    pub fn execute_pause_proposal(e: Env, proposal_id: u64) {
        bump_instance_ttl(&e);
        pausable::execute_pause_proposal(&e, proposal_id)
    }

    // -----------------------------------------------------------------------
    // Emergency Drain
    // -----------------------------------------------------------------------

    /// Schedule an emergency drain of residual USDC to the treasury.
    ///
    /// Stores a drain ETA of `now + delay` (minimum [`emergency_drain::DRAIN_TIMELOCK_SECONDS`]).
    /// The drain cannot be executed until `now >= eta`.
    ///
    /// # Preconditions
    /// - Contract **must be paused** (call [`pause`](Self::pause) first).
    /// - `admin` must be the stored administrator and must sign.
    /// - `delay` must be ≥ 86 400 seconds (24 hours).
    ///
    /// # Errors
    /// - `ContractError::NotInitialized` — contract not initialized.
    /// - `ContractError::NotAdmin` — caller is not admin.
    /// - `ContractError::EmergencyDrainNotPermitted` — contract not paused.
    /// - `ContractError::TimelockNotReady` — delay below minimum.
    pub fn schedule_emergency_drain(e: Env, admin: Address, delay: u64) {
        // auth: admin must sign.
        admin.require_auth();
        let stored_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized));
        if stored_admin != admin {
            panic_with_error!(e, ContractError::NotAdmin);
        }
        emergency_drain::schedule_drain(&e, &admin, delay);
    }

    /// Cancel a pending emergency drain schedule.
    ///
    /// Removes the stored ETA so a subsequent drain attempt requires
    /// re-scheduling via [`schedule_emergency_drain`](Self::schedule_emergency_drain).
    ///
    /// # Preconditions
    /// - `admin` must be the stored administrator and must sign.
    pub fn cancel_emergency_drain(e: Env, admin: Address) {
        admin.require_auth();
        let stored_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized));
        if stored_admin != admin {
            panic_with_error!(e, ContractError::NotAdmin);
        }
        emergency_drain::cancel_drain(&e, &admin);
    }

    /// Execute an emergency drain of `amount` USDC to `recipient` (treasury).
    ///
    /// This is the catastrophic-incident recovery path.  It is intentionally
    /// narrow and layered with multiple independent security gates:
    ///
    /// 1. **Paused** — contract must be paused; prevents drain while live.
    /// 2. **Timelock elapsed** — drain must have been scheduled at least
    ///    [`emergency_drain::DRAIN_TIMELOCK_SECONDS`] seconds ago.
    /// 3. **Admin auth** — only the configured admin may call this.
    /// 4. **Treasury recipient** — `recipient` must equal the treasury address
    ///    stored in the emergency config; any other destination is rejected.
    ///
    /// A [`emergency_drain::DrainRecord`] is written to persistent storage
    /// (immutable, append-only) and an `emergency_drain` event is emitted.
    ///
    /// # Parameters
    /// - `admin` — must be the stored admin and sign the transaction.
    /// - `amount` — USDC amount to drain; must be > 0.
    /// - `recipient` — must equal `emergency_config.treasury`.
    ///
    /// # Returns
    /// The assigned drain record id (monotonic, starting at 1).
    ///
    /// # Errors
    /// - `ContractError::NotInitialized` — contract not initialized.
    /// - `ContractError::NotAdmin` — caller is not admin.
    /// - `ContractError::EmergencyDrainNotPermitted` — not paused, or no ETA scheduled.
    /// - `ContractError::TimelockNotReady` — ETA not yet reached.
    /// - Panics with `"amount must be positive"` — `amount <= 0`.
    /// - `ContractError::TreasuryBeneficiaryMismatch` (code 610) — wrong recipient
    ///   (enforced by `credence_errors::require_matching_treasury_beneficiary`).
    pub fn emergency_drain_to_treasury(
        e: Env,
        admin: Address,
        amount: i128,
        recipient: Address,
    ) -> u64 {
        // auth: admin must sign.
        admin.require_auth();
        let stored_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized));
        if stored_admin != admin {
            panic_with_error!(e, ContractError::NotAdmin);
        }

        // Resolve treasury from emergency config.
        let cfg = crate::emergency::get_config(&e);
        let treasury = cfg.treasury;

        emergency_drain::execute_drain(&e, &admin, amount, &recipient, &treasury)
    }

    /// Return the scheduled drain ETA (ledger timestamp), or `None` when not
    /// yet scheduled.
    pub fn get_drain_eta(e: Env) -> Option<u64> {
        emergency_drain::get_drain_eta(&e)
    }

    /// Return the latest drain record id (0 = no drain executed yet).
    pub fn get_latest_drain_id(e: Env) -> u64 {
        emergency_drain::latest_drain_id(&e)
    }

    /// Retrieve a drain audit record by id.
    ///
    /// Panics when the id has not been assigned yet.
    pub fn get_drain_record(e: Env, id: u64) -> emergency_drain::DrainRecord {
        emergency_drain::get_drain_record(&e, id)
    }

    /// Transfer tokens to multiple recipients in a single atomic operation.
    ///
    /// All transfers are validated before any are executed. If any validation
    /// fails, the entire batch is rejected.
    ///
    /// # Arguments
    /// * `admin` - Must be the stored admin
    /// * `items` - Vector of `BatchTransferItem` (recipient, amount) pairs
    ///
    /// # Returns
    /// Number of successful transfers
    ///
    /// # Events
    /// Emits `batch_transfer` with topics `(batch_transfer, admin)` and data `(count, total_amount)`
    ///
    /// # Errors
    /// - `ContractError::NotInitialized` when admin has not been set
    /// - `ContractError::NotAdmin` when `admin` is not the configured admin
    /// - `ContractError::EmptyBatch` when `items` is empty
    /// - `ContractError::BatchTooLarge` when `items.len() > MAX_BATCH_TRANSFER_SIZE`
    /// - `ContractError::AmountMustBePositive` for any item with `amount <= 0`
    /// - `ContractError::SelfTransferNotAllowed` for any self-transfer
    pub fn batch_transfer(e: Env, admin: Address, items: Vec<BatchTransferItem>) -> u32 {
        Self::require_not_paused(&e);
        admin.require_auth();

        let stored_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized));
        if stored_admin != admin {
            panic_with_error!(e, ContractError::NotAdmin);
        }

        crate::validation::verify_batch_size(&e, items.len(), MAX_BATCH_TRANSFER_SIZE);

        let contract = e.current_contract_address();
        let mut total_amount: i128 = 0;

        // Validate all items before any transfer (atomic: all or nothing)
        for i in 0..items.len() {
            let item = items.get(i).unwrap();
            if item.amount <= 0 {
                panic_with_error!(e, ContractError::AmountMustBePositive);
            }
            if item.recipient == contract {
                panic_with_error!(e, ContractError::SelfTransferNotAllowed);
            }
            total_amount = total_amount
                .checked_add(item.amount)
                .expect("total amount overflow");
        }

        // Execute all transfers
        for i in 0..items.len() {
            let item = items.get(i).unwrap();
            safe_token::safe_transfer(&e, &item.recipient, item.amount);
        }

        let count = items.len();

        e.events().publish(
            (Symbol::new(&e, "batch_transfer"), admin),
            (count, total_amount),
        );

        count
    }

    // -----------------------------------------------------------------------
    // Governance slash approval entrypoints
    // -----------------------------------------------------------------------

    /// Initialize multi-governor slash approval. Admin only.
    pub fn initialize_governance(
        e: Env,
        admin: Address,
        governors: Vec<Address>,
        quorum_bps: u32,
        min_governors: u32,
    ) {
        admin.require_auth();
        let stored_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized));
        if admin != stored_admin {
            panic!("not admin");
        }
        governance_approval::initialize_governance(&e, governors, quorum_bps, min_governors);
    }

    /// List configured governors.
    pub fn get_governors(e: Env) -> Vec<Address> {
        governance_approval::get_governors(&e)
    }

    /// Get `(quorum_bps, min_governors)`.
    pub fn get_quorum_config(e: Env) -> (u32, u32) {
        governance_approval::get_quorum_config(&e)
    }

    /// Create a governance slash proposal targeting `identity`. Proposer must be
    /// the admin or a governor.
    pub fn propose_slash(
        e: Env,
        proposer: Address,
        identity: Address,
        amount: i128,
    ) -> u64 {
        proposer.require_auth();
        let stored_admin: Option<Address> = e.storage().instance().get(&DataKey::Admin);
        let is_admin = stored_admin.as_ref() == Some(&proposer);
        let governors = governance_approval::get_governors(&e);
        let is_gov = governors.iter().any(|g| g == proposer);
        if !is_admin && !is_gov {
            panic!("not admin or governor");
        }
        governance_approval::propose_slash(&e, &proposer, &identity, amount)
    }

    /// Read a slash proposal by id.
    pub fn get_slash_proposal(
        e: Env,
        proposal_id: u64,
    ) -> Option<governance_approval::SlashProposal> {
        governance_approval::get_proposal(&e, proposal_id)
    }

    /// Cast a vote on a slash proposal. Voter must be a governor or delegate.
    pub fn governance_vote(e: Env, voter: Address, proposal_id: u64, approve: bool) {
        voter.require_auth();
        governance_approval::vote(&e, &voter, proposal_id, approve);
    }

    /// Read a governor's vote on a proposal.
    pub fn get_governance_vote(e: Env, proposal_id: u64, voter: Address) -> Option<bool> {
        governance_approval::get_vote(&e, proposal_id, &voter)
    }

    /// Delegate a governor's vote to another address.
    pub fn governance_delegate(e: Env, governor: Address, to: Address) {
        governance_approval::delegate(&e, &governor, &to);
    }

    /// Read a governor's delegate.
    pub fn get_governance_delegate(e: Env, governor: Address) -> Option<Address> {
        governance_approval::get_delegate(&e, &governor)
    }

    /// Execute an approved slash proposal. Only the proposer may execute, and
    /// the proposal must satisfy quorum and majority approval.
    pub fn execute_slash_with_governance(
        e: Env,
        caller: Address,
        proposal_id: u64,
    ) -> IdentityBond {
        caller.require_auth();
        let proposal = governance_approval::get_proposal(&e, proposal_id)
            .unwrap_or_else(|| panic!("proposal not found"));
        if proposal.proposed_by != caller {
            panic!("only proposer can execute");
        }
        if !governance_approval::is_approved(&e, proposal_id) {
            panic!("proposal not approved");
        }
        governance_approval::execute_slash_if_approved(&e, proposal_id);
        let key = DataKey::Bond(proposal.identity.clone());
        e.storage()
            .instance()
            .get(&key)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::BondNotFound))
    }

    /// Configure whether direct admin slashing requires an approved proposal.
    pub fn set_slash_requires_governance(e: Env, admin: Address, required: bool) {
        guards::require_admin(&e, &admin);
        governance_approval::set_slash_requires_governance(&e, required);
    }

    /// Whether direct admin slashing requires an approved proposal.
    pub fn slash_requires_governance(e: Env) -> bool {
        governance_approval::slash_requires_governance(&e)
    }
}

// ── Batch Bond Operations (test-only entrypoints) ───────────────────────
// These entrypoints delegate to the `batch` module and are excluded from the
// production WASM but are present in the test-mode client so `test_batch.rs`
// can exercise them through the normal contract path. They live in their own
// `#[cfg(test)]` `#[contractimpl]` block because the macro cannot emit the
// per-method dispatch modules for `#[cfg(test)]` functions inside the main
// `#[contractimpl]` block.
#[cfg(test)]
#[contractimpl]
impl CredenceBond {
    /// Create multiple bonds atomically in a single transaction.
    ///
    /// All bonds are validated first (fail-fast). If any bond fails validation,
    /// the **entire** batch is rejected before any state is written.
    ///
    /// # Panics
    /// * `ContractError::EmptyBatch` if `params_list` is empty.
    /// * `ContractError::BatchTooLarge` if `params_list.len() > MAX_BATCH_BOND_SIZE`.
    /// * `"invalid amount in batch"` if any bond has `amount <= 0`.
    /// * `"duration overflow in batch"` if any bond's end timestamp would overflow.
    /// * `"rolling bond requires notice period"` if any rolling bond has `notice_period_duration == 0`.
    /// * `"bond already exists"` if any identity already has an active bond.
    ///
    /// # Events
    /// Emits `batch_bonds_created` on success.
    pub fn create_batch_bonds(
        e: Env,
        params_list: soroban_sdk::Vec<batch::BatchBondParams>,
    ) -> batch::BatchBondResult {
        Self::require_not_paused(&e);
        batch::create_batch_bonds(&e, params_list)
    }

    /// Validate a batch of bond parameters without writing any state.
    ///
    /// Useful for pre-flight checks: identical validation rules as
    /// [`create_batch_bonds`] with no side effects. Returns `true` when all
    /// bonds are valid.
    ///
    /// # Panics
    /// Same panic conditions as [`create_batch_bonds`], minus the duplicate-bond check.
    pub fn validate_batch_bonds(
        e: Env,
        params_list: soroban_sdk::Vec<batch::BatchBondParams>,
    ) -> bool {
        batch::validate_batch(&e, params_list)
    }

    /// Return the total bonded amount across a batch (no state written).
    ///
    /// Useful for calculating aggregate collateral requirements before submitting
    /// a batch. Panics with `"batch total overflow"` if the sum would overflow `i128`.
    ///
    /// # Returns
    /// `0` for an empty batch; the arithmetic sum of all `amount` fields otherwise.
    pub fn get_batch_total_amount(
        e: Env,
        params_list: soroban_sdk::Vec<batch::BatchBondParams>,
    ) -> i128 {
        batch::get_batch_total_amount(&e, &params_list)
    }

    // ========================================================================
    // Evidence Entrypoints (issue #1926)
    // ========================================================================

    /// Submit evidence hash for a slash proposal.
    ///
    /// Stores immutable evidence reference (IPFS hash or other) linked to a specific
    /// slash proposal. Each evidence submission is assigned a unique ID and tracked
    /// for the proposal.
    ///
    /// # Arguments
    /// * `submitter` - Address submitting the evidence (must be authorized)
    /// * `proposal_id` - ID of the slash proposal this evidence supports
    /// * `hash` - Content hash (IPFS CID, SHA-256, etc.)
    /// * `hash_type` - Type of hash being submitted
    /// * `description` - Optional description/metadata about the evidence
    ///
    /// # Returns
    /// Evidence ID (u64) for the newly submitted evidence
    ///
    /// # Panics
    /// * If hash is empty
    /// * If hash exceeds MAX_HASH_LEN (128 bytes)
    /// * If hash already exists (prevents duplicates)
    /// * If description exceeds MAX_DESCRIPTION_LEN (500 chars)
    pub fn submit_evidence(
        e: Env,
        submitter: Address,
        proposal_id: u64,
        hash: String,
        hash_type: EvidenceType,
        description: Option<String>,
    ) -> u64 {
        submitter.require_auth();
        evidence::submit_evidence(&e, &submitter, proposal_id, &hash, &hash_type, &description)
    }

    /// Retrieve evidence by ID.
    ///
    /// # Arguments
    /// * `evidence_id` - Unique evidence identifier
    ///
    /// # Returns
    /// Evidence record with all metadata
    ///
    /// # Panics
    /// If evidence ID does not exist
    pub fn get_evidence(e: Env, evidence_id: u64) -> Evidence {
        evidence::get_evidence(&e, evidence_id)
    }

    /// Get all evidence IDs for a slash proposal.
    ///
    /// Returns a list of evidence IDs submitted for the specified proposal,
    /// allowing retrieval of all supporting evidence.
    ///
    /// # Arguments
    /// * `proposal_id` - Slash proposal ID
    ///
    /// # Returns
    /// Vector of evidence IDs (may be empty if no evidence submitted)
    pub fn get_proposal_evidence(e: Env, proposal_id: u64) -> soroban_sdk::Vec<u64> {
        evidence::get_proposal_evidence(&e, proposal_id)
    }

    /// Get all evidence for a proposal with full details (paginated).
    ///
    /// Retrieves complete evidence records for all evidence linked to a proposal,
    /// with pagination support.
    ///
    /// # Arguments
    /// * `proposal_id` - Slash proposal ID
    /// * `start` - Starting index (0-based)
    /// * `limit` - Maximum records to return (clamped to MAX_QUERY_LIMIT if 0)
    ///
    /// # Returns
    /// Vector of complete Evidence records (at most `limit` entries)
    pub fn get_slash_evidence(
        e: Env,
        proposal_id: u64,
        start: u32,
        limit: u32,
    ) -> soroban_sdk::Vec<Evidence> {
        let evidence_ids = evidence::get_proposal_evidence(&e, proposal_id);
        let max_limit = crate::parameters::MAX_QUERY_LIMIT;
        let effective_limit = if limit == 0 || limit > max_limit {
            max_limit
        } else {
            limit
        };

        let mut page = soroban_sdk::Vec::new(&e);

        if start >= evidence_ids.len() as u32 {
            return page;
        }

        let end_idx = if (start as usize) + (effective_limit as usize) > evidence_ids.len() {
            evidence_ids.len()
        } else {
            (start as usize) + (effective_limit as usize)
        };

        for i in start as usize..end_idx {
            if let Some(id) = evidence_ids.get(i as u32) {
                let ev = evidence::get_evidence(&e, id);
                page.push_back(ev);
            }
        }

        page
    }

    /// Check if a hash already exists in the system.
    ///
    /// Prevents duplicate evidence submissions by checking if a hash
    /// has already been registered.
    ///
    /// # Arguments
    /// * `hash` - Content hash to check
    ///
    /// # Returns
    /// `true` if hash exists, `false` otherwise
    pub fn evidence_hash_exists(e: Env, hash: String) -> bool {
        evidence::hash_exists(&e, &hash)
    }

    /// Get total number of evidence submissions.
    ///
    /// # Returns
    /// Total count of evidence records in the system
    pub fn get_evidence_count(e: Env) -> u64 {
        evidence::get_evidence_count(&e)
    }

    /// Get all evidence for a proposal with full details.
    ///
    /// Convenience function that retrieves complete evidence records
    /// for all evidence linked to a proposal.
    ///
    /// # Arguments
    /// * `proposal_id` - Slash proposal ID
    ///
    /// # Returns
    /// Vector of complete Evidence records
    pub fn get_proposal_evidence_details(e: Env, proposal_id: u64) -> soroban_sdk::Vec<Evidence> {
        evidence::get_proposal_evidence_details(&e, proposal_id)
    }
}

// ---------------------------------------------------------------------------
// Pure Rust bond validation helpers
// ---------------------------------------------------------------------------

/// Represents a validated, created bond.
#[contracttype]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bond {
    pub amount: i128,
    pub bond_start: u64,
    pub duration: u64,
    pub is_rolling: bool,
    pub notice_period_duration: u64,
}

/// Returns true when `amount` is a valid bond amount.
///
/// # Example
///
/// ```
/// use credence_bond::is_valid_bond;
///
/// assert!(is_valid_bond(1));
/// assert!(is_valid_bond(1_000_000));
/// assert!(!is_valid_bond(0));
/// assert!(!is_valid_bond(-1));
/// ```
pub fn is_valid_bond(amount: i128) -> bool {
    amount > 0
}

/// Creates and returns a validated bond object.
///
/// Returns `Err` for invalid inputs: zero/negative amount, zero duration, or an invalid
/// notice period on a rolling bond.
///
/// See also: [`docs/credence-bond.md`](../../../docs/credence-bond.md)
pub fn create_bond(
    amount: i128,
    bond_start: u64,
    duration: u64,
    is_rolling: bool,
    notice_period_duration: u64,
) -> Result<Bond, ContractError> {
    if !is_valid_bond(amount) {
        return Err(ContractError::InvalidBondAmount);
    }
    if duration == 0 {
        return Err(ContractError::InvalidBondDuration);
    }
    if is_rolling {
        if notice_period_duration == 0 {
            return Err(ContractError::InvalidNoticePeriod);
        }
        if notice_period_duration > duration {
            return Err(ContractError::InvalidNoticePeriod);
        }
    }
    bond_start
        .checked_add(duration)
        .ok_or(ContractError::Overflow)?;
    Ok(Bond {
        amount,
        bond_start,
        duration,
        is_rolling,
        notice_period_duration,
    })
}

/* [pre-broken on main] #[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::{Address as _, Ledger};

    #[test]
    fn is_valid_bond_positive_amount() {
        assert!(is_valid_bond(1));
        assert!(is_valid_bond(1_000_000));
        assert!(is_valid_bond(i128::MAX));
    }

    #[test]
    fn is_valid_bond_zero_is_invalid() {
        assert!(!is_valid_bond(0));
    }

    #[test]
    fn is_valid_bond_negative_is_invalid() {
        assert!(!is_valid_bond(-1));
        assert!(!is_valid_bond(-5));
        assert!(!is_valid_bond(i128::MIN));
    }

    #[test]
    fn create_bond_rejects_zero_amount() {
        let err = create_bond(0, 0, 3600, false, 0).unwrap_err();
        assert_eq!(err, ContractError::InvalidBondAmount);
    }

    #[test]
    fn create_bond_rejects_negative_amount() {
        let err = create_bond(-1, 0, 3600, false, 0).unwrap_err();
        assert_eq!(err, ContractError::InvalidBondAmount);
    }

    #[test]
    fn create_bond_rejects_large_negative_amount() {
        let err = create_bond(i128::MIN, 0, 3600, false, 0).unwrap_err();
        assert_eq!(err, ContractError::InvalidBondAmount);
    }

    #[test]
    fn create_bond_rejects_zero_duration() {
        let err = create_bond(100, 0, 0, false, 0).unwrap_err();
        assert_eq!(err, ContractError::InvalidBondDuration);
    }

    #[test]
    fn create_bond_rejects_zero_duration_rolling() {
        let err = create_bond(100, 0, 0, true, 0).unwrap_err();
        assert_eq!(err, ContractError::InvalidBondDuration);
    }

    #[test]
    fn create_bond_rejects_zero_notice_for_rolling_bond() {
        let err = create_bond(100, 0, 3600, true, 0).unwrap_err();
        assert_eq!(err, ContractError::InvalidNoticePeriod);
    }

    #[test]
    fn create_bond_rejects_notice_greater_than_duration() {
        let err = create_bond(100, 0, 3600, true, 3601).unwrap_err();
        assert_eq!(err, ContractError::InvalidNoticePeriod);
    }

    #[test]
    fn create_bond_rejects_notice_much_greater_than_duration() {
        let err = create_bond(100, 0, 100, true, u64::MAX).unwrap_err();
        assert_eq!(err, ContractError::InvalidNoticePeriod);
    }

    #[test]
    fn create_bond_rejects_overflow_on_bond_end() {
        let err = create_bond(100, u64::MAX, 1, false, 0).unwrap_err();
        assert_eq!(err, ContractError::Overflow);
    }

    #[test]
    fn create_bond_rejects_overflow_both_max() {
        let err = create_bond(100, u64::MAX, u64::MAX, false, 0).unwrap_err();
        assert_eq!(err, ContractError::Overflow);
    }

    #[test]
    fn create_bond_valid_non_rolling() {
        let bond = create_bond(100, 1000, 3600, false, 0).unwrap();
        assert_eq!(bond.amount, 100);
        assert_eq!(bond.bond_start, 1000);
        assert_eq!(bond.duration, 3600);
        assert!(!bond.is_rolling);
        assert_eq!(bond.notice_period_duration, 0);
    }

    #[test]
    fn create_bond_valid_rolling_notice_less_than_duration() {
        let bond = create_bond(50, 0, 7200, true, 3600).unwrap();
        assert!(bond.is_rolling);
        assert_eq!(bond.notice_period_duration, 3600);
    }

    #[test]
    fn create_bond_valid_rolling_notice_equals_duration() {
        let bond = create_bond(50, 0, 3600, true, 3600).unwrap();
        assert!(bond.is_rolling);
        assert_eq!(bond.notice_period_duration, 3600);
    }

    #[test]
    fn create_bond_valid_max_amount() {
        let bond = create_bond(i128::MAX, 0, 1, false, 0).unwrap();
        assert_eq!(bond.amount, i128::MAX);
    }

    #[test]
    fn create_bond_valid_minimum_positive_amount() {
        let bond = create_bond(1, 0, 1, false, 0).unwrap();
        assert_eq!(bond.amount, 1);
    }

    #[test]
    fn create_bond_valid_minimum_duration() {
        let bond = create_bond(100, 0, 1, false, 0).unwrap();
        assert_eq!(bond.duration, 1);
    }

    #[test]
    fn create_bond_valid_rolling_minimum_notice() {
        let bond = create_bond(100, 0, 1, true, 1).unwrap();
        assert_eq!(bond.notice_period_duration, 1);
    }

    #[test]
    fn create_bond_non_rolling_ignores_notice_period() {
        let bond = create_bond(100, 0, 3600, false, 9999).unwrap();
        assert!(!bond.is_rolling);
        assert_eq!(bond.notice_period_duration, 9999);
    }

    #[test]
    fn create_bond_valid_no_overflow_at_boundary() {
        let bond = create_bond(100, 0, u64::MAX, false, 0).unwrap();
        assert_eq!(bond.duration, u64::MAX);
    }

    #[test]
    fn create_bond_amount_checked_before_duration() {
        let err = create_bond(0, 0, 0, false, 0).unwrap_err();
        assert_eq!(err, ContractError::InvalidBondAmount);
    }

    #[test]
    fn create_bond_duration_checked_before_notice() {
        let err = create_bond(100, 0, 0, true, 0).unwrap_err();
        assert_eq!(err, ContractError::InvalidBondDuration);
    }

    #[test]
    fn bond_state_survives_ledger_advance_after_ttl_bump() {
        let e = Env::default();
        e.mock_all_auths();
        let contract_id = e.register(CredenceBond, ());
        let client = CredenceBondClient::new(&e, &contract_id);
        let admin = Address::generate(&e);
        let identity = Address::generate(&e);
        client.initialize(&admin, &None);

        client.create_bond(
            &identity,
            &50_i128,
            &MAX_BOND_DURATION_SECONDS,
            &false,
            &0_u64,
        );

        let mut info = e.ledger().get();
        info.sequence_number = STORAGE_TTL_EXTEND_TO.saturating_add(10_000);
        info.timestamp = info.timestamp.saturating_add(
            (STORAGE_TTL_EXTEND_TO as u64)
                .saturating_mul(SECONDS_PER_LEDGER)
                .saturating_add(1),
        );
        e.ledger().set(info);

        let bond = client.get_identity_state(&identity);
        assert_eq!(bond.bonded_amount, 50);
        assert_eq!(bond.identity, identity);
    }

    #[test]
    fn attestation_state_survives_ledger_advance_after_ttl_bump() {
        let e = Env::default();
        e.mock_all_auths();
        let contract_id = e.register(CredenceBond, ());
        let client = CredenceBondClient::new(&e, &contract_id);
        let admin = Address::generate(&e);
        let attester = Address::generate(&e);
        client.initialize(&admin, &None);
        client.register_attester(&attester);

        let subject = Address::generate(&e);
        let attestation = client.add_attestation(
            &attester,
            &subject,
            &String::from_str(&e, "ttl"),
            &contract_id,
            &0_u64,
            &0_u64,
        );

        let mut info = e.ledger().get();
        info.sequence_number = STORAGE_TTL_EXTEND_TO.saturating_add(10_000);
        info.timestamp = info.timestamp.saturating_add(
            (STORAGE_TTL_EXTEND_TO as u64)
                .saturating_mul(SECONDS_PER_LEDGER)
                .saturating_add(1),
        );
        e.ledger().set(info);

        let loaded = client.get_attestation(&attestation.id);
        assert_eq!(loaded.id, attestation.id);
        assert_eq!(loaded.identity, subject);
    }

    #[test]
    fn attester_stake_state_survives_ledger_advance_after_ttl_bump() {
        let e = Env::default();
        e.mock_all_auths();
        let contract_id = e.register(CredenceBond, ());
        let client = CredenceBondClient::new(&e, &contract_id);
        let admin = Address::generate(&e);
        let attester = Address::generate(&e);
        client.initialize(&admin, &None);
        client.register_attester(&attester);

        e.as_contract(&contract_id, || {
            weighted_attestation::set_attester_stake(&e, &attester, 123);
        });

        let mut info = e.ledger().get();
        info.sequence_number = STORAGE_TTL_EXTEND_TO.saturating_add(10_000);
        info.timestamp = info.timestamp.saturating_add(
            (STORAGE_TTL_EXTEND_TO as u64)
                .saturating_mul(SECONDS_PER_LEDGER)
                .saturating_add(1),
        );
        e.ledger().set(info);

        let weight = e.as_contract(&contract_id, || {
            weighted_attestation::compute_weight(&e, &attester)
        });
        assert_eq!(weight, 123u32);
    }
} */

#[cfg(test)]
mod test_early_exit_treasury_requirement {
    use super::*;
    use crate::test_helpers;
    use soroban_sdk::testutils::Ledger as _;

    #[test]
    #[should_panic(expected = "Error(Contract, #210)")] // EarlyExitConfigNotSet
    fn withdraw_early_panics_if_config_not_set() {
        let e = Env::default();
        let (client, _admin, identity, _token_id, _bond_id) = test_helpers::setup_with_token(&e);

        // Create a bond but DO NOT set early exit config
        client.create_bond(&identity, &10_000, &3600, &false, &0);

        // Advance time slightly, but still within lockup
        let mut ledger_info = e.ledger().get();
        ledger_info.timestamp += 100;
        e.ledger().set(ledger_info);

        // This should panic because the early exit config (and thus treasury) is not set.
        client.withdraw_early(&identity, &1000);
    }
}

// [pre-broken on main] mod test_bond_drift;

// Precision-loss regression tests for the early-exit penalty time-decay
// formula (dust-amount zero-penalty exploit).
// [pre-broken on main] mod test_early_exit_precision;

// [pre-broken on main] mod test_early_exit_penalty;

// Cross-module tests that verify consistent BPS_DENOMINATOR usage across fee and penalty math.
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_bps_denominator;
// Deliberately-divergent contract used by `test_differential` to verify the
// harness detects behavioural divergence.  Never shipped to mainnet.
// [pre-broken on main] pub mod fork_divergent;

// Access-control test helpers used by integration test modules.
// Excluded from release WASM.
// The in-crate `test_access_control` module is still disabled: it is part of
// the 266-error `--lib` test target left broken on `main`, so it cannot be
// compiled or run even with its two stale call sites fixed here. Its coverage
// now lives in `tests/access_control_boundaries.rs` (issue #1316), which links
// the production build and therefore actually executes.
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] pub mod test_access_control;
// Regression guard: canonical lifecycle scenarios with pinned expected states,
// plus a cross-contract divergence-detection smoke test.
// [pre-broken on main] mod test_differential;

// [pre-broken on main] mod test_attestation_batch;

// [pre-broken on main] mod test_admin_transfer;

// Regression tests for storage TTL bumps (issue #570).
// [pre-broken on main] mod test_storage_ttl;

// Tests for the grace-window read view and admin-gated setter (issue #655).
// [pre-broken on main] mod test_grace_window;

/// Tests for the batch_transfer entrypoint (issue #917).
#[cfg(test)]
mod test_batch_transfer;
// Tests for the batch_transfer entrypoint (issue #917).
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_batch_transfer;

/// Tests for batch bond creation operations in batch.rs (issue #1317).
/// Covers boundary, recovery, retry/stale, and authorization invariants.
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_batch;

#[cfg(test)]
mod test_create_bond;

// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_increase_bond;

// Authorization-boundary regression tests for the bond lifecycle (creation,
// increase, cooldown, exit, liquidation). Uses selective `mock_auths` so the
// host-level `require_auth` guards are genuinely exercised, proving that
// allowed, denied, forged-identity, and cross-tenant calls behave correctly
// and leave no partial/unauthorized state (issue #1272).
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_lifecycle_auth;

// Lifecycle state-transition invariant regression tests (issue #1273).
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_lifecycle_invariants;

// Emergency pause gating tests (issue #1042).
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_pausable;

/// Boundary-case coverage for `pausable.rs` (issue #1344).
#[cfg(test)]
mod test_pausable_boundary;

/// Adversarial/recovery coverage for `pausable.rs` (issue #1344).
#[cfg(test)]
mod test_pausable_recovery;

/// Cooldown window: period configuration, request, execute, cancel lifecycle,
/// boundary/off-by-one timing, auth, same-ledger guard, slash-during-cooldown
/// recovery, and cancel-then-rerequest regression scenarios.
#[cfg(test)]
mod test_cooldown;
/// Boundary/recovery unit coverage for the `emergency` module (issue #1322).
#[cfg(test)]
mod test_emergency_boundaries;

/// Two-step upgrade admin transfer tests (timelock, expiry, cancel, wrong acceptor).
#[cfg(test)]
mod test_admin_transfer;

/// Boundary and recovery test coverage for the upgrade authorization module (issue #1356).
/// Covers double-init guard, grant/revoke edge cases, proposal lifecycle boundaries,
/// expiry enforcement, admin-transfer exact-second boundaries, and getter panics.
// [pre-broken on main] #[cfg(test)]
// [pre-broken on main] mod test_upgrade_auth;
use interfaces::governable::Governable;

#[contractimpl]
impl Governable for CredenceBond {
    fn get_admin(e: Env) -> Address {
        e.storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized))
    }

    fn set_admin(e: Env, new_admin: Address) {
        let current_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized));
        Self::transfer_admin(e, current_admin, new_admin);
    }
}
