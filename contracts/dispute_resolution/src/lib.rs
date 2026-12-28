#![no_std]
use credence_errors::ContractError;
use interfaces::arbitration::{ArbitrationClient, ArbitrationDispute, ArbitrationStatus};
use soroban_sdk::{
    contract, contractimpl, contracttype, symbol_short, vec, Address, Env, IntoVal, Symbol, Vec,
};
mod error;
pub use error::DisputeError;
pub mod pausable;

#[cfg(test)]
mod test_dispute_error;

#[cfg(test)]
mod test_events_schema;

#[cfg(test)]
mod test_lifecycle;

#[cfg(test)]
mod test_indexes;

/// Lifecycle state of a dispute.
///
/// Invariants:
/// - A dispute starts in `Open`.
/// - `Open` → `Resolved` via `resolve()` (resolver only).
/// - `Open` or `Resolved` → `Closed`  via `close()` (resolver only).
/// - Once `Closed` the record is terminal; no further transitions are allowed.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DisputeStatus {
    Open,
    Resolved,
    Closed,
}

/// On-ledger dispute record.
///
/// Stored in persistent storage keyed by `DataKey::Dispute(u64)`. All fields
/// are written once at creation and then updated only through the guarded entry
/// points (`resolve`, `close`).
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Dispute {
    pub id: u64,
    pub creator: Address,
    pub status: DisputeStatus,
    pub resolver: Address,
}

/// Binding record linking a dispute to an arbitration dispute.
///
/// Stored in persistent storage keyed by `DataKey::ArbitrationBinding(u64)` and
/// written once when an arbitration-backed dispute is created. When present it
/// forces `resolve` to verify the arbitration dispute's final ruling before
/// accepting it. Resolution of a bound dispute is permissionless: the ruling
/// comes from the bound arbitration contract, not from the caller, so any
/// address may finalize it once the ruling is final.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArbitrationBinding {
    /// Arbitration contract that rules on this dispute (also the dispute's
    /// `resolver`).
    pub arbitration_contract: Address,
    /// Dispute id inside the arbitration contract.
    pub arbitration_dispute_id: u64,
}

// ─── Storage TTL ─────────────────────────────────────────────────────────────
//
// Disputes must outlive the arbitration ruling they may depend on, which can
// take days, so the persistent window matches `arbitration` and
// `credence_registry` (~180 days at a 5 s ledger cadence).

/// Persistent-storage TTL: the Soroban network cap (~180 days at 5 s/ledger).
const PERSISTENT_TTL_EXTEND_TO: u32 = 3_110_400;
/// Extend persistent entries once their remaining TTL drops to half of
/// [`PERSISTENT_TTL_EXTEND_TO`].
const PERSISTENT_TTL_THRESHOLD: u32 = PERSISTENT_TTL_EXTEND_TO / 2;

/// Instance-storage TTL: one year of ledgers at a 5 s ledger cadence.
const INSTANCE_TTL_EXTEND_TO: u32 = 31_536_000;
/// Extend the instance entry once its remaining TTL drops to half of
/// [`INSTANCE_TTL_EXTEND_TO`].
const INSTANCE_TTL_THRESHOLD: u32 = INSTANCE_TTL_EXTEND_TO / 2;

fn bump_instance_ttl(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_EXTEND_TO);
}

fn bump_persistent_ttl(e: &Env, key: DataKey) {
    e.storage()
        .persistent()
        .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_EXTEND_TO);
}

const MAX_ITER_HARD_CAP: u32 = 200;
const DEFAULT_MAX_ITER: u32 = 50;

fn append_index_entry(
    e: &Env,
    count_key: DataKey,
    entry_key_fn: impl FnOnce(u32) -> DataKey,
    id: u64,
) {
    let index: u32 = e.storage().persistent().get(&count_key).unwrap_or(0);
    let next_count = index
        .checked_add(1)
        .unwrap_or_else(|| e.panic_with_error(ContractError::Overflow));
    let entry_key = entry_key_fn(index);
    e.storage().persistent().set(&entry_key, &id);
    bump_persistent_ttl(e, entry_key);
    e.storage().persistent().set(&count_key, &next_count);
    bump_persistent_ttl(e, count_key);
}

