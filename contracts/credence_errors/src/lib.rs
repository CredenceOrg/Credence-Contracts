#![no_std]
#![deny(clippy::float_arithmetic)]
#![cfg_attr(not(test), deny(clippy::disallowed_macros))]

use soroban_sdk::{contracterror, contracttype, panic_with_error, Address, Env};
/// Project-wide version constant.
pub const VERSION: &str = "0.1.0";

pub mod macros;

pub mod lease;
pub use lease::{lease_op, require_matching_lease_scope, require_no_expired_lease, Lease};

/// Panic with `AlreadyInitialized` if the contract has already been initialized.
///
/// # Usage
/// ```ignore
/// credence_errors::require_contract_uninitialized(&e, storage::get_admin(&e).is_some());
/// ```
pub fn require_contract_uninitialized(e: &Env, already_initialized: bool) {
    if already_initialized {
        e.panic_with_error(ContractError::AlreadyInitialized);
    }
}

/// Simple role enum for admin checks.
#[contracttype]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Admin,
    User,
}

/// @title  ErrorCategory
/// @notice Groups errors by domain for monitoring, alerting, and dashboards.
/// @dev    Off-chain consumers should switch on this value first, then on the
///         specific `ContractError` code for fine-grained handling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCategory {
    /// Contract setup and initialization errors (codes 1-99).
    Initialization,
    /// Caller identity and permission errors (codes 100-199).
    Authorization,
    /// Bond lifecycle errors (codes 200-299).
    Bond,
    /// Attestation errors (codes 300-399).
    Attestation,
    /// Registry identity/contract errors (codes 400-499).
    Registry,
    /// Delegation errors (codes 500-599).
    Delegation,
    /// Treasury proposal and balance errors (codes 600-699).
    Treasury,
    /// Safe-math errors (codes 700-799).
    Arithmetic,
    /// Bounty escrow lifecycle errors (codes 800-899).
    Escrow,
}

