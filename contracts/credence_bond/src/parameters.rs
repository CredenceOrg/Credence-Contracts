//! Protocol Parameters Module
//!
//! Implements a governance-controlled configuration system for protocol parameters.
//! All parameters have defined types, units, and enforced min/max bounds.
//!
//! ## Parameter Categories
//! 1. **Fee Rates** - Protocol fees expressed as basis points (1 bps = 0.01%)
//! 2. **Cooldown Periods** - Time delays between operations (in seconds)
//! 3. **Tier Thresholds** - Value boundaries defining user/operation tiers (in token units)
//!
//! ## Governance Control
//! All parameter updates are restricted to the governance address (contract admin).
//! Non-governance callers are rejected with "not admin" error.
//!
//! ## Bounds Enforcement
//! Every parameter write validates against min/max bounds. Out-of-range values
//! are rejected with descriptive errors.
//!
//! ## Event Emission
//! All successful parameter updates emit a `param_updated` event containing:
//! - key (indexed)
//! - category (indexed)
//! - admin (indexed)
//! - old value
//! - new value

#![allow(dead_code)]

use crate::events::emit_parameter_updated;
use soroban_sdk::{contracttype, symbol_short, Address, Env, Symbol};

/// Governance approval envelope for parameter mutations.
#[contracttype]
#[derive(Clone, Debug)]
pub struct GovernanceApproval {
    /// Governance actor authorizing this parameter change.
    pub approver: Address,
    /// Expiration timestamp (0 = no expiry).
    pub expires_at: u64,
    /// Parameter category this approval is valid for.
    pub category: Symbol,
}

// ============================================================================
// Parameter Bounds Constants
// ============================================================================
/// Minimum protocol fee rate in basis points (0 bps = 0%)
pub const MIN_PROTOCOL_FEE_BPS: u32 = 0;
/// Maximum protocol fee rate in basis points (1000 bps = 10%)
pub const MAX_PROTOCOL_FEE_BPS: u32 = 1000;
/// Default protocol fee rate in basis points (50 bps = 0.5%)
pub const DEFAULT_PROTOCOL_FEE_BPS: u32 = 50;

/// Minimum attestation fee rate in basis points (0 bps = 0%)
pub const MIN_ATTESTATION_FEE_BPS: u32 = 0;
/// Maximum attestation fee rate in basis points (500 bps = 5%)
pub const MAX_ATTESTATION_FEE_BPS: u32 = 500;
/// Default attestation fee rate in basis points (10 bps = 0.1%)
pub const DEFAULT_ATTESTATION_FEE_BPS: u32 = 10;

/// Minimum withdrawal cooldown period in seconds (0 = no cooldown)
pub const MIN_WITHDRAWAL_COOLDOWN_SECS: u64 = 0;
/// Maximum withdrawal cooldown period in seconds (30 days)
pub const MAX_WITHDRAWAL_COOLDOWN_SECS: u64 = 2_592_000;
/// Default withdrawal cooldown period in seconds (7 days)
pub const DEFAULT_WITHDRAWAL_COOLDOWN_SECS: u64 = credence_math::SECONDS_PER_WEEK;

/// Minimum slash cooldown period in seconds (0 = no cooldown)
pub const MIN_SLASH_COOLDOWN_SECS: u64 = 0;
/// Maximum slash cooldown period in seconds (7 days)
pub const MAX_SLASH_COOLDOWN_SECS: u64 = credence_math::SECONDS_PER_WEEK;
/// Default slash cooldown period in seconds (24 hours)
pub const DEFAULT_SLASH_COOLDOWN_SECS: u64 = credence_math::SECONDS_PER_DAY;
/// Maximum number of attestations per subject (ledger entry cap)
pub const MAX_ATTESTATIONS: u32 = 1_000;
/// Maximum number of slash history records per identity (ledger entry cap)
pub const MAX_SLASH_RECORDS: u32 = 1_000;

// ============================================================================
// Bond Amount Bounds (governed — replaces compile-time MIN/MAX_BOND_AMOUNT)
// ============================================================================

/// Absolute lower bound for the governable minimum bond amount (0 = allow any positive).
pub const MIN_MIN_BOND_AMOUNT: i128 = 0;
/// Absolute upper bound for the governable minimum bond amount (1M tokens, 18 decimals).
pub const MAX_MIN_BOND_AMOUNT: i128 = 1_000_000_000_000_000_000_000_000;
/// Absolute lower bound for the governable maximum bond amount (1 token, 18 decimals).
pub const MIN_MAX_BOND_AMOUNT: i128 = 1_000_000_000_000_000_000;
/// Absolute upper bound for the governable maximum bond amount (100M tokens, 18 decimals).
pub const MAX_MAX_BOND_AMOUNT: i128 = 100_000_000_000_000_000_000_000_000;

