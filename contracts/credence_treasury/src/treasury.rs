//! # Credence Treasury Contract
//!
//! Manages protocol fees and slashed funds with multi-signature withdrawal support.
//! Tracks fund sources (protocol fees vs slashed funds) and emits treasury events.

use credence_errors::ContractError;
use ethnum::U256;
use soroban_sdk::String;
use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, Address, Bytes, Env, Symbol,
    U256 as SdkU256,
};

use crate::pausable;
use crate::receiver::FlashLoanReceiverClient;

const CUMULATIVE_SEGMENT: u128 = (i128::MAX as u128) + 1;

/// Basis-point denominator used for flash loan fee computation.
const BPS_DENOMINATOR: i128 = 10_000;

/// Default proposal time-to-live in ledger seconds (7 days).
const DEFAULT_PROPOSAL_TTL: u64 = 7 * 24 * 60 * 60;

/// Maximum proposal time-to-live in ledger seconds (90 days).
const MAX_PROPOSAL_TTL: u64 = 90 * 24 * 60 * 60;

/// Fund source for accounting and reporting.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FundSource {
    /// Protocol fees (e.g. early exit penalties, service fees).
    ProtocolFee = 0,
    /// Slashed funds from bond slashing.
    SlashedFunds = 1,
}

/// A withdrawal proposal (multi-sig). Created by a signer; executable when approval count >= threshold.
#[contracttype]
#[derive(Clone, Debug)]
pub struct WithdrawalProposal {
    /// Recipient address.
    pub recipient: Address,
    /// Amount to withdraw.
    pub amount: i128,
    /// Ledger timestamp when proposed.
    pub proposed_at: u64,
    /// Proposal expiry timestamp (proposed_at + ttl). Approvals and execution are
    /// rejected once now >= expires_at.
    pub expires_at: u64,
    /// Proposer (signer who created the proposal).
    pub proposer: Address,
    /// True once executed.
    pub executed: bool,
}

/// Lifetime cumulative amount using rollover-safe accounting.
///
/// The represented total is:
/// `rollovers * (i128::MAX + 1) + remainder`
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CumulativeAmount {
    pub rollovers: u64,
    pub remainder: i128,
}

#[contracttype]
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
    /// Total balance (sum of all sources).
    TotalBalance,
    /// Available balance per source: ProtocolFee, SlashedFunds.
    BalanceBySource(FundSource),
    /// Lifetime cumulative amount received across all sources.
    CumulativeReceived,
    /// Lifetime cumulative amount received per source.
    CumulativeReceivedBySource(FundSource),
    /// Authorized depositors (can call receive_fee).
    Depositor(Address),
    /// Signers for multi-sig (can propose and approve withdrawals).
    Signer(Address),
    /// Number of signers (cached for threshold checks).
    SignerCount,
    /// Required number of approvals to execute a withdrawal.
    Threshold,
    /// Next withdrawal proposal id.
    ProposalCounter,
    /// Withdrawal proposal by id.
    Proposal(u64),
    /// Approval: (proposal_id, signer) -> true.
    Approval(u64, Address),
    /// Approval count per proposal (cached for execution check).
    ApprovalCount(u64),
    /// Approvers tracked per proposal.
    ProposalApprovers(u64),
    /// Minimum liquidity that must remain in the treasury after a withdrawal.
    MinLiquidity,
    /// The token address managed by the treasury.
    Token,
    /// Proposal TTL in seconds (default 7 days). Configurable by admin.
    ProposalTtl,
    /// Admin-managed allowlist of settlement destinations. Only addresses
    /// registered here may receive funds via `settle`.
    Corridor(Address),
    /// Reentrancy guard shared by all outbound token-transfer paths.
    WithdrawalLock,
    /// Flash loan fee in basis points, charged on the principal and retained by
    /// the treasury on successful repayment.
    FlashLoanFeeBps,
    /// Pending admin address proposed via `propose_admin`. Cleared on accept or cancel.
    PendingAdmin,
    /// True if a withdrawal proposal has been cancelled.
    ProposalCancelled(u64),
}

#[contract]
pub struct CredenceTreasury;

fn zero_cumulative_amount() -> CumulativeAmount {
    CumulativeAmount {
        rollovers: 0,
        remainder: 0,
    }
}

/// Reconstruct a [] as a single [] host value.
///
/// # Formula
///
///
///
///  alone overflows for multi-rollover sums, so rollover-safe storage
/// splits the value across two fields.  This helper is the single canonical
/// reconstruction so every off-chain consumer uses the same arithmetic.
///
/// # Arguments
/// *  - Contract environment (required to construct the host U256)
/// *  - The rollover-safe cumulative amount to flatten
pub fn cumulative_to_u256(e: &Env, amount: &CumulativeAmount) -> SdkU256 {
    // CUMULATIVE_SEGMENT = 2^127 fits in u128 exactly.
    let segment = SdkU256::from_u128(e, CUMULATIVE_SEGMENT);
    let rollovers = SdkU256::from_u128(e, amount.rollovers as u128);
    // remainder is always in [0, CUMULATIVE_SEGMENT) and fits in u128.
    let remainder = SdkU256::from_u128(e, amount.remainder as u128);
    rollovers.mul(&segment).add(&remainder)
}

fn add_to_cumulative(e: &Env, current: &CumulativeAmount, amount: i128) -> CumulativeAmount {
    let current_remainder = u128::try_from(current.remainder)
        .unwrap_or_else(|_| panic_with_error!(e, ContractError::Underflow));
    let addend = u128::try_from(amount)
        .unwrap_or_else(|_| panic_with_error!(e, ContractError::AmountMustBePositive));
    let sum = current_remainder + addend;
    let rollover_increment = if sum >= CUMULATIVE_SEGMENT {
        1_u64
    } else {
        0_u64
    };
    let remainder = if rollover_increment == 0 {
        sum
    } else {
        sum - CUMULATIVE_SEGMENT
    };

    CumulativeAmount {
        rollovers: current
            .rollovers
            .checked_add(rollover_increment)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::Overflow)),
        remainder: i128::try_from(remainder)
            .unwrap_or_else(|_| panic_with_error!(e, ContractError::Overflow)),
    }
}

pub(crate) fn proportional_deduction(
    e: &Env,
    source_balance: i128,
    amount: i128,
    total: i128,
) -> i128 {
    if source_balance == 0 || amount == 0 {
        return 0;
    }
    if amount == total {
        return source_balance;
    }

    let source = U256::new(
        u128::try_from(source_balance)
            .unwrap_or_else(|_| panic_with_error!(e, ContractError::AmountMustBePositive)),
    );
    let withdrawal = U256::new(
        u128::try_from(amount)
            .unwrap_or_else(|_| panic_with_error!(e, ContractError::AmountMustBePositive)),
    );
    let available = U256::new(
        u128::try_from(total)
            .unwrap_or_else(|_| panic_with_error!(e, ContractError::AmountMustBePositive)),
    );
    let deduction = (source * withdrawal) / available;

    i128::try_from(deduction.as_u128())
        .unwrap_or_else(|_| panic_with_error!(e, ContractError::Overflow))
}

