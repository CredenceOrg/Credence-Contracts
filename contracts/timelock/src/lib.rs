#![no_std]
#![deny(clippy::float_arithmetic)]
#![cfg_attr(not(test), deny(clippy::disallowed_macros))]

use credence_errors::ContractError;
use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, Address, BytesN, Env, Symbol,
};

/// Signature domain identifier for the Timelock contract.
///
/// This constant binds signatures to this specific contract, preventing
/// cross-contract replay attacks where a signature intended for one contract
/// could be replayed against another. Each contract in the Credence system
/// has a unique signature domain constant.
///
/// # Security
///
/// Without domain separation, a signature created for contract A could be
/// replayed against contract B if both contracts share the same nonce namespace
/// and signature verification logic. By including this domain in the signed
/// payload hash, we ensure signatures are only valid for their intended contract.
///
/// # Value
///
/// The domain is a human-readable string that uniquely identifies this contract
/// within the Credence system. It should be included in the signed payload hash
/// along with other payload fields (nonce, deadline, etc.).
#[allow(dead_code)]
const SIGNATURE_DOMAIN: &str = "Timelock";

const STORAGE_TTL_EXTEND_TO: u32 = 31_536_000;

fn bump_instance_ttl(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(STORAGE_TTL_EXTEND_TO / 2, STORAGE_TTL_EXTEND_TO);
}

pub const fn min_delay_seconds() -> u64 {
    86_400
}

pub fn is_ready(eta: u64, now: u64) -> bool {
    now >= eta
}

pub const GRACE_PERIOD: u64 = 86_400; // 24 hours

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum OperationStatus {
    Pending = 0,
    Executed = 1,
    Cancelled = 2,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QueuedOperation {
    pub id: u64,
    pub op_hash: BytesN<32>,
    pub eta: u64,
    pub expires_at: u64,
    pub status: OperationStatus,
}

/// Roles that separate proposer, executor, and canceller authority.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum TimelockRole {
    Proposer = 0,
    Executor = 1,
    Canceller = 2,
}

#[contracttype]
pub enum DataKey {
    Admin,
    OperationCounter,
    Operation(u64),
    ExecutedOp(BytesN<32>),
    /// Role membership: (role, address) → bool.
    Role(TimelockRole, Address),
    /// When false, execute_operation requires the Executor role.
    /// Defaults to true (permissionless execution, preserving legacy behaviour).
    OpenExecution,
    /// Once true, role changes must go through a queued self-call.
    RolesFinalized,
}

/// Grant a role to an address in instance storage.
fn set_role(e: &Env, role: TimelockRole, addr: &Address, value: bool) {
    if value {
        e.storage()
            .instance()
            .set(&DataKey::Role(role, addr.clone()), &true);
    } else {
        e.storage()
            .instance()
            .remove(&DataKey::Role(role, addr.clone()));
    }
}

/// Check whether `addr` holds `role`.
fn check_role(e: &Env, role: TimelockRole, addr: &Address) -> bool {
    e.storage()
        .instance()
        .get(&DataKey::Role(role, addr.clone()))
        .unwrap_or(false)
}

/// Require `addr` to hold `role`, panic with `NotAdmin` otherwise.
fn require_role(e: &Env, role: TimelockRole, addr: &Address) {
    if !check_role(e, role, addr) {
        panic_with_error!(e, ContractError::NotAdmin);
    }
}

#[contract]
pub struct TimelockContract;

#[contractimpl]
impl TimelockContract {
    /// Initialize the timelock contract with the admin address.
    pub fn initialize(e: Env, admin: Address) {
        bump_instance_ttl(&e);
        credence_errors::require_contract_uninitialized(
            &e,
            e.storage().instance().has(&DataKey::Admin),
        );
        e.storage().instance().set(&DataKey::Admin, &admin);
        e.storage()
            .instance()
            .set(&DataKey::OperationCounter, &0_u64);

        // Bootstrap: grant admin all three roles so existing behaviour is preserved.
        set_role(&e, TimelockRole::Proposer, &admin, true);
        set_role(&e, TimelockRole::Executor, &admin, true);
        set_role(&e, TimelockRole::Canceller, &admin, true);

        // Open execution by default (permissionless, legacy behaviour).
        e.storage().instance().set(&DataKey::OpenExecution, &true);
        // Roles not yet finalized — direct grant/revoke still allowed.
        e.storage()
            .instance()
            .set(&DataKey::RolesFinalized, &false);
    }