fn record_dispute_indexes(e: &Env, creator: &Address, resolver: &Address, id: u64) {
    append_index_entry(
        e,
        DataKey::CreatorDisputeCount(creator.clone()),
        |index| DataKey::CreatorDispute(creator.clone(), index),
        id,
    );
    append_index_entry(
        e,
        DataKey::ResolverDisputeCount(resolver.clone()),
        |index| DataKey::ResolverDispute(resolver.clone(), index),
        id,
    );
}

fn get_indexed_disputes_page(
    e: &Env,
    count_key: DataKey,
    entry_key_fn: impl Fn(u32) -> DataKey,
    cursor: u32,
    limit: u32,
) -> Result<(Vec<u64>, Option<u32>), DisputeError> {
    bump_instance_ttl(e);
    let dispute_count: u32 = if let Some(count) = e.storage().persistent().get(&count_key) {
        bump_persistent_ttl(e, count_key);
        count
    } else {
        0
    };

    if cursor >= dispute_count {
        return Err(DisputeError::CursorOutOfRange);
    }

    let effective_limit = if limit == 0 {
        DEFAULT_MAX_ITER
    } else {
        limit.min(MAX_ITER_HARD_CAP)
    };
    let end = cursor.saturating_add(effective_limit).min(dispute_count);
    let mut page = Vec::new(e);
    for index in cursor..end {
        let key = entry_key_fn(index);
        if let Some(dispute_id) = e.storage().persistent().get::<_, u64>(&key) {
            bump_persistent_ttl(e, key);
            page.push_back(dispute_id);
        }
    }

    let next_cursor = if end >= dispute_count {
        None
    } else {
        Some(end)
    };
    Ok((page, next_cursor))
}

/// Read a dispute's arbitration binding, refreshing its TTL when present.
fn get_binding(e: &Env, id: u64) -> Option<ArbitrationBinding> {
    let key = DataKey::ArbitrationBinding(id);
    let binding = e
        .storage()
        .persistent()
        .get::<DataKey, ArbitrationBinding>(&key)?;
    e.storage()
        .persistent()
        .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_EXTEND_TO);
    Some(binding)
}

/// Map a verified arbitration ruling onto this contract's resolution outcome.
///
/// Only a final `Resolved` ruling with a non-zero winning outcome is accepted.
/// Ties, no-quorum, and any non-final status are rejected with a typed error so
/// callers can distinguish the failure mode.
fn verify_ruling(status: ArbitrationStatus, outcome: u32) -> Result<(), DisputeError> {
    match status {
        ArbitrationStatus::Resolved => {
            if outcome == 0 {
                Err(DisputeError::ArbitrationNotResolved)
            } else {
                Ok(())
            }
        }
        ArbitrationStatus::Tied => Err(DisputeError::ArbitrationTied),
        ArbitrationStatus::NoQuorum => Err(DisputeError::ArbitrationNoQuorum),
        _ => Err(DisputeError::ArbitrationNotResolved),
    }
}

#[contracttype]
pub enum DataKey {
    DisputeCounter,
    Dispute(u64),
    Admin,
    Paused,
    PauseSigner(Address),
    PauseSignerCount,
    PauseThreshold,
    PauseProposalCounter,
    PauseProposal(u64),
    PauseApproval(u64, Address),
    PauseApprovalCount(u64),
    /// Arbitration binding for a dispute, if any (`DataKey::ArbitrationBinding(id)`).
    ArbitrationBinding(u64),
    /// Reverse index from `(arbitration_contract, arbitration_dispute_id)` to the
    /// bound `dispute_resolution` dispute id, preventing the same arbitration
    /// dispute from being bound more than once.
    ArbitrationBound(Address, u64),
    /// Indexed dispute id for a creator at creation-order position `index`.
    CreatorDispute(Address, u32),
    /// Total number of disputes indexed for a creator.
    CreatorDisputeCount(Address),
    /// Indexed dispute id for a resolver at creation-order position `index`.
    ResolverDispute(Address, u32),
    /// Total number of disputes indexed for a resolver.
    ResolverDisputeCount(Address),
}

