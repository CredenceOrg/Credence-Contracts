//! # Credence Contract Template
//!
//! Canonical starting point for new Soroban contracts in this workspace.
//!
//! ## Patterns demonstrated
//! - `#![no_std]` + `#![deny(clippy::float_arithmetic)]` + `soroban_sdk` imports
//! - `DataKey` enum for typed storage
//! - `#[contracttype]` structs for on-chain data
//! - Instance vs. persistent storage separation with explicit TTL management
//! - Authenticated initialisation (typed already-initialised guard)
//! - Caller `require_auth()` on mutating entry points
//! - `Symbol`-keyed event emission
//! - Ledger-timestamp-based expiry check
//!
//! Use a contract-local error enum for domain-specific failures, with explicit
//! stable discriminants. Use the shared `ContractError` catalogue only when a
//! shared variant accurately describes the failure. Copy this crate, rename
//! the package and struct, then extend.
//!
//! **Lint policy:** New contracts copied from this template must not add
//! crate-wide `#![allow(...)]` attributes. Keep compiler and Clippy lints
//! enabled, and use narrowly scoped item-level `#[allow(..., reason = "...")]`
//! attributes only when justified.

#![no_std]
#![deny(clippy::float_arithmetic)]
#![cfg_attr(not(test), deny(clippy::disallowed_macros))]

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, panic_with_error, Address, Env, Symbol,
};

/// Errors specific to the contract template's record operations.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TemplateError {
    /// No record exists for the requested owner.
    RecordNotFound = 1,
    /// The requested record has expired.
    RecordExpired = 2,
    /// The requested record has not expired yet.
    RecordNotExpired = 3,
    /// Contract has not been initialized yet.
    NotInitialized = 4,
    /// Contract has already been initialized.
    AlreadyInitialized = 5,
    /// Caller is not authorized to perform the operation.
    NotAuthorized = 6,
    /// The supplied expiry timestamp is in the past.
    ExpiryInPast = 7,
}

// ---------------------------------------------------------------------------
// TTL constants (in ledgers; ~5s per ledger)
// ---------------------------------------------------------------------------

/// Threshold below which instance storage TTL is extended (~15 days).
pub(crate) const INSTANCE_TTL_THRESHOLD: u32 = 259_200;
/// Target TTL when extending instance storage (~30 days).
pub(crate) const INSTANCE_TTL_EXTEND_TO: u32 = 518_400;

/// Threshold below which persistent record TTL is extended (~15 days).
pub(crate) const PERSISTENT_TTL_THRESHOLD: u32 = 259_200;
/// Target TTL when extending persistent records (~30 days).
pub(crate) const PERSISTENT_TTL_EXTEND_TO: u32 = 518_400;

// ---------------------------------------------------------------------------
// Storage keys
// ---------------------------------------------------------------------------

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    /// The contract administrator (stored in instance storage).
    Admin,
    /// A per-owner record stored by the admin (stored in persistent storage).
    Record(Address),
}

// ---------------------------------------------------------------------------
// On-chain types
// ---------------------------------------------------------------------------

/// A simple record stored per identity.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    /// Arbitrary numeric value set by the admin.
    pub value: i128,
    /// Ledger timestamp when the record was last updated.
    pub updated_at: u64,
    /// Ledger timestamp when the record expires (0 = never expires).
    pub expires_at: u64,
}

// ---------------------------------------------------------------------------
// Contract
// ---------------------------------------------------------------------------

#[contract]
pub struct TemplateContract;

fn bump_instance_ttl(e: &Env) {
    e.storage()
        .instance()
        .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_EXTEND_TO);
}

fn extend_persistent_ttl(e: &Env, key: &DataKey) {
    e.storage()
        .persistent()
        .extend_ttl(key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_EXTEND_TO);
}

fn read_admin(e: &Env) -> Address {
    match e.storage().instance().get(&DataKey::Admin) {
        Some(admin) => admin,
        None => panic_with_error!(e, TemplateError::NotInitialized),
    }
}

#[contractimpl]
impl TemplateContract {
    // -----------------------------------------------------------------------
    // Lifecycle
    // -----------------------------------------------------------------------

    /// Initialise the contract. Requires the proposed admin's authorization
    /// and returns `AlreadyInitialized` if called more than once.
    pub fn initialize(e: Env, admin: Address) {
        if e.storage().instance().has(&DataKey::Admin) {
            panic_with_error!(e, TemplateError::AlreadyInitialized);
        }
        admin.require_auth();
        e.storage().instance().set(&DataKey::Admin, &admin);
        bump_instance_ttl(&e);
        e.events().publish((Symbol::new(&e, "initialized"),), admin);
    }

    // -----------------------------------------------------------------------
    // Mutating entry points
    // -----------------------------------------------------------------------