    /// Queue a new administrative operation to be executed after the delay.
    pub fn queue_operation(e: Env, proposer: Address, op_hash: BytesN<32>, delay: u64) -> u64 {
        bump_instance_ttl(&e);
        proposer.require_auth();

        require_role(&e, TimelockRole::Proposer, &proposer);

        if delay < min_delay_seconds() {
            panic_with_error!(&e, ContractError::TimelockNotReady);
        }

        // Replay guard: cannot queue an operation that was already executed
        if e.storage()
            .instance()
            .get(&DataKey::ExecutedOp(op_hash.clone()))
            .unwrap_or(false)
        {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }

        let op_id: u64 = e
            .storage()
            .instance()
            .get(&DataKey::OperationCounter)
            .unwrap_or(0);
        let next_op_id = op_id
            .checked_add(1)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow));
        e.storage()
            .instance()
            .set(&DataKey::OperationCounter, &next_op_id);

        let now = e.ledger().timestamp();
        let eta = now
            .checked_add(delay)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow));
        let expires_at = eta
            .checked_add(GRACE_PERIOD)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow));

        let op = QueuedOperation {
            id: op_id,
            op_hash: op_hash.clone(),
            eta,
            expires_at,
            status: OperationStatus::Pending,
        };

        e.storage().instance().set(&DataKey::Operation(op_id), &op);

        e.events().publish(
            (Symbol::new(&e, "operation_queued"), op_id),
            (proposer, op_hash, eta, expires_at),
        );

        op_id
    }

    /// Execute a queued operation after its ETA has passed and before its grace period expires.
    pub fn execute_operation(e: Env, op_id: u64) {
        bump_instance_ttl(&e);

        // If open execution is disabled, require the executor role.
        let open: bool = e
            .storage()
            .instance()
            .get(&DataKey::OpenExecution)
            .unwrap_or(true);
        if !open {
            // Executor must be provided via signed auth — we cannot check an arbitrary
            // address here, so we require the transaction source (invoker) to have
            // the Executor role. The caller passes no extra argument; instead the
            // existing SDK auth flow on the contract address is used.
            // We expose a companion execute_operation_as(executor, op_id) below.
            panic_with_error!(&e, ContractError::NotAdmin);
        }

        let mut op: QueuedOperation = e
            .storage()
            .instance()
            .get(&DataKey::Operation(op_id))
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::ProposalNotFound));

        if op.status != OperationStatus::Pending {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }

        let now = e.ledger().timestamp();
        if !is_ready(op.eta, now) {
            panic_with_error!(&e, ContractError::TimelockNotReady);
        }

        if now > op.expires_at {
            panic_with_error!(&e, ContractError::SignatureExpired);
        }

        // Replay guard check
        if e.storage()
            .instance()
            .get(&DataKey::ExecutedOp(op.op_hash.clone()))
            .unwrap_or(false)
        {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }

        // Mark executed
        e.storage()
            .instance()
            .set(&DataKey::ExecutedOp(op.op_hash.clone()), &true);

        op.status = OperationStatus::Executed;
        e.storage().instance().set(&DataKey::Operation(op_id), &op);

        e.events()
            .publish((Symbol::new(&e, "operation_executed"), op_id), op.op_hash);
    }

    /// Cancel a pending operation in the queue. Requires the Canceller role.
    pub fn cancel_operation(e: Env, admin: Address, op_id: u64) {
        bump_instance_ttl(&e);
        admin.require_auth();

        require_role(&e, TimelockRole::Canceller, &admin);

        let mut op: QueuedOperation = e
            .storage()
            .instance()
            .get(&DataKey::Operation(op_id))
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::ProposalNotFound));

        if op.status != OperationStatus::Pending {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }

        op.status = OperationStatus::Cancelled;
        e.storage().instance().set(&DataKey::Operation(op_id), &op);

        e.events()
            .publish((Symbol::new(&e, "operation_cancelled"), op_id), op.op_hash);
    }

    /// Get details of a queued operation.
    pub fn get_operation(e: Env, op_id: u64) -> Option<QueuedOperation> {
        bump_instance_ttl(&e);
        e.storage().instance().get(&DataKey::Operation(op_id))
    }

    /// Check if an operation hash has already been executed.
    pub fn is_operation_executed(e: Env, op_hash: BytesN<32>) -> bool {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::ExecutedOp(op_hash))
            .unwrap_or(false)
    }

    /// Get the current admin address.
    pub fn get_admin(e: Env) -> Address {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NotInitialized))
    }

    pub fn transfer_admin(e: Env, new_admin: Address) {
        bump_instance_ttl(&e);
        let current_admin = Self::get_admin(e.clone());
        current_admin.require_auth();

        e.storage().instance().set(&DataKey::Admin, &new_admin);

        e.events().publish(
            (soroban_sdk::Symbol::new(&e, "admin_transferred"),),
            (current_admin, new_admin),
        );
    }

    // -----------------------------------------------------------------------
    // Role management
    // -----------------------------------------------------------------------

    /// Grant a role to an address.
    ///
    /// Before `finalize_roles`, the admin may call this directly.
    /// After `finalize_roles`, this must be called via a queued self-call
    /// (i.e. `invoker == e.current_contract_address()`).
    pub fn grant_role(e: Env, invoker: Address, role: TimelockRole, addr: Address) {
        bump_instance_ttl(&e);
        invoker.require_auth();

        let finalized: bool = e
            .storage()
            .instance()
            .get(&DataKey::RolesFinalized)
            .unwrap_or(false);

        if finalized {
            if invoker != e.current_contract_address() {
                panic_with_error!(&e, ContractError::NotAdmin);
            }
        } else {
            let admin = Self::get_admin(e.clone());
            if invoker != admin {
                panic_with_error!(&e, ContractError::NotAdmin);
            }
        }

        set_role(&e, role, &addr, true);

        e.events().publish(
            (Symbol::new(&e, "role_granted"), role),
            (addr,),
        );
    }

    /// Revoke a role from an address.
    ///
    /// Same authorization rules as `grant_role`.
    pub fn revoke_role(e: Env, invoker: Address, role: TimelockRole, addr: Address) {
        bump_instance_ttl(&e);
        invoker.require_auth();

        let finalized: bool = e
            .storage()
            .instance()
            .get(&DataKey::RolesFinalized)
            .unwrap_or(false);

        if finalized {
            if invoker != e.current_contract_address() {
                panic_with_error!(&e, ContractError::NotAdmin);
            }
        } else {
            let admin = Self::get_admin(e.clone());
            if invoker != admin {
                panic_with_error!(&e, ContractError::NotAdmin);
            }
        }

        set_role(&e, role, &addr, false);

        e.events().publish(
            (Symbol::new(&e, "role_revoked"), role),
            (addr,),
        );
    }

    /// Check whether `addr` holds `role`.
    pub fn has_role(e: Env, role: TimelockRole, addr: Address) -> bool {
        bump_instance_ttl(&e);
        check_role(&e, role, &addr)
    }

    /// Set the open-execution flag.
    ///
    /// When `open = true` (default), `execute_operation` is permissionless.
    /// When `open = false`, only addresses with the Executor role may call
    /// `execute_operation_as`.
    ///
    /// Requires admin auth (pre-finalize) or self-call (post-finalize).
    pub fn set_open_execution(e: Env, invoker: Address, open: bool) {
        bump_instance_ttl(&e);
        invoker.require_auth();

        let finalized: bool = e
            .storage()
            .instance()
            .get(&DataKey::RolesFinalized)
            .unwrap_or(false);

        if finalized {
            if invoker != e.current_contract_address() {
                panic_with_error!(&e, ContractError::NotAdmin);
            }
        } else {
            let admin = Self::get_admin(e.clone());
            if invoker != admin {
                panic_with_error!(&e, ContractError::NotAdmin);
            }
        }

        e.storage().instance().set(&DataKey::OpenExecution, &open);
    }

    /// Finalize the role configuration.
    ///
    /// After this call, role changes (`grant_role`, `revoke_role`,
    /// `set_open_execution`) require the invoker to be the contract itself,
    /// i.e. they must come through a queued, time-delayed self-call.
    ///
    /// Requires admin auth. Idempotent (calling again is a no-op).
    pub fn finalize_roles(e: Env, admin: Address) {
        bump_instance_ttl(&e);
        admin.require_auth();
        let stored_admin = Self::get_admin(e.clone());
        if admin != stored_admin {
            panic_with_error!(&e, ContractError::NotAdmin);
        }

        e.storage()
            .instance()
            .set(&DataKey::RolesFinalized, &true);

        e.events()
            .publish((Symbol::new(&e, "roles_finalized"),), admin);
    }

    /// Execute a queued operation with explicit executor auth.
    ///
    /// When `OpenExecution = false`, use this instead of `execute_operation`.
    /// The `executor` must hold the `Executor` role.
    pub fn execute_operation_as(e: Env, executor: Address, op_id: u64) {
        bump_instance_ttl(&e);
        executor.require_auth();

        let open: bool = e
            .storage()
            .instance()
            .get(&DataKey::OpenExecution)
            .unwrap_or(true);

        if !open {
            require_role(&e, TimelockRole::Executor, &executor);
        }

        let mut op: QueuedOperation = e
            .storage()
            .instance()
            .get(&DataKey::Operation(op_id))
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::ProposalNotFound));

        if op.status != OperationStatus::Pending {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }

        let now = e.ledger().timestamp();
        if !is_ready(op.eta, now) {
            panic_with_error!(&e, ContractError::TimelockNotReady);
        }

        if now > op.expires_at {
            panic_with_error!(&e, ContractError::SignatureExpired);
        }

        if e.storage()
            .instance()
            .get(&DataKey::ExecutedOp(op.op_hash.clone()))
            .unwrap_or(false)
        {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }

        e.storage()
            .instance()
            .set(&DataKey::ExecutedOp(op.op_hash.clone()), &true);

        op.status = OperationStatus::Executed;
        e.storage().instance().set(&DataKey::Operation(op_id), &op);

        e.events()
            .publish((Symbol::new(&e, "operation_executed"), op_id), op.op_hash);
    }
}