/// @title  ContractError
/// @notice Canonical error enum shared by all Credence smart contracts.
/// @dev    Codes are wire-stable. Never renumber a variant after deployment.
///         Append new variants at the end of their category block only.
///         Use the ErrorExt trait to retrieve the category and description.
///
/// Error Code Layout:
///   1  -  99  : Initialization
///   100 - 199 : Authorization
///   200 - 299 : Bond
///   300 - 399 : Attestation
///   400 - 499 : Registry
///   500 - 599 : Delegation
///   600 - 699 : Treasury
///   700 - 799 : Arithmetic
///   800 - 899 : Escrow
// Keep conversions generated, but do not export this utility enum as contract
// spec metadata. The shared enum has more variants than Soroban's current
// exported error-enum case vector limit supports, and this crate is not a
// deployed contract interface.
#[contracterror(export = false)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum ContractError {
    // --- Initialization (1-99) ---
    /// Contract has not been initialized yet.
    /// Replaces: panic!("not initialized")
    /// Contracts: bond, registry, delegation, treasury
    /// Wire-stable: do not renumber this error code.
    NotInitialized = 1,

    /// Contract has already been initialized and cannot be re-initialized.
    /// Replaces: panic!("already initialized")
    /// Contracts: registry
    /// Wire-stable: do not renumber this error code.
    AlreadyInitialized = 2,

    // --- Authorization (100-199) ---
    /// Caller is not the admin.
    /// Replaces: panic!("not admin")
    /// Contracts: bond, registry, delegation
    /// Wire-stable: do not renumber this error code.
    NotAdmin = 100,

    /// Caller is not the bond owner.
    /// Replaces: panic!("not bond owner")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    NotBondOwner = 101,

    /// Caller is not an authorized attester for this bond.
    /// Replaces: panic!("unauthorized attester")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    UnauthorizedAttester = 102,

    /// Caller is not the original attester who created the attestation.
    /// Replaces: panic!("only original attester can revoke")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    NotOriginalAttester = 103,

    /// Caller is not an authorized multi-sig pause or treasury signer.
    /// Replaces: panic!("only signer can propose withdrawal")
    ///           panic!("only signer can approve")
    ///           panic!("not pause signer")
    /// Contracts: bond, treasury
    /// Wire-stable: do not renumber this error code.
    NotSigner = 104,

    /// Caller is neither the admin nor an authorized depositor.
    /// Replaces: panic!("only admin or authorized depositor can receive_fee")
    /// Contracts: treasury
    /// Wire-stable: do not renumber this error code.
    UnauthorizedDepositor = 105,

    /// Contract is currently paused and does not allow state mutations.
    /// Replaces: panic!("contract is paused")
    /// Contracts: bond, registry, treasury
    /// Wire-stable: do not renumber this error code.
    ContractPaused = 106,

    /// Pause proposal action value is invalid.
    /// Replaces: panic!("invalid pause action")
    /// Contracts: bond, registry, treasury
    /// Wire-stable: do not renumber this error code.
    InvalidPauseAction = 107,

    /// Not enough approvals to execute the proposal.
    /// Replaces: panic!("insufficient signatures to execute"), panic!("insufficient approvals")
    /// Contracts: multisig, treasury
    /// Wire-stable: do not renumber this error code.
    InsufficientSignatures = 108,

    /// Input BytesN<32> argument is all-zero when a non-zero value is required.
    /// Replaces: panic!("zero bytes32")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    ZeroBytes32 = 109,

    /// Proposed admin is the zero/identity address.
    /// Wire-stable: do not renumber this error code.
    InvalidAdminAddress = 110,

    /// Proposed admin is the same as the current admin.
    /// Wire-stable: do not renumber this error code.
    AdminUnchanged = 111,

    /// Timelock delay has not yet elapsed.
    /// Wire-stable: do not renumber this error code.
    TimelockNotReady = 112,

    /// The target admin is currently suspended (suspended_until > now).
    /// Contracts: admin
    /// Wire-stable: do not renumber this error code.
    AdminSuspended = 113,

    /// Borrows are currently frozen; new bond creation and top-ups are not allowed.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    BorrowFrozen = 114,

    /// No pending admin transfer exists.
    /// Wire-stable: do not renumber this error code.
    NoPendingAdmin = 115,

    /// Actor did not hold the required role at the given ledger timestamp.
    ///
    /// Raised by `require_role_at_ledger` when the actor's `assigned_at`
    /// timestamp is later than the ledger timestamp under inspection, meaning
    /// the role was not yet granted at the time of the delegated action.
    /// Contracts: admin
    /// Wire-stable: do not renumber this error code.
    RoleNotHeldAtLedger = 116,

    /// Emergency drain is not permitted: contract must be paused and timelock window must have elapsed.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    EmergencyDrainNotPermitted = 117,

    /// Supplied timestamp or ledger number is ahead of the current ledger.
    ///
    /// Raised by `verify_no_future_ledger` when the caller-supplied
    /// timestamp exceeds the on-chain ledger timestamp, indicating the
    /// value could not have been produced by the network.
    ///
    /// Contracts: general-purpose
    /// Wire-stable: do not renumber this error code.
    TimestampInFuture = 118,

    /// The target admin is currently suspended (suspended_until > now).
    /// Contracts: admin
    /// Requested max-pause-signers value is zero or exceeds the hard cap.
    /// Contracts: multisig
    /// Wire-stable: do not renumber this error code.
    InvalidMaxPauseSigners = 119,

    /// Scheduled operation outside UTC business hours (Mon-Fri 09:00-17:00).
    /// Contracts: admin, timelock
    /// Wire-stable: do not renumber this error code.
    OutsideBusinessHours = 120,

    /// Lease scope bitmask does not cover the requested operation.
    /// Raised by `require_matching_lease_scope` when `(lease.scope & op) != op`.
    /// Contracts: general-purpose (lease auth)
    /// Wire-stable: do not renumber this error code.
    LeaseScopeMismatch = 121,

    /// Lease `expires_at` has been reached or passed (hard cliff).
    /// Raised by `require_no_expired_lease` when `now >= lease.expires_at`.
    /// Contracts: general-purpose (lease auth)
    /// Wire-stable: do not renumber this error code.
    LeaseExpired = 122,

    /// Cross-contract caller does not match the configured partner address.
    ///
    /// Raised by `require_matching_contract_id` when the incoming caller
    /// differs from the pre-configured expected partner.
    /// Contracts: delegation, bond, registry
    /// Wire-stable: do not renumber this error code.
    CrossContractCallerMismatch = 123,

    /// A storage migration is currently in progress; state mutations are
    /// rejected until it completes.
    /// Raised by `require_no_ongoing_migration`.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    MigrationInProgress = 124,

    /// Registering another pause signer would exceed the configured cap.
    /// Contracts: multisig
    /// Wire-stable: do not renumber this error code.
    MaxPauseSignersExceeded = 125,

    /// Caller is not the required lease signer.
    /// Raised by `require_matching_lease_signer` when `lease.signer != caller`.
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    LeaseSignerMismatch = 126,

    /// Caller does not hold the required role.
    /// Raised by `require_role` when the actor is not assigned the requested
    /// `Role` at the time of the call.
    /// Contracts: anywhere role-based `require_role` is enforced.
    /// Wire-stable: do not renumber this error code.
    RoleRequired = 127,

    /// A queued timelock operation is past its configured execution grace period.
    /// Contracts: timelock
    /// Wire-stable: do not renumber this error code.
    OperationExpired = 128,
    /// Upgrade authorization already exists for the address.
    /// Replaces: panic!("address already authorized")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    UpgradeAuthorizationAlreadyExists = 133,

    /// No upgrade authorization exists for the address.
    /// Replaces: panic!("address not authorized")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    UpgradeAuthorizationNotFound = 129,

    /// An upgrade admin cannot grant themselves an equal or higher role.
    /// Replaces: panic!("cannot grant equal or higher role to self")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    UpgradeSelfRoleNotAllowed = 130,

    /// The last active upgrade admin cannot be revoked.
    /// Replaces: panic!("cannot revoke last upgrade admin")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    LastUpgradeAdmin = 131,

    /// Caller is not the pending upgrade admin.
    /// Replaces: panic!("not pending upgrade admin")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    NotPendingUpgradeAdmin = 132,
    /// Governance approval `approver` does not match the calling admin.
    /// Replaces: panic!("governance approver mismatch")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    GovernanceApproverMismatch = 134,

    /// Governance approval has passed its `expires_at` timestamp.
    /// Replaces: panic!("governance approval expired")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    GovernanceApprovalExpired = 135,

    /// Governance approval `category` does not match the parameter category.
    /// Replaces: panic!("governance approval category mismatch")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    GovernanceApprovalCategoryMismatch = 136,

    // --- Bond (200-299) ---
    /// No bond exists for the given address or key.
    /// Replaces: panic!("no bond")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    BondNotFound = 200,

    /// Bond is not in the active state required for this operation.
    /// Replaces: panic!("bond not active")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    BondNotActive = 201,

    /// Caller balance is insufficient for the requested withdrawal.
    /// Replaces: panic!("insufficient balance for withdrawal")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    InsufficientBalance = 202,

    /// The slash amount exceeds the bonded amount.
    /// Replaces: panic!("slashed amount exceeds bonded amount")
    ///           panic!("slash exceeds bond")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    SlashExceedsBond = 203,

    /// Bond lock-up period has not yet expired.
    /// Replaces: panic!("use withdraw for post lock-up")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    LockupNotExpired = 204,

    /// Operation requires a rolling bond but this bond is not rolling.
    /// Replaces: panic!("not a rolling bond")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    NotRollingBond = 205,

    /// A withdrawal has already been requested for this bond.
    /// Replaces: panic!("withdrawal already requested")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    WithdrawalAlreadyRequested = 206,

    /// Reentrancy was detected; the call is rejected.
    /// Replaces: panic!("reentrancy detected")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    ReentrancyDetected = 207,

    /// Nonce is invalid - either replayed or out of order.
    /// Replaces: panic!("invalid nonce: replay or out-of-order")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    InvalidNonce = 208,

    /// Attester stake would go negative, which is not permitted.
    /// Replaces: panic!("attester stake cannot be negative")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    NegativeStake = 209,

    /// Early-exit configuration has not been set for this bond.
    /// Replaces: panic!("early exit config not set")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    EarlyExitConfigNotSet = 210,

    /// Penalty basis-points value must be in the range 0-10000.
    /// Replaces: panic!("penalty_bps must be <= 10000")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    InvalidPenaltyBps = 211,

    /// Resulting leverage exceeds the configured maximum.
    /// Replaces: panic!("leverage exceeds maximum")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    LeverageExceeded = 212,

    /// Token transfer resulted in different amount than requested (fee-on-transfer tokens).
    /// Replaces: panic!("unsupported token: transfer amount mismatch")
    /// Contracts: bond, dispute_resolution, fixed_duration_bond
    /// Wire-stable: do not renumber this error code.
    UnsupportedToken = 213,

    /// Bond amount must be strictly positive (> 0).
    /// Triggered by: create_bond called with amount <= 0
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    InvalidBondAmount = 214,

    /// Amount argument is explicitly set to zero, which is a bug.
    /// Distinguishes "not set" (None) from "explicitly zero" (Some(0)) via Option<i128>.
    /// Triggered by: require_no_leading_zero_amount with Some(0)
    /// Contracts: bond, treasury
    /// Wire-stable: do not renumber this error code.
    AmountExplicitlyZero = 215,

    /// Bond duration must be strictly positive (> 0).
    /// Triggered by: create_bond called with duration == 0
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    InvalidBondDuration = 216,

    /// Rolling-bond notice_period_duration must be > 0 and <= duration.
    /// Triggered by: create_bond called with is_rolling=true and notice_period_duration == 0
    ///               or notice_period_duration > duration
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    InvalidNoticePeriod = 217,

    /// Bond already exists for this identity.
    /// Triggered by: create_bond called for an identity that already has an active bond
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    BondAlreadyExists = 218,

    /// An idempotency key has already been used for this operation.
    /// Contracts: bond
    // --- Shared Bond/Delegation payload mismatch errors (219-225) ---
    // Wire-stable: codes documented in the note above; kept distinct from the
    // delegation scheme/verifier errors (504-507).
    /// Payload owner does not match expected caller.
    /// Wire-stable: do not renumber this error code.
    OwnerMismatch = 219,

    /// Payload target does not match expected action.
    /// Wire-stable: do not renumber this error code.
    TargetMismatch = 220,

    /// Payload contract_id does not match current contract.
    /// Wire-stable: do not renumber this error code.
    ContractIdMismatch = 221,

    /// A signed payload's deadline has passed.
    /// Replaces: panic!("signature expired")
    /// Contracts: bond, delegation, timelock
    /// Wire-stable: do not renumber this error code.
    SignatureExpired = 222,

    /// Slash treasury address has not been configured.
    /// Triggered by: `slash_bond` when `DataKey::SlashTreasury` is absent.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    TreasuryNotConfigured = 223,

    /// Storage cap for attestations or slash history reached.
    /// Replaces: panic!("storage cap reached")
    /// Wire-stable: do not renumber this error code.
    StorageCapReached = 224,

    /// Off-chain promise hash does not match on-chain execution.
    /// (Payload domain tag does not match expected.)
    /// Wire-stable: do not renumber this error code.
    DomainMismatch = 225,

    /// Pagination cursor is out of range (cursor >= registry_slots).
    /// Triggered by: `scan_liquidation_candidates` when the supplied cursor
    /// equals or exceeds the current registry slot count. Accepting
    /// cursor == registry_slots would silently return a done=true result,
    /// allowing a malicious keeper to synthesize a completed-scan response
    /// without actually scanning any positions.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    CursorOutOfRange = 226,

    /// Batch input exceeds the maximum allowed size constant.
    /// Prevents a single transaction from exhausting CPU/ledger budgets.
    /// Replaces: panic!("batch too large")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    BatchTooLarge = 227,

    /// Batch input is empty (len == 0) when at least one item is required.
    /// Replaces: panic!("empty batch")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    EmptyBatch = 228,

    /// Token decimals are not supported.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    UnsupportedDecimals = 229,

    /// Stringified bytes input is malformed (or of unexpected length).
    /// Contracts: bond, registry (`set_bond_code_hash` under-length input)
    /// Wire-stable: do not renumber this error code.
    InvalidStringifiedBytes = 230,

    /// Token is not authorized for this operation.
    /// Wire-stable: do not renumber this error code.
    UnauthorizedToken = 231,

    /// Idempotency key has already been used.
    /// Wire-stable: do not renumber this error code.
    DuplicateIdempotencyKey = 232,

    /// An internal invariant was violated.
    /// Wire-stable: do not renumber this error code.
    InvariantViolation = 233,

    /// Empty or whitespace-only currency symbol.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    InvalidCurrency = 234,

    /// Snapshot generation does not match the expected generation.
    /// Wire-stable: do not renumber this error code.
    SnapshotGenerationMismatch = 235,

    /// A cooldown request is already pending.
    /// Wire-stable: do not renumber this error code.
    CooldownRequestAlreadyPending = 236,

    /// No cooldown request was found.
    /// Wire-stable: do not renumber this error code.
    CooldownRequestNotFound = 237,

    /// The cooldown period has not yet elapsed.
    /// Wire-stable: do not renumber this error code.
    CooldownPeriodNotElapsed = 238,

    /// User-supplied raw Bytes input exceeds the maximum accepted length.
    /// Raised by `require_finite_bytes` at entrypoint boundaries that accept
    /// caller-controlled `Bytes` (e.g. idempotency salts) to bound hashing
    /// cost and persistent-storage growth before the value is used.
    /// Contracts: bond, registry (`set_bond_code_hash` over-length input)
    /// Wire-stable: do not renumber this error code.
    BytesTooLarge = 239,

    /// A token amount was negative where a non-negative amount is required.
    /// Replaces: panic!("amount must be non-negative")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    NegativeAmount = 240,

    /// The token allowance is smaller than the requested transfer amount.
    /// Replaces: panic!("{}", safe_token::errors::INSUFFICIENT_ALLOWANCE)
    /// Token helper rejected a negative amount.
    /// Replaces: panic!("amount must be non-negative") in bond safe_token helpers.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    InvalidTokenAmount = 249,

    /// Token allowance is below the requested amount.
    /// Replaces: panic!("insufficient token allowance") in bond safe_token helpers.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    InsufficientTokenAllowance = 241,

    /// The configured Stellar network label is not supported.
    /// Replaces: panic!("unsupported stellar network")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    UnsupportedStellarNetwork = 242,
    /// A claim has already been processed and cannot be paid again.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    ClaimAlreadyProcessed = 250,

    /// A claim's expiry time has passed.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    ClaimExpired = 251,

    /// No pending claim exists for the given user and claim ID.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    ClaimNotFound = 252,

    /// The user has no pending claims to process.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    NoPendingClaims = 243,

    /// No pending claims match the processing request.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    NoValidClaimsToProcess = 244,
    /// Fee basis points value is outside the allowed bounds.
    /// Replaces: panic!("fee_bps out of bounds")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    InvalidFeeBps = 253,
    InvalidFeeBps = 240,

    /// No slash record was found for the given identity and index.
    /// Replaces: panic!("slash record not found")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    SlashRecordNotFound = 254,
    SlashRecordNotFound = 241,

    /// Slash is blocked because collateral was increased in the current ledger.
    /// Replaces: panic!("{}", SLASH_BLOCKED_REASON)
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    SameLedgerSlashBlocked = 255,
    SameLedgerSlashBlocked = 242,

    /// Cooldown execution is blocked because collateral was increased in the current ledger.
    /// Replaces: panic!("{}", COOLDOWN_BLOCKED_REASON)
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    SameLedgerCooldownBlocked = 256,
    /// Bond amount is below the minimum required normalized bound.
    /// Replaces: panic!("bond amount below minimum required: ...")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    BondAmountBelowMinimum = 257,

    /// Bond amount exceeds the maximum allowed normalized bound.
    /// Replaces: panic!("bond amount exceeds maximum allowed: ...")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    BondAmountExceedsMaximum = 258,

    /// Bond duration is shorter than the minimum allowed (1 day).
    /// Replaces: panic!("bond duration too short: ...")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    BondDurationTooShort = 259,

    /// Bond duration exceeds the maximum allowed (365 days).
    /// Replaces: panic!("bond duration too long: ...")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    BondDurationTooLong = 260,

    /// Recipient address is the contract itself; self-transfers are rejected.
    /// Replaces: panic!("recipient cannot be the contract itself")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    InvalidRecipient = 261,
    /// Caller holds no upgrade authorization and may not propose an upgrade.
    /// Replaces: panic!("not authorized to propose upgrade")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    UpgradeNotAuthorized = 262,

    /// The caller's upgrade authorization exists but has been deactivated.
    /// Replaces: panic!("authorization not active")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    UpgradeAuthNotActive = 263,

    /// The caller's upgrade authorization has passed its expiry timestamp.
    /// Replaces: panic!("authorization expired")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    UpgradeAuthExpired = 264,

    /// The upgrade proposal is not in `Pending` status.
    /// Replaces: panic!("proposal not pending")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    UpgradeProposalNotPending = 265,

    /// The approver has already approved this upgrade proposal.
    /// Replaces: panic!("already approved")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    UpgradeProposalAlreadyApproved = 266,

    /// The upgrade proposal has not reached `Approved` status.
    /// Replaces: panic!("proposal not approved")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    UpgradeProposalNotApproved = 245,

    /// The implementation passed to execute does not match the proposal.
    /// Replaces: panic!("implementation does not match proposal")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    UpgradeImplementationMismatch = 246,

    /// No current implementation address is recorded for the contract.
    /// Replaces: panic!("no implementation set") and panic!("no current implementation")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    ImplementationNotSet = 247,

    /// The new implementation equals the current implementation.
    /// Replaces: panic!("same implementation")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    SameImplementation = 248,
    /// Protocol parameter value is outside its allowed `[min, max]` bounds.
    /// Replaces: panic!("*_bps out of bounds"), panic!("*_cooldown_secs out of bounds"),
    ///           panic!("*_threshold out of bounds"), panic!("max_leverage out of bounds")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    ParameterOutOfBounds = 267,
    /// A token transfer call failed.
    /// Replaces: panic!("token transfer failed") in bond safe_token helpers.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    TokenTransferFailed = 268,

    /// A token approve call failed.
    /// Replaces: panic!("token approve failed") in bond safe_token helpers.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    TokenApproveFailed = 269,
    /// A rolling-bond withdrawal cannot be settled before a request is made.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    WithdrawalNotRequested = 270,

    /// A bond does not meet the conditions required for liquidation.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    BondNotEligibleForLiquidation = 271,

    /// A contract cannot transfer tokens to itself.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    SelfTransferNotAllowed = 272,
    /// No fees available to collect from the contract.
    /// Replaces: panic!("no fees to collect")
    /// Contracts: fixed_duration_bond
    /// Wire-stable: do not renumber this error code.
    NoFeesToCollect = 273,

    /// Lock period has already elapsed; use normal withdraw instead of early exit.
    /// Replaces: panic!("lock period has already elapsed; use withdraw")
    /// Contracts: fixed_duration_bond
    /// Wire-stable: do not renumber this error code.
    LockupAlreadyElapsed = 274,
    /// Emergency fee basis points exceed 10,000 (100%).
    /// Replaces: panic!("emergency fee bps must be <= {}", math::BPS_DENOMINATOR)
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    InvalidEmergencyFeeBps = 275,

    /// Emergency mode configuration has not been set.
    /// Replaces: panic!("emergency config not set")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    EmergencyConfigNotSet = 276,

    /// No emergency withdrawal record exists for the given id.
    /// Replaces: panic!("record not found")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    EmergencyRecordNotFound = 277,

    /// No emergency mode transition record exists for the given id.
    /// Replaces: panic!("transition not found")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    EmergencyTransitionNotFound = 278,

    /// No emergency drain record exists for the given id.
    /// Replaces: panic!("drain record not found")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    DrainRecordNotFound = 279,
    SameLedgerCooldownBlocked = 243,

    // --- Attestation (300-399) ---
    /// An attestation already exists from this attester for this bond.
    /// Replaces: panic!("duplicate attestation")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    DuplicateAttestation = 300,

    /// No attestation was found for the given key.
    /// Replaces: panic!("attestation not found")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    AttestationNotFound = 301,

    /// Attestation has already been revoked.
    /// Replaces: panic!("attestation already revoked")
    /// Contracts: bond, delegation
    /// Wire-stable: do not renumber this error code.
    AttestationAlreadyRevoked = 302,

    /// Attestation weight must be a positive value.
    /// Replaces: panic!("attestation weight must be positive")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    InvalidAttestationWeight = 303,

    /// Attestation weight exceeds the configured maximum.
    /// Replaces: panic!("attestation weight exceeds maximum")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    AttestationWeightExceedsMax = 304,

    /// Caller-supplied attestation data exceeds the maximum accepted length.
    /// Replaces: panic!("attestation data exceeds maximum length")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    AttestationDataTooLarge = 305,

    /// Configured attestation weight multiplier exceeds the maximum basis points.
    /// Replaces: panic!("multiplier_bps exceeds maximum")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    AttestationMultiplierExceedsMax = 306,

    /// Configured maximum attestation weight exceeds the protocol maximum.
    /// Replaces: panic!("max_weight exceeds maximum")
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    AttestationMaxWeightExceedsMax = 307,

    // --- Registry (400-499) ---
    /// Identity has already been registered in the registry.
    /// Replaces: panic!("identity already registered")
    /// Contracts: registry
    /// Wire-stable: do not renumber this error code.
    IdentityAlreadyRegistered = 400,

    /// Bond contract address has already been registered.
    /// Replaces: panic!("bond contract already registered")
    /// Contracts: registry
    /// Wire-stable: do not renumber this error code.
    BondContractAlreadyRegistered = 401,

    /// Identity is not registered in the registry.
    /// Replaces: panic!("identity not registered")
    /// Contracts: registry
    /// Wire-stable: do not renumber this error code.
    IdentityNotRegistered = 402,

    /// Bond contract is not registered in the registry.
    /// Replaces: panic!("bond contract not registered")
    /// Contracts: registry
    /// Wire-stable: do not renumber this error code.
    BondContractNotRegistered = 403,

    /// Identity or bond contract is already in the deactivated state.
    /// Replaces: panic!("already deactivated")
    /// Contracts: registry
    /// Wire-stable: do not renumber this error code.
    AlreadyDeactivated = 404,

    /// Identity or bond contract is already in the active state.
    /// Replaces: panic!("already active")
    /// Contracts: registry
    /// Wire-stable: do not renumber this error code.
    AlreadyActive = 405,

    /// Provided contract address is not a deployed contract.
    /// Replaces: panic!("invalid contract address")
    /// Contracts: registry
    /// Wire-stable: do not renumber this error code.
    InvalidContractAddress = 406,

    /// Contract code hash verification failed during trustless registration.
    /// The calling contract's WASM code hash does not match the expected bond code hash.
    /// Contracts: registry
    /// Wire-stable: do not renumber this error code.
    ContractCodeVerificationFailed = 407,

    /// Bond contract does not support required interface.
    /// Replaces: panic!("bond contract does not support required interface")
    /// Contracts: registry
    /// Wire-stable: do not renumber this error code.
    UnsupportedInterface = 408,

    // --- Delegation (500-599) ---
    /// Delegation expiry timestamp must be in the future.
    /// Replaces: panic!("expiry must be in the future")
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    ExpiryInPast = 500,

    /// No delegation record was found for the given key.
    /// Replaces: panic!("delegation not found")
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    DelegationNotFound = 501,

    /// Delegation has already been revoked.
    /// Replaces: panic!("already revoked")
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    AlreadyRevoked = 502,

    /// Delegation expiry timestamp exceeds the maximum allowed lifetime.
    /// Triggered by: expires_at > now + MAX_DELEGATION_DURATION
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    DelegationExpiryTooLong = 503,

    /// Unknown or unsupported signature scheme tag.
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    UnknownScheme = 504,

    /// Verifier already registered for the given scheme tag.
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    VerifierAlreadyRegistered = 505,

    /// No verifier registered for the given scheme tag.
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    VerifierNotRegistered = 506,

    /// Signature verification failed for the given scheme and payload.
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    VerificationFailed = 507,

    /// Post-expiry revocation attempted outside the configured grace window.
    /// Triggered when `revocation_grace_period > 0` and
    /// `now > expires_at + revocation_grace_period`.
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    RevocationGraceExpired = 508,

    /// Cleanup attempted on a delegation that is not expired yet.
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    DelegationNotExpired = 509,

    /// Signed operation payload is older than MAX_PAYLOAD_AGE_LEDGERS ledgers.
    ///
    /// An attacker who intercepts a signed `DelegatedActionPayload` and delays
    /// its submission can replay it arbitrarily far in the future as long as
    /// the nonce has not been consumed. `ledger_number` bounds the replay
    /// window to a short, forward-only interval so that a captured-but-unspent
    /// payload automatically expires on-chain.
    ///
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    PayloadTooOld = 510,

    /// Delegation is not active (revoked or expired).
    /// Replaces: panic!("delegation inactive")
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    DelegationInactive = 511,

    /// Off-chain promise hash does not match on-chain execution.
    ///
    /// Raised by `require_kept_promise` when the hash of the off-chain signed
    /// payload (the "promise") does not match the hash of the actual on-chain
    /// execution parameters. This detects cases where a relayer or attacker
    /// submits a payload that differs from what the signer authorized.
    ///
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    PromiseNotKept = 512,

    /// Governance epoch reference in the proposal ID is stale.
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    StaleEpoch = 513,

    /// Admin pause proposal ID was derived in a stale epoch.
    /// Contracts: admin
    /// Wire-stable: do not renumber this error code.
    StaleAdminEpoch = 514,

    /// Signer pause proposal ID was derived in a stale epoch.
    /// Contracts: multisig
    /// Wire-stable: do not renumber this error code.
    StaleSignerEpoch = 515,

    /// A numeric parameter (e.g. a time window, limit, or cap) is outside
    /// the allowed range for this contract.
    /// Contracts: delegation
    /// Wire-stable: do not renumber this error code.
    ParameterOutOfBounds = 516,

    // --- Shared Bond/Delegation payload mismatch errors (218-221) ---
    // Wire-stable: codes documented in the note above; kept distinct from the
    // delegation scheme/verifier errors (504-507).
    DomainMismatch = 225,
    OwnerMismatch = 219,
    TargetMismatch = 220,
    ContractIdMismatch = 221,

    /// A signed payload's deadline has passed.
    /// Replaces: panic!("signature expired")
    /// Contracts: bond, delegation, timelock
    /// Wire-stable: do not renumber this error code.
    SignatureExpired = 222,

    // --- Admin Transfer (115-119) ---
    /// No pending admin transfer exists.
    NoPendingAdmin = 115,

    /// Proposed admin is the zero/identity address.
    InvalidAdminAddress = 110,

    /// Proposed admin is the same as the current admin.
    AdminUnchanged = 111,

    /// Timelock delay has not yet elapsed.
    TimelockNotReady = 112,

    /// Emergency drain is not permitted: contract must be paused and timelock window must have elapsed.
    /// Contracts: bond
    /// Wire-stable: do not renumber this error code.
    EmergencyDrainNotPermitted = 117,

    /// Supplied timestamp or ledger number is ahead of the current ledger.
    ///
    /// Raised by `verify_no_future_ledger` when the caller-supplied
    /// timestamp exceeds the on-chain ledger timestamp, indicating the
    /// value could not have been produced by the network.
    ///
    /// Contracts: general-purpose
    /// Wire-stable: do not renumber this error code.
    TimestampInFuture = 118,

    /// Requested max-pause-signers value is zero or exceeds the hard cap.
    /// Contracts: multisig
    /// Wire-stable: do not renumber this error code.
    InvalidMaxPauseSigners = 119,

    /// Registering another pause signer would exceed the configured cap.
    /// Contracts: multisig
    /// Wire-stable: do not renumber this error code.
    RoleNotHeldAtLedger = 116,

    /// Signature or operation deadline has passed.
    /// Replaces: panic!("signature expired")
    /// Contracts: bond, delegation
    /// Wire-stable: do not renumber this error code.
    SignatureExpired = 222,

    // --- Treasury (600-699) ---
    /// Amount argument must be strictly positive (> 0).
    /// Replaces: panic!("amount must be positive")
    /// Contracts: treasury
    /// Wire-stable: do not renumber this error code.
    AmountMustBePositive = 600,

    /// Approval threshold cannot exceed the current number of signers.
    /// Replaces: panic!("threshold cannot exceed signer count")
    /// Contracts: bond, treasury
    /// Wire-stable: do not renumber this error code.
    ThresholdExceedsSigners = 601,

    /// Treasury balance is insufficient for the requested withdrawal.
    /// Replaces: panic!("insufficient treasury balance")
    /// Contracts: treasury
    /// Wire-stable: do not renumber this error code.
    InsufficientTreasuryBalance = 602,

    /// Governance proposal was not found for the given id.
    /// Replaces: panic!("proposal not found")
    /// Contracts: bond, treasury
    /// Wire-stable: do not renumber this error code.
    ProposalNotFound = 603,

    /// Withdrawal proposal has already been executed.
    /// Replaces: panic!("proposal already executed")
    /// Contracts: treasury
    /// Wire-stable: do not renumber this error code.
    ProposalAlreadyExecuted = 604,

    /// Proposal does not yet have enough approvals to execute.
    /// Replaces: panic!("insufficient approvals to execute")
    /// Contracts: bond, treasury
    /// Wire-stable: do not renumber this error code.
    InsufficientApprovals = 605,

    /// Flashloan callback returned an invalid magic value.
    /// Contracts: treasury
    /// Wire-stable: do not renumber this error code.
    InvalidFlashLoanCallback = 606,

    /// Flashloan principal plus fee was not fully repaid.
    /// Contracts: treasury
    /// Wire-stable: do not renumber this error code.
    FlashLoanRepaymentFailed = 607,

    /// Withdrawal proposal has expired and can no longer be approved or executed.
    /// Contracts: treasury
    /// Wire-stable: do not renumber this error code.
    ProposalExpired = 608,

    /// Settled withdrawal amount fell below the caller's `min_amount_out`
    /// slippage bound. Distinct from `InsufficientTreasuryBalance`: the treasury
    /// had funds, but the realized amount tripped the caller's slippage guard.
    /// Contracts: treasury
    /// Wire-stable: do not renumber this error code.
    SlippageExceeded = 609,

    /// Payment beneficiary does not match the expected treasury address.
    /// Defence-in-depth guard that rejects treasury-flow payments to any
    /// recipient other than the configured treasury. Without this check an
    /// attacker who can influence the `recipient` argument of a treasury-bound
    /// transfer (e.g. via a misconfigured proposal, a confused-deputy
    /// cross-contract call, or a bug that overwrites the stored treasury) can
    /// redirect protocol funds to an attacker-controlled address.
    /// Contracts: bond, treasury
    /// Wire-stable: do not renumber this error code.
    TreasuryBeneficiaryMismatch = 610,

    /// Settlement destination is not a registered corridor.
    /// Raised by `settle` when the caller-supplied destination address has
    /// not been added via `register_corridor`. Corridors are an explicit
    /// admin-managed allowlist, so settlement cannot be routed to an
    /// arbitrary, unvetted destination.
    /// Contracts: treasury
    /// Wire-stable: do not renumber this error code.
    CorridorNotRegistered = 611,

    /// `set_token` was called while the treasury still holds booked balances.
    /// Changing the accounting token with a non-zero `TotalBalance` would
    /// orphan the existing balances: the new token's contract balance could
    /// not back the recorded `TotalBalance`, silently breaking the
    /// `token.balance(contract) >= TotalBalance` invariant. The admin must
    /// drain the treasury to zero before rotating the token.
    /// Contracts: treasury
    /// Wire-stable: do not renumber this error code.
    TokenChangeWithBalance = 612,

    /// The signer has no active signature to revoke from the proposal.
    /// Contracts: multisig
    /// Wire-stable: do not renumber this error code.
    SignatureNotFound = 613,

    // --- Arithmetic (700-799) ---
    /// Integer overflow detected during a checked arithmetic operation.
    /// Replaces: .expect("... overflow")
    /// Contracts: bond, treasury
    /// Wire-stable: do not renumber this error code.
    Overflow = 700,

    /// Integer underflow detected during a checked arithmetic operation.
    /// Replaces: .expect("... underflow")
    /// Contracts: treasury
    /// Wire-stable: do not renumber this error code.
    Underflow = 701,

    /// Division (or remainder) by a zero denominator was attempted.
    /// Replaces: panic!("...") in the safe-math div/ceil_div helpers when `b == 0`.
    /// Contracts: math, bond
    /// Wire-stable: do not renumber this error code.
    DivisionByZero = 702,

    /// Percentage splits do not sum to exactly 10 000 bps.
    /// Contracts: math
    /// Wire-stable: do not renumber this error code.
    InvalidPercentSplit = 703,

    /// Compound period count exceeds the documented maximum.
    /// Raised by `Rate::try_compound` before any multiplication so an
    /// attacker cannot burn the instruction budget with `u32::MAX` periods.
    /// Contracts: math
    /// Wire-stable: do not renumber this error code.
    InvalidPeriodCount = 704,

    // --- Escrow (800-899) ---
    /// No escrow exists for the given id.
    /// Contracts: bounty-escrow
    /// Wire-stable: do not renumber this error code.
    EscrowNotFound = 800,

    /// Escrow is already released or fully refunded and cannot be released.
    /// Contracts: bounty-escrow
    /// Wire-stable: do not renumber this error code.
    EscrowNotReleasable = 801,

    /// Escrow is already released or fully refunded and cannot be refunded.
    /// Contracts: bounty-escrow
    /// Wire-stable: do not renumber this error code.
    EscrowNotRefundable = 802,

    /// Escrow cannot be refunded before its expiry time.
    /// Contracts: bounty-escrow
    /// Wire-stable: do not renumber this error code.
    EscrowNotExpired = 803,

    /// Refund amount exceeds the escrow's remaining balance.
    /// Contracts: bounty-escrow
    /// Wire-stable: do not renumber this error code.
    RefundExceedsRemaining = 804,

    /// Escrow expiry must be in the future.
    /// Contracts: bounty-escrow
    /// Wire-stable: do not renumber this error code.
    InvalidEscrowExpiry = 805,

    /// Caller is neither the escrow depositor nor the contract admin.
    /// Contracts: bounty-escrow
    /// Wire-stable: do not renumber this error code.
    NotEscrowParty = 806,

    // --- Escrow dispute errors (807-812) ---
    /// Escrow is already disputed and cannot be bound to a new arbitration dispute.
    /// Contracts: bounty-escrow
    /// Wire-stable: do not renumber this error code.
    EscrowAlreadyDisputed = 807,

    /// Escrow cannot be bound to a dispute because it is not in a disputable state
    /// (Locked or PartiallyRefunded).
    /// Contracts: bounty-escrow
    /// Wire-stable: do not renumber this error code.
    EscrowNotDisputable = 808,

    /// Escrow is not currently disputed.
    /// Contracts: bounty-escrow
    /// Wire-stable: do not renumber this error code.
    EscrowNotDisputed = 809,

    /// The bound arbitration dispute is not in a final `Resolved` status, or the
    /// outcome is 0 (tie or no-quorum).
    /// Contracts: bounty-escrow
    /// Wire-stable: do not renumber this error code.
    ArbitrationNotResolved = 810,

    /// The bound arbitration dispute ended in a tie.
    /// Contracts: bounty-escrow
    /// Wire-stable: do not renumber this error code.
    ArbitrationTied = 811,

    /// The bound arbitration dispute ended without meeting quorum.
    /// Contracts: bounty-escrow
    /// Wire-stable: do not renumber this error code.
    ArbitrationNoQuorum = 812,
}

