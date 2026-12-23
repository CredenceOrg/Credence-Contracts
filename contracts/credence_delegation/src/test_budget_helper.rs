/// Per-entrypoint resource budget ceiling assertions for the `credence_delegation` contract.
///
/// # Purpose
///
/// Soroban mainnet enforces hard CPU-instruction and memory-byte limits per
/// transaction. A contract that passes unit tests may still fail on-chain if a
/// future change inflates its resource footprint beyond those limits. This
/// module provides a single assertion helper, [`assert_budget_under`], that
/// captures the real `env.cost_estimate().budget()` snapshot after an
/// entrypoint call and panics if either dimension exceeds its pre-defined
/// ceiling.
///
/// # Tolerance
///
/// Ceilings are set with headroom above the empirical baseline measured on a
/// clean single-identity run. This headroom accommodates minor SDK version
/// fluctuations (typically < 5 % drift per release) while still detecting
/// regressions that would threaten mainnet viability.
///
/// If a future SDK upgrade legitimately shifts costs beyond the headroom,
/// update the corresponding constant in [`budget_ceilings`] and document the
/// reason in `docs/budget-ceilings.md`.
///
/// # Usage
///
/// ```rust,ignore
/// use crate::test_budget_helper::{assert_budget_under, budget_ceilings};
///
/// let e = Env::default();
/// e.mock_all_auths();
/// // … set up contract …
/// e.cost_estimate().budget().reset_default();
/// client.delegate(/* … */);
/// assert_budget_under(&e, budget_ceilings::DELEGATE);
/// ```

extern crate std;

use soroban_sdk::Env;

/// A pair of `(cpu_instructions_max, memory_bytes_max)` ceilings for one
/// entrypoint.
///
/// Exceeding either dimension on mainnet causes the transaction to be rejected,
/// so both must be enforced independently.
#[derive(Clone, Copy, Debug)]
pub struct BudgetCeiling {
    /// Maximum CPU instruction units for the entrypoint (inclusive).
    pub cpu_max: u64,
    /// Maximum memory bytes for the entrypoint (inclusive).
    pub mem_max: u64,
}

/// Pre-defined ceilings for each write-path entrypoint on `CredenceDelegation`.
///
/// See `docs/budget-ceilings.md` for the full ceiling table and methodology.
pub mod budget_ceilings {
    use super::BudgetCeiling;

    // -----------------------------------------------------------------------
    // Delegation write-path ceilings (baseline + headroom)
    // -----------------------------------------------------------------------

    /// `delegate` – validates expiry, consumes nonce, stores delegation, bumps
    /// TTLs, and publishes `delegation_created`.
    pub const DELEGATE: BudgetCeiling = BudgetCeiling {
        cpu_max: 200_000_000,
        mem_max: 4_000_000,
    };

    /// `revoke_delegation` – consumes nonce, loads delegation, checks grace
    /// window, updates storage, and publishes `delegation_revoked`.
    pub const REVOKE_DELEGATION: BudgetCeiling = BudgetCeiling {
        cpu_max: 200_000_000,
        mem_max: 4_000_000,
    };

    /// `revoke_attestation` – consumes nonce, marks attestation-type delegation
    /// revoked, and publishes `delegation_revoked`.
    pub const REVOKE_ATTESTATION: BudgetCeiling = BudgetCeiling {
        cpu_max: 200_000_000,
        mem_max: 4_000_000,
    };

    /// `execute_delegated_delegate` – verifies domain-separated payload,
    /// staleness guard, scheme dispatch, expiry, nonce, and stores delegation.
    pub const EXECUTE_DELEGATED_DELEGATE: BudgetCeiling = BudgetCeiling {
        cpu_max: 300_000_000,
        mem_max: 6_000_000,
    };

    /// `execute_delegated_revoke` – verifies domain-separated payload,
    /// staleness guard, scheme dispatch, nonce, and revokes delegation.
    pub const EXECUTE_DELEGATED_REVOKE: BudgetCeiling = BudgetCeiling {
        cpu_max: 300_000_000,
        mem_max: 6_000_000,
    };

    /// `invalidate_nonce_range` – validates monotonic span, updates nonce
    /// storage, and publishes `nonce_invalidated`.
    pub const INVALIDATE_NONCE_RANGE: BudgetCeiling = BudgetCeiling {
        cpu_max: 200_000_000,
        mem_max: 4_000_000,
    };

    /// `cleanup_expired` – loads delegation, verifies expiry, removes
    /// persistent entry, and publishes `delegation_cleaned`.
    pub const CLEANUP_EXPIRED: BudgetCeiling = BudgetCeiling {
        cpu_max: 200_000_000,
        mem_max: 4_000_000,
    };

    /// `register_verifier` – admin auth, validates scheme, writes verifier
    /// mapping, and emits audit + `verifier_registered` events.
    pub const REGISTER_VERIFIER: BudgetCeiling = BudgetCeiling {
        cpu_max: 200_000_000,
        mem_max: 4_000_000,
    };
}

/// Assert that the most-recent `env.cost_estimate().budget()` snapshot is
/// within the provided ceiling.
///
/// # Panics
///
/// Panics with a descriptive message containing `"budget ceiling EXCEEDED"` if
/// either `cpu_instructions` or `memory_bytes` exceeds its ceiling. The message
/// includes the actual value, the ceiling, and the excess so that CI output
/// pinpoints the regression immediately.
pub fn assert_budget_under(e: &Env, ceiling: BudgetCeiling) {
    let budget = e.cost_estimate().budget();
    let cpu = budget.cpu_instruction_cost();
    let mem = budget.memory_bytes_cost();

    if cpu > ceiling.cpu_max {
        std::panic!(
            "budget ceiling EXCEEDED for CPU instructions: \
             actual={cpu} ceiling={max} excess={excess}",
            cpu = cpu,
            max = ceiling.cpu_max,
            excess = cpu - ceiling.cpu_max,
        );
    }
    if mem > ceiling.mem_max {
        std::panic!(
            "budget ceiling EXCEEDED for memory bytes: \
             actual={mem} ceiling={max} excess={excess}",
            mem = mem,
            max = ceiling.mem_max,
            excess = mem - ceiling.mem_max,
        );
    }
}
