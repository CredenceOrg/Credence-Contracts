//! # Credence Multi-Signature Contract
//!
//! Generic multi-signature contract for governance and administrative actions.
//! Supports configurable signer threshold, proposal submissions, signature counting,
//! and execution at threshold. Can be used for any administrative action requiring
//! multi-party approval.
//!
//! `ActionType::ContractCall` proposals bind a concrete target, function symbol,
//! and argument vector into the proposal and its operation hash. Executing one
//! applies the executed effects first and then invokes the target contract, so a
//! failed target call reverts the whole invocation and leaves the proposal
//! pending. Other action types remain mark-only governance records.

use credence_errors::ContractError;
use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, xdr::ToXdr, Address, Bytes, BytesN,
    Env, String, Symbol, Val, Vec,
};

/// Type of action that can be proposed and executed.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ActionType {
    /// Generic contract call to another contract.
    ContractCall = 0,
    /// Transfer tokens/assets.
    Transfer = 1,
    /// Configuration change.
    ConfigChange = 2,
    /// Add/remove signer.
    SignerManagement = 3,
    /// Custom action type.
    Custom = 99,
}

/// Typed signer and threshold changes carried by governance proposals.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GovernanceAction {
    AddSigner(Address),
    RemoveSigner(Address),
    SetThreshold(u32),
}

/// Status of a proposal.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProposalStatus {
    /// Proposal is pending approval.
    Pending = 0,
    /// Proposal has been approved and executed.
    Executed = 1,
    /// Proposal has been rejected.
    Rejected = 2,
    /// Proposal has expired.
    Expired = 3,
}

/// Concrete host-invokable call stored for a `ContractCall` proposal.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProposalCall {
    /// Target contract function symbol.
    pub func: Symbol,
    /// Arguments encoded as Soroban host values.
    pub args: Vec<Val>,
}

/// A multi-signature proposal.
/// Created by a signer; executable when signature count >= threshold.
#[contracttype]
#[derive(Clone, Debug)]
pub struct Proposal {
    /// Unique proposal identifier.
    pub id: u64,
    /// Type of action.
    pub action_type: ActionType,
    /// Target contract address (if applicable).
    pub target: Option<Address>,
    /// Function name to call (if ContractCall).
    pub function_name: Option<String>,
    /// Encoded function arguments (if ContractCall).
    pub arguments: Option<Bytes>,
    /// Description of the proposal.
    pub description: String,
    /// Ledger timestamp when proposed.
    pub proposed_at: u64,
    /// Proposer (signer who created the proposal).
    pub proposer: Address,
    /// Current status.
    pub status: ProposalStatus,
    /// Expiration timestamp (0 = no expiration).
    pub expires_at: u64,
    /// Custom metadata (flexible storage).
    pub metadata: Option<String>,
    /// Contract-derived hash of the operation payload and caller-provided salt.
    pub op_hash: BytesN<32>,
}

#[contracttype]
pub enum DataKey {
    // ── Instance-only: configuration, counters, signer registry ─────────────
    /// Contract admin (can initialize, add/remove signers initially).
    Admin,
    /// Signers for multi-sig (can propose and sign proposals).
    Signer(Address),
    /// Number of active signers.
    SignerCount,
    /// Required number of signatures to execute a proposal.
    Threshold,
    /// Next proposal id counter.
    ProposalCounter,
    /// List of all signer addresses (for enumeration).
    SignerList,
    Paused,
    PauseSigner(Address),
    PauseSignerCount,
    PauseThreshold,
    PauseProposalCounter,
    PauseProposal(u64),
    PauseApproval(u64, Address),
    PauseApprovalCount(u64),
    /// Admin-configured cap on the number of registered pause signers.
    /// Value: `u32`. Defaults to `pausable::DEFAULT_MAX_PAUSE_SIGNERS` when unset.
    MaxPauseSigners,

    // ── Persistent: per-proposal data ────────────────────────────────────────
    /// Proposal by id.
    Proposal(u64),
    /// Signature: (proposal_id, signer) -> true.
    Signature(u64, Address),
    /// Signature count per proposal.
    SignatureCount(u64),
    /// Tracks executed operations by their deterministic hash to prevent replay across proposals.
    ExecutedOp(BytesN<32>),
    /// Typed governance payload for a proposal.
    ProposalGovernance(u64),
    /// One-way switch disabling admin signer and threshold changes.
    AdminGovernanceLocked,
    /// Invokable call payload for a `ContractCall` proposal (appended key).
    ProposalCall(u64),
    /// Ordered list of all addresses that signed proposal `id` (for complete pruning).
    ProposalSigners(u64),
}

/// Hard cap on max_iter for proposal pruning to prevent out-of-gas.
pub const MAX_ITER_HARD_CAP: u32 = 200;

/// Maximum byte length allowed for proposal descriptions and metadata.
pub const MAX_DESCRIPTION_LEN: u32 = 256;

/// Default page size for proposal pruning if the caller passes 0.
pub const DEFAULT_MAX_ITER: u32 = 50;

/// Soroban maximum entry TTL (~1 year at the usual 5-second cadence).
const PERSISTENT_TTL_EXTEND_TO: u32 = 6_312_000;
const PERSISTENT_TTL_THRESHOLD: u32 = PERSISTENT_TTL_EXTEND_TO / 2;

