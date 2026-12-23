# How the Crates Fit Together

This document maps every Crate in the Credence workspace, its upstream dependencies, and why it exists. It is written for contributors who need to understand the dependency graph before adding or modifying a contract.

The source of truth for membership is `[workspace].members` in the root `Cargo.toml`; dependency edges come from each member's `[dependencies]`, and entry points come from each member's public `fn` surface.

See also: [architecture.md](architecture.md) for per-crate internals and [cross-contract-call-graph.md](cross-contract-call-graph.md) for runtime call paths.

---

## Dependency Graph

```
credence_errors ◄── shared error enum for every contract and credence_math
       ▲
       │
credence_math ──► credence_errors
interfaces    (standalone: soroban-sdk only)
testutils     (standalone: soroban-sdk testutils only)
credence_admin_cli (standalone off-chain CLI: no Credence deps)

contracts/*:
  admin                  ──► credence_errors
  arbitration            ──► credence_errors, interfaces
  bounty-escrow          ──► credence_errors
  credence_bond          ──► credence_errors, credence_math, timelock, interfaces
  credence_delegation    ──► credence_errors
  credence_multisig      ──► credence_errors, interfaces
  credence_registry      ──► credence_errors, timelock, interfaces
  credence_treasury      ──► credence_errors, interfaces (plus ethnum)
  dispute_resolution     ──► credence_errors, interfaces
  fixed_duration_bond    ──► credence_errors, credence_math, interfaces
  templates              ──► credence_errors, interfaces
  timelock               ──► credence_errors, interfaces
```

### Shared Libraries and Tooling

| Crate | Path | Deps | Key Entry Points / Purpose |
|---|---|---|---|
| `credence_errors` | `contracts/credence_errors/` | `soroban-sdk` | Canonical `ContractError` enum used by every contract via `panic_with_error!`, plus shared guards such as `require_contract_uninitialized()`, `require_role()`, `require_within_ttl_panic()`, and `require_within_ttl_result()`. Wire-stable codes; never renumber a variant. |
| `credence_math` | `contracts/credence_math/` | `ethnum`, `credence_errors`, `soroban-sdk` | Overflow-safe arithmetic helpers (`add_i128()`, `mul_i128()`, `split_bps()`, `ceil_div_i128()`, `checked_mul_wad()`, `compound()`) and timestamp utilities (`floor_to_day()`, `add_business_days()`). Pure library — no state, no events. |
| `interfaces` | `crates/interfaces/` | `soroban-sdk` | Shared cross-contract interface types and pure validators (`validate_key()`, `validate_value()`, `validate_batch_size()`, `validate_cache_age()`, `validate_authorization()`, `validate_write()`, `can_retry()`, `is_cache_fresh()`), including mirrored arbitration types and the `Governable` interface. |
| `testutils` | `crates/testutils/` | `soroban-sdk` (testutils feature) | Shared test harness re-exported by Soroban: address and ledger helpers (`generate_many()`, `distinct_pair()`, `advance_time()`, `advance_ledgers()`, `set_timestamp()`), token helpers (`register_stellar_asset()`), vector helpers (`deduplicate_stable()`), and cost-harness utilities (`assert_cost_baseline()`). |
| `credence_admin_cli` | `crates/credence_admin_cli/` | `clap`, `soroban-client`, `stellar-baselib`, `stellar-strkey`, `anyhow`, `serde`, `serde_json`, `tokio`, `hex` | Off-chain `credence-admin` CLI for admin operations (dry-run XDR output or signed submission; not a Soroban contract). |

### Contracts

All twelve contract members are `cdylib` Soroban contracts. Every one depends on `credence_errors`; most also depend on `interfaces` for shared cross-contract types.