const STORAGE_TTL_EXTEND_TO: u32 = 31_536_000;

fn bump_instance_ttl(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(STORAGE_TTL_EXTEND_TO / 2, STORAGE_TTL_EXTEND_TO);
}

fn acquire_withdrawal_lock(e: &Env) {
    if e.storage()
        .instance()
        .get::<_, bool>(&DataKey::WithdrawalLock)
        .unwrap_or(false)
    {
        panic_with_error!(e, ContractError::ReentrancyDetected);
    }
    e.storage().instance().set(&DataKey::WithdrawalLock, &true);
}

fn release_withdrawal_lock(e: &Env) {
    e.storage().instance().set(&DataKey::WithdrawalLock, &false);
}

#[contractimpl]
impl CredenceTreasury {
    /// Return the contract version.
    pub fn version(e: Env) -> String {
        String::from_str(&e, credence_errors::VERSION)
    }

    /// Initialize the treasury. Sets the admin; only admin can configure signers and depositors.
    ///
    /// @param e The contract environment
    /// @param admin Address that can add/remove signers, set threshold, and manage depositors
    pub fn initialize(e: Env, admin: Address, token: Address) {
        bump_instance_ttl(&e);
        credence_errors::require_contract_uninitialized(
            &e,
            e.storage().instance().has(&DataKey::Admin),
        );
        admin.require_auth();
        e.storage().instance().set(&DataKey::Admin, &admin);
        e.storage().instance().set(&DataKey::Token, &token);
        e.storage().instance().set(&DataKey::Paused, &false);
        e.storage()
            .instance()
            .set(&DataKey::PauseSignerCount, &0_u32);
        e.storage().instance().set(&DataKey::PauseThreshold, &0_u32);
        e.storage()
            .instance()
            .set(&DataKey::PauseProposalCounter, &0_u64);
        e.storage().instance().set(&DataKey::TotalBalance, &0_i128);
        e.storage()
            .instance()
            .set(&DataKey::BalanceBySource(FundSource::ProtocolFee), &0_i128);
        e.storage()
            .instance()
            .set(&DataKey::BalanceBySource(FundSource::SlashedFunds), &0_i128);
        e.storage()
            .instance()
            .set(&DataKey::CumulativeReceived, &zero_cumulative_amount());
        e.storage().instance().set(
            &DataKey::CumulativeReceivedBySource(FundSource::ProtocolFee),
            &zero_cumulative_amount(),
        );
        e.storage().instance().set(
            &DataKey::CumulativeReceivedBySource(FundSource::SlashedFunds),
            &zero_cumulative_amount(),
        );
        e.storage().instance().set(&DataKey::SignerCount, &0_u32);
        e.storage().instance().set(&DataKey::Threshold, &0_u32);
        e.storage()
            .instance()
            .set(&DataKey::ProposalCounter, &0_u64);
        e.storage().instance().set(&DataKey::MinLiquidity, &0_i128);
        e.storage()
            .instance()
            .set(&DataKey::ProposalTtl, &DEFAULT_PROPOSAL_TTL);
        e.storage()
            .instance()
            .set(&DataKey::FlashLoanFeeBps, &0_u32);
        e.events()
            .publish((Symbol::new(&e, "treasury_initialized"),), admin);
    }