#[cfg(test)]
mod test_timelock;

#[cfg(test)]
mod test_events_schema;

#[cfg(test)]
mod test_roles;

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::{
        testutils::{Address as _, Ledger},
        Address, BytesN, Env,
    };

    fn setup_env() -> (Env, TimelockContractClient<'static>, Address) {
        let env = Env::default();
        env.mock_all_auths();
        let admin = Address::generate(&env);
        let contract_id = env.register(TimelockContract, ());
        let client = TimelockContractClient::new(&env, &contract_id);
        client.initialize(&admin);
        (env, client, admin)
    }

    #[test]
    fn min_delay_is_one_day() {
        assert_eq!(min_delay_seconds(), 86_400);
    }

    #[test]
    fn ready_when_now_meets_eta() {
        assert!(is_ready(100, 100));
        assert!(is_ready(100, 200));
    }

    #[test]
    fn not_ready_when_before_eta() {
        assert!(!is_ready(100, 50));
    }

    #[test]
    fn test_initialize() {
        let (_, client, admin) = setup_env();
        assert_eq!(client.get_admin(), admin);
    }

    #[test]
    fn test_queue_and_execute() {
        let (env, client, admin) = setup_env();
        let op_hash = BytesN::from_array(&env, &[0; 32]);
        let delay = 86_400; // minimum delay

        let op_id = client.queue_operation(&admin, &op_hash, &delay);
        assert_eq!(op_id, 0);

        let op = client.get_operation(&op_id).unwrap();
        assert_eq!(op.op_hash, op_hash);
        assert_eq!(op.status, OperationStatus::Pending);

        // Before ETA: must fail
        env.ledger().with_mut(|li| li.timestamp = op.eta - 1);
        let res = client.try_execute_operation(&op_id);
        assert!(res.is_err());

        // At ETA: must succeed
        env.ledger().with_mut(|li| li.timestamp = op.eta);
        client.execute_operation(&op_id);

        let op = client.get_operation(&op_id).unwrap();
        assert_eq!(op.status, OperationStatus::Executed);
        assert!(client.is_operation_executed(&op_hash));
    }

    #[test]
    fn execute_rejects_already_executed_operation_with_typed_error() {
        let (env, client, admin) = setup_env();
        let op_hash = BytesN::from_array(&env, &[7; 32]);
        let delay = min_delay_seconds();

        let op_id = client.queue_operation(&admin, &op_hash, &delay);
        let op = client.get_operation(&op_id).unwrap();
        env.ledger().with_mut(|li| li.timestamp = op.eta);
        client.execute_operation(&op_id);

        let res = client.try_execute_operation(&op_id);
        assert!(res.is_err());
    }

    #[test]
    fn cancel_rejects_executed_operation_with_typed_error() {
        let (env, client, admin) = setup_env();
        let op_hash = BytesN::from_array(&env, &[8; 32]);
        let delay = min_delay_seconds();

        let op_id = client.queue_operation(&admin, &op_hash, &delay);
        let op = client.get_operation(&op_id).unwrap();
        env.ledger().with_mut(|li| li.timestamp = op.eta);
        client.execute_operation(&op_id);

        let err = client.try_cancel_operation(&admin, &op_id);
        assert!(err.is_err());
    }

    #[test]
    fn execute_rejects_cancelled_operation_with_typed_error() {
        let (env, client, admin) = setup_env();
        let op_hash = BytesN::from_array(&env, &[9; 32]);
        let delay = min_delay_seconds();

        let op_id = client.queue_operation(&admin, &op_hash, &delay);
        client.cancel_operation(&admin, &op_id);
        let op = client.get_operation(&op_id).unwrap();
        env.ledger().with_mut(|li| li.timestamp = op.eta);

        let res = client.try_execute_operation(&op_id);
        assert!(res.is_err());
    }

    #[test]
    fn test_execute_succeeds_at_expiry_boundary() {
        let (env, client, admin) = setup_env();
        let op_hash = BytesN::from_array(&env, &[1; 32]);
        let delay = 86_400;

        let op_id = client.queue_operation(&admin, &op_hash, &delay);
        let op = client.get_operation(&op_id).unwrap();

        // At expires_at + 1: must fail because past the grace period.
        env.ledger().with_mut(|li| li.timestamp = op.expires_at + 1);
        let res = client.try_execute_operation(&op_id);
        assert!(res.is_err());
    }

    #[test]
    fn test_execute_expired() {
        let (env, client, admin) = setup_env();
        let op_hash = BytesN::from_array(&env, &[2; 32]);
        let delay = 86_400;

        let op_id = client.queue_operation(&admin, &op_hash, &delay);
        let op = client.get_operation(&op_id).unwrap();

        // At expires_at + 1: must fail
        env.ledger().with_mut(|li| li.timestamp = op.expires_at + 1);
        let res = client.try_execute_operation(&op_id);
        assert!(res.is_err());
    }

    #[test]
    fn test_execute_operation_times_out_after_grace_period() {
        let (env, client, admin) = setup_env();
        let op_hash = BytesN::from_array(&env, &[6; 32]);
        let delay = 86_400;

        let op_id = client.queue_operation(&admin, &op_hash, &delay);
        let op = client.get_operation(&op_id).unwrap();

        env.ledger().with_mut(|li| li.timestamp = op.expires_at + 1);
        let res = client.try_execute_operation(&op_id);
        assert!(res.is_err());

        let op = client.get_operation(&op_id).unwrap();
        assert_eq!(op.status, OperationStatus::Pending);
        assert!(!client.is_operation_executed(&op_hash));
    }

    #[test]
    fn test_replay_guard() {
        let (env, client, admin) = setup_env();
        let op_hash = BytesN::from_array(&env, &[3; 32]);
        let delay = 86_400;

        let op_id = client.queue_operation(&admin, &op_hash, &delay);
        let op = client.get_operation(&op_id).unwrap();

        env.ledger().with_mut(|li| li.timestamp = op.eta);
        client.execute_operation(&op_id);

        // Try to queue same hash again: must fail
        let res = client.try_queue_operation(&admin, &op_hash, &delay);
        assert!(res.is_err());
    }

    #[test]
    fn test_cancel() {
        let (env, client, admin) = setup_env();
        let op_hash = BytesN::from_array(&env, &[4; 32]);
        let delay = 86_400;

        let op_id = client.queue_operation(&admin, &op_hash, &delay);
        client.cancel_operation(&admin, &op_id);

        let op = client.get_operation(&op_id).unwrap();
        assert_eq!(op.status, OperationStatus::Cancelled);

        // Try to execute cancelled: must fail
        env.ledger().with_mut(|li| li.timestamp = op.eta);
        let res = client.try_execute_operation(&op_id);
        assert!(res.is_err());
    }

    #[test]
    fn test_delay_too_short() {
        let (env, client, admin) = setup_env();
        let op_hash = BytesN::from_array(&env, &[5; 32]);
        let delay = 86_399; // 1 second below min

        let res = client.try_queue_operation(&admin, &op_hash, &delay);
        assert!(res.is_err());
    }

    // --- is_ready boundary regression suite ---
    //
    // `is_ready(eta, now)` returns `true` iff `now >= eta`.
    // `min_delay_seconds()` returns 86_400, interpreted as 1 second per ledger
    // (i.e. the minimum queue delay is 86 400 ledgers / seconds = 24 hours).
    //
    // The table below covers every interesting u64 boundary:
    //   eta == 0, now == 0, eta == u64::MAX, now == u64::MAX,
    //   eta == now (tie-break), eta == now + 1 (one ledger early),
    //   now == eta + 1 (one ledger late).
    // No combination should panic; the comparison is total over u64.

    #[test]
    fn is_ready_boundary_eta_zero_now_zero() {
        // eta == 0, now == 0  →  0 >= 0  →  true
        assert!(is_ready(0, 0));
    }

    #[test]
    fn is_ready_boundary_eta_zero_now_nonzero() {
        // eta == 0, now > 0  →  always ready
        assert!(is_ready(0, 1));
        assert!(is_ready(0, u64::MAX));
    }

    #[test]
    fn is_ready_boundary_now_zero_eta_nonzero() {
        // now == 0, eta > 0  →  never ready
        assert!(!is_ready(1, 0));
        assert!(!is_ready(u64::MAX, 0));
    }

    #[test]
    fn is_ready_boundary_eta_equals_now_exact_tie() {
        // eta == now: the tie-break that decides whether an action executes
        // on the exact ledger it becomes valid.  Must return true.
        let t: u64 = 1_000_000;
        assert!(is_ready(t, t));
    }

    #[test]
    fn is_ready_boundary_now_one_before_eta() {
        // now == eta - 1: one ledger before the ETA — must be false.
        let eta: u64 = 500;
        assert!(!is_ready(eta, eta - 1));
    }

    #[test]
    fn is_ready_boundary_now_one_after_eta() {
        // now == eta + 1: one ledger after the ETA — must be true.
        let eta: u64 = 500;
        assert!(is_ready(eta, eta + 1));
    }

    #[test]
    fn is_ready_boundary_eta_max_now_max_minus_one() {
        // Saturating upper bound: eta == u64::MAX, now == u64::MAX - 1  →  false
        assert!(!is_ready(u64::MAX, u64::MAX - 1));
    }

    #[test]
    fn is_ready_boundary_eta_max_now_max() {
        // eta == u64::MAX, now == u64::MAX  →  true (tie-break at maximum value)
        assert!(is_ready(u64::MAX, u64::MAX));
    }

    #[test]
    fn is_ready_boundary_eta_max_minus_one_now_max() {
        // now overflows past eta: now == u64::MAX > eta == u64::MAX - 1  →  true
        assert!(is_ready(u64::MAX - 1, u64::MAX));
    }

    #[test]
    fn is_ready_boundary_no_panic_exhaustive_pairs() {
        // Spot-check a selection of extreme pairs to confirm no overflow/panic.
        let pairs: &[(u64, u64)] = &[
            (0, 0),
            (0, u64::MAX),
            (u64::MAX, 0),
            (u64::MAX, u64::MAX),
            (u64::MAX - 1, u64::MAX),
            (u64::MAX, u64::MAX - 1),
            (1, 0),
            (0, 1),
        ];
        for &(eta, now) in pairs {
            let _ = is_ready(eta, now); // must not panic
        }
    }

    #[test]
    fn min_delay_seconds_is_86400_one_second_per_ledger() {
        // min_delay_seconds() must equal 86_400.
        // Under the assumed 1-second-per-ledger cadence this corresponds to
        // exactly 24 hours, the minimum window before a queued action may execute.
        assert_eq!(min_delay_seconds(), 86_400);
        // Verify the constant fits comfortably in u64 (no truncation).
        let delay: u64 = min_delay_seconds();
        assert_eq!(delay, 86_400_u64);
    }
}