/// @title  ErrorExt
/// @notice Provides category(), description(), and is_recoverable() on every
///         ContractError variant.
/// @dev    Use this for structured logging, monitoring, and off-chain display.
///
/// `is_recoverable()` classifies an error as recoverable when the
/// caller can fix their input or wait for state to change and retry
/// the same kind of operation successfully (e.g. `AlreadyInitialized`,
/// `LockupNotExpired`, `InsufficientSignatures`). It returns `false`
/// for **fatal** errors that indicate either a code-level fault
/// (`Overflow`, `Underflow`, `InvariantViolation`), a security halt
/// (`ReentrancyDetected`), a cryptographic failure
/// (`VerificationFailed`), or a payload binding mismatch
/// (`DomainMismatch`, `OwnerMismatch`, `TargetMismatch`,
/// `ContractIdMismatch`). Off-chain clients (indexers, admin CLI,
/// alerting) should use this signal to decide between
/// "retry/ignore" vs "alert/halt".
///
/// `is_recoverable()` is metadata only: it does not panic, does not
/// allocate, and does not touch storage. It does not change any
/// wire codes, categories, or description strings.
///
/// New `ContractError` variants must be added with an explicit
/// classification - the matching `impl` is exhaustive and the test
/// suite forces a decision for every variant (see `test_is_recoverable_exhaustive`).
pub trait ErrorExt {
    /// @return The ErrorCategory bucket this error belongs to.
    fn category(&self) -> ErrorCategory;