/// Default minimum bond amount: 1 token in normalized 18-decimal format (1 × 10^18).
/// Matches the previous production constant.
pub const DEFAULT_MIN_BOND_AMOUNT: i128 = 1_000_000_000_000_000_000;
/// Default maximum bond amount: 100M tokens in 18-decimal format (10^8 × 10^18 = 10^26).
/// Matches the previous production constant; prevents arithmetic overflow downstream.
pub const DEFAULT_MAX_BOND_AMOUNT: i128 = 100_000_000_000_000_000_000_000_000;

// ============================================================================
// Pagination Constants
// ============================================================================

/// Hard cap on the number of items any single paginated read may return.
///
/// Every paginated entry-point (`get_subject_attestations_page`,
/// `get_slash_history_page`, `get_pending_claims_paginated`) silently clamps
/// its `limit` argument to this value. A caller that passes a larger limit
/// receives at most `MAX_QUERY_LIMIT` items — they cannot force the contract
/// to iterate unbounded state in one instruction budget.
///
/// Value 200 matches `liquidation_scanner::MAX_ITER_HARD_CAP` so all
/// collection-read caps stay consistent across the codebase.
pub const MAX_QUERY_LIMIT: u32 = 200;

// ============================================================================
// Chunk Iteration Constants
// ============================================================================

/// Default number of items processed per chunk when iterating a `Vec` in
/// fixed-size pieces for gas budgeting.
///
/// This is the single source of truth for the chunk size used by
/// [`crate::iter_chunks::vec_chunks`]. Callers that need a different size pass
/// it explicitly; this constant documents the safe, tested default.
///
/// The value 50 is chosen to keep each chunk well inside the Soroban
/// instruction budget even for moderately expensive per-item work, while
/// still amortising loop overhead across a non-trivial batch.
///
/// **Do not duplicate this constant.** Import it as
/// `crate::parameters::DEFAULT_CHUNK_SIZE` wherever you need it.
pub const DEFAULT_CHUNK_SIZE: u32 = 50;

/// Minimum bronze tier threshold (0 = no minimum)
pub const MIN_BRONZE_THRESHOLD: i128 = 0;
/// Maximum bronze tier threshold (1 million tokens)
pub const MAX_BRONZE_THRESHOLD: i128 = 1_000_000_000_000;
/// Default bronze tier threshold (100 tokens)
pub const DEFAULT_BRONZE_THRESHOLD: i128 = 100_000_000;

/// Minimum silver tier threshold (must be >= bronze)
pub const MIN_SILVER_THRESHOLD: i128 = 100_000_000;
/// Maximum silver tier threshold (10 million tokens)
pub const MAX_SILVER_THRESHOLD: i128 = 10_000_000_000_000;
/// Default silver tier threshold (1000 tokens)
pub const DEFAULT_SILVER_THRESHOLD: i128 = 1_000_000_000;

/// Minimum gold tier threshold (must be >= silver)
pub const MIN_GOLD_THRESHOLD: i128 = 1_000_000_000;
/// Maximum gold tier threshold (100 million tokens)
pub const MAX_GOLD_THRESHOLD: i128 = 100_000_000_000_000;
/// Default gold tier threshold (10000 tokens)
pub const DEFAULT_GOLD_THRESHOLD: i128 = 10_000_000_000;

/// Minimum platinum tier threshold (must be >= gold)
pub const MIN_PLATINUM_THRESHOLD: i128 = 10_000_000_000;
/// Maximum platinum tier threshold (1 billion tokens)
pub const MAX_PLATINUM_THRESHOLD: i128 = 1_000_000_000_000_000;
/// Default platinum tier threshold (100000 tokens)
pub const DEFAULT_PLATINUM_THRESHOLD: i128 = 100_000_000_000;

/// Minimum allowed value for the max-leverage multiplier (1× = position ≤ 1 × MIN_BOND_AMOUNT).
pub const MIN_MAX_LEVERAGE: u32 = 1;
/// Maximum allowed value for the max-leverage multiplier (100 million× matches the hard
/// MAX_BOND_AMOUNT / MIN_BOND_AMOUNT ceiling).
pub const MAX_MAX_LEVERAGE: u32 = 100_000_000;
/// Default max-leverage multiplier (100 000× — aligns with the platinum-tier bond threshold).
pub const DEFAULT_MAX_LEVERAGE: u32 = 100_000;

