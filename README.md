# Credence Contracts

Soroban smart contracts for the Credence economic trust protocol on Stellar: bonds, attestations, arbitration, dispute resolution, timelocks and treasury.

**Live demo (frontend):** https://credence-frontend-fawn.vercel.app

## Testnet deployment

| Contract | Contract ID (Stellar testnet) |
|---|---|
| `timelock` | [`CAKAQJWZN5O2BTSWKUAJZNJIF6ZPBZ2UEZM6H4IIVTC675JXHICCGM4K`](https://stellar.expert/explorer/testnet/contract/CAKAQJWZN5O2BTSWKUAJZNJIF6ZPBZ2UEZM6H4IIVTC675JXHICCGM4K) |
| `credence_arbitration` | [`CCIED32YR7ZB5MBDKRCT7HYFWAH2AAKFH43HL4IREGSUJ2U3ZHECCL7T`](https://stellar.expert/explorer/testnet/contract/CCIED32YR7ZB5MBDKRCT7HYFWAH2AAKFH43HL4IREGSUJ2U3ZHECCL7T) |
| `dispute_resolution` | [`CCKOGX3BZOH7VSMTIVPITZU6S32NY4PETJIRVQ6SA5WY7PABLMU3KXAH`](https://stellar.expert/explorer/testnet/contract/CCKOGX3BZOH7VSMTIVPITZU6S32NY4PETJIRVQ6SA5WY7PABLMU3KXAH) |

## Workspace layout

The Cargo workspace contains 17 packages. Contract and shared-support crates live under `contracts/`; shared interfaces, test utilities and the admin CLI live under `crates/`.

| Package | Path | Purpose |
|---|---|---|
| `admin` | `contracts/admin` | Privileged configuration, pause and ownership controls |
| `credence_arbitration` | `contracts/arbitration` | Weighted arbitration voting for dispute resolution |
| `bounty-escrow` | `contracts/bounty-escrow` | Risk-monitoring analytics for escrowed bounty funds |
| `credence_bond` | `contracts/credence_bond` | Identity bonds, lifecycle, fees, withdrawals and slashing |
| `credence_delegation` | `contracts/credence_delegation` | Delegation of attestation and management rights |
| `credence_errors` | `contracts/credence_errors` | Shared error types for all Credence smart contracts |
| `credence_math` | `contracts/credence_math` | Shared overflow-safe arithmetic helpers |
| `credence_multisig` | `contracts/credence_multisig` | Threshold-based multi-signature governance and administration |
| `credence_registry` | `contracts/credence_registry` | Maps identities to bond contracts |
| `credence_treasury` | `contracts/credence_treasury` | Protocol fees, slashed funds and multi-signature withdrawals |
| `dispute_resolution` | `contracts/dispute_resolution` | Dispute records, resolution and lifecycle transitions |
| `fixed_duration_bond` | `contracts/fixed_duration_bond` | Bonds that lock USDC for a predetermined duration |
| `templates` | `contracts/templates` | Canonical starting point for new Soroban contracts |
| `timelock` | `contracts/timelock` | Delays protocol parameter changes before execution |
| `interfaces` | `crates/interfaces` | Shared contract-agnostic interfaces and constants |
| `testutils` | `crates/testutils` | Shared test addresses and collection helpers |
| `credence_admin_cli` | `crates/credence_admin_cli` | Command-line tool for Credence admin operations |

## Build

Build the Rust workspace:

```bash
cargo build --workspace --locked
```

Build the Soroban contracts:

```bash
stellar contract build
stellar contract build --package timelock
```

Deploy a built contract to testnet:

```bash
stellar contract deploy --wasm target/wasm32v1-none/release/<crate>.wasm --source <identity> --network testnet
```

## Test
For the reproducibility check and the CI hash comparison, see [docs/wasm-reproducibility.md](docs/wasm-reproducibility.md).

## Tests

Run all workspace tests:

```bash
cargo test --workspace --locked
```

The packages currently enabled in the contracts CI test gate are listed in `scripts/ci-gated-packages.txt`. Run their tests individually:

```bash
cargo test -p dispute_resolution --locked
cargo test -p testutils --locked
```

For test setup, coverage commands and the broader test matrix, see [the testing guide](docs/testing.md) and [the CI guide](docs/CI.md).

## Lint

Check formatting across the workspace:

```bash
cargo fmt --all -- --check
```

Run Clippy for the packages currently enabled in the contracts CI gate:

```bash
cargo clippy -p dispute_resolution --all-targets --locked -- -D warnings
cargo clippy -p testutils --all-targets --locked -- -D warnings
```

Run the panic ratchet used by CI:

```bash
python3 scripts/check_no_panic.py
```

See the [CI guide](docs/CI.md) for the full local check list, including security-focused Clippy lints, WASM build and size checks, dependency audit and unsafe-code scanning.

## Contribute

1. Check the workspace and crate-specific guidance in [the documentation index](docs/README.md).
2. Read [the CI guide](docs/CI.md) and [the testing guide](docs/testing.md) before changing code.
3. Run the relevant tests and checks above, and include their results in your pull request.
4. Keep each pull request focused on one issue and link it in the PR description.
cargo test --workspace
```

Run specific contract tests:

```bash
cargo test -p credence_bond
cargo test -p credence_delegation
```

The dedicated CI workflow at `.github/workflows/contracts-tests.yml` runs the full workspace tests on every PR.

## Linting

Run the contracts-only formatting and lint checks locally before opening a PR:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

The dedicated CI workflow at `.github/workflows/contracts-lints.yml` runs the same checks.

## Helpers

- **`testutils::deduplicate_stable`**: a small stable dedup helper that removes duplicates while preserving first-seen order for Soroban `Vec` and `alloc::vec::Vec` (available from the `testutils` crate).

## Security scanning

Pull requests run `cargo audit --deny warnings`; dependency vulnerabilities are surfaced in a sticky PR comment and the full JSON report is uploaded as a workflow artifact. See [docs/SECURITY_SCANNING.md](docs/SECURITY_SCANNING.md) for the local command and triage flow.

## Release profile — WASM size

The workspace release profile is tuned to minimize WASM binary size:

```toml
[profile.release]
opt-level = "z"       # Optimize for size
lto = "fat"           # Full link-time optimisation across all crates
codegen-units = 1     # Single codegen unit for maximum inlining
strip = "symbols"     # Strip debug symbols
panic = "abort"       # Omit panic unwind machinery
```

- `opt-level = "z"` — instructs `rustc` to optimise for size rather than speed.
- `lto = "fat"` — enables full cross-crate LTO so the linker can eliminate dead code and inline across crate boundaries.
- `codegen-units = 1` — prevents the compiler from splitting a crate into multiple compilation units, giving the optimiser a whole-crate view.
- `strip = "symbols"` — removes the symbol table from the final `.wasm`.
- `panic = "abort"` — replaces panic unwind landing pads with an immediate `wasm32::unreachable`, saving hundreds of bytes per panic site.

These settings apply workspace-wide. Individual contracts can override them in their own `Cargo.toml` if needed.

## WASM size budget

Release Wasm for every deployable contract must stay within per-contract size ceilings enforced in CI. See [docs/wasm-size-budget.md](docs/wasm-size-budget.md) for the enforced limits and [`.github/workflows/wasm-size.yml`](.github/workflows/wasm-size.yml) for the gate.

## Project layout

- `contracts/credence_bond/` — Identity bond contract
  - `create_bond()` / `top_up()` / `withdraw()` / `withdraw_early()`
  - Rolling bonds: `request_withdrawal()` and `renew_if_rolling()`
  - Tiering: `get_tier()` with auto-upgrade/downgrade events
  - Slashing: `slash()` with available-balance enforcement
  - Emergency: `set_emergency_config()`, `set_emergency_mode()`, `emergency_withdraw()`
  - Emergency audit: `get_latest_emergency_record_id()`, `get_emergency_record()`
  - Lifecycle: [bond state transitions](docs/bond-state-transitions.md)
  - Cross-Contract Trust: [Trust Models](docs/CROSS_CONTRACT_TRUST.md)
- `contracts/credence_delegation/` — Delegation contract
- `docs/` — Feature docs (`EVENTS.md`, `rolling-bonds.md`, `early-exit.md`, `slashing.md`, `tier-system.md`, `delegation.md`, `emergency.md`, `UPGRADE.md`)
  - Performance: [operation costs](docs/operation-costs.md) for storage writes, events, and cross-contract calls
- `docs/` — Feature docs (`EVENTS.md`, `PATTERNS_EVENTS.md`, `DEDUP_POLICY.md`, `rolling-bonds.md`, `early-exit.md`, `slashing.md`, `tier-system.md`, `delegation.md`, `emergency.md`, `UPGRADE.md`, `TIME_UNITS.md`)

**Known simplifications:** See [docs/known-simplifications.md](docs/known-simplifications.md) for a complete list of intentional limitations and production paths. See [docs/crates.md](docs/crates.md) for how the crates fit together, their dependency graph, and why they are structured this way.

## Deploy (Soroban CLI)

Configure network and deploy:

```bash
soroban contract deploy \
  --wasm target/wasm32-unknown-unknown/release/credence_bond.wasm \
  --source <SECRET_KEY> \
  --network <NETWORK>
```

See [Stellar Soroban docs](https://developers.stellar.org/docs/smart-contracts) for auth and network setup.

For the full testnet deploy and cross-contract wiring runbook, see [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md).

For the one-shot initialisation pattern used by every contract in this workspace (re-init guard, admin auth, storage layout, initialization event), see [docs/CONSTRUCTOR_PATTERNS.md](docs/CONSTRUCTOR_PATTERNS.md).