| Crate | Path | Deps | Key Entry Points |
|---|---|---|---|
| `admin` | `contracts/admin/` | `credence_errors`, `soroban-sdk` | `initialize()`, `add_admin()`, `remove_admin()`, `update_admin_role()`, `deactivate_admin()`, `reactivate_admin()`, `suspend_admin()`, `transfer_ownership()`, `accept_ownership()`, `pause()`, `unpause()` |
| `credence_arbitration` | `contracts/arbitration/` | `credence_errors`, `interfaces`, `soroban-sdk` | `initialize()`, `register_arbitrator()`, `create_dispute()`, `cancel_dispute()`, `vote()`, `resolve_dispute()`, `appeal_dispute()`, `archive_dispute()`, `reopen_dispute()`, `pause()`, `unpause()` |
| `bounty-escrow` | `contracts/bounty-escrow/` | `credence_errors`, `soroban-sdk` | `initialize()`, `lock()`, `release()`, `refund()`, `get_escrow()`, `query_expiring_bounties()`, `get_depositor_stats()`, `get_high_value_bounties()`, `get_aggregate_stats_full_scan()`, `pause()`, `unpause()`, `propose_admin()`, `accept_admin()` |
| `credence_bond` | `contracts/credence_bond/` | `credence_errors`, `credence_math`, `timelock`, `interfaces`, `soroban-sdk` (optional `testutils`) | `initialize()`, `initialize_with_registry()`, `set_token()`, `create_bond()`, `top_up()`, `extend_duration()`, `request_withdrawal()`, `withdraw()`, `withdraw_early()`, `slash()`, `slash_bond()`, `liquidate()`, `collect_fees()`, `add_attestation()`, `add_attestation_batch()`, `revoke_attestation()`, `register_attester()`, `register_verifier()`, `pause()`, `unpause()` |
| `credence_delegation` | `contracts/credence_delegation/` | `credence_errors`, `soroban-sdk` | `initialize()`, `delegate()`, `revoke_delegation()`, `revoke_attestation()`, `execute_delegated_delegate()`, `execute_delegated_revoke()`, `execute_delegated_revoke_attest()`, `get_delegation()`, `get_delegation_summary()`, `is_valid_delegate()`, `cleanup_expired()`, `register_verifier()`, `invalidate_nonce_range()`, `pause()`, `unpause()` |
| `credence_multisig` | `contracts/credence_multisig/` | `credence_errors`, `interfaces`, `soroban-sdk` | `initialize()`, `add_signer()`, `remove_signer()`, `set_threshold()`, `submit_proposal()`, `submit_governance_proposal()`, `sign_proposal()`, `execute_proposal()`, `reject_proposal()`, `get_proposal()`, `get_signers()`, `get_threshold()`, `transfer_admin()`, `pause()`, `unpause()` |
| `credence_registry` | `contracts/credence_registry/` | `credence_errors`, `timelock`, `interfaces`, `soroban-sdk` | `initialize()`, `register()`, `register_trustless()`, `get_bond_contract()`, `get_identity()`, `deactivate()`, `remove()`, `reactivate()`, `set_bond_code_hash()`, `get_bond_code_hash()`, `pause()`, `unpause()` |
| `credence_treasury` | `contracts/credence_treasury/` | `credence_errors`, `interfaces`, `ethnum`, `soroban-sdk` | `initialize()`, `receive_fee()`, `propose_withdrawal()`, `approve_withdrawal()`, `execute_withdrawal()`, `settle()`, `flash_loan()`, `rescue_native()`, `pause()`, `unpause()`, `propose_admin()`, `accept_admin()` |
| `dispute_resolution` | `contracts/dispute_resolution/` | `credence_errors`, `interfaces`, `soroban-sdk` | `initialize()`, `create_dispute()`, `create_arbitration_dispute()`, `resolve()`, `close()`, `get_dispute()`, `pause()`, `unpause()` |
| `fixed_duration_bond` | `contracts/fixed_duration_bond/` | `credence_errors`, `credence_math`, `interfaces`, `soroban-sdk` | `initialize()`, `set_fee_config()`, `set_penalty_config()`, `create_bond()`, `withdraw()`, `withdraw_early()`, `collect_fees()`, `get_bond()`, `is_matured()`, `get_time_remaining()`, `pause()`, `unpause()`, `propose_admin()`, `accept_admin()`, `transfer_admin()` |
| `templates` | `contracts/templates/` | `credence_errors`, `interfaces`, `soroban-sdk` | `initialize()`, `set_record()`, `remove_record()`, `get_record()`, `has_record()`, `purge_expired()`, `transfer_admin()` |
| `timelock` | `contracts/timelock/` | `credence_errors`, `interfaces`, `soroban-sdk` | `initialize()`, `queue_operation()`, `queue_call()`, `queue_calls()`, `execute_operation()`, `execute_operation_as()`, `cancel_operation()`, `get_operation()`, `grant_role()`, `revoke_role()`, `propose_admin()`, `accept_admin()` |

---

## Dependency Details

### `credence_bond`

`credence_bond` is the protocol's primary contract and depends on the most Credence crates: `credence_errors`, `credence_math`, `timelock`, and `interfaces`.

**Cargo.toml deps** (`contracts/credence_bond/Cargo.toml`):

```toml
[dependencies]
credence_errors = { path = "../credence_errors" }
credence_math = { path = "../credence_math" }
timelock = { path = "../timelock" }
interfaces = { path = "../../crates/interfaces" }
soroban-sdk = { version = "22.0" }
testutils = { path = "../../crates/testutils", optional = true }
```

**Why it depends on `credence_math`:** The bond contract performs basis-point splits (`split_bps`) for fee calculations and checked `i128` arithmetic for bond amounts and supply tracking. Rather than reimplementing these, it imports `credence_math::split_bps` and `credence_math::add_i128`. See `contracts/credence_bond/src/math.rs` (which re-exports `credence_math` functions) and `contracts/credence_bond/src/governance_approval.rs` (which imports `credence_math::BPS_DENOMINATOR` directly).

**`timelock` dependency:** The bond contract lists `timelock` as a regular dependency, though its runtime source files do not directly import from it today. The pause/pausable mechanism is implemented locally via `pausable.rs` (copied pattern, not imported from the timelock crate). The dependency may be reserved for future time-gated operations or shared pause logic.