// ============================================================================
// Storage Keys
// ============================================================================

#[contracttype]
#[derive(Clone, Debug)]
pub enum ParameterKey {
    ProtocolFeeBps,
    AttestationFeeBps,
    WithdrawalCooldownSecs,
    SlashCooldownSecs,
    BronzeThreshold,
    SilverThreshold,
    GoldThreshold,
    PlatinumThreshold,
    MaxLeverage,
    /// Governed minimum bond amount (normalized 18-decimal format).
    /// Replaces the compile-time `MIN_BOND_AMOUNT` constant.
    MinBondAmount,
    /// Governed maximum bond amount (normalized 18-decimal format).
    /// Replaces the compile-time `MAX_BOND_AMOUNT` constant.
    MaxBondAmount,
}

// ============================================================================
// Parameter Getters
// ============================================================================

/// Get the current protocol fee rate in basis points.
///
/// # Returns
/// Protocol fee rate (u32) in basis points. Returns default if not set.
///
/// # Example
/// ```ignore
/// let fee_bps = get_protocol_fee_bps(&e); // e.g., 50 = 0.5%
/// ```
#[must_use]
pub fn get_protocol_fee_bps(e: &Env) -> u32 {
    e.storage()
        .instance()
        .get(&ParameterKey::ProtocolFeeBps)
        .unwrap_or(DEFAULT_PROTOCOL_FEE_BPS)
}

/// Get the current attestation fee rate in basis points.
///
/// # Returns
/// Attestation fee rate (u32) in basis points. Returns default if not set.
#[must_use]
pub fn get_attestation_fee_bps(e: &Env) -> u32 {
    e.storage()
        .instance()
        .get(&ParameterKey::AttestationFeeBps)
        .unwrap_or(DEFAULT_ATTESTATION_FEE_BPS)
}

/// Get the current withdrawal cooldown period in seconds.
///
/// # Returns
/// Cooldown period (u64) in seconds. Returns default if not set.
#[must_use]
pub fn get_withdrawal_cooldown_secs(e: &Env) -> u64 {
    e.storage()
        .instance()
        .get(&ParameterKey::WithdrawalCooldownSecs)
        .unwrap_or(DEFAULT_WITHDRAWAL_COOLDOWN_SECS)
}

/// Get the current slash cooldown period in seconds.
///
/// # Returns
/// Cooldown period (u64) in seconds. Returns default if not set.
#[must_use]
pub fn get_slash_cooldown_secs(e: &Env) -> u64 {
    e.storage()
        .instance()
        .get(&ParameterKey::SlashCooldownSecs)
        .unwrap_or(DEFAULT_SLASH_COOLDOWN_SECS)
}

/// Get the bronze tier threshold in token units.
///
/// # Returns
/// Threshold amount (i128). Returns default if not set.
#[must_use]
pub fn get_bronze_threshold(e: &Env) -> i128 {
    e.storage()
        .instance()
        .get(&ParameterKey::BronzeThreshold)
        .unwrap_or(DEFAULT_BRONZE_THRESHOLD)
}

/// Get the silver tier threshold in token units.
///
/// # Returns
/// Threshold amount (i128). Returns default if not set.
#[must_use]
pub fn get_silver_threshold(e: &Env) -> i128 {
    e.storage()
        .instance()
        .get(&ParameterKey::SilverThreshold)
        .unwrap_or(DEFAULT_SILVER_THRESHOLD)
}

/// Get the gold tier threshold in token units.
///
/// # Returns
/// Threshold amount (i128). Returns default if not set.
#[must_use]
pub fn get_gold_threshold(e: &Env) -> i128 {
    e.storage()
        .instance()
        .get(&ParameterKey::GoldThreshold)
        .unwrap_or(DEFAULT_GOLD_THRESHOLD)
}

/// Get the platinum tier threshold in token units.
///
/// # Returns
/// Threshold amount (i128). Returns default if not set.
#[must_use]
pub fn get_platinum_threshold(e: &Env) -> i128 {
    e.storage()
        .instance()
        .get(&ParameterKey::PlatinumThreshold)
        .unwrap_or(DEFAULT_PLATINUM_THRESHOLD)
}

/// Get the current max-leverage multiplier.
#[must_use]
pub fn get_max_leverage(e: &Env) -> u32 {
    e.storage()
        .instance()
        .get(&ParameterKey::MaxLeverage)
        .unwrap_or(DEFAULT_MAX_LEVERAGE)
}