const STORAGE_TTL_EXTEND_TO: u32 = 31_536_000;

fn bump_instance_ttl(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(STORAGE_TTL_EXTEND_TO / 2, STORAGE_TTL_EXTEND_TO);
}

// ── Persistent storage helpers ──────────────────────────────────────────────

/// Write a value to persistent storage and extend its TTL.
fn persistent_set<V>(e: &Env, key: &DataKey, value: &V)
where
    V: soroban_sdk::IntoVal<Env, soroban_sdk::Val>,
{
    e.storage().persistent().set(key, value);
    e.storage()
        .persistent()
        .extend_ttl(key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_EXTEND_TO);
}

/// Read a value from persistent storage, extending TTL if present, then fall
/// back to instance storage for keys written before the migration.
fn persistent_get_or_instance<V>(e: &Env, key: &DataKey) -> Option<V>
where
    V: soroban_sdk::TryFromVal<Env, soroban_sdk::Val>,
{
    if let Some(v) = e.storage().persistent().get::<_, V>(key) {
        e.storage()
            .persistent()
            .extend_ttl(key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_EXTEND_TO);
        Some(v)
    } else {
        // Legacy fallback: proposal was written to instance storage before the
        // migration.  Read it from there but do NOT copy it to persistent here
        // — the first write (status update or count increment) will migrate it.
        e.storage().instance().get::<_, V>(key)
    }
}

/// Remove a key from persistent storage (and also from instance storage for
/// legacy-migrated keys).
fn persistent_remove(e: &Env, key: &DataKey) {
    if e.storage().persistent().has(key) {
        e.storage().persistent().remove(key);
    }
    // Belt-and-suspenders: also clear the legacy instance slot if it exists.
    if e.storage().instance().has(key) {
        e.storage().instance().remove(key);
    }
}

fn current_admin(e: &Env) -> Address {
    e.storage()
        .instance()
        .get(&DataKey::Admin)
        .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized))
}

// ── Proposal-signer list helpers ────────────────────────────────────────────

/// Append `signer` to the per-proposal signer list stored under
/// `ProposalSigners(proposal_id)`.  Creates the list if it does not yet exist.
fn append_proposal_signer(e: &Env, proposal_id: u64, signer: &Address) {
    let key = DataKey::ProposalSigners(proposal_id);
    let mut list: Vec<Address> = e
        .storage()
        .persistent()
        .get(&key)
        .unwrap_or_else(|| Vec::new(e));
    list.push_back(signer.clone());
    e.storage().persistent().set(&key, &list);
    e.storage()
        .persistent()
        .extend_ttl(&key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_EXTEND_TO);
}

#[contract]
pub struct CredenceMultiSig;

#[contractimpl]
impl CredenceMultiSig {
    /// Initialize the multi-sig contract.
    ///
    /// @param e Contract environment
    /// @param admin Address that can manage initial configuration
    /// @param signers Initial list of authorized signers
    /// @param threshold Required number of signatures for execution
    pub fn initialize(e: Env, admin: Address, signers: Vec<Address>, threshold: u32) {
        bump_instance_ttl(&e);
        credence_errors::require_contract_uninitialized(
            &e,
            e.storage().instance().has(&DataKey::Admin),
        );
        admin.require_auth();

        if signers.is_empty() {
            panic_with_error!(&e, ContractError::ThresholdExceedsSigners);
        }

        let signer_count = signers.len();
        if threshold == 0 || threshold > signer_count {
            panic_with_error!(&e, ContractError::ThresholdExceedsSigners);
        }

        e.storage().instance().set(&DataKey::Admin, &admin);
        e.storage().instance().set(&DataKey::Paused, &false);
        e.storage()
            .instance()
            .set(&DataKey::PauseSignerCount, &0_u32);
        e.storage().instance().set(&DataKey::PauseThreshold, &0_u32);
        e.storage()
            .instance()
            .set(&DataKey::PauseProposalCounter, &0_u64);
        e.storage()
            .instance()
            .set(&DataKey::SignerCount, &signer_count);
        e.storage().instance().set(&DataKey::Threshold, &threshold);
        e.storage()
            .instance()
            .set(&DataKey::ProposalCounter, &0_u64);
        e.storage().instance().set(&DataKey::SignerList, &signers);

        for signer in signers.iter() {
            let key = DataKey::Signer(signer.clone());
            if e.storage().instance().has(&key) {
                panic_with_error!(&e, ContractError::AlreadyActive);
            }
            e.storage().instance().set(&key, &true);
        }

        e.events().publish(
            (Symbol::new(&e, "multisig_initialized"),),
            (admin, signer_count, threshold),
        );
    }

    /// Add a new signer. Only admin can add signers.
    pub fn add_signer(e: Env, admin: Address, signer: Address) {
        bump_instance_ttl(&e);
        crate::pausable::require_not_paused(&e);
        Self::require_admin(&e, &admin);
        Self::require_admin_governance_unlocked(&e);

        Self::apply_add_signer(&e, signer);
    }