    /// @return A static string description safe for logging or display.
    fn description(&self) -> &'static str;

    /// @return `true` if a caller can fix their input or wait for state to
    ///         change and retry the same operation successfully;
    ///         `false` if the error indicates a code-level fault, security
    ///         halt, or payload-binding mismatch where blind retry will not
    ///         help.
    fn is_recoverable(&self) -> bool;
}

impl ErrorExt for ContractError {
    fn category(&self) -> ErrorCategory {
        match self {
            ContractError::NotInitialized | ContractError::AlreadyInitialized => {
                ErrorCategory::Initialization
            }

            ContractError::NotAdmin
            | ContractError::NotBondOwner
            | ContractError::UnauthorizedAttester
            | ContractError::NotOriginalAttester
            | ContractError::NotSigner
            | ContractError::UnauthorizedDepositor
            | ContractError::ContractPaused
            | ContractError::InvalidPauseAction
            | ContractError::InsufficientSignatures
            | ContractError::ZeroBytes32
            | ContractError::InvalidAdminAddress
            | ContractError::AdminUnchanged
            | ContractError::TimelockNotReady
            | ContractError::OperationExpired
            | ContractError::AdminSuspended
            | ContractError::BorrowFrozen
            | ContractError::NoPendingAdmin
            | ContractError::RoleNotHeldAtLedger
            | ContractError::EmergencyDrainNotPermitted
            | ContractError::TimestampInFuture
            | ContractError::InvalidMaxPauseSigners
            | ContractError::OutsideBusinessHours
            | ContractError::LeaseScopeMismatch
            | ContractError::LeaseExpired
            | ContractError::LeaseSignerMismatch
            | ContractError::StaleAdminEpoch
            | ContractError::StaleSignerEpoch
            | ContractError::CrossContractCallerMismatch
            | ContractError::MigrationInProgress
            | ContractError::MaxPauseSignersExceeded
            | ContractError::RoleRequired
            | ContractError::UpgradeAuthorizationAlreadyExists
            | ContractError::UpgradeAuthorizationNotFound
            | ContractError::UpgradeSelfRoleNotAllowed
            | ContractError::LastUpgradeAdmin
            | ContractError::NotPendingUpgradeAdmin => ErrorCategory::Authorization,
            ContractError::GovernanceApproverMismatch
            | ContractError::GovernanceApprovalExpired
            | ContractError::GovernanceApprovalCategoryMismatch => ErrorCategory::Authorization,

            ContractError::BondNotFound
            | ContractError::BondNotActive
            | ContractError::InsufficientBalance
            | ContractError::SlashExceedsBond
            | ContractError::LockupNotExpired
            | ContractError::NotRollingBond
            | ContractError::WithdrawalAlreadyRequested
            | ContractError::ReentrancyDetected
            | ContractError::InvalidNonce
            | ContractError::NegativeStake
            | ContractError::EarlyExitConfigNotSet
            | ContractError::InvalidPenaltyBps
            | ContractError::LeverageExceeded
            | ContractError::UnsupportedToken
            | ContractError::InvalidBondAmount
            | ContractError::CooldownRequestAlreadyPending
            | ContractError::CooldownRequestNotFound
            | ContractError::CooldownPeriodNotElapsed
            | ContractError::AmountExplicitlyZero
            | ContractError::InvalidBondDuration
            | ContractError::InvalidNoticePeriod
            | ContractError::BondAlreadyExists
            | ContractError::UnauthorizedToken
            | ContractError::InvalidCurrency
            | ContractError::StorageCapReached
            | ContractError::OwnerMismatch
            | ContractError::TargetMismatch
            | ContractError::ContractIdMismatch
            | ContractError::SignatureExpired
            | ContractError::TreasuryNotConfigured
            | ContractError::DomainMismatch
            | ContractError::CursorOutOfRange
            | ContractError::BatchTooLarge
            | ContractError::EmptyBatch
            | ContractError::UnsupportedDecimals
            | ContractError::InvalidStringifiedBytes
            | ContractError::DuplicateIdempotencyKey
            | ContractError::InvariantViolation
            | ContractError::SnapshotGenerationMismatch
            | ContractError::BytesTooLarge
            | ContractError::NegativeAmount
            | ContractError::InsufficientTokenAllowance
            | ContractError::UnsupportedStellarNetwork => ErrorCategory::Bond,
            ContractError::ClaimAlreadyProcessed
            | ContractError::ClaimExpired
            | ContractError::ClaimNotFound
            | ContractError::NoPendingClaims
            | ContractError::NoValidClaimsToProcess => ErrorCategory::Bond,
            ContractError::InvalidFeeBps
            | ContractError::SlashRecordNotFound
            | ContractError::SameLedgerSlashBlocked
            | ContractError::SameLedgerCooldownBlocked => ErrorCategory::Bond,
            ContractError::BondAmountBelowMinimum
            | ContractError::BondAmountExceedsMaximum
            | ContractError::BondDurationTooShort
            | ContractError::BondDurationTooLong
            | ContractError::InvalidRecipient => ErrorCategory::Bond,
            ContractError::UpgradeNotAuthorized
            | ContractError::UpgradeAuthNotActive
            | ContractError::UpgradeAuthExpired
            | ContractError::UpgradeProposalNotPending
            | ContractError::UpgradeProposalAlreadyApproved
            | ContractError::UpgradeProposalNotApproved
            | ContractError::UpgradeImplementationMismatch
            | ContractError::ImplementationNotSet
            | ContractError::SameImplementation => ErrorCategory::Bond,
            ContractError::ParameterOutOfBounds => ErrorCategory::Bond,
            ContractError::InvalidTokenAmount
            | ContractError::TokenTransferFailed
            | ContractError::TokenApproveFailed => ErrorCategory::Bond,
            ContractError::WithdrawalNotRequested
            | ContractError::BondNotEligibleForLiquidation
            | ContractError::SelfTransferNotAllowed => ErrorCategory::Bond,
            ContractError::NoFeesToCollect | ContractError::LockupAlreadyElapsed => {
                ErrorCategory::Bond
            }
            ContractError::InvalidEmergencyFeeBps
            | ContractError::EmergencyConfigNotSet
            | ContractError::EmergencyRecordNotFound
            | ContractError::EmergencyTransitionNotFound
            | ContractError::DrainRecordNotFound => ErrorCategory::Bond,
            ContractError::InvalidFeeBps
            | ContractError::SlashRecordNotFound
            | ContractError::SameLedgerSlashBlocked
            | ContractError::SameLedgerCooldownBlocked => ErrorCategory::Bond,

            ContractError::DuplicateAttestation
            | ContractError::AttestationNotFound
            | ContractError::AttestationAlreadyRevoked
            | ContractError::InvalidAttestationWeight
            | ContractError::AttestationWeightExceedsMax
            | ContractError::AttestationDataTooLarge
            | ContractError::AttestationMultiplierExceedsMax
            | ContractError::AttestationMaxWeightExceedsMax => ErrorCategory::Attestation,

            ContractError::IdentityAlreadyRegistered
            | ContractError::BondContractAlreadyRegistered
            | ContractError::IdentityNotRegistered
            | ContractError::BondContractNotRegistered
            | ContractError::AlreadyDeactivated
            | ContractError::AlreadyActive
            | ContractError::InvalidContractAddress
            | ContractError::ContractCodeVerificationFailed
            | ContractError::UnsupportedInterface => ErrorCategory::Registry,

            ContractError::ExpiryInPast
            | ContractError::DelegationNotFound
            | ContractError::AlreadyRevoked
            | ContractError::DelegationExpiryTooLong
            | ContractError::UnknownScheme
            | ContractError::VerifierAlreadyRegistered
            | ContractError::VerifierNotRegistered
            | ContractError::VerificationFailed
            | ContractError::RevocationGraceExpired
            | ContractError::DelegationNotExpired
            | ContractError::PayloadTooOld
            | ContractError::DelegationInactive
            | ContractError::PromiseNotKept
            | ContractError::StaleEpoch
            | ContractError::ParameterOutOfBounds => ErrorCategory::Delegation,

            ContractError::AmountMustBePositive
            | ContractError::ThresholdExceedsSigners
            | ContractError::InsufficientTreasuryBalance
            | ContractError::ProposalNotFound
            | ContractError::ProposalAlreadyExecuted
            | ContractError::InsufficientApprovals
            | ContractError::InvalidFlashLoanCallback
            | ContractError::FlashLoanRepaymentFailed
            | ContractError::ProposalExpired
            | ContractError::SlippageExceeded
            | ContractError::TreasuryBeneficiaryMismatch
            | ContractError::CorridorNotRegistered
            | ContractError::TokenChangeWithBalance
            | ContractError::SignatureNotFound => ErrorCategory::Treasury,

            ContractError::Overflow
            | ContractError::Underflow
            | ContractError::DivisionByZero
            | ContractError::InvalidPercentSplit
            | ContractError::InvalidPeriodCount => ErrorCategory::Arithmetic,

            ContractError::EscrowNotFound
            | ContractError::EscrowNotReleasable
            | ContractError::EscrowNotRefundable
            | ContractError::EscrowNotExpired
            | ContractError::RefundExceedsRemaining
            | ContractError::InvalidEscrowExpiry
            | ContractError::NotEscrowParty
            | ContractError::EscrowAlreadyDisputed
            | ContractError::EscrowNotDisputable
            | ContractError::EscrowNotDisputed
            | ContractError::ArbitrationNotResolved
            | ContractError::ArbitrationTied
            | ContractError::ArbitrationNoQuorum => ErrorCategory::Escrow,
        }
    }