/// Get the governed minimum bond amount (normalized 18-decimal format).
#[must_use]
pub fn get_min_bond_amount(e: &Env) -> i128 {
    e.storage()
        .instance()
        .get(&ParameterKey::MinBondAmount)
        .unwrap_or(DEFAULT_MIN_BOND_AMOUNT)
}

/// Get the governed maximum bond amount (normalized 18-decimal format).
#[must_use]
pub fn get_max_bond_amount(e: &Env) -> i128 {
    e.storage()
        .instance()
        .get(&ParameterKey::MaxBondAmount)
        .unwrap_or(DEFAULT_MAX_BOND_AMOUNT)
}

// ============================================================================
// Parameter Setters (Governance-Only)
// ============================================================================

/// Set the protocol fee rate. Governance-only.
///
/// # Arguments
/// * `e` - Soroban environment
/// * `admin` - Governance address (must be contract admin)
/// * `value` - New fee rate in basis points
///
/// # Bounds
/// Must be between MIN_PROTOCOL_FEE_BPS and MAX_PROTOCOL_FEE_BPS (0-1000 bps = 0-10%)
///
/// # Panics
/// - "not admin" if caller is not the contract admin
/// - "protocol_fee_bps out of bounds" if value < min or value > max
///
/// # Events
/// Emits `parameter_changed` event with old and new values
pub fn set_protocol_fee_bps(e: &Env, admin: &Address, value: u32) {
    let approval = GovernanceApproval {
        approver: admin.clone(),
        expires_at: 0,
        category: symbol_short!("fee"),
    };
    set_protocol_fee_bps_with_approval(e, admin, value, &approval);
}

/// Set the protocol fee rate with explicit governance approval invariants.
pub fn set_protocol_fee_bps_with_approval(
    e: &Env,
    admin: &Address,
    value: u32,
    approval: &GovernanceApproval,
) {
    validate_admin(e, admin);
    validate_governance_approval(e, admin, approval, symbol_short!("fee"));

    if !(MIN_PROTOCOL_FEE_BPS..=MAX_PROTOCOL_FEE_BPS).contains(&value) {
        crate::panic_with_error!(e, credence_errors::ContractError::ParameterOutOfBounds);
    }

    let old_value = get_protocol_fee_bps(e);
    e.storage()
        .instance()
        .set(&ParameterKey::ProtocolFeeBps, &value);

    emit_parameter_updated(
        e,
        symbol_short!("fee_prot"),
        symbol_short!("fee"),
        admin,
        old_value as i128,
        value as i128,
    );
}

/// Set the attestation fee rate. Governance-only.
///
/// # Arguments
/// * `e` - Soroban environment
/// * `admin` - Governance address (must be contract admin)
/// * `value` - New fee rate in basis points
///
/// # Bounds
/// Must be between MIN_ATTESTATION_FEE_BPS and MAX_ATTESTATION_FEE_BPS (0-500 bps = 0-5%)
///
/// # Panics
/// - "not admin" if caller is not the contract admin
/// - "attestation_fee_bps out of bounds" if value < min or value > max
///
/// # Events
/// Emits `parameter_changed` event with old and new values
pub fn set_attestation_fee_bps(e: &Env, admin: &Address, value: u32) {
    let approval = GovernanceApproval {
        approver: admin.clone(),
        expires_at: 0,
        category: symbol_short!("fee"),
    };
    set_attestation_fee_bps_with_approval(e, admin, value, &approval);
}

/// Set the attestation fee rate with explicit governance approval invariants.
pub fn set_attestation_fee_bps_with_approval(
    e: &Env,
    admin: &Address,
    value: u32,
    approval: &GovernanceApproval,
) {
    validate_admin(e, admin);
    validate_governance_approval(e, admin, approval, symbol_short!("fee"));

    if !(MIN_ATTESTATION_FEE_BPS..=MAX_ATTESTATION_FEE_BPS).contains(&value) {
        crate::panic_with_error!(e, credence_errors::ContractError::ParameterOutOfBounds);
    }

    let old_value = get_attestation_fee_bps(e);
    e.storage()
        .instance()
        .set(&ParameterKey::AttestationFeeBps, &value);

    emit_parameter_updated(
        e,
        symbol_short!("fee_att"),
        symbol_short!("fee"),
        admin,
        old_value as i128,
        value as i128,
    );
}