    fn apply_add_signer(e: &Env, signer: Address) {
        let already = e
            .storage()
            .instance()
            .get(&DataKey::Signer(signer.clone()))
            .unwrap_or(false);

        if already {
            panic_with_error!(&e, ContractError::AlreadyActive);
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

        let mut signer_list: Vec<Address> = e
            .storage()
            .instance()
            .get(&DataKey::SignerList)
            .unwrap_or(Vec::new(&e));
        signer_list.push_back(signer.clone());
        e.storage()
            .instance()
            .set(&DataKey::SignerList, &signer_list);

        e.events()
            .publish((Symbol::new(e, "signer_added"),), signer);
    }

    /// Remove a signer. Only admin can remove signers.
    pub fn remove_signer(e: Env, admin: Address, signer: Address) {
        bump_instance_ttl(&e);
        crate::pausable::require_not_paused(&e);
        Self::require_admin(&e, &admin);
        Self::require_admin_governance_unlocked(&e);
        Self::apply_remove_signer(&e, signer);
    }

    fn apply_remove_signer(e: &Env, signer: Address) {
        let exists = e
            .storage()
            .instance()
            .get(&DataKey::Signer(signer.clone()))
            .unwrap_or(false);

        if !exists {
            panic_with_error!(&e, ContractError::NotSigner);
        }

        let count: u32 = e
            .storage()
            .instance()
            .get(&DataKey::SignerCount)
            .unwrap_or(1);

        if count <= 1 {
            panic_with_error!(&e, ContractError::InvalidPauseAction);
        }

        e.storage()
            .instance()
            .remove(&DataKey::Signer(signer.clone()));

        let new_count = count - 1;
        e.storage()
            .instance()
            .set(&DataKey::SignerCount, &new_count);

        let signer_list: Vec<Address> = e
            .storage()
            .instance()
            .get(&DataKey::SignerList)
            .unwrap_or(Vec::new(&e));

        let mut new_list = Vec::new(&e);
        for s in signer_list.iter() {
            if s != signer {
                new_list.push_back(s);
            }
        }
        e.storage().instance().set(&DataKey::SignerList, &new_list);

        let threshold: u32 = e.storage().instance().get(&DataKey::Threshold).unwrap_or(0);
        if threshold > new_count {
            e.storage().instance().set(&DataKey::Threshold, &new_count);
            e.events()
                .publish((Symbol::new(&e, "threshold_auto_adjusted"),), new_count);
        }

        // Signatures from removed signers remain in persistent storage.  They
        // are still counted by `count_active_signatures` only while that
        // address is a current signer, so removing the signer is enough to
        // stop them from contributing to threshold.  `prune_expired_proposals`
        // will delete them via the `ProposalSigners` list when the proposal is
        // eventually pruned.
        e.events()
            .publish((Symbol::new(e, "signer_removed"),), signer);
    }

    /// Set the signature threshold. Only admin can set threshold.
    pub fn set_threshold(e: Env, admin: Address, threshold: u32) {
        bump_instance_ttl(&e);
        crate::pausable::require_not_paused(&e);
        Self::require_admin(&e, &admin);
        Self::require_admin_governance_unlocked(&e);
        Self::apply_set_threshold(&e, threshold);
    }

    fn apply_set_threshold(e: &Env, threshold: u32) {
        let count: u32 = e
            .storage()
            .instance()
            .get(&DataKey::SignerCount)
            .unwrap_or(0);

        if threshold == 0 || threshold > count {
            panic_with_error!(&e, ContractError::ThresholdExceedsSigners);
        }

        e.storage().instance().set(&DataKey::Threshold, &threshold);

        e.events()
            .publish((Symbol::new(e, "threshold_updated"),), threshold);
    }

    /// Submit a new proposal. Only signers can submit proposals.
    ///
    /// `ContractCall` proposals require a target (which must not be this
    /// multisig itself) and an invokable `call`. Supplying a `call` for any
    /// other action type is rejected.
    pub fn submit_proposal(
        e: Env,
        proposer: Address,
        action_type: ActionType,
        target: Option<Address>,
        function_name: Option<String>,
        arguments: Option<Bytes>,
        call: Option<ProposalCall>,
        description: String,
        expires_at: u64,
        metadata: Option<String>,
        salt: BytesN<32>,
    ) -> u64 {
        bump_instance_ttl(&e);
        crate::pausable::require_not_paused(&e);
        proposer.require_auth();

        Self::require_signer(&e, &proposer);

        if description.len() == 0 {
            panic_with_error!(&e, ContractError::ParameterOutOfBounds);
        }
        if description.len() > MAX_DESCRIPTION_LEN {
            panic_with_error!(&e, ContractError::BytesTooLarge);
        }
        if let Some(ref m) = metadata {
            if m.len() > MAX_DESCRIPTION_LEN {
                panic_with_error!(&e, ContractError::BytesTooLarge);
            }
        }
        let now = e.ledger().timestamp();
        if expires_at != 0 && expires_at <= now {
            panic_with_error!(&e, ContractError::ExpiryInPast);
        }

        Self::validate_call(&e, &action_type, &target, &call);

        let op_hash = Self::compute_op_hash(
            e.clone(),
            action_type.clone(),
            target.clone(),
            function_name.clone(),
            arguments.clone(),
            call.clone(),
            salt,
        );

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

        let proposal = Proposal {
            id,
            action_type: action_type.clone(),
            target: target.clone(),
            function_name: function_name.clone(),
            arguments: arguments.clone(),
            description: description.clone(),
            proposed_at: now,
            proposer: proposer.clone(),
            status: ProposalStatus::Pending,
            expires_at,
            metadata: metadata.clone(),
            op_hash: op_hash.clone(),
        };

        // Store proposal and initial signature count in persistent storage.
        let proposal_key = DataKey::Proposal(id);
        persistent_set(&e, &proposal_key, &proposal);

        let count_key = DataKey::SignatureCount(id);
        persistent_set(&e, &count_key, &0_u32);
        if let Some(call) = call {
            e.storage()
                .instance()
                .set(&DataKey::ProposalCall(id), &call);
        }

        e.events().publish(
            (Symbol::new(&e, "proposal_submitted"), id),
            (proposer, action_type, description, op_hash),
        );

        id
    }

    /// Compute the replay-protection hash for an operation payload and salt.
    ///
    /// The preimage is the concatenation of the XDR encodings of the signature
    /// domain, this contract's address, action type, target, function name,
    /// arguments, the invokable call (its function symbol and argument vector),
    /// and salt, in that order. Including the call binds signer approvals to the
    /// exact target function and arguments that `execute_proposal` will invoke.
    pub fn compute_op_hash(
        e: Env,
        action_type: ActionType,
        target: Option<Address>,
        function_name: Option<String>,
        arguments: Option<Bytes>,
        call: Option<ProposalCall>,
        salt: BytesN<32>,
    ) -> BytesN<32> {
        let mut preimage = Bytes::new(&e);
        preimage.append(&String::from_str(&e, crate::SIGNATURE_DOMAIN).to_xdr(&e));
        preimage.append(&e.current_contract_address().to_xdr(&e));
        preimage.append(&action_type.to_xdr(&e));
        preimage.append(&target.to_xdr(&e));
        preimage.append(&function_name.to_xdr(&e));
        preimage.append(&arguments.to_xdr(&e));
        preimage.append(&call.to_xdr(&e));
        preimage.append(&salt.to_xdr(&e));

        e.crypto().sha256(&preimage).into()
    }

    /// Submit a typed signer or threshold governance proposal.
    pub fn submit_governance_proposal(
        e: Env,
        proposer: Address,
        action: GovernanceAction,
        description: String,
        expires_at: u64,
        salt: BytesN<32>,
    ) -> u64 {
        let action_type = match action {
            GovernanceAction::AddSigner(_) | GovernanceAction::RemoveSigner(_) => {
                ActionType::SignerManagement
            }
            GovernanceAction::SetThreshold(_) => ActionType::ConfigChange,
        };
        let args = action.to_xdr(&e);
        let id = Self::submit_proposal(
            e.clone(),
            proposer,
            action_type,
            None,
            None,
            Some(args.clone()),
            description,
            expires_at,
            None,
            salt.clone(),
        );
        let mut proposal: Proposal = persistent_get_or_instance(&e, &DataKey::Proposal(id)).unwrap();
        let mut preimage = Bytes::new(&e);
        preimage.append(&proposal.op_hash.to_xdr(&e));
        preimage.append(&action.to_xdr(&e));
        proposal.op_hash = e.crypto().sha256(&preimage).into();
        persistent_set(&e, &DataKey::Proposal(id), &proposal);
        e.storage()
            .instance()
            .set(&DataKey::ProposalGovernance(id), &action);
        id
    }

    /// Sign a proposal. Only signers can sign.
    pub fn sign_proposal(e: Env, signer: Address, proposal_id: u64) {
        bump_instance_ttl(&e);
        crate::pausable::require_not_paused(&e);
        signer.require_auth();

        Self::require_signer(&e, &signer);

        let proposal: Proposal =
            persistent_get_or_instance(&e, &DataKey::Proposal(proposal_id))
                .unwrap_or_else(|| panic_with_error!(&e, ContractError::ProposalNotFound));

        if proposal.status != ProposalStatus::Pending {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }

        crate::require_within_ttl_panic(
            &e,
            proposal.expires_at,
            ContractError::ProposalAlreadyExecuted,
        );

        let sig_key = DataKey::Signature(proposal_id, signer.clone());
        let already_signed: bool = e
            .storage()
            .persistent()
            .get(&sig_key)
            .unwrap_or_else(|| {
                // Legacy fallback for pre-migration signatures.
                e.storage()
                    .instance()
                    .get(&sig_key)
                    .unwrap_or(false)
            });

        if already_signed {
            panic_with_error!(&e, ContractError::AlreadyActive);
        }

        // Write signature to persistent storage and track in signer list.
        persistent_set(&e, &sig_key, &true);
        append_proposal_signer(&e, proposal_id, &signer);

        // Migrate proposal to persistent if it was in instance storage.
        let proposal_key = DataKey::Proposal(proposal_id);
        if !e.storage().persistent().has(&proposal_key) {
            persistent_set(&e, &proposal_key, &proposal);
            e.storage().instance().remove(&proposal_key);
        }

        let count_key = DataKey::SignatureCount(proposal_id);
        let count: u32 = persistent_get_or_instance(&e, &count_key).unwrap_or(0);
        let new_count = count
            .checked_add(1)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Overflow));
        persistent_set(&e, &count_key, &new_count);
        // Remove legacy instance count key if it existed.
        if e.storage().instance().has(&count_key) {
            e.storage().instance().remove(&count_key);
        }