    fn description(&self) -> &'static str {
        match self {
            ContractError::NotInitialized => "Contract has not been initialized",
            ContractError::AlreadyInitialized => "Contract has already been initialized",
            ContractError::NotAdmin => "Caller is not the admin",
            ContractError::NotBondOwner => "Caller is not the bond owner",
            ContractError::UnauthorizedAttester => "Caller is not an authorized attester",
            ContractError::NotOriginalAttester => "Only the original attester can revoke",
            ContractError::NotSigner => {
                "Caller is not an authorized multi-sig pause or treasury signer"
            }
            ContractError::UnauthorizedDepositor => {
                "Caller is neither admin nor an authorized depositor"
            }
            ContractError::ContractPaused => "Contract is paused",
            ContractError::InvalidPauseAction => "Pause proposal action is invalid",
            ContractError::InsufficientSignatures => "Not enough approvals to execute proposal",
            ContractError::ZeroBytes32 => "Input BytesN<32> argument is all-zero",
            ContractError::InvalidAdminAddress => "Proposed admin is the zero or identity address",
            ContractError::AdminUnchanged => "Proposed admin is the same as the current admin",
            ContractError::TimelockNotReady => "Timelock delay has not yet elapsed",
            ContractError::OperationExpired => "Queued operation execution grace period has expired",
            ContractError::AdminSuspended => "Admin is currently suspended",
            ContractError::BorrowFrozen => {
                "Borrows are frozen: new bond creation and top-ups are not allowed"
            }
            ContractError::NoPendingAdmin => "No pending admin transfer exists",
            ContractError::RoleNotHeldAtLedger => {
                "Actor did not hold the required role at the specified ledger timestamp"
            }
            ContractError::EmergencyDrainNotPermitted => {
                "Emergency drain requires contract to be paused and timelock window to have elapsed"
            }
            ContractError::TimestampInFuture => {
                "Supplied timestamp or ledger number is ahead of the current ledger"
            }
            ContractError::InvalidMaxPauseSigners => {
                "Max-pause-signers value must be greater than zero and within the hard cap"
            }
            ContractError::OutsideBusinessHours => {
                "Scheduled operation falls outside UTC business hours (Mon-Fri 09:00-17:00)"
            }
            ContractError::LeaseScopeMismatch => {
                "Lease scope does not cover the requested operation"
            }
            ContractError::LeaseExpired => {
                "Lease has expired and can no longer authorise operations"
            }
            ContractError::CrossContractCallerMismatch => {
                "Cross-contract caller does not match the configured partner address"
            }
            ContractError::MigrationInProgress => "Migration in progress",
            ContractError::MaxPauseSignersExceeded => {
                "Registering another pause signer would exceed the configured cap"
            }
            ContractError::LeaseSignerMismatch => "Lease signer must match calling actor",
            ContractError::RoleRequired => "Caller does not hold the required role",
            ContractError::UpgradeAuthorizationAlreadyExists => {
                "Upgrade authorization already exists for the address"
            }
            ContractError::UpgradeAuthorizationNotFound => {
                "No upgrade authorization exists for the address"
            }
            ContractError::UpgradeSelfRoleNotAllowed => {
                "Upgrade admin cannot grant themselves an equal or higher role"
            }
            ContractError::LastUpgradeAdmin => "The last upgrade admin cannot be revoked",
            ContractError::NotPendingUpgradeAdmin => {
                "Caller is not the pending upgrade admin"
            }
            ContractError::StaleAdminEpoch => {
                "Admin pause proposal carries a stale epoch reference"
            }
            ContractError::StaleSignerEpoch => {
                "Signer pause proposal carries a stale epoch reference"
            }
            ContractError::BondNotFound => "No bond exists for the supplied identity",
            ContractError::BondNotActive => "Bond is not in an active state",
            ContractError::InsufficientBalance => "Insufficient balance for withdrawal",
            ContractError::SlashExceedsBond => "Slash amount exceeds the bonded amount",
            ContractError::LockupNotExpired => "Lock-up period has not yet expired",
            ContractError::NotRollingBond => "Bond is not configured as a rolling bond",
            ContractError::WithdrawalAlreadyRequested => {
                "A withdrawal has already been requested for this bond"
            }
            ContractError::ReentrancyDetected => "Reentrancy detected; call rejected",
            ContractError::InvalidNonce => "Nonce is replayed or out of order",
            ContractError::NegativeStake => "Attester stake cannot be negative",
            ContractError::EarlyExitConfigNotSet => {
                "Early-exit configuration has not been set for this bond"
            }
            ContractError::InvalidPenaltyBps => "Penalty bps must be in range 0-10000",
            ContractError::LeverageExceeded => {
                "Resulting leverage exceeds the configured maximum"
            }
            ContractError::UnsupportedToken => {
                "Token transfer resulted in different amount than requested (fee-on-transfer tokens not supported)"
            }
            ContractError::InvalidBondAmount => "Bond amount must be strictly positive (> 0)",
            ContractError::AmountExplicitlyZero => {
                "Amount argument is explicitly set to zero, which is a bug (use Option to distinguish not-set from zero)"
            }
            ContractError::InvalidBondDuration => "Bond duration must be strictly positive (> 0)",
            ContractError::InvalidNoticePeriod => {
                "Rolling-bond notice_period_duration must be > 0 and <= duration"
            }
            ContractError::BondAlreadyExists => "Bond already exists for this identity",
            ContractError::OwnerMismatch => "Payload owner does not match expected caller",
            ContractError::TargetMismatch => "Payload target does not match expected action",
            ContractError::ContractIdMismatch => {
                "Payload contract_id does not match current contract"
            }
            ContractError::SignatureExpired => "Signature/operation deadline has passed",
            ContractError::TreasuryNotConfigured => {
                "Slash treasury address has not been configured"
            }
            ContractError::StorageCapReached => {
                "Storage cap for attestations or slash history reached"
            }
            ContractError::DomainMismatch => "Payload domain tag does not match expected",
            ContractError::CursorOutOfRange => {
                "Pagination cursor is out of range (cursor >= registry_slots)"
            }
            ContractError::BatchTooLarge => "Batch input exceeds the maximum allowed size",
            ContractError::EmptyBatch => "Batch input must contain at least one item",
            ContractError::UnsupportedDecimals => {
                "Token decimals are outside the supported normalization range"
            }
            ContractError::InvalidStringifiedBytes => {
                "Hex/base64 stringified bytes input is malformed or too long"
            }
            ContractError::UnauthorizedToken => {
                "Token address is not in the set of accepted tokens"
            }
            ContractError::DuplicateIdempotencyKey => {
                "Idempotency key has already been used for this operation"
            }
            ContractError::InvariantViolation => {
                "Bond storage drift detected; bonded/slashed or attestation counters inconsistent"
            }
            ContractError::InvalidCurrency => "Empty or whitespace-only currency symbol",
            ContractError::SnapshotGenerationMismatch => {
                "Snapshot generation does not match the current state"
            }
            ContractError::CooldownRequestAlreadyPending => {
                "A cooldown withdrawal request is already pending"
            }
            ContractError::CooldownRequestNotFound => {
                "No cooldown withdrawal request exists"
            }
            ContractError::CooldownPeriodNotElapsed => {
                "Cooldown period has not yet elapsed"
            }
            ContractError::BytesTooLarge => {
                "User-supplied Bytes input exceeds the maximum accepted length"
            }
            ContractError::NegativeAmount => "Token amount must be non-negative",
            ContractError::InsufficientTokenAllowance => {
                "Token allowance is smaller than the requested transfer amount"
            }
            ContractError::UnsupportedStellarNetwork => {
                "The configured Stellar network label is not supported"
            }
            ContractError::ClaimAlreadyProcessed => "Claim has already been processed",
            ContractError::ClaimExpired => "Claim has expired",
            ContractError::ClaimNotFound => "No pending claim exists for the given user and ID",
            ContractError::NoPendingClaims => "User has no pending claims to process",
            ContractError::NoValidClaimsToProcess => {
                "No pending claims match the processing request"
            }
            ContractError::InvalidFeeBps => "Fee basis points value is out of bounds",
            ContractError::SlashRecordNotFound => "No slash record found for the given index",
            ContractError::SameLedgerSlashBlocked => {
                "Slash blocked: collateral increased in this ledger"
            }
            ContractError::SameLedgerCooldownBlocked => {
                "Cooldown execution blocked: collateral increased in this ledger"
            }
            ContractError::BondAmountBelowMinimum => {
                "Bond amount is below the minimum required normalized bound"
            }
            ContractError::BondAmountExceedsMaximum => {
                "Bond amount exceeds the maximum allowed normalized bound"
            }
            ContractError::BondDurationTooShort => {
                "Bond duration is shorter than the minimum allowed (1 day)"
            }
            ContractError::BondDurationTooLong => {
                "Bond duration exceeds the maximum allowed (365 days)"
            }
            ContractError::InvalidRecipient => {
                "Recipient address is the contract itself; self-transfers are rejected"
            }
            ContractError::UpgradeNotAuthorized => "Caller is not authorized to propose upgrades",
            ContractError::UpgradeAuthNotActive => "Upgrade authorization is not active",
            ContractError::UpgradeAuthExpired => "Upgrade authorization has expired",
            ContractError::UpgradeProposalNotPending => "Upgrade proposal is not pending",
            ContractError::UpgradeProposalAlreadyApproved => "Approver has already approved this upgrade proposal",
            ContractError::UpgradeProposalNotApproved => "Upgrade proposal has not been approved",
            ContractError::UpgradeImplementationMismatch => "Implementation does not match the upgrade proposal",
            ContractError::ImplementationNotSet => "No implementation address has been set",
            ContractError::SameImplementation => "New implementation is the same as the current implementation",
            ContractError::InvalidTokenAmount => "Token amount must be non-negative",
            ContractError::TokenTransferFailed => "Token transfer failed",
            ContractError::TokenApproveFailed => "Token approval failed",
            ContractError::WithdrawalNotRequested => {
                "A rolling-bond withdrawal has not been requested"
            }
            ContractError::BondNotEligibleForLiquidation => {
                "Bond is not fully slashed or expired without renewal"
            }
            ContractError::SelfTransferNotAllowed => {
                "A contract cannot transfer tokens to itself"
            }
            ContractError::NoFeesToCollect => "No fees to collect",
            ContractError::LockupAlreadyElapsed => {
                "Lock period has already elapsed; use withdraw"
            }
            ContractError::DuplicateAttestation => {
                "Attestation already exists from this attester"
            }
            ContractError::AttestationNotFound => "No attestation found for the given key",
            ContractError::AttestationAlreadyRevoked => "Attestation has already been revoked",
            ContractError::InvalidAttestationWeight => "Attestation weight must be positive",
            ContractError::AttestationWeightExceedsMax => {
                "Attestation weight exceeds the configured maximum"
            }
            ContractError::AttestationDataTooLarge => {
                "Caller-supplied attestation data exceeds the maximum accepted length"
            }
            ContractError::AttestationMultiplierExceedsMax => {
                "Configured attestation weight multiplier exceeds the maximum basis points"
            }
            ContractError::AttestationMaxWeightExceedsMax => {
                "Configured maximum attestation weight exceeds the protocol maximum"
            }
            ContractError::IdentityAlreadyRegistered => {
                "Identity has already been registered in the registry"
            }
            ContractError::BondContractAlreadyRegistered => {
                "Bond contract address has already been registered"
            }
            ContractError::IdentityNotRegistered => "Identity is not registered in the registry",
            ContractError::BondContractNotRegistered => {
                "Bond contract is not registered in the registry"
            }
            ContractError::AlreadyDeactivated => "Record is already in the deactivated state",
            ContractError::AlreadyActive => "Record is already in the active state",
            ContractError::InvalidContractAddress => {
                "Provided contract address is not a deployed contract"
            }
            ContractError::ContractCodeVerificationFailed => {
                "Contract code hash verification failed during trustless registration"
            }
            ContractError::UnsupportedInterface => {
                "Bond contract does not support required interface"
            }
            ContractError::ExpiryInPast => "Delegation expiry must be in the future",
            ContractError::DelegationNotFound => "No delegation found for the given key",
            ContractError::AlreadyRevoked => "Delegation has already been revoked",
            ContractError::DelegationExpiryTooLong => {
                "Delegation expiry exceeds the maximum allowed lifetime"
            }
            ContractError::UnknownScheme => "Unknown or unsupported signature scheme tag",
            ContractError::VerifierAlreadyRegistered => {
                "Verifier already registered for the given scheme tag"
            }
            ContractError::VerifierNotRegistered => {
                "No verifier registered for the given scheme tag"
            }
            ContractError::VerificationFailed => {
                "Signature verification failed for the given scheme and payload"
            }
            ContractError::RevocationGraceExpired => {
                "Post-expiry revocation attempted outside the configured grace window"
            }
            ContractError::DelegationNotExpired => {
                "Cleanup attempted on a delegation that is not expired yet"
            }
            ContractError::PayloadTooOld => {
                "Signed payload ledger_number is older than MAX_PAYLOAD_AGE_LEDGERS ledgers"
            }
            ContractError::DelegationInactive => "Delegation is not active (revoked or expired)",
            ContractError::PromiseNotKept => {
                "Off-chain promise hash does not match on-chain execution"
            }
            ContractError::StaleEpoch => "governance epoch reference is stale",
            ContractError::ParameterOutOfBounds => {
                "Numeric parameter is outside the allowed range for this contract"
            }
            ContractError::AmountMustBePositive => "Amount must be strictly positive",
            ContractError::ThresholdExceedsSigners => {
                "Threshold cannot exceed the current signer count"
            }
            ContractError::InsufficientTreasuryBalance => {
                "Treasury balance is insufficient for withdrawal"
            }
            ContractError::ProposalNotFound => "Governance proposal not found",
            ContractError::ProposalAlreadyExecuted => {
                "Withdrawal proposal has already been executed"
            }
            ContractError::InsufficientApprovals => {
                "Proposal does not have enough approvals to execute"
            }
            ContractError::InvalidFlashLoanCallback => {
                "Flashloan callback returned an invalid magic value"
            }
            ContractError::FlashLoanRepaymentFailed => {
                "Flashloan principal plus fee was not fully repaid"
            }
            ContractError::ProposalExpired => "Withdrawal proposal has expired",
            ContractError::SlippageExceeded => {
                "Settled withdrawal amount fell below the caller's minimum (slippage)"
            }
            ContractError::TreasuryBeneficiaryMismatch => {
                "Payment beneficiary does not match the expected treasury address"
            }
            ContractError::CorridorNotRegistered => {
                "Settlement destination is not a registered corridor"
            }
            ContractError::TokenChangeWithBalance => {
                "Cannot change accounting token while treasury holds a non-zero balance"
            }
            ContractError::SignatureNotFound => "Signer has not signed this proposal",
            ContractError::Overflow => "Integer overflow in checked arithmetic",
            ContractError::Underflow => "Integer underflow in checked arithmetic",
            ContractError::DivisionByZero => "Division by a zero denominator",
            ContractError::InvalidPercentSplit => {
                "Percentage splits do not sum to exactly 10,000 basis points"
            }
            ContractError::InvalidPeriodCount => {
                "Compound period count exceeds the documented maximum"
            }
            ContractError::EscrowNotFound => "No escrow exists for the given id",
            ContractError::EscrowNotReleasable => "Escrow is already released or fully refunded and cannot be released",
            ContractError::EscrowNotRefundable => "Escrow is already released or fully refunded and cannot be refunded",
            ContractError::EscrowNotExpired => "Escrow cannot be refunded before its expiry time",
            ContractError::RefundExceedsRemaining => "Refund amount exceeds the escrow's remaining balance",
            ContractError::InvalidEscrowExpiry => "Escrow expiry must be in the future",
            ContractError::NotEscrowParty => "Caller is neither the escrow depositor nor the contract admin",
            ContractError::EscrowAlreadyDisputed => "Escrow is already disputed",
            ContractError::EscrowNotDisputable => "Escrow is not in a disputable state",
            ContractError::EscrowNotDisputed => "Escrow is not currently disputed",
            ContractError::ArbitrationNotResolved => "Arbitration dispute is not resolved",
            ContractError::ArbitrationTied => "Arbitration dispute ended in a tie",
            ContractError::ArbitrationNoQuorum => "Arbitration dispute ended without quorum",
            ContractError::GovernanceApproverMismatch => {
                "Governance approval approver does not match the calling admin"
            }
            ContractError::GovernanceApprovalExpired => "Governance approval has expired",
            ContractError::GovernanceApprovalCategoryMismatch => {
                "Governance approval category does not match the target parameter category"
            }
            ContractError::ParameterOutOfBounds => {
                "Protocol parameter value is outside its allowed bounds"
            }
            ContractError::InvalidEmergencyFeeBps => {
                "Emergency fee basis points must be between 0 and 10,000"
            }
            ContractError::EmergencyConfigNotSet => "Emergency configuration has not been set",
            ContractError::EmergencyRecordNotFound => {
                "No emergency withdrawal record exists for the given id"
            }
            ContractError::EmergencyTransitionNotFound => {
                "No emergency mode transition record exists for the given id"
            }
            ContractError::DrainRecordNotFound => {
                "No emergency drain record exists for the given id"
            }
        }
    }

    fn is_recoverable(&self) -> bool {
        // Classification rule (informs every arm below):
        //   RECOVERABLE — caller can fix their own input or wait for state
        //                 they observe to change, then retry the same
        //                 kind of operation successfully without code/
        //                 deployment changes.
        //   FATAL       — retrying the same caller input is guaranteed
        //                 to fail, and the fix is not in caller's hands:
        //                 code-level impossibility, security halt,
        //                 cryptographic failure, or system capacity
        //                 reached. Indexers/admins should be alerted;
        //                 clients should NOT retry.
        // Per-arm rationale is the trailing `// ...` comment so reviewers
        // can audit each decision next to its arm. The `///` trait rustdoc
        // captures the rule globally.
        match self {
            // --- Initialization: caller fixes setup state. ---
            ContractError::NotInitialized | ContractError::AlreadyInitialized => true,

            // --- Authorization (100-199) + Admin Transfer:
            //     switch to the correct signer/role, or wait/correct
            //     payload/state. Caller-fixable in every case. ---
            ContractError::NotAdmin
            | ContractError::NotBondOwner
            | ContractError::UnauthorizedAttester
            | ContractError::NotOriginalAttester
            | ContractError::NotSigner
            | ContractError::UnauthorizedDepositor
            | ContractError::ContractPaused           // wait for unpause
            | ContractError::InvalidPauseAction       // correct action byte
            | ContractError::InsufficientSignatures   // gather more approvals
            | ContractError::ZeroBytes32              // supply a non-zero value
            | ContractError::InvalidAdminAddress
            | ContractError::AdminUnchanged
            | ContractError::TimelockNotReady         // wait for delay
            | ContractError::OperationExpired         // cancel and queue a replacement
            | ContractError::AdminSuspended           // wait for suspension to lift
            | ContractError::BorrowFrozen             // wait for unfreeze
            | ContractError::NoPendingAdmin           // call begin_admin_transfer first
            | ContractError::RoleNotHeldAtLedger      // re-sign with a valid ledger timestamp
            | ContractError::EmergencyDrainNotPermitted
            | ContractError::RoleRequired
            | ContractError::UpgradeAuthorizationAlreadyExists
            | ContractError::UpgradeAuthorizationNotFound
            | ContractError::UpgradeSelfRoleNotAllowed
            | ContractError::LastUpgradeAdmin
            | ContractError::NotPendingUpgradeAdmin
            | ContractError::TimestampInFuture
            | ContractError::LeaseScopeMismatch
            | ContractError::LeaseExpired
            | ContractError::LeaseSignerMismatch
            | ContractError::OutsideBusinessHours
            | ContractError::MigrationInProgress
            | ContractError::GovernanceApproverMismatch
            | ContractError::GovernanceApprovalExpired
            | ContractError::GovernanceApprovalCategoryMismatch
            => true, // retry after business hours


            // Admin can supply a valid value / remove a signer or raise the
            // cap, then retry.
            ContractError::InvalidMaxPauseSigners => true,
            ContractError::MaxPauseSignersExceeded => true,

            // Stale epoch proposals cannot be fixed by retry — re-propose in the
            // current bucket.
            ContractError::StaleAdminEpoch | ContractError::StaleSignerEpoch => false,

            // Cross-contract caller mismatch is a security halt; do not retry.
            ContractError::CrossContractCallerMismatch => false,

            // --- Bond (200-299): most errors are caller-fixable. ---
            ContractError::BondNotFound               // create_bond first
            | ContractError::BondNotActive
            | ContractError::InsufficientBalance      // top up
            | ContractError::SlashExceedsBond         // reduce slash amount
            | ContractError::LockupNotExpired         // wait for lock-up expiry
            | ContractError::NotRollingBond
            | ContractError::WithdrawalAlreadyRequested // wait for the existing request
            | ContractError::CooldownRequestAlreadyPending
            | ContractError::CooldownRequestNotFound
            | ContractError::CooldownPeriodNotElapsed
            | ContractError::InvalidNonce               // bump nonce
            | ContractError::SignatureExpired           // re-sign with later deadline
            | ContractError::TreasuryNotConfigured     // configure treasury, then retry
            | ContractError::CursorOutOfRange          // supply a valid cursor
            | ContractError::NegativeStake              // reduce the stake
            | ContractError::EarlyExitConfigNotSet      // configure early exit first
            | ContractError::InvalidPenaltyBps          // use 0..=10000
            | ContractError::LeverageExceeded           // reduce operation size
            | ContractError::UnsupportedToken           // use a safe token (e.g. SAC)
            | ContractError::UnsupportedDecimals
            | ContractError::InvalidBondAmount
            | ContractError::AmountExplicitlyZero     // supply a non-zero amount
            | ContractError::InvalidBondDuration
            | ContractError::InvalidNoticePeriod
            | ContractError::WithdrawalNotRequested  // request a rolling-bond withdrawal first
            | ContractError::BondNotEligibleForLiquidation
            | ContractError::SameLedgerCooldownBlocked // wait until the next ledger
            | ContractError::SelfTransferNotAllowed   // use another recipient
            | ContractError::BondAlreadyExists
            | ContractError::UnauthorizedToken
            | ContractError::InvalidCurrency
            | ContractError::InvalidStringifiedBytes
            | ContractError::SnapshotGenerationMismatch // retry with correct generation
            | ContractError::DuplicateIdempotencyKey    // use a different idempotency key
            | ContractError::BatchTooLarge         // reduce batch size
            | ContractError::EmptyBatch            // supply at least one item
            | ContractError::BytesTooLarge         // resubmit with shorter input
            | ContractError::NegativeAmount        // supply a non-negative amount
            | ContractError::InsufficientTokenAllowance // approve a sufficient allowance
            | ContractError::UnsupportedStellarNetwork // use mainnet or testnet
            | ContractError::ClaimNotFound         // supply a claim ID pending for this user
            | ContractError::NoPendingClaims       // create a claim before processing
            | ContractError::NoValidClaimsToProcess // adjust the filter or pending claims
            | ContractError::InvalidFeeBps         // supply fee_bps within allowed bounds
            | ContractError::SlashRecordNotFound   // query an existing slash record index
            | ContractError::SameLedgerSlashBlocked // retry in a subsequent ledger
            | ContractError::BondAmountBelowMinimum // raise the amount to the minimum
            | ContractError::BondAmountExceedsMaximum // lower the amount to the maximum
            | ContractError::BondDurationTooShort  // extend duration to at least 1 day
            | ContractError::BondDurationTooLong   // shorten duration to at most 365 days
            | ContractError::InvalidRecipient      // supply a non-self recipient
            | ContractError::InvalidFeeBps         // supply fee_bps within allowed bounds
            | ContractError::SlashRecordNotFound   // query an existing slash record index
            | ContractError::SameLedgerSlashBlocked // retry in a subsequent ledger
            | ContractError::SameLedgerCooldownBlocked // retry in a subsequent ledger
            => true,

            // FATAL Bond: caller cannot directly fix any of these.
            ContractError::ClaimAlreadyProcessed
            | ContractError::ClaimExpired
            | ContractError::ReentrancyDetected => false, // terminal state or SECURITY HALT
            | ContractError::UpgradeProposalNotApproved  // wait for approvals then retry
            | ContractError::UpgradeImplementationMismatch  // resubmit with the proposed implementation
            | ContractError::SameImplementation  // supply a different implementation
            | ContractError::ParameterOutOfBounds  // supply a value within [min, max]
            | ContractError::InvalidTokenAmount    // supply a non-negative amount
            | ContractError::TokenTransferFailed   // retry after fixing token balance/state
            | ContractError::TokenApproveFailed   // retry after fixing token state
            | ContractError::NoFeesToCollect       // await fee accumulation before collecting
            | ContractError::LockupAlreadyElapsed  // use normal withdraw instead of early exit
            | ContractError::InvalidEmergencyFeeBps // use 0..=10000
            | ContractError::EmergencyConfigNotSet // configure emergency mode first
            | ContractError::EmergencyRecordNotFound // query an existing record id
            | ContractError::EmergencyTransitionNotFound // query an existing transition id
            | ContractError::DrainRecordNotFound   // query an existing drain record id
            => true,

            // FATAL Bond: caller cannot directly fix any of these.
            ContractError::UpgradeNotAuthorized => false, // admin must grant upgrade authorization
            ContractError::UpgradeAuthNotActive => false, // admin must reactivate authorization
            ContractError::UpgradeAuthExpired => false, // admin must renew authorization
            ContractError::UpgradeProposalNotPending => false, // proposal already left Pending
            ContractError::UpgradeProposalAlreadyApproved => false, // approval already recorded
            ContractError::ImplementationNotSet => false, // implementation must be initialized first
            ContractError::InvariantViolation => false,        // post-write drift detection; code bug
            ContractError::StorageCapReached => false,         // system capacity; only operator prune fixes it => false, // state-epoch mismatch; retry from fresh scan

            // FATAL Bond/Delegation payload binding mismatches.
            // Same payload will fail again; clients must not blindly retry.
            ContractError::DomainMismatch
            | ContractError::OwnerMismatch
            | ContractError::TargetMismatch
            | ContractError::ContractIdMismatch => false,

            // --- Attestation (300-399): all caller-fixable. ---
            ContractError::DuplicateAttestation
            | ContractError::AttestationNotFound
            | ContractError::AttestationAlreadyRevoked
            | ContractError::InvalidAttestationWeight
            | ContractError::AttestationWeightExceedsMax
            | ContractError::AttestationDataTooLarge
            | ContractError::AttestationMultiplierExceedsMax
            | ContractError::AttestationMaxWeightExceedsMax => true,

            // --- Registry (400-499): all caller-fixable. ---
            ContractError::IdentityAlreadyRegistered
            | ContractError::BondContractAlreadyRegistered
            | ContractError::IdentityNotRegistered
            | ContractError::BondContractNotRegistered
            | ContractError::AlreadyDeactivated
            | ContractError::AlreadyActive
            | ContractError::InvalidContractAddress
            | ContractError::ContractCodeVerificationFailed
            | ContractError::UnsupportedInterface => true,

            // --- Delegation (500-599): mostly caller-fixable ---
            ContractError::ExpiryInPast               // supply a future expiry
            | ContractError::DelegationNotFound       // create the delegation first
            | ContractError::AlreadyRevoked           // idempotent
            | ContractError::DelegationExpiryTooLong  // shorten to MAX_DURATION
            | ContractError::VerifierAlreadyRegistered
            | ContractError::VerifierNotRegistered
            | ContractError::DelegationNotExpired
            | ContractError::PayloadTooOld
            | ContractError::ParameterOutOfBounds => true,    // re-submit with a value within the allowed range

            // FATAL Delegation: caller cannot fix these.
            ContractError::UnknownScheme => false,           // scheme tag not supported by this build
            ContractError::VerificationFailed => false,      // crypto failure; same input will fail
            ContractError::RevocationGraceExpired => false,  // terminal; only admin can extend grace
            ContractError::DelegationInactive => false,      // delegation is in terminal state
            ContractError::PromiseNotKept => false,           // off-chain/on-chain hash mismatch; not retryable
            ContractError::StaleEpoch => false,              // stale epoch in proposal; must re-propose

            // --- Treasury (600-699): mostly caller-fixable ---
            ContractError::AmountMustBePositive
            | ContractError::ThresholdExceedsSigners    // lower threshold
            | ContractError::InsufficientTreasuryBalance // top up
            | ContractError::ProposalNotFound
            | ContractError::ProposalAlreadyExecuted    // idempotent
            | ContractError::InsufficientApprovals      // collect more approvals
            | ContractError::ProposalExpired            // create a new proposal
            | ContractError::SlippageExceeded           // retry with looser min_amount_out
            | ContractError::TreasuryBeneficiaryMismatch // call with correct treasury address
            | ContractError::CorridorNotRegistered
            | ContractError::SignatureNotFound => true, // signer may sign before retrying
            ContractError::TokenChangeWithBalance => true, // drain treasury to zero, then retry

            // FATAL Treasury: protocol-level failures.
            ContractError::InvalidFlashLoanCallback => false, // bad magic; same call will fail
            ContractError::FlashLoanRepaymentFailed => false,  // bad repayment; same call will fail



            ContractError::InvalidPercentSplit => true, // caller can provide valid splits
            ContractError::InvalidPeriodCount => true,  // caller can pass fewer periods

            // --- Escrow (800-899) ---
            ContractError::EscrowNotFound => true, // caller supplies a valid id
            ContractError::EscrowNotReleasable => false, // terminal state; same call always fails
            ContractError::EscrowNotRefundable => false, // terminal state; same call always fails
            ContractError::EscrowNotExpired => true, // wait for expiry
            ContractError::RefundExceedsRemaining => true, // caller requests a smaller amount
            ContractError::InvalidEscrowExpiry => true, // caller supplies a later expiry
            ContractError::NotEscrowParty => true, // sign as depositor or admin
            ContractError::EscrowAlreadyDisputed => true, // bind to a different dispute id
            ContractError::EscrowNotDisputable => true, // fund escrow first, then dispute
            ContractError::EscrowNotDisputed => true, // admin clears dispute then retries
            ContractError::ArbitrationNotResolved => true, // wait for final ruling
            ContractError::ArbitrationTied => true, // admin clears tied dispute
            ContractError::ArbitrationNoQuorum => true, // admin clears no-quorum dispute

            // --- Arithmetic (700-799): code-level impossibility. ---
            ContractError::Overflow | ContractError::Underflow => false,
            ContractError::DivisionByZero => false,
        }
    }
}