/// Set the withdrawal cooldown period. Governance-only.
///
/// # Arguments
/// * `e` - Soroban environment
/// * `admin` - Governance address (must be contract admin)
/// * `value` - New cooldown period in seconds
///
/// # Bounds
/// Must be between MIN_WITHDRAWAL_COOLDOWN_SECS and MAX_WITHDRAWAL_COOLDOWN_SECS (0-30 days)
///
/// # Panics
/// - "not admin" if caller is not the contract admin
/// - "withdrawal_cooldown_secs out of bounds" if value < min or value > max
///
/// # Events
/// Emits `parameter_changed` event with old and new values
pub fn set_withdrawal_cooldown_secs(e: &Env, admin: &Address, value: u64) {
    let approval = GovernanceApproval {
        approver: admin.clone(),
        expires_at: 0,
        category: symbol_short!("cooldown"),
    };
    set_withdrawal_cooldown_secs_with_approval(e, admin, value, &approval);
}

/// Set withdrawal cooldown with explicit governance approval invariants.
pub fn set_withdrawal_cooldown_secs_with_approval(
    e: &Env,
    admin: &Address,
    value: u64,
    approval: &GovernanceApproval,
) {
    validate_admin(e, admin);
    validate_governance_approval(e, admin, approval, symbol_short!("cooldown"));

    if !(MIN_WITHDRAWAL_COOLDOWN_SECS..=MAX_WITHDRAWAL_COOLDOWN_SECS).contains(&value) {
        crate::panic_with_error!(e, credence_errors::ContractError::ParameterOutOfBounds);
    }

    let old_value = get_withdrawal_cooldown_secs(e);
    e.storage()
        .instance()
        .set(&ParameterKey::WithdrawalCooldownSecs, &value);

    emit_parameter_updated(
        e,
        symbol_short!("cd_with"),
        symbol_short!("cooldown"),
        admin,
        old_value as i128,
        value as i128,
    );
}

/// Set the slash cooldown period. Governance-only.
///
/// # Arguments
/// * `e` - Soroban environment
/// * `admin` - Governance address (must be contract admin)
/// * `value` - New cooldown period in seconds
///
/// # Bounds
/// Must be between MIN_SLASH_COOLDOWN_SECS and MAX_SLASH_COOLDOWN_SECS (0-7 days)
///
/// # Panics
/// - "not admin" if caller is not the contract admin
/// - "slash_cooldown_secs out of bounds" if value < min or value > max
///
/// # Events
/// Emits `parameter_changed` event with old and new values
pub fn set_slash_cooldown_secs(e: &Env, admin: &Address, value: u64) {
    let approval = GovernanceApproval {
        approver: admin.clone(),
        expires_at: 0,
        category: symbol_short!("cooldown"),
    };
    set_slash_cooldown_secs_with_approval(e, admin, value, &approval);
}

/// Set slash cooldown with explicit governance approval invariants.
pub fn set_slash_cooldown_secs_with_approval(
    e: &Env,
    admin: &Address,
    value: u64,
    approval: &GovernanceApproval,
) {
    validate_admin(e, admin);
    validate_governance_approval(e, admin, approval, symbol_short!("cooldown"));

    if !(MIN_SLASH_COOLDOWN_SECS..=MAX_SLASH_COOLDOWN_SECS).contains(&value) {
        crate::panic_with_error!(e, credence_errors::ContractError::ParameterOutOfBounds);
    }

    let old_value = get_slash_cooldown_secs(e);
    e.storage()
        .instance()
        .set(&ParameterKey::SlashCooldownSecs, &value);

    emit_parameter_updated(
        e,
        symbol_short!("cd_slash"),
        symbol_short!("cooldown"),
        admin,
        old_value as i128,
        value as i128,
    );
}

/// Set the bronze tier threshold. Governance-only.
///
/// # Arguments
/// * `e` - Soroban environment
/// * `admin` - Governance address (must be contract admin)
/// * `value` - New threshold in token units
///
/// # Bounds
/// Must be between MIN_BRONZE_THRESHOLD and MAX_BRONZE_THRESHOLD
///
/// # Panics
/// - "not admin" if caller is not the contract admin
/// - "bronze_threshold out of bounds" if value < min or value > max
///
/// # Events
/// Emits `parameter_changed` event with old and new values
pub fn set_bronze_threshold(e: &Env, admin: &Address, value: i128) {
    let approval = GovernanceApproval {
        approver: admin.clone(),
        expires_at: 0,
        category: symbol_short!("tier"),
    };
    set_bronze_threshold_with_approval(e, admin, value, &approval);
}