    /// Store or overwrite a record for `owner` in persistent storage.
    /// Only the admin may call this. Extends both the record's persistent TTL
    /// and the contract instance TTL.
    pub fn set_record(e: Env, owner: Address, value: i128, expires_at: u64) {
        let admin = read_admin(&e);
        admin.require_auth();

        if expires_at != 0 && expires_at <= e.ledger().timestamp() {
            panic_with_error!(&e, TemplateError::ExpiryInPast);
        }

        let record = Record {
            value,
            updated_at: e.ledger().timestamp(),
            expires_at,
        };
        let key = DataKey::Record(owner.clone());
        e.storage().persistent().set(&key, &record);
        extend_persistent_ttl(&e, &key);
        bump_instance_ttl(&e);

        e.events()
            .publish((Symbol::new(&e, "record_set"), owner), value);
    }

    /// Remove the record for `owner` from persistent storage.
    /// Only the admin may call this. Extends the contract instance TTL.
    pub fn remove_record(e: Env, owner: Address) {
        let admin = read_admin(&e);
        admin.require_auth();

        e.storage()
            .persistent()
            .remove(&DataKey::Record(owner.clone()));
        bump_instance_ttl(&e);

        e.events()
            .publish((Symbol::new(&e, "record_removed"), owner), ());
    }

    // -----------------------------------------------------------------------
    // Read-only entry points
    // -----------------------------------------------------------------------

    /// Return the live record for `owner`.
    /// Never modifies or purges stored values; extends the instance TTL and
    /// the live record's persistent TTL.
    pub fn get_record(e: Env, owner: Address) -> Record {
        bump_instance_ttl(&e);
        let key = DataKey::Record(owner);
        let record: Record = match e.storage().persistent().get(&key) {
            Some(record) => record,
            None => panic_with_error!(&e, TemplateError::RecordNotFound),
        };

        if is_expired(&e, record.expires_at) {
            panic_with_error!(&e, TemplateError::RecordExpired);
        }

        extend_persistent_ttl(&e, &key);
        record
    }

    /// Return `true` if a record exists for `owner` and is not expired.
    /// This read-only view never modifies or purges records, but refreshes the
    /// instance TTL (and the record's persistent TTL when a live record is found).
    pub fn has_record(e: Env, owner: Address) -> bool {
        if let Some(record) = e
            .storage()
            .instance()
            .get::<_, Record>(&DataKey::Record(owner))
        {
            return !is_expired(&e, record.expires_at);
        }
        false
    }

    /// Remove an expired record from persistent storage. This cleanup is
    /// permissionless because it can only delete data that is already expired;
    /// it must be called separately because storage writes are rolled back when
    /// an invocation panics. Extends the contract instance TTL.
    pub fn purge_expired(e: Env, owner: Address) {
        bump_instance_ttl(&e);
        let key = DataKey::Record(owner.clone());
        let record: Record = match e.storage().persistent().get(&key) {
            Some(record) => record,
            None => panic_with_error!(&e, TemplateError::RecordNotFound),
        };

        if !is_expired(&e, record.expires_at) {
            panic_with_error!(&e, TemplateError::RecordNotExpired);
        }

        e.storage().persistent().remove(&key);
        e.events()
            .publish((Symbol::new(&e, "record_purged"), owner), ());
    }

    /// Return `true` if a record exists for `owner` and is currently expired.
    /// Read-only expiry view; it never modifies or removes the record, but
    /// refreshes the instance TTL (and the record's persistent TTL if live).
    pub fn is_expired(e: Env, owner: Address) -> bool {
        if let Some(record) = e
            .storage()
            .instance()
            .get::<_, Record>(&DataKey::Record(owner))
        {
            return is_expired(&e, record.expires_at);
        }
        false
    }

    pub fn transfer_admin(e: Env, new_admin: Address) {
        let current_admin = read_admin(&e);
        current_admin.require_auth();
        e.storage().instance().set(&DataKey::Admin, &new_admin);
        bump_instance_ttl(&e);
        e.events().publish(
            (Symbol::new(&e, "admin_transferred"),),
            (current_admin, new_admin),
        );
    }

    /// Return the current administrator through the contract's single export.
    /// Refreshes the contract instance TTL without modifying stored values.
    pub fn get_admin(e: Env) -> Address {
        let admin = read_admin(&e);
        bump_instance_ttl(&e);
        admin
    }

    /// Transfer administrative control through the Governable endpoint.
    pub fn set_admin(e: Env, new_admin: Address) {
        Self::transfer_admin(e, new_admin);
    }
}

impl interfaces::governable::Governable for TemplateContract {
    fn get_admin(e: Env) -> Address {
        Self::get_admin(e)
    }

    fn set_admin(e: Env, new_admin: Address) {
        Self::transfer_admin(e, new_admin);
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Returns `true` when a TTL timestamp has been reached or passed.
///
/// A zero `expires_at` is treated as "never expires" and returns `false`.
fn is_expired(e: &Env, expires_at: u64) -> bool {
    expires_at != 0 && e.ledger().timestamp() >= expires_at
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod test;