        e.events().publish(
            (Symbol::new(&e, "proposal_signed"), proposal_id),
            (signer, new_count),
        );
    }

    /// Revoke a signature from a pending, unexpired proposal.
    ///
    /// The signer must currently be registered and must have signed the
    /// proposal. The signature count is decremented and a `signature_revoked`
    /// event is emitted.
    pub fn revoke_signature(e: Env, signer: Address, proposal_id: u64) {
        bump_instance_ttl(&e);
        crate::pausable::require_not_paused(&e);
        signer.require_auth();
        Self::require_signer(&e, &signer);

        let proposal: Proposal = e
            .storage()
            .instance()
            .get(&DataKey::Proposal(proposal_id))
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::ProposalNotFound));

        if proposal.status == ProposalStatus::Expired {
            panic_with_error!(&e, ContractError::ProposalExpired);
        }
        if proposal.status != ProposalStatus::Pending {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }
        if crate::is_expired(&e, proposal.expires_at) {
            panic_with_error!(&e, ContractError::ProposalExpired);
        }

        let signature_key = DataKey::Signature(proposal_id, signer.clone());
        let has_signed = e
            .storage()
            .instance()
            .get(&signature_key)
            .unwrap_or(false);
        if !has_signed {
            panic_with_error!(&e, ContractError::SignatureNotFound);
        }

        let count: u32 = e
            .storage()
            .instance()
            .get(&DataKey::SignatureCount(proposal_id))
            .unwrap_or(0);
        let new_count = count
            .checked_sub(1)
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::Underflow));

        e.storage().instance().remove(&signature_key);
        e.storage()
            .instance()
            .set(&DataKey::SignatureCount(proposal_id), &new_count);

        e.events().publish(
            (Symbol::new(&e, "signature_revoked"), proposal_id),
            (signer, new_count),
        );
    }

    /// Execute a proposal. Anyone can execute once threshold is met.
    pub fn execute_proposal(e: Env, proposal_id: u64) {
        bump_instance_ttl(&e);
        crate::pausable::require_not_paused(&e);

        let proposal_key = DataKey::Proposal(proposal_id);
        let mut proposal: Proposal =
            persistent_get_or_instance(&e, &proposal_key)
                .unwrap_or_else(|| panic_with_error!(&e, ContractError::ProposalNotFound));

        if proposal.status != ProposalStatus::Pending {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }

        if crate::is_expired(&e, proposal.expires_at) {
            Self::expire_proposal_inner(&e, proposal_id, &proposal_key, proposal.clone());
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }

        let threshold: u32 = e.storage().instance().get(&DataKey::Threshold).unwrap_or(0);
        let count_key = DataKey::SignatureCount(proposal_id);
        let signatures: u32 = persistent_get_or_instance(&e, &count_key).unwrap_or(0);
        let effective_signatures = Self::count_active_signatures(&e, proposal_id);

        if effective_signatures != signatures {
            persistent_set(&e, &count_key, &effective_signatures);
            // Remove legacy instance slot if present.
            if e.storage().instance().has(&count_key) {
                e.storage().instance().remove(&count_key);
            }
            e.events().publish(
                (Symbol::new(&e, "proposal_signatures_revalidated"),),
                (proposal_id, signatures, effective_signatures),
            );
        }

        if effective_signatures < threshold {
            panic_with_error!(&e, ContractError::InsufficientApprovals);
        }

        // Execute-once invariant using deterministic op hash.
        let op_hash = proposal.op_hash.clone();
        let executed_key = DataKey::ExecutedOp(op_hash.clone());
        let already_executed: bool = e
            .storage()
            .persistent()
            .get(&executed_key)
            .unwrap_or_else(|| {
                // Legacy fallback.
                e.storage()
                    .instance()
                    .get(&executed_key)
                    .unwrap_or(false)
            });

        if already_executed {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }

        if let Some(action) = e
            .storage()
            .instance()
            .get::<_, GovernanceAction>(&DataKey::ProposalGovernance(proposal_id))
        {
            match action {
                GovernanceAction::AddSigner(signer) => Self::apply_add_signer(&e, signer),
                GovernanceAction::RemoveSigner(signer) => Self::apply_remove_signer(&e, signer),
                GovernanceAction::SetThreshold(value) => Self::apply_set_threshold(&e, value),
            }
        }

        // Mark executed in persistent storage.
        persistent_set(&e, &executed_key, &true);
        // Clear legacy instance slot.
        if e.storage().instance().has(&executed_key) {
            e.storage().instance().remove(&executed_key);
        }

        proposal.status = ProposalStatus::Executed;
        persistent_set(&e, &proposal_key, &proposal);
        // Clear legacy instance slot.
        if e.storage().instance().has(&proposal_key) {
            e.storage().instance().remove(&proposal_key);
        }

        let is_contract_call = proposal.action_type == ActionType::ContractCall;
        e.events().publish(
            (Symbol::new(&e, "proposal_executed"), proposal_id, op_hash),
            (proposal.action_type.clone(), signatures),
        );

        if is_contract_call {
            let target = proposal
                .target
                .clone()
                .unwrap_or_else(|| panic_with_error!(&e, ContractError::InvalidPauseAction));
            let call: ProposalCall = e
                .storage()
                .instance()
                .get(&DataKey::ProposalCall(proposal_id))
                .unwrap_or_else(|| panic_with_error!(&e, ContractError::InvalidPauseAction));

            // Effects are already written above; a failed target call reverts
            // them, leaving the proposal Pending and its op hash unexecuted.
            e.invoke_contract::<Val>(&target, &call.func, call.args);

            e.events().publish(
                (Symbol::new(&e, "proposal_call_executed"), proposal_id),
                (target, call.func),
            );
        }
    }

    /// Reject a proposal. Only admin can reject.
    pub fn reject_proposal(e: Env, admin: Address, proposal_id: u64) {
        bump_instance_ttl(&e);
        crate::pausable::require_not_paused(&e);
        Self::require_admin(&e, &admin);
        Self::require_admin_governance_unlocked(&e);

        let proposal_key = DataKey::Proposal(proposal_id);
        let mut proposal: Proposal =
            persistent_get_or_instance(&e, &proposal_key)
                .unwrap_or_else(|| panic_with_error!(&e, ContractError::ProposalNotFound));

        if proposal.status != ProposalStatus::Pending {
            panic_with_error!(&e, ContractError::ProposalAlreadyExecuted);
        }

        proposal.status = ProposalStatus::Rejected;
        persistent_set(&e, &proposal_key, &proposal);
        // Clear legacy instance slot.
        if e.storage().instance().has(&proposal_key) {
            e.storage().instance().remove(&proposal_key);
        }

        e.events()
            .publish((Symbol::new(&e, "proposal_rejected"), proposal_id), admin);
    }

    /// Prune expired proposals from storage to reclaim space.
    /// Bounded sweep, permissionless (no require_auth).
    ///
    /// Uses the `ProposalSigners(id)` list to delete every signature key,
    /// including those of signers who were removed after they signed.
    ///
    /// @param e Contract environment
    /// @param start_id Starting proposal ID to scan
    /// @param max_iter Maximum number of proposals to scan (bounded by MAX_ITER_HARD_CAP)
    /// @return The count of proposals pruned
    pub fn prune_expired_proposals(e: Env, start_id: u64, max_iter: u32) -> u32 {
        bump_instance_ttl(&e);
        crate::pausable::require_not_paused(&e);

        let effective_max = if max_iter == 0 {
            DEFAULT_MAX_ITER
        } else {
            max_iter.min(MAX_ITER_HARD_CAP)
        };

        let mut pruned_count = 0_u32;
        let now = e.ledger().timestamp();

        for i in 0..effective_max {
            let proposal_id = match start_id.checked_add(i as u64) {
                Some(id) => id,
                None => break,
            };

            let proposal_key = DataKey::Proposal(proposal_id);

            // Check both persistent and legacy instance storage.
            let maybe_proposal: Option<Proposal> =
                if e.storage().persistent().has(&proposal_key) {
                    e.storage().persistent().get(&proposal_key)
                } else {
                    e.storage().instance().get(&proposal_key)
                };

            if let Some(proposal) = maybe_proposal {
                let is_prunable = proposal.status == ProposalStatus::Expired
                    || (proposal.status != ProposalStatus::Executed
                        && proposal.expires_at > 0
                        && now >= proposal.expires_at);

                if is_prunable {
                    // Remove proposal from both storages.
                    persistent_remove(&e, &proposal_key);
                    e.storage()
                        .instance()
                        .remove(&DataKey::ProposalCall(proposal_id));

                    // Delete every signature key recorded in ProposalSigners.
                    // This covers signers who were removed from the active set
                    // after they signed, so the old `get_signers()` enumeration
                    // would have missed them.
                    let signers_key = DataKey::ProposalSigners(proposal_id);
                    let all_signers: Vec<Address> = e
                        .storage()
                        .persistent()
                        .get(&signers_key)
                        .unwrap_or_else(|| {
                            // Legacy proposals had no ProposalSigners list;
                            // fall back to the current signer list.
                            Self::get_signers(e.clone())
                        });

                    for signer in all_signers.iter() {
                        let sig_key = DataKey::Signature(proposal_id, signer.clone());
                        persistent_remove(&e, &sig_key);
                    }

                    // Also remove the proposer's signature if it was not
                    // already in the list (legacy path).
                    let proposer_sig_key =
                        DataKey::Signature(proposal_id, proposal.proposer.clone());
                    persistent_remove(&e, &proposer_sig_key);

                    // Remove the ProposalSigners list itself.
                    if e.storage().persistent().has(&signers_key) {
                        e.storage().persistent().remove(&signers_key);
                    }

                    // Remove signature count from both storages.
                    let count_key = DataKey::SignatureCount(proposal_id);
                    persistent_remove(&e, &count_key);

                    pruned_count += 1;
                }
            }
        }

        e.events().publish(
            (Symbol::new(&e, "proposals_pruned"),),
            (start_id, pruned_count),
        );

        pruned_count
    }

    // ==================== Query Functions ====================

    /// Return the total number of proposals ever submitted (the next proposal id).
    ///
    /// Because ids are assigned sequentially starting at 0, this equals the
    /// value of the internal `ProposalCounter`. It does **not** reflect how many
    /// proposals are currently stored; some may have been pruned.
    pub fn get_proposal_count(e: Env) -> u64 {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::ProposalCounter)
            .unwrap_or(0)
    }

    /// Return a page of proposals in the id range `[start_id, start_id + limit)`.
    ///
    /// - Ids that no longer exist in storage (pruned proposals) are silently skipped.
    /// - `limit == 0` is treated as `DEFAULT_MAX_ITER`.
    /// - `limit` is clamped to `MAX_ITER_HARD_CAP` before scanning.
    /// - Scanning stops early when `start_id + limit` would exceed the
    ///   current `ProposalCounter`, so callers never receive empty trailing
    ///   entries.
    pub fn get_proposals_page(e: Env, start_id: u64, limit: u32) -> Vec<Proposal> {
        bump_instance_ttl(&e);

        let effective_limit = if limit == 0 {
            DEFAULT_MAX_ITER
        } else {
            limit.min(MAX_ITER_HARD_CAP)
        };

        let counter: u64 = e
            .storage()
            .instance()
            .get(&DataKey::ProposalCounter)
            .unwrap_or(0);

        let end_id = match start_id.checked_add(effective_limit as u64) {
            Some(end) => end.min(counter),
            None => counter,
        };

        let mut results = Vec::new(&e);
        let mut id = start_id;
        while id < end_id {
            if let Some(proposal) =
                persistent_get_or_instance::<Proposal>(&e, &DataKey::Proposal(id))
            {
                results.push_back(proposal);
            }
            id = match id.checked_add(1) {
                Some(next) => next,
                None => break,
            };
        }

        results
    }

    /// Get proposal by ID.
    pub fn get_proposal(e: Env, proposal_id: u64) -> Proposal {
        bump_instance_ttl(&e);
        persistent_get_or_instance(&e, &DataKey::Proposal(proposal_id))
            .unwrap_or_else(|| panic_with_error!(&e, ContractError::ProposalNotFound))
    }

    /// Get the stored invokable call for a proposal, if it is a `ContractCall`.
    pub fn get_proposal_call(e: Env, proposal_id: u64) -> Option<ProposalCall> {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::ProposalCall(proposal_id))
    }

    /// Check if a deterministic operation hash has already been executed.
    pub fn is_operation_executed(e: Env, op_hash: BytesN<32>) -> bool {
        bump_instance_ttl(&e);
        let key = DataKey::ExecutedOp(op_hash);
        e.storage()
            .persistent()
            .get(&key)
            .unwrap_or_else(|| e.storage().instance().get(&key).unwrap_or(false))
    }

    /// Get current signature count for a proposal.
    pub fn get_signature_count(e: Env, proposal_id: u64) -> u32 {
        bump_instance_ttl(&e);
        persistent_get_or_instance(&e, &DataKey::SignatureCount(proposal_id)).unwrap_or(0)
    }

    /// Check if a signer has signed a proposal.
    pub fn has_signed(e: Env, proposal_id: u64, signer: Address) -> bool {
        bump_instance_ttl(&e);
        let key = DataKey::Signature(proposal_id, signer.clone());
        e.storage()
            .persistent()
            .get(&key)
            .unwrap_or_else(|| e.storage().instance().get(&key).unwrap_or(false))
    }

    /// Check if an address is a signer.
    pub fn is_signer(e: Env, address: Address) -> bool {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::Signer(address))
            .unwrap_or(false)
    }

    /// Get current threshold.
    pub fn get_threshold(e: Env) -> u32 {
        bump_instance_ttl(&e);
        e.storage().instance().get(&DataKey::Threshold).unwrap_or(0)
    }

    /// Get current signer count.
    pub fn get_signer_count(e: Env) -> u32 {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::SignerCount)
            .unwrap_or(0)
    }

    /// Get list of all signers.
    pub fn get_signers(e: Env) -> Vec<Address> {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::SignerList)
            .unwrap_or(Vec::new(&e))
    }

    /// Get admin address.
    pub fn get_admin(e: Env) -> Address {
        bump_instance_ttl(&e);
        current_admin(&e)
    }

    /// Permanently disable direct admin signer and threshold mutations.
    pub fn lock_admin_governance(e: Env, admin: Address) {
        bump_instance_ttl(&e);
        Self::require_admin(&e, &admin);
        admin.require_auth();
        e.storage()
            .instance()
            .set(&DataKey::AdminGovernanceLocked, &true);
    }

    pub fn is_admin_governance_locked(e: Env) -> bool {
        bump_instance_ttl(&e);
        e.storage()
            .instance()
            .get(&DataKey::AdminGovernanceLocked)
            .unwrap_or(false)
    }

    // ==================== Internal Helpers ====================

    fn require_admin(e: &Env, admin: &Address) {
        credence_errors::require_admin!(e, admin, DataKey::Admin);
    }

    fn require_admin_governance_unlocked(e: &Env) {
        if e.storage()
            .instance()
            .get(&DataKey::AdminGovernanceLocked)
            .unwrap_or(false)
        {
            panic_with_error!(e, ContractError::NotAdmin);
        }
    }

    fn require_signer(e: &Env, signer: &Address) {
        let is_signer = e
            .storage()
            .instance()
            .get(&DataKey::Signer(signer.clone()))
            .unwrap_or(false);
        if !is_signer {
            panic_with_error!(e, ContractError::NotSigner);
        }
    }

    /// Validate the call payload for the action type.
    ///
    /// Self-targeted `ContractCall` proposals are rejected: this multisig does
    /// not expose an intentional self-governance entrypoint, and allowing a
    /// proposal to re-enter its own signer/admin entrypoints would let a
    /// threshold of signers bypass the normal proposal lifecycle.
    fn validate_call(
        e: &Env,
        action_type: &ActionType,
        target: &Option<Address>,
        call: &Option<ProposalCall>,
    ) {
        if *action_type != ActionType::ContractCall {
            if call.is_some() {
                panic_with_error!(e, ContractError::InvalidPauseAction);
            }
            return;
        }

        let target = target
            .as_ref()
            .unwrap_or_else(|| panic_with_error!(e, ContractError::InvalidPauseAction));
        if call.is_none() {
            panic_with_error!(e, ContractError::InvalidPauseAction);
        }
        if *target == e.current_contract_address() {
            panic_with_error!(e, ContractError::InvalidContractAddress);
        }
    }

    fn count_active_signatures(e: &Env, proposal_id: u64) -> u32 {
        let signers = Self::get_signers(e.clone());
        let mut count = 0_u32;

        for signer in signers.iter() {
            let sig_key = DataKey::Signature(proposal_id, signer.clone());
            let signed: bool = e
                .storage()
                .persistent()
                .get(&sig_key)
                .unwrap_or_else(|| {
                    // Legacy fallback.
                    e.storage().instance().get(&sig_key).unwrap_or(false)
                });
            if signed {
                count = count
                    .checked_add(1)
                    .unwrap_or_else(|| panic_with_error!(e, ContractError::Overflow));
            }
        }

        count
    }

    fn expire_proposal_inner(
        e: &Env,
        proposal_id: u64,
        proposal_key: &DataKey,
        mut proposal: Proposal,
    ) {
        proposal.status = ProposalStatus::Expired;
        persistent_set(e, proposal_key, &proposal);
        // Clear legacy instance slot.
        if e.storage().instance().has(proposal_key) {
            e.storage().instance().remove(proposal_key);
        }

        e.events()
            .publish((Symbol::new(e, "proposal_expired"), proposal_id), ());
    }

    fn expire_proposal(e: &Env, proposal_id: u64) {
        let proposal_key = DataKey::Proposal(proposal_id);
        let proposal: Proposal =
            persistent_get_or_instance(e, &proposal_key)
                .unwrap_or_else(|| panic_with_error!(e, ContractError::ProposalNotFound));
        Self::expire_proposal_inner(e, proposal_id, &proposal_key, proposal);
    }

    pub fn pause(e: Env, caller: Address) -> Option<u64> {
        bump_instance_ttl(&e);
        crate::pausable::pause(&e, &caller)
    }

    pub fn unpause(e: Env, caller: Address) -> Option<u64> {
        bump_instance_ttl(&e);
        crate::pausable::unpause(&e, &caller)
    }

    pub fn is_paused(e: Env) -> bool {
        bump_instance_ttl(&e);
        crate::pausable::is_paused(&e)
    }

    pub fn set_pause_signer(e: Env, admin: Address, signer: Address, enabled: bool) {
        bump_instance_ttl(&e);
        crate::pausable::set_pause_signer(&e, &admin, &signer, enabled)
    }

    pub fn set_pause_threshold(e: Env, admin: Address, threshold: u32) {
        bump_instance_ttl(&e);
        crate::pausable::set_pause_threshold(&e, &admin, threshold)
    }

    /// Get the configured cap on the number of pause signers (or the
    /// default if the admin has not configured one).
    pub fn get_max_pause_signers(e: Env) -> u32 {
        bump_instance_ttl(&e);
        crate::pausable::get_max_pause_signers(&e)
    }

    /// Configure the cap on the number of pause signers. Admin-only.
    pub fn set_max_pause_signers(e: Env, admin: Address, max_signers: u32) {
        bump_instance_ttl(&e);
        crate::pausable::set_max_pause_signers(&e, &admin, max_signers)
    }

    pub fn approve_pause_proposal(e: Env, signer: Address, proposal_id: u64) {
        bump_instance_ttl(&e);
        crate::pausable::approve_pause_proposal(&e, &signer, proposal_id)
    }

    pub fn execute_pause_proposal(e: Env, proposal_id: u64) {
        bump_instance_ttl(&e);
        crate::pausable::execute_pause_proposal(&e, proposal_id)
    }

    pub fn transfer_admin(e: Env, new_admin: Address) {
        bump_instance_ttl(&e);
        Self::require_admin_governance_unlocked(&e);
        let current_admin = current_admin(&e);
        current_admin.require_auth();

        e.storage().instance().set(&DataKey::Admin, &new_admin);

        e.events().publish(
            (soroban_sdk::Symbol::new(&e, "admin_transferred"),),
            (current_admin, new_admin),
        );
    }

    pub fn set_admin(e: Env, new_admin: Address) {
        Self::transfer_admin(e, new_admin);
    }
}

// Boundary and recovery invariants are exercised in `boundary_recovery_tests`.