/// Set bronze threshold with explicit governance approval invariants.
pub fn set_bronze_threshold_with_approval(
    e: &Env,
    admin: &Address,
    value: i128,
    approval: &GovernanceApproval,
) {
    validate_admin(e, admin);
    validate_governance_approval(e, admin, approval, symbol_short!("tier"));

    if !(MIN_BRONZE_THRESHOLD..=MAX_BRONZE_THRESHOLD).contains(&value) {
        crate::panic_with_error!(e, credence_errors::ContractError::ParameterOutOfBounds);
    }

    let old_value = get_bronze_threshold(e);
    e.storage()
        .instance()
        .set(&ParameterKey::BronzeThreshold, &value);

    emit_parameter_updated(
        e,
        symbol_short!("th_brnz"),
        symbol_short!("tier"),
        admin,
        old_value,
        value,
    );
}

/// Set the silver tier threshold. Governance-only.
///
/// # Arguments
/// * `e` - Soroban environment
/// * `admin` - Governance address (must be contract admin)
/// * `value` - New threshold in token units
///
/// # Bounds
/// Must be between MIN_SILVER_THRESHOLD and MAX_SILVER_THRESHOLD
///
/// # Panics
/// - "not admin" if caller is not the contract admin
/// - "silver_threshold out of bounds" if value < min or value > max
///
/// # Events
/// Emits `parameter_changed` event with old and new values
pub fn set_silver_threshold(e: &Env, admin: &Address, value: i128) {
    let approval = GovernanceApproval {
        approver: admin.clone(),
        expires_at: 0,
        category: symbol_short!("tier"),
    };
    set_silver_threshold_with_approval(e, admin, value, &approval);
}

/// Set silver threshold with explicit governance approval invariants.
pub fn set_silver_threshold_with_approval(
    e: &Env,
    admin: &Address,
    value: i128,
    approval: &GovernanceApproval,
) {
    validate_admin(e, admin);
    validate_governance_approval(e, admin, approval, symbol_short!("tier"));

    if !(MIN_SILVER_THRESHOLD..=MAX_SILVER_THRESHOLD).contains(&value) {
        crate::panic_with_error!(e, credence_errors::ContractError::ParameterOutOfBounds);
    }

    let old_value = get_silver_threshold(e);
    e.storage()
        .instance()
        .set(&ParameterKey::SilverThreshold, &value);

    emit_parameter_updated(
        e,
        symbol_short!("th_slvr"),
        symbol_short!("tier"),
        admin,
        old_value,
        value,
    );
}

/// Set the gold tier threshold. Governance-only.
///
/// # Arguments
/// * `e` - Soroban environment
/// * `admin` - Governance address (must be contract admin)
/// * `value` - New threshold in token units
///
/// # Bounds
/// Must be between MIN_GOLD_THRESHOLD and MAX_GOLD_THRESHOLD
///
/// # Panics
/// - "not admin" if caller is not the contract admin
/// - "gold_threshold out of bounds" if value < min or value > max
///
/// # Events
/// Emits `parameter_changed` event with old and new values
pub fn set_gold_threshold(e: &Env, admin: &Address, value: i128) {
    let approval = GovernanceApproval {
        approver: admin.clone(),
        expires_at: 0,
        category: symbol_short!("tier"),
    };
    set_gold_threshold_with_approval(e, admin, value, &approval);
}

/// Set gold threshold with explicit governance approval invariants.
pub fn set_gold_threshold_with_approval(
    e: &Env,
    admin: &Address,
    value: i128,
    approval: &GovernanceApproval,
) {
    validate_admin(e, admin);
    validate_governance_approval(e, admin, approval, symbol_short!("tier"));

    if !(MIN_GOLD_THRESHOLD..=MAX_GOLD_THRESHOLD).contains(&value) {
        crate::panic_with_error!(e, credence_errors::ContractError::ParameterOutOfBounds);
    }

    let old_value = get_gold_threshold(e);
    e.storage()
        .instance()
        .set(&ParameterKey::GoldThreshold, &value);

    emit_parameter_updated(
        e,
        symbol_short!("th_gold"),
        symbol_short!("tier"),
        admin,
        old_value,
        value,
    );
}