**`interfaces` dependency:** Shared cross-contract types and the `Governable` interface live in `interfaces` so the bond contract and its siblings agree on wire formats without depending on each other.

**Example usage of a `credence_math` function inside the bond contract** (from `contracts/credence_bond/src/governance_approval.rs`):

```rust
use credence_math::BPS_DENOMINATOR;
```

And through the re-export at `contracts/credence_bond/src/math.rs`:

```rust
use credence_math::{add_i128, split_bps};
```

### `fixed_duration_bond`

`fixed_duration_bond` is a separate deployable bond contract with its own lock-and-maturity lifecycle. It depends on `credence_errors`, `credence_math` (fee/penalty arithmetic), and `interfaces`, but not on `credence_bond` or `timelock`.

### `dispute_resolution`

`dispute_resolution` depends on `credence_errors` and `interfaces`; it reads arbitration rulings through the mirrored types in `interfaces` rather than taking a hard dependency on `credence_arbitration`. Its integration tests register the real arbitration contract as a dev-dependency.

### `credence_delegation`

`credence_delegation` is a standalone contract for delegated attestation rights. It depends only on `credence_errors`; its test build no longer pulls in `credence_bond` or `timelock`.

**Cargo.toml deps** (`contracts/credence_delegation/Cargo.toml`):

```toml
[dependencies]
soroban-sdk = "22.0"
credence_errors = { path = "../credence_errors" }
```

**Where the cross-contract auth-tree tests live:** The auth-tree fuzz tests drive the bond contract via the Soroban test framework and now live in `tests/delegation_auth_tree.rs` at the workspace root. The root package already dev-depends on both contracts, so `credence_delegation` does not need `credence_bond` as a dev-dependency. The bond contract is compiled as an `rlib` (not `cdylib`) so it can be linked by the test harness. See `[lib]` in `contracts/credence_bond/Cargo.toml`:

```toml
crate-type = ["cdylib", "rlib"]
```

### `credence_registry` and `timelock`

`credence_registry` lists both `timelock` and `interfaces` as regular dependencies, while `timelock` itself depends on `credence_errors` and `interfaces`. Neither creates a dependency on a sibling contract's implementation logic; the shared types live in `interfaces`.

### `credence_treasury`

`credence_treasury` depends on `credence_errors`, `interfaces`, and `ethnum` for cumulative accounting. It does not depend on another Credence contract.

---

## Why This Structure?

### `credence_errors` is a leaf for a reason
Every contract uses `panic_with_error!` to revert with a typed `ContractError`. If contracts had their own error enums, off-chain indexers and SDK consumers would need a different error decoder per contract. A single shared enum keeps wire formats stable and dashboard queries simple. See [error-codes-wire.md](error-codes-wire.md).

### `credence_math` is a leaf to avoid arithmetic drift
Overflow-unsafe arithmetic (e.g., Rust's default `+`) silently wraps on release builds, which can silently corrupt bond amounts. `credence_math` forces every arithmetic operation to carry a descriptive panic message, and uses checked operations (`checked_add`, `checked_mul`) that revert cleanly via `ContractError::Arithmetic` if they overflow.

### `interfaces` breaks contract-to-contract coupling
Shared interfaces, mirrored arbitration types, and validation constants live in `interfaces` rather than in a deployed contract. Contracts such as `dispute_resolution` and `credence_registry` can therefore interoperate without taking a dependency edge on a sibling contract's implementation.

### `timelock` is a contract, not a library
`timelock` is a deployable `cdylib` contract. Its `pausable` module is copied per contract rather than imported — each contract has its own `src/pausable.rs`.

### Several contracts have multiple Credence dependencies
`credence_bond` (`credence_errors`, `credence_math`, `timelock`, `interfaces`), `fixed_duration_bond` (`credence_errors`, `credence_math`, `interfaces`), `credence_registry` (`credence_errors`, `timelock`, `interfaces`), and `credence_treasury` (`credence_errors`, `interfaces`) each depend on more than one Credence crate. All dependency edges are on shared crates (`credence_errors`, `credence_math`, `interfaces`, `timelock`), never on another contract's business logic.

### Cross-contract auth-tree tests live in the root package
`credence_delegation` no longer dev-depends on `credence_bond`, so its test
build does not pull in bond or timelock. The bond contract's `rlib` target lets
the workspace-root package link both contracts directly, which is where the
cross-contract auth-tree fuzz tests now live (`tests/delegation_auth_tree.rs`)
without deploying either contract to a test network.

---

## Build Verification

To verify the dependency graph compiles for WASM:

```bash
cargo build --target wasm32-unknown-unknown --release -p credence_bond
```

To verify a specific crate's tests pass:

```bash
cargo test -p credence_bond
cargo test -p credence_delegation
```

To check the full workspace with warnings as errors:

```bash
cargo clippy --workspace --all-targets -- -D warnings
```