#[contract]
pub struct DisputeResolutionContract;

#[contractimpl]
impl DisputeResolutionContract {
    // -----------------------------------------------------------------------
    // Write entry points
    // -----------------------------------------------------------------------

    /// Initialize pause administration. This may be called only once.
    pub fn initialize(env: Env, admin: Address) {
        bump_instance_ttl(&env);
        if env.storage().instance().has(&DataKey::Admin) {
            env.panic_with_error(ContractError::AlreadyInitialized);
        }

        admin.require_auth();

        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Paused, &false);
        env.storage()
            .instance()
            .set(&DataKey::PauseSignerCount, &0_u32);
        env.storage()
            .instance()
            .set(&DataKey::PauseThreshold, &0_u32);
        env.storage()
            .instance()
            .set(&DataKey::PauseProposalCounter, &0_u64);
    }

    pub fn pause(env: Env, caller: Address) -> Option<u64> {
        bump_instance_ttl(&env);
        pausable::pause(&env, &caller)
    }

    pub fn unpause(env: Env, caller: Address) -> Option<u64> {
        bump_instance_ttl(&env);
        pausable::unpause(&env, &caller)
    }

    pub fn is_paused(env: Env) -> bool {
        bump_instance_ttl(&env);
        pausable::is_paused(&env)
    }

    pub fn set_pause_signer(env: Env, admin: Address, signer: Address, enabled: bool) {
        bump_instance_ttl(&env);
        pausable::set_pause_signer(&env, &admin, &signer, enabled)
    }

    pub fn set_pause_threshold(env: Env, admin: Address, threshold: u32) {
        bump_instance_ttl(&env);
        pausable::set_pause_threshold(&env, &admin, threshold)
    }

    pub fn approve_pause_proposal(env: Env, signer: Address, proposal_id: u64) {
        bump_instance_ttl(&env);
        pausable::approve_pause_proposal(&env, &signer, proposal_id)
    }

    pub fn execute_pause_proposal(env: Env, proposal_id: u64) {
        bump_instance_ttl(&env);
        pausable::execute_pause_proposal(&env, proposal_id)
    }

    /// Shared helper: bump the dispute counter, check for overflow/collision,
    /// and return the new dispute's ID.
    ///
    /// Returns `DisputeError::IdOverflow` if the counter would wrap past
    /// `u64::MAX`, and `DisputeError::IdCollision` if the generated ID already
    /// has a dispute stored under `DataKey::Dispute(id)`.
    fn allocate_dispute_id(env: &Env) -> Result<u64, DisputeError> {
        let counter_key = DataKey::DisputeCounter;
        let id: u64 = env.storage().instance().get(&counter_key).unwrap_or(0);
        let next_id = id.checked_add(1).ok_or(DisputeError::IdOverflow)?;

        // Defensive: ensure we never overwrite an existing dispute.
        let dispute_key = DataKey::Dispute(next_id);
        if env.storage().persistent().has(&dispute_key) {
            return Err(DisputeError::IdCollision);
        }

        env.storage().instance().set(&counter_key, &next_id);

        Ok(next_id)
    }

    /// Create a new dispute and return its unique `u64` ID.
    ///
    /// The `creator` must authorize the call. The `resolver` is the only
    /// address that may subsequently call `resolve()` or `close()`.
    ///
    /// IDs are assigned from a monotonically increasing counter.
    ///
    /// # Events
    /// Publishes `("created", id)` → `(creator, resolver)` on success.
    pub fn create_dispute(env: Env, creator: Address, resolver: Address) -> u64 {
        bump_instance_ttl(&env);
        pausable::require_not_paused(&env);
        creator.require_auth();

        let id = match Self::allocate_dispute_id(&env) {
            Ok(i) => i,
            Err(e) => env.panic_with_error(e),
        };

        let dispute_key = DataKey::Dispute(id);
        let dispute = Dispute {
            id,
            creator: creator.clone(),
            status: DisputeStatus::Open,
            resolver: resolver.clone(),
        };

        // Store in persistent storage with TTL extension.
        env.storage().persistent().set(&dispute_key, &dispute);
        bump_persistent_ttl(&env, dispute_key);
        record_dispute_indexes(&env, &creator, &resolver, id);

        env.events()
            .publish((symbol_short!("created"), id), (creator, resolver));

        id
    }

    /// Create a new dispute whose resolver is an arbitration contract.
    ///
    /// The `creator` must authorize the call and must be the creator of the
    /// arbitration dispute being bound. The arbitration dispute is read through
    /// the binding contract before anything is written, so binding a nonexistent
    /// dispute or someone else's dispute is rejected. Each
    /// `(arbitration_contract, arbitration_dispute_id)` pair can be bound only
    /// once.
    ///
    /// The dispute's `resolver` is set to `arbitration_contract`, and a binding
    /// record ties the dispute to `arbitration_dispute_id` inside that contract.
    /// Once the arbitration dispute reaches a final ruling, `resolve()` may be
    /// called by any address (see [`Self::resolve`]).
    ///
    /// # Errors (panics)
    /// - `ArbitrationDisputeNotFound` – the arbitration dispute does not exist in
    ///                                   the given contract.
    /// - `ArbitrationCreatorMismatch` – `creator` is not the arbitration
    ///                                   dispute's creator.
    /// - `ArbitrationAlreadyBound` – the `(arbitration_contract,
    ///                                   arbitration_dispute_id)` pair is already
    ///                                   bound to another dispute.
    ///
    /// # Events
    /// Publishes `("created", id)` → `(creator, arbitration_contract)` and
    /// `("arb_bound", id)` → `(arbitration_contract, arbitration_dispute_id)`.
    pub fn create_arbitration_dispute(
        env: Env,
        creator: Address,
        arbitration_contract: Address,
        arbitration_dispute_id: u64,
    ) -> u64 {
        bump_instance_ttl(&env);
        pausable::require_not_paused(&env);
        creator.require_auth();

        // Validate the arbitration dispute on-chain before writing anything.
        // `try_invoke_contract` keeps a missing dispute / contract from trapping
        // the whole invocation so callers get a typed error.
        let arbitration_dispute = match env.try_invoke_contract::<ArbitrationDispute, soroban_sdk::Error>(
            &arbitration_contract,
            &Symbol::new(&env, "get_dispute"),
            vec![&env, arbitration_dispute_id.into_val(&env)],
        ) {
            Ok(Ok(dispute)) => dispute,
            _ => env.panic_with_error(DisputeError::ArbitrationDisputeNotFound),
        };
        if arbitration_dispute.creator != creator {
            env.panic_with_error(DisputeError::ArbitrationCreatorMismatch);
        }

        let bound_key = DataKey::ArbitrationBound(arbitration_contract.clone(), arbitration_dispute_id);
        if env.storage().persistent().has(&bound_key) {
            env.panic_with_error(DisputeError::ArbitrationAlreadyBound);
        }

        let id = match Self::allocate_dispute_id(&env) {
            Ok(i) => i,
            Err(e) => env.panic_with_error(e),
        };

        let dispute_key = DataKey::Dispute(id);

        let dispute = Dispute {
            id,
            creator: creator.clone(),
            status: DisputeStatus::Open,
            resolver: arbitration_contract.clone(),
        };
        env.storage().persistent().set(&dispute_key, &dispute);
        bump_persistent_ttl(&env, dispute_key);

        let binding_key = DataKey::ArbitrationBinding(id);
        let binding = ArbitrationBinding {
            arbitration_contract: arbitration_contract.clone(),
            arbitration_dispute_id,
        };
        env.storage().persistent().set(&binding_key, &binding);
        bump_persistent_ttl(&env, binding_key);

        env.storage().persistent().set(&bound_key, &id);
        bump_persistent_ttl(&env, bound_key);
        record_dispute_indexes(&env, &creator, &arbitration_contract, id);

        env.events().publish(
            (symbol_short!("created"), id),
            (creator, arbitration_contract.clone()),
        );
        env.events().publish(
            (symbol_short!("arb_bound"), id),
            (arbitration_contract, arbitration_dispute_id),
        );

        id
    }

    /// Mark an `Open` dispute as `Resolved`.
    ///
    /// Authorization differs by dispute kind:
    /// - **Plain disputes** (no arbitration binding): only the named `resolver`
    ///   may call this, and `caller` must authorize the call.
    /// - **Arbitration-backed disputes**: resolution is **permissionless**. Any
    ///   address may finalize the dispute once the bound arbitration contract
    ///   reports a final `Resolved` ruling, because the outcome is derived from
    ///   the arbitration record via `verify_ruling`, never from `caller`. No
    ///   signature from the arbitration contract is required (it never calls
    ///   back into this contract).
    ///
    /// A dispute that is already `Resolved` or `Closed` cannot be re-resolved.
    ///
    /// # Errors
    /// - `DisputeNotFound`  – no dispute exists with the given `id`.
    /// - `AlreadyClosed`    – the dispute is already in a terminal state
    ///                        (`Resolved` or `Closed`).
    /// - `Unauthorized`     – plain dispute and `caller` is not its resolver.
    /// - `ArbitrationNotResolved` – the bound arbitration dispute has no final
    ///                        `Resolved` ruling.
    /// - `ArbitrationTied`  – the bound arbitration dispute ended in a tie.
    /// - `ArbitrationNoQuorum` – the bound arbitration dispute missed quorum.
    ///
    /// # Events
    /// Publishes `("resolved", id)` → `(creator, caller)` on success. For an
    /// arbitration-backed dispute it also publishes `("arb_res", id)` →
    /// `(arbitration_dispute_id, outcome)`.
    pub fn resolve(env: Env, caller: Address, id: u64) -> Result<(), DisputeError> {
        bump_instance_ttl(&env);
        pausable::require_not_paused(&env);

        let key = DataKey::Dispute(id);
        let mut dispute = Self::get_dispute(env.clone(), id)?;
        let binding = get_binding(&env, id);

        // Plain disputes: resolver-only and the caller must sign. This check
        // runs before the status check so a non-resolver sees Unauthorized.
        // Arbitration-backed disputes are permissionless, so their caller is
        // neither authenticated nor restricted.
        if binding.is_none() {
            caller.require_auth();
            if caller != dispute.resolver {
                return Err(DisputeError::Unauthorized);
            }
        }

        // Terminal-state guard: both Resolved and Closed are terminal for this
        // transition so that idempotent callers get a clear error rather than
        // silently re-resolving.
        if dispute.status != DisputeStatus::Open {
            return Err(DisputeError::AlreadyClosed);
        }

        // Arbitration-backed disputes must present a verified final ruling from
        // the bound arbitration contract before they can be resolved. The ruling
        // is read through the arbitration client; a tie, a no-quorum outcome, or
        // any non-final status leaves the dispute `Open` so it can be retried.
        let mut arbitration_outcome: Option<(u64, u32)> = None;
        if let Some(binding) = binding {
            let ruling = ArbitrationClient::new(&env, &binding.arbitration_contract)
                .get_dispute(&binding.arbitration_dispute_id);
            verify_ruling(ruling.status, ruling.outcome)?;
            arbitration_outcome = Some((binding.arbitration_dispute_id, ruling.outcome));
        }

        dispute.status = DisputeStatus::Resolved;
        env.storage().persistent().set(&key, &dispute);
        bump_persistent_ttl(&env, key);

        env.events().publish(
            (symbol_short!("resolved"), id),
            (dispute.creator.clone(), caller),
        );

        if let Some((arbitration_dispute_id, outcome)) = arbitration_outcome {
            env.events().publish(
                (symbol_short!("arb_res"), id),
                (arbitration_dispute_id, outcome),
            );
        }

        Ok(())
    }

    /// Mark a dispute as `Closed` (terminal state).
    ///
    /// Accepts disputes in either `Open` or `Resolved` state so that callers
    /// can skip the intermediate resolve step if needed. Once `Closed` the
    /// record is immutable.
    ///
    /// # Errors
    /// - `DisputeNotFound`  – no dispute exists with the given `id`.
    /// - `AlreadyClosed`    – the dispute is already `Closed`.
    /// - `Unauthorized`     – `caller` is not the dispute's resolver.
    ///
    /// # Events
    /// Publishes `("closed", id)` → `(creator, caller)` on success.
    pub fn close(env: Env, caller: Address, id: u64) -> Result<(), DisputeError> {
        bump_instance_ttl(&env);
        pausable::require_not_paused(&env);
        caller.require_auth();

        let key = DataKey::Dispute(id);
        let mut dispute = Self::get_dispute(env.clone(), id)?;

        // Authorization check BEFORE status check: a non-resolver always gets
        // Unauthorized, even on closed disputes.
        if caller != dispute.resolver {
            return Err(DisputeError::Unauthorized);
        }

        // Invariant: no double-close.
        if dispute.status == DisputeStatus::Closed {
            return Err(DisputeError::AlreadyClosed);
        }

        dispute.status = DisputeStatus::Closed;
        env.storage().persistent().set(&key, &dispute);
        bump_persistent_ttl(&env, key);

        env.events().publish(
            (symbol_short!("closed"), id),
            (dispute.creator.clone(), caller),
        );

        Ok(())
    }

    // -----------------------------------------------------------------------
    // Read entry points
    // -----------------------------------------------------------------------

    /// Return the arbitration binding for a dispute, or `None` for a plain or
    /// unknown dispute. Refreshes the instance and any existing binding TTL.
    /// No authorization is required and no dispute state is changed.
    pub fn get_arbitration_binding(env: Env, id: u64) -> Option<ArbitrationBinding> {
        bump_instance_ttl(&env);
        get_binding(&env, id)
    }

    /// Return the number of disputes created through either creation path.
    /// Returns zero before the first dispute; resolving or closing a dispute
    /// does not reduce the count. Only the instance TTL is refreshed.
    pub fn get_dispute_count(env: Env) -> u64 {
        bump_instance_ttl(&env);
        env.storage()
            .instance()
            .get(&DataKey::DisputeCounter)
            .unwrap_or(0)
    }

    /// Fetch a dispute by ID.
    ///
    /// # Errors
    /// - `DisputeNotFound` – no dispute exists with the given `id`.
    pub fn get_dispute(env: Env, id: u64) -> Result<Dispute, DisputeError> {
        bump_instance_ttl(&env);
        let key = DataKey::Dispute(id);
        let dispute = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(DisputeError::DisputeNotFound)?;
        bump_persistent_ttl(&env, key);
        Ok(dispute)
    }

    /// Get a paginated list of dispute IDs created by an address.
    ///
    /// The cursor is a 0-based index in creation order. Each page reads at most
    /// 200 indexed entries; a zero limit uses the default of 50.
    ///
    /// # Errors
    /// - `CursorOutOfRange` – `cursor` is greater than or equal to the
    ///                        creator's indexed dispute count.
    pub fn get_disputes_by_creator(
        env: Env,
        creator: Address,
        cursor: u32,
        limit: u32,
    ) -> Result<(Vec<u64>, Option<u32>), DisputeError> {
        get_indexed_disputes_page(
            &env,
            DataKey::CreatorDisputeCount(creator.clone()),
            |index| DataKey::CreatorDispute(creator.clone(), index),
            cursor,
            limit,
        )
    }

    /// Get a paginated list of dispute IDs assigned to a resolver address.
    ///
    /// The cursor is a 0-based index in creation order. Each page reads at most
    /// 200 indexed entries; a zero limit uses the default of 50.
    /// Arbitration-backed disputes are indexed under their arbitration contract
    /// address as the resolver.
    ///
    /// # Errors
    /// - `CursorOutOfRange` – `cursor` is greater than or equal to the
    ///                        resolver's indexed dispute count.
    pub fn get_disputes_by_resolver(
        env: Env,
        resolver: Address,
        cursor: u32,
        limit: u32,
    ) -> Result<(Vec<u64>, Option<u32>), DisputeError> {
        get_indexed_disputes_page(
            &env,
            DataKey::ResolverDisputeCount(resolver.clone()),
            |index| DataKey::ResolverDispute(resolver.clone(), index),
            cursor,
            limit,
        )
    }
}