/// Set the platinum tier threshold. Governance-only.
///
/// # Arguments
/// * `e` - Soroban environment
/// * `admin` - Governance address (must be contract admin)
/// * `value` - New threshold in token units
///
/// # Bounds
/// Must be between MIN_PLATINUM_THRESHOLD and MAX_PLATINUM_THRESHOLD
///
/// # Panics
/// - "not admin" if caller is not the contract admin
/// - "platinum_threshold out of bounds" if value < min or value > max
///
/// # Events
/// Emits `parameter_changed` event with old and new values
pub fn set_platinum_threshold(e: &Env, admin: &Address, value: i128) {
    let approval = GovernanceApproval {
        approver: admin.clone(),
        expires_at: 0,
        category: symbol_short!("tier"),
    };
    set_platinum_threshold_with_approval(e, admin, value, &approval);
}

/// Set platinum threshold with explicit governance approval invariants.
pub fn set_platinum_threshold_with_approval(
    e: &Env,
    admin: &Address,
    value: i128,
    approval: &GovernanceApproval,
) {
    validate_admin(e, admin);
    validate_governance_approval(e, admin, approval, symbol_short!("tier"));

    if !(MIN_PLATINUM_THRESHOLD..=MAX_PLATINUM_THRESHOLD).contains(&value) {
        crate::panic_with_error!(e, credence_errors::ContractError::ParameterOutOfBounds);
    }

    let old_value = get_platinum_threshold(e);
    e.storage()
        .instance()
        .set(&ParameterKey::PlatinumThreshold, &value);

    emit_parameter_updated(
        e,
        symbol_short!("th_plat"),
        symbol_short!("tier"),
        admin,
        old_value,
        value,
    );
}

/// Set the max-leverage multiplier. Governance-only.
///
/// Leverage is defined as `bond_amount / MIN_BOND_AMOUNT`.  A bond is rejected when
/// `bond_amount / MIN_BOND_AMOUNT > max_leverage`.
///
/// # Arguments
/// * `e` - Soroban environment
/// * `admin` - Governance address (must be contract admin)
/// * `value` - New max-leverage multiplier
///
/// # Bounds
/// Must be between MIN_MAX_LEVERAGE and MAX_MAX_LEVERAGE (1–100 000 000)
///
/// # Panics
/// - "not admin" if caller is not the contract admin
/// - "max_leverage out of bounds" if value < MIN_MAX_LEVERAGE or value > MAX_MAX_LEVERAGE
///
/// # Events
/// Emits `parameter_changed` event with old and new values
pub fn set_max_leverage(e: &Env, admin: &Address, value: u32) {
    let approval = GovernanceApproval {
        approver: admin.clone(),
        expires_at: 0,
        category: symbol_short!("risk"),
    };
    set_max_leverage_with_approval(e, admin, value, &approval);
}

/// Set max leverage with explicit governance approval invariants.
pub fn set_max_leverage_with_approval(
    e: &Env,
    admin: &Address,
    value: u32,
    approval: &GovernanceApproval,
) {
    validate_admin(e, admin);
    validate_governance_approval(e, admin, approval, symbol_short!("risk"));

    if !(MIN_MAX_LEVERAGE..=MAX_MAX_LEVERAGE).contains(&value) {
        crate::panic_with_error!(e, credence_errors::ContractError::ParameterOutOfBounds);
    }

    let old_value = get_max_leverage(e);
    e.storage()
        .instance()
        .set(&ParameterKey::MaxLeverage, &value);

    emit_parameter_updated(
        e,
        symbol_short!("max_lev"),
        symbol_short!("risk"),
        admin,
        old_value as i128,
        value as i128,
    );
}

// ============================================================================
// Borrow Freeze (Governance-Controlled)
// ============================================================================

/// Returns `true` when new borrows/increases are frozen.
#[must_use]
pub fn is_borrow_frozen(e: &Env) -> bool {
    e.storage()
        .instance()
        .get(&crate::DataKey::BorrowFrozen)
        .unwrap_or(false)
}

/// Panics with `BorrowFrozen` if borrows are currently frozen.
pub fn require_not_borrow_frozen(e: &Env) {
    if is_borrow_frozen(e) {
        crate::panic_with_error!(e, credence_errors::ContractError::BorrowFrozen);
    }
}

/// Freeze or unfreeze new bond creation and top-ups. Governance-only.
///
/// Repayments and withdrawals are unaffected.
///
/// # Events
/// Emits `borrow_freeze_set(frozen, admin, timestamp)`.
pub fn set_borrow_frozen(e: &Env, admin: &Address, frozen: bool) {
    let approval = GovernanceApproval {
        approver: admin.clone(),
        expires_at: 0,
        category: symbol_short!("risk"),
    };
    set_borrow_frozen_with_approval(e, admin, frozen, &approval);
}