/// Constructor guard. Reject calls that arrive after the contract was already initialized.
///
/// Pass `already_initialized = <expression that returns true when the contract is
/// already initialized>` (e.g., `storage::get_admin(&e).is_some()`).
/// Panics with `ContractError::AlreadyInitialized` when `true`.
#[macro_export]
macro_rules! require_within_ttl {
    ($env:expr, $expires_at:expr) => {
        if $env.ledger().timestamp() >= $expires_at {
            return Err($crate::ContractError::SignatureExpired);
        }
    };
}

/// Returns `true` when a TTL timestamp has been reached or passed.
///
/// A zero `expires_at` is treated as "never expires" and returns `false`.
pub fn is_expired(e: &Env, expires_at: u64) -> bool {
    expires_at != 0 && e.ledger().timestamp() >= expires_at
}

/// Panics with the supplied error when the TTL has expired.
pub fn require_within_ttl_panic(e: &Env, expires_at: u64, err: ContractError) {
    if is_expired(e, expires_at) {
        panic_with_error!(e, err);
    }
}

/// Returns `Err(ContractError::SignatureExpired)` when the TTL has expired.
pub fn require_within_ttl_result(e: &Env, expires_at: u64) -> Result<(), ContractError> {
    if is_expired(e, expires_at) {
        return Err(ContractError::SignatureExpired);
    }
    Ok(())
}