    /// Receive protocol fee or slashed funds. Caller must be admin or an authorized depositor.
    ///
    /// # Important Design Notes
    /// This function transfers `amount` of the configured token from `from`
    /// into the treasury and books the **treasury-side** balance delta
    /// (contract balance after minus before), not the requested `amount`. For
    /// a fee-on-transfer token the treasury receives less than `amount`; the
    /// recorded `TotalBalance` therefore always reflects the tokens actually
    /// held, preserving the `token.balance(contract) >= TotalBalance`
    /// invariant.
    ///
    /// # Arguments
    /// * `from` - Caller (must be auth'd; typically admin or an authorized fee-collecting contract)
    /// * `amount` - Requested amount to transfer in (must be > 0)
    /// * `source` - Fund source classification (Protocol fee or slashed funds)
    ///
    /// # Panics
    /// * `AmountMustBePositive` if amount <= 0
    /// * `UnauthorizedDepositor` if caller is neither admin nor an authorized depositor
    /// * `Overflow` if adding the amount would overflow the balance
    pub fn receive_fee(e: Env, from: Address, amount: i128, source: FundSource) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        from.require_auth();
        credence_errors::require_positive_amount!(&e, amount);
        let admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NotInitialized));
        let is_depositor = e
            .storage()
            .instance()
            .get(&DataKey::Depositor(from.clone()))
            .unwrap_or(false);
        if from != admin && !is_depositor {
            panic_with_error!(&e, ContractError::UnauthorizedDepositor);
        }
        let total: i128 = e
            .storage()
            .instance()
            .get(&DataKey::TotalBalance)
            .unwrap_or(0);
        let key_source = DataKey::BalanceBySource(source);
        let source_balance: i128 = e.storage().instance().get(&key_source).unwrap_or(0);

        // Pre-transfer overflow guard on the requested amount so an obviously
        // unbookable inflow is rejected with `Overflow` before any token moves.
        // The post-transfer guard below remains authoritative because a token
        // may deliver a different amount than requested.
        total
            .checked_add(amount)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow));
        source_balance
            .checked_add(amount)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow));

        // Perform the actual token transfer into the treasury and book the
        // treasury-side delta (contract balance after minus before), not the
        // requested `amount`. For a fee-on-transfer token the treasury receives
        // less than `amount`; booking the requested amount would overstate
        // TotalBalance and break `token.balance(contract) >= TotalBalance`.
        let token_addr = Self::get_token(e.clone());
        let token_client = soroban_sdk::token::TokenClient::new(&e, &token_addr);
        let contract_addr = e.current_contract_address();
        let contract_balance_before = token_client.balance(&contract_addr);
        token_client.transfer(&from, &contract_addr, &amount);
        let contract_balance_after = token_client.balance(&contract_addr);
        let received = contract_balance_after
            .checked_sub(contract_balance_before)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));

        let new_total = total
            .checked_add(received)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow));
        let new_source = source_balance
            .checked_add(received)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow));
        let cumulative_total: CumulativeAmount = e
            .storage()
            .instance()
            .get(&DataKey::CumulativeReceived)
            .unwrap_or_else(zero_cumulative_amount);
        let new_cumulative_total = add_to_cumulative(&e, &cumulative_total, received);
        let cumulative_source: CumulativeAmount = e
            .storage()
            .instance()
            .get(&DataKey::CumulativeReceivedBySource(source))
            .unwrap_or_else(zero_cumulative_amount);
        let new_cumulative_source = add_to_cumulative(&e, &cumulative_source, received);
        e.storage()
            .instance()
            .set(&DataKey::TotalBalance, &new_total);
        e.storage().instance().set(&key_source, &new_source);
        e.storage()
            .instance()
            .set(&DataKey::CumulativeReceived, &new_cumulative_total);
        e.storage().instance().set(
            &DataKey::CumulativeReceivedBySource(source),
            &new_cumulative_source,
        );

        e.events().publish(
            (Symbol::new(&e, "treasury_deposit"), from),
            (received, source),
        );
    }

    /// Add an address that can deposit funds via receive_fee (e.g. bond contract).
    ///
    /// Idempotent: if  is already registered this is a no-op so callers
    /// cannot accidentally emit duplicate events or corrupt any future accounting that
    /// keys on the depositor set size.
    ///
    /// @param e The contract environment
    /// @param depositor Address to allow as depositor
    pub fn add_depositor(e: Env, depositor: Address) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NotInitialized));
        admin.require_auth();
        // Duplicate-guard: re-registering an existing depositor is a no-op.
        let already: bool = e
            .storage()
            .instance()
            .get(&DataKey::Depositor(depositor.clone()))
            .unwrap_or(false);
        if already {
            return;
        }
        e.storage()
            .instance()
            .set(&DataKey::Depositor(depositor.clone()), &true);
        e.events()
            .publish((Symbol::new(&e, "depositor_added"),), depositor);
    }

    /// Remove a depositor.
    pub fn remove_depositor(e: Env, depositor: Address) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NotInitialized));
        admin.require_auth();
        e.storage()
            .instance()
            .remove(&DataKey::Depositor(depositor.clone()));
        e.events()
            .publish((Symbol::new(&e, "depositor_removed"),), depositor);
    }

    /// Add a signer for multi-sig withdrawals. Threshold must be <= signer count after add.
    ///
    /// Idempotent: if  is already in the signer set this is a no-op.
    /// This invariant keeps  exactly equal to the distinct signer set size,
    /// which is required for the  gate in
    /// and  to remain meaningful.
    pub fn add_signer(e: Env, signer: Address) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NotInitialized));
        admin.require_auth();
        // Duplicate-guard: SignerCount must stay in lockstep with the distinct signer set.
        // Re-adding an existing signer would double-increment the count, potentially
        // making the configured threshold unreachable (DoS) or structurally weaker.
        let already = e
            .storage()
            .instance()
            .get(&DataKey::Signer(signer.clone()))
            .unwrap_or(false);
        if already {
            return;
        }
        e.storage()
            .instance()
            .set(&DataKey::Signer(signer.clone()), &true);
        let count: u32 = e
            .storage()
            .instance()
            .get(&DataKey::SignerCount)
            .unwrap_or(0);
        let new_count = count
            .checked_add(1)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow));
        e.storage()
            .instance()
            .set(&DataKey::SignerCount, &new_count);
        e.events()
            .publish((Symbol::new(&e, "signer_added"),), signer);
    }

    /// Remove a signer. Threshold is auto-capped to new signer count if needed.
    pub fn remove_signer(e: Env, signer: Address) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NotInitialized));
        admin.require_auth();
        let exists = e
            .storage()
            .instance()
            .get(&DataKey::Signer(signer.clone()))
            .unwrap_or(false);
        if !exists {
            return;
        }
        e.storage()
            .instance()
            .remove(&DataKey::Signer(signer.clone()));
        let count: u32 = e
            .storage()
            .instance()
            .get(&DataKey::SignerCount)
            .unwrap_or(1);
        let new_count = count.saturating_sub(1);
        e.storage()
            .instance()
            .set(&DataKey::SignerCount, &new_count);
        let threshold: u32 = e.storage().instance().get(&DataKey::Threshold).unwrap_or(0);
        if threshold > new_count {
            e.storage().instance().set(&DataKey::Threshold, &new_count);
        }
        e.events()
            .publish((Symbol::new(&e, "signer_removed"),), signer);
    }

    /// Set the number of approvals required to execute a withdrawal. Must be <= signer count.
    pub fn set_threshold(e: Env, threshold: u32) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NotInitialized));
        admin.require_auth();
        let count: u32 = e
            .storage()
            .instance()
            .get(&DataKey::SignerCount)
            .unwrap_or(0);
        if threshold > count {
            panic_with_error!(&e, ContractError::ThresholdExceedsSigners);
        }
        let old_threshold: u32 = e.storage().instance().get(&DataKey::Threshold).unwrap_or(0);
        e.storage().instance().set(&DataKey::Threshold, &threshold);
        // Emit old and new values for auditability
        e.events().publish(
            (Symbol::new(&e, "threshold_updated"),),
            (old_threshold, threshold),
        );
    }

    /// Propose a withdrawal. Only a signer can propose. Creates a proposal that can be approved and executed.
    /// @return proposal_id The id of the new proposal
    pub fn propose_withdrawal(e: Env, proposer: Address, recipient: Address, amount: i128) -> u64 {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        proposer.require_auth();
        let is_signer = e
            .storage()
            .instance()
            .get(&DataKey::Signer(proposer.clone()))
            .unwrap_or(false);
        if !is_signer {
            panic_with_error!(&e, ContractError::NotSigner);
        }
        credence_errors::require_positive_amount!(&e, amount);
        let total: i128 = e
            .storage()
            .instance()
            .get(&DataKey::TotalBalance)
            .unwrap_or(0);
        if amount > total {
            panic_with_error!(&e, ContractError::InsufficientTreasuryBalance);
        }
        let id: u64 = e
            .storage()
            .instance()
            .get(&DataKey::ProposalCounter)
            .unwrap_or(0);
        let next_id = id
            .checked_add(1)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow));
        e.storage()
            .instance()
            .set(&DataKey::ProposalCounter, &next_id);
        let proposed_at = e.ledger().timestamp();
        let ttl: u64 = e
            .storage()
            .instance()
            .get(&DataKey::ProposalTtl)
            .unwrap_or(DEFAULT_PROPOSAL_TTL);
        let expires_at = if ttl == 0 {
            u64::MAX
        } else {
            proposed_at
                .checked_add(ttl)
                .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow))
        };
        let proposal = WithdrawalProposal {
            recipient: recipient.clone(),
            amount,
            proposed_at,
            expires_at,
            proposer: proposer.clone(),
            executed: false,
        };
        e.storage()
            .instance()
            .set(&DataKey::Proposal(id), &proposal);
        e.storage()
            .instance()
            .set(&DataKey::ApprovalCount(id), &0_u32);
        e.events().publish(
            (Symbol::new(&e, "treasury_withdrawal_proposed"), id),
            (recipient, amount, proposer),
        );
        id
    }

    /// Approve a withdrawal proposal. Only signers can approve. When approval count >= threshold, anyone can call execute_withdrawal.
    pub fn approve_withdrawal(e: Env, approver: Address, proposal_id: u64) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        approver.require_auth();
        let is_signer = e
            .storage()
            .instance()
            .get(&DataKey::Signer(approver.clone()))
            .unwrap_or(false);
        if !is_signer {
            panic_with_error!(&e, ContractError::NotSigner);
        }
        let proposal: WithdrawalProposal = e
            .storage()
            .instance()
            .get(&DataKey::Proposal(proposal_id))
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::ProposalNotFound));
        if proposal.executed {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }
        let cancelled: bool = e
            .storage()
            .instance()
            .get(&DataKey::ProposalCancelled(proposal_id))
            .unwrap_or(false);
        if cancelled {
            panic_with_error!(&e, ContractError::ProposalExpired);
        }
        if credence_errors::is_expired(&e, proposal.expires_at) {
            e.events().publish(
                (Symbol::new(&e, "treasury_proposal_expired"), proposal_id),
                (),
            );
            panic_with_error!(&e, ContractError::ProposalExpired);
        }
        let already = e
            .storage()
            .instance()
            .get(&DataKey::Approval(proposal_id, approver.clone()))
            .unwrap_or(false);
        if already {
            return;
        }
        e.storage()
            .instance()
            .set(&DataKey::Approval(proposal_id, approver.clone()), &true);
        let count: u32 = e
            .storage()
            .instance()
            .get(&DataKey::ApprovalCount(proposal_id))
            .unwrap_or(0);
        let new_count = count
            .checked_add(1)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow));
        e.storage()
            .instance()
            .set(&DataKey::ApprovalCount(proposal_id), &new_count);
        e.events().publish(
            (Symbol::new(&e, "treasury_withdrawal_approved"), proposal_id),
            (approver,),
        );
    }

    /// Revoke the caller's approval of a withdrawal proposal. Only signers can
    /// revoke their own approval.
    ///
    /// Fails with `AlreadyRevoked` if the caller has not approved the proposal.
    pub fn revoke_approval(e: Env, signer: Address, proposal_id: u64) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        signer.require_auth();
        let is_signer = e
            .storage()
            .instance()
            .get(&DataKey::Signer(signer.clone()))
            .unwrap_or(false);
        if !is_signer {
            panic_with_error!(&e, ContractError::NotSigner);
        }
        let proposal: WithdrawalProposal = e
            .storage()
            .instance()
            .get(&DataKey::Proposal(proposal_id))
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::ProposalNotFound));
        if proposal.executed {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }
        let cancelled: bool = e
            .storage()
            .instance()
            .get(&DataKey::ProposalCancelled(proposal_id))
            .unwrap_or(false);
        if cancelled || credence_errors::is_expired(&e, proposal.expires_at) {
            panic_with_error!(&e, ContractError::ProposalExpired);
        }
        let has_approval: bool = e
            .storage()
            .instance()
            .get(&DataKey::Approval(proposal_id, signer.clone()))
            .unwrap_or(false);
        if !has_approval {
            panic_with_error!(&e, ContractError::AlreadyRevoked);
        }
        e.storage()
            .instance()
            .remove(&DataKey::Approval(proposal_id, signer.clone()));
        let count: u32 = e
            .storage()
            .instance()
            .get(&DataKey::ApprovalCount(proposal_id))
            .unwrap_or(0);
        let new_count = count
            .checked_sub(1)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));
        e.storage()
            .instance()
            .set(&DataKey::ApprovalCount(proposal_id), &new_count);
        e.events().publish(
            (Symbol::new(&e, "treasury_approval_revoked"), proposal_id),
            (signer,),
        );
    }

    /// Cancel a withdrawal proposal. The proposer or admin may cancel it.
    pub fn cancel_withdrawal(e: Env, caller: Address, proposal_id: u64) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let proposal: WithdrawalProposal = e
            .storage()
            .instance()
            .get(&DataKey::Proposal(proposal_id))
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::ProposalNotFound));
        let admin = Self::get_admin(e.clone());
        if caller != proposal.proposer && caller != admin {
            panic_with_error!(&e, ContractError::NotAdmin);
        }
        caller.require_auth();
        if proposal.executed {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }
        let cancelled: bool = e
            .storage()
            .instance()
            .get(&DataKey::ProposalCancelled(proposal_id))
            .unwrap_or(false);
        if cancelled {
            panic_with_error!(&e, ContractError::ProposalExpired);
        }
        e.storage()
            .instance()
            .set(&DataKey::ProposalCancelled(proposal_id), &true);
        e.events().publish(
            (Symbol::new(&e, "treasury_withdrawal_cancelled"), proposal_id),
            (caller,),
        );
    }

    /// Execute a withdrawal proposal. Callable by anyone once approval count >= threshold.
    ///
    /// This function transfers the tokens to the recipient, marks the proposal as executed,
    /// and updates the internal balance tracking.
    ///
    /// # Arguments
    /// * `proposal_id`   - ID of the approved withdrawal proposal.
    /// * `min_amount_out` - Caller-provided minimum acceptable settlement amount.
    ///                      Reverts with `SlippageExceeded` when the realized
    ///                      `actual_amount` is less than this value, protecting the
    ///                      caller against unfavorable price movement between proposal
    ///                      creation and execution.  Pass `0` to skip the check.
    ///
    /// # Failure modes
    /// This path distinguishes two failures that previously shared one code:
    /// * `InsufficientTreasuryBalance` - the treasury lacks funds or the
    ///   withdrawal would breach the `MinLiquidity` floor (operator must top up).
    /// * `SlippageExceeded` - the treasury had funds but the settled amount fell
    ///   below `min_amount_out` (caller should retry with a looser bound).
    ///
    /// # Events
    /// Emits `treasury_withdrawal_executed` with
    /// `(recipient, expected, actual, treasury_debit)` so off-chain observers
    /// can detect any discrepancy between the proposed and settled amounts,
    /// and between the recipient's received amount and the treasury's debit
    /// (which differ for fee-on-transfer tokens).
    pub fn execute_withdrawal(e: Env, proposal_id: u64, min_amount_out: i128) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let mut proposal: WithdrawalProposal = e
            .storage()
            .instance()
            .get(&DataKey::Proposal(proposal_id))
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::ProposalNotFound));
        let cancelled: bool = e
            .storage()
            .instance()
            .get(&DataKey::ProposalCancelled(proposal_id))
            .unwrap_or(false);
        if cancelled {
            panic_with_error!(&e, ContractError::ProposalExpired);
        }
        if credence_errors::is_expired(&e, proposal.expires_at) {
            e.events().publish(
                (Symbol::new(&e, "treasury_proposal_expired"), proposal_id),
                (),
            );
            panic_with_error!(&e, ContractError::ProposalExpired);
        }
        if proposal.executed {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }
        let threshold: u32 = e.storage().instance().get(&DataKey::Threshold).unwrap_or(0);
        let approvals: u32 = e
            .storage()
            .instance()
            .get(&DataKey::ApprovalCount(proposal_id))
            .unwrap_or(0);
        if approvals < threshold {
            panic_with_error!(&e, ContractError::InsufficientApprovals);
        }
        let total: i128 = e
            .storage()
            .instance()
            .get(&DataKey::TotalBalance)
            .unwrap_or(0);
        if total < proposal.amount {
            panic_with_error!(&e, ContractError::InsufficientTreasuryBalance);
        }

        // Liquidity guard: Ensure remaining balance doesn't breach the minimum floor.
        let min_liquidity: i128 = e
            .storage()
            .instance()
            .get(&DataKey::MinLiquidity)
            .unwrap_or(0);
        let remaining = total
            .checked_sub(proposal.amount)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));
        if remaining < min_liquidity {
            panic_with_error!(&e, ContractError::InsufficientTreasuryBalance);
        }

        // Perform actual token transfer.
        let token_addr = Self::get_token(e.clone());
        let token_client = soroban_sdk::token::TokenClient::new(&e, &token_addr);
        let contract_addr = e.current_contract_address();

        acquire_withdrawal_lock(&e);
        let recipient_balance_before = token_client.balance(&proposal.recipient);
        let contract_balance_before = token_client.balance(&contract_addr);
        token_client.transfer(&contract_addr, &proposal.recipient, &proposal.amount);
        let recipient_balance_after = token_client.balance(&proposal.recipient);
        let contract_balance_after = token_client.balance(&contract_addr);

        let actual_amount = recipient_balance_after
            .checked_sub(recipient_balance_before)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));

        // Slippage guard: revert if the settled amount falls below the caller's
        // threshold. This is a distinct failure mode from a balance/liquidity
        // shortfall (which raises `InsufficientTreasuryBalance` above): here the
        // treasury had funds but the realized amount tripped the caller's bound,
        // so callers and indexers must be able to tell the two apart.
        if actual_amount < min_amount_out {
            panic_with_error!(&e, ContractError::SlippageExceeded);
        }

        // Book the *treasury-side* debit (contract balance before minus after),
        // not the recipient's received delta. These differ for fee-on-transfer
        // tokens: the treasury always sends `proposal.amount`, so that is what
        // must leave TotalBalance, keeping
        // `token.balance(contract) >= TotalBalance` intact.
        let treasury_debit = contract_balance_before
            .checked_sub(contract_balance_after)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));

        let new_total = total
            .checked_sub(treasury_debit)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));
        let protocol_balance: i128 = e
            .storage()
            .instance()
            .get(&DataKey::BalanceBySource(FundSource::ProtocolFee))
            .unwrap_or(0);
        let slashed_balance: i128 = e
            .storage()
            .instance()
            .get(&DataKey::BalanceBySource(FundSource::SlashedFunds))
            .unwrap_or(0);
        let protocol_deduction =
            proportional_deduction(&e, protocol_balance, treasury_debit, total);
        let slashed_deduction = treasury_debit
            .checked_sub(protocol_deduction)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));
        let new_protocol_balance = protocol_balance
            .checked_sub(protocol_deduction)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));
        let new_slashed_balance = slashed_balance
            .checked_sub(slashed_deduction)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));
        e.storage()
            .instance()
            .set(&DataKey::TotalBalance, &new_total);
        e.storage().instance().set(
            &DataKey::BalanceBySource(FundSource::ProtocolFee),
            &new_protocol_balance,
        );
        e.storage().instance().set(
            &DataKey::BalanceBySource(FundSource::SlashedFunds),
            &new_slashed_balance,
        );
        proposal.executed = true;
        e.storage()
            .instance()
            .set(&DataKey::Proposal(proposal_id), &proposal);
        // Emit (recipient, min_amount_out, actual_amount, treasury_debit) so
        // observers can verify both the recipient settlement and the treasury
        // debit (which differ for fee-on-transfer tokens).
        release_withdrawal_lock(&e);
        e.events().publish(
            (Symbol::new(&e, "treasury_withdrawal_executed"), proposal_id),
            (
                proposal.recipient.clone(),
                min_amount_out,
                actual_amount,
                treasury_debit,
            ),
        );
    }

    /// Register a settlement destination as a corridor. Only admin can call.
    ///
    /// `settle` rejects any destination that has not been added here first.
    /// Idempotent: registering an already-registered corridor is a no-op.
    pub fn register_corridor(e: Env, admin: Address, destination: Address) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let stored_admin = Self::get_admin(e.clone());
        if admin != stored_admin {
            panic_with_error!(&e, ContractError::NotAdmin);
        }
        admin.require_auth();
        let already: bool = e
            .storage()
            .instance()
            .get(&DataKey::Corridor(destination.clone()))
            .unwrap_or(false);
        if already {
            return;
        }
        e.storage()
            .instance()
            .set(&DataKey::Corridor(destination.clone()), &true);
        e.events()
            .publish((Symbol::new(&e, "corridor_registered"),), destination);
    }

    /// Remove a destination from the corridor allowlist. Only admin can call.
    pub fn remove_corridor(e: Env, admin: Address, destination: Address) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let stored_admin = Self::get_admin(e.clone());
        if admin != stored_admin {
            panic_with_error!(&e, ContractError::NotAdmin);
        }
        admin.require_auth();
        e.storage()
            .instance()
            .remove(&DataKey::Corridor(destination.clone()));
        e.events()
            .publish((Symbol::new(&e, "corridor_removed"),), destination);
    }

    /// Check whether a destination is a registered corridor.
    pub fn is_corridor_registered(e: Env, destination: Address) -> bool {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::Corridor(destination))
            .unwrap_or(false)
    }

    /// Settle funds directly from the treasury to a pre-registered corridor.
    ///
    /// Unlike `execute_withdrawal` (which allows any recipient behind a
    /// multi-sig propose/approve gate), `settle` allows the admin to move
    /// funds immediately, but only to a destination that has already been
    /// vetted and added via `register_corridor`. This keeps the two paths
    /// distinct: arbitrary recipients still require multi-sig approval,
    /// while pre-approved corridors can be settled without re-running that
    /// process for every payment.
    ///
    /// # Arguments
    /// * `admin`       - Caller; must match the stored treasury admin.
    /// * `destination` - Settlement destination; must be a registered corridor.
    /// * `amount`      - Amount to settle (must be > 0).
    ///
    /// # Panics
    /// * `NotAdmin` if caller is not the treasury admin.
    /// * `AmountMustBePositive` if amount <= 0.
    /// * `CorridorNotRegistered` if destination has not been registered via
    ///   `register_corridor`. Checked at the boundary before any balance or
    ///   transfer logic runs.
    /// * `InsufficientTreasuryBalance` if funds are insufficient or the
    ///   withdrawal would breach the `MinLiquidity` floor.
    ///
    /// # Returns
    /// The actual amount transferred, measured via balance delta (protects
    /// against fee-on-transfer tokens silently under-delivering).
    pub fn settle(e: Env, admin: Address, destination: Address, amount: i128) -> i128 {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let stored_admin = Self::get_admin(e.clone());
        if admin != stored_admin {
            panic_with_error!(&e, ContractError::NotAdmin);
        }
        admin.require_auth();
        credence_errors::require_positive_amount!(&e, amount);

        let is_corridor: bool = e
            .storage()
            .instance()
            .get(&DataKey::Corridor(destination.clone()))
            .unwrap_or(false);
        if !is_corridor {
            panic_with_error!(&e, ContractError::CorridorNotRegistered);
        }

        let total: i128 = e
            .storage()
            .instance()
            .get(&DataKey::TotalBalance)
            .unwrap_or(0);
        if amount > total {
            panic_with_error!(&e, ContractError::InsufficientTreasuryBalance);
        }

        let min_liquidity: i128 = e
            .storage()
            .instance()
            .get(&DataKey::MinLiquidity)
            .unwrap_or(0);
        let remaining = total
            .checked_sub(amount)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));
        if remaining < min_liquidity {
            panic_with_error!(&e, ContractError::InsufficientTreasuryBalance);
        }

        let token_addr = Self::get_token(e.clone());
        let token_client = soroban_sdk::token::TokenClient::new(&e, &token_addr);
        let contract_addr = e.current_contract_address();

        acquire_withdrawal_lock(&e);
        let destination_balance_before = token_client.balance(&destination);
        let contract_balance_before = token_client.balance(&contract_addr);
        token_client.transfer(&contract_addr, &destination, &amount);
        let destination_balance_after = token_client.balance(&destination);
        let contract_balance_after = token_client.balance(&contract_addr);
        let actual_amount = destination_balance_after
            .checked_sub(destination_balance_before)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));

        // Book the *treasury-side* debit (contract balance before minus after),
        // not the destination's received delta. These differ for fee-on-transfer
        // tokens: the treasury always sends `amount`, so that is what must leave
        // TotalBalance, keeping `token.balance(contract) >= TotalBalance` intact.
        let treasury_debit = contract_balance_before
            .checked_sub(contract_balance_after)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));

        let new_total = total
            .checked_sub(treasury_debit)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));
        let protocol_balance: i128 = e
            .storage()
            .instance()
            .get(&DataKey::BalanceBySource(FundSource::ProtocolFee))
            .unwrap_or(0);
        let slashed_balance: i128 = e
            .storage()
            .instance()
            .get(&DataKey::BalanceBySource(FundSource::SlashedFunds))
            .unwrap_or(0);
        let protocol_deduction =
            proportional_deduction(&e, protocol_balance, treasury_debit, total);
        let slashed_deduction = treasury_debit
            .checked_sub(protocol_deduction)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));
        let new_protocol_balance = protocol_balance
            .checked_sub(protocol_deduction)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));
        let new_slashed_balance = slashed_balance
            .checked_sub(slashed_deduction)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));

        e.storage()
            .instance()
            .set(&DataKey::TotalBalance, &new_total);
        e.storage().instance().set(
            &DataKey::BalanceBySource(FundSource::ProtocolFee),
            &new_protocol_balance,
        );
        e.storage().instance().set(
            &DataKey::BalanceBySource(FundSource::SlashedFunds),
            &new_slashed_balance,
        );

        release_withdrawal_lock(&e);
        e.events().publish(
            (Symbol::new(&e, "treasury_corridor_settled"), destination),
            (amount, actual_amount, admin),
        );

        actual_amount
    }

    /// Set the flash loan fee in basis points. Only admin can call.
    ///
    /// The fee is charged on the principal of every successful flash loan and
    /// remains in the treasury as `ProtocolFee` revenue. Values above 10,000
    /// basis points (100%) are rejected with `InvalidFeeBps`.
    pub fn set_flash_loan_fee(e: Env, fee_bps: u32) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let admin = Self::get_admin(e.clone());
        admin.require_auth();
        if fee_bps > BPS_DENOMINATOR as u32 {
            panic_with_error!(&e, ContractError::InvalidFeeBps);
        }
        let old_fee_bps: u32 = e
            .storage()
            .instance()
            .get(&DataKey::FlashLoanFeeBps)
            .unwrap_or(0);
        e.storage()
            .instance()
            .set(&DataKey::FlashLoanFeeBps, &fee_bps);
        e.events().publish(
            (Symbol::new(&e, "flash_loan_fee_updated"),),
            (old_fee_bps, fee_bps),
        );
    }

    /// Get the current flash loan fee in basis points.
    pub fn get_flash_loan_fee(e: Env) -> u32 {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::FlashLoanFeeBps)
            .unwrap_or(0)
    }

    /// Lend the configured token to `receiver` for the duration of a single
    /// callback, then require repayment of principal plus fee.
    ///
    /// The receiver must implement [`crate::receiver::FlashLoanReceiver`] and
    /// must return `FLASH_LOAN_SUCCESS` after repaying `amount + fee` to this
    /// contract. Any other symbol, a short repayment, or a panic in the
    /// callback reverts the entire invocation, including the initial transfer,
    /// so the treasury balance after a successful loan is at least
    /// `balance_before + fee` and never lower on failure.
    ///
    /// # Panics
    /// * `AmountMustBePositive` if `amount` is negative.
    /// * `Paused` while the treasury is paused.
    /// * `ReentrancyDetected` if a callback re-enters a guarded transfer path.
    /// * `InvalidFlashLoanCallback` if the receiver returns any symbol other
    ///   than `FLASH_LOAN_SUCCESS`.
    /// * `FlashLoanRepaymentFailed` if less than `amount + fee` is repaid.
    pub fn flash_loan(e: Env, initiator: Address, receiver: Address, amount: i128, data: Bytes) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        if amount < 0 {
            panic_with_error!(&e, ContractError::AmountMustBePositive);
        }
        acquire_withdrawal_lock(&e);
        initiator.require_auth();

        let token_addr = Self::get_token(e.clone());
        let fee_bps: u32 = e
            .storage()
            .instance()
            .get(&DataKey::FlashLoanFeeBps)
            .unwrap_or(0);
        let fee = amount
            .checked_mul(i128::from(fee_bps))
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow))
            / BPS_DENOMINATOR;
        let repayment = crate::receiver::validation::total_repayment(amount, fee)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow));

        let token_client = soroban_sdk::token::TokenClient::new(&e, &token_addr);
        let contract_addr = e.current_contract_address();
        let balance_before = token_client.balance(&contract_addr);
        token_client.transfer(&contract_addr, &receiver, &amount);

        let response = FlashLoanReceiverClient::new(&e, &receiver).on_flash_loan(
            &initiator,
            &token_addr,
            &amount,
            &fee,
            &data,
        );
        if !crate::receiver::validation::is_success(&e, &response) {
            panic_with_error!(&e, ContractError::InvalidFlashLoanCallback);
        }

        // The treasury-side snapshot is authoritative: it covers fee-on-transfer
        // tokens and any overpayment without trusting the receiver's accounting.
        let balance_after = token_client.balance(&contract_addr);
        let required_balance = balance_before
            .checked_sub(amount)
            .and_then(|remaining| remaining.checked_add(repayment))
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));
        if balance_after < required_balance {
            panic_with_error!(&e, ContractError::FlashLoanRepaymentFailed);
        }

        // Only the retained fee is booked as new protocol revenue. Any
        // overpayment stays as excess token balance, reachable only via
        // `rescue_native`, so the custody invariant is preserved.
        let total: i128 = e
            .storage()
            .instance()
            .get(&DataKey::TotalBalance)
            .unwrap_or(0);
        let protocol_balance: i128 = e
            .storage()
            .instance()
            .get(&DataKey::BalanceBySource(FundSource::ProtocolFee))
            .unwrap_or(0);
        let cumulative_total: CumulativeAmount = e
            .storage()
            .instance()
            .get(&DataKey::CumulativeReceived)
            .unwrap_or_else(zero_cumulative_amount);
        let cumulative_protocol: CumulativeAmount = e
            .storage()
            .instance()
            .get(&DataKey::CumulativeReceivedBySource(
                FundSource::ProtocolFee,
            ))
            .unwrap_or_else(zero_cumulative_amount);
        e.storage().instance().set(
            &DataKey::TotalBalance,
            &total
                .checked_add(fee)
                .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow)),
        );
        e.storage().instance().set(
            &DataKey::BalanceBySource(FundSource::ProtocolFee),
            &protocol_balance
                .checked_add(fee)
                .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow)),
        );
        e.storage().instance().set(
            &DataKey::CumulativeReceived,
            &add_to_cumulative(&e, &cumulative_total, fee),
        );
        e.storage().instance().set(
            &DataKey::CumulativeReceivedBySource(FundSource::ProtocolFee),
            &add_to_cumulative(&e, &cumulative_protocol, fee),
        );

        release_withdrawal_lock(&e);
        e.events().publish(
            (Symbol::new(&e, "flash_loan"), initiator),
            (receiver, amount, fee),
        );
    }

    /// Returns the configured token address.
    pub fn get_token(e: Env) -> Address {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::Token)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NotInitialized))
    }

    /// Update the token address. Only admin can call.
    ///
    /// Rejected with `TokenChangeWithBalance` while the treasury still holds a
    /// non-zero `TotalBalance`: rotating the accounting token with funds
    /// outstanding would orphan the recorded balances against the new token's
    /// contract balance. Drain the treasury to zero first.
    pub fn set_token(e: Env, admin: Address, token: Address) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let stored_admin = Self::get_admin(e.clone());
        if admin != stored_admin {
            panic_with_error!(&e, ContractError::NotAdmin);
        }
        admin.require_auth();
        let total: i128 = e
            .storage()
            .instance()
            .get(&DataKey::TotalBalance)
            .unwrap_or(0);
        if total != 0 {
            panic_with_error!(&e, ContractError::TokenChangeWithBalance);
        }
        e.storage().instance().set(&DataKey::Token, &token);
        e.events()
            .publish((Symbol::new(&e, "token_updated"),), token);
    }

    /// Set the minimum liquidity floor. Only admin can call.
    /// Rejects negative values with `ContractError::NegativeAmount`.
    pub fn set_min_liquidity(e: Env, admin: Address, min_liquidity: i128) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let stored_admin = Self::get_admin(e.clone());
        if admin != stored_admin {
            panic_with_error!(&e, ContractError::NotAdmin);
        }
        admin.require_auth();
        if min_liquidity < 0 {
            panic_with_error!(&e, ContractError::NegativeAmount);
        }

        e.storage()
            .instance()
            .set(&DataKey::MinLiquidity, &min_liquidity);
        e.events()
            .publish((Symbol::new(&e, "min_liquidity_updated"),), min_liquidity);
    }

    /// Set the proposal TTL (time-to-live) in ledger seconds. Only admin can call.
    /// Proposals expire `ttl` seconds after they are proposed, after which
    /// approvals and execution are rejected.
    /// Pass `0` for no expiry (legacy behaviour).
    /// Rejects `ttl` above `MAX_PROPOSAL_TTL` (90 days) with
    /// `ContractError::ParameterOutOfBounds`.
    pub fn set_proposal_ttl(e: Env, admin: Address, ttl: u64) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let stored_admin = Self::get_admin(e.clone());
        if admin != stored_admin {
            panic_with_error!(&e, ContractError::NotAdmin);
        }
        admin.require_auth();
        if ttl > MAX_PROPOSAL_TTL {
            panic_with_error!(&e, ContractError::ParameterOutOfBounds);
        }
        e.storage().instance().set(&DataKey::ProposalTtl, &ttl);
        e.events()
            .publish((Symbol::new(&e, "proposal_ttl_updated"),), ttl);
    }

    /// Get the current proposal TTL in ledger seconds.
    pub fn get_proposal_ttl(e: Env) -> u64 {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::ProposalTtl)
            .unwrap_or(DEFAULT_PROPOSAL_TTL)
    }

    /// Get current minimum liquidity floor.
    pub fn get_min_liquidity(e: Env) -> i128 {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::MinLiquidity)
            .unwrap_or(0)
    }

    /// Get total treasury balance.
    pub fn get_balance(e: Env) -> i128 {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::TotalBalance)
            .unwrap_or(0)
    }

    /// Get the currently available balance attributed to a fund source.
    pub fn get_balance_by_source(e: Env, source: FundSource) -> i128 {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::BalanceBySource(source))
            .unwrap_or(0)
    }

    /// Get the lifetime cumulative amount received across all sources.
    pub fn get_cumulative_received(e: Env) -> CumulativeAmount {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::CumulativeReceived)
            .unwrap_or_else(zero_cumulative_amount)
    }

    /// Get the lifetime cumulative amount received for a specific source.
    pub fn get_cumulative_by_source(e: Env, source: FundSource) -> CumulativeAmount {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::CumulativeReceivedBySource(source))
            .unwrap_or_else(zero_cumulative_amount)
    }

    /// Get the lifetime cumulative received amount across all sources as a single [].
    ///
    /// Equivalent to  but flattens the rollover/remainder
    /// accounting into one comparable value using []:
    ///
    ///
    ///
    /// Use this instead of [] when you need a single value
    /// for comparisons, dashboards, or indexers — it is the canonical on-chain source
    /// of truth for the rollover reconstruction formula.
    pub fn get_cumulative_received_u256(e: Env) -> SdkU256 {
        bump_instance_ttl(&e);
        let amount: CumulativeAmount = e
            .storage()
            .instance()
            .get(&DataKey::CumulativeReceived)
            .unwrap_or_else(zero_cumulative_amount);
        cumulative_to_u256(&e, &amount)
    }

    /// Get the lifetime cumulative received amount for a specific [] as a [].
    ///
    /// Per-source variant of [].  The two sources
    /// ( + ) always reconcile with the total returned by
    /// [].
    pub fn get_cumulative_by_source_u256(e: Env, source: FundSource) -> SdkU256 {
        bump_instance_ttl(&e);
        let amount: CumulativeAmount = e
            .storage()
            .instance()
            .get(&DataKey::CumulativeReceivedBySource(source))
            .unwrap_or_else(zero_cumulative_amount);
        cumulative_to_u256(&e, &amount)
    }

    /// Get admin address.
    pub fn get_admin(e: Env) -> Address {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NotInitialized))
    }

    /// Check if an address is an authorized depositor.
    pub fn is_depositor(e: Env, address: Address) -> bool {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::Depositor(address))
            .unwrap_or(false)
    }

    /// Check if an address is a signer.
    pub fn is_signer(e: Env, address: Address) -> bool {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::Signer(address))
            .unwrap_or(false)
    }

    /// Get current approval threshold.
    pub fn get_threshold(e: Env) -> u32 {
        bump_instance_ttl(&e);
        e.storage().instance().get(&DataKey::Threshold).unwrap_or(0)
    }

    /// Get a withdrawal proposal by id.
    pub fn get_proposal(e: Env, proposal_id: u64) -> WithdrawalProposal {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::Proposal(proposal_id))
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::ProposalNotFound))
    }

    /// Get approval count for a proposal.
    pub fn get_approval_count(e: Env, proposal_id: u64) -> u32 {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::ApprovalCount(proposal_id))
            .unwrap_or(0)
    }

    /// Check if a signer has approved a proposal.
    pub fn has_approved(e: Env, proposal_id: u64, signer: Address) -> bool {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::Approval(proposal_id, signer))
            .unwrap_or(false)
    }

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

    /// Execute a pause proposal.
    pub fn execute_pause_proposal(e: Env, proposal_id: u64) {
        bump_instance_ttl(&e);
        pausable::execute_pause_proposal(&e, proposal_id)
    }

    /// Rescue excess native tokens from the contract.
    ///
    /// Only callable by admin. Transfers only the *excess* balance — the difference
    /// between the contract's actual token balance and the internally accounted
    /// `TotalBalance` — so user/protocol funds cannot be drained.
    ///
    /// # Excess-only bound
    /// ```text
    /// excess = token_client.balance(contract) - TotalBalance
    /// ```
    /// `amount` must satisfy `0 < amount <= excess`. Any attempt to rescue more than
    /// the excess reverts with `InsufficientTreasuryBalance`.
    pub fn rescue_native(e: Env, admin: Address, to: Address, amount: i128) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        admin.require_auth();

        let stored_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NotInitialized));
        if stored_admin != admin {
            panic_with_error!(&e, ContractError::NotAdmin);
        }

        credence_errors::require_positive_amount!(&e, amount);

        let token_addr = Self::get_token(e.clone());
        let token_client = soroban_sdk::token::TokenClient::new(&e, &token_addr);
        let contract_addr = e.current_contract_address();

        acquire_withdrawal_lock(&e);
        let actual_balance = token_client.balance(&contract_addr);
        let total_accounted: i128 = e
            .storage()
            .instance()
            .get(&DataKey::TotalBalance)
            .unwrap_or(0);

        // Excess = tokens held by the contract beyond what is accounted for.
        let excess = actual_balance
            .checked_sub(total_accounted)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));

        if amount > excess {
            panic_with_error!(&e, ContractError::InsufficientTreasuryBalance);
        }

        token_client.transfer(&contract_addr, &to, &amount);
        release_withdrawal_lock(&e);

        e.events()
            .publish((Symbol::new(&e, "native_rescued"),), (to, amount, admin));
    }

    /// Initiate a two-step admin transfer by proposing a new admin.
    ///
    /// The current admin calls this to record `new_admin` as the pending admin.
    /// Admin power is NOT transferred until `accept_admin` is called by `new_admin`.
    ///
    /// # Errors
    /// * `NotAdmin` if caller is not the current admin.
    /// * `AdminUnchanged` if `new_admin` equals the current admin.
    /// * `InvalidAdminAddress` if `new_admin` is the contract's own address.
    pub fn propose_admin(e: Env, new_admin: Address) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let current_admin = Self::get_admin(e.clone());
        current_admin.require_auth();

        if new_admin == current_admin {
            panic_with_error!(&e, ContractError::AdminUnchanged);
        }
        if new_admin == e.current_contract_address() {
            panic_with_error!(&e, ContractError::InvalidAdminAddress);
        }

        e.storage().instance().set(&DataKey::PendingAdmin, &new_admin);

        e.events().publish(
            (Symbol::new(&e, "admin_proposed"),),
            (current_admin, new_admin),
        );
    }

    /// Accept a pending admin proposal. Must be called by the pending admin.
    ///
    /// Finalises the transfer: sets the caller as the new admin and clears the pending proposal.
    ///
    /// # Errors
    /// * `NoPendingAdmin` if there is no pending admin proposal.
    /// * `NotAdmin` if caller is not the pending admin.
    pub fn accept_admin(e: Env, new_admin: Address) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        new_admin.require_auth();

        let pending: Address = e
            .storage()
            .instance()
            .get(&DataKey::PendingAdmin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NoPendingAdmin));

        if new_admin != pending {
            panic_with_error!(&e, ContractError::NotAdmin);
        }

        let old_admin = Self::get_admin(e.clone());

        e.storage().instance().set(&DataKey::Admin, &new_admin);
        e.storage().instance().remove(&DataKey::PendingAdmin);

        e.events().publish(
            (Symbol::new(&e, "admin_transferred"),),
            (old_admin, new_admin),
        );
    }

    /// Cancel a pending admin proposal. Only the current admin can cancel.
    ///
    /// # Errors
    /// * `NoPendingAdmin` if there is no pending admin proposal.
    /// * `NotAdmin` if caller is not the current admin.
    pub fn cancel_admin_proposal(e: Env) {
        bump_instance_ttl(&e);
        pausable::require_not_paused(&e);
        let current_admin = Self::get_admin(e.clone());
        current_admin.require_auth();

        let pending: Address = e
            .storage()
            .instance()
            .get(&DataKey::PendingAdmin)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::NoPendingAdmin));

        e.storage().instance().remove(&DataKey::PendingAdmin);

        e.events().publish(
            (Symbol::new(&e, "admin_proposal_cancelled"),),
            (current_admin, pending),
        );
    }

    /// Return the pending admin address, if any.
    pub fn get_pending_admin(e: Env) -> Option<Address> {
        bump_instance_ttl(&e);
        e.storage().instance().get(&DataKey::PendingAdmin)
    }

    /// Route `transfer_admin` through the two-step propose/accept pattern.
    ///
    /// Calling this is equivalent to calling `propose_admin`. The admin power
    /// is NOT transferred until the new admin calls `accept_admin`.
    pub fn transfer_admin(e: Env, new_admin: Address) {
        Self::propose_admin(e, new_admin);
    }
}

impl interfaces::governable::Governable for CredenceTreasury {
    fn get_admin(e: Env) -> Address {
        Self::get_admin(e)
    }

    fn set_admin(e: Env, new_admin: Address) {
        Self::transfer_admin(e, new_admin);
    }
}