/// Set borrow freeze with explicit governance approval invariants.
pub fn set_borrow_frozen_with_approval(
    e: &Env,
    admin: &Address,
    frozen: bool,
    approval: &GovernanceApproval,
) {
    validate_admin(e, admin);
    validate_governance_approval(e, admin, approval, symbol_short!("risk"));
    let old = is_borrow_frozen(e);
    e.storage()
        .instance()
        .set(&crate::DataKey::BorrowFrozen, &frozen);
    let timestamp = e.ledger().timestamp();
    e.events().publish(
        (Symbol::new(e, "borrow_freeze_set"),),
        (old, frozen, admin.clone(), timestamp),
    );
}

// ============================================================================
// Internal Helpers
// ============================================================================

/// Validates that the caller is the authorized admin.
///
/// # Arguments
/// * `e` - Soroban environment
/// * `caller` - Address to validate as admin
///
/// # Panics
/// - `ContractError::NotInitialized` if contract not initialized
/// - `ContractError::NotAdmin` if caller is not the stored admin address
fn validate_admin(e: &Env, caller: &Address) {
    caller.require_auth();
    let stored_admin: Address = e
        .storage()
        .instance()
        .get(&crate::DataKey::Admin)
        .unwrap_or_else(|| {
            crate::panic_with_error!(e, credence_errors::ContractError::NotInitialized)
        });
    if caller != &stored_admin {
        crate::panic_with_error!(e, credence_errors::ContractError::NotAdmin);
    }
}

fn validate_governance_approval(
    e: &Env,
    admin: &Address,
    approval: &GovernanceApproval,
    expected_category: Symbol,
) {
    if approval.approver != *admin {
        crate::panic_with_error!(e, credence_errors::ContractError::GovernanceApproverMismatch);
    }
    if approval.expires_at > 0 && e.ledger().timestamp() > approval.expires_at {
        crate::panic_with_error!(e, credence_errors::ContractError::GovernanceApprovalExpired);
    }
    if approval.category != expected_category {
        crate::panic_with_error!(
            e,
            credence_errors::ContractError::GovernanceApprovalCategoryMismatch
        );
    }
}

// ============================================================================
// Bond Amount Setters (Governance-Only)
// ============================================================================

/// Set the governed minimum bond amount. Governance-only.
///
/// # Bounds
/// Must be between [`MIN_MIN_BOND_AMOUNT`] and [`MAX_MIN_BOND_AMOUNT`],
/// and strictly less than the current maximum bond amount.
///
/// # Panics
/// - "not admin" if caller is not the contract admin
/// - "min_bond_amount out of bounds" if value is out of range
/// - "min_bond_amount must be below max_bond_amount" if inverted
pub fn set_min_bond_amount(e: &Env, admin: &Address, value: i128) {
    validate_admin(e, admin);

    if !(MIN_MIN_BOND_AMOUNT..=MAX_MIN_BOND_AMOUNT).contains(&value) {
        panic!("min_bond_amount out of bounds");
    }

    let max = get_max_bond_amount(e);
    if value >= max {
        panic!("min_bond_amount must be below max_bond_amount");
    }

    let old_value = get_min_bond_amount(e);
    e.storage()
        .instance()
        .set(&ParameterKey::MinBondAmount, &value);

    emit_parameter_updated(
        e,
        symbol_short!("bondmin"),
        symbol_short!("bond"),
        admin,
        old_value,
        value,
    );
}

/// Set the governed maximum bond amount. Governance-only.
///
/// # Bounds
/// Must be between [`MIN_MAX_BOND_AMOUNT`] and [`MAX_MAX_BOND_AMOUNT`],
/// and strictly greater than the current minimum bond amount.
///
/// # Panics
/// - "not admin" if caller is not the contract admin
/// - "max_bond_amount out of bounds" if value is out of range
/// - "max_bond_amount must be above min_bond_amount" if inverted
pub fn set_max_bond_amount(e: &Env, admin: &Address, value: i128) {
    validate_admin(e, admin);

    if !(MIN_MAX_BOND_AMOUNT..=MAX_MAX_BOND_AMOUNT).contains(&value) {
        panic!("max_bond_amount out of bounds");
    }

    let min = get_min_bond_amount(e);
    if value <= min {
        panic!("max_bond_amount must be above min_bond_amount");
    }

    let old_value = get_max_bond_amount(e);
    e.storage()
        .instance()
        .set(&ParameterKey::MaxBondAmount, &value);

    emit_parameter_updated(
        e,
        symbol_short!("bondmax"),
        symbol_short!("bond"),
        admin,
        old_value,
        value,
    );
}