#[cfg(test)]
mod test_errors;

#[cfg(test)]
mod test_lease_boundaries;

/// Wraps `env.current_contract_address()` with a mock hook for tests.
#[macro_export]
macro_rules! contract_address {
    ($env:expr) => {
        $env.current_contract_address()
    };
}

/// Requires that an `Option<i128>` amount is not explicitly set to zero.
/// This distinguishes "not set" (None) from "explicitly zero" (Some(0)),
/// where the latter indicates a bug in the caller.
/// Returns `ContractError::AmountExplicitlyZero` if the amount is `Some(0)`.
#[macro_export]
macro_rules! require_no_leading_zero_amount {
    ($env:expr, $amount:expr) => {
        if let Some(0) = $amount {
            return Err($crate::ContractError::AmountExplicitlyZero);
        }
    };
}

/// Requires that an i128 amount is strictly positive (> 0), panicking
/// with `ContractError::AmountMustBePositive` if not.
#[macro_export]
macro_rules! require_positive_amount {
    ($env:expr, $amount:expr) => {
        // Fully qualified: an exported macro is expanded at the *call site*, so
        // an unqualified `panic_with_error!` would only resolve if the caller
        // happened to import it.
        if $amount <= 0 {
            ::soroban_sdk::panic_with_error!($env, $crate::ContractError::AmountMustBePositive);
        }
    };
}

/// Rejects a caller-supplied ledger sequence number or timestamp that is
/// strictly ahead of the current on-chain value.
///
/// # Threat being mitigated
///
/// Without this check, an attacker can submit a payload with a far-future
/// `ledger_number` or `timestamp` field. When the staleness check uses
/// `current.saturating_sub(signed_at)`, a future value yields 0 (due to
/// saturation), making the payload appear perpetually fresh and bypassing the
/// entire staleness window.
///
/// # Arguments
///
/// * `e` - The Soroban environment
/// * `ledger_number` - The claimed ledger sequence number or timestamp from the payload
///
/// # Panics
///
/// Panics with `ContractError::TimestampInFuture` when the supplied value is
/// greater than the current ledger sequence or timestamp.
pub fn verify_no_future_ledger(e: &Env, ledger_number: impl Into<u64>) {
    let ledger_number = ledger_number.into();
    let current_sequence = u64::from(e.ledger().sequence());
    if ledger_number > current_sequence {
        e.panic_with_error(ContractError::TimestampInFuture);
    }
}

/// Rejects a caller-supplied ledger sequence number that is strictly ahead of
/// the current on-chain ledger sequence.
///
/// Returns `ContractError::TimestampInFuture` when `$seq` exceeds
/// `env.ledger().sequence()`, preventing the contract from accepting
/// values that could only originate from the future.
#[macro_export]
macro_rules! verify_no_future_ledger_sequence {
    ($env:expr, $seq:expr) => {
        if $seq > $env.ledger().sequence() {
            ::soroban_sdk::panic_with_error!($env, $crate::ContractError::TimestampInFuture);
        }
    };
}

/// Requires a `BytesN<32>` argument to be non-zero.
/// Returns `ContractError::ZeroBytes32` when the value is all-zero.
#[macro_export]
macro_rules! require_non_zero_bytes32 {
    ($env:expr, $val:expr) => {
        if $val == &::soroban_sdk::BytesN::<32>::from_array($env, &[0u8; 32]) {
            return Err($crate::ContractError::ZeroBytes32);
        }
    };
}

/// Requires that a cross-contract caller address matches the expected partner address.
///
/// This is a defence-in-depth guard that prevents attackers from redirecting
/// cross-contract calls to malicious contracts (e.g. a fake verifier, a rogue
/// callback, or a spoofed registry). It should be called before or after
/// `e.invoke_contract()` to ensure the counterparty is the pre-configured
/// partner.
///
/// # Panics
/// Panics with `ContractError::CrossContractCallerMismatch` (code 123) if
/// `caller != expected`.
pub fn require_matching_contract_id(e: &Env, caller: &Address, expected: &Address) {
    if caller != expected {
        panic_with_error!(e, ContractError::CrossContractCallerMismatch);
    }
}

/// Validates that an emergency-drain recipient matches the configured treasury.
///
/// # Panics
/// Panics with `ContractError::TreasuryBeneficiaryMismatch` when
/// `recipient != treasury`.
#[inline]
pub fn require_matching_treasury_beneficiary(e: &Env, recipient: &Address, treasury: &Address) {
    if recipient != treasury {
        panic_with_error!(e, ContractError::TreasuryBeneficiaryMismatch);
    }
}

/// Validates that the provided lease signer address matches the calling actor.
///
/// Defence-in-depth guard for lease-gated operations: without it, an actor
/// who obtains a valid lease object could invoke lease-gated operations as a
/// different actor, bypassing the intended delegation boundary.
///
/// # Panics
/// Panics with `ContractError::LeaseSignerMismatch` (code 126) if
/// `lease != actor`.
#[inline]
pub fn require_matching_lease_signer(e: &Env, lease: &Address, actor: &Address) {
    if lease != actor {
        panic_with_error!(e, ContractError::LeaseSignerMismatch);
    }
}

/// @notice Require that `actor` holds the specified `role`.
///
/// This is a shared, tested RBAC helper that replaces bespoke role-check
/// patterns (e.g. string-panicking `require_admin`, `require_verifier`)
/// with a single typed helper.
///
/// # Arguments
/// * `e` - The Soroban environment
/// * `role` - The `Role` that the actor is expected to hold
/// * `_actor` - The address being checked (reserved for future event emission)
/// * `has_role` - `true` if the actor holds the required role
///
/// # Panics
/// * `ContractError::NotAdmin` (code 100) when `role` is `Role::Admin` and
///   `has_role` is `false`, preserving backward compatibility with existing
///   callers that match on code 100.
/// * `ContractError::RoleRequired` (code 127) when `role` is `Role::User`
///   and `has_role` is `false`.
#[inline]
pub fn require_role(e: &Env, role: Role, _actor: &Address, has_role: bool) {
    if !has_role {
        match role {
            Role::Admin => panic_with_error!(e, ContractError::NotAdmin),
            Role::User => panic_with_error!(e, ContractError::RoleRequired),
        }
    }
}

/// Validates that the provided timestamp (seconds since UNIX epoch) falls
/// within UTC business hours (Monday-Friday, 09:00:00 to 16:59:59).
///
/// # Panics
/// Panics with `ContractError::OutsideBusinessHours` (code 120) if it does
/// not.
#[inline]
pub fn require_within_business_hours(e: &Env, t: u64) {
    let days_since_epoch = t / 86_400;
    // 1970-01-01 was a Thursday.
    // 0 = Thu, 1 = Fri, 2 = Sat, 3 = Sun, 4 = Mon, 5 = Tue, 6 = Wed
    let weekday_shifted = days_since_epoch % 7;
    let is_weekend = weekday_shifted == 2 || weekday_shifted == 3;

    let time_of_day = t % 86_400;
    // 09:00:00 = 32_400
    // 17:00:00 = 61_200
    let is_business_time = (32_400..61_200).contains(&time_of_day);

    if is_weekend || !is_business_time {
        panic_with_error!(e, ContractError::OutsideBusinessHours);
    }
}
